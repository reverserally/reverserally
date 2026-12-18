//! Load-time AI probe: the clean lap of each skill in the player's car, and
//! what tyre grip costs it.
//!
//! A throwaway time-trial world drives ghosted, mistake-free AI at spread
//! skills in the target human's car. Their dry flying laps are stored as a
//! `calibration` session: the lap time each skill reaches on this course in
//! this car. Skill-100 cars on worn tyres drive beside them and measure how
//! lap time grows as tyre grip falls; where the round can rain, a second
//! calibration drives skill-100 cars in held water and measures what water
//! costs. The adaptive baseline and the in-race adjustment correct the
//! player's laps by those exponents and read them against the clean laps.
//! Every lap is stored with its sector times, so the in-race adjustment can
//! read the part of a lap the player has driven against the same part. One
//! probe of each kind per course and car; it never touches the session's own
//! world. Car handling and grip are settled, so a new physics version does not
//! probe again.
use crate::assets::{car::Car, track::Track};
use crate::physics::{
    ai_module::{self, AiModule},
    gr2_ai,
    rolling_start::RollingStart,
    start_grid, step,
    tyres::{self, GripSum, LapGrip},
    world::{IDS, Participant, Settings, World},
};
use anyhow::{Result, ensure};

/// Bump when the probe's skills, laps or conditions change, or when AI pace
/// at a given skill changes materially, so courses are probed again.
pub const VERSION: u32 = 7;
/// The whole range a player's pace is read on.
pub const SKILLS: [u8; 10] = [20, 40, 55, 70, 80, 90, 100, 110, 120, 130];
/// Worn cars beside the dry probe's field: a skill it laps fresh, and a raw
/// tyre condition of half or three-quarters worn, grip 0.82 or 0.73. Wear
/// holds: the probe world has none. Spread over the skills players drive
/// like, because one skill's plan may suit worn tyres worse than its
/// neighbours': alone on Aragon skill 100 loses 0.55 where the others lose
/// about 0.33. The median of three sets one such skill aside.
pub const WORN: [(u8, u16); 3] = [(70, 32_768), (90, 16_384), (110, 32_768)];
/// Held water and compound of each of the wet probe's runs: dry tyres on a
/// damp track, wet tyres in rain.
pub const WATER: [(f32, bool); 3] = [(0.2, false), (0.5, true), (1., true)];
/// Skills each wet run drives, each read against its own clean dry lap.
pub const WET_SKILLS: [u8; 3] = [70, 90, 110];
/// Grip this close to fresh dry tyres on dry ground costs a lap nothing
/// measurable.
pub const CLEAN_GRIP: f64 = crate::physics::skill_trim::CLEAN_GRIP as f64 / 10_000.;
/// Full laps wanted from every car after its opening lap. GR2 AI without
/// mistakes repeats its lap within about 1%, its first after the run-up too.
/// GR1 AI does not: alone on Oval its laps spread over 5%, and about one lap
/// in forty runs wide and loses a quarter. Three laps leave a median once such
/// a lap is set aside.
pub fn flying_laps(module: AiModule) -> usize {
    match module {
        AiModule::Gr2 => 1,
        AiModule::Gr1 => 3,
    }
}
/// Gives up on cars that have not finished by then; shorter runs still count.
pub const TICK_LIMIT: u64 = 40_000;
/// A first full lap that began below this share of the speed it ended at was
/// still gathering speed from its start, so it does not count.
const STEADY: f64 = 0.97;

type Point = [f64; 2];

/// Finish and checkpoint gates in driving order, the finish line last.
struct Gates(Vec<[Point; 2]>);

impl Gates {
    fn new(track: &Track) -> Result<Self> {
        let gates: Vec<_> = track
            .checkpoints_world()
            .into_iter()
            .map(|[x1, z1, x2, z2]| [[x1, z1], [x2, z2]])
            .collect();
        ensure!(
            gates.len() >= 2 && gates.iter().all(|[a, b]| a != b),
            "Probe requires at least two track checkpoints"
        );
        Ok(Self(gates))
    }

    /// Fraction of the tick's movement at which it crosses the gate inside
    /// its ends. Arriving on a gate counts; leaving it does not.
    fn crossing(&self, gate: usize, before: Point, after: Point) -> Option<f64> {
        let [a, b] = self.0[gate];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let side = |p: Point| edge[0] * (p[1] - a[1]) - edge[1] * (p[0] - a[0]);
        let (from, to) = (side(before), side(after));
        if !((from < 0. && to >= 0.) || (from > 0. && to <= 0.)) {
            return None;
        }
        let t = from / (from - to);
        let hit = [
            before[0] + (after[0] - before[0]) * t,
            before[1] + (after[1] - before[1]) * t,
        ];
        let along = ((hit[0] - a[0]) * edge[0] + (hit[1] - a[1]) * edge[1])
            / (edge[0] * edge[0] + edge[1] * edge[1]);
        (0. ..=1.).contains(&along).then_some(t)
    }

