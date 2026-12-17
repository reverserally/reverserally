//! Deterministic departure waves. Waiting cars belong to the roster but do not simulate.
use super::records::Vehicle;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// Seconds in tenths, serialized as seconds and integrated as exact fixed ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct WaveTime(u16);

impl Default for WaveTime {
    fn default() -> Self {
        Self(21)
    }
}

impl TryFrom<f64> for WaveTime {
    type Error = anyhow::Error;

    fn try_from(seconds: f64) -> Result<Self> {
        let tenths = seconds * 10.;
        ensure!(
            seconds.is_finite()
                && (0. ..=3.).contains(&seconds)
                && (tenths - tenths.round()).abs() < 1e-9,
            "Extended grid wave time must be 0..3 seconds in 0.1-second steps"
        );
        Ok(Self(tenths.round() as u16))
    }
}

impl From<WaveTime> for f64 {
    fn from(time: WaveTime) -> Self {
        f64::from(time.0) / 10.
    }
}

impl WaveTime {
    /// The longest time settings offer, which also caps Auto.
    pub const MAX: Self = Self(30);

    pub fn ticks(self) -> u64 {
        u64::from(self.0) * 10
    }

    /// The shortest offered time that lasts at least `ticks`, from 0.1 s up
    /// to [`Self::MAX`].
    pub fn covering(ticks: u64) -> Self {
        Self(ticks.div_ceil(10).clamp(1, Self::MAX.0.into()) as u16)
    }
}

/// The wave time settings choose: Auto measures one for each race as its
/// field drives off the grid (see [`super::wave_timing`]); otherwise a fixed
/// time. Saved as `"auto"` or as seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "serde_json::Value", into = "serde_json::Value")]
pub enum WaveChoice {
    #[default]
    Auto,
    Fixed(WaveTime),
}

impl WaveChoice {
    pub fn fixed(self) -> Option<WaveTime> {
        match self {
            Self::Auto => None,
            Self::Fixed(time) => Some(time),
        }
    }
}

impl TryFrom<serde_json::Value> for WaveChoice {
    type Error = anyhow::Error;

    fn try_from(value: serde_json::Value) -> Result<Self> {
        match value {
            serde_json::Value::String(name) if name == "auto" => Ok(Self::Auto),
            serde_json::Value::Number(seconds) => Ok(Self::Fixed(WaveTime::try_from(
                seconds.as_f64().unwrap_or(f64::NAN),
            )?)),
            _ => anyhow::bail!(
                "Extended grid wave time must be \"auto\" or 0..3 seconds in 0.1-second steps"
            ),
        }
    }
}

impl From<WaveChoice> for serde_json::Value {
    fn from(choice: WaveChoice) -> Self {
        match choice {
            WaveChoice::Auto => "auto".into(),
            WaveChoice::Fixed(time) => f64::from(time).into(),
        }
    }
}

const COUNTDOWN_TICKS: u64 = 210;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveCountdown {
    pub started_at_tick: u64,
    pub wave: usize,
}

pub(super) fn separated(a: &Vehicle, b: &Vehicle) -> bool {
    use super::math::{cross, sub, xyz};
    let axes_a = [a.basis(0), a.basis(1), a.basis(2)];
    let axes_b = [b.basis(0), b.basis(1), b.basis(2)];
    let delta = sub(a.state.vec(0x58), b.state.vec(0x58));
    let gap = |axis| {
        let length = xyz(axis, axis).sqrt();
        if length < 1e-6 {
            return false;
        }
        let extent = |car: &Vehicle, axes: &[[f32; 3]; 3]| {
            [0x10, 0x14, 0x18]
                .into_iter()
                .enumerate()
                .map(|(i, o)| xyz(axis, axes[i]).abs() * car.param(o))
                .sum::<f32>()
        };
        xyz(delta, axis).abs() > extent(a, &axes_a) + extent(b, &axes_b) + 0.25 * length
    };
    // Separating axes for the actual oriented body boxes, with a small gap.
    // A bounding sphere would keep adjacent lanes ghosted unnecessarily.
    (0..3).any(|i| {
        gap(cross(axes_a[(i + 1) % 3], axes_a[(i + 2) % 3]))
            || gap(cross(axes_b[(i + 1) % 3], axes_b[(i + 2) % 3]))
    }) || axes_a
        .into_iter()
        .any(|x| axes_b.into_iter().any(|y| gap(cross(x, y))))
}

