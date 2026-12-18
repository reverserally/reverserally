//! Single native owner of the full simulation, presentation packets and saves.
use crate::{
    assets::{
        self,
        car::Car,
        launch,
        track::Track,
        visual::{self, Palette},
    },
    physics::{
        persistence,
        scenery_penalty::SceneryPenalty,
        step::{self, Decision},
        world::{Participant, Settings, StartingGrid, World},
    },
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
pub mod launch_packet;
pub mod metadata;
pub mod observation;
pub mod particles;
pub mod scene;
pub mod transport;
pub use launch_packet::Launch;
pub use metadata::{Driver, Metadata};
/// The release that last changed car motion for the same inputs: grip, rain,
/// terrain evolution, collisions or slipstream strength. Sessions record its
/// stamp, lap history keys records and ghosts on it, and AI probes record it.
/// Leave it alone for AI, race procedure, presentation or refactoring changes.
pub const PHYSICS: crate::release::Release = crate::release::Release::new(0, 6, 4);
/// The release that last changed race procedure that no launch option
/// captures. Provenance in results and replays only; it gates nothing.
pub const RACE_RULES: crate::release::Release = crate::release::Release::new(0, 6, 2);
/// Checkpoint container schema. Checkpoints also bind to the build identity.
pub const SAVE: &str = "native-physical-ai-checkpoint-v2";

/// Read every car's tyre grip after integration; unused slots read fresh.
fn lap_grip(world: &World) -> [crate::physics::tyres::Grip; observation::MAX_PLAYERS] {
    std::array::from_fn(|slot| {
        if slot < world.cars.len() {
            crate::physics::tyres::car_grip(world, slot)
        } else {
            Default::default()
        }
    })
}

/// Read actual body positions after integration, independently of AI controls or mistakes.
fn lap_excursions(world: &World) -> Option<[bool; observation::MAX_PLAYERS]> {
    let context = world.gr2_ai.as_ref()?;
    Some(std::array::from_fn(|slot| {
        world.cars.get(slot).is_some_and(|car| {
            !world.waiting(slot)
                && context.route_for(slot).corridor.fully_outside(
                    &crate::physics::gr2_ai::corridor::footprint(car),
                    context.drivers[slot].segment,
                )
        })
    }))
}

#[cfg(test)]
mod excursion_tests {
    use super::*;

    #[test]
    fn actual_body_boundaries_apply_to_humans_and_consistent_ai_without_mutating_world() {
        use crate::physics::ai_module::{self, AiModule};
        let track =
            Track::decode(include_bytes!("../../../assets/tracks/RR/Aragon.track")).unwrap();
        let car =
            assets::car::decode_pack(include_bytes!("../../../assets/cars/RR/ReverseRally.car"))
                .unwrap()
                .remove(1);
        let mut world = World::construct(
            &track,
            &[
                Participant {
                    id: "Player".into(),
                    car: car.clone(),
                    skill: None,
                },
                Participant {
                    id: crate::physics::world::IDS[1].into(),
                    car,
                    skill: Some(100),
                },
            ],
            0,
            Default::default(),
            0,
            None,
            false,
        )
        .unwrap();
        assert!(lap_excursions(&world).is_none());
        ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
        let route = world.gr2_ai.as_ref().unwrap().route.clone();
        let (segment, sample) = route
            .samples
            .iter()
            .enumerate()
            .find(|(_, s)| s.clearance > 1. && s.curvature.abs() < 0.01)
            .unwrap();
        for (slot, offset) in [0., sample.left - 0.1].into_iter().enumerate() {
            let [tx, tz] = sample.tangent;
            let v = &mut world.cars[slot];
            v.state.set_vec(
                0x58,
                [
                    sample.position[0] + tz * offset,
                    0.,
                    sample.position[1] - tx * offset,
                ],
            );
            v.state.set_vec(0x7c, [tz, 0., -tx]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [tx, 0., tz]);
            world.gr2_ai.as_mut().unwrap().drivers[slot].segment = segment;
        }
        let before = world.fields();
        let samples = lap_excursions(&world).unwrap();
        assert!(!samples[0]);
        assert!(!samples[1], "A partly outside body is not an excursion");
        assert!(
            route.corridor.clearance(
                &crate::physics::gr2_ai::corridor::footprint(&world.cars[1]),
                segment
            ) < 0.
        );
        assert!(samples[2..].iter().all(|v| !v));
        assert_eq!(world.fields(), before);
        let position = world.cars[1].state.vec(0x58);
        let outward = sample.left.signum() * 10.;
        world.cars[1].state.set_vec(
            0x58,
            [
                position[0] + sample.tangent[1] * outward,
                position[1],
                position[2] - sample.tangent[0] * outward,
            ],
        );
        assert!(
            lap_excursions(&world).unwrap()[1],
            "Fully outside AI body counts"
        );
        world.cars.swap(0, 1);
        let samples = lap_excursions(&world).unwrap();
        assert!(samples[0], "Human excursions use the same geometry");
        assert!(!samples[1], "Consistency does not invent an excursion");
    }

    #[test]
    fn lap_grip_reads_every_car_without_changing_the_world() {
        use crate::physics::tyres::{Grip, car_grip};
        let mut world = crate::physics_tests::tyres_world(2);
        world.wetness = 0.5;
        world.tyres[1].wet = true;
        world.cars[0].state.set_u16(0xde, 0);
        let before = world.clone();
        let grip = lap_grip(&world);
        assert!(world.differing_fields(&before).is_empty());
        assert_eq!(grip[..2], [car_grip(&world, 0), car_grip(&world, 1)]);
        // Worn dry tyres against fresh wets, both in water.
        assert!(grip[0].tyre < grip[1].tyre && grip[0].water < grip[1].water);
        assert!(grip[2..].iter().all(|grip| *grip == Grip::default()));
    }
}
/// Choose a new round's Dynamic baseline for the first human from that
/// profile's stored laps, read against the probe of this course in its car.
/// No human, no AI, no profile identity, unusable storage and targets without
/// lap storage keep the configured baseline.
fn adaptive_baseline(
    assignment: &crate::ai_skills::Assignment,
    roster: &[Driver],
    course_sha256: &str,
    history: impl FnOnce(usize, &str, &str) -> Option<Vec<crate::ai_pace::Lap>>,
) -> Result<(u8, crate::ai_skills::Resolution)> {
    let adaptive = assignment
        .adaptive
        .as_ref()
        .context("Missing adaptive AI baseline")?;
    let target = assignment.target().map(str::to_owned);
    if let Some(target) = &target {
        for (slot, entry) in roster.iter().enumerate() {
            if crate::ai_skills::identity(entry, slot)? != *target {
                continue;
            }
            let Some(profile) = entry.profile_id.as_deref() else {
                break;
            };
            let car = entry.definition_sha256.as_str();
            if let Some(laps) = history(slot, car, profile) {
                return Ok(crate::ai_pace::estimate(
                    &laps,
                    Some(target.clone()),
                    &crate::ai_pace::Query {
                        track: course_sha256,
                        car,
                        configured_baseline: adaptive.configured_baseline,
                        challenge: adaptive.challenge,
                    },
                ));
            }
            break;
        }
    }
    Ok(crate::ai_pace::configured(
        target,
        adaptive.configured_baseline,
    ))
}

/// A calibration session's field: ghosted AI in the player's car, without
/// driving errors, at `skills` beside the single human. They are not part of
/// the round's skill assignment, which keeps the player's capture.
fn calibration_field(
    participants: &mut Vec<crate::physics::world::Participant>,
    entries: &mut Vec<Driver>,
    skills: &[u8],
) -> Result<()> {
    ensure!(
        entries.len() == 1 && participants.len() == 1 && participants[0].skill.is_none(),
        "Calibration needs one human driver alone"
    );
    ensure!(
        !skills.is_empty() && skills.len() < crate::physics::world::IDS.len(),
        "Invalid calibration field"
    );
    let human = entries[0].clone();
    let car = participants[0].car.clone();
    for (i, &skill) in skills.iter().enumerate() {
        let slot = i + 1;
        let id = crate::physics::world::IDS[slot];
        entries.push(Driver {
            id: id.into(),
            label: format!("AI {skill}"),
            short_name: format!("{skill:03}"),
            controller: metadata::Controller::Ai,
            skill: Some(skill),
            consistency: 10,
            aggression: 5,
            pace: 5,
            primary_color: Some(
                [
                    [30, 180, 255],
                    [160, 230, 40],
                    [210, 80, 230],
                    [255, 210, 40],
                    [30, 210, 180],
                ][i % 5],
            ),
            secondary_color: Some([230, 235, 240]),
            profile_id: None,
            statistics_epoch: None,
            bindings: None,
            recovery_binding: None,
            input_slot: None,
            grid_slot: None,
            profile_skill: None,
            ..human.clone()
        });
        participants.push(crate::physics::world::Participant {
            id: id.into(),
            car: car.clone(),
            skill: Some(skill),
        });
    }
    Ok(())
}

/// In-race skill variation and, for ordinary offline races, the in-race trim
/// and catch-up.
fn configure_skills(
    world: &mut World,
    assignment: &crate::ai_skills::Assignment,
    roster: &[Driver],
    randomisation: u8,
    seed: u32,
    race: bool,
) -> Result<()> {
    let (trim, catch_up) = if race && !world.hotlap && world.skills.iter().any(Option::is_some) {
        (assignment.trim(roster)?, assignment.catch_up(roster)?)
    } else {
        (None, None)
    };
    crate::physics::skill_randomisation::configure(
        world,
        assignment.variation(roster, randomisation)?,
        u64::from(seed),
        trim,
        catch_up,
    )
}

fn validate_options(options: &Value, allowed: &[&str], context: &str) -> Result<()> {
    let options = options.as_object().context("Options must be an object")?;
    for key in options.keys() {
        ensure!(
            allowed.contains(&key.as_str()),
            "Unknown {context} option `{key}`"
        );
    }
    Ok(())
}
/// Publish a JSON document as `write_new_bytes` does.
pub fn write_new(path: &Path, value: &impl Serialize) -> Result<()> {
    write_new_bytes(path, &serde_json::to_vec(value)?)
}
/// Publish only a complete, durable save and never replace an existing name.
pub fn write_new_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::{
        fs,
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".save-{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // Same-directory hard links are atomic and fail if the destination exists.
        fs::hard_link(&temporary, path).context("Cannot publish checkpoint without overwriting")?;
        Ok(())
    })();
    // The hard link leaves the stage behind either way; `result` carries the error.
    let _ = fs::remove_file(temporary);
    result
}
pub fn digest(value: &impl Serialize) -> Result<String> {
    Ok(assets::sha256(&serde_json::to_vec(value)?))
}
pub fn fields() -> Vec<String> {
    let mut names = Vec::new();
    for prefix in ["position", "velocity", "angular", "right", "up", "forward"] {
        for axis in ["x", "y", "z"] {
            names.push(format!("{prefix}_{axis}"));
        }
    }
    names.extend(["drivetrain_speed".into(), "age_seconds".into()]);
    names.extend(["rf", "lf", "rr", "lr"].map(|w| format!("load_{w}")));
    names.push("contact_depth".into());
    names
}
pub fn frame(world: &World) -> Result<Value> {
    let mut frame = frame_records(&world.cars, &world.pits, &world.ids, world.tick)?;
    frame["weather"] = json!(world.weather.sample(
        world.tick,
        world.wetness,
        world.weather_schedule()
    ));
    let observed = observation::Frame::from_world(world)?;
    frame["wheel_water"] = json!(observed.wheel_water);
    frame["braking"] = json!(observed.braking);
    if let Some(grid) = &world.start_grid {
        departure_frame(&mut frame, grid, &world.ids);
    }
    if let Some(traffic) = &world.pit_traffic {
        pit_frame(&mut frame, traffic, &world.ids);
    }
    recovery_frame(&mut frame, &world.recovery, &world.ids, world.tick);
    for (i, id) in world.ids.iter().enumerate() {
        if world.inactive(i) {
            frame["released_at"][i] = Value::Null;
            frame["cars"][id]["consumables"]["waiting"] = json!(true);
        }
        frame["cars"][id]["consumables"]["ghost"] = json!(world.ghost(i));
        frame["cars"][id]["consumables"]["wet_tyres"] = json!(world.tyres[i].wet);
        frame["cars"][id]["consumables"]["tyre_choice"] =
            json!(observed.consumables[i].tyre_choice);
    }
    frame["controllers"] = json!(world.takeover.modes());
    frame["controller_ghosts"] = json!(&observed.controller_ghosts[..world.cars.len()]);
    if world.blue_flags.is_some() {
        frame["lapping"] = json!(&observed.lapping[..world.cars.len()]);
    }
    Ok(frame)
}
pub fn recovery_frame(
    frame: &mut Value,
    recovery: &crate::physics::recovery::Recovery,
    ids: &[String],
    tick: u64,
) {
    for (i, id) in ids.iter().enumerate() {
        let c = &mut frame["cars"][id]["consumables"];
        c["ghost"] = json!(c["ghost"] == true || recovery.cars[i].ghost);
        c["pit_limiter"] = json!(c["pit_limiter"] == true || recovery.limited(i, tick));
    }
}
pub fn pit_frame(
    frame: &mut Value,
    traffic: &crate::physics::pit_traffic::PitTraffic,
    ids: &[String],
) {
    for (i, id) in ids.iter().enumerate() {
        let consumables = &mut frame["cars"][id]["consumables"];
        consumables["ghost"] = json!(
            consumables["ghost"]
                .as_bool()
                .expect("Current frame has ghost status")
                || traffic.ghost[i]
        );
        consumables["service"] = json!(
            traffic
                .service(i)
                .map(|s| json!({"pit":s.crew,"workers":s.record.raw[1..9]}))
                .into_iter()
                .collect::<Vec<_>>()
        );
        consumables["pit_crew"] = json!(traffic.targets[i].map(|crew| crew + 1));
        consumables["pit_allocated_at_tick"] = json!(traffic.allocated_at[i]);
        consumables["pit_ghost"] = json!(traffic.ghost[i]);
    }
}
pub fn departure_frame(
    frame: &mut Value,
    grid: &crate::physics::start_grid::StartGrid,
    ids: &[String],
) {
    frame["released_at"] = json!(grid.released_at);
    frame["wave_countdown"] = json!(grid.countdown);
    for (i, id) in ids.iter().enumerate() {
        frame["cars"][id]["consumables"]["waiting"] = json!(grid.waiting(i));
        frame["cars"][id]["consumables"]["ghost"] = json!(grid.ghost[i]);
    }
}
/// The same read-only telemetry used by native frames and replay effects.
pub fn telemetry(v: &crate::physics::records::Vehicle, tick: u64) -> Result<[f64; 25]> {
    let mut values = [0_f64; 25];
    for (i, to) in values[..19].iter_mut().enumerate() {
        *to = f64::from(v.state.get(0x58 + i * 4));
    }
    values[19] = tick as f64 / 100.;
    let loads: [f64; 4] = std::array::from_fn(|i| f64::from(v.state.get(0xa4 + i * 4)));
    values[20..24].copy_from_slice(&loads);
    let total = loads.iter().sum::<f64>() + f64::from(v.state.get(0xb4));
    values[24] = f64::from(v.state.get(0xb8)) / total.max(1e-20);
    ensure!(
        values.iter().all(|v| v.is_finite()) && loads.iter().all(|v| *v >= 0.),
        "Invalid native telemetry"
    );
    let r = v.basis(0).map(f64::from);
    let u = v.basis(1).map(f64::from);
    let f = v.basis(2).map(f64::from);
    let determinant = r[0] * (u[1] * f[2] - u[2] * f[1]) - r[1] * (u[0] * f[2] - u[2] * f[0])
        + r[2] * (u[0] * f[1] - u[1] * f[0]);
    ensure!(determinant > 1e-8, "Invalid native car basis");
    Ok(values)
}
pub fn frame_records(
    vehicles: &[crate::physics::records::Vehicle],
    pits: &[crate::physics::records::PitRecord],
    ids: &[String],
    tick: u64,
) -> Result<Value> {
    let mut cars = serde_json::Map::new();
    for (slot, v) in vehicles.iter().enumerate() {
        let values = telemetry(v, tick)?;
        let r = v.basis(0).map(f64::from);
        let u = v.basis(1).map(f64::from);
        let f = v.basis(2).map(f64::from);
        let service: Vec<_> = pits
            .iter()
            .enumerate()
            .filter(|(_, p)| crate::physics::pits::owner(p) == Some(slot))
            .map(|(i, p)| json!({"pit":i,"workers":p.raw[1..9]}))
            .collect();
        let mass = f64::from(v.state.get(0xc8));
        ensure!(mass.is_finite() && mass > 0., "Invalid runtime mass");
        cars.insert(ids[slot].clone(),json!({"ai_skill":observation::ai_skill(v)?,"pose":{"position":&values[..3],"basis":[r,u,f]},"telemetry":{"schema":"physical-array25-v1","values":values},
            "consumables":{"waiting":false,"ghost":false,"pit_ghost":false,"pit_crew":null,"pit_allocated_at_tick":null,"tyre_condition_raw":v.state.u16(0xde),"wet_tyres":false,"fuel_raw":v.state.u16(0xe0),"damage_raw":v.state.u16(0xe2),"runtime_mass":mass,"pit_limiter":v.state.raw[0xd8]!=0,"service":service}}));
    }
    Ok(
        json!({"cars":cars,"source_tick":tick,"released_at":vec![Some(0u64); ids.len()],"wave_countdown":null,"weather":crate::weather::Sample::default()}),
    )
}
/// One tick's controls from a scenario or diagnostic document, which maps
/// every participant ID to its four binary keys.
pub fn input_frame(value: &Value, ids: &[String]) -> Result<observation::InputFrame> {
    ensure!(
        (1..=observation::MAX_PLAYERS).contains(&ids.len()),
        "One to twenty-four participants required"
    );
    let mut frame = [[0; 4]; observation::MAX_PLAYERS];
    for (slot, keys) in controls(value, ids)?.into_iter().enumerate() {
        frame[slot] = keys.map(u8::from);
    }
    Ok(frame)
}
pub fn controls(value: &Value, ids: &[String]) -> Result<Vec<[bool; 4]>> {
    let map = value.as_object().context("Expected participant controls")?;
    ensure!(
        map.len() == ids.len() && ids.iter().all(|id| map.contains_key(id)),
        "Control participant IDs differ"
    );
    ids.iter()
        .map(|id| {
            let values: [u8; 4] = serde_json::from_value(map[id].clone())?;
            ensure!(values.iter().all(|v| *v <= 1), "Controls must be binary");
            Ok(values.map(|v| v != 0))
        })
        .collect()
}
fn scenario(path: &Path, ids: &[String]) -> Result<(Value, Vec<Value>)> {
    let doc: Value =
        serde_json::from_slice(&assets::records::read_bounded(path, 16 * 1024 * 1024)?)?;
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Scenario {
        schema: String,
        frames: Vec<Value>,
    }
    let current: Scenario = serde_json::from_value(doc.clone())?;
    ensure!(
        current.schema == "player-controls-v1",
        "Unsupported scenario schema"
    );
    let frames = current.frames;
    ensure!(frames.len() <= 60000, "Scenario exceeds 60000 ticks");
    for frame in &frames {
        controls(frame, ids)?;
    }
    Ok((doc, frames))
}
/// A complete-state save: embedded assets, launch identity and the whole
/// world. Files, network admission and diagnostic recordings keep it in the
/// recording's binary value encoding, its buffers as raw bytes. Restoration
/// validates every field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub schema: String,
    /// The build that wrote it; only that build resumes it, except a race
    /// admission, which peers with the same sources and compiler accept.
    pub build: String,
    pub extended_starting_grid: bool,
    pub metadata: Metadata,
    #[serde(with = "assets::bytes")]
    pub track: Vec<u8>,
    pub palette: Palette,
    pub seed: u32,
    pub settings: Settings,
    pub start: usize,
    pub laps: Option<u16>,
    pub world: crate::reference::World,
    pub source_tick: u64,
    pub remaining_controls: Option<Vec<Value>>,
}
impl Checkpoint {
    const MAGIC: &'static [u8; 8] = b"RRCKPT2\n";
    const LIMIT: usize = 96 * 1024 * 1024;
    pub fn encode(&self) -> Result<Vec<u8>> {
        crate::recording::encode_typed_limited(self, Self::LIMIT)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let checkpoint: Self =
            crate::recording::decode_typed_limited(bytes, Self::LIMIT, 16_000_000)?;
        ensure!(
            checkpoint.schema == SAVE,
            "Incompatible checkpoint; recreate it with this build ({SAVE} required)"
        );
        ensure!(
            checkpoint.build == crate::release::IDENTITY,
            "Checkpoint was written by another build; checkpoints resume only in the build that wrote them"
        );
        Ok(checkpoint)
    }
    /// The identity of the encoded save.
    pub fn sha256(&self) -> Result<String> {
        Ok(assets::sha256(&self.encode()?))
    }
    /// A continuation that leaves the rest of a scenario script behind.
    pub fn without_script(mut self) -> Self {
        self.remaining_controls = None;
        self
    }
    /// The same save at another recorded world state of the session.
    pub fn with_world(&self, world: crate::reference::World) -> Result<Self> {
        let tick = world
            .get("/world/tick")
            .context("Missing tick")
            .and_then(|field| Ok(std::str::from_utf8(&field.data)?.parse::<u64>()?))?;
        Ok(Self {
            world,
            source_tick: tick,
            remaining_controls: None,
            ..self.clone()
        })
    }
    /// Publish a new checkpoint file: a magic number, the SHA-256 of the
    /// encoded save and the save. An existing file is never replaced.
    pub fn write_new(&self, path: &Path) -> Result<()> {
        write_new_bytes(path, &self.file_bytes()?)
    }
    /// The checkpoint file's contents, for a writer with its own publication.
    pub fn file_bytes(&self) -> Result<Vec<u8>> {
        let body = self.encode()?;
        let mut bytes = Vec::with_capacity(body.len() + 40);
        bytes.extend_from_slice(Self::MAGIC);
        bytes.extend_from_slice(&<sha2::Sha256 as sha2::Digest>::digest(&body));
        bytes.extend_from_slice(&body);
        Ok(bytes)
    }
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = assets::records::read_bounded(path, Self::LIMIT + 40)?;
        ensure!(
            bytes.len() >= 40 && bytes.starts_with(Self::MAGIC),
            "Not a checkpoint from this build; recreate it ({SAVE} required)"
        );
        ensure!(
            <sha2::Sha256 as sha2::Digest>::digest(&bytes[40..]).as_slice() == &bytes[8..40],
            "Checkpoint checksum differs"
        );
        Self::decode(&bytes[40..])
    }
}
#[derive(Clone)]
pub struct Session {
    pub world: World,
    initial: Arc<World>,
    event_ids: std::sync::Arc<[String]>,
    pub metadata: Metadata,
    track: Arc<Track>,
    palette: Palette,
    seed: u32,
    start: usize,
    laps: Option<u16>,
    script: Option<Vec<Value>>,
    pub tick: u64,
    pub generation: u64,
    last_id: u64,
    previous_scene: Option<scene::Scene>,
    diagnostic_evidence: bool,
    held_ai: Option<Vec<Option<(i32, f64)>>>,
}
impl Session {
    pub fn set_diagnostic_evidence(&mut self, enabled: bool) {
        self.diagnostic_evidence = enabled;
    }
    /// Speculative sessions only: AI-controlled cars apply these controls
    /// instead of planning; a car without one, such as a temporary
    /// controller, plans as usual. `None` restores planning for every car.
    pub fn hold_ai(&mut self, held: Option<Vec<Option<(i32, f64)>>>) -> Result<()> {
        ensure!(
            held.as_ref()
                .is_none_or(|held| held.len() == self.world.cars.len()),
            "Held AI controls must cover every car"
        );
        self.held_ai = held;
        Ok(())
    }
    /// Embedded source assets only; recording playback does not need a world checkpoint.
    pub fn replay_assets(&self) -> Value {
        json!({"track_hex":assets::hex(&self.track.raw),"roster":self.metadata.roster,"palette":self.palette})
    }
    /// Reuse the admitted track only for byte-identical source files. Changed
    /// files still need full decoding and course validation by the caller.
    pub fn unchanged_track_records(
        &self,
        bytes: &[u8],
        course_sha256: &str,
    ) -> Result<Option<crate::track_records::Records>> {
        if self.track.reversed || self.track.raw != bytes {
            return Ok(None);
        }
        ensure!(
            self.track.course_sha256() == course_sha256,
            "Track course changed since race launch"
        );
        // GR2 .track assets contain no records; Track::records returns the
        // unavailable projection. Their future record source is RR's database.
        Ok(Some(self.track.records()))
    }

