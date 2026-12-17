//! Shared crews with independent service and safe ghosts through departure.
use super::{
    math::*,
    pits,
    records::{PitRecord, Vehicle},
    start_grid::{StartGrid, separated},
};
use anyhow::{Result, ensure};

const DEPARTURE_GHOST_TICKS: u64 = 150;

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub crew: usize,
    pub record: PitRecord,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PitTraffic {
    pub targets: Vec<Option<usize>>,
    pub allocated_at: Vec<Option<u64>>,
    crew_order: Vec<usize>,
    pub services: Vec<Option<Service>>,
    pub ghost: Vec<bool>,
    service_completed_at: Vec<Option<u64>>,
}

impl PitTraffic {
    pub(super) fn remove(&mut self, slot: usize) {
        self.targets[slot] = None;
        self.allocated_at[slot] = None;
        self.services[slot] = None;
        self.ghost[slot] = false;
        self.service_completed_at[slot] = None;
    }
    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.usize(self.crew_order.len());
        for &crew in &self.crew_order {
            out.usize(crew);
        }
        out.usize(self.targets.len());
        for slot in 0..self.targets.len() {
            out.optional_usize(self.targets[slot]);
            out.optional_u64(self.allocated_at[slot]);
            out.bool(self.ghost[slot]);
            out.optional_u64(self.service_completed_at[slot]);
            let service = self.services[slot].as_ref();
            out.bool(service.is_some());
            out.usize(service.map_or(0, |s| s.crew));
            out.0.extend(service.map_or(&[0; 392], |s| &s.record.raw));
        }
        out.0
    }
    pub fn from_state_bytes(bytes: &[u8]) -> Result<Self> {
        let mut input = super::state_bytes::Reader::new(bytes);
        let crews = input.count(8)?;
        let crew_order = (0..crews)
            .map(|_| input.usize())
            .collect::<Result<Vec<_>>>()?;
        let count = input.count(429)?;
        ensure!(count <= 24, "Invalid pit roster count");
        let mut traffic = Self {
            crew_order,
            targets: Vec::with_capacity(count),
            allocated_at: Vec::with_capacity(count),
            ghost: Vec::with_capacity(count),
            service_completed_at: Vec::with_capacity(count),
            services: Vec::with_capacity(count),
        };
        for _ in 0..count {
            traffic.targets.push(input.optional_usize()?);
            traffic.allocated_at.push(input.optional_u64()?);
            traffic.ghost.push(input.bool()?);
            traffic.service_completed_at.push(input.optional_u64()?);
            let present = input.bool()?;
            let crew = input.usize()?;
            let record = input.bytes::<392>()?;
            ensure!(
                present || (crew == 0 && record.iter().all(|&b| b == 0)),
                "Nonzero absent pit service"
            );
            traffic.services.push(if present {
                Some(Service {
                    crew,
                    record: PitRecord::from_bytes(&record)?,
                })
            } else {
                None
            });
        }
        input.finish()?;
        Ok(traffic)
    }

    pub(super) fn cancel(&mut self, slot: usize) {
        self.targets[slot] = None;
        self.allocated_at[slot] = None;
        self.ghost[slot] = false;
        self.service_completed_at[slot] = None;
        self.services[slot] = None;
    }
    /// A car recovered back along its pit lane loses the service under way,
    /// whose crew restarts, but keeps its crew reservation.
    pub(super) fn interrupt(&mut self, slot: usize) {
        self.service_completed_at[slot] = None;
        self.services[slot] = None;
    }
    fn new(count: usize, crew_count: usize) -> Self {
        Self {
            targets: vec![None; count],
            allocated_at: vec![None; count],
            crew_order: (0..crew_count).collect(),
            services: vec![None; count],
            ghost: vec![false; count],
            service_completed_at: vec![None; count],
        }
    }
    pub fn for_track(count: usize, crews: &[PitRecord], line: &[V3]) -> Self {
        let mut traffic = Self::new(count, crews.len());
        let progress = |p: &PitRecord| {
            let mut length = 0.;
            let mut best = (f32::INFINITY, 0.);
            for segment in line.windows(2) {
                let delta = sub(segment[1], segment[0]);
                let squared = yxz(delta, delta);
                if squared > 0. {
                    let along = (yxz(sub(p.vec(0x16c), segment[0]), delta) / squared).clamp(0., 1.);
                    let distance = sub(p.vec(0x16c), add(segment[0], scale(delta, along)));
                    let candidate = (yxz(distance, distance), length + along * sqrt(squared));
                    if candidate.0 < best.0 {
                        best = candidate;
                    }
                    length += sqrt(squared);
                }
            }
            best.1
        };
        traffic.crew_order = (0..crews.len()).collect();
        traffic.crew_order.sort_by(|&a, &b| {
            progress(&crews[a])
                .total_cmp(&progress(&crews[b]))
                .then(a.cmp(&b))
        });
        traffic
    }

    /// Prefer the least loaded crew, breaking ties in authored pit-lane order.
    /// Approaching reservations and departing service cars both count as load.
    pub fn select(&self) -> Option<usize> {
        self.crew_order
            .iter()
            .copied()
            .min_by_key(|&crew| self.load(crew))
    }

    pub fn has_free_crew(&self) -> bool {
        self.crew_order.iter().any(|&crew| self.load(crew) == 0)
    }

    pub fn can_claim(&self, slot: usize, crew: usize) -> bool {
        self.targets[slot] == Some(crew)
    }

    pub fn load(&self, crew: usize) -> usize {
        (0..self.targets.len())
            .filter(|&slot| {
                self.targets[slot] == Some(crew)
                    || self.services[slot].as_ref().is_some_and(|s| s.crew == crew)
            })
            .count()
    }

    pub fn service(&self, slot: usize) -> Option<&Service> {
        self.services[slot].as_ref()
    }

    /// Reconstruct requests from native route state, including recorded AI writes.
    /// Visible crew ownership is presentation; each car owns its service progress.
    pub fn refresh(
        &mut self,
        cars: &mut [Vehicle],
        skills: &[Option<u8>],
        crews: &[PitRecord],
        grid: Option<&StartGrid>,
        retired_at: &[Option<u64>],
        tick: u64,
    ) {
        for (slot, car) in cars.iter().enumerate() {
            let owned = self.services[slot].as_ref().map(|s| s.crew);
            let desired = if grid.is_some_and(|g| g.waiting(slot) || g.removed(slot, tick))
                || super::world::retired_removed(retired_at, slot, tick)
                || (skills[slot].is_some()
                    && (car.state.raw[1] == 2
                        || (car.state.raw[1] == 0
                            && owned.is_some()
                            && self.targets[slot].is_none())))
            {
                None
            } else if let Some(crew) = owned {
                Some(crew)
            } else if skills[slot].is_some() {
                let route = usize::from(car.state.raw[1]);
                if route == 1 {
                    self.targets[slot].or_else(|| self.select())
                } else {
                    route.checked_sub(3).filter(|&crew| crew < crews.len())
                }
            } else if car.state.get(0xa0).abs() < 3. {
                crews
                    .iter()
                    .enumerate()
                    .filter_map(|(crew, p)| {
                        let delta = sub(car.state.vec(0x58), p.vec(0x16c));
                        let distance = xyz(delta, delta);
                        (distance < 25.).then_some((crew, distance))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(crew, _)| crew)
            } else {
                None
            };
            if desired != self.targets[slot] {
                self.targets[slot] = desired;
                self.allocated_at[slot] = desired.map(|_| tick);
            }
        }
        // Route 1 enters the pit lane; route 2 departs after service completes.
        // A departing car must not be ghosted again merely for staying in the lane.
        for (slot, car) in cars.iter().enumerate() {
            if self.in_service(car, skills[slot].is_some(), slot) {
                self.ghost[slot] = true;
                self.service_completed_at[slot] = None;
            } else if self.ghost[slot] {
                // Refresh runs several times per tick. Capture the transition
                // once, including recorded AI writes, rather than counting calls.
                self.service_completed_at[slot].get_or_insert(tick);
            }
        }
        // Ignore pit and departure ghosts when checking for solid cars.
        // Each restoration affects the checks for the next car this tick.
        for (slot, car) in cars.iter().enumerate() {
            if self.ghost[slot]
                && !self.in_service(car, skills[slot].is_some(), slot)
                && self.service_completed_at[slot].is_some_and(|completed| {
                    tick.saturating_sub(completed) >= DEPARTURE_GHOST_TICKS
                })
                && cars.iter().enumerate().all(|(other, c)| {
                    slot == other
                        || self.ghost[other]
                        || grid.is_some_and(|g| g.waiting(other) || g.ghost[other])
                        || separated(car, c)
                })
            {
                self.ghost[slot] = false;
                self.service_completed_at[slot] = None;
            }
        }
    }

    /// AI ghost from pit entry through service. Human routes hold no pit
    /// state, so a human ghosts while a crew serves it.
    fn in_service(&self, car: &Vehicle, ai: bool, slot: usize) -> bool {
        if ai {
            requires_ghost(car)
        } else {
            self.services[slot].is_some()
        }
    }

    pub fn validate(&self, count: usize, crews: &[PitRecord]) -> Result<()> {
        ensure!(
            self.targets.len() == count
                && self.allocated_at.len() == count
                && self.services.len() == count
                && self.ghost.len() == count
                && self.service_completed_at.len() == count
                && self
                    .service_completed_at
                    .iter()
                    .zip(&self.ghost)
                    .all(|(completed, ghost)| completed.is_none() || *ghost)
                && self
                    .targets
                    .iter()
                    .all(|t| t.is_none_or(|c| c < crews.len()))
                && self
                    .allocated_at
                    .iter()
                    .zip(&self.targets)
                    .all(|(time, target)| time.is_some() == target.is_some()),
            "Invalid saved pit reservations"
        );
        ensure!(
            self.crew_order.len() == crews.len()
                && self
                    .crew_order
                    .iter()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                    == (0..crews.len()).collect(),
            "Invalid saved pit crew order"
        );
        for (slot, service) in self.services.iter().enumerate() {
            if let Some(s) = service {
                ensure!(
                    s.crew < crews.len()
                        && pits::owner(&s.record) == Some(slot)
                        && self.targets[slot].is_none_or(|c| c == s.crew)
                        && s.record.raw[0x16c..] == crews[s.crew].raw[0x16c..]
                        && (12..0x16c).step_by(4).all(|o| s.record.get(o).is_finite()),
                    "Invalid saved independent pit service"
                );
            }
        }
        ensure!(
            crews
                .iter()
                .enumerate()
                .all(|(crew, p)| pits::owner(p).is_none_or(|slot| slot < count
                    && self.services[slot]
                        .as_ref()
                        .is_some_and(|s| s.crew == crew && s.record == *p))),
            "Visible pit crew differs from independent service"
        );
        Ok(())
    }

    pub fn validate_cars(&self, cars: &[Vehicle], crews: &[PitRecord]) -> Result<()> {
        self.validate(cars.len(), crews)?;
        ensure!(
            cars.iter()
                .enumerate()
                .all(|(slot, car)| car.state.u32(0x48) != 0
                    || !requires_ghost(car)
                    || (self.ghost[slot] && self.service_completed_at[slot].is_none())),
            "Saved AI entering pits or receiving service is solid"
        );
        Ok(())
    }

    pub fn validate_current(&self, template: &Self, crews: &[PitRecord], tick: u64) -> Result<()> {
        self.validate(template.targets.len(), crews)?;
        self.validate_tick(tick)?;
        ensure!(
            self.crew_order == template.crew_order,
            "Invalid saved pit reservations"
        );
        Ok(())
    }

    pub fn validate_tick(&self, tick: u64) -> Result<()> {
        ensure!(
            self.allocated_at
                .iter()
                .chain(&self.service_completed_at)
                .flatten()
                .all(|&time| time <= tick),
            "Pit reservation or service completion is in the future"
        );
        Ok(())
    }
}

