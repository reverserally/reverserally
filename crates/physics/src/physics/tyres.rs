//! Tyre compounds and pit choices. Crews plan the stint ahead against the
//! visible forecast, the current and two upcoming weather cycles, in lap time.
use super::{records::Vehicle, world::World};
use anyhow::{Result, ensure};

/// What a car's crew knows of its driving, gathered from values the vehicle
/// model already computes every tick: no extra track sampling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strategy {
    /// Smoothed water the car's paved ground wheels find missing against
    /// global water: the traffic-dried line it actually drives.
    pub line_deficit: f32,
    /// Smoothed wear rate per tick, before the wet compound's multiplier.
    pub wear_rate: f32,
    /// Lap counter last seen, and the tick it changed.
    pub lap: u16,
    pub lap_start: u64,
    /// Smoothed lap time in ticks, seeded from the car's estimated pace.
    pub lap_ticks: u32,
    /// Lap counter at the last on-track weather check; `u16::MAX` before one.
    pub checked: u16,
    /// The driver's captured aggression rating; humans keep the default.
    pub aggression: u8,
}

/// Bytes per car in `/world/tyre_strategy`.
const STRATEGY_BYTES: usize = 25;
/// Smoothing per tick for the line and wear observations: about 20 seconds.
const OBSERVATION_WEIGHT: f32 = 1. / 2048.;
const MIN_LAP_TICKS: u32 = 500;
const MAX_LAP_TICKS: u32 = 360_000;

impl Strategy {
    pub fn new(lap_ticks: u32) -> Self {
        Self {
            line_deficit: 0.,
            wear_rate: 0.,
            lap: 0,
            lap_start: 0,
            lap_ticks: lap_ticks.clamp(MIN_LAP_TICKS, MAX_LAP_TICKS),
            checked: u16::MAX,
            aggression: super::gr2_ai::aggression::DEFAULT,
        }
    }
    /// Time laps from the second lap change on: the first includes the start.
    pub fn observe_lap(&mut self, lap: u16, tick: u64) {
        if lap == self.lap {
            return;
        }
        if lap == self.lap.wrapping_add(1) && self.lap >= 1 {
            let measured = tick
                .saturating_sub(self.lap_start)
                .clamp(u64::from(self.lap_ticks / 2), u64::from(self.lap_ticks) * 2)
                as u32;
            // Pit and recovery laps move the estimate only a little.
            self.lap_ticks = ((u64::from(self.lap_ticks) * 3 + u64::from(measured)) / 4) as u32;
            self.lap_ticks = self.lap_ticks.clamp(MIN_LAP_TICKS, MAX_LAP_TICKS);
        }
        self.lap = lap;
        self.lap_start = tick;
    }
    /// `deficit` sums global minus sampled water over `paved` ground wheels.
    /// The pit lane is not the racing line, so limited cars keep the estimate.
    pub fn observe_line(&mut self, global: f32, deficit: f32, paved: u8, limited: bool) {
        if global <= 0. {
            self.line_deficit = 0.;
        } else if paved > 0 && !limited {
            let sample = (deficit / f32::from(paved)).clamp(0., crate::local_water::MAX_DRYING);
            self.line_deficit += (sample - self.line_deficit) * OBSERVATION_WEIGHT;
        }
    }
    pub fn observe_wear(&mut self, rate: f32, limited: bool) {
        if !limited && rate.is_finite() {
            self.wear_rate += (rate.clamp(0., 1.) - self.wear_rate) * OBSERVATION_WEIGHT;
        }
    }
}

pub fn strategy_bytes(states: &[Strategy]) -> Vec<u8> {
    let mut out = Vec::with_capacity(states.len() * STRATEGY_BYTES);
    for s in states {
        out.extend(s.line_deficit.to_le_bytes());
        out.extend(s.wear_rate.to_le_bytes());
        out.extend(s.lap.to_le_bytes());
        out.extend(s.lap_start.to_le_bytes());
        out.extend(s.lap_ticks.to_le_bytes());
        out.extend(s.checked.to_le_bytes());
        out.push(s.aggression);
    }
    out
}
pub fn restore_strategy(states: &mut [Strategy], bytes: &[u8]) -> Result<()> {
    ensure!(
        bytes.len() == states.len() * STRATEGY_BYTES,
        "Invalid saved tyre strategy"
    );
    let decoded = bytes
        .as_chunks::<STRATEGY_BYTES>()
        .0
        .iter()
        .map(|b| Strategy {
            line_deficit: f32::from_le_bytes(b[0..4].try_into().unwrap()),
            wear_rate: f32::from_le_bytes(b[4..8].try_into().unwrap()),
            lap: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            lap_start: u64::from_le_bytes(b[10..18].try_into().unwrap()),
            lap_ticks: u32::from_le_bytes(b[18..22].try_into().unwrap()),
            checked: u16::from_le_bytes(b[22..24].try_into().unwrap()),
            aggression: b[24],
        })
        .collect::<Vec<_>>();
    ensure!(
        decoded.iter().all(|s| {
            (0. ..=crate::local_water::MAX_DRYING).contains(&s.line_deficit)
                && (0. ..=1.).contains(&s.wear_rate)
                && (MIN_LAP_TICKS..=MAX_LAP_TICKS).contains(&s.lap_ticks)
        }),
        "Invalid saved tyre strategy"
    );
    // The rating is a captured rule: the session configures it before restoring.
    ensure!(
        decoded
            .iter()
            .zip(states.iter())
            .all(|(saved, rule)| saved.aggression == rule.aggression),
        "Saved AI aggression differs"
    );
    states.copy_from_slice(&decoded);
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub wet: bool,
    /// Latched when the crew admits the car; installed after all four wheels.
    pub service_wet: bool,
    /// Consecutive steering ticks: negative for dry, positive for wet, capped at 100.
    pub hold: i8,
    /// Ticks a human car has been in service, capped at 100. The pit box fills
    /// the automatic choice over this second and then shows it locked;
    /// nothing else reads it, so it never changes fitting or car motion.
    pub confirm: u8,
}
/// What a human's pit box shows while its compound choice is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub wet: bool,
    /// Progress toward a side, negative for dry: the steering hold, or with
    /// none held, the automatic choice confirming itself. A full 100 is a
    /// locked choice.
    pub hold: i8,
}

impl State {
    /// The open choice, if any. A box shown by default opens with the automatic
    /// choice confirming itself and then keeps the locked choice for the rest
    /// of the stop. A steering hold opens it in any conditions; in dry weather
    /// it stays open, locked, only while the requested compound differs from
    /// the fitted one.
    pub fn choice(&self, show_by_default: bool) -> Option<Choice> {
        let held = self.hold != 0 && self.hold.unsigned_abs() < 100;
        let confirming = show_by_default && self.hold == 0 && self.confirm < 100;
        let locked = show_by_default || self.service_wet != self.wet;
        let side = |progress: i8| {
            if self.service_wet {
                progress
            } else {
                -progress
            }
        };
        if held {
            Some(Choice {
                wet: self.service_wet,
                hold: self.hold,
            })
        } else if confirming {
            Some(Choice {
                wet: self.service_wet,
                hold: side(self.confirm as i8),
            })
        } else {
            locked.then(|| Choice {
                wet: self.service_wet,
                hold: side(100),
            })
        }
    }
}