// Conservative swept body boxes in the starter's axes. This only predicts
// translation for one second; it does not advance physics or an AI controller.
fn rear_collision_imminent(starter: &Vehicle, traffic: &Vehicle) -> bool {
    use super::math::{sub, xyz};
    let delta = sub(traffic.state.vec(0x58), starter.state.vec(0x58));
    let velocity = sub(traffic.state.vec(0x64), starter.state.vec(0x64));
    let forward = starter.basis(2);
    if xyz(delta, forward) >= 0. || xyz(velocity, forward) <= 0. {
        return false;
    }
    let mut enter = 0_f32;
    let mut leave = 1_f32;
    for axis in (0..3).map(|i| starter.basis(i)) {
        let extent = |car: &Vehicle| {
            [0x10, 0x14, 0x18]
                .into_iter()
                .enumerate()
                .map(|(i, offset)| xyz(axis, car.basis(i)).abs() * car.param(offset))
                .sum::<f32>()
        };
        let radius = extent(starter) + extent(traffic) + 0.25 * xyz(axis, axis).sqrt();
        let distance = xyz(delta, axis);
        let speed = xyz(velocity, axis);
        if speed.abs() < 1e-6 {
            if distance.abs() > radius {
                return false;
            }
        } else {
            let a = (-radius - distance) / speed;
            let b = (radius - distance) / speed;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                return false;
            }
        }
    }
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartGrid {
    pub rally: bool,
    pub collision_free: bool,
    pub finished_at: Vec<Option<u64>>,
    order: Vec<usize>,
    slots_per_wave: usize,
    wave_time: WaveTime,
    pub released: usize,
    pub wave_tick: u64,
    pub ghost: Vec<bool>,
    rear_guarded: Vec<bool>,
    pub released_at: Vec<Option<u64>>,
    pub countdown: Option<WaveCountdown>,
    pub rolling: Option<super::rolling_start::RollingStart>,
}

