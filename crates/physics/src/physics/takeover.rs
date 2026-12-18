//! Tick-owned controller changes. Native AI borrows a human car's controller
//! registers for one integration; its physical state and permanent identity stay put.
use super::{records::Vehicle, world::World};
use crate::physics::controls::Drive;
use anyhow::{Result, ensure};

/// At least two plan-view points, each differing from the next around the loop.
fn distinct_loop<T: PartialEq>(len: usize, point: impl Fn(usize) -> T) -> bool {
    len >= 2 && (0..len).all(|i| point(i) != point((i + 1) % len))
}

pub fn has_racing_line(world: &World) -> bool {
    distinct_loop(world.ai_racing.len(), |i| {
        let p = world.ai_racing[i];
        [p[0], p[2]]
    })
}

/// [`has_racing_line`] for the world `track` would build, without building it.
/// GR1 positions scale both raw axes by one positive factor, so raw points
/// differ exactly when their world points do.
pub fn track_has_racing_line(track: &crate::assets::track::Track) -> bool {
    match &track.gr2 {
        Some(g) => {
            let route = super::world::gr2_route(&g.racing, true);
            distinct_loop(route.len(), |i| route[i])
        }
        None => distinct_loop(track.ai_line.len(), |i| track.ai_line[i]),
    }
}

pub fn validate_routes(world: &World) -> Result<()> {
    ensure!(
        has_racing_line(world),
        "Multiplayer AI requires a valid racing line"
    );
    if (world.settings.fuel_use > 0 || world.settings.damage_enabled())
        && world.ai_pit.len() >= 2
        && !world.pits.is_empty()
    {
        ensure!(
            world
                .ai_pit
                .windows(2)
                .all(|p| p[0][0] != p[1][0] || p[0][2] != p[1][2])
                && u64::from(world.settings.fuel_use) * u64::from(world.track_length) <= 65536,
            "Multiplayer AI requires usable pits and a reachable fuel strategy"
        );
    }
    Ok(())
}

pub const HUMAN: u8 = 0;
pub const AI: u8 = 1;
pub const PAUSED: u8 = 2;
pub const PAUSE_SKILL: u8 = 70;
pub const PAUSE_SPEED: f32 = 18.;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Driver {
    pub mode: u8,
    pub changed_at: u64,
    pub assisted: bool,
    pub ghost: bool,
    pub(super) route: u8,
    cursor: [u8; 32],
    prefix: [u8; 32],
    counter: [u8; 4],
}

/// Squared plan-view distance from `position` to the segment from `a` to `b`.
fn segment_distance(a: [f32; 3], b: [f32; 3], position: [f32; 3]) -> f32 {
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    let t = (((position[0] - a[0]) * dx + (position[2] - a[2]) * dz) / (dx * dx + dz * dz))
        .clamp(0., 1.);
    (position[0] - a[0] - t * dx).powi(2) + (position[2] - a[2] - t * dz).powi(2)
}