/// Residual global water or rain still ahead in the captured schedule.
pub fn show_choice_by_default(
    water: f32,
    weather: crate::weather::Weather,
    tick: u64,
    schedule: crate::weather::Schedule,
) -> bool {
    use crate::weather::{Mode, Scenario};
    if water != 0. || weather.sample(tick, water, schedule).rain > 0. {
        return true;
    }
    match weather.mode {
        Mode::Fixed => false,
        Mode::Random => weather.rain_chance > 0,
        Mode::Scenario => match weather.scenario {
            Scenario::Clearing => false,
            Scenario::Random => weather.rain_chance > 0,
            Scenario::PassingRain => {
                let cycle = schedule.cycle_ticks.max(3000);
                (tick / cycle + 1..=8)
                    .any(|stage| weather.sample(stage * cycle, 0., schedule).rain > 0.)
            }
            Scenario::Rain | Scenario::Showers | Scenario::Cloudy => true,
        },
    }
}

impl State {
    /// Both directions and neutral input break the continuous hold.
    pub fn choose(&mut self, left: bool, right: bool) -> bool {
        let direction: i8 = match (left, right) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        self.hold = if direction == 0 {
            0
        } else if self.hold.signum() == direction {
            (self.hold + direction).clamp(-100, 100)
        } else {
            direction
        };
        if self.hold.abs() == 100 && self.service_wet != right {
            self.service_wet = right;
            true
        } else {
            false
        }
    }
}
pub fn bytes(states: &[State]) -> Vec<u8> {
    states
        .iter()
        .flat_map(|s| {
            [
                u8::from(s.wet),
                u8::from(s.service_wet),
                s.hold as u8,
                s.confirm,
            ]
        })
        .collect()
}
pub fn restore(states: &mut [State], bytes: &[u8]) -> Result<()> {
    ensure!(
        bytes.len() == states.len() * 4
            && bytes.as_chunks::<4>().0.iter().all(|b| {
                b[0] <= 1 && b[1] <= 1 && (-100..=100).contains(&(b[2] as i8)) && b[3] <= 100
            }),
        "Invalid saved tyre compounds"
    );
    for (state, saved) in states.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *state = State {
            wet: saved[0] != 0,
            service_wet: saved[1] != 0,
            hold: saved[2] as i8,
            confirm: saved[3],
        };
    }
    Ok(())
}

/// Wet compound grip on dry ground, rising linearly to the dry compound's
/// dry grip at full water.
pub const WET_DRY_GRIP: f32 = 0.82;
/// Dry compound grip lost per unit of water up to 30%, so that it crosses the
/// wet compound at 15%: `(1 - WET_DRY_GRIP) * 0.85 / 0.15`.
const DRY_DAMP_LOSS: f32 = 1.02;
/// Dry compound grip lost from 50% water on.
const DRY_WET_LOSS: f32 = 0.7;

/// Dry and wet compounds cross at 15% water. Dry grip falls steadily up to 30%,
/// then drops steeply through 50%, retaining the same full-wet grip floor.
pub fn grip(wet: bool, material: u8, contact: u8, water: f32) -> f32 {
    let surface = crate::weather::grip_factor(material, contact, water);
    if wet {
        surface * (WET_DRY_GRIP + (1. - WET_DRY_GRIP) * water)
    } else {
        let damp_loss = DRY_DAMP_LOSS * water.min(0.3);
        let cliff_loss = (DRY_WET_LOSS - DRY_DAMP_LOSS * 0.3) * ((water - 0.3) / 0.2).clamp(0., 1.);
        surface * (1. - (damp_loss + cliff_loss).min(DRY_WET_LOSS))
    }
}
/// Grip that wear leaves the tyres, as the vehicle model scales the car's
/// whole grip budget by it: 0.64 when fully worn.
pub fn condition_grip(condition: u16) -> f32 {
    (f32::from(condition) * 0.36) * (1.0 / 65536.0) + 0.64
}

/// A car's tyre grip against fresh dry-compound tyres on dry ground, in two
/// parts that cost a lap differently. Their product is the grip the vehicle
/// model gives the car.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Grip {
    /// Wear times the compound's grip on dry ground: it scales every wheel
    /// alike, on any surface.
    pub tyre: f32,
    /// The mean of the four wheels' grip in the water under them, as a share
    /// of the compound's grip on dry ground. It depends on the surface and
    /// the line driven.
    pub water: f32,
}

impl Default for Grip {
    fn default() -> Self {
        Self {
            tyre: 1.,
            water: 1.,
        }
    }
}

/// Mean grip over a lap, in `Grip`'s two parts.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct LapGrip {
    pub tyre: f64,
    pub water: f64,
}

/// Grip samples summed towards a lap's mean.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GripSum {
    tyre: f64,
    water: f64,
    samples: u64,
}

impl GripSum {
    pub fn add(&mut self, grip: Grip) {
        self.tyre += f64::from(grip.tyre);
        self.water += f64::from(grip.water);
        self.samples += 1;
    }

    pub fn mean(&self) -> Option<LapGrip> {
        (self.samples > 0).then(|| LapGrip {
            tyre: self.tyre / self.samples as f64,
            water: self.water / self.samples as f64,
        })
    }
}

/// Read a car's tyre grip as the vehicle model reads it. A read of world
/// state only: it never changes physics.
pub fn car_grip(w: &World, slot: usize) -> Grip {
    let v = &w.cars[slot];
    let wear = condition_grip(v.state.u16(0xde));
    let wet = w.tyres[slot].wet;
    // On dry ground every material and contact keeps the compound's grip.
    let dry = grip(wet, 0, 0, 0.);
    if w.wetness <= 0. {
        return Grip {
            tyre: wear * dry,
            water: 1.,
        };
    }
    let side = w.surface_side() as i32 - 1;
    let mut sum = 0.;
    for wheel in 0..4 {
        let p = v.point(wheel);
        let x = (p[0] / w.drawing.cell) as i32;
        let z = (p[2] / w.drawing.cell) as i32;
        let material =
            w.material[z.clamp(0, side) as usize * w.surface_side() + x.clamp(0, side) as usize];
        let flag = v.state.raw[0xe4 + wheel].min(3);
        let surface = w.local_water.surface(slot, wheel, material, flag);
        sum += grip(
            wet,
            material,
            flag,
            w.local_water.sample(surface, p, w.wetness),
        );
    }
    Grip {
        tyre: wear * dry,
        // Water never adds grip; rounding must not either.
        water: (sum * 0.25 / dry).min(1.),
    }
}

pub fn wear(wet: bool, water: f32) -> f32 {
    if wet {
        1. + 3. * ((0.3 - water) / 0.3).clamp(0., 1.).powi(2)
    } else {
        1.
    }
}

