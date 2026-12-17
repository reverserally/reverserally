//! A warm-up exchange precedes the timed echo, excluding P2P connection setup.
use std::time::{Duration, Instant};

pub const CHANNEL: u8 = 2;
pub const TIMEOUT: Duration = Duration::from_secs(20);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    Measuring,
    Measured(u128),
    ThisDevice,
    #[default]
    Unavailable,
}
impl Status {
    pub fn label(self) -> String {
        match self {
            Self::Measuring => "Ping: measuring…".into(),
            Self::Measured(ms) => format!("Ping: {ms} ms"),
            Self::ThisDevice => "Ping: this device".into(),
            Self::Unavailable => "Ping unavailable".into(),
        }
    }
}
pub(crate) fn packet(kind: u8, nonce: u64) -> [u8; 13] {
    let mut bytes = [0; 13];
    bytes[..4].copy_from_slice(b"RRP1");
    bytes[4] = kind;
    bytes[5..].copy_from_slice(&nonce.to_le_bytes());
    bytes
}
pub(crate) fn decode(bytes: &[u8]) -> Option<(u8, u64)> {
    if bytes.len() != 13 || &bytes[..4] != b"RRP1" || bytes[4] > 3 {
        return None;
    }
    Some((bytes[4], u64::from_le_bytes(bytes[5..].try_into().ok()?)))
}
pub(crate) struct Probe {
    nonce: u64,
    started: Instant,
    hello: Option<Instant>,
    sent: Option<Instant>,
    pub status: Status,
}
impl Probe {
    pub fn new(now: Instant) -> anyhow::Result<Self> {
        Ok(Self {
            nonce: super::reconnect::nonce()?,
            started: now,
            hello: None,
            sent: None,
            status: Status::Measuring,
        })
    }
    pub fn tick(&mut self, now: Instant) -> Option<[u8; 13]> {
        if self.status != Status::Measuring {
            return None;
        }
        if now.duration_since(self.started) >= TIMEOUT
            || self
                .sent
                .is_some_and(|at| now.duration_since(at) >= Duration::from_secs(5))
        {
            self.status = Status::Unavailable;
            return None;
        }
        if self.sent.is_none()
            && self
                .hello
                .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(2))
        {
            self.hello = Some(now);
            return Some(packet(0, self.nonce));
        }
        None
    }
    pub fn receive(&mut self, bytes: &[u8], now: Instant) -> Option<[u8; 13]> {
        let (kind, nonce) = decode(bytes)?;
        if nonce != self.nonce
            || self.status != Status::Measuring
            || now.duration_since(self.started) >= TIMEOUT
        {
            return None;
        }
        match (kind, self.sent) {
            (1, None) if self.hello.is_some() => {
                self.sent = Some(now);
                Some(packet(2, self.nonce))
            }
            (3, Some(at)) if now.duration_since(at) < Duration::from_secs(5) => {
                self.status = Status::Measured(now.duration_since(at).as_millis());
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_ping_excludes_handshake_and_rejects_stale_or_malformed_echoes() {
        let now = Instant::now();
        let mut probe = Probe::new(now).unwrap();
        let hello = probe.tick(now).unwrap();
        let (_, nonce) = decode(&hello).unwrap();
        assert!(probe.receive(&packet(3, nonce), now).is_none());
        assert!(probe.receive(&packet(1, nonce ^ 1), now).is_none());
        assert!(probe.receive(&[0; 13], now).is_none());
        assert!(probe.tick(now + Duration::from_secs(1)).is_none());
        let ready = now + Duration::from_secs(8);
        assert_eq!(
            probe.receive(&packet(1, nonce), ready),
            Some(packet(2, nonce))
        );
        assert!(
            probe
                .receive(&packet(1, nonce), ready + Duration::from_millis(10))
                .is_none()
        );
        probe.receive(&packet(3, nonce), ready + Duration::from_millis(42));
        assert_eq!(probe.status, Status::Measured(42));
        probe.receive(&packet(3, nonce), ready + Duration::from_millis(90));
        assert_eq!(probe.status, Status::Measured(42));
    }
    #[test]
    fn discovery_ping_times_out_warmup_and_timed_echo() {
        let now = Instant::now();
        let mut probe = Probe::new(now).unwrap();
        probe.tick(now);
        probe.tick(now + TIMEOUT);
        assert_eq!(probe.status, Status::Unavailable);
        let mut probe = Probe::new(now).unwrap();
        let (_, nonce) = decode(&probe.tick(now).unwrap()).unwrap();
        probe.receive(&packet(1, nonce), now);
        probe.receive(&packet(3, nonce), now + Duration::from_secs(5));
        probe.tick(now + Duration::from_secs(5));
        assert_eq!(probe.status, Status::Unavailable);
    }
}
