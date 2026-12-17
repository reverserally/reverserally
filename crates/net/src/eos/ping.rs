//! Monotonic, nonce-matched application RTT on the authenticated EOS connection.
use std::time::{Duration, Instant};
pub const CHANNEL: u8 = 1;
#[derive(Clone, Default)]
pub struct Ping {
    pending: Option<(u64, Instant)>,
    sent: Option<Instant>,
    sample: Option<(Duration, Instant)>,
}
impl Ping {
    pub fn request(&mut self, now: Instant) -> Option<[u8; 9]> {
        if self
            .sent
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
        {
            return None;
        }
        self.sent = Some(now);
        // A delayed echo from an earlier connection must not match after rejoin.
        let nonce = super::reconnect::nonce().ok()?;
        self.pending = Some((nonce, now));
        Some(packet(0, nonce))
    }
    pub fn receive(&mut self, bytes: &[u8], now: Instant) -> Option<[u8; 9]> {
        let bytes: &[u8; 9] = bytes.try_into().ok()?;
        let nonce = u64::from_le_bytes(bytes[1..].try_into().ok()?);
        match bytes[0] {
            0 => Some(packet(1, nonce)),
            1 => {
                if let Some((expected, at)) = self.pending
                    && expected == nonce
                {
                    self.pending = None;
                    let elapsed = now.duration_since(at);
                    if elapsed < Duration::from_secs(5) {
                        self.sample = Some((elapsed, now));
                    }
                }
                None
            }
            _ => None,
        }
    }
    pub fn milliseconds(&self, now: Instant) -> Option<u128> {
        self.sample
            .filter(|(_, at)| now.duration_since(*at) < Duration::from_secs(6))
            .map(|(d, _)| d.as_millis())
    }
    pub fn label(&self) -> String {
        self.milliseconds(Instant::now())
            .map_or_else(|| "Host ping: —".into(), |ms| format!("Host ping: {ms} ms"))
    }
}
fn packet(kind: u8, nonce: u64) -> [u8; 9] {
    let mut bytes = [0; 9];
    bytes[0] = kind;
    bytes[1..].copy_from_slice(&nonce.to_le_bytes());
    bytes
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ping_matches_nonce_bounds_rate_and_expires_samples() {
        let at = Instant::now();
        let mut ping = Ping::default();
        let mut host = Ping::default();
        let request = ping.request(at).unwrap();
        assert!(ping.request(at + Duration::from_secs(1)).is_none());
        let nonce = u64::from_le_bytes(request[1..].try_into().unwrap());
        ping.receive(&packet(1, nonce ^ 1), at);
        assert_eq!(ping.milliseconds(at), None);
        let pong = host.receive(&request, at).unwrap();
        ping.receive(&pong, at + Duration::from_millis(42));
        assert_eq!(ping.milliseconds(at + Duration::from_secs(1)), Some(42));
        assert_eq!(ping.milliseconds(at + Duration::from_secs(7)), None);
        assert!(host.receive(&[0; 10], at).is_none());
        assert!(ping.request(at + Duration::from_secs(2)).is_some());
        ping.receive(&pong, at + Duration::from_secs(3));
        assert_eq!(
            ping.milliseconds(at + Duration::from_secs(3)),
            Some(42),
            "Old echoes cannot replace the current sample"
        );
    }
}
