//! Loopback-only, ordered, bidirectional delay for the manual four-car harness.
//! Delays whole framed TCP messages (including ACKs), never claims packet-loss emulation.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub description: String,
    pub source_sha256: String,
    /// [elapsed milliseconds, observed application round trip milliseconds].
    pub samples: Vec<[u64; 2]>,
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.samples.is_empty() && self.samples.len() <= 20_000,
            "Delay profile must contain 1..20000 samples"
        );
        ensure!(
            self.samples[0][0] == 0 && self.samples.windows(2).all(|w| w[0][0] < w[1][0]),
            "Delay sample times must increase from zero"
        );
        ensure!(
            self.samples
                .iter()
                .all(|s| s[0] <= 3_600_000 && s[1] <= 2000),
            "Delay profile exceeds one-hour / two-second bounds"
        );
        Ok(())
    }
    pub fn delay(&self, elapsed: u64, offset: u64, uplink: bool) -> u64 {
        let t = (elapsed + offset) % (self.samples.last().unwrap()[0] + 34);
        let index = self
            .samples
            .partition_point(|s| s[0] <= t)
            .saturating_sub(1);
        let round_trip = self.samples[index][1];
        // Explicit modelling assumption. Both halves retain their own ordered queue.
        if uplink {
            round_trip / 2
        } else {
            round_trip - round_trip / 2
        }
    }
}

pub struct Link {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<Result<()>>>,
}
impl Link {
    pub fn start(target: SocketAddr, profile: Profile, offset: u64) -> Result<Self> {
        ensure!(
            target.ip().is_loopback(),
            "Test link target must be loopback"
        );
        profile.validate()?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let halted = stop.clone();
        let worker = thread::spawn(move || {
            let client = loop {
                if halted.load(Ordering::Relaxed) {
                    return Ok(());
                }
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            let host = TcpStream::connect_timeout(&target, Duration::from_secs(3))?;
            for stream in [&client, &host] {
                stream.set_nonblocking(true)?;
                stream.set_nodelay(true)?;
            }
            let started = Instant::now();
            let mut up = Direction::default();
            let mut down = Direction::default();
            while !halted.load(Ordering::Relaxed) {
                let now = started.elapsed().as_millis() as u64;
                up.step(&client, &host, now, profile.delay(now, offset, true))?;
                down.step(&host, &client, now, profile.delay(now, offset, false))?;
                if up.done && down.done {
                    break;
                }
                thread::sleep(Duration::from_millis(1));
            }
            Ok(())
        });
        Ok(Self {
            address,
            stop,
            worker: Some(worker),
        })
    }
    pub fn check(&mut self) -> Result<()> {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            self.worker
                .take()
                .unwrap()
                .join()
                .map_err(|_| anyhow::anyhow!("Test link panicked"))??;
        }
        Ok(())
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[derive(Default)]
struct Direction {
    reading: Vec<u8>,
    queue: VecDeque<(u64, Vec<u8>)>,
    bytes: usize,
    offset: usize,
    eof: bool,
    done: bool,
}
impl Direction {
    fn step(
        &mut self,
        mut source: &TcpStream,
        mut target: &TcpStream,
        now: u64,
        delay: u64,
    ) -> Result<()> {
        if self.done {
            return Ok(());
        }
        if !self.eof && self.bytes + self.reading.len() < 64 * 1024 * 1024 && self.queue.len() < 256
        {
            let mut scratch = [0; 64 * 1024];
            match source.read(&mut scratch) {
                Ok(0) => self.eof = true,
                Ok(n) => self.reading.extend_from_slice(&scratch[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        while self.reading.len() >= 4 && self.queue.len() < 256 {
            let size = u32::from_le_bytes(self.reading[..4].try_into()?) as usize;
            ensure!(size <= 32 * 1024 * 1024, "Oversize test-link frame");
            if self.reading.len() < size + 4 {
                break;
            }
            let wire: Vec<_> = self.reading.drain(..size + 4).collect();
            let due = self
                .queue
                .back()
                .map_or(now + delay, |p| p.0.max(now + delay));
            self.bytes += wire.len();
            self.queue.push_back((due, wire));
        }
        if let Some((due, wire)) = self.queue.front() {
            ensure!(
                now.saturating_sub(*due) < 5000,
                "Test link destination stalled"
            );
            if *due <= now {
                match target.write(&wire[self.offset..]) {
                    Ok(0) => anyhow::bail!("Test link destination closed"),
                    Ok(n) => self.offset += n,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e.into()),
                }
                if self.offset == wire.len() {
                    self.bytes -= wire.len();
                    self.queue.pop_front();
                    self.offset = 0;
                }
            }
        }
        if self.eof && self.queue.is_empty() {
            ensure!(self.reading.is_empty(), "Truncated test-link frame");
            target
                .shutdown(Shutdown::Write)
                .context("Close delayed direction")?;
            self.done = true;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_link_preserves_all_frames_and_half_close_in_both_directions() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let profile = Profile {
            description: "test".into(),
            source_sha256: String::new(),
            samples: vec![[0, 80], [20, 20], [60, 100]],
        };
        let mut link = Link::start(listener.local_addr().unwrap(), profile, 0).unwrap();
        let mut client = TcpStream::connect(link.address).unwrap();
        let (mut host, _) = listener.accept().unwrap();
        for s in [&host, &client] {
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        }
        let data: Vec<_> = (0u32..100)
            .flat_map(|i| [4u32.to_le_bytes(), i.to_le_bytes()].concat())
            .collect();
        let start = Instant::now();
        client.write_all(&data).unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut received = Vec::new();
        host.read_to_end(&mut received).unwrap();
        assert!(start.elapsed() >= Duration::from_millis(30));
        assert_eq!(received, data);
        host.write_all(&data).unwrap();
        host.shutdown(Shutdown::Write).unwrap();
        received.clear();
        client.read_to_end(&mut received).unwrap();
        assert_eq!(received, data);
        link.check().unwrap();
    }
    #[test]
    fn delay_profiles_validate_order_bounds_and_repeat_with_offsets() {
        let mut p = Profile {
            description: String::new(),
            source_sha256: String::new(),
            samples: vec![[0, 61], [40, 100]],
        };
        p.validate().unwrap();
        assert_eq!(p.delay(0, 0, true), 30);
        assert_eq!(p.delay(0, 0, false), 31);
        assert_eq!(p.delay(0, 50, true), 50);
        assert_eq!(p.delay(74, 0, true), 30);
        p.samples[1][0] = 0;
        assert!(p.validate().is_err());
        p.samples.clear();
        assert!(p.validate().is_err());
    }
}
