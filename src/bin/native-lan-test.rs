//! Development-only real-socket pair harness. Both endpoints are the normal game.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_game::lan::impairment::Config;
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Parser)]
struct Args {
    #[arg(long)]
    game: PathBuf,
    #[arg(long)]
    car: PathBuf,
    #[arg(long, default_value_t = 0)]
    car_index: usize,
    #[arg(long)]
    track: PathBuf,
    #[arg(long)]
    palette: PathBuf,
    #[arg(long)]
    output: PathBuf,
    #[arg(long, default_value_t = 1000)]
    ticks: u64,
    #[arg(long,default_value_t=30,value_parser=clap::value_parser!(u16).range(10..=50))]
    hz: u16,
    #[arg(long,default_value="lan",value_parser=["lan","delay50","delay100","delay150","delay250","delay700","jitter10","jitter30","loss1","loss3","loss5","outage250","outage500","combined"])]
    preset: String,
    #[arg(long, default_value_t = 129)]
    seed: u64,
    /// Use endpoint route bots instead of the default known presses/releases.
    #[arg(long)]
    bots: bool,
    /// Enable the client's experimental full-world prediction.
    #[arg(long)]
    prediction: bool,
    /// Collect opt-in endpoint frame-thread stage timings.
    #[arg(long)]
    mp_profile: bool,
    /// Include expensive predicted-world diagnostic captures/hashes.
    #[arg(long)]
    mp_diagnostic_hashes: bool,
    /// Exercise authenticated private invitations (enables client prediction).
    #[arg(long)]
    private: bool,
    /// Host AI drivers after the two players, up to a full 24-car grid.
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=22))]
    ai: u8,
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
fn preset(name: &str, seed: u64) -> Config {
    let mut c = Config {
        seed,
        ..Config::default()
    };
    if let Some(delay) = name.strip_prefix("delay") {
        c.delay_ms = delay.parse::<u64>().unwrap() / 2;
    } else if let Some(jitter) = name.strip_prefix("jitter") {
        c.delay_ms = 50;
        c.jitter_ms = jitter.parse().unwrap();
    } else if let Some(loss) = name.strip_prefix("loss") {
        c.delay_ms = 50;
        c.loss_per_mille = loss.parse::<u64>().unwrap() * 10;
    } else if let Some(outage) = name.strip_prefix("outage") {
        c.delay_ms = 50;
        c.outage_at_ms = 4000;
        c.outage_ms = outage.parse().unwrap();
    } else if name == "combined" {
        c.delay_ms = 75;
        c.jitter_ms = 20;
        c.loss_per_mille = 30;
    }
    c
}
fn trace(path: &Path) -> Result<Vec<Value>> {
    fs::read_to_string(path)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}