impl Driver {
    /// Start on the nearest authored segment, retaining pit service. A car
    /// nearer the pit line than the racing line follows the lane to its exit
    /// instead of steering for the racing line across the pit wall.
    fn begin(&mut self, slot: usize, world: &World) {
        let position = world.cars[slot].state.vec(0x58);
        let racing = |i: usize| {
            let a = world.ai_racing[(i + world.ai_racing.len() - 1) % world.ai_racing.len()];
            segment_distance(a, world.ai_racing[i], position)
        };
        let closest = (0..world.ai_racing.len())
            .min_by(|&a, &b| racing(a).total_cmp(&racing(b)))
            .unwrap_or(0);
        let pit_line = world.ai_pit.len() >= 2
            && world
                .ai_pit
                .windows(2)
                .all(|p| p[0][0] != p[1][0] || p[0][2] != p[1][2]);
        self.counter = [0; 4];
        self.prefix = [0; 32];
        self.cursor = [0; 32];
        self.cursor[28..32].copy_from_slice(&100u32.to_le_bytes());
        self.route = world
            .pits
            .iter()
            .position(|p| super::pits::owner(p) == Some(slot))
            .or_else(|| {
                world
                    .pit_traffic
                    .as_ref()
                    .and_then(|p| p.service(slot))
                    .map(|s| s.crew)
            })
            .filter(|_| pit_line)
            .map_or(0, |crew| (crew + 3) as u8);
        let mut cursor = if self.route == 0 { closest } else { 0 };
        if self.route == 0 && pit_line && world.gr2_ai.is_none() {
            // Native route 2 follows the pit line from its cursor, then
            // rejoins at the authored exit. GR2 AI follows its own lane.
            let lane = (1..world.ai_pit.len())
                .map(|i| {
                    (
                        i,
                        segment_distance(world.ai_pit[i - 1], world.ai_pit[i], position),
                    )
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, distance)) = lane
                && !world.ai_racing.is_empty()
                && distance < racing(closest)
            {
                self.route = 2;
                cursor = index;
            }
        }
        self.cursor[24..28].copy_from_slice(&(cursor as u32).to_le_bytes());
    }
}

// The finish flag is race-owned and captured with the car. Keep network mode
// and assistance history independent of the post-race controller.
pub fn cooling_down(world: &World, slot: usize) -> bool {
    world.skills[slot].is_none() && world.cars[slot].state.raw[2] == 2
}

#[derive(Clone, Debug, PartialEq)]
pub struct Takeover(pub Vec<Driver>);
impl Takeover {
    pub fn begin(&mut self, slot: usize, world: &World) {
        self.0[slot].begin(slot, world);
    }

    pub fn begin_cooldown(world: &mut World, slot: usize) {
        if world.takeover.0[slot].mode == HUMAN {
            let mut driver = world.takeover.0[slot].clone();
            driver.begin(slot, world);
            let position = world.cars[slot].state.vec(0x58);
            if let Some(ai) = &mut world.gr2_ai {
                let racing = if slot == 0 {
                    &ai.route
                } else {
                    &ai.other_routes[slot - 1]
                };
                let lane = ai.pits.get(slot);
                match usize::from(driver.route).checked_sub(3) {
                    Some(crew) => match lane {
                        Some(route) => ai.drivers[slot].pit.resume_service(route, crew),
                        None => driver.route = 0,
                    },
                    None => {
                        if let Some(exit) = lane.and_then(|route| {
                            ai.drivers[slot].pit.lane_exit(route, racing, position)
                        }) {
                            ai.drivers[slot].pit = exit;
                        }
                    }
                }
            }
            world.takeover.0[slot] = driver;
        }
        world.cars[slot].state.raw[1] = 0;
        world.cars[slot].state.raw[2] = 2;
    }

