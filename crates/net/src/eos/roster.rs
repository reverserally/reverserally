//! Private pre-race lobby metadata. EOS owns member identity; the host owns setup.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The most bytes of setup JSON a lobby publishes in its attributes.
pub const MAX_SETUP_BYTES: usize = 14_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub short_name: String,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    pub helmet_color: Option<[u8; 3]>,
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 40
                && !self.name.chars().any(char::is_control),
            "Invalid multiplayer name"
        );
        crate::profiles::validate_short_name(&self.short_name)
    }
}
impl From<&crate::profiles::Driver> for Profile {
    fn from(driver: &crate::profiles::Driver) -> Self {
        Self {
            name: driver.name.clone(),
            short_name: driver.short_name.clone(),
            primary_color: driver.primary_color,
            secondary_color: driver.secondary_color,
            helmet_color: driver.helmet_color,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Car {
    pub name: String,
    pub index: u32,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub id: String,
    pub name: String,
    pub car: String,
    pub member: Option<String>,
    pub profile: Option<Profile>,
    pub car_index: u32,
    pub primary_color: [u8; 3],
    pub secondary_color: [u8; 3],
    pub helmet_color: Option<[u8; 3]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub id: String,
    pub round: usize,
    pub total: usize,
    /// Completed-round points in stable lobby driver order.
    pub points: Vec<u32>,
    pub awards: crate::settings::Points,
    pub starting_order: crate::settings::StartingOrder,
}

impl Series {
    /// Multiplayer has no qualifying session to award pole points.
    pub fn max_round_points(&self) -> u32 {
        let awards = &self.awards;
        awards
            .positions
            .iter()
            .take(self.points.len())
            .max()
            .copied()
            .unwrap_or(0)
            + awards.fastest_lap
            + awards.lead_lap
            + awards.most_laps_led
    }

    pub fn starting_grid(&self, drivers: &[Driver]) -> Vec<usize> {
        let mut order: Vec<_> = (0..drivers.len()).collect();
        if self.round == 1 {
            return order;
        }
        match self.starting_order {
            crate::settings::StartingOrder::Points => {
                order.sort_by_key(|&i| std::cmp::Reverse(self.points[i]))
            }
            crate::settings::StartingOrder::PointsReversed => {
                order.sort_by_key(|&i| self.points[i])
            }
            crate::settings::StartingOrder::Random => order.sort_by_cached_key(|&i| {
                crate::assets::sha256(
                    format!("{}:{}:{}", self.id, self.round, drivers[i].id).as_bytes(),
                )
            }),
        }
        order
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub version: u32,
    pub revision: u64,
    pub build: String,
    pub track: String,
    pub rules: String,
    pub assets: Vec<crate::lan::Asset>,
    pub drivers: Vec<Driver>,
    pub cars: Vec<Car>,
    pub starting: bool,
    pub editing: bool,
    pub reconnecting: Vec<String>,
    pub series: Option<Series>,
}
impl Setup {
    /// Host-only results -> lobby transition. Advancing the revision invalidates
    /// every old readiness vote while preserving stable member assignments.
    pub fn finish_race(&mut self, generation: u64) -> Result<()> {
        self.cancel_start(generation)?;
        self.series = None;
        Ok(())
    }
    /// Host-only return before the countdown. Readiness votes reset like
    /// after a race, but a series keeps the round that did not run.
    pub fn cancel_start(&mut self, generation: u64) -> Result<()> {
        ensure!(
            self.starting && self.revision == generation,
            "Stale lobby return"
        );
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("Lobby revision exhausted"))?;
        self.starting = false;
        self.editing = false;
        self.reconnecting.clear();
        Ok(())
    }
    /// Publish an asynchronous edit after any intervening membership changes.
    pub fn supersede(&mut self, previous: &Self) {
        self.revision = previous.revision + 1;
        for driver in &mut self.drivers {
            driver.member = previous
                .drivers
                .iter()
                .find(|d| d.id == driver.id)
                .and_then(|d| d.member.clone());
            driver.profile = previous
                .drivers
                .iter()
                .find(|d| d.id == driver.id)
                .and_then(|d| d.profile.clone());
        }
    }
    pub fn validate(&self) -> Result<()> {
        crate::lan::sharing::validate_manifest(&self.assets)?;
        ensure!(
            self.assets.len() == 2
                && self.assets.iter().filter(|a| a.kind == "car-packs").count() == 1,
            "Lobby setup requires one track and one complete car pack"
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_SETUP_BYTES,
            "Car pack and lobby metadata exceed the {MAX_SETUP_BYTES}-byte lobby limit"
        );
        ensure!(
            self.version == 4 && self.revision > 0,
            "Unsupported lobby setup"
        );
        ensure!(
            (1..=crate::lan::CAR_LIMIT).contains(&self.drivers.len()),
            "Invalid lobby roster"
        );
        if let Some(series) = &self.series {
            series.awards.validate()?;
            ensure!(
                (2..=1024).contains(&series.total)
                    && !series.id.is_empty()
                    && series.id.len() <= 128
                    && (1..=series.total).contains(&series.round)
                    && series.points.len() == self.drivers.len()
                    && series
                        .points
                        .iter()
                        .all(|p| *p <= (series.round as u32 - 1) * series.max_round_points()),
                "Invalid multiplayer series"
            );
        }
        ensure!(
            !self.cars.is_empty() && self.cars.len() <= 128,
            "Car packs in multiplayer require 1..128 drivable cars"
        );
        let mut indices = BTreeSet::new();
        for car in &self.cars {
            ensure!(
                indices.insert(car.index)
                    && car.name.len() <= 128
                    && car.sha256.len() == 64
                    && car.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid lobby car"
            );
        }
        for driver in &self.drivers {
            ensure!(
                self.cars
                    .iter()
                    .any(|c| c.index == driver.car_index && c.name == driver.car),
                "Driver car is outside the selected pack"
            );
            if let Some(profile) = &driver.profile {
                profile.validate()?;
            }
        }
        ensure!(
            self.build.len() <= 512 && self.track.len() <= 128 && self.rules.len() <= 512,
            "Lobby text exceeds its limit"
        );
        ensure!(
            self.drivers.iter().all(|d| !d.id.is_empty()
                && d.id.len() <= 128
                && d.name.len() <= 128
                && d.car.len() <= 128),
            "Invalid lobby driver"
        );
        ensure!(
            self.drivers
                .iter()
                .map(|d| &d.id)
                .collect::<BTreeSet<_>>()
                .len()
                == self.drivers.len(),
            "Duplicate lobby drivers"
        );
        let members: Vec<_> = self
            .drivers
            .iter()
            .filter_map(|d| d.member.as_ref())
            .collect();
        ensure!(
            members.iter().copied().collect::<BTreeSet<_>>().len() == members.len(),
            "Duplicate lobby assignments"
        );
        ensure!(
            self.reconnecting.len() <= crate::lan::GUEST_LIMIT
                && self.reconnecting.iter().all(|id| members.contains(&id)),
            "Invalid reconnect reservations"
        );
        ensure!(
            members
                .iter()
                .all(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())),
            "Invalid lobby member identity"
        );
        Ok(())
    }
    pub fn assign_members(&mut self, owner: &str, members: &[String]) -> bool {
        let old = self.drivers.clone();
        for (i, driver) in self.drivers.iter_mut().enumerate() {
            if i == 0 {
                driver.member = Some(owner.to_owned());
            } else if driver
                .member
                .as_ref()
                .is_some_and(|id| !members.contains(id) || id == owner)
            {
                driver.member = None;
                driver.profile = None;
            }
        }
        for id in members.iter().filter(|id| id.as_str() != owner) {
            if !self.drivers.iter().any(|d| d.member.as_ref() == Some(id))
                && let Some(driver) = self.drivers.iter_mut().skip(1).find(|d| d.member.is_none())
            {
                driver.member = Some(id.clone());
            }
        }
        old != self.drivers
    }
    /// Only the EOS member assigned to a slot may supply its human identity/car.
    /// Car requests belong to the current setup revision; stale requests cannot
    /// undo a host edit. Any accepted edit requires fresh readiness votes.
    pub fn apply_members(&mut self, states: &BTreeMap<String, Member>) -> bool {
        let old = self.drivers.clone();
        for driver in &mut self.drivers {
            let Some(state) = driver.member.as_ref().and_then(|id| states.get(id)) else {
                continue;
            };
            if state.build != self.build || state.validate().is_err() {
                continue;
            }
            if let Some(profile) = &state.profile {
                driver.profile = Some(profile.clone());
            }
            if state.revision == self.revision
                && let Some(index) = state.car
                && let Some(car) = self.cars.iter().find(|c| c.index == index)
            {
                driver.car_index = car.index;
                driver.car.clone_from(&car.name);
            }
        }
        old != self.drivers
    }

    pub fn race_assets(&self) -> Vec<crate::lan::Asset> {
        let mut assets: Vec<_> = self
            .assets
            .iter()
            .filter(|a| a.kind == "tracks")
            .cloned()
            .collect();
        for driver in &self.drivers {
            if let Some(car) = self.cars.iter().find(|c| c.index == driver.car_index)
                && !assets
                    .iter()
                    .any(|a| a.kind == "cars" && a.sha256 == car.sha256)
            {
                assets.push(crate::lan::Asset {
                    kind: "cars".into(),
                    name: car.name.clone(),
                    sha256: car.sha256.clone(),
                    reversed: false,
                });
            }
        }
        assets
    }
    /// Lobby-only assignment. Departed members immediately release their drivers;
    /// reconnect reservations apply only while a race is running.
    pub fn reconcile_members(
        &mut self,
        claims: &mut super::reconnect::Claims,
        view: &View,
    ) -> bool {
        let changed = self.assign_members(&view.owner, &view.members);
        // Returning from a race also ends its grace windows. Bind only current
        // members so the next race starts with fresh connection ownership.
        *claims = Default::default();
        for driver in &self.drivers {
            if let Some(id) = &driver.member
                && view.members.contains(id)
                && let Some(member) = view.states.get(id)
                && member.connection > 0
            {
                claims.bind(id, &driver.id, member.connection);
            }
        }
        changed
    }
    pub fn can_start(
        &self,
        owner: &str,
        members: &[String],
        states: &BTreeMap<String, Member>,
    ) -> bool {
        !self.starting
            && !self.editing
            && self.validate().is_ok()
            && members.contains(&owner.to_owned())
            && self
                .drivers
                .iter()
                .all(|d| d.member.as_ref().is_none_or(|id| members.contains(id)))
            && members
                .iter()
                .filter(|id| {
                    *id == owner || self.drivers.iter().any(|d| d.member.as_ref() == Some(id))
                })
                .all(|id| {
                    states.get(id).is_some_and(|m| {
                        m.revision == self.revision
                            && m.connection > 0
                            && m.connection <= i64::MAX as u64
                            && m.build == self.build
                            && m.validate().is_ok()
                            && self
                                .drivers
                                .iter()
                                .find(|d| d.member.as_ref() == Some(id))
                                .is_none_or(|d| {
                                    m.profile == d.profile
                                        && m.car.is_none_or(|car| car == d.car_index)
                                })
                            && m.ready
                            && m.error.is_empty()
                    })
                })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub connection: u64,
    pub revision: u64,
    pub build: String,
    pub ready: bool,
    pub error: String,
    pub profile: Option<Profile>,
    pub car: Option<u32>,
}
impl Member {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.build.len() <= 512
                && self.error.len() <= 256
                && self.connection > 0
                && self.connection <= i64::MAX as u64,
            "Invalid lobby member"
        );
        if let Some(profile) = &self.profile {
            profile.validate()?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub public_lobby: bool,
    pub local: String,
    pub owner: String,
    pub members: Vec<String>,
    pub setup: Option<Setup>,
    pub states: BTreeMap<String, Member>,
}
impl View {
    /// The connection service can see a join before this cached UI snapshot.
    /// Only a previously observed member missing now is a confirmed departure.
    pub fn departed_since(&self, previous: &[String]) -> BTreeSet<String> {
        previous
            .iter()
            .filter(|id| !self.members.contains(id))
            .cloned()
            .collect()
    }
}
#[derive(Clone, Default)]
pub struct Control {
    pub public_lobby: Option<bool>,
    pub claims: super::reconnect::Claims,
    pub enabled: bool,
    pub setup: Option<Setup>,
    pub member: Option<Member>,
    pub view: View,
    pub error: Option<String>,
}

/// Display names may differ between asset catalogues; content is the admission key.
pub fn same_assets(a: &[crate::lan::Asset], b: &[crate::lan::Asset]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.kind == b.kind && a.sha256 == b.sha256 && a.reversed == b.reversed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn series_validates_rounds_scores_and_uses_stable_driver_grids() {
        let mut setup = setup();
        let mut series = Series {
            id: "championship".into(),
            round: 1,
            total: 3,
            points: vec![0; setup.drivers.len()],
            awards: crate::settings::Points::default(),
            starting_order: crate::settings::StartingOrder::Points,
        };
        setup.series = Some(series.clone());
        setup.validate().unwrap();
        assert_eq!(series.starting_grid(&setup.drivers), vec![0, 1, 2, 3]);
        series.round = 2;
        series.points = vec![4, 10, 4, 0];
        assert_eq!(series.starting_grid(&setup.drivers), vec![1, 0, 2, 3]);
        series.starting_order = crate::settings::StartingOrder::PointsReversed;
        assert_eq!(series.starting_grid(&setup.drivers), vec![3, 0, 2, 1]);
        series.starting_order = crate::settings::StartingOrder::Random;
        let grid = series.starting_grid(&setup.drivers);
        assert_eq!(series.starting_grid(&setup.drivers), grid);
        let mut sorted = grid;
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
        setup.series = Some(series.clone());
        setup.validate().unwrap();
        for invalid in [
            Series {
                round: 0,
                ..series.clone()
            },
            Series {
                round: 4,
                ..series.clone()
            },
            Series {
                total: 1025,
                ..series.clone()
            },
            Series {
                points: vec![1],
                ..series.clone()
            },
            Series {
                points: vec![201; 4],
                ..series.clone()
            },
        ] {
            setup.series = Some(invalid);
            assert!(setup.validate().is_err());
        }
        series.awards.positions[0] = 100;
        series.awards.fastest_lap = 100;
        series.awards.lead_lap = 100;
        series.awards.most_laps_led = 100;
        series.points[0] = 400;
        setup.series = Some(series.clone());
        setup.validate().unwrap();
        series.points[0] += 1;
        setup.series = Some(series);
        assert!(setup.validate().is_err());
        setup.starting = true;
        setup.finish_race(setup.revision).unwrap();
        assert!(
            setup.series.is_none(),
            "Returning after the finale cannot replay stale standings"
        );
    }
    #[test]
    fn members_only_edit_their_assigned_identity_and_current_pack_car() {
        let mut setup = setup();
        let members = vec![id(1), id(2), id(3)];
        setup.assign_members(&id(1), &members);
        setup.cars.push(Car {
            name: "Rallycar".into(),
            index: 5,
            sha256: "c".repeat(64),
        });
        let profile = Profile::from(&crate::profiles::multiplayer::draft());
        let mut states = BTreeMap::from([(
            id(2),
            Member {
                connection: 2,
                revision: setup.revision,
                build: setup.build.clone(),
                profile: Some(profile.clone()),
                car: Some(5),
                ..Default::default()
            },
        )]);
        assert!(setup.apply_members(&states));
        assert_eq!(setup.drivers[1].profile, Some(profile));
        assert_eq!(setup.drivers[1].car, "Rallycar");
        assert_eq!(setup.drivers[0].profile, None);
        assert_eq!(setup.drivers[2].car_index, 0);
        assert!(!setup.apply_members(&states));
        states.get_mut(&id(2)).unwrap().car = Some(999);
        assert!(!setup.apply_members(&states));
        states.get_mut(&id(2)).unwrap().car = Some(0);
        setup.revision += 1;
        assert!(!setup.apply_members(&states));
        states.get_mut(&id(2)).unwrap().revision = setup.revision;
        assert!(setup.apply_members(&states));
        states
            .get_mut(&id(2))
            .unwrap()
            .profile
            .as_mut()
            .unwrap()
            .name = "\n".into();
        states.get_mut(&id(2)).unwrap().car = Some(5);
        assert!(!setup.apply_members(&states));
        setup.assign_members(&id(1), &[id(1), id(3)]);
        assert!(setup.drivers[1].profile.is_none());
        assert_eq!(setup.drivers[1].name, "Driver 1");
    }
    #[test]
    fn host_can_start_with_unoccupied_ai_entries_and_joins_replace_them_in_order() {
        for count in 1..=4 {
            let mut s = setup();
            s.drivers.truncate(count);
            s.assign_members(&id(1), &[id(1)]);
            let mut members = vec![id(1)];
            let mut states = BTreeMap::from([(
                id(1),
                Member {
                    connection: 1,
                    revision: s.revision,
                    build: s.build.clone(),
                    ready: true,
                    error: String::new(),
                    ..Default::default()
                },
            )]);
            assert!(s.can_start(&id(1), &members, &states));
            for n in 2..=count {
                members.push(id(n));
                s.assign_members(&id(1), &members);
                assert_eq!(s.drivers[n - 1].member, Some(id(n)));
                assert!(!s.can_start(&id(1), &members, &states));
                states.insert(
                    id(n),
                    Member {
                        connection: n as u64,
                        revision: s.revision,
                        build: s.build.clone(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                );
                assert!(s.can_start(&id(1), &members, &states));
            }
        }
    }
    #[test]
    fn lobby_departure_immediately_releases_driver_for_ai_or_next_guest() {
        use super::super::reconnect::Claims;
        let now = std::time::Instant::now();
        let mut setup = setup();
        setup.drivers.truncate(3);
        let mut view = View {
            owner: id(1),
            members: vec![id(1), id(2), id(3)],
            ..Default::default()
        };
        let mut claims = Claims::default();
        setup.assign_members(&id(1), &view.members);
        claims.bind(&id(2), &setup.drivers[1].id, 10);
        claims.disconnect(&id(2), now);
        view.members = vec![id(1), id(3)];
        assert!(setup.reconcile_members(&mut claims, &view));
        assert_eq!(setup.drivers[1].member, None);
        assert_eq!(setup.drivers[2].member, Some(id(3)));
        assert!(!claims.available(&id(2), now));
        assert!(!claims.reclaim(&id(2), &setup.drivers[1].id, 11, now));
        view.members.push(id(4));
        assert!(setup.reconcile_members(&mut claims, &view));
        assert_eq!(setup.drivers[1].member, Some(id(4)));
        assert_eq!(setup.drivers[2].member, Some(id(3)));
    }
    #[test]
    fn host_can_ready_and_start_immediately_after_only_guest_leaves() {
        use super::super::reconnect::Claims;
        let mut setup = setup();
        setup.assign_members(&id(1), &[id(1), id(2)]);
        let mut view = View {
            owner: id(1),
            members: vec![id(1)],
            states: BTreeMap::from([(
                id(1),
                Member {
                    connection: 1,
                    revision: setup.revision,
                    build: setup.build.clone(),
                    ready: true,
                    error: String::new(),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        assert!(setup.reconcile_members(&mut Claims::default(), &view));
        setup.revision += 1;
        assert!(!setup.can_start(&id(1), &view.members, &view.states));
        view.states.get_mut(&id(1)).unwrap().revision = setup.revision;
        assert!(setup.can_start(&id(1), &view.members, &view.states));
        assert!(setup.drivers.iter().skip(1).all(|d| d.member.is_none()));
    }
    #[test]
    fn returning_to_lobby_ends_race_reservations_and_binds_current_connections() {
        use super::super::reconnect::Claims;
        let now = std::time::Instant::now();
        let mut setup = setup();
        let mut claims = Claims::default();
        let mut view = View {
            owner: id(1),
            members: vec![id(1), id(2), id(3)],
            ..Default::default()
        };
        setup.assign_members(&id(1), &view.members);
        setup.starting = true;
        claims.bind(&id(2), &setup.drivers[1].id, 10);
        claims.disconnect(&id(2), now);
        view.states.insert(
            id(2),
            Member {
                connection: 11,
                revision: setup.revision,
                build: setup.build.clone(),
                ready: false,
                error: String::new(),
                ..Default::default()
            },
        );
        setup.finish_race(setup.revision).unwrap();
        setup.reconcile_members(&mut claims, &view);
        assert!(!claims.available(&id(2), now));
        view.states.get_mut(&id(2)).unwrap().ready = true;
        assert!(!setup.reconcile_members(&mut claims, &view));
        assert_eq!(setup.drivers[1].member, Some(id(2)));
        // A disconnect in the next race reserves the new connection, not the
        // previous race's connection or its deadline.
        claims.disconnect(&id(2), now);
        assert!(!claims.reclaim(&id(2), &setup.drivers[1].id, 11, now));
        assert!(claims.reclaim(&id(2), &setup.drivers[1].id, 12, now));
    }
    #[test]
    fn three_races_require_fresh_ready_votes_and_preserve_assignments() {
        let mut setup = setup();
        let members = vec![id(1), id(2), id(3)];
        setup.assign_members(&id(1), &members);
        let drivers = setup.drivers.clone();
        let mut states: BTreeMap<String, Member> = BTreeMap::new();
        for race in 0..3 {
            assert!(!setup.can_start(&id(1), &members, &states));
            for member in &members {
                states.insert(
                    member.clone(),
                    Member {
                        connection: 1,
                        revision: setup.revision,
                        build: setup.build.clone(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                );
            }
            assert!(setup.can_start(&id(1), &members, &states));
            let generation = setup.revision;
            setup.starting = true;
            assert!(setup.finish_race(generation + 1).is_err());
            assert_eq!(setup.revision, generation);
            setup.finish_race(generation).unwrap();
            assert!(!setup.can_start(&id(1), &members, &states));
            assert_eq!(setup.drivers, drivers);
            assert!(setup.finish_race(generation).is_err());
            let mut edited = setup.clone();
            edited.track = format!("Track {race}");
            edited.supersede(&setup);
            setup = edited;
        }
    }
    #[test]
    fn a_cancelled_start_needs_fresh_votes_and_keeps_its_series_round() {
        let mut setup = setup();
        setup.assign_members(&id(1), &[id(1), id(2)]);
        let series = Series {
            id: "championship".into(),
            round: 2,
            total: 3,
            points: vec![4, 10, 0, 0],
            awards: crate::settings::Points::default(),
            starting_order: crate::settings::StartingOrder::Points,
        };
        setup.series = Some(series.clone());
        let generation = setup.revision;
        assert!(setup.cancel_start(generation).is_err());
        setup.starting = true;
        assert!(setup.cancel_start(generation + 1).is_err());
        setup.reconnecting.push(id(2));
        setup.cancel_start(generation).unwrap();
        assert_eq!(setup.revision, generation + 1);
        assert!(!setup.starting && setup.reconnecting.is_empty());
        assert_eq!(setup.series, Some(series));
        assert!(setup.cancel_start(generation).is_err());
        setup.starting = true;
        setup.finish_race(generation + 1).unwrap();
        assert_eq!(setup.series, None);
    }
    #[test]
    fn setup_edit_preserves_assignments_when_member_sort_order_differs_from_join_order() {
        let mut old = setup();
        old.assign_members(&id(1), &[id(1), id(3)]);
        old.assign_members(&id(1), &[id(1), id(2), id(3)]);
        let mut edited = setup();
        edited.revision = 2;
        edited.rules = "Changed laps".into();
        edited.supersede(&old);
        edited.assign_members(&id(1), &[id(1), id(2), id(3)]);
        assert_eq!(edited.drivers, old.drivers);
        edited.drivers.remove(1);
        edited.supersede(&old);
        assert_eq!(edited.drivers[1].member, old.drivers[2].member);
    }
    #[test]
    fn asynchronous_edit_advances_past_membership_revisions_and_invalidates_ready() {
        let members = vec![id(1), id(2), id(3)];
        let mut pending = setup();
        pending.revision = 2;
        pending.rules = "Changed laps".into();
        let mut current = setup();
        current.assign_members(&id(1), &members);
        current.revision = 5;
        let states = members
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Member {
                        connection: 1,
                        revision: 5,
                        build: current.build.clone(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        assert!(current.can_start(&id(1), &members, &states));
        pending.supersede(&current);
        assert_eq!(pending.revision, 6);
        assert_eq!(pending.drivers, current.drivers);
        assert!(!pending.can_start(&id(1), &members, &states));
    }
    #[test]
    fn stale_membership_snapshot_does_not_retire_a_newly_accepted_peer() {
        let mut view = View {
            members: vec![id(1)],
            ..Default::default()
        };
        let pending_peer = id(2);
        assert!(!view.departed_since(&[id(1)]).contains(&pending_peer));
        view.members.push(pending_peer.clone());
        assert!(view.departed_since(&[id(1)]).is_empty());
        let previous = view.members.clone();
        view.members.retain(|id| id != &pending_peer);
        assert_eq!(
            view.departed_since(&previous),
            BTreeSet::from([pending_peer])
        );
    }
    #[test]
    fn editing_incompatible_and_unready_drivers_block_start_but_spectators_do_not() {
        let mut s = setup();
        let members = vec![id(1), id(2), id(3)];
        s.assign_members(&id(1), &members);
        let mut states: BTreeMap<_, _> = members
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Member {
                        connection: 1,
                        revision: 1,
                        build: s.build.clone(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        assert!(s.can_start(&id(1), &members, &states));
        s.editing = true;
        assert!(!s.can_start(&id(1), &members, &states));
        s.editing = false;
        states.get_mut(&id(2)).unwrap().build = "wrong".into();
        assert!(!s.can_start(&id(1), &members, &states));
        states.get_mut(&id(2)).unwrap().build = s.build.clone();
        states.get_mut(&id(2)).unwrap().error = "Missing car".into();
        assert!(!s.can_start(&id(1), &members, &states));
        states.get_mut(&id(2)).unwrap().error.clear();
        states.get_mut(&id(2)).unwrap().ready = false;
        assert!(!s.can_start(&id(1), &members, &states));
        states.get_mut(&id(2)).unwrap().ready = true;
        let mut extra = members;
        extra.push(id(4));
        assert!(s.can_start(&id(1), &extra, &states));
    }
    #[test]
    fn asset_admission_ignores_labels_but_checks_direction_and_definition() {
        let s = setup();
        let mut other = s.assets.clone();
        other[0].name = "Renamed file".into();
        assert!(same_assets(&s.assets, &other));
        other[0].reversed = true;
        assert!(!same_assets(&s.assets, &other));
        other[0].reversed = false;
        other[1].sha256 = "c".repeat(64);
        assert!(!same_assets(&s.assets, &other));
    }
    fn id(n: usize) -> String {
        format!("{n:032x}")
    }
    fn setup() -> Setup {
        Setup {
            version: 4,
            revision: 1,
            build: "build".into(),
            track: "Track".into(),
            rules: "6 laps".into(),
            starting: false,
            editing: false,
            reconnecting: Vec::new(),
            series: None,
            assets: vec![
                crate::lan::Asset {
                    kind: "tracks".into(),
                    name: "Track".into(),
                    sha256: "a".repeat(64),
                    reversed: false,
                },
                crate::lan::Asset {
                    kind: "car-packs".into(),
                    name: "Car".into(),
                    sha256: "b".repeat(64),
                    reversed: false,
                },
            ],
            cars: vec![crate::eos::roster::Car {
                name: "Car".into(),
                index: 0,
                sha256: "b".repeat(64),
            }],
            drivers: (0..4)
                .map(|i| Driver {
                    id: format!("driver{i}"),
                    name: format!("Driver {i}"),
                    car: "Car".into(),
                    profile: None,
                    car_index: 0,
                    primary_color: [255, 110, 26],
                    secondary_color: [230, 235, 240],
                    helmet_color: None,
                    member: None,
                })
                .collect(),
        }
    }
    #[test]
    fn readiness_is_revision_bound_and_every_assigned_member_must_be_present() {
        let mut s = setup();
        let members = vec![id(1), id(2), id(3)];
        assert!(s.assign_members(&id(1), &members));
        s.validate().unwrap();
        let states = members
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Member {
                        connection: 1,
                        revision: 1,
                        build: "build".into(),
                        ready: true,
                        error: String::new(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        assert!(s.can_start(&id(1), &members, &states));
        assert!(!s.can_start(&id(1), &members[..2], &states));
        s.revision += 1;
        assert!(!s.can_start(&id(1), &members, &states));
        s.revision = 1;
        s.starting = true;
        assert!(!s.can_start(&id(1), &members, &states));
    }
    #[test]
    fn membership_order_does_not_transfer_driver_and_departure_clears_assignment() {
        let mut s = setup();
        s.assign_members(&id(1), &[id(1), id(2), id(3)]);
        assert!(!s.assign_members(&id(1), &[id(3), id(2), id(1)]));
        assert_eq!(s.drivers[1].member, Some(id(2)));
        assert!(s.assign_members(&id(1), &[id(1), id(3)]));
        assert_eq!(s.drivers[1].member, None);
        assert_eq!(s.drivers[2].member, Some(id(3)));
        s.drivers[1].member = Some(id(3));
        assert!(s.validate().is_err());
    }
}