/// Lap time grows as grip falls, as `grip^-k`: tyre grip (wear times the
/// compound's dry grip) at k = 3/8 and water grip at k = 1/2, near the AI
/// probe's typical exponents. Square roots keep every platform bit-identical.
fn tyre_pace(grip: f32) -> f32 {
    let quarter = grip.max(0.05).sqrt().sqrt();
    1. / (quarter * quarter.sqrt())
}
fn water_pace(share: f32) -> f32 {
    1. / share.clamp(0.05, 1.).sqrt()
}
/// `exp(-x)` for `x >= 0` from basic operations only.
fn decay(x: f32) -> f32 {
    let y = x * 0.125;
    let mut e = 1. / (1. + y * (1. + y * (0.5 + y * (1. / 6.))));
    e *= e;
    e *= e;
    e * e
}

/// Line deficit a car's pass adds where the field drives, after passes
/// spread across the road; the field dries like at most six cars. AI fields
/// at 60% water develop the line at about this rate per lap.
const LINE_PASS: f32 = 0.02;
/// Pit opportunities a plan considers: now, then lap by lap for the first
/// eight, then spread evenly to the end of the stint.
const MAX_OPPORTUNITIES: usize = 16;
const LAP_BY_LAP: u64 = 8;
const STEPS_PER_OPPORTUNITY: usize = 4;
const MAX_STEPS: usize = MAX_OPPORTUNITIES * STEPS_PER_OPPORTUNITY;
const FRESH: f32 = 65535.;

/// Stable driver preference from 0 to 1. The slot spreads the field's stops
/// over the whole range; aggression leans a driver towards the bold end,
/// which judges stops dearer and stays out longer, or the cautious one. Rating
/// 5 keeps the slot's value exactly, and rating 10 or 1 still spreads drivers
/// over 0.6–1 or 0–0.4. It consumes no physics RNG and survives restores.
fn preference(w: &World, slot: usize) -> f32 {
    use super::gr2_ai::aggression::DEFAULT;
    let spread = ((slot * 37 + 17) % 101) as f32 / 100.;
    let rating = w.tyre_strategy[slot].aggression;
    if rating > DEFAULT {
        spread + (1. - spread) * 0.6 * f32::from(rating - DEFAULT) / f32::from(10 - DEFAULT)
    } else {
        spread * (1. - 0.6 * f32::from(DEFAULT - rating) / f32::from(DEFAULT - 1))
    }
}

/// Ticks an extra stop costs over driving past: the limited pit lane,
/// stopping, four wheels and rejoining.
fn neutral_pit_loss(lap_ticks: u32) -> f32 {
    lap_ticks as f32 * 0.2 + 600.
}

/// The stop's cost as each driver judges it.
fn pit_loss(lap_ticks: u32, preference: f32) -> f32 {
    neutral_pit_loss(lap_ticks) * (0.75 + 0.5 * preference)
}

/// The visible forecast: the rest of this cycle and two complete upcoming
/// cycles, through the third boundary. Crews expect its last target to hold.
fn horizon(w: &World) -> u64 {
    let cycle = w.weather_schedule().cycle_ticks.max(3000);
    cycle - w.tick % cycle + 2 * cycle
}

/// Laps until fuel forces a stop from `fuel` at a pit opportunity, or `None`
/// when it lasts the `remaining` laps or fuel is not used.
fn fuel_laps(w: &World, fuel: u16, remaining: u16) -> Option<u64> {
    let per_lap = u32::from(w.settings.fuel_use) * w.track_length;
    if per_lap == 0 || u64::from(fuel) >= u64::from(per_lap) * u64::from(remaining) {
        return None;
    }
    let required = super::ai::required_fuel(per_lap, w.extended_starting_grid);
    Some(if u32::from(fuel) < required {
        0
    } else {
        u64::from((u32::from(fuel) - required) / per_lap + 1)
    })
}

/// The car's water and wear ahead until `end` ticks from now, at most
/// `MAX_STEPS` steps. Bounded quadrature, not a speculative world step: no
/// vehicles, terrain, RNG or live state are advanced.
struct Forecast {
    len: [f32; MAX_STEPS],
    /// Lap-time factor of each compound's water grip, dry then wet.
    pace: [[f32; 2]; MAX_STEPS],
    /// Wear per tick of each compound.
    wear: [[f32; 2]; MAX_STEPS],
    steps: usize,
    /// First step of each pit opportunity.
    opportunities: [usize; MAX_OPPORTUNITIES],
    count: usize,
}

impl Forecast {
    fn new(w: &World, s: &Strategy, lap_ticks: u32, end: u64) -> Self {
        let mut f = Self {
            len: [0.; MAX_STEPS],
            pace: [[0.; 2]; MAX_STEPS],
            wear: [[0.; 2]; MAX_STEPS],
            steps: 0,
            opportunities: [0; MAX_OPPORTUNITIES],
            count: 0,
        };
        let lap = u64::from(lap_ticks);
        let laps = end.div_ceil(lap);
        let opportunity = |k: u64| {
            lap * if laps <= MAX_OPPORTUNITIES as u64 || k < LAP_BY_LAP {
                k
            } else {
                LAP_BY_LAP
                    + (k - LAP_BY_LAP) * (laps - LAP_BY_LAP)
                        / (MAX_OPPORTUNITIES as u64 - LAP_BY_LAP)
            }
        };
        let visible = horizon(w);
        let schedule = w.weather_schedule();
        let water_rate = w.weather.water_rate(schedule.cycle_ticks);
        let rate = if w.settings.tyre_wear > 0 {
            s.wear_rate
        } else {
            0.
        };
        let build = LINE_PASS * w.ids.len().min(6) as f32 / lap as f32;
        let mut water = w.wetness;
        // Start from the line the car drives: traffic dries it while rain
        // washes it out, both at once, as in the local water atlas.
        let mut deficit = s
            .line_deficit
            .min(water.min(crate::local_water::MAX_DRYING));
        while f.count < MAX_OPPORTUNITIES && opportunity(f.count as u64) < end {
            let start = opportunity(f.count as u64);
            f.opportunities[f.count] = f.steps;
            f.count += 1;
            let stop = if f.count < MAX_OPPORTUNITIES {
                opportunity(f.count as u64).min(end)
            } else {
                end
            };
            for part in 0..STEPS_PER_OPPORTUNITY as u64 {
                let a = start + (stop - start) * part / STEPS_PER_OPPORTUNITY as u64;
                let b = start + (stop - start) * (part + 1) / STEPS_PER_OPPORTUNITY as u64;
                if a == b {
                    continue;
                }
                let len = (b - a) as f32;
                let sample = w
                    .weather
                    .sample(w.tick + ((a + b) / 2).min(visible), water, schedule);
                let next = (water + sample.wetness_change_per_second(water_rate) * len / 10000.)
                    .clamp(0., 1.);
                let wash =
                    sample.rain * water_rate * crate::local_water::RAIN_REWET_PER_SECOND / 100.;
                let next_deficit = (deficit + (build - wash) * len)
                    .clamp(0., next.min(crate::local_water::MAX_DRYING));
                let line = ((water + next - deficit - next_deficit) * 0.5).max(0.);
                let j = f.steps;
                f.len[j] = len;
                for (compound, wet) in [false, true].into_iter().enumerate() {
                    f.pace[j][compound] = water_pace(grip(wet, 2, 0, line) / grip(wet, 2, 0, 0.));
                    f.wear[j][compound] = rate * wear(wet, line);
                }
                f.steps += 1;
                water = next;
                deficit = next_deficit;
            }
        }
        f
    }

