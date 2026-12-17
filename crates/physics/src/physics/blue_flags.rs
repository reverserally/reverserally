//! Blue flags: cars half a lap or more apart pass through each other.
//!
//! A car's race distance is the checkpoints the race has seen it pass, laps
//! included, plus how far it has come from the last one towards the next, in
//! checkpoint units. A lapping car meets the car it laps about a whole lap
//! ahead, and cars racing each other are about level, so half a lap tells the
//! two apart with the most margin either way. Lap counts alone would not:
//! they differ for a moment while two cars race across the finish line, and
//! agree for a moment while a leader follows a backmarker across it.
//!
//! A car that has finished is ahead of every car still racing, so cool-down
//! laps never block the race. A pair that stops colliding stays that way
//! until it is under half a lap apart and the two bodies are clear of each
//! other: contact never returns with the cars overlapping.
//!
//! The pair state is world state, saved and restored with it. Slipstream and
//! everything else between the cars carry on as before.
use super::{records::Vehicle, start_grid::separated};
use anyhow::{Result, ensure};

/// The race's view of each car, in slot order.
#[derive(Clone, Copy)]
pub struct Positions<'a> {
    /// Completed laps.
    pub completed: &'a [u16],
    /// Checkpoints passed on the current lap; empty before the race has any.
    pub gates: &'a [u16],
    /// Cars that took the flag. Retired cars are not finishers.
    pub finished: &'a [bool],
    /// The lap target, above every racing car's completed laps.
    pub laps: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlueFlags {
    /// Bit `j` of slot `i`: car `i` is ahead of car `j` and they pass through
    /// each other. A pair sets at most one of its two bits.
    ahead: Vec<u32>,
}

impl BlueFlags {
    pub fn new(count: usize) -> Self {
        Self {
            ahead: vec![0; count],
        }
    }

    /// Whether cars `a` and `b` pass through each other.
    pub fn apart(&self, a: usize, b: usize) -> bool {
        (self.ahead[a] >> b | self.ahead[b] >> a) & 1 != 0
    }

    /// The cars that `slot` is ahead of and passes through, as a bit mask.
    pub fn ahead(&self) -> &[u32] {
        &self.ahead
    }

    /// Move each pair on from the race's positions after the previous tick.
    pub fn update(&mut self, checkpoints: &[[f64; 4]], cars: &[Vehicle], race: Positions<'_>) {
        let gates = checkpoints.len();
        if gates < 2 {
            return;
        }
        let distance: Vec<f64> = (0..cars.len())
            .map(|slot| {
                if race.finished[slot] {
                    return (f64::from(race.laps) + 2.) * gates as f64;
                }
                let next = race.gates.get(slot).map_or(0, |&g| usize::from(g));
                let laps = f64::from(race.completed[slot]) * gates as f64;
                laps + next as f64 + fraction(checkpoints, next, cars[slot].state.vec(0x58))
            })
            .collect();
        let half = gates as f64 * 0.5;
        for i in 0..cars.len() {
            for j in i + 1..cars.len() {
                let gap = distance[i] - distance[j];
                let apart =
                    gap.abs() >= half || (self.apart(i, j) && !separated(&cars[i], &cars[j]));
                self.ahead[i] &= !(1 << j);
                self.ahead[j] &= !(1 << i);
                if apart {
                    if gap >= 0. {
                        self.ahead[i] |= 1 << j;
                    } else {
                        self.ahead[j] |= 1 << i;
                    }
                }
            }
        }
    }

    pub fn state_bytes(&self) -> Vec<u8> {
        let mut out = super::state_bytes::Writer::default();
        out.usize(self.ahead.len());
        for &mask in &self.ahead {
            out.u64(u64::from(mask));
        }
        out.0
    }

    pub fn from_state_bytes(bytes: &[u8], count: usize) -> Result<Self> {
        let mut input = super::state_bytes::Reader::new(bytes);
        let saved = input.count(8)?;
        ensure!(saved == count, "Blue flag roster differs");
        let ahead = (0..count)
            .map(|_| Ok(u32::try_from(input.u64()?)?))
            .collect::<Result<Vec<_>>>()?;
        input.finish()?;
        let flags = Self { ahead };
        flags.validate()?;
        Ok(flags)
    }

