//! Disposable editor simulations. Native physics only; no files, records or settings writes.
use super::Document;
use crate::{
    assets::{car::Car, track::Track},
    physics::{
        ai_module::{self, AiModule},
        rolling_start::RollingStart,
        step,
        world::{Participant, Settings, World},
    },
};
use anyhow::{Result, ensure};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

pub const MAX_CARS: usize = 8;
const MAX_LAP_TICKS: u64 = 60_000; // Ten simulated minutes without a completed lap.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reset {
    #[default]
    Start,
    Node(usize),
}

#[derive(Clone)]
pub struct Driver {
    pub id: u64,
    pub car: Arc<Car>,
    pub skill: u8,
    pub reset: Reset,
    pub reset_serial: u64,
}

#[derive(Clone)]
pub struct Request {
    pub document: Document,
    pub drivers: Vec<Driver>,
}

#[derive(Clone, Debug)]
pub struct Pose {
    pub id: u64,
    pub position: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

pub enum Update {
    Live {
        generation: u64,
        poses: Vec<Pose>,
        errors: Vec<(u64, String)>,
    },
    Estimate {
        generation: u64,
        id: u64,
        result: std::result::Result<f64, String>,
    },
}

#[derive(Default)]
struct Mailbox {
    pending: Mutex<Option<(u64, Request)>>,
    generation: AtomicU64,
    stop: AtomicBool,
}
impl Mailbox {
    fn obsolete(&self, generation: u64) -> bool {
        self.stop.load(Ordering::Relaxed) || self.generation.load(Ordering::Relaxed) != generation
    }
    fn take(&self) -> Option<(u64, Request)> {
        self.pending.lock().unwrap().take()
    }
}

/// Latest-request mailbox bounds memory during rapid edits. Workers never hold
/// the mailbox lock during decoding, preparation or physics integration.
pub struct Worker {
    mailbox: Arc<Mailbox>,
    pub updates: Mutex<Receiver<Update>>,
    pub generation: u64,
}
impl Worker {
    pub fn new(estimates: bool) -> Self {
        let mailbox = Arc::new(Mailbox::default());
        let (sender, receiver) = mpsc::sync_channel(16);
        let shared = mailbox.clone();
        thread::spawn(move || {
            if estimates {
                estimate_worker(shared, sender);
            } else {
                live_worker(shared, sender);
            }
        });
        Self {
            mailbox,
            updates: Mutex::new(receiver),
            generation: 0,
        }
    }
    pub fn submit(&mut self, request: Request) {
        self.generation += 1;
        self.mailbox
            .generation
            .store(self.generation, Ordering::Relaxed);
        *self.mailbox.pending.lock().unwrap() = Some((self.generation, request));
    }
    pub fn cancel(&mut self) {
        self.generation += 1;
        self.mailbox
            .generation
            .store(self.generation, Ordering::Relaxed);
        *self.mailbox.pending.lock().unwrap() = None;
    }
    pub fn drain(&self) -> Vec<Update> {
        self.updates.lock().unwrap().try_iter().collect()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.mailbox.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone)]
struct Running {
    driver: Driver,
    world: World,
}
impl Running {
    fn new(track: &Track, document: &Document, driver: &Driver, reset: Reset) -> Result<Self> {
        ensure!(driver.skill <= 200, "AI skill must be 0–200");
        let mut track = track.clone();
        if let Reset::Node(index) = reset {
            document.start_on_node(&mut track, index)?;
        }
        let participant = Participant {
            id: "Player".into(),
            car: (*driver.car).clone(),
            skill: Some(driver.skill),
        };
        let mut world = World::construct_hotlap(
            &track,
            &[participant],
            0,
            Settings::default(),
            None,
            false,
            &[0],
        )?;
        // GR1 documents race with the GR1 driver, as the game does.
        ai_module::select(&mut world, &track, AiModule::for_track(&track))?;
        Ok(Self {
            driver: driver.clone(),
            world,
        })
    }
    /// An estimate's car: from the start, on qualifying's flying run-up where
    /// the course allows one, so no full opening lap is needed. The flag
    /// says whether it starts on one.
    fn estimating(track: &Track, document: &Document, driver: &Driver) -> Result<(Self, bool)> {
        let mut car = Self::new(track, document, driver, Reset::Start)?;
        // The fitted route does not depend on where the car starts.
        let flying = RollingStart::configure_flying(&mut car.world, track, &[0]).is_ok();
        Ok((car, flying))
    }
    fn step(&mut self) -> Result<()> {
        step::advance(&mut self.world, &[[false; 4]])
    }
    fn pose(&self) -> Pose {
        let state = &self.world.cars[0].state;
        Pose {
            id: self.driver.id,
            position: state.vec(0x58),
            axes: [state.vec(0x7c), state.vec(0x88), state.vec(0x94)],
        }
    }
}

fn decode(request: &Request) -> Result<Track> {
    ensure!(
        request.drivers.len() <= MAX_CARS,
        "At most eight editor cars can be active"
    );
    Track::decode(&request.document.encode()?)
}

struct LiveBuild {
    track: Option<Track>,
    cars: Vec<Running>,
    errors: Vec<(u64, String)>,
}

fn rebuild(
    request: &Request,
    cached: Option<&Track>,
    changed: bool,
    running: &[Running],
    cancelled: impl Fn() -> bool,
) -> Result<LiveBuild> {
    ensure!(
        request.drivers.len() <= MAX_CARS,
        "At most eight editor cars can be active"
    );
    let changed = changed || cached.is_none();
    let replacement = if changed {
        Some(decode(request)?)
    } else {
        None
    };
    let course = replacement.as_ref().or(cached).unwrap();
    let mut cars = Vec::new();
    let mut errors = Vec::new();
    // Prepare transactionally: rapid edits must not discard cars whose
    // replacement context has not yet been built. Each car can fail independently.
    for driver in &request.drivers {
        ensure!(!cancelled(), "Simulation superseded");
        let previous = running.iter().find(|c| c.driver.id == driver.id);
        let reset = previous.is_none_or(|c| c.driver.reset_serial != driver.reset_serial);
        if !changed && !reset {
            cars.push(previous.unwrap().clone());
            continue;
        }
        match Running::new(
            course,
            &request.document,
            driver,
            if reset { driver.reset } else { Reset::Start },
        ) {
            Ok(mut car) => {
                if !reset && let Some(previous) = previous {
                    car.world.cars = previous.world.cars.clone();
                    car.world.tick = previous.world.tick;
                    car.world.rng = previous.world.rng.clone();
                }
                cars.push(car);
            }
            Err(error) => errors.push((driver.id, error.to_string())),
        }
    }
    Ok(LiveBuild {
        track: replacement,
        cars,
        errors,
    })
}

fn live_worker(mailbox: Arc<Mailbox>, sender: mpsc::SyncSender<Update>) {
    let mut generation = 0;
    let mut document: Option<Document> = None;
    let mut track = None;
    let mut running: Vec<Running> = Vec::new();
    let mut errors = Vec::new();
    let mut next_tick = Instant::now();
    let mut next_frame = Instant::now();
    while !mailbox.stop.load(Ordering::Relaxed) {
        if let Some((version, request)) = mailbox.take() {
            let changed = document
                .as_ref()
                .is_none_or(|d| !d.same_content(&request.document));
            let prepared = rebuild(&request, track.as_ref(), changed, &running, || {
                mailbox.obsolete(version)
            });
            if mailbox.obsolete(version) {
                continue;
            }
            generation = version;
            errors.clear();
            match prepared {
                Ok(prepared) => {
                    if let Some(replacement) = prepared.track {
                        track = Some(replacement);
                    }
                    document = Some(request.document);
                    running = prepared.cars;
                    errors = prepared.errors;
                }
                Err(error) => {
                    errors = request
                        .drivers
                        .iter()
                        .map(|d| (d.id, error.to_string()))
                        .collect();
                    running.clear();
                    track = None;
                    document = None;
                }
            }
            next_tick = Instant::now();
        }
        if mailbox.obsolete(generation) {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        let now = Instant::now();
        if now >= next_tick {
            running.retain_mut(|car| match car.step() {
                Ok(()) => true,
                Err(error) => {
                    errors.push((car.driver.id, error.to_string()));
                    false
                }
            });
            next_tick += Duration::from_millis(10);
            // Never accumulate an unbounded catch-up backlog after heavy preparation.
            if now.saturating_duration_since(next_tick) > Duration::from_millis(100) {
                next_tick = now;
            }
        }
        if now >= next_frame {
            let _ = sender.try_send(Update::Live {
                generation,
                poses: running.iter().map(Running::pose).collect(),
                errors: errors.clone(),
            });
            next_frame = now + Duration::from_millis(16);
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Ordered swept gates, with the opening partial or standing lap discarded.
struct Laps {
    gates: Vec<[f64; 4]>,
    next: usize,
    finish: Option<u64>,
    flying: Vec<u64>,
}
impl Laps {
    /// A `flying` car crosses the finish line first, which opens its laps.
    fn new(track: &Track, flying: bool) -> Result<Self> {
        let gates = track.checkpoints_world();
        ensure!(
            gates.len() >= 2,
            "Lap estimates require checkpoints and a finish line"
        );
        ensure!(
            gates.iter().all(|g| g[..2] != g[2..]),
            "A checkpoint has zero width"
        );
        Ok(Self {
            next: if flying { gates.len() - 1 } else { 0 },
            gates,
            finish: None,
            flying: Vec::new(),
        })
    }
    fn observe(&mut self, tick: u64, before: [f32; 3], after: [f32; 3]) {
        let before = [f64::from(before[0]), f64::from(before[2])];
        let after = [f64::from(after[0]), f64::from(after[2])];
        let mut hits: Vec<_> = self
            .gates
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                let edge = [g[2] - g[0], g[3] - g[1]];
                let side = |p: [f64; 2]| edge[0] * (p[1] - g[1]) - edge[1] * (p[0] - g[0]);
                let (a, b) = (side(before), side(after));
                if !((a < 0. && b >= 0.) || (a > 0. && b <= 0.)) {
                    return None;
                }
                let t = a / (a - b);
                let hit = [
                    before[0] + (after[0] - before[0]) * t - g[0],
                    before[1] + (after[1] - before[1]) * t - g[1],
                ];
                let u =
                    (hit[0] * edge[0] + hit[1] * edge[1]) / (edge[0] * edge[0] + edge[1] * edge[1]);
                (0. ..=1.).contains(&u).then_some((i, t))
            })
            .collect();
        hits.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (i, _) in hits {
            if i != self.next {
                continue;
            }
            self.next += 1;
            if self.next == self.gates.len() {
                self.next = 0;
                if let Some(last) = self.finish {
                    self.flying.push(tick - last);
                }
                self.finish = Some(tick);
            }
        }
    }
    fn average(&self) -> Option<f64> {
        (self.flying.len() >= 3).then(|| self.flying[..3].iter().sum::<u64>() as f64 / 300.)
    }
}

fn estimate_worker(mailbox: Arc<Mailbox>, sender: mpsc::SyncSender<Update>) {
    while !mailbox.stop.load(Ordering::Relaxed) {
        let Some((generation, request)) = mailbox.take() else {
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        let track = decode(&request);
        // Each car drives alone, so the cars run side by side, and each result
        // is sent as soon as it is ready.
        let disconnected = AtomicBool::new(false);
        crate::parallel::indexed(request.drivers.len(), |index| {
            let driver = &request.drivers[index];
            if mailbox.obsolete(generation) || disconnected.load(Ordering::Relaxed) {
                return;
            }
            let result = match &track {
                Ok(track) => estimate(track, &request.document, driver, || {
                    mailbox.obsolete(generation)
                }),
                Err(error) => Err(anyhow::anyhow!(error.to_string())),
            };
            if mailbox.obsolete(generation) {
                return;
            }
            let mut update = Update::Estimate {
                generation,
                id: driver.id,
                result: result.map_err(|e| e.to_string()),
            };
            // Retain completed results even while a native dialog suspends UI polling.
            loop {
                match sender.try_send(update) {
                    Ok(()) => break,
                    Err(mpsc::TrySendError::Full(pending)) => {
                        if mailbox.obsolete(generation) {
                            break;
                        }
                        update = pending;
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        disconnected.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            }
        });
        if disconnected.load(Ordering::Relaxed) {
            return;
        }
    }
}

fn estimate(
    track: &Track,
    document: &Document,
    driver: &Driver,
    cancelled: impl Fn() -> bool,
) -> Result<f64> {
    let (mut car, flying) = Running::estimating(track, document, driver)?;
    let mut laps = Laps::new(track, flying)?;
    loop {
        ensure!(!cancelled(), "Estimate superseded");
        let before = car.pose().position;
        car.step()?;
        laps.observe(car.world.tick, before, car.pose().position);
        if let Some(average) = laps.average() {
            return Ok(average);
        }
        ensure!(
            car.world.tick - laps.finish.unwrap_or(0) < MAX_LAP_TICKS,
            "No valid lap within ten simulated minutes; check AI line and checkpoints"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track_editor::Layer;
    fn fixture() -> (Document, Track, Driver) {
        let root = std::path::Path::new(env!("GAME_ROOT"));
        let document = Document::open(&root.join("assets/tracks/RR/Aragon.track")).unwrap();
        let track = Track::decode(&document.encode().unwrap()).unwrap();
        let pack = std::fs::read(root.join("assets/cars/RR/ReverseRally.car")).unwrap();
        let car = crate::assets::car::decode_pack(&pack).unwrap().remove(0);
        (
            document,
            track,
            Driver {
                id: 1,
                car: Arc::new(car),
                skill: 100,
                reset: Reset::Start,
                reset_serial: 0,
            },
        )
    }
    #[test]
    fn native_reset_uses_node_position_heading_and_independent_worlds() {
        let (document, track, driver) = fixture();
        let mut a = Running::new(&track, &document, &driver, Reset::Node(3)).unwrap();
        let mut b = Running::new(&track, &document, &driver, Reset::Node(3)).unwrap();
        let r = document.record(Layer::Racing, 3);
        let pose = a.pose();
        let (ground, up) = a
            .world
            .heightmap
            .query([r.values[0], 0., r.values[1]])
            .unwrap();
        let height = driver.car.definition.get(0x14);
        let expected: [f32; 3] = std::array::from_fn(|i| ground[i] + up[i] * height);
        assert_eq!(pose.position, expected);
        let angle = r.values[2].to_radians();
        assert!(pose.axes[2][0] * angle.sin() + pose.axes[2][2] * angle.cos() > 0.95);
        assert!(a.world.hotlap);
        assert_eq!(a.world.cars.len(), 1);
        for _ in 0..100 {
            a.step().unwrap();
            b.step().unwrap();
        }
        assert_eq!(a.world.cars[0], b.world.cars[0]);
        assert_ne!(a.pose().position, pose.position);
        assert!(Running::new(&track, &document, &driver, Reset::Node(usize::MAX)).is_err());
    }
    #[test]
    fn native_estimate_completes_three_flying_laps_and_supports_cancellation() {
        let (document, track, driver) = fixture();
        let average = estimate(&track, &document, &driver, || false).unwrap();
        assert!(
            (2. ..120.).contains(&average),
            "unexpected lap time {average}"
        );
        assert!(estimate(&track, &document, &driver, || true).is_err());
    }
    #[test]
    fn gr1_documents_race_the_gr1_driver_from_point_nodes() {
        let (_, _, driver) = fixture();
        let root = std::path::Path::new(env!("GAME_ROOT"));
        let document =
            Document::decode_trk(&std::fs::read(root.join("assets/tracks/RR/kaward.trk")).unwrap())
                .unwrap();
        let track = Track::decode(&document.encode().unwrap()).unwrap();
        let car = Running::new(&track, &document, &driver, Reset::Start).unwrap();
        assert!(car.world.gr2_ai.is_none(), "GR1 tracks use the GR1 driver");
        // A node reset faces the next node, since GR1 nodes carry no heading.
        let car = Running::new(&track, &document, &driver, Reset::Node(3)).unwrap();
        let [a, b] = [3, 4].map(|i| document.record(Layer::Racing, i).values);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dz);
        let axes = car.pose().axes;
        assert!((axes[2][0] * dx + axes[2][2] * dz) / length > 0.95);
        let average = estimate(&track, &document, &driver, || false).unwrap();
        assert!(
            (2. ..120.).contains(&average),
            "unexpected lap time {average}"
        );
    }
    #[test]
    fn rebuilding_preserves_motion_and_isolates_failed_or_superseded_cars() {
        let (document, track, driver) = fixture();
        let mut original = Running::new(&track, &document, &driver, Reset::Start).unwrap();
        for _ in 0..25 {
            original.step().unwrap();
        }
        let before = original.world.cars[0].clone();
        let mut invalid = driver.clone();
        invalid.id = 2;
        invalid.reset = Reset::Node(usize::MAX);
        let request = Request {
            document,
            drivers: vec![driver, invalid],
        };
        let running = vec![original];
        assert!(rebuild(&request, Some(&track), true, &running, || true).is_err());
        assert_eq!(running[0].world.cars[0], before);
        let built = rebuild(&request, Some(&track), true, &running, || false).unwrap();
        assert_eq!(built.cars.len(), 1);
        assert_eq!(built.cars[0].world.cars[0], before);
        assert_eq!(built.cars[0].world.tick, 25);
        assert_eq!(built.errors.len(), 1);
        assert_eq!(built.errors[0].0, 2);
        // A failed decode must be recoverable even when undo returns to the cached document.
        assert!(
            rebuild(&request, None, false, &running, || false)
                .unwrap()
                .track
                .is_some()
        );
    }
    #[test]
    fn flying_average_excludes_opening_lap_and_requires_ordered_gates() {
        let mut laps = Laps {
            gates: vec![[10., -5., 10., 5.], [20., -5., 20., 5.]],
            next: 0,
            finish: None,
            flying: vec![],
        };
        let cross =
            |laps: &mut Laps, tick, x: f32| laps.observe(tick, [x - 1., 0., 0.], [x + 1., 0., 0.]);
        cross(&mut laps, 10, 20.); // Finish without checkpoint is ignored.
        assert!(laps.finish.is_none());
        for (a, b) in [(100, 300), (400, 900), (1000, 1800), (2000, 3000)] {
            cross(&mut laps, a, 10.);
            cross(&mut laps, b, 20.);
        }
        assert_eq!(laps.flying, vec![600, 900, 1200]);
        assert_eq!(laps.average(), Some(9.));
    }
    #[test]
    fn newest_request_replaces_pending_and_cancels_old_work() {
        let (_, receiver) = mpsc::channel();
        let mut worker = Worker {
            mailbox: Arc::new(Mailbox::default()),
            updates: Mutex::new(receiver),
            generation: 0,
        };
        let document = Document::create(&super::super::NewTrack::default()).unwrap();
        worker.submit(Request {
            document: document.clone(),
            drivers: vec![],
        });
        worker.submit(Request {
            document,
            drivers: vec![],
        });
        assert!(worker.mailbox.obsolete(1));
        assert!(!worker.mailbox.obsolete(2));
        assert_eq!(worker.mailbox.take().unwrap().0, 2);
        assert!(worker.mailbox.take().is_none());
        worker.cancel();
        assert!(worker.mailbox.obsolete(2));
    }
}