    /// Ticks lost against fresh dry tyres on dry ground by tyres of one
    /// compound from `condition` over steps `from..to`, and their condition then.
    fn cost(&self, wet: bool, mut condition: f32, from: usize, to: usize) -> (f32, f32) {
        let dry = grip(wet, 2, 0, 0.);
        let c = usize::from(wet);
        let mut cost = 0.;
        for j in from..to {
            let tyre = tyre_pace((condition * (0.36 / 65536.) + 0.64) * dry);
            cost += self.len[j] * (self.pace[j][c] * tyre - 1.);
            condition *= decay(self.wear[j][c] * self.len[j]);
        }
        (cost, condition)
    }

    /// Cost of keeping tyres of one compound from `condition` to the end, and
    /// of changing them at each opportunity for fresh tyres of the other one.
    fn plans(&self, wet: bool, condition: f32, pit: f32) -> (f32, [f32; MAX_OPPORTUNITIES]) {
        let mut change = [f32::INFINITY; MAX_OPPORTUNITIES];
        let mut kept = 0.;
        let mut condition = condition;
        for (k, &at) in self.opportunities[..self.count].iter().enumerate() {
            change[k] = kept + pit + self.cost(!wet, FRESH, at, self.steps).0;
            let next = self.opportunities[..self.count]
                .get(k + 1)
                .copied()
                .unwrap_or(self.steps);
            let (cost, worn) = self.cost(wet, condition, at, next);
            kept += cost;
            condition = worn;
        }
        (kept, change)
    }

    /// Least cost of fitting fresh tyres of one compound now, keeping them or
    /// changing compound at a later opportunity.
    fn fitted(&self, wet: bool, pit: f32) -> f32 {
        let (kept, change) = self.plans(wet, FRESH, pit);
        change[1..self.count.max(1)]
            .iter()
            .fold(kept, |best, &cost| best.min(cost))
    }
}

fn rain_free_and_dry(w: &World) -> bool {
    if w.wetness != 0. {
        return false;
    }
    if w.weather.mode == crate::weather::Mode::Fixed {
        return w.weather.rain == crate::weather::Rain::None;
    }
    let schedule = w.weather_schedule();
    let cycle = schedule.cycle_ticks.max(3000);
    let stage = w.tick / cycle;
    // Rain interpolates between targets. Include the third upcoming boundary:
    // rain there can already be building during the last projected cycle.
    (0..=3).all(|offset| {
        w.weather
            .sample((stage + offset) * cycle, 0., schedule)
            .rain
            == 0.
    })
}

/// The car's own timed lap, else the quickest lap timed in the field, else
/// its estimated pace. Only cars the race tracker counts laps for time them.
fn lap_ticks(w: &World, slot: usize) -> u32 {
    let own = &w.tyre_strategy[slot];
    if own.lap >= 2 {
        return own.lap_ticks;
    }
    w.tyre_strategy
        .iter()
        .filter(|s| s.lap >= 2)
        .map(|s| s.lap_ticks)
        .min()
        .unwrap_or(own.lap_ticks)
}

/// Laps left for a car, including the current one; lapped cars finish with
/// the leader.
fn remaining_laps(v: &Vehicle, w: &World) -> u16 {
    w.laps
        .saturating_sub(v.state.u16(0xd4))
        .min(w.laps.saturating_sub(w.leader_lap))
}

/// The compound with the faster stint ahead, from fresh tyres and `fuel`,
/// judging a later stop by `pit` for the lap time. Dry tyres win ties.
fn fit_wet(
    v: &Vehicle,
    slot: usize,
    w: &World,
    fuel: Option<u16>,
    pit: impl Fn(u32) -> f32,
) -> bool {
    if rain_free_and_dry(w) {
        return false;
    }
    let s = &w.tyre_strategy[slot];
    let lap_ticks = lap_ticks(w, slot);
    let lap = u64::from(lap_ticks);
    let remaining = remaining_laps(v, w).max(1);
    let fuel_end = fuel.and_then(|fuel| fuel_laps(w, fuel, remaining));
    let end = fuel_end
        .map_or(u64::MAX, |laps| laps.max(1) * lap)
        .min(u64::from(remaining) * lap);
    let forecast = Forecast::new(w, s, lap_ticks, end);
    let pit = pit(lap_ticks);
    forecast.fitted(true, pit) < forecast.fitted(false, pit)
}

/// A dry start puts the whole grid on dry tyres. In rain or on a wet track,
/// each car fits for the stint its fuel allows and judges a later stop at the
/// same cost as the rest of the grid.
pub fn grid_wet(v: &Vehicle, slot: usize, w: &World) -> bool {
    if w.wetness == 0. && w.weather.sample(w.tick, 0., w.weather_schedule()).rain == 0. {
        return false;
    }
    fit_wet(v, slot, w, Some(v.state.u16(0xe0)), neutral_pit_loss)
}

/// Crews fit for the stint after service: cars leave with the fuel to finish
/// or a full tank. Humans and AI share this choice.
pub fn service_wet(v: &Vehicle, slot: usize, w: &World) -> bool {
    let per_lap = u64::from(w.settings.fuel_use) * u64::from(w.track_length);
    let fuel = v.state.u16(0xe0);
    let finishes = u64::from(fuel) > per_lap * u64::from(remaining_laps(v, w));
    fit_wet(
        v,
        slot,
        w,
        Some(if finishes { fuel } else { u16::MAX }),
        |lap| pit_loss(lap, preference(w, slot)),
    )
}

/// Condition below which GR2 AI stops for fresh tyres on its own.
pub const AI_TYRE_STOP: u16 = 16000;

/// Whether worn tyres of the fitted compound are worth keeping for a stint of
/// `laps`: fresh ones would not win back the `change` ticks a wheel change
/// adds to the stop. Tyres the AI would stop for on their own always change.
pub fn keep_worn(v: &Vehicle, slot: usize, w: &World, laps: f32, change: f32) -> bool {
    let condition = v.state.u16(0xde);
    if condition < AI_TYRE_STOP || change <= 0. {
        return false;
    }
    let lap_ticks = lap_ticks(w, slot);
    let end = (laps.max(0.) * lap_ticks as f32) as u64;
    if end == 0 {
        return true;
    }
    let forecast = Forecast::new(w, &w.tyre_strategy[slot], lap_ticks, end);
    let wet = w.tyres[slot].wet;
    let kept = forecast
        .cost(wet, f32::from(condition), 0, forecast.steps)
        .0;
    let fresh = forecast.cost(wet, FRESH, 0, forecast.steps).0;
    kept - fresh <= change
}