    fn validate(&self) -> Result<()> {
        ensure!(valid(&self.ahead), "Invalid blue flag pairs");
        Ok(())
    }
}

/// Each pair sets at most one bit, never a car's own, and only for cars in
/// the roster.
pub fn valid(ahead: &[u32]) -> bool {
    let count = ahead.len();
    count <= super::world::MAX_DRIVERS
        && ahead.iter().enumerate().all(|(slot, &mask)| {
            mask >> count == 0
                && mask >> slot & 1 == 0
                && (0..count).all(|other| mask >> other & ahead[other] >> slot & 1 == 0)
        })
}

/// How far a car has come from the checkpoint before `next` towards `next`,
/// between their centres: 0 at the earlier one, 1 at the next.
fn fraction(checkpoints: &[[f64; 4]], next: usize, position: [f32; 3]) -> f64 {
    let centre = |[x, z, ex, ez]: [f64; 4]| [(x + ex) * 0.5, (z + ez) * 0.5];
    let from = centre(checkpoints[(next + checkpoints.len() - 1) % checkpoints.len()]);
    let to = centre(checkpoints[next]);
    let along = [to[0] - from[0], to[1] - from[1]];
    let length2 = along[0] * along[0] + along[1] * along[1];
    if length2 <= 0. || length2.is_nan() {
        return 0.;
    }
    let offset = [
        f64::from(position[0]) - from[0],
        f64::from(position[2]) - from[1],
    ];
    ((offset[0] * along[0] + offset[1] * along[1]) / length2).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::super::records::{CarRecord, Definition};
    use super::*;

    /// A square lap of four checkpoints, 100 units a side; the finish is last.
    const SQUARE: [[f64; 4]; 4] = [
        [100., -5., 100., 5.],
        [95., 100., 105., 100.],
        [0., 95., 0., 105.],
        [-5., 0., 5., 0.],
    ];

    fn car(x: f32, z: f32) -> Vehicle {
        let mut v = Vehicle {
            state: CarRecord::default(),
            definition: Definition::default(),
        };
        v.definition.set_vec(0x10, [1., 0.5, 2.]);
        v.state.set_vec(0x7c, [1., 0., 0.]);
        v.state.set_vec(0x88, [0., 1., 0.]);
        v.state.set_vec(0x94, [0., 0., 1.]);
        v.state.set_vec(0x58, [x, 0., z]);
        v
    }

    fn update(flags: &mut BlueFlags, cars: &[Vehicle], completed: &[u16], gates: &[u16]) {
        flags.update(
            &SQUARE,
            cars,
            Positions {
                completed,
                gates,
                finished: &vec![false; cars.len()],
                laps: 10,
            },
        );
    }

    #[test]
    fn cars_racing_across_the_finish_line_keep_colliding() {
        // Car 0 has just crossed the line onto its fourth lap; car 1 is beside
        // it, still finishing its third.
        let mut flags = BlueFlags::new(2);
        let cars = [car(1., 0.5), car(-1., -0.5)];
        update(&mut flags, &cars, &[3, 2], &[0, 3]);
        assert!(!flags.apart(0, 1));
    }

    #[test]
    fn a_lapping_car_passes_through_the_car_it_laps_around_the_line() {
        // The leader is a lap ahead and closes in on the backmarker before the
        // finish line, follows it across and passes it after the line.
        let mut flags = BlueFlags::new(2);
        let steps = [
            // Leader on lap 5 half a lap behind: the pair stops colliding.
            ([car(50., 100.), car(50., 0.)], [4, 3], [2, 0]),
            ([car(0., 30.), car(0., 10.)], [4, 3], [3, 3]),
            // The backmarker crossed first: lap counts agree for a moment.
            ([car(0., 2.), car(1., -1.)], [4, 4], [3, 0]),
            ([car(0.5, -0.5), car(1., -1.)], [5, 4], [0, 0]),
            ([car(30., 0.), car(10., 0.)], [5, 4], [0, 0]),
        ];
        for (cars, completed, gates) in steps {
            update(&mut flags, &cars, &completed, &gates);
            assert!(flags.apart(0, 1));
            assert_eq!(flags.ahead(), [0b10, 0]);
        }
    }

    #[test]
    fn a_pair_collides_again_only_once_its_bodies_are_clear() {
        let mut flags = BlueFlags::new(2);
        update(
            &mut flags,
            &[car(50., 100.), car(50., 0.)],
            &[1, 0],
            &[2, 0],
        );
        assert!(flags.apart(0, 1));
        // The leader pits and the lapped car unlaps itself while they overlap.
        let overlapping = [car(50., 0.), car(50.5, 0.5)];
        update(&mut flags, &overlapping, &[1, 1], &[0, 0]);
        assert!(flags.apart(0, 1));
        // The car now ahead is the one that was lapped.
        assert_eq!(flags.ahead(), [0, 0b01]);
        let clear = [car(50., 0.), car(56., 0.)];
        update(&mut flags, &clear, &[1, 1], &[0, 0]);
        assert!(!flags.apart(0, 1));
    }

    #[test]
    fn backmarkers_race_each_other_while_the_leaders_pass_through() {
        // Cars 0 and 1 lap cars 2 and 3; each pair keeps racing.
        let mut flags = BlueFlags::new(4);
        let cars = [car(48., 0.), car(46., 1.), car(50., 0.), car(52., -1.)];
        update(&mut flags, &cars, &[6, 6, 5, 5], &[0, 0, 0, 0]);
        assert!(!flags.apart(0, 1) && !flags.apart(2, 3));
        for (a, b) in [(0, 2), (0, 3), (1, 2), (1, 3)] {
            assert!(flags.apart(a, b));
        }
        assert_eq!(flags.ahead(), [0b1100, 0b1100, 0, 0]);
    }

    #[test]
    fn finishers_pass_through_cars_still_racing_but_not_each_other() {
        let mut flags = BlueFlags::new(3);
        let cars = [car(10., 0.), car(8., 0.), car(12., 0.)];
        flags.update(
            &SQUARE,
            &cars,
            Positions {
                completed: &[10, 10, 9],
                gates: &[0, 0, 0],
                finished: &[true, true, false],
                laps: 10,
            },
        );
        assert!(!flags.apart(0, 1));
        assert!(flags.apart(0, 2) && flags.apart(1, 2));
        assert_eq!(flags.ahead(), [0b100, 0b100, 0]);
    }

    #[test]
    fn two_checkpoint_laps_use_the_distance_between_them() {
        let course = [[50., -5., 50., 5.], [-5., 0., 5., 0.]];
        let mut flags = BlueFlags::new(2);
        let positions = |completed, gates| Positions {
            completed,
            gates,
            finished: &[false, false],
            laps: 10,
        };
        // Both cars just past the finish line, a lap apart.
        flags.update(
            &course,
            &[car(4., 0.), car(3., 0.)],
            positions(&[2, 1], &[0, 0]),
        );
        assert!(flags.apart(0, 1));
        // Level on the same lap either side of the checkpoint.
        let mut flags = BlueFlags::new(2);
        flags.update(
            &course,
            &[car(51., 0.), car(49., 0.)],
            positions(&[1, 1], &[1, 0]),
        );
        assert!(!flags.apart(0, 1));
    }

    #[test]
    fn saved_pairs_keep_their_bits_and_reject_invalid_ones() {
        let mut flags = BlueFlags::new(3);
        flags.ahead = vec![0b100, 0b001, 0];
        let restored = BlueFlags::from_state_bytes(&flags.state_bytes(), 3).unwrap();
        assert_eq!(restored, flags);
        assert!(BlueFlags::from_state_bytes(&flags.state_bytes(), 2).is_err());
        for invalid in [vec![0b001, 0, 0], vec![0b010, 0b001, 0], vec![0b1000, 0, 0]] {
            let bytes = BlueFlags { ahead: invalid }.state_bytes();
            assert!(BlueFlags::from_state_bytes(&bytes, 3).is_err());
        }
    }
}
