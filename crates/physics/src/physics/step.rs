use super::{
    ai_module,
    collision::{self, Response},
    controls::Drive,
    objects, pair_generated, particles, pit_traffic, pits,
    records::Vehicle,
    vehicle, wheel,
    world::World,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[cfg(test)]
thread_local! {
    static STEP_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Count actual world integrations, including speculative copies, without
/// timing assertions that depend on the machine or concurrent tests.
#[cfg(test)]
pub(crate) fn count_steps(f: impl FnOnce()) -> usize {
    let before = STEP_COUNT.get();
    f();
    STEP_COUNT.get() - before
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gr2_state: Option<super::gr2_ai::Driver>,
    pub action: i32,
    pub steering: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writes: Option<Vec<(usize, u8)>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rng_before: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rng_after: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub righting: Option<bool>,
}
pub struct Events {
    pub decisions: Vec<Option<Decision>>,
    pub contacts: Vec<(usize, usize)>,
}
pub fn limiters(v: &mut Vehicle, lines: &[[f32; 5]]) {
    let mut touched = false;
    for (index, &[x, z, dx, dz, length]) in lines.iter().enumerate() {
        let pos = v.state.vec(0x58);
        let px = pos[0] - x;
        let pz = pos[2] - z;
        let along = px * dx + dz * pz;
        let across = px * dz - dx * pz;
        if !(along > 0.0 && length > along && across > -1.0 && 1.0 > across) {
            continue;
        }
        touched = true;
        let latch = v.state.raw[0xd9] as i8;
        if index as i32 != i32::from(latch) {
            v.state.raw[0xd9] = index as u8;
            v.state.raw[0xd8] = u8::from(v.state.raw[0xd8] == 0);
        }
    }
    if !touched {
        v.state.raw[0xd9] = 255;
    }
}
/// Caller owns transaction boundaries; errors leave this scratch world partial.
pub fn advance(w: &mut World, keys: &[impl Copy + Into<Drive>]) -> Result<()> {
    advance_observed(w, keys, None).map(|_| ())
}
pub fn advance_observed(
    w: &mut World,
    keys: &[impl Copy + Into<Drive>],
    recorded: Option<&[Option<Decision>]>,
) -> Result<Events> {
    super::takeover::advance(w, keys, recorded, true, None)
}

/// Applied controls and contacts only. Simulation mutations and RNG order are identical.
pub fn advance_controls(w: &mut World, keys: &[impl Copy + Into<Drive>]) -> Result<Events> {
    super::takeover::advance(w, keys, None, false, None)
}

/// AI-controlled cars apply the given `(action, steering)` instead of
/// planning; a car without one plans as usual. Speculative network prediction
/// holds the host's last applied AI controls this way; authoritative sessions
/// never do.
pub fn advance_held(
    w: &mut World,
    keys: &[impl Copy + Into<Drive>],
    held: &[Option<(i32, f64)>],
) -> Result<Events> {
    super::takeover::advance(w, keys, None, false, Some(held))
}

pub(super) fn advance_native(
    w: &mut World,
    keys: &[impl Copy + Into<Drive>],
    recorded: Option<&[Option<Decision>]>,
    evidence: bool,
    held: Option<&[Option<(i32, f64)>]>,
) -> Result<Events> {
    let evidence = evidence || recorded.is_some();
    #[cfg(test)]
    STEP_COUNT.set(STEP_COUNT.get() + 1);
    ensure!(keys.len() == w.cars.len(), "One input per car required");
    ensure!(
        recorded.is_none_or(|r| r.len() == w.cars.len())
            && held.is_none_or(|h| h.len() == w.cars.len())
            && (recorded.is_none() || held.is_none()),
        "Recorded AI roster mismatch"
    );
    // Recorded or held decisions replace the controllers, so nothing is
    // planned ahead. A car without held controls plans during the tick.
    let planned = recorded.is_none() && held.is_none();
    super::gr2_ai::begin_tick(w, !planned);
    w.begin_material_changes();
    w.scenery_contacts.clear();
    let mut events = Events {
        decisions: vec![None; w.cars.len()],
        contacts: Vec::new(),
    };
    w.observe_retirements();
    w.braking.fill(0);
    for (car, &ticks) in w.cars.iter_mut().zip(&w.scenery_penalty_ticks) {
        super::scenery_penalty::cap(car, ticks);
    }
    let rolling_limited = super::rolling_start::limited(w);
    if rolling_limited {
        for car in &mut w.cars {
            super::rolling_start::cap(car);
        }
    }
    let before: Vec<_> = w.cars.iter().map(|v| v.state.vec(0x58)).collect();
    pit_traffic::refresh(w);
    super::skill_randomisation::advance(w);
    super::skill_trim::advance(w);
    super::skill_catch_up::advance(w);
    super::gr2_ai::track_humans(w);
    for (i, &k) in keys.iter().enumerate() {
        let k = if w
            .start_grid
            .as_ref()
            .is_some_and(|g| g.rally && g.finished_at[i].is_some())
        {
            Drive::default()
        } else {
            k.into()
        };
        ensure!(
            w.skills[i].is_none() || k == Drive::default(),
            "External input cannot control AI"
        );
        if w.waiting(i) {
            if w.skills[i].is_none()
                && let Some(grid) = &w.start_grid
                && grid.rally
                && grid.waiting(i)
            {
                let release = grid.release_tick(i);
                if w.tick >= release.saturating_sub(grid.rally_countdown_ticks()) {
                    w.cars[i].state.raw[1] = if k.0[0] != 0 {
                        w.cars[i].state.raw[1].wrapping_add(1)
                    } else {
                        0
                    };
                }
            }
            ensure!(
                recorded.is_none_or(|r| r[i].is_none()),
                "Waiting car received AI decision"
            );
            continue;
        }
        w.contact_car = i;
        let mut v = w.cars[i].clone();
        let limiter_before = v.state.vec(0x58);
        let pit_limiter = v.state.raw[0xd8];
        let recovery_limited = w.recovery.limited(i, w.tick);
        if recovery_limited {
            v.state.raw[0xd8] = 1;
        }
        w.counters.copy_from_slice(&v.state.raw[4..8]);
        let mut decision = None;
        let output = vehicle::before_world(&mut v, w, k, |v, w| {
            let before = v.state.raw;
            let cursor = w.rng.cursor;
            let identity = evidence.then(|| crate::assets::sha256(&before));
            let (action, steering) = if let Some(records) = recorded {
                let d = records[i]
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("Missing AI decision"))?;
                ensure!(
                    d.before.as_deref() == identity.as_deref()
                        && d.rng_before == Some(cursor)
                        && d.righting.is_none(),
                    "Recorded AI pre-state differs"
                );
                ensure!(
                    matches!(d.action, -100 | 0 | 1 | 100)
                        && matches!(d.steering, -1.0 | 0.0 | 1.0),
                    "Invalid recorded AI controls"
                );
                let mut seen = std::collections::HashSet::new();
                match (&mut w.gr2_ai, &d.gr2_state) {
                    (Some(ai), Some(state)) => {
                        state.validate(ai.route_for(i))?;
                        ensure!(
                            state.consistency.rating == ai.drivers[i].consistency.rating,
                            "Recorded AI consistency differs"
                        );
                        ensure!(
                            state.aggression == ai.drivers[i].aggression,
                            "Recorded AI aggression differs"
                        );
                        state.pit.validate(ai.pits.get(i).map(|p| &**p))?;
                        ai.drivers[i] = state.clone();
                    }
                    (None, None) => {}
                    _ => anyhow::bail!("Recorded AI module differs"),
                }
                for &(offset, value) in d
                    .writes
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("Missing AI writes"))?
                {
                    ensure!(
                        matches!(offset,1|12..=15|80..=87) && seen.insert(offset),
                        "Invalid recorded AI write"
                    );
                    v.state.raw[offset] = value;
                }
                w.rng.cursor = d
                    .rng_after
                    .ok_or_else(|| anyhow::anyhow!("Missing AI RNG cursor"))?;
                decision = Some(d.clone());
                (d.action, d.steering as f32)
            } else {
                let (a, s) = if w.settings.retires(v.state.u16(0xe0), v.state.u16(0xe2)) {
                    (0, 0.)
                } else if let Some((action, steering)) = held.and_then(|held| held[i]) {
                    (action, steering as f32)
                } else {
                    let (mut action, steering) = ai_module::decide(v, i, w)?;
                    if w.takeover.0[i].mode == super::takeover::PAUSED && v.state.raw[2] != 2 {
                        let velocity = v.state.vec(0x64);
                        let speed = super::math::xyz(velocity, velocity).sqrt();
                        if speed > super::takeover::PAUSE_SPEED && action > 0 {
                            action = 0;
                        }
                    }
                    (action, steering)
                };
                decision = Some(Decision {
                    gr2_state: w
                        .gr2_ai
                        .as_ref()
                        .filter(|_| evidence)
                        .map(|ai| ai.drivers[i].clone()),
                    action: a,
                    steering: f64::from(s),
                    before: identity,
                    writes: evidence.then(|| {
                        v.state
                            .raw
                            .iter()
                            .zip(before)
                            .enumerate()
                            .filter_map(|(j, (&new, old))| (new != old).then_some((j, new)))
                            .collect()
                    }),
                    rng_before: evidence.then_some(cursor),
                    rng_after: evidence.then_some(w.rng.cursor),
                    righting: None,
                });
                (a, s)
            };
            Ok((action, steering))
        })?;
        wheel::update(&v, w, output.speed)?;
        v.state.raw[4..8].copy_from_slice(&w.counters);
        if rolling_limited {
            super::rolling_start::cap(&mut v);
        }
        super::scenery_penalty::cap(&mut v, w.scenery_penalty_ticks[i]);
        vehicle::integrate_rotate(&mut v);
        objects::move_objects(w);
        w.local_water.contacts[i] = [0; 4];
        vehicle::aero_points(&mut v, w, output.speed)?;
        let pos = v.state.vec(0x58);
        let x = (pos[0] / w.drawing.cell) as i32;
        let z = (pos[2] / w.drawing.cell) as i32;
        ensure!(
            (0..w.surface_side() as i32).contains(&x) && (0..w.surface_side() as i32).contains(&z),
            "Body material sample outside map"
        );
        let slowdown = super::surfaces::coefficient(
            &v.definition,
            w.material[z as usize * w.surface_side() + x as usize],
            0x64,
        )?;
        vehicle::contact(&mut v, w, slowdown)?;
        for (origin, normal) in objects::boundaries(w.drawing.size) {
            collision::plane(
                &mut v,
                w,
                origin,
                normal,
                Response {
                    thickness: 1.0,
                    friction: 1.0,
                    bounce: 1.5,
                    correction: 1.0,
                },
            );
        }
        objects::car_dispatch(&mut v, w);
        objects::world_contacts(w);
        super::scenery_penalty::cap(&mut v, w.scenery_penalty_ticks[i]);
        if recovery_limited {
            v.state.raw[0xd8] = pit_limiter;
        }
        if w.limiter_polygons.is_empty() {
            limiters(&mut v, &w.limiters);
        } else {
            let after = v.state.vec(0x58);
            v.state.raw[0xd8] = u8::from(crate::pit_limits::active(
                &w.limiter_polygons,
                [limiter_before[0], limiter_before[2]],
                [after[0], after[2]],
            ));
            v.state.raw[0xd9] = 255;
        }
        w.ai_applied[i] = output.ai.map(|(a, s)| (a, f64::from(s)));
        w.braking[i] = u8::from(output.braking);
        if w.skills[i].is_some() && decision.is_none() {
            let (action, steering) = w.ai_applied[i].expect("AI force output");
            decision = Some(Decision {
                gr2_state: w
                    .gr2_ai
                    .as_ref()
                    .filter(|_| evidence)
                    .map(|ai| ai.drivers[i].clone()),
                action,
                steering,
                before: None,
                writes: None,
                rng_before: None,
                rng_after: None,
                righting: Some(true),
            });
            ensure!(
                recorded.is_none_or(|r| r[i] == decision),
                "Recorded righting state differs"
            );
        }
        if w.skills[i].is_none() {
            ensure!(
                recorded.is_none_or(|r| r[i].is_none()),
                "Human received recorded AI decision"
            );
        }
        events.decisions[i] = decision;
        w.cars[i] = v;
        pit_traffic::refresh(w);
    }
    pit_traffic::refresh(w);
    let mut cars = std::mem::take(&mut w.cars);
    let result = (|| -> Result<()> {
        if !w.hotlap && !w.start_grid.as_ref().is_some_and(|g| g.collision_free) {
            for i in 0..cars.len() {
                for j in i + 1..cars.len() {
                    if w.ghost(i) || w.ghost(j) || w.blue_flagged(i, j) {
                        continue;
                    }
                    let (a, b) = cars.split_at_mut(j);
                    if pair_generated::pair(&mut a[i], &mut b[0], w) {
                        events.contacts.push((i, j));
                    }
                }
            }
        }
        pits::update(&mut cars, w, keys)?;
        for (car, ticks) in cars.iter_mut().zip(&mut w.scenery_penalty_ticks) {
            super::scenery_penalty::serve(car, ticks);
        }
        if rolling_limited {
            for car in &mut cars {
                super::rolling_start::cap(car);
            }
        }
        particles::update(w, 1)?;
        pits::update_wheel_points(&mut cars, w);
        w.local_water.advance_rain(
            w.weather
                .sample(w.tick, w.wetness, w.weather_schedule())
                .rain,
            w.wetness,
            w.weather.water_rate(w.weather_cycle_ticks),
        );
        let old_wetness = w.wetness;
        w.wetness = w
            .weather
            .advance_wetness(w.tick, w.wetness, w.weather_schedule());
        if old_wetness > 0. && w.wetness == 0. {
            // Fully dry pavement has no latent line to resurrect in later rain.
            w.local_water.rain += 1.;
        }
        w.tick += 1;
        if let Some(grid) = &mut w.start_grid {
            if let Some(rolling) = &mut grid.rolling {
                rolling.observe(w.tick, &before, &cars);
            }
            grid.observe(
                w.tick,
                &cars,
                w.pit_traffic.as_ref().map(|p| p.ghost.as_slice()),
            );
        }
        pits::remove_finished(&mut cars, w);
        let waiting = (0..cars.len()).map(|s| w.waiting(s)).collect::<Vec<_>>();
        w.recovery.observe(w.tick, &before, &cars, &waiting);
        Ok(())
    })();
    w.cars = cars;
    if result.is_ok() {
        super::bollards::update(w);
        super::gr2_cones::update(w);
        pit_traffic::refresh(w);
        super::gr2_ai::end_tick(w, !planned);
    }
    result.map(|_| events)
}
