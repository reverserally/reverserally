//! Launch the two-device gameplay test, or its fully local four-process rehearsal.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use reverserally_game::lan::test_link::{Link, Profile};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Parser)]
struct Args {
    /// Built game executable (defaults to the sibling of this harness).
    #[arg(long)]
    game: Option<PathBuf>,
    /// New directory containing copied assets, separate process data, logs and reports.
    #[arg(long)]
    output: PathBuf,
    /// Replace the Mac with a third local bot and run all four processes headless over TCP.
    #[arg(long)]
    self_test: bool,
    /// Use a private lobby and EOS for every guest; no TCP delay proxies.
    #[arg(long)]
    eos_lobby: bool,
    /// Isolate private EOS admission with only the Windows host and Mac guest.
    #[arg(long, requires = "eos_lobby", conflicts_with_all = ["self_test", "eos_bot_a_config", "eos_bot_b_config", "eos_mac_replacement_config"])]
    eos_no_bots: bool,
    /// Retain detailed SDK P2P logs for the host and EOS bot processes.
    #[arg(long)]
    eos_p2p_log: bool,
    /// EOS configs with distinct Developer Auth Tool identities for same-machine bots.
    #[arg(long, requires = "eos_lobby")]
    eos_bot_a_config: Option<PathBuf>,
    #[arg(long, requires = "eos_lobby")]
    eos_bot_b_config: Option<PathBuf>,
    /// Required for the third local EOS guest when combining --self-test and --eos-lobby.
    #[arg(long, requires = "eos_lobby")]
    eos_mac_replacement_config: Option<PathBuf>,
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=20))]
    laps: u32,
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=100))]
    fuel_use: u8,
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=100))]
    tyre_wear: u8,
    #[arg(long, default_value = "assets/cars/RR/ReverseRally.car")]
    car: PathBuf,
    #[arg(long, default_value_t = 0)]
    car_index: usize,
    #[arg(long, default_value = "assets/tracks/RR/Aragon.track")]
    track: PathBuf,
    #[arg(long, default_value = "assets/palettes/RR/ReverseRally.pal")]
    palette: PathBuf,
    /// Trace-informed application delay profile. The Mac path is never additionally delayed.
    #[arg(long, default_value = "fixtures/network/hotspot-20261020.json")]
    profile: PathBuf,
    #[arg(long, default_value = ".eos/config.json")]
    eos_config: PathBuf,
    #[arg(long, default_value = ".eos/cache")]
    eos_cache: PathBuf,
    #[arg(long)]
    eos_sdk_library: Option<PathBuf>,
    #[arg(long, default_value_t = 900, value_parser = clap::value_parser!(u64).range(30..=3600))]
    timeout_seconds: u64,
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
fn run(args: Args) -> Result<()> {
    ensure!(
        !args.eos_lobby
            || args.eos_no_bots
            || (args.eos_bot_a_config.is_some() && args.eos_bot_b_config.is_some()),
        "Private four-car EOS mode needs both bot configs; use --eos-no-bots for host and Mac only"
    );
    ensure!(
        !args.eos_lobby || !args.self_test || args.eos_mac_replacement_config.is_some(),
        "An all-EOS self-test needs --eos-mac-replacement-config with a third distinct identity"
    );
    for path in [
        &args.eos_bot_a_config,
        &args.eos_bot_b_config,
        &args.eos_mac_replacement_config,
    ]
    .into_iter()
    .flatten()
    {
        ensure!(path.is_file(), "EOS bot configuration is missing");
    }
    let game = fs::canonicalize(args.game.unwrap_or(std::env::current_exe()?.with_file_name(
        if cfg!(windows) {
            "reverserally-game.exe"
        } else {
            "reverserally-game"
        },
    )))?;
    let output = std::path::absolute(&args.output)?;
    let profile_bytes = fs::read(&args.profile)?;
    let profile: Profile = serde_json::from_slice(&profile_bytes)?;
    profile.validate()?;
    fs::create_dir_all(output.parent().context("Output needs parent")?)?;
    fs::create_dir(&output).context("Choose a fresh output directory")?;
    for (source, name) in [
        (&args.car, "car.car"),
        (&args.track, "track.trk"),
        (&args.palette, "palette.pal"),
    ] {
        fs::copy(source, output.join(name))?;
    }
    fs::write(output.join("profile.json"), &profile_bytes)?;
    // The tracked seed names a plain release; this build's stamp lets --settings read it.
    let mut settings = reverserally_game::settings::default_value()?;
    settings["log_to_file"] = json!(false);
    settings["consumables"]["fuel_use"] = json!(args.fuel_use);
    settings["consumables"]["tyre_wear"] = json!(args.tyre_wear);
    fs::write(
        output.join("settings.json"),
        serde_json::to_vec_pretty(&settings)?,
    )?;
    let names = if args.eos_lobby && !args.eos_no_bots {
        ["Host autopilot", "Bot A", "Bot B", "Mac driver"]
    } else {
        ["Host autopilot", "Mac driver", "Bot A", "Bot B"]
    };
    let colors = ["FF6E1A", "37B5FF", "55DD77", "DD77FF"];
    let cars = if args.eos_no_bots { 2 } else { 4 };
    let roster: Vec<_> = (0..cars).map(|i| json!({"car":"car.car","car_index":args.car_index,"name":names[i],"controller":"human","primary_color":colors[i]})).collect();
    fs::write(
        output.join("roster.json"),
        serde_json::to_vec_pretty(&roster)?,
    )?;
    let reserve = TcpListener::bind("127.0.0.1:0")?;
    let address = reserve.local_addr()?;
    drop(reserve);
    let common = |role: &str| -> Result<Command> {
        let mut c = Command::new(&game);
        if args.eos_p2p_log && (role == "host" || args.eos_lobby) {
            c.arg("--eos-p2p-log");
        }
        if role != "host" {
            c.arg("--car")
                .arg(output.join("car.car"))
                .arg("--car-index")
                .arg(args.car_index.to_string());
        }
        c.args(["--no-menu", "--track"])
            .arg(output.join("track.trk"))
            .arg("--palette")
            .arg(output.join("palette.pal"))
            .arg("--data-dir")
            .arg(output.join(role))
            .arg("--settings")
            .arg(output.join("settings.json"))
            .arg("--mp-report")
            .arg(output.join(format!("{role}-report")))
            .arg("--lan-bot")
            .stdout(Stdio::from(fs::File::create(
                output.join(format!("{role}.stdout")),
            )?))
            .stderr(Stdio::from(fs::File::create(
                output.join(format!("{role}.stderr")),
            )?));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x08000000);
        }
        Ok(c)
    };
    let mut host_command = common("host")?;
    host_command
        .arg("--roster")
        .arg(output.join("roster.json"))
        .arg("--laps")
        .arg(args.laps.to_string())
        .arg("--record")
        .arg(output.join("race.rrr"));
    if args.self_test {
        host_command
            .arg("--ticks")
            .arg((args.timeout_seconds * 100).to_string());
    }
    let library = args
        .eos_sdk_library
        .clone()
        .unwrap_or(reverserally_game::eos::Options::library_default()?);
    if args.self_test && !args.eos_lobby {
        host_command
            .args(["--mode", "headless", "--lan-host"])
            .arg(address.to_string());
    } else {
        ensure!(
            library.is_file() && args.eos_config.is_file(),
            "EOS SDK/config missing; pass their paths explicitly"
        );
        host_command
            .arg("--screenshot")
            .arg(output.join("host.png"))
            .args(["--screenshot-tick", "300"])
            .arg("--eos-host")
            .arg("--eos-config")
            .arg(&args.eos_config)
            .arg("--eos-sdk-library")
            .arg(&library)
            .arg("--eos-cache")
            .arg(&args.eos_cache)
            .arg("--eos-invite-out")
            .arg(output.join("invitation.txt"));
        if args.eos_lobby {
            host_command.arg("--eos-lobby");
            if args.self_test {
                host_command.args(["--mode", "headless"]);
            }
        } else {
            host_command
                .arg("--eos-local-host")
                .arg(address.to_string());
        }
    }
    let mut processes = vec![("host", Process(host_command.spawn()?))];
    let started = Instant::now();
    loop {
        ensure!(
            processes[0].1.0.try_wait()?.is_none(),
            "Host exited; inspect {}",
            output.join("host.stderr").display()
        );
        let log = fs::read_to_string(output.join("host.stderr")).unwrap_or_default();
        if log.contains(if args.eos_lobby {
            "Private EOS lobby ready."
        } else if args.self_test {
            "Hosting "
        } else {
            "Local test clients listening on "
        }) {
            break;
        }
        ensure!(
            started.elapsed() < Duration::from_secs(60),
            "Host startup timed out; inspect host.stderr"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut links = Vec::new();
    // EOS reserves remote slot one. The rehearsal starts its Mac replacement first.
    if args.self_test && !args.eos_lobby {
        let mut c = common("mac-replacement")?;
        c.args(["--mode", "headless", "--lan-predict", "--lan-join"])
            .arg(address.to_string())
            .args(["--lan-bot-skill", "100"]);
        processes.push(("mac-replacement", Process(c.spawn()?)));
        wait_admission(
            &output,
            1,
            &mut processes,
            started + Duration::from_secs(args.timeout_seconds),
        )?;
    }
    for (i, role) in ["bot-a", "bot-b"]
        .into_iter()
        .take(if args.eos_no_bots { 0 } else { 2 })
        .enumerate()
    {
        let mut c = common(role)?;
        c.args([
            "--mode",
            "headless",
            "--lan-predict",
            "--lan-bot-skill",
            "100",
        ]);
        if args.eos_lobby {
            c.arg("--eos-join")
                .arg(fs::read_to_string(output.join("invitation.txt"))?)
                .arg("--eos-config")
                .arg(if i == 0 {
                    args.eos_bot_a_config.as_ref().unwrap()
                } else {
                    args.eos_bot_b_config.as_ref().unwrap()
                })
                .arg("--eos-sdk-library")
                .arg(&library)
                .arg("--eos-cache")
                .arg(output.join(format!("{role}-cache")));
        } else {
            let link = Link::start(address, profile.clone(), if i == 0 { 0 } else { 37_000 })?;
            c.arg("--lan-join").arg(link.address.to_string());
            links.push(link);
        }
        processes.push((role, Process(c.spawn()?)));
        // Ensure each bot has its assigned slot before starting the next process.
        wait_admission(
            &output,
            i + if args.eos_lobby { 1 } else { 2 },
            &mut processes,
            started + Duration::from_secs(args.timeout_seconds),
        )?;
    }
    if args.eos_lobby && args.self_test {
        let mut c = common("mac-replacement")?;
        c.args([
            "--mode",
            "headless",
            "--lan-predict",
            "--lan-bot-skill",
            "100",
            "--eos-join",
        ])
        .arg(fs::read_to_string(output.join("invitation.txt"))?)
        .arg("--eos-config")
        .arg(args.eos_mac_replacement_config.as_ref().unwrap())
        .arg("--eos-sdk-library")
        .arg(&library)
        .arg("--eos-cache")
        .arg(output.join("mac-replacement-cache"));
        processes.push(("mac-replacement", Process(c.spawn()?)));
        wait_admission(
            &output,
            3,
            &mut processes,
            started + Duration::from_secs(args.timeout_seconds),
        )?;
    }
    fs::write(
        output.join("run.json"),
        serde_json::to_vec_pretty(
            &json!({"schema":2,"mode":if args.eos_no_bots {"private-lobby-host-mac"} else if args.eos_lobby {"private-lobby-all-eos"} else if args.self_test {"four-local-tcp"} else {"one-eos-two-local-tcp"},"game":game,"laps":args.laps,"profile":if args.eos_lobby {Value::Null} else {json!(profile)},"offsets_ms":if args.eos_lobby {json!([])} else {json!([0,37000])},"processes":processes.iter().map(|(role,p)| json!({"role":role,"pid":p.0.id()})).collect::<Vec<_>>(),"consumables":settings["consumables"],"host_driver":"human controls from native AI adapter","bot_skill":100,"mac_path":"no added delay","eos_p2p_log":args.eos_p2p_log}),
        )?,
    )?;
    println!("{cars}-car test running. Reports: {}", output.display());
    if !args.self_test {
        println!(
            "Join on the Mac using the EOS invitation displayed by the host (also invitation.txt in the run directory)."
        );
    }
    let deadline = Duration::from_secs(args.timeout_seconds);
    loop {
        let mut finished = 0;
        for (role, process) in &mut processes {
            if let Some(status) = process.0.try_wait()? {
                ensure!(
                    status.success(),
                    "{role} failed; inspect {role}.stderr in {}",
                    output.display()
                );
                finished += 1;
            }
        }
        if finished == processes.len() {
            break;
        }
        for link in &mut links {
            link.check()?;
        }
        // A rendered host stays on its Results screen. Stop after all local guests finish.
        if !args.self_test
            && finished == processes.len() - 1
            && output.join("host-report/report.json").is_file()
        {
            break;
        }
        ensure!(
            started.elapsed() < deadline,
            "Test deadline reached; logs retained in {}",
            output.display()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let host: Value = serde_json::from_slice(&fs::read(output.join("host-report/report.json"))?)?;
    ensure!(
        host["error"].is_null() && host["results_acknowledged"] == true,
        "Host did not finish with all results acknowledged; inspect host report"
    );
    println!(
        "All {cars} drivers reached acknowledged results. Inspect the race classifications and Mac driving experience before accepting gameplay."
    );
    Ok(())
}
fn wait_admission(
    output: &std::path::Path,
    count: usize,
    processes: &mut [(&str, Process)],
    deadline: Instant,
) -> Result<()> {
    let role = processes.last().unwrap().0;
    let started = Instant::now();
    loop {
        for (name, p) in processes.iter_mut() {
            ensure!(
                p.0.try_wait()?.is_none(),
                "{name} exited during admission; inspect its stderr"
            );
        }
        // A client report directory is created before joining, so use its loaded marker.
        let log = fs::read_to_string(output.join(format!("{role}.stderr"))).unwrap_or_default();
        if log.contains("LAN assets verified") {
            return Ok(());
        }
        ensure!(
            started.elapsed() < Duration::from_secs(90) && Instant::now() < deadline,
            "Client {count} did not load; inspect {role}.stderr"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn main() {
    if let Err(error) = run(Args::parse()) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
