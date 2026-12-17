//! Track info's Dynamic line: the course's factor on the player's base skill
//! for the next Auto round here. It is read on a worker from lap history
//! only; Recalibrate AI starts a calibration session instead.
use anyhow::{Context, Result};
use reverserally_engine::{
    ai_pace,
    ai_skills::{BaselineMode, Mode, Source},
    assets::{car, records::read_bounded, sha256, track},
    lap_database, settings,
};
use std::path::{Path, PathBuf};

/// Who the baseline is chosen for, captured when Track info opens.
#[derive(Clone)]
pub struct Pace {
    pub game: settings::Game,
    /// First human in the roster: profile, car pack and car index.
    pub driver: Option<(String, PathBuf, usize)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baseline {
    pub value: String,
    pub detail: String,
    /// Lap history chooses the baseline: `value` is the course's factor, and
    /// the course can be recalibrated.
    pub adaptive: bool,
}

impl Baseline {
    /// Text that needs no lap history, or the placeholder shown while a
    /// worker reads it.
    pub fn immediate(pace: &Pace) -> Self {
        let configured = pace.game.ai_dynamic_baseline.to_string();
        let fixed = |value: String, detail: &str| Self {
            value,
            detail: detail.into(),
            ..Default::default()
        };
        if pace.game.ai_skill_mode == Mode::Fixed {
            fixed("Fixed".into(), "Profile skills")
        } else if pace.game.ai_dynamic_baseline_mode == BaselineMode::Manual {
            fixed(configured, "Manual")
        } else if pace.driver.is_none() {
            fixed(configured, "Auto needs a player profile")
        } else {
            Self {
                value: "...".into(),
                detail: "Reading lap history...".into(),
                adaptive: true,
            }
        }
    }

    pub fn failed(error: &anyhow::Error) -> Self {
        Self {
            value: "-".into(),
            detail: format!("Unavailable: {error:#}").chars().take(28).collect(),
            adaptive: true,
        }
    }
}

/// Estimate the next round's baseline for the first human.
pub fn read(
    path: &Path,
    reverse: bool,
    style: settings::ForceObjectStyle,
    data: &Path,
    pace: &Pace,
) -> Result<Baseline> {
    let (profile, pack, index) = pace.driver.as_ref().context("No player profile")?;
    let (identity, car_sha256) = identities(path, reverse, style, pack, *index)?;
    let laps = ai_pace::load(&data.join(lap_database::FILE_NAME), profile)?;
    let query = ai_pace::Query {
        track: &identity,
        car: &car_sha256,
        configured_baseline: pace.game.ai_dynamic_baseline,
        challenge: pace.game.ai_challenge,
    };
    let resolution = ai_pace::estimate(&laps, None, &query).1;
    // The detail sits beside Track length: keep it within 28 characters, and
    // to glyphs the menu font has.
    let evidence = match resolution.source {
        Source::Track if resolution.track_sessions == 1 => "1 session".into(),
        Source::Track => format!("{} sessions", resolution.track_sessions),
        Source::OtherTracks => "Other tracks".into(),
        Source::Configured => "No history".into(),
    };
    // The course's factor: how far the player's level here is from their
    // base skill, which the roster shows.
    let standing = ai_pace::standing(&laps, &query);
    Ok(Baseline {
        // As lap time where the course was probed in this car.
        value: match standing.track_time {
            Some((time, spread)) => format!(
                "{} +/-{}",
                ai_pace::delta_text(f64::from(time)),
                &ai_pace::delta_text(f64::from(spread))[1..]
            ),
            None => format!("{:+} +/-{}", standing.track, standing.track_uncertainty),
        },
        detail: format!(
            "{evidence}, {}",
            if resolution.reference.is_some() {
                "calibrated"
            } else {
                "uncalibrated"
            }
        ),
        adaptive: true,
    })
}

/// The course and car identities lap history files a level under.
pub fn identities(
    path: &Path,
    reverse: bool,
    style: settings::ForceObjectStyle,
    pack: &Path,
    index: usize,
) -> Result<(String, String)> {
    let mut course =
        track::Track::decode_with_object_style(&read_bounded(path, track::MAX_SIZE)?, style)?;
    if reverse {
        course.reverse()?;
    }
    let car = car::decode_pack(&read_bounded(pack, car::MAX_PACK_BYTES)?)?
        .into_iter()
        .nth(index)
        .context("Player car is missing from its pack")?;
    Ok((course.course_sha256(), sha256(&car.definition.raw)))
}

/// A human's dry level on a course in a car, as the roster shows it: base
/// skill, the course's factor and the car's factor in skill points, rounded
/// so they add up to the rounded level. Reads lap history only.
pub fn parts(
    path: &Path,
    reverse: bool,
    style: settings::ForceObjectStyle,
    data: &Path,
    game: &settings::Game,
    (profile, pack, index): (&str, &Path, usize),
) -> Result<[i32; 3]> {
    let (track, car) = identities(path, reverse, style, pack, index)?;
    let laps = ai_pace::load(&data.join(lap_database::FILE_NAME), profile)?;
    let query = ai_pace::Query {
        track: &track,
        car: &car,
        configured_baseline: game.ai_dynamic_baseline,
        challenge: game.ai_challenge,
    };
    let [base, track, car, _] = ai_pace::breakdown(&laps, &query).rounded();
    Ok([base, track, car])
}
