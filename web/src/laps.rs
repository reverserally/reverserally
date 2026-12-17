//! Live solo observations sent to the storage worker at lap boundaries.
use crate::{
    bridge::{Frame, MAX_PLAYERS},
    race,
    spike::Run,
};
use reverserally_game::{
    assets::visual::{Mesh, TrackView},
    lap_context::{Context, Physics, Traffic, rules_key},
    physics::tyres::{Grip, GripSum},
    session::observation::Consumables,
    weather::LapWeather,
};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[path = "../../crates/core/src/simulation/laps/traffic.rs"]
mod traffic;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = beginLocalRace)]
    fn begin(context: &str, rules: &str, meshes: &str);
    #[wasm_bindgen(js_name = saveLocalLap)]
    fn record(lap: &str);
}

struct Progress {
    number: usize,
    start: Consumables,
    start_service: bool,
    in_lap: bool,
    out_lap: bool,
    service_ticks: u64,
    pit_stops: u32,
    weather: LapWeather,
    skill_ticks: u64,
    skill_sum: u64,
    peak: u8,
    samples: u64,
    nearby: u64,
    grip: GripSum,
    outside: Option<u64>,
}

impl Progress {
    fn new(frame: &Frame, slot: usize, number: usize, out_lap: bool, gr2: bool) -> Self {
        Self {
            number,
            start: frame.consumables[slot],
            start_service: frame.servicing[slot],
            in_lap: frame.servicing[slot],
            out_lap,
            service_ticks: 0,
            pit_stops: 0,
            weather: LapWeather::new(frame.weather),
            skill_ticks: 0,
            skill_sum: 0,
            peak: 0,
            samples: 0,
            nearby: 0,
            grip: GripSum::default(),
            outside: gr2.then_some(0),
        }
    }
}

pub struct Collector {
    cars: Vec<traffic::Car>,
    nearby: Vec<bool>,
    progress: Vec<Progress>,
    reverse: bool,
}

impl Collector {
    pub fn new(run: &Run, track: &TrackView) -> anyhow::Result<Self> {
        let metadata = &run.session.metadata;
        let physics = Physics::session(metadata);
        let rules = rules_key(&physics)?;
        let context = Context {
            session_id: None,
            track_sha256: track.course_sha256.clone(),
            track_name: track.name.clone(),
            mode: "race".into(),
            track_format: Some(track.source_format.clone()),
            run_source: "interactive".into(),
            resumed: false,
            game_version: Some(env!("CARGO_PKG_VERSION").into()),
            physics,
            official_record: track.records.best().cloned(),
            lap_start: 0,
            resumed_from: None,
            tick_hz: Some(100),
            traffic: Some(Traffic {
                enabled: true,
                sample_hz: 10,
                distance_car_lengths: traffic::NEARBY_LENGTHS,
                method: "distance-3d".into(),
            }),
            probe: None,
        };
        let mut meshes = std::collections::BTreeMap::new();
        for driver in &metadata.roster {
            if !meshes.contains_key(&driver.definition_sha256)
                && let Ok(mesh) = Mesh::from_definition(&driver.definition)
            {
                let bytes = mesh.encode();
                meshes.insert(
                    driver.definition_sha256.clone(),
                    (reverserally_game::assets::sha256(&bytes), bytes),
                );
            }
        }
        begin(
            &serde_json::to_string(&context)?,
            &rules,
            &serde_json::to_string(&meshes)?,
        );
        Ok(Self {
            cars: run
                .session
                .world
                .cars
                .iter()
                .map(|car| traffic::Car {
                    position: [0.; 3],
                    length: f64::from(car.definition.get(0x18)) * 2.,
                })
                .collect(),
            nearby: vec![false; run.frame.count],
            progress: (0..run.frame.count)
                .map(|i| Progress::new(&run.frame, i, 0, false, track.is_gr2()))
                .collect(),
            reverse: track.reversed,
        })
    }

    pub fn observe(
        &mut self,
        tick: u64,
        before: &Frame,
        after: &Frame,
        race: &race::Session,
        grip: &[Grip; MAX_PLAYERS],
        outside: Option<&[bool; MAX_PLAYERS]>,
    ) {
        let sample = tick.is_multiple_of(traffic::SAMPLE_TICKS);
        if sample {
            for (i, car) in self.cars.iter_mut().enumerate() {
                car.position.copy_from_slice(&after.cars[i].values[..3]);
            }
            traffic::sample(&self.cars, &mut self.nearby);
        }
        for (i, p) in self.progress.iter_mut().enumerate() {
            let racer = &race.racers[i];
            if racer.complete() && p.number == racer.lap_ticks.len() {
                continue;
            }
            p.weather.observe(after.weather);
            if let Some(skill) = after.ai_skills[i] {
                p.peak = p.peak.max(skill);
                p.skill_sum += u64::from(skill);
                p.skill_ticks += 1;
            }
            if sample {
                p.samples += 1;
                p.nearby += u64::from(self.nearby[i]);
                p.grip.add(grip[i]);
            }
            if let (Some(sum), Some(outside)) = (&mut p.outside, outside) {
                *sum += u64::from(outside[i]);
            }
            p.in_lap |= before.servicing[i] || after.servicing[i];
            p.service_ticks += u64::from(after.servicing[i]);
            p.pit_stops += u32::from(!before.servicing[i] && after.servicing[i]);
            if let Some(&ticks) = racer.lap_ticks.get(p.number) {
                let number = p.number + 1;
                let sectors = race::sectors::sectors(
                    &racer.events,
                    racer.gate_count(),
                    Some(number as u32),
                    ticks,
                );
                let end = after.consumables[i];
                let mean = p.grip.mean();
                let lap = json!({
                    "slot":i, "number":number, "ticks":ticks, "start_tick":tick-ticks, "end_tick":tick,
                    "sample_tick":tick-ticks,"effective":(p.skill_ticks>0).then(||p.skill_sum as f64/p.skill_ticks as f64),
                    "peak":(p.skill_ticks>0).then_some(p.peak), "start_tyre":p.start.tyre_condition_raw,"end_tyre":end.tyre_condition_raw,
                    "start_damage":p.start.damage_raw,"end_damage":end.damage_raw,"start_fuel":p.start.fuel_raw,"end_fuel":end.fuel_raw,
                    "start_service":p.start_service,"end_service":after.servicing[i],"in_lap":p.in_lap,"out_lap":p.out_lap,
                    "service_ticks":p.service_ticks,"pit_stops":p.pit_stops,"partial":number==1 && self.reverse,"first":number==1,
                    "traffic_fraction":(p.samples>0).then(||p.nearby as f64/p.samples as f64),"traffic_samples":p.samples,
                    "wet":p.weather.wet(),"weather":p.weather,"excursion_seconds":p.outside.map(|ticks|ticks.div_ceil(100)),
                    "tyre_grip":mean.map(|g|g.tyre),"water_grip":mean.map(|g|g.water),"sector_ticks":sectors,
                });
                record(&lap.to_string());
                *p = Progress::new(after, i, number, p.in_lap, p.outside.is_some());
            }
        }
    }
}