    pub fn validate(&self, world: &World) -> Result<()> {
        for (slot, driver) in self.0.iter().enumerate() {
            ensure!(
                driver.mode == HUMAN || world.skills[slot].is_none(),
                "Takeover driver identity differs"
            );
            if !driver.assisted && !cooling_down(world, slot) {
                continue;
            }
            let count = if driver.route == 0 {
                world.ai_racing.len()
            } else {
                world.ai_pit.len()
            };
            let cursor = u32::from_le_bytes(driver.cursor[24..28].try_into().unwrap()) as usize;
            ensure!(
                driver.route as usize <= world.pits.len() + 2 && cursor < count,
                "Invalid takeover AI route/cursor"
            );
        }
        Ok(())
    }
    pub fn new(count: usize) -> Self {
        let mut driver = Driver::default();
        driver.cursor[28..32].copy_from_slice(&100u32.to_le_bytes());
        Self(vec![driver; count])
    }
    pub fn modes(&self) -> Vec<u8> {
        self.0.iter().map(|d| d.mode).collect()
    }
    pub fn apply(&mut self, modes: &[u8], tick: u64) -> Result<()> {
        ensure!(
            modes.len() == self.0.len() && modes.iter().all(|&m| m <= PAUSED),
            "Invalid controller roster"
        );
        for (driver, &mode) in self.0.iter_mut().zip(modes) {
            if driver.mode != mode {
                driver.mode = mode;
                driver.changed_at = tick;
                driver.assisted |= mode != HUMAN;
                driver.ghost |= mode == PAUSED;
            }
        }
        Ok(())
    }
    pub fn observe(&mut self, cars: &[Vehicle]) {
        for (slot, driver) in self.0.iter_mut().enumerate() {
            if driver.ghost
                && driver.mode != PAUSED
                && cars.iter().enumerate().all(|(other, car)| {
                    slot == other || super::start_grid::separated(&cars[slot], car)
                })
            {
                driver.ghost = false;
            }
        }
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.usize(self.0.len());
        for d in &self.0 {
            out.0.push(d.mode);
            out.u64(d.changed_at);
            out.bool(d.assisted);
            out.bool(d.ghost);
            out.0.push(d.route);
            out.0.extend(d.cursor);
            out.0.extend(d.prefix);
            out.0.extend(d.counter);
        }
        out.0
    }
    pub fn from_state_bytes(bytes: &[u8], count: usize, tick: u64) -> Result<Self> {
        let mut input = super::state_bytes::Reader::new(bytes);
        ensure!(
            input.count(80)? == count && count <= 24,
            "Invalid controller count"
        );
        let mut drivers = Vec::with_capacity(count);
        for _ in 0..count {
            let d = Driver {
                mode: input.bytes::<1>()?[0],
                changed_at: input.u64()?,
                assisted: input.bool()?,
                ghost: input.bool()?,
                route: input.bytes::<1>()?[0],
                cursor: input.bytes()?,
                prefix: input.bytes()?,
                counter: input.bytes()?,
            };
            ensure!(
                d.mode <= PAUSED
                    && d.changed_at <= tick
                    && (d.mode == HUMAN || d.assisted)
                    && (d.mode != PAUSED || d.ghost)
                    && (!d.ghost || d.assisted),
                "Invalid controller state"
            );
            drivers.push(d);
        }
        input.finish()?;
        Ok(Self(drivers))
    }
}