impl StartGrid {
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.bool(self.rally);
        out.bool(self.collision_free);
        out.usize(self.slots_per_wave);
        out.usize(self.released);
        out.u64(self.wave_tick);
        out.bool(self.countdown.is_some());
        out.u64(self.countdown.map_or(0, |c| c.started_at_tick));
        out.usize(self.countdown.map_or(0, |c| c.wave));
        out.u64(self.wave_time.ticks());
        out.usize(self.order.len());
        for (slot, &order) in self.order.iter().enumerate() {
            out.usize(order);
            out.bool(self.ghost[slot]);
            out.optional_u64(self.released_at[slot]);
            out.optional_u64(self.finished_at[slot]);
            out.bool(self.rear_guarded[slot]);
        }
        out.bool(self.rolling.is_some());
        if let Some(rolling) = &self.rolling {
            rolling.write(&mut out);
        }
        out.0
    }
    pub fn from_state_bytes(bytes: &[u8]) -> Result<Self> {
        let mut input = super::state_bytes::Reader::new(bytes);
        let rally = input.bool()?;
        let collision_free = input.bool()?;
        ensure!(
            !collision_free || rally,
            "Invalid collision-free departure mode"
        );
        let slots_per_wave = input.usize()?;
        ensure!(
            if rally {
                slots_per_wave == 1
            } else {
                (6..=8).contains(&slots_per_wave)
            },
            "Invalid departure wave size"
        );
        let released = input.usize()?;
        let wave_tick = input.u64()?;
        let present = input.bool()?;
        let started_at_tick = input.u64()?;
        let wave = input.usize()?;
        let wave_ticks = input.u64()?;
        ensure!(
            if rally {
                (100..=2000).contains(&wave_ticks) && wave_ticks.is_multiple_of(100)
            } else {
                wave_ticks <= 300 && wave_ticks.is_multiple_of(10)
            },
            "Invalid departure wave time"
        );
        let wave_time = WaveTime((wave_ticks / 10) as u16);
        ensure!(
            present || (started_at_tick == 0 && wave == 0),
            "Nonzero absent countdown"
        );
        let count = input.count(28)?;
        ensure!(count <= 24, "Invalid departure roster count");
        let mut grid = Self {
            rally,
            collision_free,
            finished_at: Vec::with_capacity(count),
            order: Vec::with_capacity(count),
            slots_per_wave,
            wave_time,
            released,
            wave_tick,
            ghost: Vec::with_capacity(count),
            rear_guarded: Vec::with_capacity(count),
            released_at: Vec::with_capacity(count),
            countdown: present.then_some(WaveCountdown {
                started_at_tick,
                wave,
            }),
            rolling: None,
        };
        for _ in 0..count {
            grid.order.push(input.usize()?);
            grid.ghost.push(input.bool()?);
            grid.released_at.push(input.optional_u64()?);
            grid.finished_at.push(input.optional_u64()?);
            grid.rear_guarded.push(input.bool()?);
        }
        if input.bool()? {
            grid.rolling = Some(super::rolling_start::RollingStart::read(&mut input)?);
        }
        input.finish()?;
        Ok(grid)
    }

    pub fn new(slots: &[usize], slots_per_wave: usize, wave_time: WaveTime) -> Self {
        let mut grid = Self {
            rally: false,
            collision_free: false,
            finished_at: vec![None; slots.len()],
            order: (0..slots.len()).collect(),
            slots_per_wave,
            wave_time,
            released: if wave_time.ticks() == 0 {
                slots.len()
            } else {
                slots_per_wave
            },
            wave_tick: 0,
            ghost: vec![true; slots.len()],
            rear_guarded: vec![false; slots.len()],
            released_at: slots
                .iter()
                .map(|&slot| (slot < slots_per_wave || wave_time.ticks() == 0).then_some(0))
                .collect(),
            countdown: (wave_time.ticks() > 0 && slots.len() > slots_per_wave).then_some(
                WaveCountdown {
                    started_at_tick: 0,
                    wave: 2,
                },
            ),
            rolling: None,
        };
        grid.order.sort_by_key(|&i| slots[i]);
        grid
    }

    /// Configure a fresh world before its first observation or integration tick.
    pub fn configure(world: &mut super::world::World, wave_time: WaveTime) -> Result<()> {
        ensure!(
            world.tick == 0,
            "Cannot change wave time after session start"
        );
        if let Some(grid) = &mut world.start_grid {
            let mut slots = vec![0; grid.order.len()];
            for (rank, &slot) in grid.order.iter().enumerate() {
                slots[slot] = rank;
            }
            *grid = Self::new(&slots, grid.slots_per_wave, wave_time);
            grid.observe(
                0,
                &world.cars,
                world.pit_traffic.as_ref().map(|p| p.ghost.as_slice()),
            );
        }
        Ok(())
    }

    pub fn waiting(&self, slot: usize) -> bool {
        !self.order[..self.released].contains(&slot)
    }

    pub fn rally_countdown_ticks(&self) -> u64 {
        self.wave_time.ticks().min(COUNTDOWN_TICKS)
    }

    pub fn removed(&self, slot: usize, tick: u64) -> bool {
        self.rally && self.finished_at[slot].is_some_and(|t| tick.saturating_sub(t) >= 300)
    }

    /// Place individual starters at authored pole before AI initialization.
    /// Capture collision rules independently of the mutable AI lap horizon.
    pub fn configure_rally(
        world: &mut super::world::World,
        slots: &[usize],
        settings: crate::settings::RallySettings,
        collision_free: bool,
    ) -> Result<()> {
        settings.validate()?;
        ensure!(
            world.tick == 0,
            "Individual departures require a fresh session"
        );
        let pole = slots
            .iter()
            .position(|&rank| rank == 0)
            .ok_or_else(|| anyhow::anyhow!("Missing rally pole"))?;
        let position = world.cars[pole].state.vec(0x58);
        let forward = world.cars[pole].basis(2);
        for car in &mut world.cars {
            super::world::place_vehicle(car, position, forward, &world.heightmap)?;
        }
        let mut grid = Self::new(slots, 1, WaveTime((settings.interval_ticks() / 10) as u16));
        grid.rally = true;
        grid.collision_free = collision_free;
        world.start_grid = Some(grid);
        Ok(())
    }

    /// Alternate authored slots one and two in captured grid order.
    pub fn configure_qualifying(
        world: &mut super::world::World,
        slots: &[usize],
        settings: crate::settings::RallySettings,
    ) -> Result<()> {
        Self::configure_rally(world, slots, settings, true)?;
        for (i, &rank) in slots.iter().enumerate() {
            let start = &world.objects[rank % 2];
            super::world::place_vehicle(
                &mut world.cars[i],
                start.vec(4),
                start.vec(16),
                &world.heightmap,
            )?;
            let p = world.cars[i].state.vec(0x58);
            world.cars[i].state.raw[0xd8] = u8::from(crate::pit_limits::active(
                &world.limiter_polygons,
                [p[0], p[2]],
                [p[0], p[2]],
            ));
        }
        Ok(())
    }

    pub fn release_tick(&self, slot: usize) -> u64 {
        self.order
            .iter()
            .position(|&i| i == slot)
            .expect("admitted roster") as u64
            * self.wave_time.ticks()
    }

    pub fn validate_recorded_order(&self, count: usize) -> Result<()> {
        let mut order = self.order.clone();
        order.sort_unstable();
        ensure!(
            order == (0..count).collect::<Vec<_>>(),
            "Invalid recorded departure order"
        );
        Ok(())
    }

    pub fn observe(&mut self, tick: u64, cars: &[Vehicle], pit_ghost: Option<&[bool]>) {
        // Restore in grid order against solid cars only. An overlapping group
        // can release one car without making two cars solid inside each other.
        for rank in 0..self.released {
            let i = self.order[rank];
            if self.removed(i, tick) {
                self.ghost[i] = true;
                continue;
            }
            if !self.ghost[i] {
                continue;
            }
            if self.rear_guarded[i]
                && (tick.saturating_sub(self.released_at[i].expect("released rear guard")) < 100
                    || self.order[..rank / self.slots_per_wave * self.slots_per_wave]
                        .iter()
                        .any(|&j| {
                            !pit_ghost.is_some_and(|p| p[j])
                                && rear_collision_imminent(&cars[i], &cars[j])
                        }))
            {
                continue;
            }
            let clear = self.order[..self.released].iter().all(|&j| {
                if i == j || self.ghost[j] || pit_ghost.is_some_and(|p| p[j]) {
                    return true;
                }
                separated(&cars[i], &cars[j])
            });
            if clear {
                self.ghost[i] = false;
                self.rear_guarded[i] = false;
            }
        }
        if self
            .countdown
            .is_some_and(|c| tick - c.started_at_tick >= self.wave_time.ticks())
        {
            self.release_next(tick, cars, pit_ghost);
        }
    }

    /// Release the next waiting wave on `tick` and start the countdown to
    /// the one after it.
    pub(super) fn release_next(&mut self, tick: u64, cars: &[Vehicle], pit_ghost: Option<&[bool]>) {
        let previous = self.released;
        self.released = (previous + self.slots_per_wave).min(cars.len());
        // All cars already occupy their grid pose. Test each released car
        // against earlier solid cars, including earlier in this same wave.
        for rank in previous..self.released {
            let i = self.order[rank];
            self.released_at[i] = Some(tick);
            self.rear_guarded[i] = !self.rally
                && self.order[..previous].iter().any(|&j| {
                    !pit_ghost.is_some_and(|p| p[j]) && rear_collision_imminent(&cars[i], &cars[j])
                });
            self.ghost[i] = self.rear_guarded[i]
                || self.order[..rank].iter().any(|&j| {
                    !self.ghost[j]
                        && !pit_ghost.is_some_and(|p| p[j])
                        && !separated(&cars[i], &cars[j])
                });
        }
        self.wave_tick = tick;
        // The next sequence begins on the same tick as this release.
        self.countdown = (self.released < cars.len()).then_some(WaveCountdown {
            started_at_tick: tick,
            wave: self.released / self.slots_per_wave + 1,
        });
    }

    /// The released cars, in grid order.
    pub(super) fn released_cars(&self) -> &[usize] {
        &self.order[..self.released]
    }

    /// Whether car `j` is driving off the next wave's grid slots: in front of
    /// every car waiting in that wave and clear of its body box.
    pub(super) fn past_next_wave(&self, j: usize, cars: &[Vehicle]) -> bool {
        use super::math::{sub, xyz};
        let next =
            &self.order[self.released..(self.released + self.slots_per_wave).min(self.order.len())];
        next.iter().all(|&i| {
            let ahead = sub(cars[j].state.vec(0x58), cars[i].state.vec(0x58));
            xyz(ahead, cars[i].basis(2)) > 0. && separated(&cars[i], &cars[j])
        })
    }

    pub fn validate(&self, template: &Self, tick: u64) -> Result<()> {
        ensure!(
            self.order == template.order
                && self.rally == template.rally
                && self.collision_free == template.collision_free
                && self.slots_per_wave == template.slots_per_wave
                && self.wave_time == template.wave_time,
            "Saved departure order differs"
        );
        let n = template.ghost.len();
        ensure!(
            self.released_at.len() == n
                && self.finished_at.len() == n
                && self
                    .finished_at
                    .iter()
                    .enumerate()
                    .all(|(i, t)| t.is_none_or(|t| self.rally
                        && self.released_at[i].is_some_and(|s| s <= t)
                        && t <= tick))
                && self.ghost.len() == n
                && self.rear_guarded.len() == n
                && self
                    .rear_guarded
                    .iter()
                    .enumerate()
                    .all(|(i, &guarded)| !guarded
                        || (!self.rally
                            && self.rolling.is_none()
                            && self.ghost[i]
                            && self.released_at[i].is_some_and(|at| at > 0 && at <= tick)))
                && self.released >= self.slots_per_wave.min(n)
                && self.released <= n
                && (self.released == n || self.released.is_multiple_of(self.slots_per_wave))
                && self.wave_tick <= tick
                && (self.released > self.slots_per_wave || self.wave_tick == 0)
                && (0..n).all(|i| {
                    if self.waiting(i) {
                        self.ghost[i] && self.released_at[i].is_none()
                    } else {
                        self.released_at[i].is_some_and(|s| s <= tick)
                    }
                })
                && self.countdown.is_some() == (self.released < n)
                && self.countdown.is_none_or(|c| self.released < n
                    && c.wave == self.released / self.slots_per_wave + 1
                    && c.started_at_tick == self.wave_tick
                    && c.started_at_tick <= tick
                    && tick - c.started_at_tick < self.wave_time.ticks()),
            "Invalid saved departure state"
        );
        match (&self.rolling, &template.rolling) {
            (Some(rolling), Some(original)) => {
                rolling.validate(original, tick)?;
                ensure!(
                    self.released == n
                        && self.wave_time.ticks() == 0
                        && self.wave_tick == 0
                        && self.ghost.iter().all(|g| !g)
                        && self.released_at.iter().all(|t| *t == Some(0)),
                    "Invalid rolling departure state"
                );
            }
            (None, None) => {}
            _ => anyhow::bail!("Saved rolling start mode differs"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::records::{CarRecord, Definition};

    #[test]
    fn configurable_wave_times_release_at_exact_ticks_and_restore() {
        for tenths in 0..=30 {
            let time = WaveTime::try_from(f64::from(tenths) / 10.).unwrap();
            for slots_per_wave in [6, 8] {
                let (_, cars) = fixture(24, true);
                let slots: Vec<_> = (0..24).rev().collect();
                let template = StartGrid::new(&slots, slots_per_wave, time);
                let mut grid = template.clone();
                for tick in 0..=time.ticks() * 3 + 1 {
                    if tick > 0 {
                        grid.observe(tick, &cars, None);
                    }
                    let released = if time.ticks() == 0 {
                        24
                    } else {
                        (slots_per_wave * (1 + (tick / time.ticks()) as usize)).min(24)
                    };
                    assert_eq!(grid.released, released);
                    for (rank, &slot) in grid.order.iter().enumerate() {
                        let release_tick = rank as u64 / slots_per_wave as u64 * time.ticks();
                        assert_eq!(
                            grid.released_at[slot],
                            (release_tick <= tick).then_some(release_tick)
                        );
                    }
                    grid = StartGrid::from_state_bytes(&grid.state_bytes()).unwrap();
                    grid.validate(&template, tick).unwrap();
                }
                let other = StartGrid::new(&slots, slots_per_wave, WaveTime((time.0 + 1) % 31));
                assert!(grid.validate(&other, time.ticks() * 3 + 1).is_err());
            }
        }
    }

    #[test]
    fn wave_choices_save_auto_or_seconds_and_round_measured_ticks_up() {
        use serde_json::json;
        for tenths in 0..=30 {
            let value = json!(f64::from(tenths) / 10.);
            let choice: WaveChoice = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(choice, WaveChoice::Fixed(WaveTime(tenths)));
            assert_eq!(choice.fixed().unwrap().ticks(), u64::from(tenths) * 10);
            assert_eq!(serde_json::to_value(choice).unwrap(), value);
        }
        assert_eq!(
            serde_json::from_value::<WaveChoice>(json!(3)).unwrap(),
            WaveChoice::Fixed(WaveTime::MAX)
        );
        assert_eq!(
            serde_json::from_value::<WaveChoice>(json!("auto")).unwrap(),
            WaveChoice::Auto
        );
        assert_eq!(serde_json::to_value(WaveChoice::Auto).unwrap(), "auto");
        assert_eq!(WaveChoice::default(), WaveChoice::Auto);
        for invalid in [
            json!("Auto"),
            json!("2.1"),
            json!(0.25),
            json!(3.1),
            json!(-1),
            json!(null),
        ] {
            assert!(serde_json::from_value::<WaveChoice>(invalid).is_err());
        }
        for (ticks, tenths) in [
            (0, 1),
            (1, 1),
            (10, 1),
            (11, 2),
            (150, 15),
            (299, 30),
            (900, 30),
        ] {
            assert_eq!(WaveTime::covering(ticks), WaveTime(tenths), "{ticks}");
        }
    }

    #[test]
    fn the_next_wave_is_clear_once_every_released_car_is_ahead_of_its_slots() {
        // Two waves of six reuse one file of slots, 8 m apart along +z, which
        // every car faces; the slot furthest along +z is the front one.
        let (mut grid, mut cars) = fixture(12, false);
        let front = cars[11].state.get(0x60);
        assert_eq!(grid.released_cars(), [0, 1, 2, 3, 4, 5]);
        assert!(
            (0..6).all(|j| !grid.past_next_wave(j, &cars)),
            "the first wave sits on the slots"
        );
        cars[0].state.set(0x60, front + 10.);
        assert!(grid.past_next_wave(0, &cars));
        // Ahead of most of the next wave, but behind its front two cars.
        cars[0].state.set(0x60, front - 10.);
        assert!(!grid.past_next_wave(0, &cars));
        // Its centre is ahead, but its body box still overlaps the front slot.
        cars[0].state.set(0x60, front + 3.);
        assert!(!grid.past_next_wave(0, &cars));
        grid.release_next(150, &cars, None);
        assert_eq!(
            (grid.released, grid.wave_tick, grid.countdown),
            (12, 150, None)
        );
    }

    fn fixture(count: usize, reversed: bool) -> (StartGrid, Vec<Vehicle>) {
        let slots: Vec<_> = (0..count)
            .map(|i| if reversed { count - 1 - i } else { i })
            .collect();
        let cars = slots
            .iter()
            .map(|slot| {
                let mut car = Vehicle {
                    state: CarRecord::default(),
                    definition: Definition::default(),
                };
                car.definition.set(0x18, 2.);
                car.definition.set(0x10, 1.);
                car.definition.set(0x14, 1.);
                car.state.set_vec(0x7c, [1., 0., 0.]);
                car.state.set_vec(0x88, [0., 1., 0.]);
                car.state.set_vec(0x94, [0., 0., 1.]);
                car.state.set_vec(0x58, [0., 0., (slot % 6) as f32 * 8.]);
                car
            })
            .collect();
        (StartGrid::new(&slots, 6, WaveTime::default()), cars)
    }

    #[test]
    fn consecutive_countdowns_release_partial_and_full_waves_without_departure() {
        for count in [7, 10, 12, 13, 19, 24] {
            for reversed in [false, true] {
                let (mut grid, cars) = fixture(count, reversed);
                let template = grid.clone();
                let size = grid.state_bytes().len();
                grid.validate(&template, 0).unwrap();
                for tick in 1..=630 {
                    // Round-trip saves through every light and release boundary.
                    let bytes = grid.state_bytes();
                    assert_eq!(bytes.len(), size);
                    let restored = StartGrid::from_state_bytes(&bytes).unwrap();
                    assert_eq!(restored.state_bytes(), bytes);
                    grid = restored;
                    grid.observe(tick, &cars, None);
                    let released = (6 + (tick / COUNTDOWN_TICKS) as usize * 6).min(count);
                    assert_eq!(grid.released, released);
                    for (rank, &i) in grid.order.iter().enumerate() {
                        let release = (rank / 6) as u64 * COUNTDOWN_TICKS;
                        assert_eq!(grid.released_at[i], (release <= tick).then_some(release));
                        assert_eq!(grid.waiting(i), rank >= released);
                    }
                    if released < count {
                        assert_eq!(
                            grid.countdown,
                            Some(WaveCountdown {
                                started_at_tick: tick / COUNTDOWN_TICKS * COUNTDOWN_TICKS,
                                wave: released / 6 + 1,
                            })
                        );
                    } else {
                        assert_eq!(grid.countdown, None);
                    }
                    grid.validate(&template, tick).unwrap();
                }
                assert!(
                    grid.ghost[grid.order[6]],
                    "overlapping release stays ghosted"
                );
            }
        }
    }

    #[test]
    fn only_released_cars_restore_and_waiting_ghosts_do_not_block_them() {
        let (mut grid, cars) = fixture(10, false);
        grid.observe(1, &cars, None);
        assert!(grid.ghost[..6].iter().all(|g| !g));
        assert!(grid.ghost[6..].iter().all(|g| *g));
        assert!(grid.released_at[6..].iter().all(Option::is_none));
    }

    #[test]
    fn initial_and_simultaneous_releases_enable_only_non_overlapping_cars() {
        for seconds in [0., 2.1] {
            let (_, mut cars) = fixture(10, true);
            let mut grid = StartGrid::new(
                &(0..10).rev().collect::<Vec<_>>(),
                6,
                seconds.try_into().unwrap(),
            );
            let template = grid.clone();
            let position = cars[0].state.vec(0x58);
            for car in &mut cars {
                car.state.set_vec(0x58, position);
            }
            grid.observe(0, &cars, None);
            assert!(!grid.ghost[grid.order[0]]);
            assert!(grid.order[1..].iter().all(|&slot| grid.ghost[slot]));
            grid.validate(&template, 0).unwrap();
            let restored = StartGrid::from_state_bytes(&grid.state_bytes()).unwrap();
            assert_eq!(grid, restored);
        }
    }

    #[test]
    fn half_second_wave_keeps_rear_approach_ghosted_for_a_second() {
        for wave in 2..=4 {
            let target = (wave - 1) * 6;
            let earlier = target - 1;
            let release = (wave - 1) as u64 * 50;
            let (_, mut cars) = fixture(24, false);
            let mut grid = StartGrid::new(&(0..24).collect::<Vec<_>>(), 6, 0.5.try_into().unwrap());
            let template = grid.clone();
            for (slot, car) in cars.iter_mut().enumerate() {
                car.state.set_vec(0x58, [30. + slot as f32 * 10., 0., 0.]);
            }
            cars[target].state.set_vec(0x58, [0., 0., 0.]);
            cars[earlier].state.set_vec(0x58, [0., 0., -8.]);
            cars[earlier].state.set_vec(0x64, [0., 0., 20.]);
            for tick in 0..release {
                grid.observe(tick, &cars, None);
            }
            assert!(
                separated(&cars[earlier], &cars[target]),
                "no overlap at spawn"
            );
            grid.observe(release, &cars, None);
            assert!(!grid.waiting(target));
            assert!(
                grid.ghost[target],
                "earlier wave would rear-end the new pole car"
            );
            let mut crossed = false;
            for tick in release + 1..=release + 100 {
                cars[earlier]
                    .state
                    .set(0x60, -8. + (tick - release) as f32 * 0.2);
                grid.observe(tick, &cars, None);
                if !separated(&cars[earlier], &cars[target]) {
                    crossed = true;
                    assert!(
                        grid.ghost[target],
                        "the approaching car passes without contact"
                    );
                }
                assert_eq!(
                    grid.ghost[target],
                    tick < release + 100,
                    "one-second hold at tick {tick}"
                );
                grid.validate(&template, tick).unwrap();
                grid = StartGrid::from_state_bytes(&grid.state_bytes()).unwrap();
            }
            assert!(
                crossed,
                "the regression must pass through the spawn footprint"
            );
        }
    }

    #[test]
    fn rear_prediction_ignores_same_wave_and_non_intersecting_traffic() {
        for (traffic, position, velocity) in [
            (7, [0., 0., -8.], [0., 0., 20.]),  // Same wave.
            (5, [4., 0., -8.], [0., 0., 20.]),  // Adjacent lane.
            (5, [0., 0., 8.], [0., 0., -20.]),  // Ahead, not a rear approach.
            (5, [0., 0., -8.], [0., 0., 0.]),   // Stationary.
            (5, [0., 0., -8.], [0., 0., -20.]), // Moving away.
            (5, [0., 0., -8.], [0., 0., 1.]),   // Beyond the one-second horizon.
        ] {
            let (_, mut cars) = fixture(12, false);
            let mut grid = StartGrid::new(&(0..12).collect::<Vec<_>>(), 6, 0.5.try_into().unwrap());
            for (slot, car) in cars.iter_mut().enumerate() {
                car.state.set_vec(0x58, [30. + slot as f32 * 10., 0., 0.]);
            }
            cars[6].state.set_vec(0x58, [0., 0., 0.]);
            cars[traffic].state.set_vec(0x58, position);
            cars[traffic].state.set_vec(0x64, velocity);
            grid.observe(49, &cars, None);
            grid.observe(50, &cars, None);
            assert!(
                !grid.ghost[6],
                "unthreatened starter: {traffic}, {position:?}, {velocity:?}"
            );
        }
    }

    #[test]
    fn rear_guard_waits_past_a_second_if_overlap_or_rear_approach_remains() {
        let (_, mut cars) = fixture(12, false);
        let mut grid = StartGrid::new(&(0..12).collect::<Vec<_>>(), 6, 0.5.try_into().unwrap());
        for (slot, car) in cars.iter_mut().enumerate() {
            car.state.set_vec(0x58, [30. + slot as f32 * 10., 0., 0.]);
        }
        cars[6].state.set_vec(0x58, [0., 0., 0.]);
        cars[5].state.set_vec(0x58, [0., 0., -8.]);
        cars[5].state.set_vec(0x64, [0., 0., 20.]);
        grid.observe(49, &cars, None);
        grid.observe(50, &cars, None);
        grid.observe(150, &cars, None);
        assert!(grid.ghost[6], "still threatened at the end of the hold");
        cars[5].state.set_vec(0x58, [0., 0., 0.]);
        cars[5].state.set_vec(0x64, [0., 0., 0.]);
        grid.observe(151, &cars, None);
        assert!(grid.ghost[6], "overlap still prevents restoration");
        cars[5].state.set_vec(0x58, [0., 0., 8.]);
        grid.observe(152, &cars, None);
        assert!(!grid.ghost[6], "solid when fully clear");
    }

    #[test]
    fn clear_wave_releases_solid_without_crossing_a_line() {
        let (mut grid, mut cars) = fixture(10, false);
        for car in &mut cars[..6] {
            car.state.set(0x58, -20.);
        }
        grid.observe(COUNTDOWN_TICKS - 1, &cars, None);
        assert_eq!(grid.released, 6);
        grid.observe(COUNTDOWN_TICKS, &cars, None);
        assert_eq!(grid.released, 10);
        assert!(grid.ghost.iter().all(|g| !*g));
    }

    #[test]
    fn blocked_releases_restore_in_order_and_ignore_other_ghosts() {
        let (mut grid, mut cars) = fixture(10, false);
        let position = cars[0].state.vec(0x58);
        cars[6].state.set_vec(0x58, position);
        cars[7].state.set_vec(0x58, position);
        grid.observe(COUNTDOWN_TICKS, &cars, None);
        assert!(grid.ghost[6] && grid.ghost[7]);
        assert!(!grid.waiting(6) && !grid.waiting(7));
        grid = StartGrid::from_state_bytes(&grid.state_bytes()).unwrap();
        cars[0].state.set(0x58, -20.);
        grid.observe(COUNTDOWN_TICKS + 1, &cars, None);
        assert!(!grid.ghost[6]);
        assert!(grid.ghost[7], "next ghost sees the newly solid car");
        cars[6].state.set(0x58, -10.);
        grid.observe(COUNTDOWN_TICKS + 2, &cars, None);
        assert!(!grid.ghost[7]);
    }

    #[test]
    fn pit_ghosts_do_not_block_wave_release_or_restoration() {
        let (mut grid, cars) = fixture(10, false);
        let mut pit_ghost = vec![false; cars.len()];
        pit_ghost[0] = true;
        grid.observe(COUNTDOWN_TICKS, &cars, Some(&pit_ghost));
        assert!(!grid.ghost[6]);
        grid.ghost[6] = true;
        grid.observe(COUNTDOWN_TICKS + 1, &cars, Some(&pit_ghost));
        assert!(!grid.ghost[6]);
    }

    #[test]
    fn saved_departure_requires_current_order_and_immediate_countdown() {
        let (template, _) = fixture(10, false);
        let bytes = template.state_bytes();
        for end in 0..bytes.len() {
            assert!(StartGrid::from_state_bytes(&bytes[..end]).is_err());
        }
        let mut invalid = bytes.clone();
        invalid.push(0);
        assert!(StartGrid::from_state_bytes(&invalid).is_err());
        for flag in [1, 2] {
            let mut invalid = bytes.clone();
            invalid[1] = flag; // Collision-free mode requires individual departures.
            assert!(StartGrid::from_state_bytes(&invalid).is_err());
        }
        let mut invalid = bytes;
        invalid[26] = 2; // Countdown presence flag.
        assert!(StartGrid::from_state_bytes(&invalid).is_err());
        let mut grid = template.clone();
        grid.collision_free = true;
        assert!(grid.validate(&template, 0).is_err());
        let mut grid = template.clone();
        grid.order.swap(0, 1);
        assert!(grid.validate(&template, 0).is_err());
        grid.order = vec![0; 10];
        assert!(grid.validate_recorded_order(10).is_err());
        let mut grid = template.clone();
        grid.countdown.as_mut().unwrap().started_at_tick = 1;
        assert!(grid.validate(&template, 1).is_err());
        grid.countdown = None;
        assert!(grid.validate(&template, 1).is_err());
        let mut grid = template.clone();
        grid.ghost[6] = false;
        assert!(grid.validate(&template, 0).is_err());
    }

    #[test]
    fn clearance_uses_body_boxes_for_adjacent_lanes_and_rotated_cars() {
        let (_, mut cars) = fixture(10, false);
        cars[1].state.set_vec(0x58, [2.5, 0., 0.]);
        assert!(separated(&cars[0], &cars[1]));
        cars[1].state.set_vec(0x58, [1.9, 0., 0.]);
        assert!(!separated(&cars[0], &cars[1]));
        cars[1].state.set_vec(0x7c, [0., 0., -1.]);
        cars[1].state.set_vec(0x94, [1., 0., 0.]);
        cars[1].state.set_vec(0x58, [2.5, 0., 0.]);
        assert!(!separated(&cars[0], &cars[1]));
        cars[1].state.set_vec(0x58, [3.5, 0., 0.]);
        assert!(separated(&cars[0], &cars[1]));
    }
}
