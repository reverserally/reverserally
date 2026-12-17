//! SQLite runs in the admission worker. These calls never run on the race thread.
use crate::{
    ai_pace::Lap,
    ai_probe::{self, Calibration},
    assets::{car::Car, track::Track},
};
use anyhow::Result;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = browserHistory)]
    fn history(operation: &str, args: &str) -> Result<String, JsValue>;
}

pub fn query<T: serde::de::DeserializeOwned>(operation: &str, args: Value) -> Result<T> {
    let result = history(operation, &args.to_string())
        .map_err(|e| anyhow::anyhow!("Browser save {operation}: {e:?}"))?;
    Ok(serde_json::from_str(&result)?)
}

fn store(
    track: &Track,
    car: &Car,
    hash: &str,
    wet: bool,
    calibration: Option<Calibration>,
) -> Result<()> {
    let mut laps = Vec::new();
    let mut slot = 0;
    if let Some(c) = &calibration {
        for run in &c.runs {
            for (i, crossings) in run.crossings.iter().enumerate() {
                for (number, pair) in crossings.windows(2).enumerate() {
                    laps.push(json!({
                        "slot":slot, "skill":run.entries[i].skill, "number":number+2,
                        "start_tick":pair[0], "end_tick":pair[1], "grip":run.grip[i].get(number),
                        "sectors":run.sectors[i].get(number+1)
                    }));
                }
                slot += 1;
            }
        }
    }
    let physics = crate::lap_context::Physics::Probe {
        physics: crate::release::stamp(crate::session::PHYSICS),
    };
    query(
        "storeProbe",
        json!({
            "course":track.course_sha256(), "car":hash, "name":car.name.trim(), "laps":laps,
            "rules":crate::lap_context::rules_key(&physics)?, "physics":physics,
            "weather":crate::weather::LapWeather::default(),
            "probe":{"version":ai_probe::VERSION, "kind":if wet {"wet"} else {"dry"},
                "car_sha256":hash, "paces":calibration.as_ref().map(|c| &c.paces),
                "exponent":calibration.as_ref().and_then(|c| c.exponent),
                "tyre_exponent":calibration.as_ref().and_then(|c| c.tyre_exponent)}
        }),
    )
}

/// Measure this course and car once, then read the player's lap evidence.
/// As on desktop, a failed probe or read only loses evidence: Auto then uses
/// the configured baseline.
pub(crate) fn load(request: ai_probe::Request<'_>, profile: &str, probe: bool) -> Option<Vec<Lap>> {
    if probe {
        let _ = ensure(request);
    }
    query("pace", json!([profile, crate::ai_pace::DAMAGE])).ok()
}

fn ensure(request: ai_probe::Request<'_>) -> Result<()> {
    let ai_probe::Request {
        track,
        car,
        car_sha256: hash,
        planning,
        wave_time: wave,
        can_wet,
    } = request;
    #[derive(serde::Deserialize)]
    struct Dry {
        paces: Vec<Option<f64>>,
        exponent: Option<f64>,
    }
    let key = json!([track.course_sha256(), hash, ai_probe::VERSION]);
    let mut dry: Option<Dry> = query("dry", key.clone())?;
    if dry.is_none() {
        let measured = ai_probe::dry(track, car, planning, wave).ok();
        dry = measured.as_ref().map(|c| Dry {
            paces: c.paces.clone(),
            exponent: c.exponent,
        });
        store(track, car, hash, false, measured)?;
    }
    if can_wet
        && !query::<bool>("wet", key)?
        && let Some(Dry {
            paces,
            exponent: Some(exponent),
        }) = dry
    {
        store(
            track,
            car,
            hash,
            true,
            ai_probe::wet(track, car, planning, wave, &paces, exponent).ok(),
        )?;
    }
    Ok(())
}