/// The AI's weather check on approach to the pits, once per lap: the first
/// pit-entry tick of a lap decides, so later approach ticks plan nothing.
pub fn weather_check(v: &Vehicle, slot: usize, w: &mut World) -> bool {
    let lap = v.state.u16(0xd4);
    if w.tyre_strategy[slot].checked == lap {
        return false;
    }
    w.tyre_strategy[slot].checked = lap;
    weather_stop(v, slot, w)
}

/// Stop for the other compound only when changing now beats both staying out
/// until the next forced stop or the finish and changing at any later lap.
/// A fuel stop due soon changes tyres for free, so weather waits for it.
pub fn weather_stop(v: &Vehicle, slot: usize, w: &World) -> bool {
    let remaining = remaining_laps(v, w);
    if w.hotlap || v.state.raw[2] == 2 || remaining <= 1 || w.ai_pit.len() < 2 || w.pits.is_empty()
    {
        return false;
    }
    let wet = w.tyres[slot].wet;
    if !wet && rain_free_and_dry(w) {
        return false;
    }
    let s = &w.tyre_strategy[slot];
    let lap_ticks = lap_ticks(w, slot);
    let lap = u64::from(lap_ticks);
    let mut end = u64::from(remaining) * lap;
    match fuel_laps(w, v.state.u16(0xe0), remaining) {
        // A stop is already due: the crew fits for the next stint.
        Some(0) => return false,
        Some(laps) => end = end.min(laps * lap),
        None => {}
    }
    let forecast = Forecast::new(w, s, lap_ticks, end);
    let preference = preference(w, slot);
    let pit = pit_loss(lap_ticks, preference);
    let (kept, change) = forecast.plans(wet, f32::from(v.state.u16(0xde)), pit);
    // Each driver wants a stop to gain a little more before committing.
    let now = change[0] + pit * 0.2 * preference;
    forecast.count > 0 && now < kept && change[1..forecast.count].iter().all(|&later| now < later)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        assets::{car, track::Track},
        physics::{
            persistence,
            world::{Participant, Settings},
        },
    };

    pub(crate) fn world(count: usize) -> World {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let roster = (0..count)
            .map(|i| Participant {
                id: crate::physics::world::IDS[i].into(),
                car: car.clone(),
                skill: None,
            })
            .collect::<Vec<_>>();
        let mut w = World::construct(
            &track,
            &roster,
            17,
            Settings::default(),
            0,
            Some(10),
            count > 6,
        )
        .unwrap();
        // Use a fixed lap duration to isolate the forecast from track geometry.
        for strategy in &mut w.tyre_strategy {
            strategy.lap_ticks = 3000;
        }
        w.leader_lap = 0;
        w
    }

    #[test]
    fn manual_choice_needs_one_continuous_second_and_can_be_reversed() {
        let mut state = State::default();
        for _ in 0..99 {
            assert!(!state.choose(false, true));
        }
        assert!(!state.service_wet);
        assert!(state.choose(false, true));
        assert!(state.service_wet);
        for _ in 0..200 {
            assert!(!state.choose(false, true));
        }
        assert_eq!(state.hold, 100);
        for _ in 0..99 {
            state.choose(true, false);
        }
        state.choose(false, false);
        assert_eq!(state.hold, 0);
        for _ in 0..99 {
            state.choose(true, false);
        }
        state.choose(true, true);
        assert_eq!(state.hold, 0);
        for _ in 0..99 {
            state.choose(true, false);
        }
        assert!(state.choose(true, false));
        assert!(!state.service_wet);
        assert!(!state.wet, "Requests do not install tyres");
        let mut invalid = [State::default()];
        for bytes in [[0, 0, 101, 0], [0, 0, 155, 0], [2, 0, 0, 0], [0, 0, 0, 101]] {
            assert!(restore(&mut invalid, &bytes).is_err());
        }
        assert!(restore(&mut invalid, &[0, 0, 0]).is_err());
    }

    #[test]
    fn pit_choice_box_defaults_to_visible_with_global_water_or_remaining_rain() {
        use crate::weather::{Mode, Rain, Scenario, Weather};
        let available = |water, weather, tick| {
            show_choice_by_default(
                water,
                weather,
                tick,
                crate::weather::Schedule::new(17, 3000, 10),
            )
        };
        let mut weather = Weather::default();
        assert!(!available(0., weather, 0));
        assert!(available(f32::MIN_POSITIVE, weather, 0));
        weather.rain = Rain::Heavy;
        assert!(available(0., weather, 0));
        weather.mode = Mode::Scenario;
        weather.scenario = Scenario::Clearing;
        assert!(!available(0., weather, 3000));
        assert!(available(0.01, weather, 3000));
        weather.rain = Rain::None;
        for scenario in [
            Scenario::Rain,
            Scenario::Showers,
            Scenario::Cloudy,
            Scenario::PassingRain,
        ] {
            weather.scenario = scenario;
            assert!(available(0., weather, 0));
        }
        assert!(!available(0., weather, 30000), "Passing rain has ended");
        for mode in [Mode::Random, Mode::Scenario] {
            weather.mode = mode;
            weather.scenario = Scenario::Random;
            weather.rain_chance = 0;
            assert!(!available(0., weather, 30000));
            weather.rain_chance = 1;
            assert!(available(0., weather, 30000));
        }
    }
    fn fixed(w: &mut World, rain: crate::weather::Rain, water: f32) {
        w.weather.mode = crate::weather::Mode::Fixed;
        w.weather.rain = rain;
        w.wetness = water;
    }

    fn stops(w: &World, slot: usize) -> bool {
        weather_stop(&w.cars[slot], slot, w)
    }

    #[test]
    fn crews_read_line_and_wear_from_the_vehicle_models_own_samples() {
        let mut w = world(1);
        w.wetness = 0.5;
        // Dry a line under the parked car, as passing traffic would.
        for _ in 0..40 {
            for wheel in 0..4 {
                let p = w.cars[0].point(wheel);
                w.local_water.dry(0, p, w.wetness, 50., 1., 1);
            }
        }
        let side = w.surface_side();
        let water = w.local_water.wheels(
            &w.cars[0],
            0,
            (&w.material, side),
            w.drawing.size,
            w.wetness,
        );
        let (mut deficit, mut paved) = (0., 0);
        for wheel in 0..4 {
            if water.paved[wheel] {
                deficit += w.wetness - water.wetness[wheel];
                paved += 1;
            }
        }
        assert!(paved > 0 && deficit > 0.);
        let drive = |w: &mut World| {
            let mut v = w.cars[0].clone();
            w.contact_car = 0;
            super::super::vehicle::before_world(&mut v, w, [false; 4], |_, _| unreachable!())
                .unwrap();
        };
        let mut expected = Strategy::new(w.tyre_strategy[0].lap_ticks);
        expected.observe_line(w.wetness, deficit, paved, false);
        drive(&mut w);
        assert_eq!(w.tyre_strategy[0].line_deficit, expected.line_deficit);
        assert!(expected.line_deficit > 0.);

        // The pit lane is not the racing line; dry ground has no line.
        let before = w.tyre_strategy[0];
        w.cars[0].state.raw[0xd8] = 1;
        drive(&mut w);
        assert_eq!(w.tyre_strategy[0].line_deficit, before.line_deficit);
        w.cars[0].state.raw[0xd8] = 0;
        w.wetness = 0.;
        drive(&mut w);
        assert_eq!(w.tyre_strategy[0].line_deficit, 0.);

        let mut s = Strategy::new(3000);
        s.observe_lap(1, 100);
        assert_eq!(s.lap_ticks, 3000, "The first lap includes the start");
        s.observe_lap(2, 2900);
        assert_eq!(s.lap_ticks, (3000 * 3 + 2800) / 4);
        s.observe_lap(3, 2900 + 40000);
        assert_eq!(
            s.lap_ticks,
            (2950 * 3 + 5900) / 4,
            "Long laps count double at most"
        );
        s.observe_wear(0.001, false);
        assert_eq!(s.wear_rate, 0.001 * OBSERVATION_WEIGHT);
        s.observe_wear(0.5, true);
        assert_eq!(s.wear_rate, 0.001 * OBSERVATION_WEIGHT);
    }

    #[test]
    fn dry_rain_free_races_keep_dries_and_shed_wets_with_laps_left() {
        use crate::weather::{Mode, Scenario};
        let mut w = world(1);
        w.tick = 1700;
        w.weather.rain_chance = 0;
        for mode in [Mode::Fixed, Mode::Random, Mode::Scenario] {
            w.weather.mode = mode;
            w.weather.scenario = Scenario::Clearing;
            assert!(!service_wet(&w.cars[0], 0, &w));
            assert!(!grid_wet(&w.cars[0], 0, &w));
            assert!(!stops(&w, 0));
            w.tyres[0].wet = true;
            assert!(stops(&w, 0), "Ten laps on wets cost more than a stop");
            w.tyres[0].wet = false;
        }
        w.tyres[0].wet = true;
        w.leader_lap = 8;
        w.cars[0].state.set_u16(0xd4, 8);
        assert!(!stops(&w, 0), "Healthy wets finish two dry laps");
        w.cars[0].state.set_u16(0xde, 8000);
        assert!(stops(&w, 0), "Worn wets can still earn a stop");
        w.leader_lap = 9;
        assert!(!stops(&w, 0), "Never on the final lap");
    }

    #[test]
    fn a_fuel_stop_fits_wets_a_lap_early_instead_of_stopping_again() {
        // Rain has just begun on dry ground: dries are faster this lap, wets
        // from about the next one. The stop after a full tank is laps away.
        let mut w = world(1);
        fixed(&mut w, crate::weather::Rain::Moderate, 0.);
        w.settings.fuel_use = 20;
        w.cars[0].state.set_u16(0xe0, 1000);
        let s = w.tyre_strategy[0];
        let forecast = Forecast::new(&w, &s, s.lap_ticks, 4 * u64::from(s.lap_ticks));
        assert!(
            forecast.pace[0][0] < forecast.pace[0][1] * tyre_pace(grip(true, 2, 0, 0.)),
            "Dries are faster now"
        );
        let pit = pit_loss(s.lap_ticks, preference(&w, 0));
        let (dry_kept, dry_change) = forecast.plans(false, FRESH, pit);
        assert!(
            dry_change[1] < dry_kept,
            "Dries alone would need a second stop"
        );
        assert!(forecast.fitted(true, pit) < dry_change[1]);
        assert!(service_wet(&w.cars[0], 0, &w));
    }

    #[test]
    fn weather_waits_for_a_fuel_stop_due_next_lap_but_not_for_one_far_away() {
        let mut w = world(1);
        fixed(&mut w, crate::weather::Rain::Light, 0.3);
        assert!(stops(&w, 0), "Rising water on dries, no stop due");
        w.settings.fuel_use = 20;
        let per_lap = 20 * w.track_length;
        let required = super::super::ai::required_fuel(per_lap, false);
        w.cars[0]
            .state
            .set_u16(0xe0, (required + per_lap / 2) as u16);
        assert_eq!(fuel_laps(&w, w.cars[0].state.u16(0xe0), 10), Some(1));
        assert!(!stops(&w, 0), "Change tyres at next lap's fuel stop");
        w.cars[0].state.set_u16(0xe0, (required - 1) as u16);
        assert!(!stops(&w, 0), "A stop is due anyway");
        w.settings.fuel_use = 5;
        w.cars[0].state.set_u16(0xe0, u16::MAX);
        assert_eq!(fuel_laps(&w, u16::MAX, 10), None);
        assert!(stops(&w, 0), "The tank lasts the race");
    }

    #[test]
    fn rain_due_later_keeps_dries_on_until_the_change_pays() {
        use crate::weather::{Mode, Scenario};
        let mut w = world(1);
        w.weather.mode = Mode::Scenario;
        w.weather.scenario = Scenario::Rain;
        w.weather.rain = crate::weather::Rain::None;
        w.wetness = 0.;
        let schedule = w.weather_schedule();
        // Overcast next, light rain later: it starts building after a minute.
        assert_eq!(w.weather.sample(6000, 0., schedule).rain, 0.);
        assert!(w.weather.sample(12000, 0., schedule).rain > 0.);
        assert!(!stops(&w, 0), "No wets before the rain");
        w.tick = 13000;
        w.wetness = 0.2;
        assert!(stops(&w, 0), "Wets once the water arrives");

        // Wets wear fast on dry ground: wear makes them a worse early choice.
        w.tick = 0;
        w.wetness = 0.;
        w.settings.tyre_wear = 50;
        let mut s = w.tyre_strategy[0];
        let pit = pit_loss(s.lap_ticks, preference(&w, 0));
        let end = 10 * u64::from(s.lap_ticks);
        let fresh = Forecast::new(&w, &s, s.lap_ticks, end);
        s.wear_rate = 0.00002;
        let worn = Forecast::new(&w, &s, s.lap_ticks, end);
        let wet_wear =
            worn.cost(true, FRESH, 0, worn.steps).0 - fresh.cost(true, FRESH, 0, fresh.steps).0;
        let dry_wear =
            worn.cost(false, FRESH, 0, worn.steps).0 - fresh.cost(false, FRESH, 0, fresh.steps).0;
        assert!(wet_wear > dry_wear && dry_wear > 0.);
        assert!(
            worn.fitted(true, pit) - worn.fitted(false, pit)
                > fresh.fitted(true, pit) - fresh.fitted(false, pit)
        );
    }

    #[test]
    fn a_fresh_line_keeps_wets_on_until_traffic_dries_it() {
        use crate::weather::{Mode, Scenario};
        let mut w = world(1);
        w.weather.mode = Mode::Scenario;
        w.weather.scenario = Scenario::Clearing;
        w.wetness = 0.4;
        w.tyres[0].wet = true;
        assert!(!stops(&w, 0), "The line is as wet as the track");
        w.tyre_strategy[0].line_deficit = 0.3;
        assert!(stops(&w, 0), "The car drives a dry line");
        assert!(!service_wet(&w.cars[0], 0, &w));
    }

    #[test]
    fn short_auto_cycles_dry_the_plan_as_fast_as_the_track() {
        use crate::weather::{Mode, Rain, Scenario};
        // Ten laps on drying ground under clearing skies, on dries.
        let mut w = world(1);
        w.weather.mode = Mode::Scenario;
        w.weather.scenario = Scenario::Clearing;
        w.weather.rain = Rain::Moderate;
        let mut plan = |minutes: u8, cycle_ticks: u64, water: f32| {
            w.weather.cycle_minutes = minutes;
            w.weather_cycle_ticks = cycle_ticks;
            w.tick = cycle_ticks;
            w.wetness = water;
            (service_wet(&w.cars[0], 0, &w), stops(&w, 0))
        };
        // Base drying keeps the track wet for long enough to fit wets...
        assert_eq!(plan(1, 6000, 0.4), (true, false));
        assert_eq!(plan(1, 6000, 0.5), (true, true));
        // ...while 30-second Auto cycles dry it three times faster.
        assert_eq!(plan(0, 3000, 0.4), (false, false));
        assert_eq!(plan(0, 3000, 0.5), (true, false));
    }

    #[test]
    fn grids_start_alike_while_crews_judge_stops_by_driver() {
        use crate::weather::Rain;
        let mut w = world(24);
        let mut mixed_service = false;
        for rain in [Rain::None, Rain::Light, Rain::Moderate, Rain::Heavy] {
            for laps in [3, 5, 10] {
                w.laps = laps;
                for step in 0..=200 {
                    fixed(&mut w, rain, step as f32 / 200.);
                    let grid = (0..24)
                        .map(|i| grid_wet(&w.cars[i], i, &w))
                        .collect::<Vec<_>>();
                    assert!(grid.iter().all(|&wet| wet == grid[0]), "{rain:?} {laps}");
                    let service = (0..24)
                        .map(|i| service_wet(&w.cars[i], i, &w))
                        .collect::<Vec<_>>();
                    mixed_service |= service.contains(&true) && service.contains(&false);
                }
            }
        }
        assert!(mixed_service, "Driver preference still reaches service");
    }

    #[test]
    fn aggression_leans_pit_judgement_while_every_rating_keeps_a_spread() {
        let mut w = world(24);
        let spread = (0..24).map(|i| preference(&w, i)).collect::<Vec<_>>();
        assert_eq!(spread[3], ((3 * 37 + 17) % 101) as f32 / 100.);
        let range = |p: &[f32]| {
            let (low, high) = p
                .iter()
                .fold((1_f32, 0_f32), |(l, h), &x| (l.min(x), h.max(x)));
            (low, high)
        };
        let (low, high) = range(&spread);
        assert!(low < 0.1 && high > 0.9, "Rating 5 spans the whole range");
        for slot in 0..24 {
            w.skills[slot] = Some(100);
        }
        for (rating, bounds) in [(10, (0.6, 1.)), (1, (0., 0.4))] {
            super::super::gr2_ai::aggression::configure(&mut w, &[rating; 24]).unwrap();
            let leaned = (0..24).map(|i| preference(&w, i)).collect::<Vec<_>>();
            let (low, high) = range(&leaned);
            assert!(
                low >= bounds.0 && high <= bounds.1 + 1e-6,
                "{rating}: {low} {high}"
            );
            assert!(high - low > 0.35, "Rating {rating} still spreads the field");
        }
        // Bold drivers judge a stop dearer, cautious ones cheaper.
        let lap = w.tyre_strategy[0].lap_ticks;
        let cautious = pit_loss(lap, preference(&w, 5));
        super::super::gr2_ai::aggression::configure(&mut w, &[10; 24]).unwrap();
        assert!(pit_loss(lap, preference(&w, 5)) > cautious);
        // Humans judge stops as rating 5, and restores keep the captured rule.
        w.skills[0] = None;
        super::super::gr2_ai::aggression::configure(&mut w, &[10; 24]).unwrap();
        assert_eq!(w.tyre_strategy[0].aggression, 5);
        assert_eq!(w.tyre_strategy[1].aggression, 10);
        let saved = strategy_bytes(&w.tyre_strategy);
        let mut template = w.tyre_strategy.clone();
        assert!(restore_strategy(&mut template, &saved).is_ok());
        template[1].aggression = 3;
        assert!(restore_strategy(&mut template, &saved).is_err());
    }

    #[test]
    fn the_ai_checks_weather_once_per_lap() {
        let mut w = world(1);
        fixed(&mut w, crate::weather::Rain::Heavy, 0.6);
        let v = w.cars[0].clone();
        assert!(weather_check(&v, 0, &mut w));
        assert_eq!(w.tyre_strategy[0].checked, 0);
        assert!(!weather_check(&v, 0, &mut w), "Later approach ticks skip");
        let mut next = v.clone();
        next.state.set_u16(0xd4, 1);
        assert!(weather_check(&next, 0, &mut w));
        // The check is saved, so restored worlds skip the same ticks.
        let restored = persistence::restore(&w, persistence::capture(&w)).unwrap();
        assert_eq!(restored.tyre_strategy[0].checked, 1);
    }

    #[test]
    fn drivers_spread_stops_and_respect_remaining_laps() {
        let mut w = world(24);
        w.weather.rain = crate::weather::Rain::Light;
        let choices = |w: &World| (0..24).map(|i| stops(w, i)).collect::<Vec<_>>();
        let marginal = (0..1000)
            .map(|i| i as f32 / 1000.)
            .find(|&water| {
                w.wetness = water;
                let stops = choices(&w);
                stops.contains(&true) && stops.contains(&false)
            })
            .unwrap();
        w.wetness = marginal;
        let early = choices(&w);
        assert_eq!(choices(&w), early, "Preferences must not reroll");
        w.leader_lap = 8;
        assert!(
            choices(&w).iter().all(|stop| !stop),
            "Lapped drivers share leader horizon"
        );
        w.wetness = 1.;
        assert!(
            choices(&w).iter().all(|stop| *stop),
            "Large grip gain can earn a late stop"
        );
        w.leader_lap = 9;
        assert!(choices(&w).iter().all(|stop| !stop));
        // Use a fixed lap duration to isolate the forecast from track geometry.
        for strategy in &mut w.tyre_strategy {
            strategy.lap_ticks = 3000;
        }
        w.leader_lap = 0;
        w.hotlap = true;
        assert!(choices(&w).iter().all(|stop| !stop));
        w.hotlap = false;
        w.pits.clear();
        assert!(choices(&w).iter().all(|stop| !stop));
    }

    #[test]
    fn actual_wheel_forces_and_wear_use_the_equipped_compound() {
        fn forces(wet: bool, water: f32) -> (f32, u16) {
            let mut w = world(1);
            w.tyres[0].wet = wet;
            w.wetness = water;
            w.settings.tyre_wear = 50;
            let mut v = w.cars[0].clone();
            v.definition.set(0xac, 0.);
            v.state.set_vec(0x7c, [1., 0., 0.]);
            v.state.set_vec(0x88, [0., 1., 0.]);
            v.state.set_vec(0x94, [0., 0., 1.]);
            v.state.set_vec(0x64, [100., 0., 30.]);
            v.state.set(0xa0, 35.);
            for i in 0..4 {
                v.state.set(0xa4 + 4 * i, 1.);
            }
            super::super::vehicle::before_world(
                &mut v,
                &mut w,
                [true, false, false, false],
                |_, _| unreachable!(),
            )
            .unwrap();
            (v.state.get(0xa4), v.state.u16(0xde))
        }
        assert!(forces(false, 0.).0 > forces(true, 0.).0);
        assert!(forces(true, 1.).0 > forces(false, 1.).0 * 2.);
        let dry = forces(false, 0.);
        let wet = forces(true, 0.);
        assert!(wet.1 < dry.1, "wet {wet:?}, dry {dry:?}");
    }

    #[test]
    fn a_cars_grip_is_the_share_of_wheel_load_the_vehicle_model_keeps() {
        // The wheel loads the vehicle model keeps, and the grip read beside
        // them, for a car on tyres of `condition` in `water`.
        fn loads(wet: bool, water: f32, condition: u16) -> ([f32; 4], Grip) {
            let mut w = world(1);
            w.tyres[0].wet = wet;
            w.wetness = water;
            let v = &mut w.cars[0];
            v.state.set_u16(0xde, condition);
            v.state.set_vec(0x64, [10., 0., 3.]);
            for i in 0..4 {
                v.state.set(0xa4 + 4 * i, 1.);
            }
            let before = w.clone();
            let grip = car_grip(&w, 0);
            // A read only: nothing in the world changes.
            assert!(w.differing_fields(&before).is_empty());
            let mut v = w.cars[0].clone();
            super::super::vehicle::before_world(&mut v, &mut w, [false; 4], |_, _| unreachable!())
                .unwrap();
            (std::array::from_fn(|i| v.state.get(0xa4 + 4 * i)), grip)
        }
        let (dry, fresh) = loads(false, 0., u16::MAX);
        assert_eq!((fresh.water, fresh.tyre), (1., condition_grip(u16::MAX)));
        for (wet, water, condition) in [
            (false, 0., 32_768),
            (true, 0., u16::MAX),
            (true, 0.6, 16_384),
            (false, 0.2, u16::MAX),
            (true, 1., 0),
        ] {
            let (kept, grip) = loads(wet, water, condition);
            // Wear scales the whole budget; compound and water scale each
            // wheel's load.
            let share = (0..4).map(|i| kept[i] / dry[i]).sum::<f32>() / 4.;
            let expected = condition_grip(condition) * share;
            assert!(
                (grip.tyre * grip.water - expected).abs() < 1e-5,
                "{wet} {water} {condition}: {grip:?} against {expected}"
            );
            assert_eq!(
                grip.tyre,
                condition_grip(condition) * if wet { WET_DRY_GRIP } else { 1. }
            );
            assert_eq!(grip.water == 1., water == 0.);
        }
    }
    #[test]
    fn compounds_trade_dry_grip_and_wear_for_wet_grip() {
        for material in 0..48 {
            for contact in 0..4 {
                assert_eq!(grip(false, material, contact, 0.), 1.);
                assert_eq!(grip(true, material, contact, 0.), WET_DRY_GRIP);
                for water in [0.2, 0.3, 0.4, 0.7, 1.] {
                    assert!(
                        grip(true, material, contact, water)
                            > grip(false, material, contact, water)
                    );
                }
                assert!(grip(false, material, contact, 0.1) > grip(true, material, contact, 0.1));
                // Damp-road losses stay moderate; heavy-water dry grip stays low.
                assert!(grip(false, material, contact, 0.1) > 0.84);
                assert!(grip(false, material, contact, 0.2) > 0.7);
                assert!(grip(false, material, contact, 1.) < 0.26);
                assert!(
                    grip(false, material, contact, 0.149) > grip(true, material, contact, 0.149)
                );
                assert!(
                    grip(false, material, contact, 0.151) < grip(true, material, contact, 0.151)
                );
                assert!(
                    (grip(false, material, contact, 0.15) - grip(true, material, contact, 0.15))
                        .abs()
                        < 1e-6
                );
                assert_eq!(
                    grip(false, material, contact, 1.),
                    crate::weather::grip_factor(material, contact, 1.) * (1. - DRY_WET_LOSS)
                );
            }
        }
        assert_eq!(wear(false, 0.), 1.);
        assert_eq!(wear(true, 0.), 4.);
        assert!((wear(true, 0.15) - 1.75).abs() < 1e-6);
        assert!((wear(true, 0.2) - 4. / 3.).abs() < 1e-6);
        assert_eq!(wear(true, 0.3), 1.);
        assert_eq!(wear(true, 1.), 1.);
    }

    #[test]
    fn dry_grip_cliff_starts_at_thirty_percent_without_a_jump() {
        let dry = |water| grip(false, 2, 0, water);
        let approach_loss = dry(0.2) - dry(0.3);
        let cliff_loss = dry(0.3) - dry(0.4);
        assert!(cliff_loss > 1.5 * approach_loss);
        assert!(dry(0.3) > 0.6 && dry(0.4) < 0.45 && dry(0.5) < 0.26);
        assert!((dry(0.3 - 1e-6) - dry(0.3 + 1e-6)).abs() < 1e-5);
        for step in 1..=1000 {
            assert!(dry(step as f32 / 1000.) < dry((step - 1) as f32 / 1000.));
        }
    }

    #[test]
    fn fresh_grids_fit_for_the_race_their_fuel_allows() {
        use crate::weather::Rain;
        let mut w = world(1);
        let fit = |w: &World| grid_wet(&w.cars[0], 0, w);
        fixed(&mut w, Rain::None, 0.);
        assert!(!fit(&w));
        fixed(&mut w, Rain::Heavy, 0.);
        assert!(fit(&w), "Sustained heavy rain favours wets");
        fixed(&mut w, Rain::None, 1.);
        assert!(fit(&w));
        // A short sprint ends before light rain soaks the track.
        fixed(&mut w, Rain::Light, 0.);
        w.laps = 2;
        assert!(!fit(&w));
    }

    #[test]
    fn a_dry_grid_fits_dries_even_when_the_forecast_favours_wets() {
        use crate::weather::{Mode, Scenario};
        let mut w = world(1);
        w.weather.mode = Mode::Scenario;
        w.weather.scenario = Scenario::PassingRain;
        w.weather_cycle_ticks = 3000;
        // Rain soaks the track during the first lap, before any pit opportunity.
        w.tyre_strategy[0].lap_ticks = 24000;
        let car = &w.cars[0];
        assert!(fit_wet(
            car,
            0,
            &w,
            Some(car.state.u16(0xe0)),
            neutral_pit_loss,
        ));
        assert!(!grid_wet(car, 0, &w));
        assert!(service_wet(car, 0, &w));
    }
}
