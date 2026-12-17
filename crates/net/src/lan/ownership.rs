//! Stable driver ownership is independent of connection order and grid placement.
use anyhow::{Result, ensure};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Assignment {
    pub connection: u64,
    pub driver: Option<String>,
}

pub struct Ownership {
    remote: Vec<String>,
    assignments: Vec<Assignment>,
    next: u64,
}
impl Ownership {
    pub fn new(ids: &[String]) -> Result<Self> {
        ensure!(
            (1..=super::CAR_LIMIT).contains(&ids.len()),
            "Invalid multiplayer roster size"
        );
        ensure!(
            ids.iter().all(|id| !id.is_empty())
                && ids.iter().collect::<BTreeSet<_>>().len() == ids.len(),
            "Multiplayer driver IDs must be unique"
        );
        let remote: Vec<_> = ids
            .iter()
            .enumerate()
            .skip(1)
            .map(|(_, id)| id.clone())
            .collect();
        Ok(Self {
            remote,
            assignments: Vec::new(),
            next: 1,
        })
    }
    /// Remote people the race admits as drivers: one per car other than the
    /// host's, up to the guest limit. Host AI drives the remaining cars.
    pub fn remote_capacity(&self) -> usize {
        self.remote.len().min(super::GUEST_LIMIT)
    }
    fn full(&self) -> bool {
        self.assignments
            .iter()
            .filter(|a| a.driver.is_some())
            .count()
            >= self.remote_capacity()
    }
    pub fn assign(&mut self) -> Option<Assignment> {
        if self.full() {
            return None;
        }
        let driver = self
            .remote
            .iter()
            .find(|id| {
                !self
                    .assignments
                    .iter()
                    .any(|a| a.driver.as_ref() == Some(*id))
            })?
            .clone();
        self.assign_driver(&driver)
    }
    pub fn assign_driver(&mut self, driver: &str) -> Option<Assignment> {
        if self.full()
            || !self.remote.iter().any(|id| id == driver)
            || self
                .assignments
                .iter()
                .any(|a| a.driver.as_deref() == Some(driver))
        {
            return None;
        }
        let assignment = Assignment {
            connection: self.next,
            driver: Some(driver.into()),
        };
        self.next += 1;
        self.assignments.push(assignment.clone());
        Some(assignment)
    }
    /// Call only after departure or host-authorized replacement. Reconnect
    /// eligibility is enforced separately by the authenticated lobby claims.
    pub fn release(&mut self, connection: u64) {
        self.assignments.retain(|a| a.connection != connection);
    }
    pub fn spectate(&mut self) -> Assignment {
        let assignment = Assignment {
            connection: self.next,
            driver: None,
        };
        self.next += 1;
        self.assignments.push(assignment.clone());
        assignment
    }
}

pub fn slot(ids: &[String], driver: &str) -> Result<usize> {
    ids.iter()
        .position(|id| id == driver)
        .ok_or_else(|| anyhow::anyhow!("Assigned multiplayer driver is missing"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lobby_assignment_uses_driver_identity_instead_of_arrival_order() {
        let ids = ["host", "a", "ai", "b"].map(String::from);
        let mut owner = Ownership::new(&ids).unwrap();
        assert_eq!(
            owner.assign_driver("b").unwrap().driver.as_deref(),
            Some("b")
        );
        assert!(owner.assign_driver("b").is_none());
        assert!(owner.assign_driver("host").is_none());
        assert_eq!(
            owner.assign_driver("ai").unwrap().driver.as_deref(),
            Some("ai")
        );
        assert!(owner.assign_driver("unknown").is_none());
        assert_eq!(
            owner.assign_driver("a").unwrap().driver.as_deref(),
            Some("a")
        );
    }
    #[test]
    fn a_full_grid_admits_only_the_guest_limit_and_host_ai_drives_the_rest() {
        let ids: Vec<_> = (0..crate::lan::CAR_LIMIT)
            .map(|i| format!("driver-{i}"))
            .collect();
        let mut owner = Ownership::new(&ids).unwrap();
        assert_eq!(owner.remote_capacity(), crate::lan::GUEST_LIMIT);
        let first = owner.assign().unwrap();
        assert_eq!(first.driver.as_deref(), Some("driver-1"));
        for _ in 1..crate::lan::GUEST_LIMIT {
            owner.assign().unwrap();
        }
        assert!(owner.assign().is_none());
        assert!(owner.assign_driver("driver-20").is_none());
        assert!(owner.spectate().driver.is_none());
        owner.release(first.connection);
        assert_eq!(
            owner.assign_driver("driver-20").unwrap().driver.as_deref(),
            Some("driver-20")
        );
        let mut too_many = ids;
        too_many.push("driver-24".into());
        assert!(Ownership::new(&too_many).is_err());
    }
    #[test]
    fn ownership_survives_reordering_and_does_not_transfer_on_disconnect() {
        let ids = ["host", "a", "bot", "b"].map(String::from);
        let mut owner = Ownership::new(&ids).unwrap();
        let first = owner.assign().unwrap();
        let second = owner.assign().unwrap();
        assert_eq!(first.driver.as_deref(), Some("a"));
        assert_eq!(second.driver.as_deref(), Some("bot"));
        let third = owner.assign().unwrap();
        assert_eq!(third.driver.as_deref(), Some("b"));
        assert!(owner.assign().is_none());
        let reordered = ["b", "bot", "host", "a"].map(String::from);
        assert_eq!(
            slot(&reordered, first.driver.as_deref().unwrap()).unwrap(),
            3
        );
        owner.release(first.connection);
        let replacement = owner.assign().unwrap();
        assert_eq!(replacement.driver.as_deref(), Some("a"));
        assert_ne!(replacement.connection, first.connection);
        assert_eq!(
            slot(&reordered, third.driver.as_deref().unwrap()).unwrap(),
            0
        );
        let spectator = owner.spectate();
        assert!(spectator.driver.is_none());
        assert!(
            owner.assign().is_none(),
            "Spectating must not release another driver's place"
        );
        assert_ne!(spectator.connection, replacement.connection);
    }
}