    /// Fork a retained image using this already admitted native asset/context.
    /// The original session remains untouched if validation or branch setup fails.
    pub fn fork_recorded(&self, schema: &crate::recording::Schema, image: &[u8]) -> Result<Self> {
        self.fork_image(schema, image, None, true, crate::recording::decode_value)
            .map(|(session, _)| session)
    }

    /// Speculative restores validate the same complete world, but do not produce
    /// continuation provenance or serialize JSON fingerprints on the frame thread.
    /// This session must remain private to prediction, never recorded/published.
    pub fn fork_prediction(&self, schema: &crate::recording::Schema, image: &[u8]) -> Result<Self> {
        self.fork_prediction_with_race(schema, image)
            .map(|(session, _)| session)
    }

    /// Restore the complete world and borrow validated binary race data for the
    /// typed prediction consumer, without constructing an intermediate JSON tree.
    pub fn fork_prediction_with_race<'a>(
        &self,
        schema: &crate::recording::Schema,
        image: &'a [u8],
    ) -> Result<(Self, &'a [u8])> {
        self.fork_image(schema, image, None, false, |race| {
            crate::recording::decode_typed::<serde::de::IgnoredAny>(race)?;
            Ok(race)
        })
    }

    /// The same for a network image: raster fields are empty and the rasters
    /// arrive as shared pages, so no raster is copied or compared.
    pub fn fork_prediction_paged<'a>(
        &self,
        schema: &crate::recording::Schema,
        image: &'a [u8],
        rasters: &crate::physics::rasters::Rasters,
    ) -> Result<(Self, &'a [u8])> {
        self.fork_image(schema, image, Some(rasters), false, |race| {
            crate::recording::decode_typed::<serde::de::IgnoredAny>(race)?;
            Ok(race)
        })
    }

    fn fork_image<'a, R>(
        &self,
        schema: &crate::recording::Schema,
        image: &'a [u8],
        rasters: Option<&crate::physics::rasters::Rasters>,
        continuation: bool,
        decode_race: impl FnOnce(&'a [u8]) -> Result<R>,
    ) -> Result<(Self, R)> {
        let timed = self.metadata.launch_options.timed();
        let (world, race) = match rasters {
            Some(rasters) => {
                schema.restore_world_paged(&self.world, image, rasters, timed, decode_race)?
            }
            None => schema.restore_world_with_race(&self.world, image, timed, decode_race)?,
        };
        let mut metadata = self.metadata.clone();
        metadata.source_tick = world.tick;
        if continuation {
            let initial_frame = frame(&world)?;
            metadata.initial_fingerprint = Some(persistence::fingerprint(&world)?);
            metadata.initial_state_sha256 = Some(digest(&initial_frame)?);
        } else {
            observation::Frame::from_world(&world)?;
            metadata.initial_fingerprint = None;
            metadata.initial_state_sha256 = None;
        }
        // Keep the original session intact for rollback. Share only immutable
        // assets/restart state; do not clone the world or transport we replace.
        let resumed = Self {
            world,
            initial: Arc::clone(&self.initial),
            event_ids: Arc::clone(&self.event_ids),
            metadata,
            track: Arc::clone(&self.track),
            palette: self.palette.clone(),
            seed: self.seed,
            start: self.start,
            laps: self.laps,
            script: None,
            tick: 0,
            generation: 0,
            last_id: 0,
            previous_scene: None,
            diagnostic_evidence: self.diagnostic_evidence,
            held_ai: None,
        };
        Ok((resumed, race))
    }

    /// Reuse the launch visuals, replacing only native observations and metadata.
    pub fn initialize_cached(
        &mut self,
        launch: &Launch,
    ) -> Result<(Launch, transport::InitialState)> {
        ensure!(
            self.last_id == 0 && self.tick == 0 && self.generation == 0,
            "Cached initialization requires a fresh transport"
        );
        ensure!(
            launch.metadata.roster == self.metadata.roster,
            "Cached launch roster differs"
        );
        let launch = Launch {
            metadata: self.metadata.clone(),
            visuals: launch.visuals.clone(),
            track: launch.track.clone(),
            controls: None,
        };
        let observations = self.initial_state()?;
        self.last_id = 1;
        Ok((launch, observations))
    }
    pub fn new(options: &Value, data_directory: &Path) -> Result<Self> {
        Self::new_configured(options, data_directory, None, None)
    }

    /// Prepare a disposable session with an in-memory settings snapshot.
    /// Uses ordinary admission without recording races or changing saved settings.
    pub fn with_settings(
        options: &Value,
        data_directory: &Path,
        settings: crate::settings::GameSettings,
    ) -> Result<Self> {
        Self::with_settings_and_ai_seed(options, data_directory, settings, None)
    }

    /// Peers that admit the same grid independently share its AI allocation seed.
    pub fn with_settings_and_ai_seed(
        options: &Value,
        data_directory: &Path,
        settings: crate::settings::GameSettings,
        ai_seed: Option<u64>,
    ) -> Result<Self> {
        settings.validate()?;
        Self::new_configured(options, data_directory, Some(settings), ai_seed)
    }

    fn new_configured(
        options: &Value,
        data_directory: &Path,
        settings_override: Option<crate::settings::GameSettings>,
        ai_seed: Option<u64>,
    ) -> Result<Self> {
        ensure!(
            options.get("consumables_settings").is_none(),
            "Separate consumables settings are unsupported; use settings_file with unified game settings"
        );
        validate_options(
            options,
            &[
                "resume_checkpoint",
                "start_index",
                "seed",
                "weather_seed",
                "laps",
                "minutes",
                "kilometers",
                "qualifying",
                "qualifying_contact_penalty",
                "missed_checkpoints",
                "blue_flags",
                "hotlap",
                "calibration",
                "asset_root",
                "roster",
                "ai_skill_assignment",
                "ai_probe",
                "gr2_ai_planning",
                "slipstream",
                "extended_grid_wave_time",
                "rolling_start",
                "rally",
                "force_object_style",
                "car",
                "car_name",
                "car_index",
                "primary_color",
                "secondary_color",
                "helmet_color",
                "settings_file",
                "extended_starting_grid",
                "network_controllers",
                "track",
                "reverse_track",
                "palette",
                "no_scenery",
                "scenario",
                "scenery_cache",
                "benchmark_cars",
                "benchmark_skill",
                "benchmark_human",
                "benchmark_consumables",
                "benchmark_recovery",
                "benchmark_lighting",
                "benchmark_weather",
                "benchmark_gr2_ai_planning",
            ],
            "session",
        )?;
        if let Some(path) = options["resume_checkpoint"].as_str() {
            return Self::resume(Path::new(path), options);
        }
        let start =
            serde_json::from_value::<Option<usize>>(options["start_index"].clone())?.unwrap_or(0);
        let seed = serde_json::from_value::<Option<u32>>(options["seed"].clone())?.unwrap_or(0);
        let laps = serde_json::from_value::<Option<u16>>(options["laps"].clone())?;
        let minutes = serde_json::from_value::<Option<u32>>(options["minutes"].clone())?;
        let kilometers = serde_json::from_value::<Option<u32>>(options["kilometers"].clone())?;
        let qualifying = serde_json::from_value::<Option<crate::settings::QualifyingLength>>(
            options["qualifying"].clone(),
        )?;
        if let Some(length) = qualifying {
            length.validate()?;
        }
        let hotlap = serde_json::from_value::<Option<bool>>(options["hotlap"].clone())?
            .unwrap_or(false)
            || qualifying.is_some();
        let start = if hotlap { 0 } else { start };
        ensure!(
            !hotlap || (laps.is_none() && minutes.is_none() && kilometers.is_none()),
            "Hotlap cannot have a race distance"
        );
        let calibration = serde_json::from_value::<Option<bool>>(options["calibration"].clone())?
            .unwrap_or(false);
        ensure!(
            !calibration || (hotlap && qualifying.is_none()),
            "Calibration is a Hotlap session"
        );
        ensure!(
            minutes.is_none_or(|m| (1..=999).contains(&m))
                && laps.is_none_or(|l| (1..=999).contains(&l))
                && kilometers.is_none_or(|k| (1..=999).contains(&k))
                && [laps.is_some(), minutes.is_some(), kilometers.is_some()]
                    .into_iter()
                    .filter(|v| *v)
                    .count()
                    <= 1,
            "Select laps, minutes or kilometers in 1..999"
        );
        let game_root = std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS")
            .map(PathBuf::from)
            .or_else(|| options["asset_root"].as_str().map(PathBuf::from));
        let benchmark_cars =
            serde_json::from_value::<Option<usize>>(options["benchmark_cars"].clone())?;
        let benchmark_human =
            serde_json::from_value::<Option<bool>>(options["benchmark_human"].clone())?
                .unwrap_or(false);
        ensure!(
            !benchmark_human || benchmark_cars.is_some(),
            "Benchmark human requires a benchmark field"
        );
        let (mut participants, mut roster) = if let Some(count) = benchmark_cars {
            ensure!((1..=24).contains(&count), "Benchmark requires 1 to 24 cars");
            let entries = (0..count)
                .map(|slot| {
                    let mut entry = serde_json::Map::new();
                    for key in [
                        "car",
                        "car_name",
                        "car_index",
                        "primary_color",
                        "secondary_color",
                        "helmet_color",
                    ] {
                        if !options[key].is_null() {
                            entry.insert(key.into(), options[key].clone());
                        }
                    }
                    if benchmark_human && slot == 0 {
                        entry.insert("controller".into(), json!("human"));
                    } else {
                        entry.insert("controller".into(), json!("ai"));
                        entry.insert("skill".into(), options["benchmark_skill"].clone());
                    }
                    serde_json::from_value::<launch::Entry>(Value::Object(entry))
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            launch::roster(
                &entries,
                &std::env::current_dir()?,
                game_root.as_deref(),
                false,
                0,
            )?
        } else if let Some(path) = options["roster"].as_str() {
            launch::roster_file(Path::new(path), game_root.as_deref(), start)?
        } else {
            let mut entry = serde_json::Map::new();
            for key in [
                "car",
                "car_name",
                "car_index",
                "primary_color",
                "secondary_color",
                "helmet_color",
            ] {
                if !options[key].is_null() {
                    entry.insert(key.into(), options[key].clone());
                }
            }
            let entry: launch::Entry = serde_json::from_value(Value::Object(entry))?;
            launch::roster(
                &[entry],
                &std::env::current_dir()?,
                game_root.as_deref(),
                false,
                start,
            )?
        };
        let default = data_directory.join("settings/settings.json");
        let settings_path = options["settings_file"]
            .as_str()
            .map(Path::new)
            .unwrap_or(&default);
        let in_memory = settings_override.is_some();
        let mut config = if let Some(settings) = settings_override {
            settings
        } else if benchmark_cars.is_some() {
            let config = crate::settings::GameSettings {
                consumables: serde_json::from_value(options["benchmark_consumables"].clone())?,
                game: crate::settings::Game {
                    gr2_ai_planning: serde_json::from_value::<
                        Option<crate::physics::gr2_ai::Planning>,
                    >(
                        options["benchmark_gr2_ai_planning"].clone()
                    )?
                    .unwrap_or_default(),
                    ai_skill_mode: crate::ai_skills::Mode::Fixed,
                    recovery: serde_json::from_value(options["benchmark_recovery"].clone())?,
                    lighting: serde_json::from_value(options["benchmark_lighting"].clone())?,
                    weather: options
                        .get("benchmark_weather")
                        .map(|v| serde_json::from_value(v.clone()))
                        .transpose()?
                        .unwrap_or_default(),
                    ..Default::default()
                },
                ..Default::default()
            };
            config.validate()?;
            config
        } else {
            crate::settings::load(settings_path, options["settings_file"].is_null())?
        };
        let settings = if hotlap {
            Settings::default()
        } else {
            Settings {
                // Practice has no race to retire a car from.
                terminal_damage: config.consumables.terminal_damage
                    && (laps.is_some() || minutes.is_some() || kilometers.is_some()),
                ..config.consumables
            }
        };
        if let Some(planning) = options.get("gr2_ai_planning").filter(|v| !v.is_null()) {
            config.game.gr2_ai_planning = serde_json::from_value(planning.clone())?;
        }
        if let Some(level) = options.get("slipstream").filter(|v| !v.is_null()) {
            config.game.slipstream = serde_json::from_value(level.clone())?;
        }
        let qualifying_contact_penalty = serde_json::from_value::<Option<SceneryPenalty>>(
            options["qualifying_contact_penalty"].clone(),
        )?
        .unwrap_or(config.game.qualifying.contact_penalty);
        let missed_checkpoints = serde_json::from_value::<
            Option<crate::settings::MissedCheckpoints>,
        >(options["missed_checkpoints"].clone())?
        .unwrap_or(config.game.missed_checkpoints);
        let blue_flags = serde_json::from_value::<Option<bool>>(options["blue_flags"].clone())?;
        if let Some(time) = options
            .get("extended_grid_wave_time")
            .filter(|v| !v.is_null())
        {
            config.game.extended_grid_wave_time = serde_json::from_value(time.clone())?;
        }
        if let Some(rolling) = options.get("rolling_start").filter(|v| !v.is_null()) {
            config.game.rolling_start = serde_json::from_value(rolling.clone())?;
        }
        if let Some(style) = options.get("force_object_style").filter(|v| !v.is_null()) {
            config.game.force_object_style = serde_json::from_value(style.clone())?;
        }
        let settings_source = if in_memory {
            json!({"snapshot":true,"values":settings})
        } else if benchmark_cars.is_some() {
            json!({"benchmark_snapshot":true,"values":settings})
        } else {
            crate::settings::source(settings_path, settings)?
        };
        let path =
            assets::files::canonicalize(options["track"].as_str().context("Missing track")?)?;
        let mut track = Track::decode_with_object_style(
            &assets::records::read_bounded(&path, assets::track::MAX_SIZE)?,
            config.game.force_object_style,
        )?;
        if benchmark_cars.is_none() {
            config.game.apply_track_defaults(
                track
                    .gr2
                    .as_ref()
                    .map(|native| native.defaults)
                    .unwrap_or_default(),
            );
        }
        let lighting = config.game.lighting.resolve()?;
        let weather_choice = config.game.weather;
        let random_start = weather_choice.random_start();
        let weather_seed = Option::<u32>::deserialize(&options["weather_seed"])?;
        let weather_seed = if random_start || weather_choice.uses_seed() {
            match weather_seed {
                Some(seed) => seed,
                None => {
                    let mut bytes = [0; 4];
                    getrandom::fill(&mut bytes)
                        .map_err(|e| anyhow::anyhow!("Cannot choose random weather seed: {e}"))?;
                    u32::from_le_bytes(bytes)
                }
            }
        } else {
            0
        };
        let weather = weather_choice.resolve(weather_seed);
        let reverse_track =
            serde_json::from_value::<Option<bool>>(options["reverse_track"].clone())?
                .unwrap_or(config.game.reverse_track);
        if reverse_track {
            track.reverse()?;
        }
        let laps = if let Some(km) = kilometers {
            Some(assets::track::kilometer_laps(km, track.ai_track_length())? as u16)
        } else {
            laps
        };
        let laps = qualifying
            .filter(|q| q.distance == crate::settings::QualifyingDistance::Laps)
            .map(|q| (q.length + 1) as u16)
            .or(laps);
        let minutes = qualifying
            .filter(|q| q.distance == crate::settings::QualifyingDistance::Minutes)
            .map(|q| q.length)
            .or(minutes);
        let rally: crate::settings::RallySettings = options
            .get("rally")
            .filter(|v| !v.is_null())
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()?
            .unwrap_or(config.game.rally);
        rally.validate()?;
        use crate::settings::QualifyingStart;
        let staggered_qualifying =
            qualifying.is_some() && config.game.qualifying.start == QualifyingStart::Staggered;
        let solo_qualifying =
            qualifying.is_some() && config.game.qualifying.start == QualifyingStart::Solo;
        let extended_starting_grid = staggered_qualifying
            || rally.enabled
            || benchmark_cars.map_or(
                serde_json::from_value::<Option<bool>>(options["extended_starting_grid"].clone())?
                    .unwrap_or(config.game.extended_starting_grid),
                |cars| cars > track.grid_slots(),
            );
        let grid = roster
            .iter()
            .enumerate()
            .map(|(i, entry)| entry.grid_slot_or(i))
            .collect::<Vec<_>>();
        let module = crate::physics::ai_module::AiModule::for_track(&track);
        let mut assignment =
            if let Some(value) = options.get("ai_skill_assignment").filter(|v| !v.is_null()) {
                serde_json::from_value::<crate::ai_skills::Assignment>(value.clone())?
            } else if let Some(seed) = ai_seed {
                crate::ai_skills::Assignment::new(&roster, &config.game, seed)?
            } else {
                crate::ai_skills::Assignment::fresh(&roster, &config.game)?
            };
        if assignment.pending() || (!hotlap && assignment.after_qualifying()) {
            // A new round: choose its baseline once from stored lap evidence.
            // Qualifying chooses it before its own laps, so the race after it
            // chooses again with them. Repeats and reloads reuse the capture.
            // Only a field of AI waits for the probe: a calibration session
            // adds its field after this. A human driving alone skips it; a
            // later load against AI probes that course and car, and their
            // stored laps count from then on.
            let probe = options["ai_probe"] == true
                && (calibration || participants.iter().any(|p| p.skill.is_some()));
            let (baseline, resolution) = adaptive_baseline(
                &assignment,
                &roster,
                &track.course_sha256(),
                |slot, car, profile| {
                    let request = crate::ai_probe::Request {
                        track: &track,
                        car: &participants[slot].car,
                        car_sha256: car,
                        planning: config.game.gr2_ai_planning,
                        wave_time: config
                            .game
                            .extended_grid_wave_time
                            .fixed()
                            .unwrap_or_default(),
                        can_wet: random_start || weather.can_wet(),
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let database = data_directory.join(crate::lap_database::FILE_NAME);
                    // Interactive launches measure the lap each skill reaches
                    // on this course once per car. A failed probe only loses
                    // evidence.
                    #[cfg(not(target_arch = "wasm32"))]
                    if probe
                        && let Err(error) = crate::ai_probe::ensure(
                            &database,
                            &path.file_stem().unwrap_or_default().to_string_lossy(),
                            crate::release::stamp(PHYSICS),
                            request,
                        )
                    {
                        eprintln!("AI probe of {} not stored: {error:#}", path.display());
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        crate::browser_history::load(request, profile, probe)
                    }
                    // Unreadable laps only lose evidence: Auto keeps the
                    // configured baseline.
                    #[cfg(not(target_arch = "wasm32"))]
                    crate::ai_pace::load(&database, profile)
                        .inspect_err(|error| {
                            eprintln!(
                                "Cannot read lap evidence from {}: {error:#}",
                                database.display()
                            )
                        })
                        .ok()
                },
            )?;
            assignment.resolve(baseline, resolution, qualifying.is_some())?;
        }
        assignment.apply(&mut roster)?;
        // Apply captured round skills, independently of physical RNG and grid slots.
        for (participant, entry) in participants.iter_mut().zip(&mut roster) {
            if participant.skill.is_some() {
                participant.skill = entry.skill;
                if module == crate::physics::ai_module::AiModule::Gr2
                    && let Some(consistency) = config.game.ai_consistency_override
                {
                    entry.consistency = consistency;
                }
                if module == crate::physics::ai_module::AiModule::Gr2
                    && let Some(aggression) = config.game.ai_aggression_override
                {
                    entry.aggression = aggression;
                }
            }
        }
        let (grid, extended_starting_grid) = if calibration {
            let skills = crate::ai_pace::calibration_skills(
                assignment
                    .adaptive
                    .as_ref()
                    .and_then(|adaptive| adaptive.resolution.as_ref())
                    .map_or(assignment.baseline, |resolution| resolution.player_skill),
            );
            calibration_field(&mut participants, &mut roster, &skills)?;
            let count = participants.len();
            ((0..count).collect(), count > track.grid_slots())
        } else {
            (grid, extended_starting_grid)
        };
        let mut world = if hotlap {
            World::construct_hotlap(
                &track,
                &participants,
                seed,
                settings,
                laps,
                extended_starting_grid,
                &grid,
            )?
        } else {
            World::construct_with_grid(
                &track,
                &participants,
                seed,
                settings,
                laps,
                StartingGrid {
                    start,
                    order: &grid,
                    extended: extended_starting_grid,
                },
            )?
        };
        world.start_in_condition(
            &roster
                .iter()
                .map(|driver| driver.start_condition)
                .collect::<Vec<_>>(),
        )?;
        let network_controllers =
            serde_json::from_value::<Option<bool>>(options["network_controllers"].clone())?
                .unwrap_or(false);
        // Auto starts from the old default; a standing wave start measures
        // its time once the world is complete.
        let mut extended_grid_wave_time = config
            .game
            .extended_grid_wave_time
            .fixed()
            .unwrap_or_default();
        crate::physics::start_grid::StartGrid::configure(&mut world, extended_grid_wave_time)?;
        ensure!(
            !solo_qualifying || !network_controllers,
            "Solo qualifying is available offline only"
        );
        if staggered_qualifying {
            ensure!(
                !network_controllers,
                "Staggered qualifying is available offline only"
            );
            crate::physics::start_grid::StartGrid::configure_qualifying(&mut world, &grid, rally)?;
        } else if qualifying.is_some() || calibration {
            crate::physics::rolling_start::RollingStart::configure_flying(
                &mut world, &track, &grid,
            )?;
        }
        if rally.enabled {
            ensure!(
                start == 0
                    && !hotlap
                    && qualifying.is_none()
                    && minutes.is_none()
                    && kilometers.is_none()
                    && laps.is_some(),
                "Rally stages require a lap distance without qualifying or Hotlap"
            );
            ensure!(
                !network_controllers,
                "Rally stages are available offline only"
            );
            crate::physics::start_grid::StartGrid::configure_rally(
                &mut world,
                &grid,
                rally,
                laps.is_some_and(|laps| laps > 1),
            )?;
        }
        let rolling_start = if config.game.rolling_start && !hotlap && !rally.enabled {
            crate::physics::rolling_start::RollingStart::configure(&mut world, &track, &grid)
                .map_err(|error| anyhow::anyhow!("{}: {error:#}", path.display()))?
        } else {
            false
        };
        if network_controllers {
            ensure!(
                world.skills.iter().all(Option::is_none),
                "Network controllers require human slot identities"
            );
            crate::physics::takeover::validate_routes(&world)?;
        }
        world.weather = weather;
        // Only a forecast that uses the seed carries it into the world and ghost rules.
        if weather_choice.uses_seed() {
            world.weather_seed = weather_seed;
        }
        let race_seconds = crate::weather::estimate_race_seconds(
            track.ai_track_length(),
            laps,
            minutes,
            participants
                .iter()
                .filter_map(|p| crate::car_performance::estimate(&p.car).map(|car| car.top_speed)),
        );
        world.weather_cycle_ticks = world.weather.cycle_ticks(race_seconds);
        world.weather_race_cycles = world.weather.race_cycles(race_seconds);
        world.wetness = world.weather.initial_wetness(world.weather_schedule());
        for slot in 0..world.cars.len() {
            let wet = crate::physics::tyres::grid_wet(&world.cars[slot], slot, &world);
            world.tyres[slot] = crate::physics::tyres::State {
                wet,
                service_wet: wet,
                hold: 0,
                confirm: 0,
            };
        }
        if qualifying.is_some() || hotlap {
            world.scenery_penalty = qualifying_contact_penalty;
        }
        world.slipstream = if hotlap {
            Default::default()
        } else {
            config.game.slipstream
        };
        // Multiplayer races always fly blue flags.
        ensure!(
            !network_controllers || blue_flags != Some(false),
            "Multiplayer races always use blue flags"
        );
        if (network_controllers || blue_flags.unwrap_or(config.game.blue_flags))
            && !hotlap
            && !rally.enabled
            && (laps.is_some() || minutes.is_some())
            && world.recovery.gate_count() >= 2
        {
            world.blue_flags = Some(crate::physics::blue_flags::BlueFlags::new(world.cars.len()));
        }
        crate::physics::ai_module::select_session(
            &mut world,
            &track,
            module,
            laps.or(minutes.map(|_| 999)),
            network_controllers,
        )?;
        crate::physics::gr2_ai::configure_planning(&mut world, config.game.gr2_ai_planning)?;
        crate::physics::gr2_ai::consistency::configure(
            &mut world,
            &roster.iter().map(|p| p.consistency).collect::<Vec<_>>(),
            u64::from(seed),
        )?;
        crate::physics::gr2_ai::aggression::configure(
            &mut world,
            &roster.iter().map(|p| p.aggression).collect::<Vec<_>>(),
        )?;
        let mut ai_skill_seed = 0;
        if config.game.ai_skill_randomisation > 0 {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes)
                .map_err(|e| anyhow::anyhow!("Cannot choose AI skill seed: {e}"))?;
            ai_skill_seed = u32::from_le_bytes(bytes);
        }
        if calibration {
            // The field drives exactly its skills, as the probe's cars do.
            crate::physics::skill_randomisation::configure(
                &mut world,
                crate::physics::skill_randomisation::Variation::Skill(0),
                0,
                None,
                None,
            )?;
        } else {
            configure_skills(
                &mut world,
                &assignment,
                &roster,
                config.game.ai_skill_randomisation,
                ai_skill_seed,
                !rally.enabled && !network_controllers,
            )?;
        }
        let car_path = Path::new(&roster[0].car);
        let palette = Palette::load_in_directory(
            options["palette"].as_str(),
            &[&path, car_path],
            Some(data_directory),
        )?;
        if solo_qualifying {
            world.isolate_qualifying(false);
        }
        if config.game.extended_grid_wave_time == crate::physics::start_grid::WaveChoice::Auto {
            #[cfg(not(target_arch = "wasm32"))]
            let started = std::time::Instant::now();
            if let Some(measured) = crate::physics::wave_timing::measure(&world)? {
                extended_grid_wave_time = measured.time;
                crate::physics::start_grid::StartGrid::configure(&mut world, measured.time)?;
                #[cfg(not(target_arch = "wasm32"))]
                eprintln!(
                    "Auto grid wave time {:.1} s, from {} ticks driven in {} ms",
                    f64::from(measured.time),
                    measured.ticks,
                    started.elapsed().as_millis()
                );
            }
        }
        let initial_fingerprint = persistence::fingerprint(&world)?;
        let hd_models = assets::car_hd::storage::intern(&mut roster)?;
        let (script, scenario) = if let Some(path) = options["scenario"].as_str() {
            let (doc, frames) = scenario(Path::new(path), &world.ids)?;
            (Some(frames), Some(doc))
        } else {
            (None, None)
        };
        let metadata = Metadata {
            physics: crate::release::stamp(PHYSICS),
            race_rules: crate::release::stamp(RACE_RULES),
            reference_model: "physical-ai-world-v1".into(),
            vehicle_controls: "native-ai-reverse-human-start-v3".into(),
            protocol: 4,
            state_schema: "physical-array25-v1".into(),
            state_fields: fields(),
            car_name: roster[0].car_name.clone(),
            participant_ids: world.ids.clone(),
            roster,
            settings,
            settings_source,
            source: metadata::Source {
                track_sha256: track.course_sha256(),
                track_file_sha256: assets::sha256(&track.raw),
                start_index: start,
            },
            launch_options: metadata::LaunchOptions {
                ai_module: module,
                network_controllers,
                track: assets::display_path(&path),
                reverse_track,
                laps,
                extended_starting_grid,
                recovery: config.game.recovery,
                hotlap,
                qualifying,
                minutes,
                kilometers,
                no_scenery: options["no_scenery"].as_bool().unwrap_or(false),
                ai_skill_randomisation: config.game.ai_skill_randomisation,
                gr2_ai_planning: config.game.gr2_ai_planning,
                slipstream: world.slipstream,
                qualifying_contact_penalty: world.scenery_penalty,
                missed_checkpoints,
                blue_flags: world.blue_flags.is_some(),
                force_object_style: config.game.force_object_style,
                extended_grid_wave_time,
                rolling_start,
                rally,
                staggered_qualifying,
                solo_qualifying,
                calibration,
            },
            seed,
            source_tick: 0,
            world_size: track.size,
            cadence: "native-consumables-particles-100hz-v1".into(),
            ai_controller: module,
            decision_log: "native-ai-decisions-v1".into(),
            initial_fingerprint: Some(initial_fingerprint),
            initial_state_sha256: Some(digest(&frame(&world)?)?),
            limitations: vec![
                "Fixed-step handling with AI reverse steering and pit wheel sampling".into(),
                "Fixed 100 Hz particle cadence".into(),
            ],
            hd_models: hd_models.into(),
            ai_skill_seed,
            ai_skill_assignment: assignment,
            ai_overrides: metadata::AiOverrides {
                consistency: config.game.ai_consistency_override,
                aggression: config.game.ai_aggression_override,
            },
            lighting,
            weather: world.weather,
            weather_seed: world.weather_seed,
            weather_cycle_ticks: world.weather_cycle_ticks,
            weather_race_cycles: world.weather_race_cycles,
            scenario_sha256: scenario.as_ref().map(digest).transpose()?,
            scenario,
            resume_checkpoint: None,
            checkpoint_sha256: None,
        };
        Ok(Self {
            event_ids: world.ids.clone().into(),
            initial: Arc::new(world.clone()),
            world,
            metadata,
            track: Arc::new(track),
            palette,
            seed,
            start,
            laps,
            script,
            tick: 0,
            generation: 0,
            last_id: 0,
            previous_scene: None,
            diagnostic_evidence: true,
            held_ai: None,
        })
    }
    /// The race's launch and its payload.
    pub fn launch(&self, options: &Value) -> Result<(Launch, visual::Payload)> {
        let visuals = self
            .metadata
            .roster
            .iter()
            .map(|driver| {
                Ok((
                    driver.id.clone(),
                    visual::car(driver, &self.palette, &self.metadata.physics.to_string())?,
                ))
            })
            .collect::<Result<_>>()?;
        let path = Path::new(&self.metadata.launch_options.track);
        let disabled = options["no_scenery"].as_bool().unwrap_or(false)
            || self.metadata.launch_options.no_scenery;
        let (mut track, mut payload) = visual::track_parts(
            &self.track,
            path,
            &self.palette,
            disabled,
            visual::TrackUse::Race {
                cars: self.world.cars.len(),
            },
            self.start,
            options["scenery_cache"].as_str(),
        )?;
        payload.material = self.world.material.to_vec();
        if self.world.gr2_ai.is_some() {
            let notice = "Experimental GR2 AI: boundary-aware driving with traffic avoidance and authored pit service.";
            track.import_notice = Some(notice.into());
            track.handling_scope = notice.into();
        }
        Ok((
            Launch {
                metadata: self.metadata.clone(),
                visuals,
                track,
                controls: self.script.clone(),
            },
            payload,
        ))
    }
    fn scene(&self) -> scene::Scene {
        Self::scene_from(&self.world, self.generation, self.tick)
    }
    fn scene_from(world: &World, generation: u64, tick: u64) -> scene::Scene {
        scene::Scene::from_objects(&world.objects, &world.pits, generation, tick)
    }
    /// A context for blue flags alone carries positions and nothing that
    /// drives the AI or the native lap horizon.
    fn progress_context(world: &World, tick: u64, c: &transport::RaceContext) -> Result<()> {
        let count = world.cars.len();
        ensure!(
            world.blue_flags.is_some()
                && c.tick == tick
                && c.laps > 0
                && c.start_hold.is_none()
                && c.controllers.is_empty()
                && c.completed.len() == count
                && c.completed.iter().all(|n| *n <= c.laps)
                && c.finished.len() == count
                && (c.dnf.is_empty() || c.dnf.len() == count)
                && (c.gates.is_empty()
                    || (c.gates.len() == count
                        && c.gates
                            .iter()
                            .all(|n| usize::from(*n) < world.recovery.gate_count()))),
            "Invalid blue flag race context"
        );
        Ok(())
    }
    /// Blue flags follow the race's positions after the previous tick.
    fn blue_flags(world: &mut World, c: &transport::RaceContext) {
        let Some(mut flags) = world.blue_flags.take() else {
            return;
        };
        let count = world.cars.len();
        let finished: Vec<bool> = (0..count)
            .map(|slot| c.finished.get(slot) == Some(&true) && c.dnf.get(slot) != Some(&true))
            .collect();
        flags.update(
            world.recovery.gates(),
            &world.cars,
            crate::physics::blue_flags::Positions {
                completed: &c.completed,
                gates: &c.gates,
                finished: &finished,
                laps: c.laps,
            },
        );
        world.blue_flags = Some(flags);
    }
    fn race_context(
        world: &mut World,
        tick: u64,
        c: &transport::RaceContext,
        timed_launch: bool,
        start_launch: bool,
        race_laps: Option<u16>,
        gr2: bool,
    ) -> Result<()> {
        // Human-only lap races retain their native horizon. The finish context
        // can use the scored distance to carry the actual lap counts.
        let human_finish = c.start_hold.is_none()
            && c.controllers.is_empty()
            && world.skills.iter().all(Option::is_none)
            && c.finished
                .iter()
                .enumerate()
                .any(|(slot, &ended)| ended && c.dnf.get(slot) != Some(&true));
        ensure!(
            c.tick == tick
                && c.timed == timed_launch
                && if c.timed {
                    c.laps > 0 && c.finished.len() == world.cars.len()
                } else {
                    (c.laps == world.laps || (human_finish && race_laps == Some(c.laps)))
                        && c.laps > 0
                        && (c.finished.is_empty() || c.finished.len() == world.cars.len())
                }
                && c.completed.len() == world.cars.len()
                && c.completed.iter().all(|n| *n <= c.laps)
                && (c.dnf.is_empty()
                    || (c.dnf.len() == c.finished.len()
                        && c.dnf
                            .iter()
                            .zip(&c.finished)
                            .all(|(&dnf, &ended)| !dnf || ended)))
                && (c.gates.is_empty()
                    || (c.gates.len() == world.cars.len()
                        && c.gates
                            .iter()
                            .all(|n| usize::from(*n) < world.recovery.gate_count()))),
            "Invalid tick-aligned race context"
        );
        if let Some(holds) = &c.start_hold {
            ensure!(
                start_launch
                    && tick == 0
                    && world.tick == 0
                    && holds.len() == world.cars.len()
                    && holds
                        .iter()
                        .zip(&world.skills)
                        .all(|(n, skill)| skill.is_none() || *n == 0),
                "Start hold requires the first tick of a race or Hotlap and human-only counters"
            );
            for (i, ((car, skill), hold)) in world
                .cars
                .iter_mut()
                .zip(&world.skills)
                .zip(holds.iter().copied())
                .enumerate()
            {
                if skill.is_none() && world.start_grid.as_ref().is_none_or(|g| !g.waiting(i)) {
                    car.state.raw[1] = hold;
                }
            }
        }
        if !c.controllers.is_empty() {
            ensure!(
                world.skills.iter().all(Option::is_none),
                "Controller roster requires network identities"
            );
            let previous = world.takeover.modes();
            let mut takeover = world.takeover.clone();
            for (i, (&old, &mode)) in previous.iter().zip(&c.controllers).enumerate() {
                if old == 0 && mode != 0 && world.cars[i].state.raw[2] != 2 {
                    takeover.begin(i, world);
                }
            }
            takeover.apply(&c.controllers, world.tick)?;
            world.takeover = takeover;
            for (i, (&old, &mode)) in previous.iter().zip(&c.controllers).enumerate() {
                if old != mode && mode != 0 {
                    world.cars[i].state.raw[1] = 0;
                }
            }
        }
        if c.timed {
            world.laps = c.laps;
        }
        crate::physics::skill_trim::observe(world, &c.completed, &c.gates, c.laps, &c.finished)?;
        crate::physics::skill_catch_up::observe(world, &c.completed, &c.gates, c.laps)?;
        if let Some(grid) = &mut world.start_grid
            && grid.rally
        {
            for (i, &finished) in c.finished.iter().enumerate() {
                if finished && grid.released_at[i].is_some() {
                    grid.finished_at[i].get_or_insert(world.tick);
                }
            }
        }
        // Stage competitors each need their own full-distance pit horizon.
        let leader = if world.start_grid.as_ref().is_some_and(|g| g.rally) {
            0
        } else {
            *c.completed.iter().max().unwrap()
        };
        world.leader_lap = leader.min(world.laps);
        for (slot, &ended) in c.finished.iter().enumerate() {
            if (timed_launch || race_laps.is_some())
                && ended
                && c.dnf.get(slot) != Some(&true)
                && world.skills[slot].is_none()
                && world.cars[slot].state.raw[2] != 2
                && !world.waiting(slot)
                && if gr2 {
                    world.gr2_ai.is_some()
                } else {
                    crate::physics::takeover::has_racing_line(world)
                }
            {
                crate::physics::takeover::Takeover::begin_cooldown(world, slot);
            }
        }
        for (i, done) in c.completed.iter().copied().enumerate() {
            if world.inactive(i) {
                continue;
            }
            let car = &mut world.cars[i];
            let skill = world.skills[i];
            let before = car.state.u16(0xd4);
            if skill.is_none() && c.controllers.is_empty() {
                if car.state.raw[2] == 2 {
                    car.state.set_u16(0xd4, done);
                }
                continue;
            }
            ensure!(
                done >= before && done <= before.saturating_add(1),
                "Race lap discontinuity"
            );
            car.state.set_u16(0xd4, done);
            if skill.is_some() && (done == c.laps || c.finished.get(i) == Some(&true)) {
                car.state.raw[2] = 2;
            } else if done != before && car.state.raw[2] != 2 {
                car.state.raw[2] = u8::from(
                    c.laps - done > 1
                        && leader < c.laps
                        && crate::physics::ai::fuel_pit_required(
                            car.state.u16(0xe0),
                            world.settings.fuel_use,
                            world.track_length,
                            world.extended_starting_grid,
                        ),
                );
            }
        }
        Ok(())
    }
    /// Start the AI's independent qualifying run from the same admitted grid and weather.
    pub fn solo_qualifying_world(world: &World) -> World {
        let mut scratch = world.clone();
        scratch.isolate_qualifying(true);
        scratch
    }

    /// Advance one fixed tick in the throwaway AI qualifying world.
    pub fn advance_solo_qualifying(
        world: &mut World,
        launch: &metadata::LaunchOptions,
        context: &transport::RaceContext,
    ) -> Result<Vec<(usize, [f32; 3])>> {
        Self::race_context(
            world,
            world.tick,
            context,
            launch.timed(),
            true,
            launch.laps,
            launch.ai_module == crate::physics::ai_module::AiModule::Gr2,
        )?;
        let mut recovered = Vec::new();
        if launch.recovery {
            let stalled = crate::physics::recovery::stalled_ai(world);
            crate::physics::recovery::recover(world, &stalled)?;
            recovered.extend(
                stalled
                    .into_iter()
                    .map(|slot| (slot, world.cars[slot].state.vec(0x58))),
            );
        }
        step::advance_controls(
            world,
            &[[false; 4]; crate::physics::world::MAX_DRIVERS][..world.cars.len()],
        )?;
        Ok(recovered)
    }

    fn advance_parsed<T>(
        &mut self,
        parsed: &[Vec<crate::physics::controls::Drive>],
        context: Option<&transport::RaceContext>,
        recover: &[String],
        recorded: Option<&[Vec<Option<Decision>>]>,
        observe: impl Fn(&World) -> Result<T>,
    ) -> Result<transport::StepBatch<T>> {
        ensure!(
            recover.is_empty() || self.metadata.launch_options.recovery,
            "Car recovery is disabled for this session"
        );
        ensure!(
            recover.is_empty() || parsed.len() == 1,
            "Recovery requires one fixed tick"
        );
        let mut recovery_slots = Vec::new();
        for id in recover {
            let slot = self
                .world
                .ids
                .iter()
                .position(|s| s == id)
                .context("Unknown recovery car")?;
            ensure!(!recovery_slots.contains(&slot), "Duplicate recovery car");
            ensure!(
                self.world.skills[slot].is_none(),
                "Manual recovery requires a human car"
            );
            ensure!(
                !self.world.retired(slot),
                "Terminal damage retired this car"
            );
            recovery_slots.push(slot);
        }
        ensure!(
            context.is_none() || parsed.len() == 1,
            "Race context requires one fixed tick"
        );
        ensure!(
            recorded.is_none_or(|r| r.len() == parsed.len()),
            "Recorded decision count differs"
        );
        ensure!(
            context
                .is_none_or(|c| c.controllers.is_empty()
                    || self.metadata.launch_options.network_controllers),
            "Temporary controllers require a network session"
        );
        // The complete scratch world is committed only after all states and
        // observations validate. No batch failure can leak partial simulation.
        let mut world = self.world.clone();
        crate::physics::recovery::recover(&mut world, &recovery_slots)?;
        let mut states = Vec::new();
        let mut excursions = Vec::with_capacity(parsed.len());
        let mut grip = Vec::with_capacity(parsed.len());
        let mut events = Vec::new();
        let mut changes = Vec::new();
        let mut previous = None;
        for (i, keys) in parsed.iter().enumerate() {
            if let Some(context) = context {
                let launch = &self.metadata.launch_options;
                let timed = launch.timed();
                let race_laps = launch.laps;
                if context.progress_only {
                    Self::progress_context(&world, self.tick + i as u64, context)?;
                } else {
                    Self::race_context(
                        &mut world,
                        self.tick + i as u64,
                        context,
                        timed,
                        timed || race_laps.is_some() || launch.hotlap,
                        race_laps,
                        launch.ai_module == crate::physics::ai_module::AiModule::Gr2,
                    )?;
                }
                Self::blue_flags(&mut world, context);
            }
            let auto_recovery = if self.metadata.launch_options.recovery {
                crate::physics::recovery::stalled_ai(&mut world)
            } else {
                Vec::new()
            };
            crate::physics::recovery::recover(&mut world, &auto_recovery)?;
            let recovery_positions = recovery_slots
                .iter()
                .chain(&auto_recovery)
                .map(|&s| (s, world.cars[s].state.vec(0x58)))
                .collect();
            if i + 1 == parsed.len() {
                previous = Some(Self::scene_from(
                    &world,
                    self.generation,
                    self.tick + i as u64,
                ));
            }
            let decisions = recorded
                .map(|r| {
                    ensure!(
                        r[i].len() == world.ids.len(),
                        "Recorded decision IDs differ"
                    );
                    Ok(r[i].clone())
                })
                .transpose()?;
            let event = if let Some(held) = self.held_ai.as_ref().filter(|_| decisions.is_none()) {
                // A speculative branch: no planner runs, so there is no
                // decision evidence to collect.
                step::advance_held(&mut world, keys, held)?
            } else if self.diagnostic_evidence || decisions.is_some() {
                step::advance_observed(&mut world, keys, decisions.as_deref())?
            } else {
                step::advance_controls(&mut world, keys)?
            };
            let tick = self.tick + i as u64 + 1;
            world.append_material_changes(tick, &mut changes);
            events.push(transport::Applied {
                tick,
                ids: self.event_ids.clone(),
                decisions: event.decisions,
                contacts: event.contacts,
                context: context.cloned(),
                recover: recovery_slots.clone(),
                auto_recover: auto_recovery,
                recovery_positions,
            });
            states.push(observe(&world)?);
            excursions.push(lap_excursions(&world));
            grip.push(lap_grip(&world));
        }
        let tick = self.tick + parsed.len() as u64;
        let scene = Self::scene_from(&world, self.generation, tick);
        scene.validate(self.generation, tick)?;
        let previous = scene.previous_snapshot(previous.context("Missing previous scene")?)?;
        let particles = particles::Frame::from_records(&world.particles, self.generation, tick);
        particles.validate(self.generation, tick)?;
        let terrain = transport::TerrainDelta {
            schema: "combined-material-v2".into(),
            generation: self.generation,
            tick,
            from_tick: self.tick,
            changes,
        };
        terrain.validate(self.generation, self.tick, tick)?;
        self.world = world;
        self.tick = tick;
        self.previous_scene = Some(previous.clone());
        Ok(transport::StepBatch {
            id: self.last_id,
            protocol: 4,
            generation: self.generation,
            tick,
            states,
            excursions,
            grip,
            events,
            terrain,
            scene,
            scene_previous: previous,
            particles,
        })
    }
    /// Move, turn or set the speed of one car without advancing the tick.
    /// Returns the edited car's observation and whether its state changed.
    pub fn debug_edit(
        &mut self,
        request: transport::Request,
        slot: usize,
        delta: [f32; 3],
        rotation: [f32; 2],
        speed: Option<f32>,
    ) -> Result<(observation::Frame, bool)> {
        use crate::physics::math::{add, cross, divide, scale, sqrt, sub, xyz, yxz};
        self.claim(request)?;
        ensure!(self.script.is_none(), "Cannot debug-edit scripted sessions");
        ensure!(slot < self.world.cars.len(), "Unknown debug car");
        ensure!(
            delta.iter().all(|n| n.is_finite() && n.abs() <= 10000.)
                && rotation
                    .iter()
                    .all(|n| n.is_finite() && n.abs() <= std::f32::consts::PI)
                && speed.is_none_or(|n| n.is_finite()),
            "Invalid debug edit"
        );
        let mut world = self.world.clone();
        let car = &mut world.cars[slot];
        let before = car.state.raw;
        if delta != [0.; 3] {
            let original = car.state.vec(0x58);
            let mut position = add(original, delta);
            // Leave room for the body and a full-speed first step before the
            // native boundary collision runs (material sampling happens first).
            let margin = (car.param(0x10).max(car.param(0x18)) + car.param(0xa8) * 0.01 + 0.01)
                .min(self.world.heightmap.size * 0.5);
            for axis in [0, 2] {
                position[axis] = position[axis].clamp(margin, self.world.heightmap.size - margin);
            }
            position[1] = position[1].clamp(-1000., 1000.);
            let translation = sub(position, original);
            car.state.set_vec(0x58, position);
            for wheel in 0..4 {
                car.set_point(wheel, add(car.point(wheel), translation));
            }
        }
        for (angle, axis) in [(rotation[0], car.basis(0)), (rotation[1], [0., 1., 0.])] {
            if angle == 0. {
                continue;
            }
            let axis = divide(axis, sqrt(xyz(axis, axis)));
            let (sine, cosine) = angle.sin_cos();
            let rotate = |point| {
                add(
                    add(scale(point, cosine), scale(cross(axis, point), sine)),
                    scale(axis, xyz(axis, point) * (1. - cosine)),
                )
            };
            for offset in [0x64, 0x70, 0x7c, 0x88, 0x94] {
                car.state.set_vec(offset, rotate(car.state.vec(offset)));
            }
            let center = car.state.vec(0x58);
            for wheel in 0..4 {
                car.set_point(wheel, add(center, rotate(sub(car.point(wheel), center))));
            }
        }
        if let Some(speed) = speed {
            let speed = speed.clamp(-car.param(0xa8), car.param(0xa8));
            let forward = car.basis(2);
            let velocity = scale(divide(forward, sqrt(xyz(forward, forward))), speed);
            car.state.set_vec(0x64, velocity);
            car.state.set(0xa0, yxz(velocity, forward));
        }
        ensure!(
            world.cars[slot]
                .point(0)
                .iter()
                .chain(&world.cars[slot].point(1))
                .chain(&world.cars[slot].point(2))
                .chain(&world.cars[slot].point(3))
                .all(|n| n.is_finite()),
            "Invalid debug wheel points"
        );
        // Build the complete observation (including water, release and recovery
        // state) before committing the edited draft.
        let state = observation::Frame::from_world(&world)?;
        let changed = world.cars[slot].state.raw != before;
        self.world = world;
        Ok((state, changed))
    }
    pub fn checkpoint(&self) -> Result<Checkpoint> {
        Ok(Checkpoint {
            schema: SAVE.into(),
            build: crate::release::IDENTITY.into(),
            extended_starting_grid: self.world.extended_starting_grid,
            metadata: self.metadata.clone(),
            track: self.track.raw.clone(),
            palette: self.palette.clone(),
            seed: self.seed,
            settings: self.world.settings,
            start: self.start,
            laps: self.laps,
            world: self.world.fields(),
            source_tick: self.world.tick,
            remaining_controls: self
                .script
                .as_ref()
                .map(|c| c[self.tick.min(c.len() as u64) as usize..].to_vec()),
        })
    }
    fn resume(path: &Path, options: &Value) -> Result<Self> {
        for key in [
            "force_object_style",
            "car",
            "track",
            "roster",
            "scenario",
            "seed",
            "start_index",
            "gr2_ai_planning",
            "slipstream",
            "qualifying_contact_penalty",
            "missed_checkpoints",
            "blue_flags",
            "extended_grid_wave_time",
            "rolling_start",
            "rally",
        ] {
            ensure!(options[key].is_null(), "Checkpoint supplies {key}");
        }
        let mut session = Self::from_checkpoint(Checkpoint::read(path)?, options)?;
        session.metadata.resume_checkpoint = Some(path.to_string_lossy().into_owned());
        Ok(session)
    }
    pub fn from_checkpoint(saved: Checkpoint, options: &Value) -> Result<Self> {
        Self::restore(saved, options, false)
    }
    /// A host's race admission checkpoint. Network peers bind to sources and
    /// compiler, not the target, so a host on another platform wrote it.
    pub fn from_peer_checkpoint(saved: Checkpoint) -> Result<Self> {
        Self::restore(saved, &json!({}), true)
    }
    fn restore(saved: Checkpoint, options: &Value, peer: bool) -> Result<Self> {
        ensure!(
            options["rally"].is_null(),
            "Checkpoint captures rally rules; cannot override them"
        );
        ensure!(
            options["force_object_style"].is_null(),
            "Checkpoint captures object style; cannot override it"
        );
        ensure!(
            options["rolling_start"].is_null(),
            "Checkpoint captures rolling start; cannot override it"
        );
        ensure!(
            options["extended_grid_wave_time"].is_null(),
            "Checkpoint captures extended grid wave time; cannot override it"
        );
        ensure!(
            options["gr2_ai_planning"].is_null(),
            "Checkpoint captures GR2 AI planning; cannot override it"
        );
        ensure!(
            options["slipstream"].is_null(),
            "Checkpoint captures slipstream; cannot override it"
        );
        ensure!(
            options["qualifying_contact_penalty"].is_null(),
            "Checkpoint captures qualifying contact penalty; cannot override it"
        );
        ensure!(
            options["missed_checkpoints"].is_null(),
            "Checkpoint captures the missed-checkpoint rule; cannot override it"
        );
        ensure!(
            options["blue_flags"].is_null(),
            "Checkpoint captures blue flags; cannot override them"
        );
        ensure!(
            saved.schema == SAVE,
            "Incompatible checkpoint; recreate it with this build ({SAVE} required)"
        );
        let checkpoint_sha256 = saved.sha256()?;
        saved.metadata.lighting.validate()?;
        let launch = saved.metadata.launch_options.clone();
        let calibration = launch.calibration;
        if peer {
            ensure!(
                crate::release::same_sources(&saved.build),
                "The host's race was written by another build; peers need the same sources and compiler"
            );
        } else {
            ensure!(
                saved.build == crate::release::IDENTITY,
                "Checkpoint was written by another build; checkpoints resume only in the build that wrote them"
            );
        }
        saved.palette.validate()?;
        saved.settings.validate()?;
        let roster = &saved.metadata.roster;
        let assignment = &saved.metadata.ai_skill_assignment;
        let mut captured_roster = roster.clone();
        // A calibration field is not part of the player's assignment.
        let assigned = if calibration { 1 } else { roster.len() };
        ensure!(
            !calibration
                || (roster.len() > 1
                    && roster[1..].iter().all(Driver::is_ai)
                    && launch.hotlap
                    && launch.qualifying.is_none()),
            "Invalid saved calibration"
        );
        assignment.apply(&mut captured_roster[..assigned])?;
        ensure!(
            captured_roster == *roster,
            "Checkpoint skill allocation differs from roster"
        );
        let participants = roster
            .iter()
            .map(|p| {
                Ok(Participant {
                    id: p.id.clone(),
                    car: Car::decode(&p.definition)?,
                    skill: p.skill,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        assets::car_hd::storage::validate(roster, &saved.metadata.hd_models)?;
        for p in roster {
            ensure!(
                p.is_ai() == p.skill.is_some(),
                "Saved controller identity differs"
            );
        }
        let mut track = Track::decode_with_object_style(&saved.track, launch.force_object_style)?;
        if launch.reverse_track {
            track.reverse()?;
        }
        let qualifying = launch.qualifying;
        if let Some(km) = launch.kilometers {
            let expected = assets::track::kilometer_laps(km, track.ai_track_length())?;
            ensure!(
                launch.minutes.is_none()
                    && saved.laps.map(u32::from) == Some(expected)
                    && launch.laps.map(u32::from) == Some(expected),
                "Invalid saved kilometer race launch"
            );
        } else {
            ensure!(
                launch.kilometers.is_none()
                    && saved.laps.is_none_or(
                        |laps| (1..=999 + u16::from(qualifying.is_some())).contains(&laps)
                    ),
                "Invalid saved race lap target"
            );
        }
        let grid = roster
            .iter()
            .enumerate()
            .map(|(i, entry)| entry.grid_slot_or(i))
            .collect::<Vec<_>>();
        let hotlap = launch.hotlap;
        let mut template = if hotlap {
            World::construct_hotlap(
                &track,
                &participants,
                saved.seed,
                saved.settings,
                saved.laps,
                saved.extended_starting_grid,
                &grid,
            )?
        } else {
            World::construct_with_grid(
                &track,
                &participants,
                saved.seed,
                saved.settings,
                saved.laps,
                StartingGrid {
                    start: saved.start,
                    order: &grid,
                    extended: saved.extended_starting_grid,
                },
            )?
        };
        template.start_in_condition(
            &roster
                .iter()
                .map(|driver| driver.start_condition)
                .collect::<Vec<_>>(),
        )?;
        crate::physics::start_grid::StartGrid::configure(
            &mut template,
            launch.extended_grid_wave_time,
        )?;
        let rally = launch.rally;
        rally.validate()?;
        let staggered_qualifying = launch.staggered_qualifying;
        if launch.solo_qualifying {
            ensure!(
                qualifying.is_some()
                    && hotlap
                    && !staggered_qualifying
                    && !rally.enabled
                    && !launch.network_controllers
                    && !launch.rolling_start,
                "Invalid saved solo qualifying"
            );
            template.isolate_qualifying(false);
        }
        if staggered_qualifying {
            ensure!(
                qualifying.is_some()
                    && hotlap
                    && saved.extended_starting_grid
                    && !rally.enabled
                    && !launch.network_controllers,
                "Invalid saved staggered qualifying"
            );
            crate::physics::start_grid::StartGrid::configure_qualifying(
                &mut template,
                &grid,
                rally,
            )?;
        } else if qualifying.is_some() || calibration {
            crate::physics::rolling_start::RollingStart::configure_flying(
                &mut template,
                &track,
                &grid,
            )?;
        }
        if rally.enabled {
            ensure!(
                saved.start == 0
                    && saved.extended_starting_grid
                    && saved.laps.is_some()
                    && !launch.hotlap
                    && !launch.rolling_start
                    && !launch.network_controllers
                    && launch.qualifying.is_none()
                    && launch.minutes.is_none()
                    && launch.kilometers.is_none(),
                "Invalid saved rally mode"
            );
            crate::physics::start_grid::StartGrid::configure_rally(
                &mut template,
                &grid,
                rally,
                saved.laps.is_some_and(|laps| laps > 1),
            )?;
        }
        if launch.rolling_start {
            ensure!(
                crate::physics::rolling_start::RollingStart::configure(
                    &mut template,
                    &track,
                    &grid
                )?,
                "Captured rolling start does not fit the track"
            );
        }
        let network_controllers = launch.network_controllers;
        if network_controllers {
            ensure!(
                template.skills.iter().all(Option::is_none),
                "Network controllers require human slot identities"
            );
            crate::physics::takeover::validate_routes(&template)?;
        }
        let module = crate::physics::ai_module::AiModule::for_track(&track);
        ensure!(
            launch.ai_module == module,
            "Saved AI module differs from the track format; start a fresh session"
        );
        template.weather = saved.metadata.weather;
        template.weather.validate()?;
        template.weather_seed = saved.metadata.weather_seed;
        template.weather_cycle_ticks = saved.metadata.weather_cycle_ticks;
        template.weather_race_cycles = saved.metadata.weather_race_cycles;
        ensure!(
            template.weather_cycle_ticks >= 3000 && template.weather_race_cycles >= 1,
            "Invalid captured weather cycle duration"
        );
        template.wetness = template
            .weather
            .initial_wetness(template.weather_schedule());
        template.slipstream = launch.slipstream;
        ensure!(
            !hotlap || template.slipstream == crate::physics::slipstream::Slipstream::Off,
            "Invalid saved Hotlap slipstream"
        );
        template.scenery_penalty = launch.qualifying_contact_penalty;
        ensure!(
            qualifying.is_some() || hotlap || template.scenery_penalty == SceneryPenalty::On,
            "Invalid saved collision penalty rule outside qualifying and Hotlap"
        );
        ensure!(
            !launch.blue_flags
                || (!hotlap
                    && !launch.rally.enabled
                    && (saved.laps.is_some() || launch.timed())
                    && template.recovery.gate_count() >= 2),
            "Invalid saved blue flags outside a circuit race"
        );
        ensure!(
            !network_controllers || launch.blue_flags,
            "Saved multiplayer race has no blue flags"
        );
        template.blue_flags = launch
            .blue_flags
            .then(|| crate::physics::blue_flags::BlueFlags::new(template.cars.len()));
        let timed = launch.timed();
        crate::physics::ai_module::select_session(
            &mut template,
            &track,
            module,
            saved.laps.or(timed.then_some(999)),
            network_controllers,
        )?;
        crate::physics::gr2_ai::configure_planning(&mut template, launch.gr2_ai_planning)?;
        crate::physics::gr2_ai::consistency::configure(
            &mut template,
            &roster.iter().map(|p| p.consistency).collect::<Vec<_>>(),
            u64::from(saved.seed),
        )?;
        crate::physics::gr2_ai::aggression::configure(
            &mut template,
            &roster.iter().map(|p| p.aggression).collect::<Vec<_>>(),
        )?;
        if calibration {
            crate::physics::skill_randomisation::configure(
                &mut template,
                crate::physics::skill_randomisation::Variation::Skill(0),
                0,
                None,
                None,
            )?;
        } else {
            configure_skills(
                &mut template,
                assignment,
                roster,
                launch.ai_skill_randomisation,
                saved.metadata.ai_skill_seed,
                !launch.rally.enabled && !launch.network_controllers,
            )?;
        }
        if let Some(q) = qualifying {
            q.validate()?;
            ensure!(
                template.hotlap
                    && saved.laps
                        == (q.distance == crate::settings::QualifyingDistance::Laps)
                            .then_some((q.length + 1) as u16)
                    && launch.laps == saved.laps
                    && launch.minutes
                        == (q.distance == crate::settings::QualifyingDistance::Minutes)
                            .then_some(q.length),
                "Invalid saved qualifying launch"
            );
        }
        ensure!(
            !template.hotlap
                || ((qualifying.is_some() || (saved.laps.is_none() && launch.minutes.is_none()))
                    && launch.kilometers.is_none()
                    && saved.settings.tyre_wear == 0
                    && saved.settings.fuel_use == 0
                    && !saved.settings.damage_enabled()
                    && saved.settings.fuel_mass == 0
                    && !saved.settings.terminal_damage),
            "Invalid saved hotlap rules"
        );
        // Timed races update the AI strategy horizon as time and lap progress
        // change. Restore that horizon only for an explicitly timed launch;
        // ordinary lap/practice saves retain the immutable constructor value.
        if let Some(minutes) = launch.minutes {
            ensure!(
                (1..=999).contains(&minutes) && saved.laps.is_none(),
                "Invalid saved timed race launch"
            );
            let field = saved
                .world
                .get("/world/ai_context/laps")
                .context("Missing saved AI lap horizon")?;
            ensure!(
                field.layout == "integer",
                "Invalid saved AI lap horizon type"
            );
            template.laps = std::str::from_utf8(&field.data)?.parse()?;
            ensure!(template.laps > 0, "Invalid saved AI lap horizon");
        }
        let world = persistence::restore_binary(&template, saved.world)?;
        ensure!(
            world.tick == saved.source_tick
                && saved.metadata.source.track_sha256 == track.course_sha256()
                && saved.metadata.source.track_file_sha256 == assets::sha256(&track.raw)
                && saved.metadata.settings == saved.settings
                && launch.extended_starting_grid == saved.extended_starting_grid,
            "Saved launch identity differs"
        );
        if let Some(c) = &saved.remaining_controls {
            ensure!(c.len() <= 60000, "Saved script too long");
            for frame in c {
                controls(frame, &world.ids)?;
            }
        }
        frame(&world)?;
        let mut metadata = saved.metadata;
        metadata.source_tick = world.tick;
        metadata.checkpoint_sha256 = Some(checkpoint_sha256);
        metadata.initial_fingerprint = Some(persistence::fingerprint(&world)?);
        metadata.initial_state_sha256 = Some(digest(&frame(&world)?)?);
        let palette = if let Some(path) = options["palette"].as_str() {
            Palette::load(Some(path), &[])?
        } else {
            saved.palette
        };
        Ok(Self {
            event_ids: world.ids.clone().into(),
            initial: Arc::new(world.clone()),
            world,
            metadata,
            track: Arc::new(track),
            palette,
            seed: saved.seed,
            start: saved.start,
            laps: saved.laps,
            script: saved.remaining_controls,
            tick: 0,
            generation: 0,
            last_id: 0,
            previous_scene: None,
            diagnostic_evidence: true,
            held_ai: None,
        })
    }
    fn claim_request(&mut self, id: u64, tick: u64, generation: u64) -> Result<()> {
        ensure!(id == self.last_id + 1, "Request IDs must be consecutive");
        self.last_id = id;
        ensure!(
            tick == self.tick && generation == self.generation,
            "Session tick/generation mismatch"
        );
        Ok(())
    }
    /// The `init` request: the launch packet, its payload and the fresh
    /// transport's typed observations.
    pub fn initialize(
        &mut self,
        options: &Value,
    ) -> Result<(Launch, visual::Payload, transport::InitialState)> {
        self.claim_request(1, self.tick, self.generation)?;
        let (launch, payload) = self.launch(options)?;
        Ok((launch, payload, self.initial_state()?))
    }
    /// Observations a fresh transport starts from, without a JSON tree.
    pub fn initial_state(&self) -> Result<transport::InitialState> {
        let scene = self.scene();
        let mut scene_previous = self.previous_scene.clone().unwrap_or_else(|| scene.clone());
        scene_previous.generation = self.generation;
        Ok(transport::InitialState {
            frame: observation::Frame::from_world(&self.world)?,
            material: self.world.material.iter().copied().collect(),
            scene,
            scene_previous,
            particles: particles::Frame::from_records(
                &self.world.particles,
                self.generation,
                self.tick,
            ),
        })
    }
    /// Restart from the initial world as the next generation.
    pub fn reset(&mut self, request: transport::Request) -> Result<transport::InitialState> {
        self.claim(request)?;
        self.world = (*self.initial).clone();
        self.metadata.source_tick = self.world.tick;
        self.metadata.initial_fingerprint = Some(persistence::fingerprint(&self.world)?);
        self.metadata.initial_state_sha256 = Some(digest(&frame(&self.world)?)?);
        self.tick = 0;
        self.generation += 1;
        self.previous_scene = None;
        self.initial_state()
    }
    fn claim(&mut self, request: transport::Request) -> Result<()> {
        self.claim_request(request.id, request.tick, request.generation)
    }
}

#[cfg(test)]
mod peer_checkpoint_tests {
    use super::*;

    /// A lobby host on another platform writes the race admission: a guest
    /// accepts the same sources and compiler on any target, while a saved
    /// checkpoint still resumes only in the build that wrote it.
    #[test]
    fn a_guest_starts_from_a_hosts_checkpoint_written_on_another_target() {
        let root = Path::new(env!("GAME_ROOT"));
        let settings = crate::settings::GameSettings::default();
        let options = json!({
            "track": root.join("assets/tracks/RR/kaward.trk"),
            "car": root.join("assets/cars/RR/ReverseRally.car"),
            "car_name": "Marshal",
            "palette": root.join("assets/palettes/RR/ReverseRally.pal"),
            "no_scenery": true,
            "benchmark_cars": 2,
            "benchmark_skill": 100,
            "benchmark_consumables": settings.consumables,
            "benchmark_recovery": settings.game.recovery,
            "benchmark_lighting": settings.game.lighting,
        });
        let directory = std::env::temp_dir().join(format!("rr-peer-{}", crate::profiles::new_id()));
        std::fs::create_dir(&directory).unwrap();
        let host = Session::new(&options, &directory);
        std::fs::remove_dir_all(&directory).unwrap();
        let host = host.unwrap();
        let other = if crate::release::TARGET == "x86_64-pc-windows-msvc" {
            "x86_64-unknown-linux-gnu"
        } else {
            "x86_64-pc-windows-msvc"
        };
        let mut admission = host.checkpoint().unwrap();
        admission.build = format!("{}/{other}", crate::release::SOURCES);
        let refused = Session::from_checkpoint(admission.clone(), &json!({}))
            .err()
            .unwrap();
        assert!(refused.to_string().contains("another build"), "{refused:#}");
        let guest = Session::from_peer_checkpoint(admission.clone()).unwrap();
        assert_eq!(guest.world.ids, host.world.ids);
        assert_eq!(guest.tick, host.tick);
        let (sources, rustc) = crate::release::SOURCES.split_once('/').unwrap();
        for build in [
            format!("{sources}0/{rustc}/{other}"),
            format!("{sources}/rustc 0.0.0/{other}"),
            crate::release::SOURCES.to_owned(),
            format!("{}/{other}/extra", crate::release::SOURCES),
        ] {
            admission.build = build;
            let refused = Session::from_peer_checkpoint(admission.clone())
                .err()
                .unwrap();
            assert!(refused.to_string().contains("another build"), "{refused:#}");
        }
    }
}

#[cfg(test)]
mod scenario_tests {
    use super::*;
    use std::fs;
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            Self(
                std::env::temp_dir()
                    .join(format!("rr-scenario-{}.json", crate::profiles::new_id())),
            )
        }
        fn read(&self, document: &Value, ids: &[String]) -> Result<(Value, Vec<Value>)> {
            fs::write(&self.0, serde_json::to_vec(document)?)?;
            scenario(&self.0, ids)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    #[test]
    fn scenarios_require_current_schema_and_exact_participant_controls() {
        let fixture = Fixture::new();
        let ids = vec!["Player".to_owned(), "Jukka da Kre".to_owned()];
        let frames = json!([{"Player":[1,0,0,1],"Jukka da Kre":[0,0,0,0]}, {"Player":[0,1,1,0],"Jukka da Kre":[0,0,0,0]}]);
        let current = json!({"schema":"player-controls-v1","frames":frames});
        let (document, decoded) = fixture.read(&current, &ids).unwrap();
        assert_eq!(document, current);
        assert_eq!(json!(decoded), frames);
        for old in [
            json!({"name":"old","tick_hz":100,"steps":[{"ticks":2,"keys":["throttle"]}]}),
            json!({"schema":"other","frames":[]}),
            json!({"frames":[]}),
            json!({"schema":"player-controls-v1"}),
            json!({"schema":"player-controls-v1","frames":[],"steps":[]}),
            json!({"schema":"player-controls-v1","frames":[{"Player":[1,0,0,0]}]}),
            json!({"schema":"player-controls-v1","frames":[{"Player":[2,0,0,0],"Jukka da Kre":[0,0,0,0]}]}),
        ] {
            assert!(fixture.read(&old, &ids).is_err());
        }
        let too_long = json!({"schema":"player-controls-v1","frames":vec![Value::Null;60001]});
        assert!(fixture.read(&too_long, &ids).is_err());
        let example: Value =
            serde_json::from_str(include_str!("../../../settings/scenario.example.json")).unwrap();
        fixture.read(&example, &ids[..1]).unwrap();
    }
}