pub(super) fn advance(
    world: &mut World,
    keys: &[impl Copy + Into<Drive>],
    recorded: Option<&[Option<super::step::Decision>]>,
    evidence: bool,
    held: Option<&[Option<(i32, f64)>]>,
) -> Result<super::step::Events> {
    let controlled =
        |slot: usize| world.takeover.0[slot].mode != HUMAN || cooling_down(world, slot);
    if !(0..world.cars.len()).any(controlled) {
        world.takeover.observe(&world.cars);
        let result = super::step::advance_native(world, keys, recorded, evidence, held);
        world.takeover.observe(&world.cars);
        return result;
    }
    ensure!(keys.len() == world.cars.len(), "One input per car required");
    let skills = world.skills.clone();
    let mut bindings = Vec::new();
    let mut keys: Vec<Drive> = keys.iter().copied().map(Into::into).collect();
    world.takeover.observe(&world.cars);
    for (slot, skill) in skills.iter().enumerate() {
        if world.takeover.0[slot].mode == HUMAN && !cooling_down(world, slot) {
            continue;
        }
        ensure!(skill.is_none(), "Takeover requires a human identity");
        let driver = &world.takeover.0[slot];
        let car = &mut world.cars[slot];
        bindings.push((
            slot,
            car.state.raw[1],
            car.state.raw[2] == 2,
            car.state.raw[12..16].to_vec(),
            car.state.raw[0x18..0x58].to_vec(),
        ));
        car.state.raw[1] = driver.route;
        car.state.raw[12..16].copy_from_slice(&driver.counter);
        car.state.raw[0x18..0x38].copy_from_slice(&driver.prefix);
        car.state.raw[0x38..0x58].copy_from_slice(&driver.cursor);
        car.state.raw[0x48..0x4c].fill(0);
        let skill = if driver.mode == PAUSED && car.state.raw[2] != 2 {
            PAUSE_SKILL
        } else {
            100
        };
        car.state.set_u32(0x4c, u32::from(skill));
        world.skills[slot] = Some(skill);
        keys[slot] = Drive::default();
    }
    let result = super::step::advance_native(world, &keys, recorded, evidence, held);
    for (slot, hold, finished, counter, identity) in bindings {
        let car = &mut world.cars[slot];
        let driver = &mut world.takeover.0[slot];
        driver.route = car.state.raw[1];
        driver.counter.copy_from_slice(&car.state.raw[12..16]);
        driver.prefix.copy_from_slice(&car.state.raw[0x18..0x38]);
        driver.cursor.copy_from_slice(&car.state.raw[0x38..0x58]);
        car.state.raw[1] = hold;
        if finished {
            car.state.raw[2] = 2;
        }
        car.state.raw[12..16].copy_from_slice(&counter);
        car.state.raw[0x18..0x58].copy_from_slice(&identity);
        world.ai_applied[slot] = None;
    }
    world.skills = skills;
    world.takeover.observe(&world.cars);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{car, track::Track};
    use crate::physics::world::{IDS, Participant, Settings};

    fn world(track: &Track) -> World {
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let human = Participant {
            id: IDS[0].into(),
            car,
            skill: None,
        };
        World::construct(track, &[human], 1, Settings::default(), 0, Some(3), false).unwrap()
    }

    #[test]
    fn a_car_finishing_in_the_pit_lane_follows_it_to_the_exit() {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let mut world = world(&track);
        let racing = |world: &World, p: [f32; 3]| {
            (0..world.ai_racing.len())
                .map(|i| {
                    let a =
                        world.ai_racing[(i + world.ai_racing.len() - 1) % world.ai_racing.len()];
                    segment_distance(a, world.ai_racing[i], p)
                })
                .fold(f32::INFINITY, f32::min)
        };
        let (index, point) = (1..world.ai_pit.len())
            .map(|i| {
                let (a, b) = (world.ai_pit[i - 1], world.ai_pit[i]);
                (
                    i,
                    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.],
                )
            })
            .find(|&(_, p)| racing(&world, p) > 16.)
            .expect("a pit lane point away from the racing line");
        world.cars[0].state.set_vec(0x58, point);
        Takeover::begin_cooldown(&mut world, 0);
        let driver = &world.takeover.0[0];
        assert_eq!(driver.route, 2);
        assert_eq!(
            u32::from_le_bytes(driver.cursor[24..28].try_into().unwrap()),
            index as u32
        );
        world.takeover.validate(&world).unwrap();

        let mut world = self::world(&track);
        let on_track = world.ai_racing[world.ai_racing.len() / 2];
        world.cars[0].state.set_vec(0x58, on_track);
        Takeover::begin_cooldown(&mut world, 0);
        assert_eq!(world.takeover.0[0].route, 0, "a car on track keeps racing");
    }

    #[test]
    fn track_racing_line_matches_the_world_it_builds() {
        for bytes in [
            &include_bytes!("../../../../assets/tracks/RR/kaward.trk")[..],
            &include_bytes!("../../../../assets/tracks/RR/Aragon.track")[..],
        ] {
            let mut track = Track::decode(bytes).unwrap();
            assert!(track_has_racing_line(&track));
            assert!(has_racing_line(&world(&track)));
            // A loop of one repeated point is no route, nor is a missing one.
            for route in [vec![[300, 300]; 3], Vec::new()] {
                track.ai_line = route.clone();
                if let Some(g) = &mut track.gr2 {
                    g.racing = route.iter().map(|p| p.map(|v| f32::from(v) / 8.)).collect();
                }
                assert!(!track_has_racing_line(&track));
                assert!(!has_racing_line(&world(&track)));
            }
        }
    }
}
