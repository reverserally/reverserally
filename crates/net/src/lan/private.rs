//! Private invitation capabilities and Noise encryption over the existing TCP transport.
use anyhow::{Context, Result, ensure};
use std::{
    fmt,
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const PROLOGUE: &[u8] = b"reverserally-private-v1";
pub const INVITE_LIFETIME_MS: u64 = 10 * 60 * 1000;
const CHUNK: usize = 60 * 1024;

#[derive(Clone)]
pub struct Secret([u8; 32]);
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[private invitation]")
    }
}
impl Secret {
    pub fn generate() -> Result<Self> {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes)
            .map_err(|_| anyhow::anyhow!("Cannot generate private invitation"))?;
        Ok(Self(bytes))
    }
}

#[derive(Clone, Debug)]
pub struct Endpoint {
    pub address: std::net::SocketAddr,
    pub secret: Option<Secret>,
}
impl Endpoint {
    pub fn invite(&self) -> Result<String> {
        let secret = self.secret.as_ref().context("Missing private invitation")?;
        Ok(format!(
            "rr1://{}#{}",
            self.address,
            crate::assets::hex(&secret.0)
        ))
    }
}
impl std::str::FromStr for Endpoint {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        let value = value.trim();
        ensure!(value.len() <= 160, "Invitation is too long");
        let (address, secret) = if let Some(invite) = value.strip_prefix("rr1://") {
            let (address, secret) = invite
                .split_once('#')
                .context("Paste the complete private invitation")?;
            ensure!(
                secret.len() == 64 && secret.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid private invitation"
            );
            (
                address,
                Some(Secret(
                    crate::reference::unhex(secret)?
                        .try_into()
                        .map_err(|_| anyhow::anyhow!("Invalid private invitation"))?,
                )),
            )
        } else {
            (value, None)
        };
        let address: std::net::SocketAddr = address.parse().map_err(|_| {
            anyhow::anyhow!("Enter an IP:port or paste a complete rr1:// invitation")
        })?;
        ensure!(
            !address.ip().is_unspecified() && !address.ip().is_multicast() && address.port() != 0,
            "Use the host's reachable IP and port, not a listening wildcard"
        );
        Ok(Self { address, secret })
    }
}

/// Shared cancellation and status between the loading screen and its worker.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    cancelled: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
}
impl Progress {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn check(&self) -> Result<()> {
        ensure!(!self.cancelled.load(Ordering::Relaxed), "Joining cancelled");
        Ok(())
    }
    pub fn set(&self, stage: u8) {
        self.stage.store(stage, Ordering::Relaxed);
    }
    pub fn label(&self) -> &'static str {
        match self.stage.load(Ordering::Relaxed) {
            0 => "Connecting to host…",
            1 => "Authenticating private invitation…",
            2 => "Checking game compatibility…",
            _ => "Checking track and car assets…",
        }
    }
}