fn requires_ghost(car: &Vehicle) -> bool {
    // Independent worker records may remain while the car departs. Route 0
    // (racing) and route 2 (service complete) must both remain eligible to restore.
    !matches!(car.state.raw[1], 0 | 2)
}

pub fn refresh(world: &mut super::world::World) {
    if let Some(traffic) = &mut world.pit_traffic {
        traffic.refresh(
            &mut world.cars,
            &world.skills,
            &world.pits,
            world.start_grid.as_ref(),
            &world.retired_at,
            world.tick,
        );
    }
}

pub fn refresh_cars(cars: &mut [Vehicle], world: &mut super::world::World) {
    if let Some(traffic) = &mut world.pit_traffic {
        traffic.refresh(
            cars,
            &world.skills,
            &world.pits,
            world.start_grid.as_ref(),
            &world.retired_at,
            world.tick,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_service_slots_keep_their_size_through_entry_and_exit() {
        use super::*;
        let mut traffic = PitTraffic::new(24, 6);
        let size = traffic.state_bytes().len();
        for slot in 0..24 {
            traffic.targets[slot] = Some(slot % 6);
            traffic.allocated_at[slot] = Some(100_000 + slot as u64);
            traffic.ghost[slot] = true;
            traffic.service_completed_at[slot] = Some(100_000 + slot as u64);
            let mut record = PitRecord::default();
            record.set_vec(0x16c, [-0., 1.25, 2.5]);
            traffic.services[slot] = Some(Service {
                crew: slot % 6,
                record,
            });
            let bytes = traffic.state_bytes();
            assert_eq!(bytes.len(), size);
            assert_eq!(
                PitTraffic::from_state_bytes(&bytes).unwrap().state_bytes(),
                bytes
            );
        }
        for slot in 0..24 {
            traffic.cancel(slot);
            let bytes = traffic.state_bytes();
            assert_eq!(bytes.len(), size);
            assert_eq!(
                PitTraffic::from_state_bytes(&bytes).unwrap().state_bytes(),
                bytes
            );
        }
        let bytes = PitTraffic::new(1, 1).state_bytes();
        for end in 0..bytes.len() {
            assert!(PitTraffic::from_state_bytes(&bytes[..end]).is_err());
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(PitTraffic::from_state_bytes(&trailing).is_err());
        let mut invalid = bytes;
        invalid[24] = 2; // First reservation's presence flag.
        assert!(PitTraffic::from_state_bytes(&invalid).is_err());
    }

    use super::*;
    use crate::physics::records::{CarRecord, Definition};
    fn cars(count: usize) -> Vec<Vehicle> {
        (0..count)
            .map(|_| {
                let mut car = Vehicle {
                    state: CarRecord::default(),
                    definition: Definition::default(),
                };
                car.state.set_vec(0x7c, [1., 0., 0.]);
                car.state.set_vec(0x88, [0., 1., 0.]);
                car.state.set_vec(0x94, [0., 0., 1.]);
                car.definition.set_vec(0x10, [1., 1., 2.]);
                car.state.raw[1] = 1;
                car
            })
            .collect()
    }
    fn crews(count: usize) -> Vec<PitRecord> {
        (0..count)
            .map(|i| {
                let mut p = PitRecord::default();
                p.raw[0] = 6;
                p.set_vec(0x16c, [i as f32 * 30., 0., 0.]);
                p
            })
            .collect()
    }
    #[test]
    fn twenty_four_arrivals_balance_across_six_crews_and_all_can_claim() {
        let mut cars = cars(24);
        let crews = crews(6);
        let mut traffic = PitTraffic::new(24, 6);
        traffic.refresh(&mut cars, &[Some(100); 24], &crews, None, &[None; 24], 10);
        for slot in 0..24 {
            assert_eq!(traffic.targets[slot], Some(slot % 6));
            assert!(traffic.can_claim(slot, slot % 6));
            assert!(traffic.ghost[slot]);
        }
        assert!((0..6).all(|crew| traffic.load(crew) == 4));
        traffic.validate_current(&traffic, &crews, 10).unwrap();
        traffic.validate_cars(&cars, &crews).unwrap();
    }
    #[test]
    fn free_crews_precede_loaded_crews_in_lane_order() {
        let crews = crews(3);
        let line = [[65., 0., 0.], [-5., 0., 0.]];
        let mut traffic = PitTraffic::for_track(4, &crews, &line);
        assert_eq!(traffic.crew_order, [2, 1, 0]);
        traffic.targets[0] = Some(2);
        assert_eq!(traffic.select(), Some(1));
        assert!(traffic.has_free_crew());
        traffic.targets[1] = Some(1);
        assert_eq!(traffic.select(), Some(0));
        traffic.targets[2] = Some(0);
        assert_eq!(traffic.select(), Some(2));
        assert!(!traffic.has_free_crew());
    }
    #[test]
    fn pit_ghosts_restore_after_service_against_solids_only() {
        let mut cars = cars(3);
        let crews = crews(1);
        cars[2].state.set_u32(0x48, 273);
        let skills = [Some(100), Some(100), None];
        let mut traffic = PitTraffic::new(3, 1);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 0);
        assert_eq!(traffic.ghost, [true, true, false]);
        cars[0].state.raw[1] = 2;
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 1);
        assert!(
            traffic.ghost[0],
            "human overlap blocks restoration after service"
        );
        cars[0].state.set_vec(0x58, [20., 0., 0.]);
        cars[1].state.set_vec(0x58, [20., 0., 0.]);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 2);
        assert!(traffic.ghost[0], "clearance cannot bypass the grace period");
        for tick in [2, 50, 150] {
            traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], tick);
            assert!(traffic.ghost[0]);
        }
        cars[0].state.set_vec(0x58, [0.; 3]);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 151);
        assert!(
            traffic.ghost[0],
            "human overlap still blocks after 150 ticks"
        );
        cars[0].state.set_vec(0x58, [20., 0., 0.]);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 151);
        assert!(!traffic.ghost[0]);
        assert!(
            traffic.ghost[1],
            "overlapping AI still receiving service is ignored"
        );
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 152);
        assert!(!traffic.ghost[0], "departing AI must not be ghosted again");
        cars[1].state.raw[1] = 2;
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 153);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 303);
        assert!(
            traffic.ghost[1],
            "another completed car sees the solid departure"
        );
        cars[0].state.set(0x58, 40.);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 304);
        assert!(!traffic.ghost[1]);
        assert!(!traffic.ghost[2]);
    }

    #[test]
    fn humans_ghost_through_service_and_departure_regardless_of_their_route_byte() {
        let mut cars = cars(2);
        let crews = crews(1);
        cars[0].state.raw[1] = 0;
        // A human's route byte holds its start hold, never a pit route.
        cars[1].state.set_u32(0x48, 273);
        cars[1].state.raw[1] = 1;
        let skills = [Some(100), None];
        let mut traffic = PitTraffic::new(2, 1);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 0);
        assert_eq!(traffic.ghost, [false, false], "humans approach solid");
        let mut record = crews[0].clone();
        pits::assign(&mut record, 1);
        traffic.services[1] = Some(Service { crew: 0, record });
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 1);
        assert_eq!(traffic.ghost, [false, true], "serviced human ghosts");
        traffic.services[1] = None;
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 10);
        for tick in [10, 100, 159, 160] {
            traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], tick);
            assert!(
                traffic.ghost[1],
                "departure grace and overlap keep the human ghosted"
            );
        }
        cars[1].state.set_vec(0x58, [20., 0., 0.]);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 160);
        assert!(!traffic.ghost[1]);
        traffic.refresh(&mut cars, &skills, &crews, None, &[None; 24], 161);
        assert!(!traffic.ghost[1], "leaving the box never ghosts it again");
    }

    #[test]
    fn simultaneous_service_completion_restores_one_overlapping_car_at_a_time() {
        let mut cars = cars(3);
        let crews = crews(1);
        let mut traffic = PitTraffic::new(3, 1);
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 0);
        for (slot, car) in cars.iter_mut().enumerate() {
            car.state.raw[1] = 2;
            let mut record = crews[0].clone();
            pits::assign(&mut record, slot);
            record.raw[1..9].fill(255);
            traffic.services[slot] = Some(Service { crew: 0, record });
        }
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 1);
        assert_eq!(traffic.ghost, [true, true, true]);
        // Racing route changes and checkpoint restore must retain the original
        // completion tick, even when the independent worker record remains.
        for car in &mut cars {
            car.state.raw[1] = 0;
        }
        traffic = PitTraffic::from_state_bytes(&traffic.state_bytes()).unwrap();
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 150);
        assert_eq!(traffic.ghost, [true, true, true]);
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 151);
        assert_eq!(traffic.ghost, [false, true, true]);
        traffic.validate_cars(&cars, &crews).unwrap();
        cars[0].state.set(0x58, 10.);
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 152);
        assert_eq!(traffic.ghost, [false, false, true]);
        cars[1].state.set(0x58, 20.);
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 153);
        assert_eq!(traffic.ghost, [false, false, false]);
        for car in &mut cars {
            car.state.raw[1] = 0;
        }
        traffic.refresh(&mut cars, &[Some(100); 3], &crews, None, &[None; 24], 154);
        assert_eq!(
            traffic.ghost,
            [false, false, false],
            "completed worker records must not reghost racing cars"
        );
    }
    #[test]
    fn saved_service_requires_current_shape_and_consistent_owner() {
        let crews = crews(1);
        let mut traffic = PitTraffic::new(2, 1);
        let mut record = crews[0].clone();
        pits::assign(&mut record, 1);
        traffic.services[1] = Some(Service { crew: 0, record });
        let restored = PitTraffic::from_state_bytes(&traffic.state_bytes()).unwrap();
        restored.validate(2, &crews).unwrap();
        let mut invalid = restored;
        invalid.services[1].as_mut().unwrap().record.raw[0] = 0;
        assert!(invalid.validate(2, &crews).is_err());
    }

    #[test]
    fn departure_timer_validates_cancels_and_restarts_on_a_new_stop() {
        let mut cars = cars(1);
        let crews = crews(1);
        let mut traffic = PitTraffic::new(1, 1);
        traffic.refresh(&mut cars, &[Some(100)], &crews, None, &[None; 24], 0);
        cars[0].state.raw[1] = 2;
        traffic.refresh(&mut cars, &[Some(100)], &crews, None, &[None; 24], 10);
        assert!(traffic.validate_current(&traffic, &crews, 9).is_err());
        traffic.validate_current(&traffic, &crews, 10).unwrap();
        traffic.ghost[0] = false;
        assert!(traffic.validate(1, &crews).is_err());
        traffic.ghost[0] = true;
        cars[0].state.raw[1] = 1;
        traffic.refresh(&mut cars, &[Some(100)], &crews, None, &[None; 24], 100);
        assert_eq!(traffic.service_completed_at[0], None);
        cars[0].state.raw[1] = 2;
        traffic.refresh(&mut cars, &[Some(100)], &crews, None, &[None; 24], 200);
        traffic.refresh(&mut cars, &[Some(100)], &crews, None, &[None; 24], 349);
        assert!(traffic.ghost[0]);
        traffic.cancel(0);
        assert!(!traffic.ghost[0]);
        assert_eq!(traffic.service_completed_at[0], None);
        traffic.validate(1, &crews).unwrap();
    }
}
