//! Host-owned reservations. A transport never chooses another player's driver.
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const WINDOW: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
struct Claim {
    driver: String,
    connection: u64,
    deadline: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Claims(BTreeMap<String, Claim>);
impl Claims {
    pub fn bind(&mut self, member: &str, driver: &str, connection: u64) {
        let claim = self.0.entry(member.into()).or_insert_with(|| Claim {
            driver: driver.into(),
            connection,
            deadline: None,
        });
        if claim.deadline.is_none() {
            claim.driver = driver.into();
            claim.connection = connection;
        }
    }
    pub fn disconnect(&mut self, member: &str, now: Instant) {
        if let Some(claim) = self.0.get_mut(member) {
            claim.deadline.get_or_insert(now + WINDOW);
        }
    }
    pub fn available(&self, member: &str, now: Instant) -> bool {
        self.0
            .get(member)
            .is_some_and(|c| c.deadline.is_some_and(|end| now < end))
    }
    pub fn expired(&self, member: &str, now: Instant) -> bool {
        self.0
            .get(member)
            .is_some_and(|c| c.deadline.is_some_and(|end| now >= end))
    }
    pub fn reclaim(&mut self, member: &str, driver: &str, connection: u64, now: Instant) -> bool {
        let Some(claim) = self.0.get_mut(member) else {
            return false;
        };
        if claim.driver != driver
            || connection == 0
            || claim.connection == connection
            || !claim.deadline.is_some_and(|end| now < end)
        {
            return false;
        }
        claim.connection = connection;
        // Loading does not extend the original reconnect deadline.
        true
    }
    pub fn loaded(&mut self, member: &str, connection: u64, now: Instant) -> bool {
        if let Some(claim) = self.0.get_mut(member)
            && claim.connection == connection
            && claim.deadline.is_none_or(|end| now < end)
        {
            claim.deadline = None;
            return true;
        }
        false
    }
}

/// Every guest publishes a new nonce when opening a lobby connection. Retained
/// races advance the low-order revision without reusing a departed connection's
/// traffic generation. Keep enough headroom for all supported setup revisions.
pub fn nonce() -> anyhow::Result<u64> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Create connection identity: {e}"))?;
    Ok((u64::from_le_bytes(bytes) >> 1).max(1))
}
pub fn generation(revision: u64, connection: u64) -> anyhow::Result<u64> {
    anyhow::ensure!(
        connection > 0 && connection <= i64::MAX as u64,
        "Invalid connection identity"
    );
    anyhow::ensure!(
        revision > 0 && revision <= u32::MAX as u64,
        "Invalid race revision"
    );
    Ok(connection + revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect_is_identity_bound_bounded_and_cannot_replace_a_live_driver() {
        let now = Instant::now();
        let mut claims = Claims::default();
        claims.bind("alice", "driver-2", 10);
        assert!(!claims.reclaim("alice", "driver-2", 11, now));
        claims.disconnect("alice", now);
        assert!(!claims.reclaim("bob", "driver-2", 11, now));
        assert!(!claims.reclaim("alice", "driver-3", 11, now));
        assert!(!claims.reclaim("alice", "driver-2", 10, now));
        assert!(claims.reclaim("alice", "driver-2", 11, now));
        claims.loaded("alice", 10, now);
        assert!(claims.available("alice", now));
        claims.loaded("alice", 11, now);
        assert!(!claims.available("alice", now));
        assert!(!claims.reclaim("alice", "driver-2", 12, now));
    }
    #[test]
    fn repeated_failures_and_slow_loading_never_extend_the_window() {
        let now = Instant::now();
        let mut claims = Claims::default();
        claims.bind("alice", "driver-2", 10);
        claims.disconnect("alice", now);
        assert!(claims.reclaim("alice", "driver-2", 11, now + WINDOW / 2));
        claims.disconnect("alice", now + WINDOW / 2);
        assert!(!claims.reclaim("alice", "driver-2", 12, now + WINDOW));
        assert!(claims.expired("alice", now + WINDOW));
        assert!(!claims.loaded("alice", 11, now + WINDOW));
    }
    #[test]
    fn connection_generation_changes_on_rejoin_and_advances_between_races() {
        assert!(generation(4, 80).unwrap() > generation(3, 80).unwrap());
        assert_ne!(generation(4, 80).unwrap(), generation(4, 90).unwrap());
        assert!(generation(1, 0).is_err());
        assert!(generation(u64::MAX, 1).is_err());
    }
}