    /// Advance `next` through every gate crossed in order during this tick,
    /// and through each next gate the car is on where it crossed one, as GR1
    /// collects it. Returns how many gates the current lap took, whether the
    /// finish line, the last of them, completed it, and how many gates of the
    /// next lap followed.
    fn observe(&self, next: &mut usize, before: Point, after: Point) -> (usize, bool, usize) {
        let count = self.0.len();
        let (mut crossed, mut completed, mut ahead, mut earliest) = (0, false, 0, 0.);
        'tick: while let Some(t) = self
            .crossing(*next, before, after)
            .filter(|t| *t >= earliest)
        {
            earliest = t;
            let point = [
                before[0] + (after[0] - before[0]) * t,
                before[1] + (after[1] - before[1]) * t,
            ];
            for _ in 0..count {
                if completed {
                    ahead += 1;
                } else {
                    crossed += 1;
                }
                if *next + 1 == count {
                    *next = 0;
                    completed = true;
                } else {
                    *next += 1;
                }
                if completed && *next + 1 == count {
                    break 'tick;
                }
                let [a, b] = self.0[*next];
                if !crate::assets::track::on_checkpoint([a[0], a[1], b[0], b[1]], point) {
                    continue 'tick;
                }
            }
            break;
        }
        (crossed, completed, ahead)
    }
}

/// One probe car: the skill it drives with and the tyres it is preset with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub skill: u8,
    /// Raw tyre condition; `u16::MAX` is fresh.
    pub condition: u16,
    pub wet: bool,
}

impl Entry {
    fn fresh(skill: u8) -> Self {
        Self {
            skill,
            condition: u16::MAX,
            wet: false,
        }
    }
}

/// Finish-crossing ticks per probe car, starting with the opening lap's end,
/// and the mean tyre grip of each full lap after it.
#[derive(Clone, Debug)]
pub struct Run {
    pub entries: Vec<Entry>,
    /// Global water held through the run.
    pub water: f32,
    pub crossings: Vec<Vec<u64>>,
    pub grip: Vec<Vec<LapGrip>>,
    /// The ticks between each lap's timing lines per car, one entry for
    /// every finish crossing: empty for a lap that missed a line.
    pub sectors: Vec<Vec<Vec<u64>>>,
    pub ticks: u64,
}