pub fn handshake(
    mut stream: &TcpStream,
    secret: &Secret,
    initiator: bool,
    progress: &Progress,
) -> Result<snow::TransportState> {
    progress.check()?;
    stream.set_nonblocking(true)?;
    stream.set_nodelay(true)?;
    let builder = snow::Builder::new(PATTERN.parse()?)
        .psk(0, &secret.0)?
        .prologue(PROLOGUE)?;
    let mut state = if initiator {
        builder.build_initiator()?
    } else {
        builder.build_responder()?
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut scratch = [0; 256];
    for sending in [initiator, !initiator] {
        if sending {
            let length = state.write_message(&[], &mut scratch)?;
            transfer(
                &mut stream,
                &mut (length as u16).to_le_bytes(),
                true,
                deadline,
                progress,
            )?;
            transfer(
                &mut stream,
                &mut scratch[..length],
                true,
                deadline,
                progress,
            )?;
        } else {
            let mut header = [0; 2];
            transfer(&mut stream, &mut header, false, deadline, progress)?;
            let length = usize::from(u16::from_le_bytes(header));
            ensure!((16..=256).contains(&length), "Invalid private handshake");
            transfer(
                &mut stream,
                &mut scratch[..length],
                false,
                deadline,
                progress,
            )?;
            let mut payload = [0; 256];
            ensure!(
                state
                    .read_message(&scratch[..length], &mut payload)
                    .context(
                        "Private invitation was rejected; ask the host for a fresh invitation"
                    )?
                    == 0,
                "Unexpected private handshake payload"
            );
        }
    }
    Ok(state.into_transport_mode()?)
}
fn transfer(
    stream: &mut &TcpStream,
    bytes: &mut [u8],
    sending: bool,
    deadline: Instant,
    progress: &Progress,
) -> Result<()> {
    let mut offset = 0;
    while offset < bytes.len() {
        progress.check()?;
        ensure!(
            Instant::now() < deadline,
            "Private handshake timed out; check the invitation and host availability"
        );
        let result = if sending {
            stream.write(&bytes[offset..])
        } else {
            stream.read(&mut bytes[offset..])
        };
        match result {
            Ok(0) => anyhow::bail!("Host closed the private connection; check the invitation"),
            Ok(n) => offset += n,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub fn wire_limit(plain: usize) -> usize {
    plain + plain.div_ceil(CHUNK) * 19
}
/// Encrypt only when actually sending: impairment must never discard a used nonce.
pub fn seal(state: &mut snow::TransportState, plain: &[u8]) -> Result<Vec<u8>> {
    let mut wire = Vec::with_capacity(4 + wire_limit(plain.len()));
    wire.extend_from_slice(&[0; 4]);
    let mut scratch = vec![0; CHUNK + 17];
    let mut record = vec![0; CHUNK + 1];
    for (index, chunk) in plain.chunks(CHUNK).enumerate() {
        // Authenticate the boundary too: an attacker cannot split or combine frames.
        record[0] = u8::from((index + 1) * CHUNK >= plain.len());
        record[1..1 + chunk.len()].copy_from_slice(chunk);
        let n = state.write_message(&record[..1 + chunk.len()], &mut scratch)?;
        wire.extend_from_slice(&(n as u16).to_le_bytes());
        wire.extend_from_slice(&scratch[..n]);
    }
    let n = (wire.len() - 4) as u32;
    wire[..4].copy_from_slice(&n.to_le_bytes());
    Ok(wire)
}
pub fn open(state: &mut snow::TransportState, mut wire: &[u8], max: usize) -> Result<Vec<u8>> {
    ensure!(
        !wire.is_empty() && wire.len() <= wire_limit(max),
        "Private frame exceeds limit"
    );
    let mut plain = Vec::new();
    let mut scratch = vec![0; CHUNK + 1];
    while !wire.is_empty() {
        ensure!(wire.len() >= 2, "Truncated private record");
        let length = usize::from(u16::from_le_bytes(wire[..2].try_into()?));
        ensure!(
            (18..=CHUNK + 17).contains(&length) && wire.len() >= 2 + length,
            "Invalid private record length"
        );
        let n = state
            .read_message(&wire[2..2 + length], &mut scratch)
            .context("Private frame authentication failed")?;
        ensure!(
            n >= 2 && plain.len() + n - 1 <= max,
            "Private frame exceeds limit"
        );
        ensure!(
            scratch[0] == u8::from(wire.len() == 2 + length),
            "Invalid private frame boundary"
        );
        plain.extend_from_slice(&scratch[1..n]);
        wire = &wire[2 + length..];
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (snow::TransportState, snow::TransportState) {
        let secret = Secret::generate().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let host_secret = secret.clone();
        let host = std::thread::spawn(move || {
            handshake(&server, &host_secret, false, &Progress::default()).unwrap()
        });
        let client = handshake(&client, &secret, true, &Progress::default()).unwrap();
        (client, host.join().unwrap())
    }
    #[test]
    fn invitations_validate_ipv4_ipv6_and_redact_debug() {
        for address in ["127.0.0.1:12900", "[::1]:12900"] {
            let endpoint = Endpoint {
                address: address.parse().unwrap(),
                secret: Some(Secret::generate().unwrap()),
            };
            let invitation = endpoint.invite().unwrap();
            assert_eq!(
                invitation.parse::<Endpoint>().unwrap().invite().unwrap(),
                invitation
            );
            assert!(!format!("{endpoint:?}").contains(invitation.split('#').nth(1).unwrap()));
        }
        for invalid in [
            "rr1://127.0.0.1:1#abcd",
            "0.0.0.0:12900",
            "[::]:12900",
            "127.0.0.1:0",
            "224.0.0.1:1",
        ] {
            assert!(invalid.parse::<Endpoint>().is_err());
        }
    }
    #[test]
    fn encryption_authenticates_large_frames_boundaries_and_rejects_replay() {
        let data = vec![73; CHUNK * 2 + 5];
        let (mut sender, mut receiver) = pair();
        let wire = seal(&mut sender, &data).unwrap();
        assert_eq!(wire.len(), 4 + wire_limit(data.len()));
        assert_eq!(open(&mut receiver, &wire[4..], data.len()).unwrap(), data);
        assert!(open(&mut receiver, &wire[4..], data.len()).is_err());
        for manipulation in 0..4 {
            let (mut sender, mut receiver) = pair();
            let mut wire = seal(&mut sender, &data).unwrap();
            match manipulation {
                0 => wire[20] ^= 1,
                1 => wire.truncate(4 + 2 + CHUNK + 17),
                2 => {
                    let extra = seal(&mut sender, b"another frame").unwrap();
                    wire.extend_from_slice(&extra[4..]);
                }
                _ => {
                    wire[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
                }
            }
            assert!(open(&mut receiver, &wire[4..], data.len() + 100).is_err());
        }
        let (mut other, _) = pair();
        assert!(open(&mut other, &wire[4..], data.len()).is_err());
    }
    #[test]
    fn wrong_invitation_and_cancelled_handshake_are_rejected() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let host = std::thread::spawn(move || {
            handshake(
                &server,
                &Secret::generate().unwrap(),
                false,
                &Progress::default(),
            )
            .is_err()
        });
        assert!(
            handshake(
                &client,
                &Secret::generate().unwrap(),
                true,
                &Progress::default()
            )
            .is_err()
        );
        assert!(host.join().unwrap());
        let progress = Progress::default();
        progress.cancel();
        assert!(
            handshake(&client, &Secret::generate().unwrap(), true, &progress)
                .unwrap_err()
                .to_string()
                .contains("cancelled")
        );
    }
}
