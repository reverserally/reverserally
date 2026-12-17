//! Rolling formation and release are owned by the fixed-step world.
use super::{records::Vehicle, start_grid::StartGrid, world::World};
use crate::assets::track::Track;
use anyhow::{Context, Result, ensure};

pub const SPEED_LIMIT: f32 = 18.;
pub const LEAD_IN: f64 = 40.;

#[derive(Clone, Debug, PartialEq)]
pub struct RollingStart {
    gate: [f64; 4],
    direction: f64,
    pub released_at: Option<u64>,
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

impl RollingStart {
    pub(super) fn write(&self, out: &mut super::state_bytes::Writer) {
        for x in self.gate {
            out.f64(x);
        }
        out.f64(self.direction);
        out.optional_u64(self.released_at);
    }

    pub(super) fn read(input: &mut super::state_bytes::Reader<'_>) -> Result<Self> {
        Ok(Self {
            gate: [input.f64()?, input.f64()?, input.f64()?, input.f64()?],
            direction: input.f64()?,
            released_at: input.optional_u64()?,
        })
    }

    pub(super) fn validate(&self, template: &Self, tick: u64) -> Result<()> {
        ensure!(
            self.gate == template.gate
                && self.gate[..2] != self.gate[2..]
                && self.direction == template.direction
                && self.direction.abs() == 1.
                && self.released_at.is_none_or(|t| t > 0 && t <= tick),
            "Invalid saved rolling start"
        );
        Ok(())
    }

    pub fn limited(&self) -> bool {
        self.released_at.is_none()
    }

    pub(super) fn observe(&mut self, tick: u64, before: &[[f32; 3]], cars: &[Vehicle]) {
        if !self.limited() {
            return;
        }
        let [x, z, ex, ez] = self.gate;
        let edge = [ex - x, ez - z];
        let offset = |p: [f32; 3]| [f64::from(p[0]) - x, f64::from(p[2]) - z];
        let crossed = before.iter().zip(cars).any(|(&before, car)| {
            let a = offset(before);
            let b = offset(car.state.vec(0x58));
            let sa = cross(edge, a) * self.direction;
            let sb = cross(edge, b) * self.direction;
            if !(sa < 0. && sb >= 0.) {
                return false;
            }
            let t = sa / (sa - sb);
            let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let u = (hit[0] * edge[0] + hit[1] * edge[1]) / (edge[0] * edge[0] + edge[1] * edge[1]);
            (0. ..=1.).contains(&u)
        });
        if crossed {
            self.released_at = Some(tick);
        }
    }

    /// Publish a fitting formation before controller initialization. A false
    /// result leaves the standing grid and world RNG unchanged.
    pub fn configure(world: &mut World, track: &Track, slots: &[usize]) -> Result<bool> {
        Self::place_on_route(world, track, slots, false)
    }

    /// Collision-free qualifying field sharing a 100 metre run-up.
    pub fn configure_flying(world: &mut World, track: &Track, slots: &[usize]) -> Result<()> {
        Self::place_on_route(world, track, slots, true)
            .context("Cannot place flying qualifying start")?;
        Ok(())
    }

