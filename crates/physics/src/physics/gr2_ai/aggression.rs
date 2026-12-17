//! How much a GR2 driver risks for position and how much contact it accepts.
//! The rating reweights traffic decisions, and every AI's weather-stop
//! judgement leans on it; grip, corner speed and pace belong to skill. Rating 5
//! multiplies every term by exactly one.
use crate::physics::world::World;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const DEFAULT: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rating(u8);

impl Default for Rating {
    fn default() -> Self {
        Self(DEFAULT)
    }
}

impl Rating {
    pub fn new(rating: u8) -> Result<Self> {
        let rating = Self(rating);
        rating.validate()?;
        Ok(rating)
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub(super) fn validate(self) -> Result<()> {
        ensure!((1..=10).contains(&self.0), "AI aggression must be 1..10");
        Ok(())
    }

    /// A multiplier running from `timid` at 1 through one at 5 to `bold` at 10.
    fn scale(self, timid: f32, bold: f32) -> f32 {
        if self.0 < DEFAULT {
            1. + (timid - 1.) * f32::from(DEFAULT - self.0) / f32::from(DEFAULT - 1)
        } else {
            1. + (bold - 1.) * f32::from(self.0 - DEFAULT) / f32::from(10 - DEFAULT)
        }
    }

    /// Weight of a forecast's positional gain against the distance it costs.
    pub(super) fn passing_reward(self) -> f32 {
        self.scale(0.5, 1.6)
    }

    /// Weight of body overlap, of crowding another car's lane and of pushing
    /// an opponent off the road.
    pub(super) fn contact_cost(self) -> f32 {
        self.scale(2.5, 0.3)
    }

    /// Metres kept behind a car in the way while shedding closing speed.
    pub(super) fn standoff(self) -> f32 {
        self.scale(2.5, 0.4)
    }

    /// Share of road speed kept when traffic asks for a lift.
    pub(super) fn lift(self) -> f32 {
        0.92 * self.scale(0.85 / 0.92, 0.97 / 0.92)
    }

    /// Braking demand assumed for a committed inside move, relative to the
    /// ordinary approach. More means a later braking point.
    pub(super) fn attack_braking(self) -> f32 {
        1.4 * self.scale(1.2 / 1.4, 1.6 / 1.4)
    }

    /// Pace advantage in m/s needed before a car ahead becomes a passing target.
    pub(super) fn passing_advantage(self) -> f32 {
        0.3 * self.scale(4., 1. / 3.)
    }

    /// Metres behind a car's tail within which it becomes a passing target
    /// whatever the pace advantage. A timid driver gives this up and waits
    /// for the advantage; the approach window already bounds a bolder one.
    pub(super) fn close_range(self) -> f32 {
        3. * self.scale(0., 1.)
    }

    /// Metres behind the target's tail from which its inside is worth claiming.
    pub(super) fn lunge(self) -> f32 {
        6. * self.scale(0.5, 1.5)
    }

    /// Metres between a claimant's nose and this driver's tail at which the
    /// driver leaves it the inside.
    pub(super) fn concession(self) -> f32 {
        1.5 * self.scale(2., 0.3)
    }

    /// Whether to defend the corner identified by `corner`. One corner in
    /// three at rating 5, none at 1 and every one at 10.
    pub(super) fn defends(self, corner: usize) -> bool {
        let residue = corner % 6;
        // Multiples of three come first, so rating 5 keeps exactly those.
        let rank = residue % 3 * 2 + residue / 3;
        rank < [0, 1, 1, 2, 2, 3, 3, 4, 5, 6][usize::from(self.0) - 1]
    }
}

/// The launch roster carries aggression for every driver, but only GR2 AI
/// drivers use it. GR1 and human controls are entirely unaffected.
pub fn configure(world: &mut World, ratings: &[u8]) -> Result<()> {
    ensure!(
        ratings.len() == world.cars.len(),
        "Invalid AI aggression roster"
    );
    let ratings = ratings
        .iter()
        .map(|&rating| Rating::new(rating))
        .collect::<Result<Vec<_>>>()?;
    // Every AI's pit judgement leans on its rating, GR1 included; humans
    // judge stops as rating 5.
    for (slot, rating) in ratings.iter().enumerate() {
        world.tyre_strategy[slot].aggression = if world.skills[slot].is_some() {
            rating.get()
        } else {
            DEFAULT
        };
    }
    if let Some(ai) = &mut world.gr2_ai {
        for (slot, rating) in ratings.into_iter().enumerate() {
            ai.drivers[slot].aggression = if world.skills[slot].is_some() {
                rating
            } else {
                Rating::default()
            };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggression_default_rating_keeps_every_traffic_term() {
        let rating = Rating::default();
        assert_eq!(rating.get(), 5);
        for (value, expected) in [
            (rating.passing_reward(), 1.),
            (rating.contact_cost(), 1.),
            (rating.standoff(), 1.),
            (rating.lift(), 0.92),
            (rating.attack_braking(), 1.4),
            (rating.passing_advantage(), 0.3),
            (rating.close_range(), 3.),
            (rating.lunge(), 6.),
            (rating.concession(), 1.5),
        ] {
            assert_eq!(value.to_bits(), f32::to_bits(expected));
        }
        for corner in 0..60 {
            assert_eq!(rating.defends(corner), corner.is_multiple_of(3));
        }
    }

    #[test]
    fn aggression_terms_change_monotonically_with_the_rating() {
        let ratings: Vec<_> = (1..=10).map(|r| Rating::new(r).unwrap()).collect();
        for pair in ratings.windows(2) {
            let [timid, bold] = [pair[0], pair[1]];
            assert!(bold.passing_reward() > timid.passing_reward());
            assert!(bold.contact_cost() < timid.contact_cost());
            assert!(bold.standoff() < timid.standoff());
            assert!(bold.lift() > timid.lift());
            assert!(bold.attack_braking() > timid.attack_braking());
            assert!(bold.passing_advantage() < timid.passing_advantage());
            assert!(bold.close_range() >= timid.close_range());
            assert!(bold.lunge() > timid.lunge());
            assert!(bold.concession() < timid.concession());
            let defended = |r: Rating| (0..6).filter(|&corner| r.defends(corner)).count();
            assert!(defended(bold) >= defended(timid));
            // A bolder driver defends every corner a more timid one would.
            assert!((0..6).all(|corner| !timid.defends(corner) || bold.defends(corner)));
        }
        let defended = |r: usize| (0..6).filter(|&c| ratings[r - 1].defends(c)).count();
        assert_eq!([defended(1), defended(5), defended(10)], [0, 2, 6]);
        assert!(ratings[0].lift() < 1. && ratings[9].lift() < 1.);
        assert!(ratings.iter().all(|r| r.contact_cost() > 0.));
    }

    #[test]
    fn aggression_rating_bounds_and_serialized_form() {
        for rating in [0, 11, 255] {
            assert!(Rating::new(rating).is_err());
        }
        for rating in 1..=10 {
            let value = Rating::new(rating).unwrap();
            assert_eq!(serde_json::to_value(value).unwrap(), rating);
            assert_eq!(
                serde_json::from_value::<Rating>(rating.into()).unwrap(),
                value
            );
        }
        // Deserialized state is validated by its owner before use.
        assert!(
            serde_json::from_value::<Rating>(0.into())
                .unwrap()
                .validate()
                .is_err()
        );
    }
}
