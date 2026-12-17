//! Independent, simulation-timed skill variation; never consumes the physics RNG.
use super::skill_catch_up::CatchUp;
use super::skill_trim::Trim;
use super::world::World;
use anyhow::{Result, ensure};

/// What a reroll offsets. Dynamic rounds vary each driver along the captured
/// pace curve, so the field keeps its allocated range; otherwise raw skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Variation {
    /// Uniform skill offset within 0..=20 points either side.
    Skill(u8),
    /// Uniform pace offset within 0..=3 levels either side, held to 1..=10,
    /// plus each slot's season driver form in skill points.
    Pace {
        radius: u8,
        levels: [u8; 10],
        paces: Vec<u8>,
        forms: Vec<i16>,
    },
}

fn with_form(skill: u8, form: i16) -> u8 {
    (i16::from(skill) + form).clamp(0, 200) as u8
}

pub const MIN_CHANGE_TICKS: u64 = 3_000;
pub const MAX_CHANGE_TICKS: u64 = 6_000;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Driver {
    rng: u64,
    offset: i16,
    next_change: u64,
}

impl Driver {
    fn sample(&mut self, bound: u64) -> u64 {
        // SplitMix64 with rejection sampling. Each driver owns its own stream.
        loop {
            self.rng = self.rng.wrapping_add(0x9e3779b97f4a7c15);
            let mut value = self.rng;
            value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
            value ^= value >> 31;
            if value >= bound.wrapping_neg() % bound {
                return value % bound;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRandomisation {
    range: u8,
    drivers: Vec<Option<Driver>>,
    /// Captured pace curve, per-slot pace and driver form when offsets are
    /// pace levels.
    pace: Option<([u8; 10], Vec<u8>, Vec<i16>)>,
    pub trim: Trim,
    pub catch_up: CatchUp,
}

impl SkillRandomisation {
    pub fn disabled(count: usize) -> Self {
        Self {
            range: 0,
            drivers: vec![None; count],
            pace: None,
            trim: Trim::disabled(),
            catch_up: CatchUp::disabled(count),
        }
    }

    fn new(skills: &[Option<u8>], variation: Variation, seed: u64) -> Result<Self> {
        let mut state = Self::disabled(skills.len());
        let range = match variation {
            Variation::Skill(range) => {
                ensure!(range <= 20, "AI skill randomisation must be 0..20");
                range
            }
            Variation::Pace {
                radius,
                levels,
                paces,
                forms,
            } => {
                ensure!(
                    radius <= 3
                        && paces.len() == skills.len()
                        && forms.len() == skills.len()
                        && paces.iter().all(|pace| (1..=10).contains(pace))
                        && levels.windows(2).all(|pair| pair[0] <= pair[1])
                        && skills
                            .iter()
                            .zip(&paces)
                            .zip(&forms)
                            .all(|((skill, pace), form)| skill
                                .is_none_or(|skill| skill
                                    == with_form(levels[usize::from(*pace) - 1], *form))),
                    "Invalid AI pace randomisation"
                );
                if radius > 0 {
                    state.pace = Some((levels, paces, forms));
                }
                radius
            }
        };
        state.range = range;
        if range > 0 {
            for (slot, skill) in skills.iter().enumerate() {
                if skill.is_some() {
                    state.drivers[slot] = Some(Driver {
                        rng: seed.wrapping_add((slot as u64).wrapping_mul(0xd1b54a32d192ed03)),
                        offset: 0,
                        next_change: 0,
                    });
                    state.reroll(slot, 0);
                }
            }
        }
        Ok(state)
    }

    fn reroll(&mut self, slot: usize, tick: u64) {
        let driver = self.drivers[slot].as_mut().unwrap();
        driver.offset = driver.sample(u64::from(self.range) * 2 + 1) as i16 - i16::from(self.range);
        let candidate =
            tick + MIN_CHANGE_TICKS + driver.sample(MAX_CHANGE_TICKS - MIN_CHANGE_TICKS + 1);
        // Resolve rare collisions without shortening the minimum interval. At
        // most 24 drivers occupy a 3,001-tick window, so a free tick always exists.
        let mut next = candidate;
        while self.drivers.iter().flatten().any(|d| d.next_change == next) {
            next = if next == tick + MAX_CHANGE_TICKS {
                tick + MIN_CHANGE_TICKS
            } else {
                next + 1
            };
        }
        self.drivers[slot].as_mut().unwrap().next_change = next;
    }

    pub fn effective(&self, slot: usize, base: u8) -> u8 {
        let offset = self.drivers[slot].as_ref().map_or(0, |d| d.offset);
        let varied = match &self.pace {
            Some((levels, paces, forms)) => with_form(
                levels[(i16::from(paces[slot]) + offset).clamp(1, 10) as usize - 1],
                forms[slot],
            ),
            None => (i16::from(base) + offset).clamp(0, 200) as u8,
        };
        // Captured skill, the driver's own variation, the field-wide trim,
        // then the car's catch-up.
        self.catch_up.apply(slot, self.trim.apply(varied))
    }

    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.0.push(self.range);
        out.usize(self.drivers.len());
        for driver in &self.drivers {
            out.bool(driver.is_some());
            out.u64(driver.as_ref().map_or(0, |d| d.rng));
            out.u64(driver.as_ref().map_or(0, |d| d.next_change));
            out.0
                .extend(driver.as_ref().map_or(0, |d| d.offset).to_le_bytes());
        }
        out.0.extend(self.trim.state_bytes());
        out.0.extend(self.catch_up.state_bytes());
        out.0
    }

    pub fn restore(&mut self, bytes: &[u8], tick: u64) -> Result<()> {
        let mut input = super::state_bytes::Reader::new(bytes);
        let [range] = input.bytes()?;
        ensure!(
            range == self.range,
            "Saved skill randomisation range differs"
        );
        ensure!(
            input.count(19)? == self.drivers.len(),
            "Saved skill roster differs"
        );
        let mut drivers: Vec<Option<Driver>> = Vec::with_capacity(self.drivers.len());
        for expected in &self.drivers {
            let present = input.bool()?;
            let rng = input.u64()?;
            let next_change = input.u64()?;
            let offset = i16::from_le_bytes(input.bytes()?);
            ensure!(
                present == expected.is_some(),
                "Saved skill controller differs"
            );
            ensure!(
                if present {
                    offset >= -i16::from(range)
                        && offset <= i16::from(range)
                        && next_change >= MIN_CHANGE_TICKS
                        && next_change <= tick.saturating_add(MAX_CHANGE_TICKS)
                        && !drivers
                            .iter()
                            .flatten()
                            .any(|d: &Driver| d.next_change == next_change)
                } else {
                    rng == 0 && next_change == 0 && offset == 0
                },
                "Invalid saved skill randomisation"
            );
            drivers.push(present.then_some(Driver {
                rng,
                offset,
                next_change,
            }));
        }
        let mut trim = self.trim.clone();
        trim.restore(&mut input, tick)?;
        let mut catch_up = self.catch_up.clone();
        catch_up.restore(&mut input, tick)?;
        input.finish()?;
        self.drivers = drivers;
        self.trim = trim;
        self.catch_up = catch_up;
        Ok(())
    }
}

pub fn configure(
    world: &mut World,
    variation: Variation,
    seed: u64,
    trim: Option<super::skill_trim::Config>,
    catch_up: Option<super::skill_catch_up::Config>,
) -> Result<()> {
    ensure!(
        trim.as_ref()
            .map(|trim| trim.target)
            .into_iter()
            .chain(catch_up.as_ref().map(|catch_up| catch_up.target))
            .all(|target| world.skills.get(target) == Some(&None)),
        "In-race AI skill changes require a human target"
    );
    let gates = world.recovery.gate_count();
    let target = trim.as_ref().map(|config| config.target);
    let mut trim = Trim::new(trim, world.skills.len(), gates)?;
    if let Some(target) = target {
        trim.seed_road(super::tyres::car_grip(world, target).water);
    }
    let catch_up = CatchUp::new(catch_up, world.skills.len(), gates)?;
    world.skill_randomisation = SkillRandomisation::new(&world.skills, variation, seed)?;
    world.skill_randomisation.trim = trim;
    world.skill_randomisation.catch_up = catch_up;
    for slot in 0..world.skills.len() {
        refresh(world, slot);
    }
    Ok(())
}

/// Write the slot's current effective skill into its native AI state.
pub fn refresh(world: &mut World, slot: usize) {
    if let Some(base) = world.skills[slot] {
        world.cars[slot].state.set_u32(
            0x4c,
            u32::from(world.skill_randomisation.effective(slot, base)),
        );
    }
}

pub fn advance(world: &mut World) {
    if world.skill_randomisation.range == 0 {
        return;
    }
    for slot in 0..world.cars.len() {
        if world.waiting(slot) || world.cars[slot].state.raw[2] == 2 {
            continue;
        }
        if world.skill_randomisation.drivers[slot]
            .as_ref()
            .is_some_and(|d| world.tick >= d.next_change)
        {
            world.skill_randomisation.reroll(slot, world.tick);
            refresh(world, slot);
            // Even overdue drivers released together reroll on separate ticks.
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_stay_relative_to_base_and_timers_are_slow_and_staggered() {
        let skills = [Some(100); 24];
        for range in [1, 10, 20] {
            let mut state = SkillRandomisation::new(&skills, Variation::Skill(range), 123).unwrap();
            let mut last = [0; 24];
            let mut seen = std::collections::HashSet::new();
            for _ in 0..1000 {
                let (slot, tick) = state
                    .drivers
                    .iter()
                    .enumerate()
                    .map(|(i, d)| (i, d.as_ref().unwrap().next_change))
                    .min_by_key(|(_, tick)| *tick)
                    .unwrap();
                assert!((MIN_CHANGE_TICKS..=MAX_CHANGE_TICKS).contains(&(tick - last[slot])));
                assert_eq!(
                    state
                        .drivers
                        .iter()
                        .flatten()
                        .filter(|d| d.next_change == tick)
                        .count(),
                    1
                );
                let effective = state.effective(slot, 100);
                assert!((100 - range..=100 + range).contains(&effective));
                seen.insert(effective);
                state.reroll(slot, tick);
                last[slot] = tick;
            }
            assert_eq!(seen.len(), usize::from(range) * 2 + 1);
        }
    }

    #[test]
    fn zero_disables_variation_humans_are_excluded_and_skill_is_clamped() {
        let skills = [None, Some(0), Some(200)];
        let disabled = SkillRandomisation::new(&skills, Variation::Skill(0), 1).unwrap();
        assert_eq!(disabled, SkillRandomisation::disabled(3));
        assert_eq!(disabled.effective(1, 0), 0);
        assert_eq!(disabled.effective(2, 200), 200);
        assert!(SkillRandomisation::new(&skills, Variation::Skill(21), 1).is_err());
        let mut state = SkillRandomisation::new(&skills, Variation::Skill(20), 1).unwrap();
        assert!(state.drivers[0].is_none());
        state.drivers[1].as_mut().unwrap().offset = -20;
        state.drivers[2].as_mut().unwrap().offset = 20;
        assert_eq!(state.effective(1, 0), 0);
        assert_eq!(state.effective(2, 200), 200);
    }

    #[test]
    fn pace_variation_follows_the_captured_curve_inside_the_scale() {
        let levels = [82, 84, 86, 88, 90, 92, 94, 96, 98, 100];
        let paces = vec![1, 5, 10, 5];
        // The middle driver carries three skill points of season form.
        let forms = vec![0, 3, 0, 0];
        let skills = [Some(82), Some(93), Some(100), None];
        for radius in 1..=3u8 {
            let mut state = SkillRandomisation::new(
                &skills,
                Variation::Pace {
                    radius,
                    levels,
                    paces: paces.clone(),
                    forms: forms.clone(),
                },
                9,
            )
            .unwrap();
            assert!(state.drivers[3].is_none());
            let mut seen = [const { std::collections::BTreeSet::new() }; 3];
            for round in 0..400 {
                for (slot, seen) in seen.iter_mut().enumerate() {
                    state.reroll(slot, round * 6000);
                    seen.insert(state.effective(slot, skills[slot].unwrap()));
                }
            }
            let step = |pace: i16| levels[(pace.clamp(1, 10) - 1) as usize];
            let radius = i16::from(radius);
            for ((seen, pace), form) in seen.iter().zip([1, 5, 10]).zip(&forms) {
                let expected: std::collections::BTreeSet<u8> = (pace - radius..=pace + radius)
                    .map(|pace| step(pace) + *form as u8)
                    .collect();
                assert_eq!(*seen, expected);
            }
        }
        let pace = |radius, levels, paces, forms| {
            SkillRandomisation::new(
                &skills,
                Variation::Pace {
                    radius,
                    levels,
                    paces,
                    forms,
                },
                9,
            )
        };
        let off = pace(0, levels, paces.clone(), forms.clone()).unwrap();
        assert_eq!(off, SkillRandomisation::disabled(4));
        assert!(pace(4, levels, paces.clone(), forms.clone()).is_err());
        assert!(pace(2, levels, vec![1, 5, 10], forms.clone()).is_err());
        assert!(pace(2, levels, vec![1, 5, 11, 5], forms.clone()).is_err());
        assert!(pace(2, levels, paces.clone(), vec![0, 3, 0]).is_err());
        assert!(
            pace(2, levels, vec![2, 5, 10, 5], forms.clone()).is_err(),
            "captured skill differs"
        );
        assert!(
            pace(2, levels, paces.clone(), vec![0; 4]).is_err(),
            "captured form differs"
        );
    }

    #[test]
    fn restored_random_streams_continue_and_reject_invalid_state() {
        let initial =
            SkillRandomisation::new(&[Some(100), None, Some(100)], Variation::Skill(10), 5)
                .unwrap();
        let mut current = initial.clone();
        current.reroll(0, 6000);
        current.reroll(2, 6001);
        let bytes = current.state_bytes();
        let mut restored = initial.clone();
        restored.restore(&bytes, 6001).unwrap();
        for tick in [12000, 18000, 24000] {
            for slot in [0, 2] {
                current.reroll(slot, tick);
                restored.reroll(slot, tick);
            }
            assert_eq!(restored, current);
        }
        for end in 0..bytes.len() {
            assert!(initial.clone().restore(&bytes[..end], 6001).is_err());
        }
        let mut corrupt = initial.clone();
        corrupt.drivers[0].as_mut().unwrap().offset = 11;
        assert!(initial.clone().restore(&corrupt.state_bytes(), 0).is_err());
        corrupt = initial.clone();
        corrupt.drivers[2].as_mut().unwrap().next_change =
            corrupt.drivers[0].as_ref().unwrap().next_change;
        assert!(initial.clone().restore(&corrupt.state_bytes(), 0).is_err());
    }
}
