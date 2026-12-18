//! Optimizing a GR2 track's racing corridor by simulated GR2 AI laps, with
//! the search that fits converted GR1 tracks. See TRACK_EDITOR.md.
use super::Document;
use super::gr1::{ai_line, ai_search};
use crate::{assets::car::Car, terrain_materials::Control};
use anyhow::{Context, Result, ensure};
use std::sync::Mutex;

/// What the optimizer has found so far.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    /// Candidate corridors driven.
    pub iterations: usize,
    /// Corridors driven since the best one, or since the start while the
    /// track's own route is still the best.
    pub since_best: usize,
    /// Each car's lap on the track's own route; `None` where it did not finish.
    pub original: Vec<Option<f64>>,
    /// Each car's lap on the best corridor that beats the track's own route.
    pub best: Option<Vec<f64>>,
}

pub struct Outcome {
    /// The track with the best corridor, when one beats its own route.
    pub document: Option<Document>,
    pub progress: Progress,
    /// Whether `control` stopped it, rather than `patience` running out.
    pub stopped: bool,
}

/// Search corridors around the track's own racing route until `patience`
/// corridors in a row bring no gain or `control` is cancelled, reporting to
/// `progress` after every batch. A corridor becomes the best when it scores
/// better by laps plus penalties for leaving the road and touching scenery,
/// laps faster in total than the route, and keeps pit routes the route
/// admitted.
pub fn optimize(
    document: &Document,
    cars: &[Car],
    patience: usize,
    control: &Control,
    progress: &Mutex<Progress>,
) -> Result<Outcome> {
    let gr2 = document
        .gr2()
        .context("GR1 .trk tracks keep their GR1 AI line; convert the track to GR2 first")?;
    let track = gr2.game_track()?;
    let native = track.gr2.as_ref().context("The track has no GR2 routes")?;
    ensure!(
        native.racing.len() >= 3,
        "The AI line needs at least three nodes"
    );
    let headings = |guidance: &[[f32; 3]]| guidance.iter().map(|g| g[0]).collect::<Vec<_>>();
    let line = ai_line::spline(&native.racing, &headings(&native.racing_guidance), true);
    let pit = if native.pit_line.len() >= 2 {
        ai_line::spline(&native.pit_line, &headings(&native.pit_guidance), false)
    } else {
        Vec::new()
    };
    let survey = ai_line::Survey::new(gr2, &line, &pit)?;
    let original: Vec<Option<ai_search::Lap>> = crate::parallel::indexed(cars.len(), |car| {
        ai_search::drive(&track, &survey.ground, &cars[car], 60_000, Some(control)).ok()
    });
    let mut report = Progress {
        original: original.iter().map(|l| l.map(|l| l.seconds)).collect(),
        ..Progress::default()
    };
    if control.check().is_err() {
        return Ok(Outcome {
            document: None,
            progress: report,
            stopped: true,
        });
    }
    *progress.lock().unwrap() = report.clone();
    let laps = |laps: &[ai_search::Lap]| laps.iter().map(|l| l.seconds).sum::<f64>();
    let (bar, lap_bar) = original
        .iter()
        .copied()
        .collect::<Option<Vec<_>>>()
        .map_or((f64::INFINITY, f64::INFINITY), |l| {
            (ai_search::score(&l), laps(&l))
        });
    let pits = ai_search::admit_pits(gr2, cars).is_ok();
    let mut search = ai_search::Search::new(gr2, survey, cars, None, Some(control))?;
    search.limit = usize::MAX;
    let (mut best, mut best_score, mut best_end, mut seen) = (None, bar, 0, 0);
    let searched = search.search(true, |search| {
        // The new corridors that score better and lap faster than the track's
        // own route, best first; the first that keeps pit routes working wins.
        let mut fresh: Vec<usize> = (seen..search.evaluated.len())
            .filter(|&i| {
                let c = &search.evaluated[i];
                c.score < best_score - 1e-3 && laps(&c.laps) < lap_bar - 1e-3
            })
            .collect();
        fresh.sort_by(|&a, &b| {
            search.evaluated[a]
                .score
                .total_cmp(&search.evaluated[b].score)
        });
        seen = search.evaluated.len();
        for i in fresh {
            if search.evaluated[i].score >= best_score - 1e-3 {
                break;
            }
            if pits && ai_search::admit_pits(&search.document(i)?, cars).is_err() {
                // The search moves on from corridors that break pit routes.
                search.evaluated[i].score = f64::INFINITY;
                continue;
            }
            let candidate = &search.evaluated[i];
            best = Some(i);
            best_score = candidate.score;
            best_end = i + 1;
            report.best = Some(candidate.laps.iter().map(|l| l.seconds).collect());
        }
        report.iterations = search.evaluated.len();
        report.since_best = report.iterations - best_end;
        *progress.lock().unwrap() = report.clone();
        Ok(report.since_best < patience)
    });
    // An error once cancelled is the stop itself.
    let stopped = match searched {
        Ok(()) => false,
        Err(_) if control.check().is_err() => true,
        Err(error) => return Err(error),
    };
    Ok(Outcome {
        document: best
            .map(|i| search.document(i).map(Document::from))
            .transpose()?,
        progress: report,
        stopped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track_editor::{
        Layer,
        gr1::tests::{converted, rr_cars},
    };

    #[test]
    fn optimizing_stops_without_gains_and_changes_only_the_racing_route() {
        // Start from a drivable corridor so both cars set a baseline lap.
        let (mut course, line, pit) = converted("DerryringOvl");
        let survey = ai_line::Survey::new(&course, &line, &pit).unwrap();
        let corridor = survey.corridor(&Default::default());
        let nodes = ai_line::nodes(&corridor, Layer::Racing.limit());
        ai_line::write(&mut course, Layer::Racing, &nodes).unwrap();
        let document: Document = course.into();
        let cars = rr_cars().1[..2].to_vec();
        let progress = Mutex::new(Progress::default());
        let outcome = optimize(&document, &cars, 4, &Control::default(), &progress).unwrap();
        let report = &outcome.progress;
        assert!(!outcome.stopped);
        assert!(report.iterations >= 4 && report.since_best >= 4);
        assert_eq!(report.iterations, progress.lock().unwrap().iterations);
        assert!(report.original.iter().all(Option::is_some));
        let original = document.gr2().unwrap();
        if let Some(optimized) = &outcome.document {
            let best = report.best.as_ref().unwrap();
            assert_eq!(best.len(), cars.len());
            let original_laps: f64 = report.original.iter().flatten().sum();
            assert!(best.iter().sum::<f64>() < original_laps);
            let optimized = optimized.gr2().unwrap();
            for (i, (a, b)) in original
                .sections
                .iter()
                .zip(&optimized.sections)
                .enumerate()
            {
                assert_eq!(a == b, i != Layer::Racing.section(), "section {i}");
            }
            ai_search::admit_pits(optimized, &cars).unwrap();
        } else {
            assert!(report.best.is_none());
        }
    }

    #[test]
    fn stopping_keeps_the_best_corridor_so_far() {
        let document: Document = converted("kaward").0.into();
        let cars = rr_cars().1[..1].to_vec();
        let control = Control::default();
        control.cancel();
        let progress = Mutex::new(Progress::default());
        let outcome = optimize(&document, &cars, 100, &control, &progress).unwrap();
        assert!(outcome.stopped && outcome.document.is_none());
        assert_eq!(outcome.progress.iterations, 0);
        let control = Control::default();
        let progress = Mutex::new(Progress::default());
        let outcome = std::thread::scope(|scope| {
            let worker = scope.spawn(|| optimize(&document, &cars, 1000, &control, &progress));
            while progress.lock().unwrap().iterations < 4 && !worker.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            control.cancel();
            worker.join().unwrap().unwrap()
        });
        assert!(outcome.stopped);
        assert!(outcome.progress.iterations >= 4);
        assert_eq!(outcome.document.is_some(), outcome.progress.best.is_some());
        let bytes =
            std::fs::read(concat!(env!("GAME_ROOT"), "/assets/tracks/RR/kaward.trk")).unwrap();
        let gr1 = Document::decode_trk(&bytes).unwrap();
        assert!(optimize(&gr1, &cars, 4, &Control::default(), &progress).is_err());
    }
}