    fn place_on_route(
        world: &mut World,
        track: &Track,
        slots: &[usize],
        flying: bool,
    ) -> Result<bool> {
        ensure!(
            world.tick == 0 && (flying || !world.hotlap),
            "Rolling start requires a fresh race"
        );
        // GR2 nodes carry Hermite headings. Chords between those nodes cut
        // across bends instead of following the authored racing centerline.
        let line: Vec<[f32; 3]> = if let Some(gr2) = &track.gr2 {
            super::gr2_ai::Route::new(&gr2.racing, &gr2.racing_guidance)?
                .samples
                .iter()
                .map(|s| [s.position[0], 0., s.position[1]])
                .collect()
        } else {
            world.ai_racing.to_vec()
        };
        ensure!(line.len() >= 2, "Rolling start requires an AI racing line");
        let gate = *track
            .checkpoints_world()
            .last()
            .context("Rolling start requires a finish checkpoint")?;
        let [x, z, ex, ez] = gate;
        let edge = [ex - x, ez - z];
        ensure!(
            edge != [0., 0.],
            "Rolling start requires a nonzero finish checkpoint"
        );
        let mut starts = Vec::with_capacity(line.len());
        let mut lengths = Vec::with_capacity(line.len());
        let mut length = 0.;
        let pole = slots
            .iter()
            .position(|&rank| rank == 0)
            .context("Missing rolling pole position")?;
        let grid_pos = world.cars[pole].state.vec(0x58);
        let mut finish = None;
        for (i, a) in line.iter().enumerate() {
            let b = line[(i + 1) % line.len()];
            let a = [f64::from(a[0]), f64::from(a[2])];
            let delta = [f64::from(b[0]) - a[0], f64::from(b[2]) - a[1]];
            let span = delta[0].hypot(delta[1]);
            ensure!(
                span.is_finite() && span > 0.,
                "Rolling start requires nonzero AI racing segments"
            );
            starts.push(length);
            lengths.push(span);
            let denominator = cross(delta, edge);
            if denominator != 0. {
                let offset = [x - a[0], z - a[1]];
                let t = cross(offset, edge) / denominator;
                let u = cross(offset, delta) / denominator;
                if (0. ..1.).contains(&t) && (0. ..=1.).contains(&u) {
                    let hit = [a[0] + delta[0] * t, a[1] + delta[1] * t];
                    let distance =
                        (hit[0] - f64::from(grid_pos[0])).hypot(hit[1] - f64::from(grid_pos[2]));
                    if finish.is_none_or(|(_, _, best)| distance < best) {
                        finish = Some((length + span * t, cross(edge, delta).signum(), distance));
                    }
                }
            }
            length += span;
        }
        let (finish, direction, _) = finish
            .context("Rolling start requires the AI racing line to cross the finish checkpoint")?;
        ensure!(
            !flying || length > 100.,
            "Flying qualifying requires an AI line longer than 100 m"
        );
        // Circumscribed body radii keep mixed car sizes clear on bends too.
        let radius = world
            .cars
            .iter()
            .map(|c| f64::from(c.param(0x10)).hypot(f64::from(c.param(0x18))))
            .fold(0., f64::max);
        let spacing = radius * 2. + 2.;
        if !flying && LEAD_IN + (slots.len() - 1) as f64 * spacing + radius >= length {
            return Ok(false);
        }
        let mut cars = world.cars.clone();
        for (i, &rank) in slots.iter().enumerate() {
            let lead_in = if flying {
                100.
            } else {
                LEAD_IN + rank as f64 * spacing
            };
            let distance = (finish - lead_in).rem_euclid(length);
            let segment = starts.partition_point(|&s| s <= distance).saturating_sub(1);
            let a = line[segment];
            let b = line[(segment + 1) % line.len()];
            let t = (distance - starts[segment]) / lengths[segment];
            let position = std::array::from_fn(|axis| {
                (f64::from(a[axis]) + (f64::from(b[axis]) - f64::from(a[axis])) * t) as f32
            });
            let forward = [
                (b[0] - a[0]) / lengths[segment] as f32,
                0.,
                (b[2] - a[2]) / lengths[segment] as f32,
            ];
            super::world::place_vehicle(&mut cars[i], position, forward, &world.heightmap)?;
            // Classic AI follows the segment ending at its cursor. A rolling
            // queue can extend around the route's closing bend.
            if track.gr2.is_none() && world.skills[i].is_some() {
                cars[i]
                    .state
                    .set_u32(0x50, ((segment + 1) % line.len()) as u32);
            }
            let p = cars[i].state.vec(0x58);
            cars[i].state.raw[0xd8] = u8::from(crate::pit_limits::active(
                &world.limiter_polygons,
                [p[0], p[2]],
                [p[0], p[2]],
            ));
        }
        if !flying
            && !cars.iter().enumerate().all(|(i, a)| {
                cars[i + 1..]
                    .iter()
                    .all(|b| super::start_grid::separated(a, b))
            })
        {
            return Ok(false);
        }
        if flying {
            world.cars = cars;
            world.start_grid = None;
            return Ok(true);
        }
        let mut grid = StartGrid::new(slots, track.grid_slots(), 0.0.try_into()?);
        grid.ghost.fill(false);
        grid.rolling = Some(Self {
            gate,
            direction,
            released_at: None,
        });
        world.cars = cars;
        world.start_grid = Some(grid);
        Ok(true)
    }
}

pub(super) fn limited(world: &World) -> bool {
    world
        .start_grid
        .as_ref()
        .and_then(|g| g.rolling.as_ref())
        .is_some_and(RollingStart::limited)
}

pub(super) fn cap(car: &mut Vehicle) {
    let velocity = car.state.vec(0x64);
    let speed = velocity
        .into_iter()
        .map(|v| f64::from(v).powi(2))
        .sum::<f64>()
        .sqrt();
    if speed > f64::from(SPEED_LIMIT) {
        // Round below the limit so f32 component rounding cannot exceed it.
        let scale = (f64::from(SPEED_LIMIT) - 0.000002) / speed;
        car.state
            .set_vec(0x64, velocity.map(|v| (f64::from(v) * scale) as f32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::records::{CarRecord, Definition};

    fn car(x: f32, z: f32) -> Vehicle {
        let mut car = Vehicle {
            state: CarRecord::default(),
            definition: Definition::default(),
        };
        car.state.set_vec(0x58, [x, 0., z]);
        car
    }

    #[test]
    fn any_car_can_release_by_crossing_forward_inside_the_finite_gate() {
        for direction in [-1., 1.] {
            let template = RollingStart {
                gate: [0., -2., 0., 2.],
                direction,
                released_at: None,
            };
            let before = [[direction as f32, 0., 0.]; 2];
            let mut rolling = template.clone();
            // A stationary field cannot lift the cap.
            rolling.observe(
                1,
                &before,
                &[car(direction as f32, 0.), car(direction as f32, 0.)],
            );
            assert!(rolling.limited());
            // Sweeping across the infinite extension cannot release either.
            let outside = [[direction as f32, 0., 3.]; 2];
            rolling.observe(
                2,
                &outside,
                &[car(-direction as f32, 3.), car(-direction as f32, 3.)],
            );
            assert!(rolling.limited());
            let backward = [[-direction as f32, 0., 0.]; 2];
            rolling.observe(
                3,
                &backward,
                &[car(direction as f32, 0.), car(direction as f32, 0.)],
            );
            assert!(rolling.limited());
            for slot in 0..2 {
                let mut rolling = template.clone();
                let mut cars = [car(direction as f32, 0.), car(direction as f32, 0.)];
                cars[slot] = car(0., 0.);
                rolling.observe(4, &before, &cars);
                assert_eq!(rolling.released_at, Some(4));
            }
            rolling.observe(4, &before, &[car(0., 0.), car(direction as f32, 0.)]);
            rolling.observe(
                5,
                &before,
                &[car(-direction as f32, 0.), car(-direction as f32, 0.)],
            );
            assert_eq!(rolling.released_at, Some(4));
            rolling.validate(&template, 4).unwrap();
            assert!(rolling.validate(&template, 3).is_err());
            rolling.released_at = Some(0);
            assert!(rolling.validate(&template, 4).is_err());
        }
    }

    #[test]
    fn cap_preserves_slow_velocity_and_bounds_forward_reverse_and_collision_velocity() {
        for velocity in [
            [0., -0., 0.],
            [18., 0., 0.],
            [3., 4., 0.],
            [40., 0., 0.],
            [-40., 0., 0.],
            [19., 20., -30.],
        ] {
            let mut car = car(0., 0.);
            car.state.set_vec(0x64, velocity);
            let before = car.state.raw;
            cap(&mut car);
            let speed = car
                .state
                .vec(0x64)
                .into_iter()
                .map(|x| f64::from(x).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(speed <= 18.);
            if velocity.into_iter().map(|x| x * x).sum::<f32>() <= 18. * 18. {
                assert_eq!(car.state.raw, before);
            }
        }
    }
}