/// Drive a probe field at a held global water level. Each car drives alone
/// in its own world, cloned from one whose route was fitted once, so the cars
/// share nothing and run side by side. Fixed-step and independent of system
/// load.
pub fn drive(
    track: &Track,
    car: &Car,
    planning: gr2_ai::Planning,
    wave_time: start_grid::WaveTime,
    entries: &[Entry],
    water: f32,
) -> Result<Run> {
    ensure!((0. ..=1.).contains(&water), "Invalid probe water");
    ensure!(
        (1..=IDS.len()).contains(&entries.len()),
        "Invalid probe field"
    );
    let (template, flying) = field(
        track,
        car,
        planning,
        wave_time,
        &entries[..1],
        Settings::default(),
        true,
    )?;
    let laps = flying_laps(AiModule::for_track(track));
    let cars = crate::parallel::indexed(entries.len(), |index| {
        let mut world = template.clone();
        entries[index].apply(&mut world, 0);
        let (mut crossings, mut grip, mut sectors) =
            lap(&mut world, track, laps, Some(water), flying, |_, _| {})?;
        Ok((
            crossings.remove(0),
            grip.remove(0),
            sectors.remove(0),
            world.tick,
        ))
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let mut run = Run {
        entries: entries.to_vec(),
        water,
        crossings: Vec::new(),
        grip: Vec::new(),
        sectors: Vec::new(),
        ticks: 0,
    };
    for (crossings, grip, sectors, ticks) in cars {
        run.crossings.push(crossings);
        run.grip.push(grip);
        run.sectors.push(sectors);
        run.ticks = run.ticks.max(ticks);
    }
    Ok(run)
}

impl Entry {
    /// This entry's skill and tyres on AI car `slot`, as construction and
    /// `field` leave them.
    fn apply(&self, world: &mut World, slot: usize) {
        world.skills[slot] = Some(self.skill);
        world.cars[slot].state.set_u32(0x4c, u32::from(self.skill));
        world.cars[slot].state.set_u16(0xde, self.condition);
        world.tyres[slot] = tyres::State {
            wet: self.wet,
            service_wet: self.wet,
            hold: 0,
            confirm: 0,
        };
    }
}

/// A ghosted time-trial world of the entries in one car, its AI without
/// driving errors. Qualifying rules: no consumables unless `settings` enable
/// them, so preset tyres keep their condition. With `run_up` every car starts
/// on qualifying's flying run-up where the course allows one, and from the
/// grid otherwise; the flag returned says which.
fn field(
    track: &Track,
    car: &Car,
    planning: gr2_ai::Planning,
    wave_time: start_grid::WaveTime,
    entries: &[Entry],
    settings: Settings,
    run_up: bool,
) -> Result<(World, bool)> {
    ensure!(
        (1..=IDS.len()).contains(&entries.len()),
        "Invalid probe field"
    );
    let participants: Vec<_> = entries
        .iter()
        .enumerate()
        .map(|(slot, entry)| Participant {
            id: IDS[slot].into(),
            car: car.clone(),
            skill: Some(entry.skill),
        })
        .collect();
    let count = participants.len();
    let grid: Vec<usize> = (0..count).collect();
    let mut world = World::construct_hotlap(
        track,
        &participants,
        0,
        settings,
        Some(u16::MAX),
        count > track.grid_slots(),
        &grid,
    )?;
    start_grid::StartGrid::configure(&mut world, wave_time)?;
    // Ghosted cars share the run-up, so nobody waits for a later wave. A
    // course without room for one leaves the world on its grid.
    let flying = run_up && RollingStart::configure_flying(&mut world, track, &grid).is_ok();
    for (slot, entry) in entries.iter().enumerate() {
        entry.apply(&mut world, slot);
    }
    let module = AiModule::for_track(track);
    ai_module::select(&mut world, track, module)?;
    gr2_ai::configure_planning(&mut world, planning)?;
    // Consistency 10 never schedules a driving error.
    gr2_ai::consistency::configure(&mut world, &vec![10; count], 0)?;
    Ok((world, flying))
}

/// Each car's finish crossings, the mean grip of each full lap and the
/// sector ticks of every lap, the opening one included.
type Laps = (Vec<Vec<u64>>, Vec<Vec<LapGrip>>, Vec<Vec<Vec<u64>>>);

/// Drive every car through `laps` full laps after its opening lap, holding
/// the global water where given. A `flying` field crosses the finish line
/// first, ending a partial opening lap. `observe` sees every tick's completed
/// laps.
fn lap(
    world: &mut World,
    track: &Track,
    laps: usize,
    water: Option<f32>,
    flying: bool,
    mut observe: impl FnMut(&mut World, &[u16]),
) -> Result<Laps> {
    let gates = Gates::new(track)?;
    let count = world.cars.len();
    let keys = vec![[false; 4]; count];
    let position = |world: &World, slot: usize| {
        let p = world.cars[slot].state.vec(0x58);
        [f64::from(p[0]), f64::from(p[2])]
    };
    let speed = |world: &World, slot: usize| {
        let v = world.cars[slot].state.vec(0x64);
        v.iter().map(|&c| f64::from(c).powi(2)).sum::<f64>().sqrt()
    };
    let mut next = vec![if flying { gates.0.len() - 1 } else { 0 }; count];
    let mut crossings = vec![Vec::new(); count];
    let mut grip = vec![Vec::new(); count];
    let mut sectors = vec![Vec::new(); count];
    // Ticks of the lines crossed on each car's current lap.
    let mut lines = vec![Vec::new(); count];
    let mut sums = vec![GripSum::default(); count];
    // Each car's speed as its current lap began, and its latest line.
    let mut entry = vec![0.; count];
    let mut progress = vec![0; count];
    let mut stuck = vec![false; count];
    let mut retimed = vec![false; count];
    // The slowest full lap so far: a car that crossed no line in two of them,
    // or in a quarter of the tick limit before any, is stuck, and the run
    // stops waiting for it.
    let mut slowest = None;
    let running = |crossings: &[Vec<u64>], stuck: &[bool], slot: usize| {
        !stuck[slot] && crossings[slot].len() <= laps
    };
    while world.tick < TICK_LIMIT && (0..count).any(|slot| running(&crossings, &stuck, slot)) {
        // The weather would dry the track; the cars still dry a line in it.
        if let Some(water) = water {
            world.wetness = water;
        }
        let before: Vec<Point> = (0..count).map(|slot| position(world, slot)).collect();
        step::advance(world, &keys)?;
        for slot in 0..count {
            if !running(&crossings, &stuck, slot) {
                continue;
            }
            sums[slot].add(tyres::car_grip(world, slot));
            let (crossed, completed, ahead) =
                gates.observe(&mut next[slot], before[slot], position(world, slot));
            if crossed + ahead > 0 {
                progress[slot] = world.tick;
            }
            lines[slot].extend(std::iter::repeat_n(world.tick, crossed));
            if completed {
                // A lap that crossed every line has a time for each sector.
                let start = crossings[slot].last().copied().unwrap_or(0);
                let timed = lines[slot].len() == gates.0.len();
                let mut previous = start;
                let lap: Vec<u64> = std::mem::take(&mut lines[slot])
                    .into_iter()
                    .filter(|_| timed)
                    .map(|line| {
                        let ticks = line - previous;
                        previous = line;
                        ticks
                    })
                    .collect();
                let mean = sums[slot].mean();
                sums[slot] = GripSum::default();
                let now = speed(world, slot);
                if crossings[slot].len() == 1 && !retimed[slot] && entry[slot] < now * STEADY {
                    // Still gathering speed when the line came: this lap
                    // opens the run instead, and the next one is timed.
                    retimed[slot] = true;
                    crossings[slot].clear();
                    sectors[slot].clear();
                } else if let Some(mean) = mean.filter(|_| !crossings[slot].is_empty()) {
                    grip[slot].push(mean);
                    slowest = slowest.max(Some(world.tick - start));
                }
                sectors[slot].push(lap);
                entry[slot] = now;
                crossings[slot].push(world.tick);
                world.cars[slot]
                    .state
                    .set_u16(0xd4, crossings[slot].len() as u16);
            }
            lines[slot].extend(std::iter::repeat_n(world.tick, ahead));
        }
        let patience = slowest.map_or(TICK_LIMIT / 4, |slowest| 2 * slowest);
        for slot in 0..count {
            stuck[slot] |= world.tick - progress[slot] > patience;
        }
        world.leader_lap = crossings.iter().map(Vec::len).max().unwrap_or(0) as u16;
        let completed: Vec<u16> = crossings.iter().map(|c| c.len() as u16).collect();
        observe(world, &completed);
    }
    Ok((crossings, grip, sectors))
}

impl Run {
    /// A car's clean lap, read as the player's pace is: the median of its
    /// full laps within 7% of its fastest, with their mean grip.
    fn pace(&self, slot: usize) -> Option<(f64, LapGrip)> {
        let mut laps: Vec<(u64, LapGrip)> = self.crossings[slot]
            .windows(2)
            .map(|lap| lap[1] - lap[0])
            .zip(self.grip[slot].iter().copied())
            .collect();
        laps.sort_by_key(|lap| lap.0);
        let limit = laps.first()?.0 as f64 * crate::ai_pace::INCIDENT;
        laps.retain(|lap| lap.0 as f64 <= limit);
        let middle = laps.len() / 2;
        let ticks = (laps[(laps.len() - 1) / 2].0 + laps[middle].0) as f64 / 2.;
        let mean = |part: fn(&LapGrip) -> f64| {
            laps.iter().map(|lap| part(&lap.1)).sum::<f64>() / laps.len() as f64
        };
        Some((
            ticks,
            LapGrip {
                tyre: mean(|grip| grip.tyre),
                water: mean(|grip| grip.water),
            },
        ))
    }
}

/// What one car that lost grip implies for `k` in `lap = clean lap ×
/// grip^-k`, from its lap's ratio to its clean lap. None where it lost too
/// little grip to tell.
fn implied(grip: f64, ratio: f64) -> Option<f64> {
    (grip < CLEAN_GRIP && grip > 0. && ratio > 0.).then(|| ratio.ln() / -grip.ln())
}

/// The exponent the cars agree on: the median of what each implies, so one
/// car whose plan suits lost grip unusually well or badly does not move it.
/// Held to 0..=1; None without a car that lost grip.
fn exponent(mut implied: Vec<f64>) -> Option<f64> {
    if implied.is_empty() {
        return None;
    }
    implied.sort_by(f64::total_cmp);
    let middle = implied.len() / 2;
    Some(((implied[(implied.len() - 1) / 2] + implied[middle]) / 2.).clamp(0., 1.))
}

/// One probe and what it measured.
pub struct Calibration {
    pub wet: bool,
    pub runs: Vec<Run>,
    /// The clean dry lap of each of `SKILLS` in ticks: the dry probe's own,
    /// or the ones the wet probe was read against.
    pub paces: Vec<Option<f64>>,
    /// The dry probe's tyre exponent; the wet probe's water exponent.
    pub exponent: Option<f64>,
    /// The tyre exponent the wet probe separated from what water costs.
    pub tyre_exponent: Option<f64>,
}

impl Calibration {
    /// A probe that could not drive: stored without laps, so the course is
    /// not retried each load.
    #[cfg(not(target_arch = "wasm32"))]
    fn failed(wet: bool) -> Self {
        Self {
            wet,
            runs: Vec::new(),
            paces: Vec::new(),
            exponent: None,
            tyre_exponent: None,
        }
    }
}

/// A course and car to probe, under the race rules the probe drives by.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub track: &'a Track,
    pub car: &'a Car,
    /// The SHA-256 of the car's definition, which keys the stored probe.
    pub car_sha256: &'a str,
    pub planning: gr2_ai::Planning,
    pub wave_time: start_grid::WaveTime,
    /// Whether the round can rain, so the wet probe runs too.
    pub can_wet: bool,
}

/// A skill's clean dry lap among the probe's.
fn clean(paces: &[Option<f64>], skill: u8) -> Option<f64> {
    let slot = SKILLS.iter().position(|probed| *probed == skill)?;
    *paces.get(slot)?
}

/// The dry probe: every skill on fresh tyres, and some on worn ones. Each
/// worn car's lap against its skill's fresh one implies a tyre exponent.
pub fn dry(
    track: &Track,
    car: &Car,
    planning: gr2_ai::Planning,
    wave_time: start_grid::WaveTime,
) -> Result<Calibration> {
    let mut entries: Vec<Entry> = SKILLS.map(Entry::fresh).to_vec();
    entries.extend(WORN.map(|(skill, condition)| Entry {
        condition,
        ..Entry::fresh(skill)
    }));
    let run = drive(track, car, planning, wave_time, &entries, 0.)?;
    let paces: Vec<Option<f64>> = (0..SKILLS.len())
        .map(|slot| run.pace(slot).map(|pace| pace.0))
        .collect();
    let exponent = exponent(
        (SKILLS.len()..entries.len())
            .filter_map(|slot| {
                let (ticks, grip) = run.pace(slot)?;
                implied(grip.tyre, ticks / clean(&paces, entries[slot].skill)?)
            })
            .collect(),
    );
    Ok(Calibration {
        wet: false,
        runs: vec![run],
        paces,
        exponent,
        tyre_exponent: None,
    })
}

/// The wet probe: skills on dry tyres on a damp track and on wet tyres in
/// rain, each run in held water, read against the dry probe's clean laps.
/// What the tyre exponent explains of each lap (the wet compound's lower
/// grip) is set aside, and the rest implies a water exponent.
pub fn wet(
    track: &Track,
    car: &Car,
    planning: gr2_ai::Planning,
    wave_time: start_grid::WaveTime,
    paces: &[Option<f64>],
    tyre_exponent: f64,
) -> Result<Calibration> {
    let runs = WATER
        .iter()
        .map(|&(water, wet)| {
            let entries = WET_SKILLS.map(|skill| Entry {
                wet,
                ..Entry::fresh(skill)
            });
            drive(track, car, planning, wave_time, &entries, water)
        })
        .collect::<Result<Vec<_>>>()?;
    let exponent = exponent(
        runs.iter()
            .flat_map(|run| (0..run.entries.len()).map(move |slot| (run, slot)))
            .filter_map(|(run, slot)| {
                let (ticks, grip) = run.pace(slot)?;
                let dry = clean(paces, run.entries[slot].skill)? * grip.tyre.powf(-tyre_exponent);
                implied(grip.water, ticks / dry)
            })
            .collect(),
    );
    Ok(Calibration {
        wet: true,
        runs,
        paces: paces.to_vec(),
        exponent,
        tyre_exponent: Some(tyre_exponent),
    })
}

static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a load is driving a probe right now, for the loading screen.
pub fn running() -> bool {
    RUNNING.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use super::*;
    use crate::lap_database::{Lap, Writer};
    use anyhow::Context;
    use rusqlite::{Connection, OpenFlags};
    use serde_json::json;
    use std::path::Path;

    fn kind(wet: bool) -> &'static str {
        if wet { "wet" } else { "dry" }
    }

    fn open(database: &Path) -> Result<Option<Connection>> {
        if !database.try_exists()? {
            return Ok(None);
        }
        let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.busy_timeout(std::time::Duration::from_secs(1))?;
        let sessions = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='sessions')",
            [],
            |row| row.get::<_, bool>(0),
        )?;
        Ok(sessions.then_some(connection))
    }

    /// Whether this course and car was probed dry or wet, even if the probe
    /// produced no usable laps: a failed course is not retried each load.
    pub fn stored(database: &Path, course: &str, car: &str, wet: bool) -> Result<bool> {
        let Some(connection) = open(database)? else {
            return Ok(false);
        };
        Ok(connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE mode='calibration' AND track_sha256=?1
                AND json_extract(context_json, '$.probe.car_sha256')=?2
                AND json_extract(context_json, '$.probe.version')=?3
                AND json_extract(context_json, '$.probe.kind')=?4)",
            rusqlite::params![course, car, VERSION, kind(wet)],
            |row| row.get(0),
        )?)
    }

    /// The newest dry probe's clean laps and tyre exponent.
    fn measured(
        database: &Path,
        course: &str,
        car: &str,
    ) -> Result<Option<(Vec<Option<f64>>, f64)>> {
        let Some(connection) = open(database)? else {
            return Ok(None);
        };
        let newest: Option<(Option<String>, Option<f64>)> = connection
            .query_row(
                "SELECT json_extract(context_json, '$.probe.paces'),
                    json_extract(context_json, '$.probe.exponent')
                 FROM sessions WHERE mode='calibration' AND track_sha256=?1
                    AND json_extract(context_json, '$.probe.car_sha256')=?2
                    AND json_extract(context_json, '$.probe.version')=?3
                    AND json_extract(context_json, '$.probe.kind')='dry'
                 ORDER BY started_unix_ms DESC, id LIMIT 1",
                rusqlite::params![course, car, VERSION],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map(Some)
            .or_else(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                error => Err(error),
            })?;
        let Some((Some(paces), Some(exponent))) = newest else {
            return Ok(None);
        };
        Ok(Some((serde_json::from_str(&paces)?, exponent)))
    }

    /// Store the probe as a headless calibration session. It is never a
    /// record, ghost or profile statistic; only the adaptive baseline reads
    /// it.
    pub fn store(
        database: &Path,
        track: &Track,
        track_name: &str,
        car: &Car,
        car_sha256: &str,
        physics: crate::release::Version,
        calibration: &Calibration,
    ) -> Result<()> {
        let writer = Writer::open(
            database,
            crate::lap_database::Context {
                session_id: None,
                track_sha256: track.course_sha256(),
                track_name: track_name.into(),
                mode: "calibration".into(),
                track_format: None,
                run_source: "headless".into(),
                resumed: false,
                game_version: None,
                physics: crate::lap_database::Physics::Probe { physics },
                official_record: None,
                lap_start: 0,
                resumed_from: None,
                tick_hz: None,
                traffic: None,
                probe: Some(
                    json!({"version":VERSION,"kind":kind(calibration.wet),"car_sha256":car_sha256,
                    "skills":SKILLS,"worn":WORN,"water":WATER,"wet_skills":WET_SKILLS,
                    "paces":calibration.paces,"exponent":calibration.exponent,
                    "tyre_exponent":calibration.tyre_exponent,
                    "ticks":calibration.runs.iter().map(|run| run.ticks).collect::<Vec<_>>(),
                    "tick_limit":TICK_LIMIT}),
                ),
            },
        )?;
        // Every run's cars take their own slots in the session.
        let mut slot = 0;
        for run in &calibration.runs {
            for (car_slot, crossings) in run.crossings.iter().enumerate() {
                let entry = run.entries[car_slot];
                let label = match (entry.condition, entry.wet) {
                    (u16::MAX, false) if run.water == 0. => format!("Probe {}", entry.skill),
                    _ => format!(
                        "Probe {} {}% {} {:.0}% water",
                        entry.skill,
                        u32::from(entry.condition) * 100 / u32::from(u16::MAX),
                        if entry.wet { "wets" } else { "dries" },
                        run.water * 100.
                    ),
                };
                // The opening lap starts on the grid; the pairs after it are
                // full laps.
                for (number, lap) in crossings.windows(2).enumerate() {
                    writer.record(Lap {
                        weather: Default::default(),
                        participant: crate::session::Driver {
                            id: format!("probe-{slot}"),
                            label: label.clone(),
                            controller: crate::session::metadata::Controller::Ai,
                            skill: Some(entry.skill),
                            car_name: car.name.trim().into(),
                            definition_sha256: car_sha256.into(),
                            ..Default::default()
                        },
                        effective_skill: Some(f64::from(entry.skill)),
                        peak_skill: Some(entry.skill),
                        number: number + 2,
                        start_tick: lap[0],
                        end_tick: lap[1],
                        start_sample_tick: lap[0],
                        start: Default::default(),
                        end: Default::default(),
                        grip: run.grip[car_slot].get(number).copied(),
                        in_lap: false,
                        out_lap: false,
                        service_ticks: 0,
                        pit_stops: 0,
                        partial: false,
                        traffic_samples: 0,
                        traffic_fraction: Some(0.),
                        excursion_ticks: None,
                        sectors: run.sectors[car_slot]
                            .get(number + 1)
                            .cloned()
                            .unwrap_or_default(),
                        trajectory: None,
                    })?;
                }
                slot += 1;
            }
        }
        writer.flush()
    }

    /// Probe once per course and car, and once more in the wet where the
    /// round can rain. Returns whether a probe ran. `physics` is recorded with
    /// the laps for reference only.
    pub fn ensure(
        database: &Path,
        track_name: &str,
        physics: crate::release::Version,
        request: Request<'_>,
    ) -> Result<bool> {
        let Request {
            track,
            car,
            car_sha256,
            planning,
            wave_time,
            can_wet,
        } = request;
        let course = track.course_sha256();
        let mut ran = false;
        let mut probe = |wet: bool, drive: &dyn Fn() -> Result<Calibration>| -> Result<()> {
            if stored(database, &course, car_sha256, wet)? {
                return Ok(());
            }
            RUNNING.store(true, std::sync::atomic::Ordering::Relaxed);
            // A course the probe cannot drive is recorded without laps.
            let calibration = drive().unwrap_or_else(|_| Calibration::failed(wet));
            RUNNING.store(false, std::sync::atomic::Ordering::Relaxed);
            ran = true;
            store(
                database,
                track,
                track_name,
                car,
                car_sha256,
                physics,
                &calibration,
            )
            .context("Cannot store AI probe")
        };
        probe(false, &|| dry(track, car, planning, wave_time))?;
        if can_wet {
            probe(true, &|| {
                let (paces, exponent) = measured(database, &course, car_sha256)?
                    .context("The dry probe measured no tyre exponent")?;
                wet(track, car, planning, wave_time, &paces, exponent)
            })?;
        }
        Ok(ran)
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{ensure, store, stored};

#[cfg(test)]
mod tests {
    use super::*;

    /// The dry probe's field: every skill, then the worn cars.
    fn dry_field(track: &Track, car: &Car) -> Run {
        dry(track, car, Default::default(), Default::default())
            .unwrap()
            .runs
            .remove(0)
    }

    fn gates() -> Gates {
        // A square course driven clockwise: two checkpoints, then the finish.
        Gates(vec![
            [[10., -2.], [10., 2.]],
            [[0., 8.], [0., 12.]],
            [[-10., -2.], [-10., 2.]],
        ])
    }

    #[test]
    fn marshal_laps_derryring_at_every_skill_and_slower_skills_are_slower() {
        let track =
            Track::decode(include_bytes!("../../../assets/tracks/RR/DerryringOvl.trk")).unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .into_iter()
        .find(|car| car.name.trim() == "Marshal")
        .unwrap();
        let run = dry_field(&track, &car);
        assert!(run.ticks < TICK_LIMIT, "{}", run.ticks);
        // Every full lap timed its sectors, which add up to it. The opening
        // run-up crosses the finish line alone.
        for (crossings, sectors) in run.crossings.iter().zip(&run.sectors) {
            assert_eq!(sectors.len(), crossings.len());
            for (lap, sectors) in crossings.windows(2).zip(&sectors[1..]) {
                assert!(sectors.len() >= 2 && sectors.iter().all(|ticks| *ticks > 0));
                assert_eq!(sectors.iter().sum::<u64>(), lap[1] - lap[0]);
            }
        }
        // Each skill's clean lap, read as the estimator reads it.
        let pace: Vec<f64> = (0..SKILLS.len())
            .map(|slot| {
                assert_eq!(run.crossings[slot].len(), 4);
                run.pace(slot).unwrap().0
            })
            .collect();
        println!("PROBE DerryringOvl ticks={} pace={pace:?}", run.ticks);
        // Up to 100 every step is clearly faster; above it nothing is assumed.
        let hundred = SKILLS.iter().position(|skill| *skill == 100).unwrap();
        assert!(
            pace[..=hundred]
                .windows(2)
                .all(|pair| pair[0] > pair[1] * 1.005),
            "{pace:?}"
        );
        assert!(
            pace[hundred..]
                .iter()
                .all(|lap| *lap < pace[hundred] * 1.02),
            "{pace:?}"
        );
        // Fixed-step and seedless: a second run is identical.
        let again = dry_field(&track, &car);
        assert_eq!(again.crossings, run.crossings);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn probes_are_stored_once_per_course_and_car_and_measure_the_response() {
        let track = Track::decode(include_bytes!("../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .into_iter()
        .find(|car| car.name.trim() == "Marshal")
        .unwrap();
        let sha = crate::assets::sha256(&car.definition.raw);
        let course = track.course_sha256();
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let database = directory.join(crate::lap_database::FILE_NAME);
        let probe = |car_sha256: &str, model: &str, can_wet: bool| {
            ensure(
                &database,
                "kaward",
                crate::release::Version::parse(model).unwrap(),
                Request {
                    track: &track,
                    car: &car,
                    car_sha256,
                    planning: Default::default(),
                    wave_time: Default::default(),
                    can_wet,
                },
            )
            .unwrap()
        };
        assert!(!stored(&database, &course, &sha, false).unwrap());
        // A round that cannot rain probes dry only.
        assert!(probe(&sha, "0.5.0", false));
        assert!(stored(&database, &course, &sha, false).unwrap());
        assert!(!stored(&database, &course, &sha, true).unwrap());
        assert!(!probe(&sha, "0.5.0", false), "a stored probe is reused");
        assert!(
            !probe(&sha, "9.0.0", false),
            "handling is settled: a physics version does not probe again"
        );
        assert!(!stored(&database, "other course", &sha, false).unwrap());
        let laps = crate::ai_pace::load(&database, "nobody").unwrap();
        assert_eq!(laps.len(), (SKILLS.len() + WORN.len()) * 3);
        assert!(
            laps.iter()
                .all(|lap| lap.probe.is_some_and(|probe| !probe.wet)
                    && !lap.race
                    && lap.car == sha
                    && lap.grip.is_some_and(|grip| grip.water == 1.))
        );
        // No player laps yet: the probe alone already measures the course.
        let query = crate::ai_pace::Query {
            track: &course,
            car: &sha,
            configured_baseline: 100,
            challenge: crate::ai_skills::Challenge::Balanced,
        };
        let (baseline, resolution) = crate::ai_pace::estimate(&laps, None, &query);
        assert_eq!(baseline, 100);
        assert_eq!(resolution.source, crate::ai_skills::Source::Configured);
        // The stored laps are the course's response around the clean lap at
        // skill 100, and what worn tyres cost it.
        let at = |skill| crate::physics::skill_trim::interpolate(&resolution.response, skill);
        assert_eq!(
            (resolution.reference, at(55), at(100), at(130)),
            (Some(1354), 901, 0, -687)
        );
        assert!(at(0) > at(20) && at(200) < at(130), "{resolution:?}");
        let [Some(tyre), None] = resolution.exponents else {
            panic!("{resolution:?}");
        };
        assert!((300..=600).contains(&tyre), "{tyre}");
        // A round that can rain adds the wet probe once, read against the
        // stored dry one.
        assert!(probe(&sha, "0.5.0", true));
        assert!(stored(&database, &course, &sha, true).unwrap());
        assert!(!probe(&sha, "0.5.0", true));
        let laps = crate::ai_pace::load(&database, "nobody").unwrap();
        let wet: Vec<_> = laps
            .iter()
            .filter(|lap| lap.probe.is_some_and(|probe| probe.wet))
            .collect();
        assert_eq!(wet.len(), WATER.len() * WET_SKILLS.len() * 3);
        assert!(
            wet.iter()
                .all(|lap| lap.grip.is_some_and(|grip| grip.water < 0.99))
        );
        let resolution = crate::ai_pace::estimate(&laps, None, &query).1;
        let [Some(_), Some(water)] = resolution.exponents else {
            panic!("{resolution:?}");
        };
        assert!((200..=900).contains(&water), "{water}");
        assert_eq!(resolution.reference, Some(1354));
        // Another car is a different response.
        assert!(probe("other car", "0.5.0", false));
        let sessions: u32 = rusqlite::Connection::open(&database)
            .unwrap()
            .query_row(
                "SELECT count(*) FROM sessions WHERE mode='calibration' AND run_source='headless'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(sessions, 3);
        // Calibration laps are never records.
        assert!(
            crate::lap_database::records::read_reverse(&database, &course)
                .unwrap()
                .best()
                .is_none()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn worn_tyres_and_water_cost_laps_along_one_exponent_each() {
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .into_iter()
        .find(|car| car.name.trim() == "Marshal")
        .unwrap();
        for (name, bytes) in [
            (
                "kaward",
                &include_bytes!("../../../assets/tracks/RR/kaward.trk")[..],
            ),
            (
                "Aragon",
                &include_bytes!("../../../assets/tracks/RR/Aragon.track")[..],
            ),
        ] {
            let track = Track::decode(bytes).unwrap();
            let dry = dry(&track, &car, Default::default(), Default::default()).unwrap();
            if name == "Aragon" {
                // GR2 AI repeats its lap: every car drives one flying lap
                // within the tick limit, and the lowest skill is slowest.
                let run = &dry.runs[0];
                assert!(run.ticks < TICK_LIMIT, "{}", run.ticks);
                let pace: Vec<u64> = run
                    .crossings
                    .iter()
                    .map(|crossings| {
                        assert_eq!(crossings.len(), 2, "{:?}", run.crossings);
                        crossings[1] - crossings[0]
                    })
                    .collect();
                assert!(pace[0] > pace[6], "{pace:?}");
            }
            let tyre = dry.exponent.unwrap();
            // Half and three-quarters worn cars imply nearly the same
            // exponent: one exponent describes both.
            let run = &dry.runs[0];
            let mut by_wear = [Vec::new(), Vec::new()];
            for slot in SKILLS.len()..run.entries.len() {
                let entry = run.entries[slot];
                let (ticks, grip) = run.pace(slot).unwrap();
                assert_eq!(grip.water, 1.);
                assert!(
                    (grip.tyre - f64::from(tyres::condition_grip(entry.condition))).abs() < 1e-9
                );
                let own = implied(grip.tyre, ticks / clean(&dry.paces, entry.skill).unwrap());
                by_wear[usize::from(entry.condition < 32_768)].push(own.unwrap());
            }
            let [half, worn] = by_wear.map(|implied| exponent(implied).unwrap());
            println!("PROBE {name} tyre={tyre:.3} half={half:.3} worn={worn:.3}");
            assert!((half - worn).abs() < 0.15, "{name}: {half} {worn}");
            assert!((0.25..=0.6).contains(&tyre), "{name}: {tyre}");
            let wet = wet(
                &track,
                &car,
                Default::default(),
                Default::default(),
                &dry.paces,
                tyre,
            )
            .unwrap();
            let water = wet.exponent.unwrap();
            println!("PROBE {name} water={water:.3}");
            // Most wet laps fall within 3% of the two exponents' prediction.
            let mut close = 0;
            for run in &wet.runs {
                for slot in 0..run.entries.len() {
                    let (ticks, grip) = run.pace(slot).unwrap();
                    let predicted = clean(&dry.paces, run.entries[slot].skill).unwrap()
                        * grip.tyre.powf(-tyre)
                        * grip.water.powf(-water);
                    println!(
                        "PROBE {name} water={} {:?} ticks={ticks} grip={grip:?} predicted={predicted:.0}",
                        run.water, run.entries[slot]
                    );
                    close += usize::from((ticks / predicted - 1.).abs() < 0.03);
                    // The line the cars dry keeps some grip.
                    assert!(grip.water < 0.99 && grip.water > 0.4, "{grip:?}");
                }
            }
            assert!(
                close * 4 >= WATER.len() * WET_SKILLS.len() * 3,
                "{name}: {close}"
            );
            assert!((0.2..=0.9).contains(&water), "{name}: {water}");
        }
    }

    #[test]
    fn a_first_gate_over_the_finish_line_opens_the_next_lap() {
        // The first gate lies on the finish line, or within one world unit
        // before or after it.
        for first in [-10., -10.5, -9.5] {
            let gates = Gates(vec![
                [[first, -2.], [first, 2.]],
                [[0., 8.], [0., 12.]],
                [[-10., -2.], [-10., 2.]],
            ]);
            let mut next = 0;
            let mut laps = 0;
            let mut lines = 0;
            let around = [
                [-11., 0.],
                [-10.75, 0.],
                [-10.25, 0.],
                [-9.75, 0.],
                [-8., 0.],
            ];
            let lap = [
                [-8., 0.],
                [12., 0.],
                [12., 10.],
                [-12., 10.],
                [-12., 0.],
                [-11., 0.],
            ];
            for path in [&around[..], &lap, &around, &lap, &around] {
                for step in path.windows(2) {
                    let (crossed, completed, ahead) = gates.observe(&mut next, step[0], step[1]);
                    lines += crossed + ahead;
                    laps += usize::from(completed);
                }
            }
            assert_eq!((next, laps, lines), (1, 2, 7), "first gate at x={first}");
        }
    }

    #[test]
    fn laps_need_every_gate_in_order_inside_its_ends() {
        let gates = gates();
        let mut next = 0;
        let mut laps = 0;
        let drive = |next: &mut usize, laps: &mut usize, path: &[Point]| {
            for step in path.windows(2) {
                *laps += usize::from(gates.observe(next, step[0], step[1]).1);
            }
        };
        // Leaving the grid crosses the finish first: not a lap.
        drive(&mut next, &mut laps, &[[-12., 0.], [-8., 0.]]);
        assert_eq!((next, laps), (0, 0));
        let lap = [
            [-8., 0.],
            [12., 0.],
            [12., 10.],
            [-2., 10.],
            [-12., 10.],
            [-12., 0.],
            [-8., 0.],
        ];
        drive(&mut next, &mut laps, &lap);
        assert_eq!((next, laps), (0, 1));
        // Cutting the second checkpoint leaves the lap open.
        drive(
            &mut next,
            &mut laps,
            &[
                [-8., 0.],
                [12., 0.],
                [12., 20.],
                [-12., 20.],
                [-12., 0.],
                [-8., 0.],
            ],
        );
        assert_eq!((next, laps), (1, 1));
        // Passing outside a gate's ends does not count.
        drive(
            &mut next,
            &mut laps,
            &[[-8., 0.], [-8., 30.], [2., 30.], [2., 10.]],
        );
        assert_eq!((next, laps), (1, 1));
        drive(
            &mut next,
            &mut laps,
            &[[2., 10.], [-12., 10.], [-12., 0.], [-8., 0.]],
        );
        assert_eq!((next, laps), (0, 2));
        // One long tick may cross several gates, but only in driving order.
        let mut next = 0;
        assert_eq!(gates.observe(&mut next, [12., 0.], [8., 0.]), (1, false, 0));
        assert_eq!(next, 1);
        assert!(!gates.observe(&mut next, [8., 0.], [-12., 0.]).1);
        assert_eq!(
            next, 1,
            "the finish before the second checkpoint is ignored"
        );
    }
}
