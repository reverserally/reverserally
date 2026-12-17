//! Separate-process discovery check, intentionally never joins a lobby.
use anyhow::{Result, ensure};
use reverserally_game::{eos, eos_sdk};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
#[derive(clap::Args)]
pub struct Args {
    #[arg(long)]
    sdk_library: PathBuf,
    #[arg(long)]
    config: PathBuf,
    #[arg(long, default_value = ".eos/discovery-cache")]
    cache: PathBuf,
    /// Assert whether the search contains this advertised track.
    #[arg(long)]
    expect_track: Option<String>,
    #[arg(long, requires = "expect_track")]
    absent: bool,
    /// Require a measured ping from a distinct EOS identity, without joining.
    #[arg(long, conflicts_with = "absent")]
    require_ping: bool,
}
pub fn run(args: Args) -> Result<serde_json::Value> {
    let browser = eos::discovery::Browser::open(eos::Options {
        public_lobby: false,
        discovery: None,
        diagnostics_root: ".eos".into(),
        library: args.sdk_library,
        config: Some(args.config),
        cache: args.cache,
        p2p_log: false,
        invitation: None,
        invite_out: None,
    })?;
    let started = Instant::now();
    loop {
        eos::tick_main_thread();
        let view = browser.view.lock().unwrap().clone();
        if view.complete && !view.probing {
            if let Some(error) = view.error {
                anyhow::bail!("{error}");
            }
            if let Some(track) = args.expect_track {
                let present = view.results.iter().any(|row| row.setup.track == track);
                ensure!(
                    present != args.absent,
                    "Unexpected search visibility for {track}"
                );
                if args.require_ping {
                    ensure!(
                        view.results.iter().any(|row| row.setup.track == track
                            && matches!(row.ping, eos::discovery_ping::Status::Measured(_))),
                        "No measured ping for {track}; use distinct devices or OS identities"
                    );
                }
            } else if args.require_ping {
                ensure!(
                    view.results
                        .iter()
                        .any(|row| matches!(row.ping, eos::discovery_ping::Status::Measured(_))),
                    "No measured host ping"
                );
            }
            let rows: Vec<_> = view.results.iter().map(|r| serde_json::json!({"name":r.name(),"track":r.setup.track,"rules":r.setup.rules,"members":r.members,"open_slots":r.open_slots(),"starting":r.setup.starting,"editing":r.setup.editing,"ping":r.ping.label(),"ping_ms":match r.ping {eos::discovery_ping::Status::Measured(ms)=>Some(ms), _=>None}})).collect();
            return Ok(
                serde_json::json!({"mode":"eos-public-discovery", "status":"passed", "results":rows}),
            );
        }
        ensure!(
            started.elapsed() < Duration::from_secs(65),
            "Discovery did not finish"
        );
        eos_sdk::wait_for_events();
    }
}
