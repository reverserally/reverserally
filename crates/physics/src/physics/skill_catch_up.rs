//! Per-car race skill offset driven by each AI's gap to the target human.
//!
//! An AI ahead of the target slows down and one behind speeds up, by a share
//! of lap time that grows with the gap. Gaps are timed at every checkpoint,
//! the finish line included, where both cars have crossed the same line, so
//! they are exact and need no route. It is rubber banding by design: unlike
//! the pace trim it gives back time lost in an incident. A pit stop the other
//! car has yet to make is held out of the gap for a few laps, in case that
//! car makes it, then released.
//!
//! It also holds a race together while the pace trim is still finding the
//! target: an estimate the round was unsure of may have placed the field far
//! from them, and position shows that from the first line where pace needs a
//! clean lap. That assist works whatever the catch-up setting, on a tighter
//! scale and alike both ways. It moves half the way to what a gap asks at
//! every line, because a lap spent building up is a gap already made, and
//! lets go over a lap of the target's lines once the trim holds the pace.
//! Integer arithmetic only.
use super::skill_trim::{Curve, interpolate, nearest, valid};
use super::world::World;
use anyhow::{Result, ensure};

/// Largest lap-time share for an AI ahead, in 1/10000 of the lap time.
pub const MAX_LIMIT: u16 = 2_000;
/// Gap left alone, in ticks: close racing is untouched.
pub const DEAD: i64 = 150;
/// Gap at which the share reaches its limit.
pub const FULL: i64 = 1_000;
/// An AI behind the target speeds up by this fraction of what one ahead
/// slows down by.
pub const BEHIND: (i64, i64) = (1, 2);
/// The share is gone on the target's last lap, so the finish is the
/// player's own. Strength is kept in this many steps.
pub const FADE_LAPS: u16 = 2;
/// A race of at least this many laps also halves the share on the lap before
/// the last. A shorter one keeps it whole until then: fading over two laps
/// would leave it at full strength for little of the race.
pub const LONG_RACE: u16 = 6;
/// While the trim is finding the target's pace: the gap left alone and the
/// gap at which the share reaches its limit, in ticks.
pub const ASSIST_DEAD: i64 = 50;
pub const ASSIST_FULL: i64 = 400;
/// Target laps a gap from before a stop the other car still owes is held in
/// full.
pub const HOLD_LAPS: u32 = 3;
/// Target laps over which a hold then gives way to the live gap.
pub const RELEASE_LAPS: u32 = 2;
/// A gap of more than a lap either way.
const LAPPED: i32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Largest share of lap time an AI ahead slows down by, as the catch-up
    /// setting asks: 0 where it is off.
    pub limit: u16,
    /// Largest share either way while the trim is still finding the target's
    /// pace: 0 where the round's estimate was sure or the round has no trim.
    /// One of the two is set.
    /// Captured separately for dry and wet pace finding, in that order.
    pub assist: [u16; 2],
    /// Human slot the field keeps close to.
    pub target: usize,
    /// This course's response to skill: measured by its probe, or generic.
    pub curve: Curve,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Crossing {
    tick: u64,
    /// Pit stops the car had begun by then.
    stops: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Car {
    /// Timing lines crossed: completed laps times gates, plus this lap's.
    passed: u32,
    /// First line with a recorded crossing. A continuation leaves the lines
    /// before it unknown.
    known: u32,
    /// Pit services begun.
    stops: u16,
    servicing: bool,
    /// Ticks ahead of the target, negative behind, from the latest line both
    /// have crossed; None until there is one.
    lead: Option<i32>,
    /// While a pit stop the other car has yet to make explains the gap.
    hold: Option<Hold>,
    /// Lap-time share the gap asks for, before the fade, in 1/10000:
    /// positive is slower.
    share: i16,
    /// Lap-time share the gap asks of the assist, before it lets go.
    assist: i16,
    /// Share driven with: the larger of `share` at the fade and `assist` at
    /// what it still holds, as of the latest evaluation.
    applied: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hold {
    /// The gap from before the stop.
    gap: i32,
    /// Lines the target had crossed when the hold began.
    since: u32,
}

/// When a car crossed a line it has passed.
enum Line {
    Crossed(Crossing),
    /// More than a lap of lines ago.
    Lapped,
    /// Before a continuation.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatchUp {
    config: Option<Config>,
    /// Timing lines per lap: every checkpoint, the finish line last.
    gates: usize,
    /// Remaining strength, 0..=FADE_LAPS.
    fade: u8,
    /// Lines the target had crossed when the trim was first seen to hold
    /// the pace: the assist lets go over the lap of lines after it.
    found: Option<u32>,
    /// Limit of the last finding stint, kept while its assistance fades.
    assist_limit: u16,
    cars: Vec<Car>,
    /// Each car's latest lap of crossings, in one buffer so a world copies
    /// it in one allocation: slot `s`'s line `n` at `s * gates + n % gates`.
    crossings: Vec<Crossing>,
}

impl CatchUp {
    pub fn disabled(count: usize) -> Self {
        Self {
            config: None,
            gates: 0,
            fade: FADE_LAPS as u8,
            found: None,
            assist_limit: 0,
            cars: vec![Car::default(); count],
            crossings: Vec::new(),
        }
    }

    /// A course without checkpoints has nothing to time gaps at, so it never
    /// catches up.
    pub fn new(config: Option<Config>, count: usize, gates: usize) -> Result<Self> {
        let Some(config) = config.filter(|_| gates > 0) else {
            return Ok(Self::disabled(count));
        };
        ensure!(
            config.limit <= MAX_LIMIT
                && config.assist.iter().all(|a| *a <= MAX_LIMIT)
                && (config.limit > 0 || config.assist != [0; 2])
                && config.target < count
                && valid(&config.curve),
            "Invalid AI catch-up configuration"
        );
        let car = Car {
            known: 1,
            ..Car::default()
        };
        Ok(Self {
            config: Some(config),
            gates,
            fade: FADE_LAPS as u8,
            found: None,
            assist_limit: 0,
            cars: vec![car; count],
            crossings: vec![Crossing::default(); count * gates],
        })
    }

    /// Lap-time share the slot drives with, in 1/10000: positive is slower.
    pub fn share(&self, slot: usize) -> i16 {
        self.cars[slot].applied
    }

    /// Pit services the slot has begun.
    pub fn stops(&self, slot: usize) -> u16 {
        self.cars[slot].stops
    }

    /// The skill whose lap time differs from `skill`'s by the slot's share.
    /// Where the course does not respond to skill it moves as far as it must.
    pub fn apply(&self, slot: usize, skill: u8) -> u8 {
        let (Some(config), share) = (&self.config, self.cars[slot].applied) else {
            return skill;
        };
        if share == 0 {
            return skill;
        }
        let pace = (10_000 + interpolate(&config.curve, skill)) * (10_000 + i64::from(share))
            / 10_000
            - 10_000;
        nearest(&config.curve, pace, skill)
    }

    /// Count each pit service as it begins.
    fn service(&mut self, servicing: &[bool]) {
        for (car, &servicing) in self.cars.iter_mut().zip(servicing) {
            car.stops = car
                .stops
                .saturating_add(u16::from(servicing && !car.servicing));
            car.servicing = servicing;
        }
    }

    /// Share a gap asks for at full strength.
    fn wanted(limit: u16, lead: i32) -> i64 {
        let gap = (i64::from(lead).abs() - DEAD).clamp(0, FULL - DEAD);
        let share = i64::from(limit) * gap / (FULL - DEAD);
        if lead > 0 {
            share
        } else {
            -share * BEHIND.0 / BEHIND.1
        }
    }

    /// Share a gap asks of the assist: the same either way.
    fn assisted(limit: u16, lead: i32) -> i64 {
        let gap = (i64::from(lead).abs() - ASSIST_DEAD).clamp(0, ASSIST_FULL - ASSIST_DEAD);
        let share = i64::from(limit) * gap / (ASSIST_FULL - ASSIST_DEAD);
        if lead > 0 { share } else { -share }
    }

    /// The gap the slot is judged by: the live one, or while a hold lasts the
    /// one from before the stop, given way to the live gap after HOLD_LAPS.
    fn gap(&self, slot: usize) -> Option<i32> {
        let car = &self.cars[slot];
        let live = car.lead?;
        let Some(hold) = car.hold else {
            return Some(live);
        };
        // A held gap never turns the car the other way: at most it is left
        // alone.
        let held = if (hold.gap > 0) != (live > 0) {
            0
        } else {
            i64::from(hold.gap)
        };
        let target = self.config.as_ref().map_or(0, |config| config.target);
        let per_lap = self.gates as i64;
        let lines = i64::from(self.cars[target].passed.saturating_sub(hold.since));
        let released =
            (lines - i64::from(HOLD_LAPS) * per_lap).clamp(0, i64::from(RELEASE_LAPS) * per_lap);
        Some(
            (held + (i64::from(live) - held) * released / (i64::from(RELEASE_LAPS) * per_lap))
                as i32,
        )
    }

    /// When the slot crossed `line`, which it has passed.
    fn line(&self, slot: usize, line: u32) -> Line {
        let car = &self.cars[slot];
        if car.passed - line >= self.gates as u32 {
            Line::Lapped
        } else if line < car.known {
            Line::Unknown
        } else {
            Line::Crossed(self.crossings[slot * self.gates + line as usize % self.gates])
        }
    }

    /// Record line crossings and move the affected cars' shares. `finding`
    /// while the trim has yet to hold the target's pace. Returns the slots
    /// whose applied share changed.
    fn observe(
        &mut self,
        completed: &[u16],
        gates: &[u16],
        ai: &[bool],
        laps: u16,
        phase: (bool, bool),
        tick: u64,
    ) -> Vec<usize> {
        let (finding, wet) = phase;
        let Some((limit, assist, target)) = self
            .config
            .as_ref()
            .map(|config| (config.limit, config.assist[usize::from(wet)], config.target))
        else {
            return Vec::new();
        };
        let per_lap = self.gates as u32;
        let mut crossed = vec![false; self.cars.len()];
        for slot in 0..self.cars.len() {
            let passed = u32::from(completed[slot]) * per_lap + u32::from(gates[slot]);
            let car = &mut self.cars[slot];
            if passed == car.passed {
                continue;
            }
            // A count that jumps is a continuation, not a crossing.
            crossed[slot] = passed == car.passed + 1;
            car.passed = passed;
            if crossed[slot] {
                self.crossings[slot * self.gates + passed as usize % self.gates] = Crossing {
                    tick,
                    stops: car.stops,
                };
            } else {
                car.known = passed + 1;
                car.lead = None;
                car.hold = None;
            }
        }
        let line = self.cars[target].passed;
        if crossed[target] && gates[target] == 0 {
            // The target's finish line: whole until the last lap, with a
            // lap at half before it in a long race.
            let window = if laps >= LONG_RACE { FADE_LAPS } else { 1 };
            let left = laps
                .saturating_sub(completed[target])
                .saturating_sub(1)
                .min(window);
            self.fade = (left * FADE_LAPS / window) as u8;
        }
        if finding {
            self.assist_limit = assist;
            if self.found.take().is_some() {
                for car in &mut self.cars {
                    car.assist = 0;
                }
            }
        } else {
            self.found.get_or_insert(line);
        }
        // Lines of a lap the assist still holds.
        let held = i64::from(self.found.map_or(per_lap, |since| {
            per_lap.saturating_sub(line.saturating_sub(since))
        }));
        let ticks = |from: u64| i32::try_from(tick - from).map_or(LAPPED, |gap| gap.min(LAPPED));
        let owed = |a: u16, b: u16| i32::from(a) - i32::from(b);
        // A step at each of the car's lines and the target's: about the full
        // limit a lap, and no single line spans the whole range of skill.
        let step = u64::from(limit).div_ceil(2 * self.gates as u64) as i64;
        let mut changed = Vec::new();
        for slot in 0..self.cars.len() {
            if slot == target || !ai[slot] || !(crossed[slot] || crossed[target]) {
                continue;
            }
            let (car, aim) = (self.cars[slot], self.cars[target]);
            // The gap on a line both cars have crossed, and the pit stops the
            // target had made beyond this car's when each crossed it.
            let measured = if crossed[target] && car.passed >= line {
                // The target reaches a line this car has already crossed.
                Some(match self.line(slot, line) {
                    Line::Crossed(at) => Some((ticks(at.tick), owed(aim.stops, at.stops))),
                    Line::Lapped => Some((LAPPED, owed(aim.stops, car.stops))),
                    Line::Unknown => None,
                })
            } else if crossed[slot] && car.passed <= line {
                // This car reaches a line the target crossed earlier.
                Some(match self.line(target, car.passed) {
                    Line::Crossed(at) => Some((-ticks(at.tick), owed(at.stops, car.stops))),
                    Line::Lapped => Some((-LAPPED, owed(aim.stops, car.stops))),
                    Line::Unknown => None,
                })
            } else {
                None
            };
            let (mut lead, mut hold) = (car.lead, car.hold);
            match measured {
                None => {}
                Some(None) => (lead, hold) = (None, None),
                Some(Some((gap, owed))) => {
                    if (gap > 0 && owed > 0) || (gap < 0 && owed < 0) {
                        // The gap leans the way of a pit stop the other car
                        // has yet to make: hold the one from before it.
                        hold.get_or_insert(Hold {
                            gap: lead.unwrap_or(0),
                            since: aim.passed,
                        });
                    } else {
                        hold = None;
                    }
                    lead = Some(gap);
                }
            }
            (self.cars[slot].lead, self.cars[slot].hold) = (lead, hold);
            let gap = self.gap(slot);
            let wanted = gap.map_or(0, |gap| Self::wanted(limit, gap));
            let share =
                (i64::from(car.share) + (wanted - i64::from(car.share)).clamp(-step, step)) as i16;
            // The assist cannot wait a lap for its share: half of what is
            // missing at each line, which also keeps a long sector from
            // overshooting the gap it closes.
            let missing =
                gap.map_or(0, |gap| Self::assisted(self.assist_limit, gap)) - i64::from(car.assist);
            let help = (i64::from(car.assist) + missing - missing / 2) as i16;
            let faded = i64::from(share) * i64::from(self.fade) / i64::from(FADE_LAPS);
            let holding = i64::from(help) * held / i64::from(per_lap);
            let applied = if holding.abs() > faded.abs() {
                holding
            } else {
                faded
            } as i16;
            let car = &mut self.cars[slot];
            car.share = share;
            car.assist = help;
            if applied != car.applied {
                car.applied = applied;
                changed.push(slot);
            }
        }
        changed
    }

    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.bool(self.config.is_some());
        if let Some(config) = &self.config {
            out.0.extend(config.limit.to_le_bytes());
            for assist in config.assist {
                out.0.extend(assist.to_le_bytes());
            }
            out.usize(config.target);
            out.0.push(config.curve.len() as u8);
            for (skill, value) in &config.curve {
                out.0.push(*skill);
                out.0.extend(value.to_le_bytes());
            }
            out.usize(self.gates);
            out.0.push(self.fade);
            out.bool(self.found.is_some());
            out.0.extend(self.found.unwrap_or(0).to_le_bytes());
            out.0.extend(self.assist_limit.to_le_bytes());
            for (car, crossings) in self
                .cars
                .iter()
                .zip(self.crossings.chunks_exact(self.gates))
            {
                out.0.extend(car.passed.to_le_bytes());
                out.0.extend(car.known.to_le_bytes());
                out.0.extend(car.stops.to_le_bytes());
                out.bool(car.servicing);
                out.bool(car.lead.is_some());
                out.0.extend(car.lead.unwrap_or(0).to_le_bytes());
                out.bool(car.hold.is_some());
                let hold = car.hold.unwrap_or(Hold { gap: 0, since: 0 });
                out.0.extend(hold.gap.to_le_bytes());
                out.0.extend(hold.since.to_le_bytes());
                out.0.extend(car.share.to_le_bytes());
                out.0.extend(car.assist.to_le_bytes());
                out.0.extend(car.applied.to_le_bytes());
                for crossing in crossings {
                    out.u64(crossing.tick);
                    out.0.extend(crossing.stops.to_le_bytes());
                }
            }
        }
        out.0
    }

    /// Restore mutable state into a catch-up configured from the captured
    /// round.
    pub(super) fn restore(
        &mut self,
        input: &mut super::state_bytes::Reader,
        tick: u64,
    ) -> Result<()> {
        ensure!(
            input.bool()? == self.config.is_some(),
            "Saved AI catch-up mode differs"
        );
        let Some(config) = self.config.clone() else {
            return Ok(());
        };
        let limit = u16::from_le_bytes(input.bytes()?);
        let assist = [
            u16::from_le_bytes(input.bytes()?),
            u16::from_le_bytes(input.bytes()?),
        ];
        let target = input.usize()?;
        let [knots] = input.bytes()?;
        let mut curve = Curve::with_capacity(usize::from(knots));
        for _ in 0..knots {
            let [skill] = input.bytes()?;
            curve.push((skill, i32::from_le_bytes(input.bytes()?)));
        }
        ensure!(
            (Config {
                limit,
                assist,
                target,
                curve
            }) == config
                && input.usize()? == self.gates,
            "Saved AI catch-up configuration differs"
        );
        let [fade] = input.bytes()?;
        let found = input.bool()?;
        let since = u32::from_le_bytes(input.bytes()?);
        let assist_limit = u16::from_le_bytes(input.bytes()?);
        ensure!(
            u16::from(fade) <= FADE_LAPS
                && (found || since == 0)
                && (assist_limit == 0 || assist.contains(&assist_limit)),
            "Invalid saved AI catch-up"
        );
        let mut cars = Vec::with_capacity(self.cars.len());
        let mut crossings = Vec::with_capacity(self.crossings.len());
        for slot in 0..self.cars.len() {
            let passed = u32::from_le_bytes(input.bytes()?);
            let known = u32::from_le_bytes(input.bytes()?);
            let stops = u16::from_le_bytes(input.bytes()?);
            let servicing = input.bool()?;
            let present = input.bool()?;
            let lead = i32::from_le_bytes(input.bytes()?);
            let held = input.bool()?;
            let hold = Hold {
                gap: i32::from_le_bytes(input.bytes()?),
                since: u32::from_le_bytes(input.bytes()?),
            };
            let share = i16::from_le_bytes(input.bytes()?);
            let help = i16::from_le_bytes(input.bytes()?);
            let applied = i16::from_le_bytes(input.bytes()?);
            for _ in 0..self.gates {
                let crossing = Crossing {
                    tick: input.u64()?,
                    stops: u16::from_le_bytes(input.bytes()?),
                };
                ensure!(
                    crossing.tick <= tick && crossing.stops <= stops,
                    "Invalid saved AI catch-up crossing"
                );
                crossings.push(crossing);
            }
            let (limit, assist) = (limit as i16, assist[0].max(assist[1]) as i16);
            let most = limit.max(assist);
            ensure!(
                (1..=passed.saturating_add(1)).contains(&known)
                    && (present || lead == 0)
                    && (-LAPPED..=LAPPED).contains(&lead)
                    && (if held {
                        present && (-LAPPED..=LAPPED).contains(&hold.gap)
                    } else {
                        hold == Hold { gap: 0, since: 0 }
                    })
                    && (-limit..=limit).contains(&share)
                    && (-assist..=assist).contains(&help)
                    && (-most..=most).contains(&applied)
                    && (slot != target || (share, help, applied, held) == (0, 0, 0, false)),
                "Invalid saved AI catch-up car"
            );
            cars.push(Car {
                passed,
                known,
                stops,
                servicing,
                lead: present.then_some(lead),
                hold: held.then_some(hold),
                share,
                assist: help,
                applied,
            });
        }
        // A hold counts the target's lines from when it began, as the
        // assist does from when the pace was found.
        let now = cars[target].passed;
        ensure!(
            cars.iter()
                .all(|car| car.hold.is_none_or(|hold| hold.since <= now))
                && since <= now,
            "Invalid saved AI catch-up hold"
        );
        self.fade = fade;
        self.found = found.then_some(since);
        self.assist_limit = assist_limit;
        self.cars = cars;
        self.crossings = crossings;
        Ok(())
    }
}

/// Count every car's pit services as they begin, each tick.
pub fn advance(world: &mut World) {
    if world.skill_randomisation.catch_up.config.is_none() {
        return;
    }
    let servicing: Vec<bool> = (0..world.cars.len())
        .map(|slot| super::pits::servicing(world, slot))
        .collect();
    world.skill_randomisation.catch_up.service(&servicing);
}

/// Feed tick-aligned completed lap counts and gates passed on the current
/// lap from race scoring. A context without gates is valid only before any
/// car has completed a lap.
pub fn observe(world: &mut World, completed: &[u16], gates: &[u16], laps: u16) -> Result<()> {
    if world.skill_randomisation.catch_up.config.is_none() {
        return Ok(());
    }
    let start;
    let gates = if gates.is_empty() {
        ensure!(
            completed.iter().all(|laps| *laps == 0),
            "AI catch-up requires checkpoint progress"
        );
        start = vec![0; completed.len()];
        &start
    } else {
        gates
    };
    // A finished car keeps the share it crossed the line with.
    let ai: Vec<bool> = (0..world.cars.len())
        .map(|slot| world.skills[slot].is_some() && world.cars[slot].state.raw[2] != 2)
        .collect();
    let tick = world.tick;
    let trim = &world.skill_randomisation.trim;
    if trim.finished() {
        return Ok(());
    }
    let phase = (trim.finding(), trim.wet_sectors());
    for slot in world
        .skill_randomisation
        .catch_up
        .observe(completed, gates, &ai, laps, phase, tick)
    {
        super::skill_randomisation::refresh(world, slot);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::skill_trim::GENERIC;

    fn catch_up(limit: u16, count: usize, gates: usize) -> CatchUp {
        CatchUp::new(
            Some(Config {
                limit,
                assist: [0; 2],
                target: 0,
                curve: GENERIC.to_vec(),
            }),
            count,
            gates,
        )
        .unwrap()
    }

    /// Catch-up off and the assist at `limit`, three timing lines a lap.
    fn assist(limit: u16, count: usize) -> CatchUp {
        CatchUp::new(
            Some(Config {
                limit: 0,
                assist: [limit; 2],
                target: 0,
                curve: GENERIC.to_vec(),
            }),
            count,
            3,
        )
        .unwrap()
    }

    /// Every listed slot crosses its next timing line at `tick`, the trim
    /// still finding the target's pace.
    fn cross(state: &mut CatchUp, slots: &[usize], laps: u16, tick: u64) -> Vec<usize> {
        cross_while(state, slots, laps, (true, false), tick)
    }

    fn cross_while(
        state: &mut CatchUp,
        slots: &[usize],
        laps: u16,
        phase: (bool, bool),
        tick: u64,
    ) -> Vec<usize> {
        let per_lap = state.gates as u32;
        let mut passed: Vec<u32> = state.cars.iter().map(|car| car.passed).collect();
        for slot in slots {
            passed[*slot] += 1;
        }
        let completed: Vec<u16> = passed.iter().map(|n| (n / per_lap) as u16).collect();
        let gates: Vec<u16> = passed.iter().map(|n| (n % per_lap) as u16).collect();
        let ai: Vec<bool> = (0..passed.len()).map(|slot| slot != 0).collect();
        state.observe(&completed, &gates, &ai, laps, phase, tick)
    }

    /// One pit service for each listed slot.
    fn stop(state: &mut CatchUp, slots: &[usize]) {
        let servicing: Vec<bool> = (0..state.cars.len())
            .map(|slot| slots.contains(&slot))
            .collect();
        state.service(&servicing);
        state.service(&vec![false; servicing.len()]);
    }

    /// The gaps the AI are judged by.
    fn gaps(state: &CatchUp) -> Vec<Option<i32>> {
        (1..state.cars.len()).map(|slot| state.gap(slot)).collect()
    }

    #[test]
    fn cars_ahead_slow_down_and_cars_behind_speed_up_by_half_as_much() {
        // One timing line a lap. Slot 1 leads the player by 12 s, slot 2 by
        // 1 s, slot 3 trails by 12 s and slot 4 by 5 s.
        let mut state = catch_up(600, 5, 1);
        assert!(cross(&mut state, &[1], 20, 2_000).is_empty());
        cross(&mut state, &[2], 20, 3_100);
        assert_eq!(cross(&mut state, &[0], 20, 3_200), [1]);
        assert_eq!(state.cars[1].lead, Some(1_200));
        assert_eq!(state.cars[2].lead, Some(100));
        // No lap spans the whole range: half the limit a step.
        assert_eq!([1, 2].map(|slot| state.share(slot)), [300, 0]);
        assert_eq!(cross(&mut state, &[4], 20, 3_700), [4]);
        assert_eq!(cross(&mut state, &[3], 20, 4_400), [3]);
        assert_eq!(state.cars[3].lead, Some(-1_200));
        let behind = -600 * (500 - DEAD) / (FULL - DEAD) / 2;
        assert_eq!(
            [3, 4].map(|slot| i64::from(state.share(slot))),
            [-300, behind]
        );
        // A lap later the gaps are unchanged and the steps complete.
        cross(&mut state, &[1], 20, 4_000);
        assert_eq!(state.share(1), 600);
        cross(&mut state, &[2], 20, 5_100);
        cross(&mut state, &[0], 20, 5_200);
        cross(&mut state, &[4], 20, 5_700);
        cross(&mut state, &[3], 20, 6_400);
        assert_eq!(
            [1, 2, 3, 4].map(|slot| i64::from(state.share(slot))),
            [600, 0, -300, behind]
        );
        // Slower is a lower skill, faster a higher one, by the share of lap
        // time on this course's response.
        let pace = |skill: u8| 10_000 + interpolate(&GENERIC, skill);
        let (slow, fast) = (state.apply(1, 90), state.apply(3, 90));
        assert!(slow < 90 && fast > 90, "{slow} {fast}");
        assert!((pace(slow) * 10_000 / pace(90) - 10_600).abs() <= 30);
        assert!((pace(fast) * 10_000 / pace(90) - 9_700).abs() <= 30);
        assert_eq!((state.apply(2, 90), state.apply(0, 90)), (90, 90));
        // Where the course does not respond to skill it crosses the flat part.
        let mut flat = catch_up(600, 2, 1);
        flat.config.as_mut().unwrap().curve = vec![(0, 2_000), (88, 0), (100, 0), (200, -900)];
        flat.cars[1].applied = 100;
        assert!(flat.apply(1, 100) < 88);
        // A closing gap releases the car again.
        cross(&mut state, &[1], 20, 7_100);
        cross(&mut state, &[0], 20, 7_200);
        assert_eq!(state.cars[1].lead, Some(100));
        assert_eq!(state.share(1), 300);
    }

    #[test]
    fn every_checkpoint_times_the_gap_and_moves_the_share_a_little() {
        // Three timing lines a lap: two checkpoints, then the finish. A step
        // is a sixth of the limit.
        let mut state = catch_up(600, 3, 3);
        cross(&mut state, &[1], 20, 1_000);
        // The player's first checkpoint, long before the finish, times slot
        // 1 12 s ahead.
        assert_eq!(cross(&mut state, &[0], 20, 2_200), [1]);
        assert_eq!(state.cars[0].passed, 1);
        assert_eq!((state.cars[1].lead, state.share(1)), (Some(1_200), 100));
        // Slot 2 reaches it 12 s behind.
        assert_eq!(cross(&mut state, &[2], 20, 3_400), [2]);
        assert_eq!((state.cars[2].lead, state.share(2)), (Some(-1_200), -100));
        // Each car moves at its own lines and the player's, by a step each.
        cross(&mut state, &[1], 20, 2_000);
        assert_eq!(state.share(1), 200);
        assert_eq!(cross(&mut state, &[0], 20, 3_200), [1, 2]);
        assert_eq!(state.cars[1].lead, Some(1_200));
        assert_eq!([1, 2].map(|slot| state.share(slot)), [300, -200]);
        for (tick, slots) in [(3_000, [1]), (4_200, [0]), (4_600, [2])] {
            cross(&mut state, &slots, 20, tick);
        }
        assert_eq!([1, 2].map(|slot| state.share(slot)), [500, -300]);
        // A car keeps a lap of crossings: two lines up is still timed.
        let mut state = catch_up(600, 2, 3);
        for tick in [1_000, 1_200, 1_400] {
            cross(&mut state, &[1], 20, tick);
        }
        cross(&mut state, &[0], 20, 1_500);
        assert_eq!(state.cars[1].lead, Some(500));
        // A lap of lines up saturates.
        for tick in [1_800, 2_200] {
            cross(&mut state, &[1], 20, tick);
        }
        cross(&mut state, &[0], 20, 2_300);
        assert_eq!(state.cars[1].lead, Some(LAPPED));
    }

    #[test]
    fn a_gap_a_pit_stop_explains_is_held_for_a_few_laps_then_released() {
        // 30 s laps. Slot 1 leads the player by 4 s and slot 2 trails by 4 s.
        let mut state = catch_up(600, 3, 1);
        cross(&mut state, &[1], 20, 3_000);
        cross(&mut state, &[0], 20, 3_400);
        cross(&mut state, &[2], 20, 3_800);
        assert_eq!(gaps(&state), [Some(400), Some(-400)]);
        // The player's 15 s stop: slot 1 seems 19 s ahead and slot 2 11 s
        // ahead, but both still owe the player that stop. Slot 1 keeps its
        // 4 s; slot 2's held 4 s behind would speed it away from the player,
        // so it is left alone.
        stop(&mut state, &[0]);
        cross(&mut state, &[1], 20, 6_000);
        cross(&mut state, &[2], 20, 6_800);
        cross(&mut state, &[0], 20, 7_900);
        assert_eq!(gaps(&state), [Some(400), Some(0)]);
        assert_eq!(state.cars[2].lead, Some(1_100));
        let ahead = 600 * (400 - DEAD) / (FULL - DEAD);
        assert_eq!([1, 2].map(|slot| i64::from(state.share(slot))), [ahead, 0]);
        // Slot 1 crosses its next line before stopping: the player's
        // crossing of it still compares one stop against none.
        cross(&mut state, &[1], 20, 9_000);
        stop(&mut state, &[1]);
        assert_eq!(state.stops(1), state.stops(0));
        cross(&mut state, &[2], 20, 9_800);
        cross(&mut state, &[0], 20, 10_900);
        assert_eq!(gaps(&state), [Some(400), Some(0)]);
        // After its own stop slot 1 is 6 s ahead, like for like: the live
        // gap counts again. Slot 2 never stops: three of the player's laps
        // after the hold began it gives way to the live 13 s over two more.
        cross(&mut state, &[1], 20, 13_500);
        let mut held = Vec::new();
        for lap in 0..4 {
            cross(&mut state, &[2], 20, 12_800 + 3_000 * lap);
            cross(&mut state, &[0], 20, 14_100 + 3_000 * lap);
            held.push(state.gap(2));
        }
        assert_eq!(state.gap(1), Some(600));
        assert_eq!(held, [Some(0), Some(0), Some(650), Some(1_300)]);

        // Slot 1 stops 6 s ahead and comes out 9 s behind: its own extra
        // stop holds a gap that would slow it, so it is left alone. Slot 2
        // stops 26 s ahead and still leads by 11 s: a stop the player has yet
        // to make never hides a lead.
        let mut state = catch_up(600, 3, 1);
        cross(&mut state, &[2], 20, 1_000);
        cross(&mut state, &[1], 20, 3_000);
        cross(&mut state, &[0], 20, 3_600);
        assert_eq!(gaps(&state), [Some(600), Some(2_600)]);
        stop(&mut state, &[1, 2]);
        cross(&mut state, &[2], 20, 5_500);
        cross(&mut state, &[0], 20, 6_600);
        cross(&mut state, &[1], 20, 7_500);
        assert_eq!(gaps(&state), [Some(0), Some(1_100)]);
        // The player stops too: like for like again.
        stop(&mut state, &[0]);
        cross(&mut state, &[1], 20, 10_300);
        cross(&mut state, &[0], 20, 11_100);
        assert_eq!(state.gap(1), Some(800));
        // A held service counts once.
        let mut state = catch_up(600, 2, 1);
        for _ in 0..3 {
            state.service(&[false, true]);
        }
        assert_eq!(state.stops(1), 1);
    }

    #[test]
    fn lapped_cars_saturate_and_the_share_fades_out_before_the_finish() {
        let mut state = catch_up(1_200, 3, 1);
        // Slot 1 is two laps up when the player completes its first.
        cross(&mut state, &[1], 6, 1_000);
        cross(&mut state, &[1], 6, 2_000);
        cross(&mut state, &[0], 6, 2_500);
        assert_eq!(state.cars[1].lead, Some(LAPPED));
        // Slot 2 completes its first lap after the player's fifth.
        for lap in 2..=5u64 {
            cross(&mut state, &[0], 6, 2_500 * lap);
        }
        assert_eq!(state.share(1), 0, "gone on the player's last lap");
        assert_eq!(state.fade, 0);
        cross(&mut state, &[2], 6, 12_600);
        assert_eq!(state.cars[2].lead, Some(-LAPPED));
        assert_eq!(state.share(2), 0);
        // A long race: full strength with three or more laps left, half
        // with two. A shorter one keeps it whole until its last lap.
        for (laps, shares) in [
            (6, [600, 1_200, 1_200, 600, 0, 0]),
            (5, [600, 1_200, 1_200, 0, 0, 0]),
        ] {
            let mut state = catch_up(1_200, 2, 1);
            cross(&mut state, &[1], laps, 1_000);
            for (lap, expected) in (1u64..).zip(shares).take(usize::from(laps)) {
                cross(&mut state, &[1], laps, 1_000 + 3_000 * lap);
                cross(&mut state, &[0], laps, 3_000 * lap);
                assert_eq!(state.share(1), expected, "lap {lap} of {laps}");
            }
        }
        // The fade follows the finish line, not a checkpoint: three laps of
        // two lines are whole for two of them.
        let mut state = catch_up(1_200, 2, 2);
        for tick in [100, 200, 300] {
            cross(&mut state, &[1], 3, tick);
        }
        for (tick, expected) in [(1_500, (2, 300)), (2_500, (2, 600)), (3_500, (2, 900))] {
            cross(&mut state, &[0], 3, tick);
            assert_eq!((state.fade, state.share(1)), expected, "{tick}");
        }
        cross(&mut state, &[0], 3, 4_500);
        assert_eq!((state.fade, state.share(1)), (0, 0));
        // A count that jumps is a continuation: the gap is unknown again.
        let mut state = catch_up(600, 2, 2);
        let jumped = state.observe(&[4, 4], &[0, 1], &[false, true], 20, (true, false), 9_000);
        assert!(jumped.is_empty());
        assert_eq!((state.cars[1].lead, state.cars[1].known), (None, 10));
        // The player reaches the line slot 1 jumped to: no crossing to time.
        cross(&mut state, &[0], 20, 9_100);
        assert_eq!(state.cars[1].lead, None);
    }

    #[test]
    fn a_first_wet_stint_rearms_assist_on_a_known_course_even_on_the_final_lap() {
        let mut state = CatchUp::new(
            Some(Config {
                limit: 0,
                assist: [0, 600],
                target: 0,
                curve: GENERIC.to_vec(),
            }),
            2,
            1,
        )
        .unwrap();
        let mut line = |lap: u16, phase| {
            let tick = u64::from(lap) * 1_000;
            state.observe(
                &[lap - 1, lap],
                &[0, 0],
                &[false, true],
                4,
                phase,
                tick - 400,
            );
            state.observe(&[lap, lap], &[0, 0], &[false, true], 4, phase, tick);
            state.share(1)
        };
        assert_eq!(line(1, (false, false)), 0);
        assert_eq!(line(2, (false, false)), 0);
        assert!(line(3, (true, true)) > 0);
        assert_eq!(line(4, (false, true)), 0);
    }

    #[test]
    fn fading_assist_follows_an_overtake_at_the_outgoing_stints_strength() {
        // Same dry stint, then a wet-to-dry release with no dry assist.
        for wet in [false, true] {
            let mut state = assist(600, 2);
            if wet {
                state.config.as_mut().unwrap().assist = [0, 600];
            }
            let empty = state.clone();
            for line in 1..=4 {
                let tick = 1000 * line;
                cross_while(&mut state, &[0], 8, (true, wet), tick);
                cross_while(&mut state, &[1], 8, (true, wet), tick + 600);
            }
            assert!(state.share(1) < 0);
            // Pace is found and the formerly trailing AI crosses 2s ahead.
            cross_while(&mut state, &[1], 8, (false, false), 4800);
            cross_while(&mut state, &[0], 8, (false, false), 5000);
            let mut restored = empty;
            let bytes = state.state_bytes();
            restored
                .restore(&mut super::super::state_bytes::Reader::new(&bytes), 5000)
                .unwrap();
            for run in [&mut state, &mut restored] {
                cross_while(run, &[1], 8, (false, false), 5800);
                cross_while(run, &[0], 8, (false, false), 6000);
                assert!(run.share(1) > 0, "the leading AI must slow during release");
                cross_while(run, &[1], 8, (false, false), 6800);
                cross_while(run, &[0], 8, (false, false), 7000);
                assert_eq!(run.share(1), 0);
            }
            assert_eq!(restored, state);
        }
    }

    #[test]
    fn the_assist_holds_the_field_close_while_the_pace_is_found_then_lets_go() {
        // Catch-up is off and the trim is finding the player. Slot 1 leads
        // them by 2 s at every line and slot 2 trails by 6 s, in a race of
        // three laps.
        let mut state = assist(600, 3);
        state.config.as_mut().unwrap().assist = [0, 600];
        let line = |state: &mut CatchUp, number: u64, finding: bool| {
            let tick = 1_000 * number;
            cross_while(state, &[1], 3, (finding, finding), tick - 200);
            cross_while(state, &[0], 3, (finding, finding), tick);
            cross_while(state, &[2], 3, (finding, finding), tick + 600);
            [1, 2].map(|slot| i64::from(state.share(slot)))
        };
        // A tighter scale than the setting's, and alike both ways: 2 s ahead
        // asks for three sevenths of the limit, 6 s behind for all of it.
        let ahead = 600 * (200 - ASSIST_DEAD) / (ASSIST_FULL - ASSIST_DEAD);
        // Half of what is missing at each car's lines and the player's, so
        // the first line a gap is timed on already gives half its share.
        assert_eq!(line(&mut state, 1, true), [ahead - ahead / 2, -300]);
        assert_eq!(line(&mut state, 2, true), [ahead - ahead / 8, -525]);
        for number in 3..=6 {
            line(&mut state, number, true);
        }
        assert_eq!(line(&mut state, 7, true), [ahead, -600]);
        // The last lap of a short race does not end it: the pace does. It
        // lets go over a lap of the player's lines from the one they had
        // crossed when the pace was found.
        assert_eq!((state.fade, state.found), (0, None));
        let mut shares = Vec::new();
        for number in 8..=10 {
            shares.push(line(&mut state, number, false));
        }
        assert_eq!(state.found, Some(7));
        assert_eq!(shares, [[ahead * 2 / 3, -400], [ahead / 3, -200], [0, 0]]);
        // It is saved with the rest.
        let bytes = state.state_bytes();
        let mut restored = state.clone();
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        restored.restore(&mut input, 20_000).unwrap();
        input.finish().unwrap();
        assert_eq!(restored, state);
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        assert!(assist(500, 3).restore(&mut input, 20_000).is_err());
        let mut beyond = state.clone();
        beyond.cars[1].assist = 601;
        let bytes = beyond.state_bytes();
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        assert!(restored.restore(&mut input, 20_000).is_err());

        // The larger of the two is driven with. Slot 1 leads by 4 s: Low
        // asks for little at that gap and the assist for all it has.
        let both = |limit, assist| {
            CatchUp::new(
                Some(Config {
                    limit,
                    assist: [assist; 2],
                    target: 0,
                    curve: GENERIC.to_vec(),
                }),
                2,
                1,
            )
            .unwrap()
        };
        let lap = |state: &mut CatchUp, number: u64, finding: bool| {
            cross_while(state, &[1], 20, (finding, false), 3_000 * number - 400);
            cross_while(state, &[0], 20, (finding, false), 3_000 * number);
            i64::from(state.share(1))
        };
        let setting = 300 * (400 - DEAD) / (FULL - DEAD);
        let mut state = both(300, 600);
        assert_eq!(lap(&mut state, 1, true), 300);
        assert_eq!((2..=6).map(|n| lap(&mut state, n, true)).last(), Some(600));
        // The pace found, the setting's own share remains: with one line a
        // lap the assist is gone at the player's next.
        assert_eq!(lap(&mut state, 7, false), setting);
        // A setting that asks for more than the assist is the one applied.
        let mut state = both(1_200, 100);
        let strong = 1_200 * (400 - DEAD) / (FULL - DEAD);
        assert_eq!(
            (1..=3).map(|n| lap(&mut state, n, true)).last(),
            Some(strong)
        );
        // Neither set is nothing to configure.
        assert!(CatchUp::new(Some(both(300, 0).config.unwrap()), 2, 1).is_ok());
        let mut neither = both(300, 0).config.unwrap();
        neither.limit = 0;
        assert!(CatchUp::new(Some(neither), 2, 1).is_err());
    }

    #[test]
    fn state_roundtrips_and_rejects_invalid_or_foreign_records() {
        let mut current = catch_up(600, 3, 2);
        cross(&mut current, &[1], 20, 2_000);
        cross(&mut current, &[0], 20, 3_200);
        stop(&mut current, &[2]);
        cross(&mut current, &[2], 20, 4_400);
        assert_ne!((current.share(1), current.share(2)), (0, 0));
        assert!(current.cars[2].hold.is_some());
        let bytes = current.state_bytes();
        let mut restored = catch_up(600, 3, 2);
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        restored.restore(&mut input, 5_000).unwrap();
        input.finish().unwrap();
        assert_eq!(restored, current);
        for end in 0..bytes.len() {
            let mut input = super::super::state_bytes::Reader::new(&bytes[..end]);
            assert!(catch_up(600, 3, 2).restore(&mut input, 5_000).is_err());
        }
        for mut other in [
            catch_up(500, 3, 2),
            catch_up(600, 3, 3),
            CatchUp::disabled(3),
        ] {
            let mut input = super::super::state_bytes::Reader::new(&bytes);
            assert!(other.restore(&mut input, 5_000).is_err());
        }
        let mut input = super::super::state_bytes::Reader::new(&bytes);
        assert!(catch_up(600, 3, 2).restore(&mut input, 4_000).is_err());
        let mut beyond = current.clone();
        beyond.cars[1].applied = 601;
        let mut stopped = current.clone();
        stopped.cars[2].stops = 0;
        let mut early = current.clone();
        early.cars[2].hold.as_mut().unwrap().since = 2;
        let mut orphan = current.clone();
        orphan.cars[2].lead = None;
        for invalid in [beyond, stopped, early, orphan] {
            let bytes = invalid.state_bytes();
            let mut input = super::super::state_bytes::Reader::new(&bytes);
            assert!(catch_up(600, 3, 2).restore(&mut input, 5_000).is_err());
        }
        assert_eq!(CatchUp::disabled(3).state_bytes(), [0]);
        assert_eq!(CatchUp::disabled(3).apply(1, 90), 90);
        let config = |limit, target| Config {
            limit,
            assist: [0; 2],
            target,
            curve: GENERIC.to_vec(),
        };
        for (limit, target) in [(0, 0), (MAX_LIMIT + 1, 0), (600, 3)] {
            assert!(CatchUp::new(Some(config(limit, target)), 3, 2).is_err());
        }
        // No checkpoints, nothing to time.
        assert_eq!(
            CatchUp::new(Some(config(600, 0)), 3, 0).unwrap(),
            CatchUp::disabled(3)
        );
    }
}
