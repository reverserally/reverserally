//! Bounded admission runs outside the rendering thread. Invalid guests do not consume the invitation.
use super::*;
use lan::private::{Endpoint, Progress, Secret};
use std::{
    io::Write,
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub(super) struct Hosting {
    pub invitation: String,
    secret: Secret,
    progress: Progress,
    pending: Option<Receiver<Result<(Connection, Packet)>>>,
    file: Option<PathBuf>,
    next_attempt: u64,
    pub notice: String,
}
impl Hosting {
    pub fn new(args: &Args) -> Result<Self> {
        let address = args
            .lan_advertise
            .context("A reachable advertised IP:port is required")?;
        ensure!(
            !address.ip().is_unspecified() && !address.ip().is_multicast() && address.port() != 0,
            "Advertise a reachable IP:port, not a listening wildcard"
        );
        let secret = Secret::generate()?;
        let invitation = Endpoint {
            address,
            secret: Some(secret.clone()),
        }
        .invite()?;
        if let Some(path) = &args.lan_invite_out {
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(path)
                .context("Invitation output must be a new file in an existing directory")?;
            file.write_all(invitation.as_bytes())?;
        }
        Ok(Self {
            invitation,
            secret,
            progress: Progress::default(),
            pending: None,
            file: args.lan_invite_out.clone(),
            next_attempt: 0,
            notice: String::new(),
        })
    }
    pub fn poll(
        &mut self,
        listener: &TcpListener,
        config: lan::impairment::Config,
        now: u64,
    ) -> Result<Option<(Connection, Packet)>> {
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(Ok(result)) => {
                    self.pending = None;
                    return Ok(Some(result));
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.notice = "Join attempt rejected; still waiting for your guest.".into();
                }
                Err(TryRecvError::Empty) => return Ok(None),
            }
        }
        if now < self.next_attempt {
            return Ok(None);
        }
        match listener.accept() {
            Ok((stream, _)) => {
                self.next_attempt = now + 1000;
                let secret = self.secret.clone();
                let progress = self.progress.clone();
                let (tx, rx) = mpsc::sync_channel(1);
                std::thread::Builder::new()
                    .name("private-admission".into())
                    .spawn(move || {
                        let result = (|| -> Result<_> {
                            let security =
                                lan::private::handshake(&stream, &secret, false, &progress)?;
                            let connection = Connection::secured(
                                stream,
                                config,
                                lan::transport::Peer::Client,
                                Some(security),
                            )?;
                            let deadline = Instant::now() + Duration::from_secs(3);
                            loop {
                                progress.check()?;
                                ensure!(Instant::now() < deadline, "Admission timed out");
                                if let Some(packet) = connection.receive()? {
                                    let Message::Hello {
                                        protocol,
                                        build: peer_build,
                                    } = &packet.message
                                    else {
                                        anyhow::bail!("Expected hello");
                                    };
                                    if let Err(error) = lan::admit(protocol, peer_build, &build()) {
                                        let _ = connection.send(Packet::new(Message::Bye {
                                            reason: error.to_string(),
                                        }));
                                        return Err(error);
                                    }
                                    return Ok((connection, packet));
                                }
                                std::thread::sleep(Duration::from_millis(5));
                            }
                        })();
                        let _ = tx.send(result);
                    })?;
                self.pending = Some(rx);
                self.notice = "Checking an incoming private connection…".into();
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        Ok(None)
    }
}
impl Drop for Hosting {
    fn drop(&mut self) {
        self.progress.cancel();
        if let Some(path) = &self.file
            && fs::read_to_string(path).is_ok_and(|contents| contents == self.invitation)
        {
            // Best-effort cleanup at shutdown; a stale invitation is harmless.
            let _ = fs::remove_file(path);
        }
    }
}

pub(super) fn connect(
    endpoint: &Endpoint,
    progress: &Progress,
    config: lan::impairment::Config,
) -> Result<Connection> {
    let started = Instant::now();
    let stream = loop {
        progress.check()?;
        match TcpStream::connect_timeout(&endpoint.address, Duration::from_millis(250)) {
            Ok(stream) => break stream,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) && started.elapsed() < Duration::from_secs(5) => {},
            Err(e) => return Err(e).context("Cannot reach host. Check the invitation, TCP port forwarding/firewall, and that the host is still waiting"),
        }
    };
    progress.check()?;
    let security = if let Some(secret) = &endpoint.secret {
        progress.set(1);
        Some(lan::private::handshake(&stream, secret, true, progress)?)
    } else {
        None
    };
    progress.set(2);
    Connection::secured(stream, config, lan::transport::Peer::Host, security)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn rejected_guest_does_not_consume_invitation_and_admission_cleans_up() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let file = std::env::temp_dir().join(format!(
            "rr-invitation-{}.txt",
            reverserally_engine::profiles::new_id()
        ));
        let mut args = Args::parse_from(["game"]);
        args.lan_advertise = Some(address);
        args.lan_invite_out = Some(file.clone());
        let mut hosting = Hosting::new(&args).unwrap();
        let invitation = hosting.invitation.clone();
        for valid in [false, true] {
            let endpoint = if valid {
                invitation.parse::<Endpoint>().unwrap()
            } else {
                Endpoint {
                    address,
                    secret: Some(Secret::generate().unwrap()),
                }
            };
            let client = std::thread::spawn(move || -> Result<Connection> {
                let connection = connect(&endpoint, &Progress::default(), Default::default())?;
                ensure!(
                    connection.send(Packet::new(Message::Hello {
                        protocol: lan::PROTOCOL.into(),
                        build: build()
                    }))?,
                    "Hello backpressure"
                );
                Ok(connection)
            });
            let started = Instant::now();
            let mut admitted = None;
            loop {
                if let Some(result) = hosting
                    .poll(
                        &listener,
                        Default::default(),
                        2000 + started.elapsed().as_millis() as u64,
                    )
                    .unwrap()
                {
                    admitted = Some(result);
                    break;
                }
                if !valid && hosting.notice.starts_with("Join attempt rejected") {
                    break;
                }
                assert!(started.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(admitted.is_some(), valid);
            let result = client.join().unwrap();
            assert_eq!(result.is_ok(), valid);
            if valid {
                drop(admitted);
            }
            assert!(file.is_file());
        }
        drop(hosting);
        assert!(!file.exists());
    }

    #[test]
    fn cancelling_a_join_does_not_wait_for_a_silent_host() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = Endpoint {
            address: listener.local_addr().unwrap(),
            secret: Some(Secret::generate().unwrap()),
        };
        let progress = Progress::default();
        let worker_progress = progress.clone();
        let worker = std::thread::spawn(move || {
            connect(&endpoint, &worker_progress, Default::default())
                .err()
                .unwrap()
                .to_string()
        });
        let (_silent, _) = listener.accept().unwrap();
        progress.cancel();
        assert!(worker.join().unwrap().contains("cancelled"));
    }
}