fn validate_snapshot_window(host: &[Value]) -> Result<()> {
    ensure!(
        host.iter()
            .filter(|p| p["event"] == "sent_snapshot")
            .all(|p| p["in_flight"]
                .as_u64()
                .is_some_and(|n| n <= reverserally_game::lan::replication::WINDOW as u64 + 1)),
        "Snapshot window exceeded"
    );
    Ok(())
}
fn run(args: &Args) -> Result<Value> {
    ensure!(
        args.ticks > 0 && args.ticks <= 360_000,
        "--ticks must be 1..360000"
    );
    let game = fs::canonicalize(&args.game)?;
    let output = std::path::absolute(&args.output)?;
    fs::create_dir_all(output.parent().context("Output needs a parent")?)?;
    fs::create_dir(&output).context("Choose a new output directory")?;
    let settings = reverserally_game::settings::GameSettings {
        log_to_file: false,
        ..reverserally_game::settings::defaults()?
    };
    fs::write(
        output.join("settings.json"),
        serde_json::to_vec_pretty(&settings)?,
    )?;
    // GR1 `.trk` or GR2 `.track`.
    let track = format!(
        "track.{}",
        args.track
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("trk")
    );
    for (source, name) in [
        (&args.car, "car.car"),
        (&args.track, track.as_str()),
        (&args.palette, "palette.pal"),
    ] {
        fs::copy(source, output.join(name))?;
    }
    if args.ai > 0 {
        let player = json!({"car":"car.car","car_index":args.car_index,"controller":"human"});
        let ai = json!({"car":"car.car","car_index":args.car_index,"controller":"ai","skill":80});
        let roster: Vec<_> = [player.clone(), player]
            .into_iter()
            .chain(std::iter::repeat_n(ai, args.ai.into()))
            .collect();
        fs::write(output.join("roster.json"), serde_json::to_vec(&roster)?)?;
    }
    let config = preset(&args.preset, args.seed);
    fs::write(
        output.join("impairment.json"),
        serde_json::to_vec_pretty(&config)?,
    )?;
    let controls: Vec<_> = (0..args.ticks)
        .map(|i| {
            [
                u8::from(i % 200 < 100),
                0,
                u8::from((20..60).contains(&(i % 200))),
                u8::from((120..150).contains(&(i % 200))),
            ]
        })
        .collect();
    fs::write(output.join("inputs.json"), serde_json::to_vec(&controls)?)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?.to_string();
    drop(listener);
    let command = |role: &str| -> Result<Command> {
        let mut c = Command::new(&game);
        c.current_dir(&output)
            .args(["--settings", "settings.json", "--mode", "headless"]);
        if role == "host" && args.ai > 0 {
            c.args(["--roster", "roster.json"]);
        } else {
            c.args(["--car", "car.car", "--car-index"])
                .arg(args.car_index.to_string());
        }
        c.args([
            "--track",
            track.as_str(),
            "--palette",
            "palette.pal",
            "--data-dir",
            role,
            "--lan-hz",
        ])
        .arg(args.hz.to_string())
        .args(["--lan-impairment", "impairment.json", "--mp-report"])
        .arg(format!("{role}-report"))
        .stdout(Stdio::from(fs::File::create(
            output.join(format!("{role}.stdout")),
        )?))
        .stderr(Stdio::from(fs::File::create(
            output.join(format!("{role}.stderr")),
        )?));
        if args.bots {
            c.arg("--lan-bot");
        } else {
            c.args(["--lan-script", "inputs.json"]);
        }
        if role == "client" && args.prediction {
            c.arg("--lan-predict");
        }
        if args.mp_profile {
            c.arg("--mp-profile");
        }
        if args.mp_diagnostic_hashes {
            c.arg("--mp-diagnostic-hashes");
        }
        if role == "host" && args.private {
            c.args([
                "--lan-private",
                "--lan-advertise",
                &address,
                "--lan-invite-out",
                "invitation.txt",
            ]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        Ok(c)
    };
    let mut host = Process(
        command("host")?
            .args(["--lan-host", &address, "--out", "authoritative", "--ticks"])
            .arg(args.ticks.to_string())
            .spawn()?,
    );
    let start = Instant::now();
    while if args.private {
        !fs::read_to_string(output.join("invitation.txt")).is_ok_and(|s| {
            s.parse::<reverserally_game::lan::private::Endpoint>()
                .is_ok()
        })
    } else {
        !fs::read_to_string(output.join("host.stderr"))
            .is_ok_and(|log| log.lines().any(|line| line.starts_with("Hosting ")))
    } {
        ensure!(
            host.0.try_wait()?.is_none() && start.elapsed() < Duration::from_secs(30),
            "Host did not listen; inspect host.stderr"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let join = if args.private {
        fs::read_to_string(output.join("invitation.txt"))?
    } else {
        address.clone()
    };
    let mut client = Process(command("client")?.args(["--lan-join", &join]).spawn()?);
    let deadline = Duration::from_secs(60 + args.ticks / 50);
    loop {
        if host.0.try_wait()?.is_some() && client.0.try_wait()?.is_some() {
            break;
        }
        ensure!(
            start.elapsed() < deadline,
            "Pair run timed out; traces retained"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    ensure!(host.0.wait()?.success(), "Host failed; inspect host.stderr");
    ensure!(
        client.0.wait()?.success(),
        "Client failed; inspect client.stderr"
    );
    let host = trace(&output.join("host-report/trace.jsonl"))?;
    let client = trace(&output.join("client-report/trace.jsonl"))?;
    validate_snapshot_window(&host)?;
    for role in ["host", "client"] {
        let report: Value = serde_json::from_slice(&fs::read(
            output.join(format!("{role}-report/report.json")),
        )?)?;
        ensure!(
            report["results_acknowledged"] == true && report["error"].is_null(),
            "{role} results were not acknowledged cleanly"
        );
    }
    if args.preset == "delay700" {
        ensure!(
            host.iter().any(|p| {
                p["event"] == "input"
                    && p["accepted"] == true
                    && p["host_tick"]
                        .as_u64()
                        .unwrap_or(0)
                        .saturating_sub(p["message"]["observed_tick"].as_u64().unwrap_or(0))
                        > 50
                    && p["message"]["keys"]
                        .as_array()
                        .is_some_and(|keys| keys.iter().any(|k| k == 1))
            }),
            "No fresh driving input accepted with a view older than 50 ticks"
        );
        ensure!(
            host.iter()
                .any(|p| p["event"] == "sent_snapshot" && !p["baseline"].is_null()),
            "Delayed acknowledgements never established a delta baseline"
        );
    }
    let sent: std::collections::BTreeMap<_, _> = host
        .iter()
        .filter(|p| p["event"] == "sent_snapshot")
        .map(|p| (p["sequence"].as_u64().unwrap(), p))
        .collect();
    let mut tick = 0;
    let mut received = 0;
    for packet in client.iter().filter(|p| p["event"] == "snapshot") {
        let sequence = packet["sequence"].as_u64().context("Missing sequence")?;
        let source = sent
            .get(&sequence)
            .context("Client received unsent state")?;
        ensure!(
            source["sha256"] == packet["sha256"] && source["tick"] == packet["tick"],
            "Snapshot {sequence} differs at tick {}",
            packet["tick"]
        );
        let current = packet["tick"].as_u64().context("Missing tick")?;
        ensure!(current >= tick, "Snapshot tick regressed at {sequence}");
        tick = current;
        received += 1;
    }
    ensure!(received > 0, "No snapshots received");
    if args.prediction || args.private {
        ensure!(client.iter().any(|p| p["event"] == "reconcile" && p["replayed"].as_u64().is_some_and(|n| n > 0)), "No pending inputs were replayed");
    }
    let host_result = host
        .iter()
        .rev()
        .find(|p| p["event"] == "results")
        .context("Host results missing")?;
    let client_result = client
        .iter()
        .rev()
        .find(|p| p["event"] == "results")
        .context("Client results missing")?;
    ensure!(
        host_result["race"] == client_result["race"],
        "Final authoritative race state differs"
    );
    let verification = Command::new(game)
        .current_dir(&output)
        .args(["--replay", "authoritative"])
        .output()?;
    fs::write(output.join("verification.stdout"), &verification.stdout)?;
    fs::write(output.join("verification.stderr"), &verification.stderr)?;
    ensure!(
        verification.status.success(),
        "Applied-input replay verification failed"
    );
    ensure!(
        !args.private || !output.join("invitation.txt").exists(),
        "Admitted invitation was not removed"
    );
    Ok(
        json!({"passed":true,"source_tick":tick,"received_snapshots":received,"preset":args.preset,"outbound_config":config,"hz":args.hz,"host_target":std::env::consts::ARCH,"os":std::env::consts::OS,"transport_test":"Two local TCP processes with application-message impairment; not physical LAN or TCP segment loss","checks":["exact full world/race snapshot hashes","monotonic authoritative ticks","matching terminal race state","native applied-input replay and complete final world"],"manual_acceptance":"not assessed"}),
    )
}
fn main() {
    let args = Args::parse();
    let existed = args.output.exists();
    match run(&args) {
        Ok(report) => {
            let _ = fs::write(
                args.output.join("pair.json"),
                serde_json::to_vec_pretty(&report).unwrap(),
            );
            println!("LAN pair passed. Evidence: {}", args.output.display());
        }
        Err(error) => {
            eprintln!("LAN pair failed: {error:#}");
            if !existed && args.output.is_dir() {
                let _ = fs::write(
                    args.output.join("failure.json"),
                    serde_json::to_vec_pretty(
                        &json!({"passed":false,"error":format!("{error:#}")}),
                    )
                    .unwrap(),
                );
            }
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The validator accepts every window a real sender permits, the regular
    /// window and one recovery image, and nothing past it.
    #[test]
    fn diagnostic_window_accepts_protocol_credit_and_rejects_overflow() {
        use reverserally_game::{
            assets::{car, track::Track},
            lan::{
                replication::{RECOVERY_MS, Sender, WINDOW},
                state::State,
            },
            physics::world::{IDS, Participant, Settings, World},
        };
        let track = Track::decode(include_bytes!("../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!("../../assets/cars/RR/ReverseRally.car"))
            .unwrap()
            .remove(0);
        let human = Participant {
            id: IDS[0].into(),
            car,
            skill: None,
        };
        let world =
            World::construct(&track, &[human], 1, Settings::default(), 0, Some(3), false).unwrap();
        let image = std::sync::Arc::new(
            State::new(&world)
                .unwrap()
                .capture(&world, &(), None)
                .unwrap(),
        );
        let mut sender = Sender::default();
        sender.admit(image.clone());
        let mut events = Vec::new();
        for sequence in 1..=WINDOW + 1 {
            let now = if sequence > WINDOW { RECOVERY_MS } else { 0 };
            sender.sent(sequence as u64, image.clone(), now).unwrap();
            events.push(json!({"event":"sent_snapshot", "in_flight":sender.in_flight()}));
        }
        assert!(!sender.ready(RECOVERY_MS).unwrap());
        validate_snapshot_window(&events).unwrap();
        assert!(
            validate_snapshot_window(&[json!({"event":"sent_snapshot", "in_flight":WINDOW + 2})])
                .is_err()
        );
        assert!(validate_snapshot_window(&[json!({"event":"sent_snapshot"})]).is_err());
    }
}
