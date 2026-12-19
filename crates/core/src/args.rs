pub use reverserally_engine::release::BUILD_VERSION;

use crate::{
    benchmark_setup, bridge, graphics, multiplayer, replay,
    simulation::{self, Simulation},
};
#[cfg(feature = "graphics")]
use crate::{race_request, track};
use anyhow::{Context, Result, ensure};
use clap::{Parser, ValueEnum};
use reverserally_engine::{paths, settings};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    Interactive,
    Scripted,
    Headless,
}

pub use settings::CameraMode;

#[derive(clap::ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryCategory {
    Gr1,
    Gr1Variants,
    Gr2,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GalleryLighting {
    Morning,
    #[default]
    Noon,
    Afternoon,
    Evening,
    Night,
}

impl GalleryLighting {
    pub const ALL: [Self; 5] = [
        Self::Morning,
        Self::Noon,
        Self::Afternoon,
        Self::Evening,
        Self::Night,
    ];

    pub fn sample(self) -> reverserally_engine::lighting::Sample {
        use reverserally_engine::lighting::{Lighting, StartTime};
        Lighting {
            start_time: match self {
                Self::Morning => StartTime::MORNING,
                Self::Noon => StartTime::NOON,
                Self::Afternoon => StartTime::AFTERNOON,
                Self::Evening => StartTime::EVENING,
                Self::Night => StartTime::NIGHT,
            },
            ..Default::default()
        }
        .sample(0, 0.)
    }
}

#[derive(Parser, Debug, Clone)]
// Clap would name the command after this crate. Release packaging and installed
// updaters require `--version` to print `reverserally-game <build>`.
#[command(
    name = "reverserally-game",
    version = BUILD_VERSION,
    about = "ReverseRally: a 100 Hz driving sandbox using the frozen GeneRally handling model",
    group(clap::ArgGroup::new("benchmark_launch").args(["benchmark", "benchmark_from"]).multiple(true)),
    group(clap::ArgGroup::new("car_source").args(["car", "benchmark_from"]).multiple(true)),
    group(clap::ArgGroup::new("track_source").args(["track", "benchmark_from"]).multiple(true))
)]
pub struct Args {
    /// Individually timed, staggered standing starts over the selected laps.
    #[arg(long, conflicts_with_all = ["hotlap", "minutes", "kilometers", "lan_host", "lan_join", "eos_host", "eos_join", "benchmark", "benchmark_from", "resume_checkpoint"])]
    pub rally_stage: bool,
    /// Seconds between rally releases.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=20))]
    pub rally_start_interval: Option<u16>,
    /// NativeActivity capability boundary, inherited by menu-launched sessions.
    #[arg(skip)]
    pub android_app: bool,
    /// Fixed touch-race experiment (also available for host correctness checks).
    #[cfg(feature = "android-spike")]
    #[arg(long, hide = true)]
    pub android_spike: bool,
    /// Immutable difficulty allocation shared by qualifying and its race.
    #[arg(skip)]
    pub ai_skill_assignment: Option<reverserally_engine::ai_skills::Assignment>,
    /// Roster index qualifying put on pole for this race, scored with its points.
    #[arg(skip)]
    pub pole_position: Option<usize>,
    /// Inspect GR1, GR1 variants and GR2 scenery with Marshal for scale.
    #[arg(long, conflicts_with_all = ["track", "watch", "replay", "scenario", "benchmark", "resume_checkpoint", "eos_host", "eos_join", "lan_host", "lan_join"])]
    pub object_gallery: bool,
    #[arg(long, value_enum, default_value = "gr2", requires = "object_gallery")]
    pub gallery_category: GalleryCategory,
    /// Object type in the selected category (defaults to GR1 wall, variant stand or GR2 container).
    #[arg(long, requires = "object_gallery")]
    pub gallery_object: Option<u8>,
    #[arg(long, default_value_t = 0, requires = "object_gallery")]
    pub gallery_style: u8,
    /// Open a second object beside the first, using synchronized views.
    #[arg(long, requires = "object_gallery")]
    pub gallery_compare_object: Option<u8>,
    /// Category for the second object (defaults to the first object's category).
    #[arg(long, value_enum, requires = "gallery_compare_object")]
    pub gallery_compare_category: Option<GalleryCategory>,
    #[arg(long, default_value_t = 0, requires = "gallery_compare_object")]
    pub gallery_compare_style: u8,
    /// Initially show visual envelopes and GR2 collision overlays.
    #[arg(long, requires = "object_gallery")]
    pub gallery_bounds: bool,
    /// Time of day shared by both gallery views.
    #[arg(long, value_enum, default_value = "noon", requires = "object_gallery")]
    pub gallery_lighting: GalleryLighting,
    /// Host a private two-player EOS race with direct connectivity and relay fallback.
    #[arg(long, conflicts_with_all = ["eos_join", "lan_host", "lan_join", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "hotlap", "save_checkpoint"])]
    pub eos_host: bool,
    /// Test-only loopback listener for local bot clients alongside the one EOS guest.
    #[arg(long, requires = "eos_host")]
    pub eos_local_host: Option<std::net::SocketAddr>,
    /// Development-only private EOS lobby with up to three remote drivers.
    #[arg(long, requires = "eos_host", conflicts_with = "eos_local_host")]
    pub eos_lobby: bool,
    /// Interactive host visibility is selected in the race lobby.
    #[arg(skip)]
    pub eos_public: bool,
    #[arg(skip)]
    pub eos_discovery: Option<reverserally_net::eos::discovery::Selection>,
    /// Join the host's rreos1:// EOS invitation.
    #[arg(long, conflicts_with_all = ["lan_host", "lan_join", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "hotlap", "save_checkpoint"])]
    pub eos_join: Option<reverserally_net::eos::Invitation>,
    /// Override the compiled EOS player config; source builds use checkout .eos/config.json.
    #[arg(long)]
    pub eos_config: Option<PathBuf>,
    /// Trusted EOS native library; defaults to the packaged or checkout library.
    #[arg(long)]
    pub eos_sdk_library: Option<PathBuf>,
    /// Writable EOS cache; defaults to eos/cache under the selected game data folder.
    #[arg(long)]
    pub eos_cache: Option<PathBuf>,
    /// Save detailed SDK P2P logs in the EOS attempt directory (may contain IPs/user IDs).
    #[arg(long)]
    pub eos_p2p_log: bool,
    #[arg(skip)]
    pub lobby_transfer: Option<std::sync::Arc<std::sync::Mutex<multiplayer::LobbyTransfer>>>,
    /// Write the EOS invitation to a new file, for --eos-host or a race lobby hosted from the
    /// menu; removed on peer selection, when the lobby closes or on exit.
    #[arg(long, conflicts_with_all = ["eos_join", "lan_host", "lan_join"])]
    pub eos_invite_out: Option<PathBuf>,
    /// Host a two-to-four-driver development LAN race on this IP:port (e.g. 0.0.0.0:12900).
    #[arg(long, conflicts_with_all = ["lan_join", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "hotlap", "save_checkpoint"])]
    pub lan_host: Option<std::net::SocketAddr>,
    /// Join by private rr1:// invitation or development LAN IP:port.
    #[arg(long, conflicts_with_all = ["watch", "replay", "resume_checkpoint", "scenario", "benchmark"])]
    pub lan_join: Option<reverserally_net::lan::private::Endpoint>,
    /// Require an authenticated invitation; advertise an address reachable by your guest.
    #[arg(long, requires_all = ["lan_host", "lan_advertise"])]
    pub lan_private: bool,
    #[arg(long, requires = "lan_private")]
    pub lan_advertise: Option<std::net::SocketAddr>,
    /// Write the temporary invitation to a new file, removed on admission/exit.
    #[arg(long, requires = "lan_private")]
    pub lan_invite_out: Option<PathBuf>,
    #[arg(skip)]
    pub join_progress: Option<reverserally_net::lan::private::Progress>,
    /// Experimental full-world client prediction (LAN join only).
    #[arg(long, requires = "lan_join")]
    pub lan_predict: bool,
    /// Host snapshot rate; physics remains at 100 Hz.
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u16).range(10..=50))]
    pub lan_hz: u16,
    /// JSON array of this endpoint's [throttle,brake,left,right] controls at 100 Hz.
    #[arg(long, conflicts_with = "lan_bot")]
    pub lan_script: Option<PathBuf>,
    /// Native AI supplies human key inputs for this development endpoint.
    #[arg(long)]
    pub lan_bot: bool,
    /// Test driver's native AI skill (human handling; no AI grip boost).
    #[arg(long, default_value_t = 100, requires = "lan_bot", value_parser = clap::value_parser!(u8).range(1..=100))]
    pub lan_bot_skill: u8,
    /// New directory for multiplayer connection diagnostics, race traces and summary.
    #[arg(long)]
    pub mp_report: Option<PathBuf>,
    /// Opt in to multiplayer frame/stage timing diagnostics (adds overhead).
    #[arg(long)]
    pub mp_profile: bool,
    /// Capture and hash predicted worlds for reconciliation diagnostics (expensive).
    #[arg(long)]
    pub mp_diagnostic_hashes: bool,
    /// JSON outbound message delay/jitter/loss/outage configuration (development).
    #[arg(long)]
    pub lan_impairment: Option<PathBuf>,
    /// Runtime data directory; overrides REVERSERALLY_DATA_DIR and Options → Files.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
    /// Unified game settings file; defaults to <data directory>/settings/settings.json.
    #[arg(long = "settings")]
    pub settings_file: Option<PathBuf>,
    #[arg(skip)]
    pub preferences: settings::GameSettings,
    #[arg(skip)]
    pub data_location_file: Option<PathBuf>,
    /// Startup data upgrades, printed once the log is open.
    #[arg(skip)]
    pub data_upgrades: Vec<String>,
    #[arg(skip)]
    pub asset_root: Option<PathBuf>,
    #[arg(skip)]
    pub additional_cars_dirs: Vec<PathBuf>,
    #[arg(skip)]
    pub additional_tracks_dirs: Vec<PathBuf>,
    #[arg(skip)]
    pub additional_sounds_dirs: Vec<PathBuf>,
    /// Validate replay observations or a completed native diagnostic run.
    #[arg(long)]
    pub replay: Option<PathBuf>,
    /// Regenerate AI for a complete diagnostic trace or log directory.
    #[arg(long, requires = "replay")]
    pub regenerate_ai: bool,
    /// Watch a recorded .rrr file without running physics or AI.
    #[arg(long, conflicts_with_all=["replay", "import_replay", "car", "track", "roster", "resume_checkpoint", "scenario"])]
    pub watch: Option<PathBuf>,
    /// Start replay drone flight at X,Y,Z,YAW,PITCH,FOV (world units; angles in degrees).
    #[arg(long, requires = "watch", conflicts_with = "resume_at", value_parser = parse_camera_pose, allow_hyphen_values = true, value_name = "X,Y,Z,YAW,PITCH,FOV")]
    pub replay_camera: Option<reverserally_engine::lap_database::cameras::Pose>,
    /// Resume a developer diagnostic trace at this tick (compatible simulations only).
    #[arg(long, requires = "watch")]
    pub resume_at: Option<u64>,
    /// Convert a verified native schema-5 directory to --record FILE.rrr.
    #[arg(long, requires="record", conflicts_with_all=["watch", "replay"])]
    pub import_replay: Option<PathBuf>,
    /// Explicit replay destination; overrides automatic saving. Never overwritten.
    #[arg(long, conflicts_with = "out")]
    pub record: Option<PathBuf>,
    /// Developer-only complete-world trace, tied to the simulation build.
    #[arg(long, requires = "record")]
    pub diagnostic_replay: bool,
    /// Compare two completed native runs, including their full final worlds.
    #[arg(long, num_args = 2, conflicts_with = "replay")]
    pub compare: Vec<PathBuf>,
    /// Internal bounded asset helper used by background previews.
    #[arg(long,hide=true,value_parser=["preview","records"],requires_all=["helper_request","helper_output"])]
    pub asset_helper: Option<String>,
    #[arg(long, hide = true)]
    pub helper_request: Option<PathBuf>,
    #[arg(long, hide = true)]
    pub helper_output: Option<PathBuf>,
    /// Open the car/track menu even when explicit asset paths are supplied.
    #[arg(long, conflicts_with = "no_menu")]
    pub menu: bool,
    /// Go straight to driving with the selected car and track.
    #[arg(long)]
    pub no_menu: bool,
    /// Directory containing car packs for the menu.
    #[arg(long, default_value_os_t = asset_directory("cars"))]
    pub cars_dir: PathBuf,
    /// Directory containing track folders for the menu.
    #[arg(long, default_value_os_t = asset_directory("tracks"))]
    pub tracks_dir: PathBuf,
    /// Select a supported GR1 .trk or GR2 .track file.
    #[arg(long)]
    pub track: Option<PathBuf>,
    /// Run a timed rendered race with 1 to 24 identical cars, then exit.
    #[arg(long, value_parser = parse_benchmark_cars, requires_all = ["track_source", "car_source"], conflicts_with_all = ["menu", "roster", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "ticks", "laps", "minutes", "kilometers", "hotlap", "screenshot", "list_cars", "out", "record", "save_checkpoint", "start_index"])]
    pub benchmark: Option<u8>,
    /// Restore a benchmark JSON's setup; explicit CLI options override it.
    #[arg(long, conflicts_with_all = ["menu", "roster", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "ticks", "laps", "minutes", "kilometers", "hotlap", "screenshot", "list_cars", "out", "record", "save_checkpoint", "start_index"])]
    pub benchmark_from: Option<PathBuf>,
    /// Measured wall-clock seconds after warm-up (benchmark only).
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u32).range(1..=600), requires = "benchmark_launch")]
    pub benchmark_seconds: u32,
    /// Warm-up seconds after the race countdown (benchmark only).
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=120), requires = "benchmark_launch")]
    pub benchmark_warmup: u32,
    /// AI skill shared by benchmark drivers.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u8).range(0..=200), requires = "benchmark_launch")]
    pub benchmark_skill: u8,
    /// Replace the first benchmark AI with one human receiving neutral inputs (CLI only).
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_missing_value = "true", default_value_t = false, requires = "benchmark_launch")]
    pub benchmark_human: bool,
    /// JSON report destination; defaults to <data directory>/benchmarks/<unique id>.json.
    #[arg(long, requires = "benchmark_launch")]
    pub benchmark_report: Option<PathBuf>,
    /// Record asynchronous GPU pass timings (Vulkan/DX12); adds profiling overhead.
    #[arg(long, requires = "benchmark_launch")]
    pub benchmark_gpu_timings: bool,
    /// Remove the frame cap for throughput measurement; target misses still use --render-fps.
    #[arg(
        long,
        requires = "benchmark_launch",
        conflicts_with = "benchmark_capped"
    )]
    pub benchmark_uncapped: bool,
    /// Restore frame pacing when rerunning an uncapped benchmark.
    #[arg(long, requires = "benchmark_launch")]
    pub benchmark_capped: bool,
    /// Drive the selected course in the opposite direction.
    #[arg(long)]
    pub reverse_track: bool,
    /// Hide generated track scenery.
    #[arg(long)]
    pub no_scenery: bool,
    /// Hide tree trunks, foliage and shadows; keep other scenery and collisions.
    #[arg(long)]
    pub no_trees: bool,
    /// Hide bushes and their shadows; keep other scenery and collisions.
    #[arg(long)]
    pub no_bushes: bool,
    /// Experimental race lighting: sun shafts, graded glow, or both (cinematic).
    #[arg(long, value_enum)]
    pub atmosphere: Option<graphics::Atmosphere>,
    /// Show generated scenery when rerunning a benchmark that hid it.
    #[arg(long, conflicts_with = "no_scenery")]
    pub scenery: bool,
    /// Zero-based track start; defaults to the first grid slot.
    #[arg(long, requires = "track")]
    pub start_index: Option<u32>,
    /// Camera mode; defaults to the authored track camera.
    #[arg(long, value_enum)]
    pub camera: Option<CameraMode>,
    /// Select a .car pack; physics uses the selected car's parameters.
    #[arg(long)]
    pub car: Option<PathBuf>,
    /// Ordered JSON roster of up to six cars (eight on GR2 tracks), or twenty-four with Extended starting grid enabled.
    #[arg(long, requires = "track", conflicts_with_all = ["menu", "car", "car_name", "car_index", "primary_color", "secondary_color", "helmet_color", "resume_checkpoint"])]
    pub roster: Option<PathBuf>,
    /// Select a unique name (case insensitive); defaults to Formula.
    #[arg(long, requires = "car_source", conflicts_with = "car_index")]
    pub car_name: Option<String>,
    /// Select a zero-based record index.
    #[arg(long, requires = "car_source")]
    pub car_index: Option<u32>,
    /// List the pack's records and exit without physics, graphics or run logs.
    #[arg(long, requires = "car")]
    pub list_cars: bool,
    /// RIFF PAL file; otherwise use local, then external palettes/RR/ReverseRally.pal.
    #[arg(long)]
    pub palette: Option<PathBuf>,
    /// Driver primary paint, in RRGGBB hexadecimal.
    #[arg(long, requires = "car_source", value_parser = parse_color)]
    pub primary_color: Option<[u8; 3]>,
    /// Driver secondary paint, in RRGGBB hexadecimal.
    #[arg(long, requires = "car_source", value_parser = parse_color)]
    pub secondary_color: Option<[u8; 3]>,
    /// Driver helmet paint, in RRGGBB hexadecimal; defaults to the secondary paint.
    #[arg(long, requires = "car_source", value_parser = parse_color)]
    pub helmet_color: Option<[u8; 3]>,
    #[arg(long, value_enum, default_value = "interactive")]
    pub mode: Mode,
    /// Deterministic grass/world seed; versioned initial material maps stay fixed.
    #[arg(long)]
    pub seed: Option<u32>,
    /// Resume an exact standalone physical checkpoint in a new log segment.
    #[arg(long, conflicts_with_all = ["menu", "car", "track", "scenario", "start_index", "seed"])]
    pub resume_checkpoint: Option<PathBuf>,
    /// Write an exact checkpoint after a headless run; never overwrite a file.
    #[arg(long)]
    pub save_checkpoint: Option<PathBuf>,
    #[arg(long)]
    pub scenario: Option<PathBuf>,
    #[arg(long)]
    pub ticks: Option<u64>,
    /// Race this many laps with the selected roster. Omit for unrestricted driving.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=999), conflicts_with_all = ["resume_checkpoint", "save_checkpoint"])]
    pub laps: Option<u32>,
    /// Unlimited driving with no consumables or car-to-car collisions.
    #[arg(long, conflicts_with_all = ["laps", "minutes", "kilometers", "resume_checkpoint"])]
    pub hotlap: bool,
    /// Hotlap with a flying start beside ghosted AI at skills around the
    /// player's estimated level, for the adaptive AI baseline.
    #[arg(long, requires = "hotlap")]
    pub calibration: bool,
    /// Untracked drive: no lap history, records, statistics or replay files.
    /// The editor's test drives use it; menu sessions do not inherit it.
    #[arg(long, requires_all = ["car", "track"], conflicts_with_all = ["record", "out", "benchmark", "eos_host", "lan_host", "eos_join", "lan_join"])]
    pub test_drive: bool,
    /// Open the track and car editor: a .car pack in Car mode, anything else in Track mode.
    #[arg(long, num_args = 0..=1, value_name = "FILE", conflicts_with_all = ["car", "track", "roster", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "benchmark_from", "eos_host", "eos_join", "lan_host", "lan_join", "object_gallery", "no_menu", "list_cars", "screenshot", "test_drive"])]
    pub editor: Option<Option<PathBuf>>,
    /// Race an add-on's race request file, then exit (docs/ADDONS.md).
    #[cfg(feature = "graphics")]
    #[arg(long, value_name = "FILE", conflicts_with_all = ["car", "track", "roster", "menu", "no_menu", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "benchmark_from", "eos_host", "eos_join", "lan_host", "lan_join", "editor", "object_gallery", "list_cars", "screenshot", "test_drive", "hotlap", "laps", "minutes", "kilometers", "rally_stage", "reverse_track", "seed", "record", "out", "catalog"])]
    pub race: Option<PathBuf>,
    /// Write the race request's outcome to this new file.
    #[cfg(feature = "graphics")]
    #[arg(long, value_name = "FILE", requires = "race")]
    pub result: Option<PathBuf>,
    #[cfg(feature = "graphics")]
    #[arg(skip)]
    pub race_request: Option<race_request::Request>,
    /// Export a batch of windowless PNGs for add-ons, then exit (docs/ADDONS.md).
    #[cfg(feature = "graphics")]
    #[arg(long, value_name = "FILE", conflicts_with_all = ["catalog", "print_data_dir", "race", "car", "track", "roster", "menu", "no_menu", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "benchmark_from", "eos_host", "eos_join", "lan_host", "lan_join", "editor", "object_gallery", "list_cars", "screenshot", "test_drive", "asset_helper", "capture_release_fixtures", "record", "out"])]
    pub previews: Option<PathBuf>,
    /// Write the installation's cars and tracks to this new JSON file for
    /// add-ons, then exit (docs/ADDONS.md).
    #[arg(long, value_name = "FILE", conflicts_with_all = ["car", "track", "roster", "menu", "no_menu", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "benchmark_from", "eos_host", "eos_join", "lan_host", "lan_join", "editor", "object_gallery", "list_cars", "screenshot", "test_drive"])]
    pub catalog: Option<PathBuf>,
    /// Print the data folder this launch would use, without reading or
    /// upgrading it, then exit.
    #[arg(long, conflicts_with_all = ["car", "track", "roster", "menu", "no_menu", "watch", "replay", "compare", "import_replay", "resume_checkpoint", "scenario", "benchmark", "benchmark_from", "eos_host", "eos_join", "lan_host", "lan_join", "editor", "object_gallery", "list_cars", "screenshot", "test_drive", "catalog", "settings_file"])]
    pub print_data_dir: bool,
    /// Capture this build's release fixtures into DIRECTORY, reading stored
    /// fixtures and assets from the working directory (`cargo xtask release`).
    #[arg(long, hide = true, value_name = "DIRECTORY", conflicts_with_all = ["track", "roster", "watch", "replay", "record", "editor", "menu"])]
    pub capture_release_fixtures: Option<PathBuf>,
    #[arg(skip)]
    pub qualifying: Option<reverserally_engine::settings::QualifyingLength>,
    /// Race for this many minutes, then two leader laps. Omit for unrestricted driving.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=999), conflicts_with_all = ["laps", "resume_checkpoint", "save_checkpoint"])]
    pub minutes: Option<u32>,
    /// Race whole laps until exceeding this distance in kilometers.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=999), conflicts_with_all = ["laps", "minutes", "resume_checkpoint", "save_checkpoint"])]
    pub kilometers: Option<u32>,
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Rendering cap, 10..360 FPS, or 0 for unlimited.
    #[arg(long, default_value_t = 0, value_parser = parse_render_fps)]
    pub render_fps: u32,
    /// Synchronize driving/replay presentation to the display; use --vsync=false to disable.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, default_missing_value = "true", default_value_t = true)]
    pub vsync: bool,
    /// Antialiasing: off, fxaa, msaa2, msaa4 or msaa8. MSAA requires GPU support.
    #[arg(long, value_enum, default_value = "off")]
    pub antialiasing: graphics::Antialiasing,
    /// Shadow-map resolution: 512, 1024, 2048 or 4096.
    #[arg(long, default_value_t = 2048, value_parser = parse_shadow_map_size)]
    pub shadow_map_size: u32,
    /// Anisotropic texture filtering: 1 (off), 2, 4, 8 or 16.
    #[arg(long, default_value_t = 4, value_parser = parse_anisotropy)]
    pub anisotropy: u16,
    /// Initial restored-window client size in logical pixels.
    #[arg(long, num_args = 2, value_names = ["WIDTH", "HEIGHT"], default_values = ["1280", "800"], value_parser = clap::value_parser!(u32).range(320..=7680))]
    pub window_size: Vec<u32>,
    /// GR1 terrain: Classic (default), Textured, Smooth or Nearest. GR2 uses Smooth.
    #[arg(long, value_enum, default_value = "classic")]
    pub terrain_filter: graphics::TerrainFilter,
    /// Reconstruct GR1 surface contours from prepared coverage. Ignored on native GR2 terrain.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, default_missing_value = "true", default_value_t = false)]
    pub terrain_reconstruction: bool,
    /// Fill the area beyond the track edge with matching land, trees and water.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, default_missing_value = "true", default_value_t = false)]
    pub outside_world: bool,
    /// Car body shading: classic flat faces (default), or smooth imported normals.
    #[arg(long, value_enum, default_value = "classic")]
    pub car_shading: graphics::CarShading,
    /// Use embedded HD car visuals. Applied when opening a race or replay.
    #[arg(long, action = clap::ArgAction::Set, default_value_t = false)]
    pub hd_cars: bool,
    /// Wheels for cars without their own choice: off uses the model's, sphere/cylinder are standard.
    #[arg(long, value_enum, default_value = "off")]
    pub default_wheel_style: graphics::WheelOverride,
    /// Use the original head sphere on cars without their own choice, even with an HD head.
    #[arg(long, action = clap::ArgAction::Set, default_value_t = false)]
    pub default_sd_head: bool,
    /// Draw HD car texture atlases on cars without their own choice; off uses flat face colours.
    #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
    pub hd_car_textures: bool,
    /// Draw standard tyres and heads as spheres; off draws GeneRally's flat circles.
    #[arg(long, action = clap::ArgAction::Set, default_value_t = false)]
    pub real_spheres: bool,
    /// GR1 and GR2 trees, bushes, hedges and wood: classic two-tone speckle, or simple flat colours.
    #[arg(long, value_enum, default_value = "classic")]
    pub foliage: graphics::Foliage,
    /// Scenery shadows: off, simple ground shade, or full real-time shadow maps.
    #[arg(long, value_enum, default_value = "full")]
    pub shadow_mode: graphics::ShadowMode,
    /// Car shadows: off, simple polygons from each car file, or full real-time shadow maps.
    #[arg(long, value_enum, default_value = "full")]
    pub car_shadow_mode: graphics::ShadowMode,
    /// Directory containing engine.wav, skid.wav, damage.wav, ding.wav and yeah.wav;
    /// otherwise use the local, external, then shipped RR sound pack.
    #[arg(long, default_value_os_t = asset_directory("sounds").join(reverserally_engine::assets::sounds::DEFAULT_PACK))]
    pub sounds_dir: PathBuf,
    /// Master sound volume (0 mutes); presentation only.
    #[arg(long, default_value_t = 70, value_parser = clap::value_parser!(u8).range(0..=100))]
    pub sound_volume: u8,
    /// Play sound in scripted, headless, benchmark and screenshot runs, which
    /// otherwise start muted without changing saved volume.
    #[arg(long)]
    pub unmute: bool,
    /// Drive the window from this JSON list of key, wait, check and screenshot
    /// steps; the window counts as focused until the game exits.
    #[arg(long, requires = "ui_report", conflicts_with_all = ["benchmark", "benchmark_from", "screenshot", "watch"])]
    pub ui_script: Option<PathBuf>,
    /// New directory for the UI script's step report and screenshots.
    #[arg(long, requires = "ui_script")]
    pub ui_report: Option<PathBuf>,
    /// Base vertical follow-camera span in world units; use 12 for close inspection.
    #[arg(long, default_value_t = 70, value_parser = clap::value_parser!(u32).range(6..=200))]
    pub view_height: u32,
    #[arg(skip = true)]
    pub match_track_camera: bool,
    /// Follow-camera angle above ground (15 = low, 90 = top-down).
    #[arg(long, default_value_t = 57, value_parser = clap::value_parser!(u32).range(15..=90))]
    pub camera_tilt: u32,
    /// Follow-camera horizontal rotation in degrees (0 = the default world orientation).
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..=359))]
    pub camera_rotation: u32,
    /// Smoothly frame upcoming track sections in chase views; toggle live with Z.
    #[arg(long)]
    pub dynamic_zoom: bool,
    /// Subtly pan the follow camera ahead with speed, using damped motion.
    #[arg(long)]
    pub dynamic_pan: bool,
    /// Disable dynamic pan even when enabled in the settings file.
    #[arg(long, conflicts_with = "dynamic_pan")]
    pub no_dynamic_pan: bool,
    /// Disable dynamic zoom even when enabled in the settings file.
    #[arg(long, conflicts_with = "dynamic_zoom")]
    pub no_dynamic_zoom: bool,
    #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u16).range(1..=1000))]
    pub batch_size: u16,
    /// Capture a rendered frame to this PNG during a scripted run or --watch.
    #[arg(long)]
    pub screenshot: Option<PathBuf>,
    /// Simulation ticks to capture, comma-separated, each at the final tick
    /// for shorter runs. Several ticks save STEM-TICK.png beside --screenshot.
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "100",
        requires = "screenshot"
    )]
    pub screenshot_tick: Vec<u64>,
}

pub fn parse_camera_pose(
    value: &str,
) -> std::result::Result<reverserally_engine::lap_database::cameras::Pose, String> {
    let values = value
        .split(',')
        .take(7)
        .map(|part| part.trim().parse::<f64>())
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| "Expected six numbers: X,Y,Z,YAW,PITCH,FOV".to_string())?;
    let [x, y, z, yaw, pitch, fov] = values.as_slice() else {
        return Err("Expected six numbers: X,Y,Z,YAW,PITCH,FOV".into());
    };
    let pose = reverserally_engine::lap_database::cameras::Pose {
        position: [*x as f32, *y as f32, *z as f32],
        yaw: yaw.to_radians() as f32,
        pitch: pitch.to_radians() as f32,
        fov: fov.to_radians() as f32,
    };
    pose.validate().map_err(|error| error.to_string())?;
    Ok(pose)
}

fn parse_graphics_choice(value: &str, choices: &[u32]) -> std::result::Result<u32, String> {
    let parsed = value
        .parse::<u32>()
        .map_err(|_| "Expected an integer".to_string())?;
    if choices.contains(&parsed) {
        Ok(parsed)
    } else {
        Err(format!("Choose one of {choices:?}"))
    }
}
fn parse_shadow_map_size(value: &str) -> std::result::Result<u32, String> {
    parse_graphics_choice(value, &[512, 1024, 2048, 4096])
}
fn parse_render_fps(value: &str) -> std::result::Result<u32, String> {
    let fps = value.parse::<u32>().map_err(|e| e.to_string())?;
    if fps == 0 || (10..=360).contains(&fps) {
        Ok(fps)
    } else {
        Err("Use 0 for unlimited or 10..360 FPS".into())
    }
}
pub fn parse_benchmark_cars(value: &str) -> std::result::Result<u8, String> {
    let count = value.parse::<u8>().map_err(|_| "Expected an integer")?;
    if (1..=24).contains(&count) {
        Ok(count)
    } else {
        Err("Benchmark requires 1 to 24 cars".into())
    }
}
fn parse_anisotropy(value: &str) -> std::result::Result<u16, String> {
    parse_graphics_choice(value, &[1, 2, 4, 8, 16]).map(|n| n as u16)
}

impl Args {
    pub fn is_android(&self) -> bool {
        self.android_app || self.is_android_spike()
    }

    pub fn is_android_spike(&self) -> bool {
        #[cfg(feature = "android-spike")]
        {
            self.android_spike
        }
        #[cfg(not(feature = "android-spike"))]
        {
            false
        }
    }
    pub fn multiplayer_host(&self) -> bool {
        self.eos_host || self.lan_host.is_some()
    }
    pub fn multiplayer_join(&self) -> bool {
        self.eos_join.is_some() || self.lan_join.is_some()
    }
    pub fn eos_options(&self, report: &std::path::Path) -> Result<reverserally_net::eos::Options> {
        ensure!(
            self.lan_impairment.is_none(),
            "EOS does not support the TCP impairment option"
        );
        let defaults = reverserally_net::eos::RuntimePaths::discover(&paths::data_directory(
            self.data_dir.as_deref(),
        )?)?;
        let selected = |explicit: &Option<PathBuf>, default: PathBuf| -> Result<PathBuf> {
            Ok(match explicit {
                Some(path) => std::path::absolute(path)?,
                None => default,
            })
        };
        Ok(reverserally_net::eos::Options {
            public_lobby: self.eos_public,
            discovery: self.eos_discovery.clone(),
            diagnostics_root: report.to_path_buf(),
            library: selected(&self.eos_sdk_library, defaults.library)?,
            config: self
                .eos_config
                .as_ref()
                .map(std::path::absolute)
                .transpose()?
                .or(defaults.config),
            cache: selected(&self.eos_cache, defaults.cache)?,
            p2p_log: self.eos_p2p_log,
            invitation: self.eos_join.clone(),
            invite_out: self.eos_invite_out.clone(),
        })
    }
    pub fn graphics_settings(&self) -> graphics::Settings {
        let mut graphics = graphics::Settings::from_options(
            self.terrain_filter,
            self.terrain_reconstruction,
            self.shadow_mode,
            self.antialiasing,
            self.shadow_map_size,
            self.anisotropy,
        );
        graphics.set_car_shadows(self.car_shadow_mode, self.shadow_map_size);
        graphics.headlights = self.preferences.graphics.headlights;
        graphics.brake_lights = self.preferences.graphics.brake_lights;
        graphics.car_shading = self.car_shading;
        graphics.hd_cars = self.hd_cars;
        graphics.default_wheel_style = self.default_wheel_style;
        graphics.default_sd_head = self.default_sd_head;
        graphics.hd_car_textures = self.hd_car_textures;
        graphics.real_spheres = self.real_spheres;
        graphics.foliage = self.foliage;
        graphics.trees = !self.no_trees;
        graphics.bushes = !self.no_bushes;
        graphics.outside_world = self.outside_world;
        graphics.skybox = self.preferences.graphics.skybox;
        graphics.boundary_wall = self.preferences.graphics.boundary_wall;
        graphics.looks = self.preferences.graphics.looks;
        if let Some(mode) = self.atmosphere {
            use reverserally_engine::settings::{Grade, VisualEffects};
            let glow = mode != graphics::Atmosphere::Rays;
            graphics.looks = VisualEffects {
                god_rays: mode != graphics::Atmosphere::Glow,
                bloom: glow,
                grade: if glow {
                    Grade::Cinematic
                } else {
                    Grade::Classic
                },
                vignette: glow,
                ..Default::default()
            };
        }
        graphics.scene_resolution = self.preferences.graphics.scene_resolution;
        graphics
    }
    pub fn settings_independent(&self) -> bool {
        #[cfg(feature = "graphics")]
        if self.previews.is_some() {
            return true;
        }
        self.print_data_dir
            || self.replay.is_some()
            || self.import_replay.is_some()
            || !self.compare.is_empty()
            || self.asset_helper.is_some()
            || self.list_cars
    }

    /// Scripted, headless, benchmark, screenshot and UI script launches run
    /// unattended. They keep console output and never open dialogs.
    #[cfg(not(target_os = "android"))]
    pub fn automated(&self) -> bool {
        #[cfg(feature = "graphics")]
        if self.previews.is_some() {
            return true;
        }
        self.mode != Mode::Interactive
            || self.catalog.is_some()
            || self.benchmark.is_some()
            || self.benchmark_from.is_some()
            || self.screenshot.is_some()
            || self.ui_script.is_some()
    }

    /// Each `--screenshot-tick` with its file, earliest first: the
    /// `--screenshot` path for one tick, else `STEM-TICK.EXT` beside it.
    pub fn screenshot_shots(&self) -> Vec<(u64, PathBuf)> {
        let Some(path) = &self.screenshot else {
            return Vec::new();
        };
        let mut ticks = self.screenshot_tick.clone();
        ticks.sort_unstable();
        ticks.dedup();
        if let [tick] = ticks[..] {
            return vec![(tick, path.clone())];
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        ticks
            .into_iter()
            .map(|tick| {
                let name = match path.extension() {
                    Some(extension) => format!("{stem}-{tick}.{}", extension.to_string_lossy()),
                    None => format!("{stem}-{tick}"),
                };
                (tick, path.with_file_name(name))
            })
            .collect()
    }

    /// Refuse repeated ticks and screenshot files that already exist, and
    /// create their folder.
    pub fn prepare_screenshots(&self) -> Result<()> {
        let shots = self.screenshot_shots();
        ensure!(
            shots.is_empty() || shots.len() == self.screenshot_tick.len(),
            "--screenshot-tick repeats a tick"
        );
        for (_, path) in &shots {
            ensure!(
                !path.exists(),
                "Screenshot path {} already exists",
                path.display()
            );
        }
        if let Some(parent) = self.screenshot.as_ref().and_then(|p| p.parent()) {
            fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    /// Unattended runs stay silent unless `--unmute` asks for sound.
    pub fn muted(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        return self.automated() && !self.unmute;
        #[cfg(target_os = "android")]
        false
    }

    /// The master volume this session plays at; saved settings keep `sound_volume`.
    #[cfg(feature = "graphics")]
    pub fn audible_volume(&self) -> u8 {
        if self.muted() { 0 } else { self.sound_volume }
    }

    #[cfg(not(target_os = "android"))]
    pub fn error_dialog(&self) -> bool {
        cfg!(feature = "graphics")
            && !self.settings_independent()
            && !self.automated()
            && !self.race_requested()
    }

    /// An add-on launched this race and reads its errors from the result file.
    pub fn race_requested(&self) -> bool {
        #[cfg(feature = "graphics")]
        return self.race.is_some();
        #[cfg(not(feature = "graphics"))]
        false
    }

    pub fn configured(mut self, matches: &clap::ArgMatches) -> Result<Self> {
        // Inspection/replay helpers must work independently of a user's config.
        if self.settings_independent() {
            return Ok(self);
        }
        let data = paths::data_directory(self.data_dir.as_deref())?;
        // Freeze the effective root for this process, including fresh menu sessions.
        self.data_dir = Some(data.clone());
        // Absent without a global folder, as for portable local data.
        self.data_location_file = paths::location_file().ok();
        let path = self
            .settings_file
            .clone()
            .unwrap_or_else(|| data.join("settings/settings.json"));
        // Upgrade older data, or refuse newer data, before anything reads it.
        self.data_upgrades =
            reverserally_engine::data_migration::run(&data, &path, &crate::VALIDATORS)?.lines();
        let explicit =
            |id: &str| matches.value_source(id) == Some(clap::parser::ValueSource::CommandLine);
        let setup = self
            .benchmark_from
            .as_deref()
            .map(benchmark_setup::Setup::read)
            .transpose()?;
        if let Some(setup) = &setup {
            setup.restore(&mut self, explicit);
        }
        let captured = setup.is_some() && !explicit("settings_file");
        let config = if captured {
            setup.as_ref().unwrap().settings.clone()
        } else {
            settings::load(&path, self.settings_file.is_none())?
        };
        let path = if captured {
            std::path::absolute(&path)?
        } else {
            path.canonicalize()?
        };
        let base = path
            .parent()
            .with_context(|| format!("Settings file {} has no folder", path.display()))?;
        if !explicit("window_size") {
            self.window_size = config.window.resolution.to_vec();
        }
        if !explicit("antialiasing") {
            self.antialiasing = config.graphics.antialiasing;
        }
        if !explicit("shadow_map_size") {
            self.shadow_map_size = config.graphics.shadow_map_size;
        }
        if !explicit("anisotropy") {
            self.anisotropy = config.graphics.anisotropy;
        }
        if !explicit("terrain_filter") {
            self.terrain_filter = config.graphics.terrain_filter;
        }
        if !explicit("terrain_reconstruction") {
            self.terrain_reconstruction = config.graphics.terrain_reconstruction;
        }
        if !explicit("outside_world") {
            self.outside_world = config.graphics.outside_world;
        }
        if !explicit("car_shading") {
            self.car_shading = config.graphics.car_shading;
        }
        if !explicit("hd_cars") {
            self.hd_cars = config.graphics.hd_cars;
        }
        if !explicit("default_wheel_style") {
            self.default_wheel_style = config.graphics.default_wheel_style;
        }
        if !explicit("default_sd_head") {
            self.default_sd_head = config.graphics.default_sd_head;
        }
        if !explicit("hd_car_textures") {
            self.hd_car_textures = config.graphics.hd_car_textures;
        }
        if !explicit("real_spheres") {
            self.real_spheres = config.graphics.real_spheres;
        }
        if !explicit("foliage") {
            self.foliage = config.graphics.foliage;
        }
        if !explicit("shadow_mode") {
            self.shadow_mode = config.graphics.shadow_mode;
        }
        if !explicit("car_shadow_mode") {
            self.car_shadow_mode = config.graphics.car_shadow_mode;
        }
        if !explicit("render_fps") {
            self.render_fps = config.graphics.render_fps;
        }
        if !explicit("vsync") {
            self.vsync = config.graphics.vsync;
        }
        if !explicit("sound_volume") {
            self.sound_volume = config.sound.volume;
        }
        if !explicit("camera") {
            self.camera = Some(config.camera.mode);
        }
        if !explicit("view_height") {
            self.view_height = config.camera.view_height;
        }
        self.match_track_camera = config.camera.match_track_camera
            && !explicit("camera_tilt")
            && !explicit("camera_rotation");
        if !explicit("camera_tilt") {
            self.camera_tilt = config.camera.tilt;
        }
        if !explicit("camera_rotation") {
            self.camera_rotation = config.camera.rotation;
        }
        if !explicit("dynamic_zoom") {
            self.dynamic_zoom = config.camera.dynamic_zoom;
        }
        if !explicit("dynamic_pan") {
            self.dynamic_pan = config.camera.dynamic_pan;
        }
        if self.no_dynamic_pan {
            self.dynamic_pan = false;
        }
        if self.no_dynamic_zoom {
            self.dynamic_zoom = false;
        }
        let local_assets = data.join("assets");
        let asset_root = std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                config
                    .assets
                    .root
                    .as_ref()
                    .map(|p| settings::relative(p, base))
            })
            .or(Some(paths::executable_directory()?.join("assets")))
            .filter(|root| root != &local_assets);
        if !explicit("cars_dir") {
            self.cars_dir = local_assets.join("cars");
        }
        self.additional_cars_dirs = std::iter::once(local_assets.join("cars"))
            .chain(asset_root.iter().map(|p| p.join("cars")))
            .filter(|p| p != &self.cars_dir)
            .collect();
        if !explicit("tracks_dir") {
            self.tracks_dir = local_assets.join("tracks");
        }
        self.additional_tracks_dirs = std::iter::once(local_assets.join("tracks"))
            .chain(asset_root.iter().map(|p| p.join("tracks")))
            .filter(|p| p != &self.tracks_dir)
            .collect();
        let shipped_assets = paths::executable_directory()?.join("assets");
        let mut automatic_sounds = Vec::new();
        for root in std::iter::once(&local_assets)
            .chain(asset_root.iter())
            .chain(std::iter::once(&shipped_assets))
        {
            let pack = root
                .join("sounds")
                .join(reverserally_engine::assets::sounds::DEFAULT_PACK);
            if !automatic_sounds.contains(&pack) {
                automatic_sounds.push(pack);
            }
        }
        if !explicit("sounds_dir") {
            self.sounds_dir = automatic_sounds[0].clone();
        }
        automatic_sounds.retain(|p| p != &self.sounds_dir);
        self.additional_sounds_dirs = automatic_sounds;
        if !explicit("sounds_dir")
            && let Some(pack) = config.sound.pack.as_deref()
        {
            self.sounds_dir = settings::relative(pack, base);
            self.additional_sounds_dirs.clear();
        }
        if !explicit("palette") && setup.is_none() && self.resume_checkpoint.is_none() {
            let roots: Vec<_> = std::iter::once(local_assets.join("palettes"))
                .chain(asset_root.iter().map(|p| p.join("palettes")))
                .collect();
            self.palette = reverserally_engine::assets::palettes::resolve(
                config.graphics.palette.as_deref(),
                &roots,
                base,
            );
        }
        if self.resume_checkpoint.is_none() {
            if !explicit("reverse_track") {
                self.reverse_track = config.game.reverse_track;
            }
            if !explicit("seed") {
                self.seed = Some(config.game.seed);
            }
            if self.car.is_some()
                && self.roster.is_none()
                && self.benchmark.is_none()
                && !explicit("start_index")
            {
                self.start_index = Some(config.game.start_index);
            }
        }
        self.preferences = config;
        if self.hotlap
            || self.multiplayer_host()
            || self.lan_join.is_some()
            || self.eos_join.is_some()
            || self.benchmark.is_some()
            || self.benchmark_from.is_some()
            || self.minutes.is_some()
            || self.kilometers.is_some()
        {
            self.preferences.game.rally.enabled = false;
        }
        if self.rally_stage {
            self.preferences.game.rally.enabled = true;
        }
        if let Some(interval) = self.rally_start_interval {
            self.preferences.game.rally.start_interval = f64::from(interval);
        }
        self.preferences.game.reverse_track = self.reverse_track;
        self.asset_root = asset_root.or(Some(local_assets));
        if let Some(setup) = &setup {
            if captured {
                self.asset_root = setup.asset_root.clone();
            }
            if !explicit("sounds_dir") {
                self.sounds_dir = setup.sound_directories[0].clone();
                self.additional_sounds_dirs = setup.sound_directories[1..].to_vec();
            }
        }
        if explicit("window_size") {
            self.preferences.window.resolution = [self.window_size[0], self.window_size[1]];
        }
        self.settings_file = if captured { None } else { Some(path) };
        #[cfg(feature = "graphics")]
        if let Some(race) = &self.race {
            ensure!(
                self.mode == Mode::Interactive,
                "--race races interactively; remove --mode"
            );
            if let Some(result) = &self.result {
                ensure!(
                    !result.exists(),
                    "Race result {} already exists",
                    result.display()
                );
                let result = std::path::absolute(result)?;
                ensure!(
                    result.parent().is_some_and(std::path::Path::is_dir),
                    "Race result folder for {} does not exist",
                    result.display()
                );
                self.result = Some(result);
            }
            self.race_request = Some(race_request::Request::read(race)?);
        }
        Ok(self)
    }

    #[cfg(feature = "graphics")]
    pub fn inherit_preferences(&mut self, from: &Self) {
        self.android_app = from.android_app;
        self.diagnostic_replay = from.diagnostic_replay;
        self.preferences = from.preferences.clone();
        self.reverse_track = from.preferences.game.reverse_track;
        self.settings_file = from.settings_file.clone();
        self.data_dir = from.data_dir.clone();
        self.data_location_file = from.data_location_file.clone();
        self.window_size = from.window_size.clone();
        self.antialiasing = from.antialiasing;
        self.shadow_map_size = from.shadow_map_size;
        self.anisotropy = from.anisotropy;
        self.terrain_filter = from.terrain_filter;
        self.terrain_reconstruction = from.terrain_reconstruction;
        self.outside_world = from.outside_world;
        self.car_shading = from.car_shading;
        self.hd_cars = from.hd_cars;
        self.default_wheel_style = from.default_wheel_style;
        self.default_sd_head = from.default_sd_head;
        self.hd_car_textures = from.hd_car_textures;
        self.real_spheres = from.real_spheres;
        self.foliage = from.foliage;
        self.shadow_mode = from.shadow_mode;
        self.car_shadow_mode = from.car_shadow_mode;
        self.render_fps = from.render_fps;
        self.vsync = from.vsync;
        self.no_scenery = from.no_scenery;
        self.no_trees = from.no_trees;
        self.no_bushes = from.no_bushes;
        self.atmosphere = from.atmosphere;
        self.sound_volume = from.sound_volume;
        self.sounds_dir = from.sounds_dir.clone();
        self.additional_sounds_dirs = from.additional_sounds_dirs.clone();
        self.additional_cars_dirs = from.additional_cars_dirs.clone();
        self.additional_tracks_dirs = from.additional_tracks_dirs.clone();
        self.camera = from.camera;
        self.camera_tilt = from.camera_tilt;
        self.camera_rotation = from.camera_rotation;
        self.view_height = from.view_height;
        self.match_track_camera = from.match_track_camera;
        self.dynamic_zoom = from.dynamic_zoom;
        self.dynamic_pan = from.dynamic_pan;
        self.palette = from.palette.clone();
        self.asset_root = from.asset_root.clone();
        self.seed = from.seed;
    }
    #[cfg(feature = "graphics")]
    pub fn palette_directories(&self) -> Result<Vec<PathBuf>> {
        if self.android_app {
            return Ok(vec![
                self.asset_root
                    .as_ref()
                    .context("Missing private asset root")?
                    .join("palettes"),
            ]);
        }
        let mut roots =
            vec![paths::data_directory(self.data_dir.as_deref())?.join("assets/palettes")];
        roots.extend(self.asset_root.iter().map(|r| r.join("palettes")));
        // Direct asset launches can infer an asset root just like Palette::load.
        for selected in self.car.iter().chain(self.track.iter()) {
            for parent in selected.ancestors().skip(1).take(6) {
                let root = parent.join("palettes");
                if root.is_dir() && !roots.contains(&root) {
                    roots.push(root);
                }
            }
        }
        let shipped = paths::executable_directory()?.join("assets/palettes");
        if !roots.contains(&shipped) {
            roots.push(shipped);
        }
        Ok(roots)
    }
    #[cfg(feature = "graphics")]
    pub fn preview_palette(&self) -> Option<PathBuf> {
        self.palette.clone().or_else(|| {
            self.asset_root
                .as_ref()
                .filter(|_| self.android_app)
                .map(|root| root.join("palettes/RR/ReverseRally.pal"))
        })
    }
    pub fn sound_directories(&self) -> Vec<PathBuf> {
        std::iter::once(self.sounds_dir.clone())
            .chain(self.additional_sounds_dirs.iter().cloned())
            .fold(Vec::new(), |mut directories, path| {
                if !directories.contains(&path) {
                    directories.push(path);
                }
                directories
            })
    }
    #[cfg(feature = "graphics")]
    pub fn sound_pack_roots(&self) -> Result<Vec<PathBuf>> {
        if self.android_app {
            return Ok(vec![
                self.asset_root
                    .as_ref()
                    .context("Missing private asset root")?
                    .join("sounds"),
            ]);
        }
        let mut roots =
            vec![paths::data_directory(self.data_dir.as_deref())?.join("assets/sounds")];
        roots.extend(self.asset_root.iter().map(|r| r.join("sounds")));
        for selected in self.car.iter().chain(self.track.iter()) {
            for parent in selected.ancestors().skip(1).take(6) {
                let root = parent.join("sounds");
                if root.is_dir() && !roots.contains(&root) {
                    roots.push(root);
                }
            }
        }
        let shipped = paths::executable_directory()?.join("assets/sounds");
        if !roots.contains(&shipped) {
            roots.push(shipped);
        }
        Ok(roots)
    }
    #[cfg(feature = "graphics")]
    pub fn select_sound_pack(
        &mut self,
        selected: Option<&std::path::Path>,
        base: &std::path::Path,
    ) {
        if let Some(pack) = selected {
            self.sounds_dir = settings::relative(pack, base);
            self.additional_sounds_dirs.clear();
        } else {
            let roots = self.sound_pack_roots().unwrap_or_else(|error| {
                eprintln!("Cannot find sound pack folders: {error:#}");
                Vec::new()
            });
            let mut directories = roots
                .into_iter()
                .map(|root| root.join(reverserally_engine::assets::sounds::DEFAULT_PACK));
            if let Some(first) = directories.next() {
                self.sounds_dir = first;
                self.additional_sounds_dirs = directories.collect();
            }
        }
    }
    #[cfg(feature = "graphics")]
    pub fn opens_menu(&self) -> bool {
        if self.editor.is_some() {
            return self.mode == Mode::Interactive;
        }
        self.mode == Mode::Interactive
            && (!self.multiplayer_join()
                || (self.menu && self.eos_join.as_ref().is_some_and(|i| i.lobby.is_some())))
            && !self.no_menu
            && self.watch.is_none()
            && !self.list_cars
            && self.scenario.is_none()
            && self.resume_checkpoint.is_none()
            && self.screenshot.is_none()
            && (self.menu || (self.car.is_none() && self.track.is_none() && self.ticks.is_none()))
    }

    pub fn camera_mode(&self) -> CameraMode {
        self.camera.unwrap_or(CameraMode::Track)
    }
}

pub fn asset_directory(name: &str) -> PathBuf {
    std::env::var_os("REVERSERALLY_EXTERNAL_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets"))
        .join(name)
}

fn parse_color(value: &str) -> std::result::Result<[u8; 3], String> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected RRGGBB, for example FF6E1A".into());
    }
    Ok(std::array::from_fn(|i| {
        u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).unwrap()
    }))
}

pub fn absolute(path: Option<PathBuf>) -> Result<Option<PathBuf>> {
    path.map(|p| {
        p.canonicalize()
            .with_context(|| format!("Cannot read {}", p.display()))
    })
    .transpose()
}

/// Prepare the native session and CPU render assets without accessing the Bevy world or GPU.
#[cfg(feature = "graphics")]
pub fn prepare_session(args: Args) -> Result<(Simulation, Args, Option<track::Asset>)> {
    ensure!(
        args.mode != Mode::Headless,
        "Cannot load a headless session into a window"
    );
    ensure!(
        !args.opens_menu() || args.watch.is_some(),
        "Expected a driving session"
    );
    let mut prepared = None;
    run_session_with(args, |mut sim, args| {
        if args.screenshot.is_none() {
            sim.prepare_replay_seeks();
        }
        let track = crate::track::prepare_track(&mut sim, args)?;
        let mut args = args.clone();
        // The session may have chosen an adaptive baseline. Repeats and the
        // owning season must reuse that capture, not look it up again.
        args.ai_skill_assignment = Some(sim.log.launch.metadata.ai_skill_assignment.clone());
        prepared = Some((sim, args, track));
        Ok(())
    })?;
    prepared.context("No driving session was prepared")
}

/// Native launch inputs shared by driving and season admission.
pub fn session_options(args: &Args, data_directory: &std::path::Path) -> serde_json::Value {
    let options = json!({"seed":args.seed, "resume_checkpoint":args.resume_checkpoint,
        "settings_file":args.settings_file,
        "asset_root":args.asset_root,
        "roster":args.roster, "ai_skill_assignment":args.ai_skill_assignment,
        "scenario":args.scenario, "laps":args.laps, "hotlap":args.hotlap, "calibration":args.calibration, "qualifying":args.qualifying, "minutes":args.minutes,"kilometers":args.kilometers,
        "car":args.car, "car_name":args.car_name, "car_index":args.car_index, "palette":args.palette,
        "primary_color":args.primary_color, "secondary_color":args.secondary_color, "helmet_color":args.helmet_color,
        "track":args.track, "reverse_track":args.reverse_track, "start_index":args.start_index,
        "no_scenery":args.no_scenery,
        "benchmark_cars":args.benchmark,"benchmark_skill":args.benchmark_skill});
    let mut options = options;
    if args.resume_checkpoint.is_none() {
        // Only live driving pays for the load-time AI response probe.
        options["ai_probe"] = json!(args.mode == Mode::Interactive);
        options["force_object_style"] = json!(args.preferences.game.force_object_style);
        options["gr2_ai_planning"] = json!(args.preferences.game.gr2_ai_planning);
        options["slipstream"] = json!(args.preferences.game.slipstream);
        options["qualifying_contact_penalty"] =
            json!(args.preferences.game.qualifying.contact_penalty);
        options["missed_checkpoints"] = json!(args.preferences.game.missed_checkpoints);
        options["blue_flags"] = json!(args.preferences.game.blue_flags);
        options["extended_grid_wave_time"] = json!(args.preferences.game.extended_grid_wave_time);
        options["rolling_start"] = json!(args.preferences.game.rolling_start);
        let mut rally = args.preferences.game.rally;
        rally.enabled |= args.rally_stage;
        if let Some(interval) = args.rally_start_interval {
            rally.start_interval = f64::from(interval);
        }
        options["rally"] = json!(rally);
    }
    if args.is_android() {
        options["scenery_cache"] = json!(data_directory.join("cache/scenery"));
    }
    options
}

pub fn run_session_with(
    mut args: Args,
    present: impl FnOnce(Simulation, &Args) -> Result<()>,
) -> Result<()> {
    if args.android_app {
        ensure!(
            !args.multiplayer_join()
                && !args.multiplayer_host()
                && args.replay.is_none()
                && args.import_replay.is_none()
                && args.resume_checkpoint.is_none()
                && args.save_checkpoint.is_none()
                && args.scenario.is_none()
                && args.compare.is_empty()
                && args.asset_helper.is_none()
                && args.record.is_none()
                && args.out.is_none(),
            "Android supports offline sessions only"
        );
    }
    // The menu hands the option to the race lobby it hosts, never to a race.
    ensure!(
        args.eos_invite_out.is_none() || args.eos_host,
        "--eos-invite-out needs --eos-host or a race lobby hosted from the menu"
    );
    if args.multiplayer_join() {
        let sim = multiplayer::join(&args)?;
        return if args.mode == Mode::Headless {
            multiplayer::headless(sim)
        } else {
            present(sim, &args)
        };
    }
    if args.multiplayer_host() {
        if args.laps.is_none() && args.minutes.is_none() && args.kilometers.is_none() {
            args.laps = Some(5);
        }
        args.preferences.game.rewind = false;
    }
    if args.benchmark.is_some() {
        ensure!(
            args.mode == Mode::Interactive,
            "Benchmark requires --mode interactive and a rendered build"
        );
        #[cfg(not(feature = "graphics"))]
        anyhow::bail!("Benchmark requires a build with graphics enabled");
        #[cfg(feature = "graphics")]
        {
            let directory = paths::data_directory(args.data_dir.as_deref())?;
            let report = args.benchmark_report.get_or_insert_with(|| {
                directory
                    .join("benchmarks")
                    .join(format!("{}.json", reverserally_engine::profiles::new_id()))
            });
            ensure!(
                !report.exists(),
                "Benchmark report already exists: {}",
                report.display()
            );
            args.laps = Some(999);
        }
    }
    if let Some(path) = &args.replay {
        if path.is_file() {
            return replay::verify_binary(path, args.regenerate_ai);
        }
        return replay::verify(path, args.regenerate_ai);
    }
    if let Some(path) = &args.import_replay {
        return replay::import(path, args.record.as_ref().unwrap(), args.diagnostic_replay);
    }
    if let Some(path) = &args.watch {
        ensure!(
            args.record.is_none() || args.resume_at.is_some(),
            "--record with --watch requires --resume-at"
        );
        ensure!(args.out.is_none(), "Use --record for replay continuation");
        ensure!(
            args.resume_at.is_none() || args.screenshot_tick.len() == 1,
            "--resume-at captures one --screenshot-tick"
        );
        args.prepare_screenshots()?;
        let directory = paths::data_directory(args.data_dir.as_deref())?;
        let mut sim = Simulation::open_replay(path, &directory.join("replays/playback.rrr"))?;
        sim.log.settings.android_app = args.android_app;
        sim.log.settings.lap_database_path =
            Some(directory.join(reverserally_engine::lap_database::FILE_NAME));
        sim.log.settings.ghosts = Some(args.preferences.ghosts);
        sim.log.settings.lap_run_source = Some(
            if args.mode == Mode::Headless {
                "headless"
            } else {
                "interactive"
            }
            .into(),
        );
        if let Some(tick) = args.resume_at {
            sim.seek_replay(tick)?;
            sim.resume_replay(
                args.record.is_some() || args.preferences.replay.auto_save,
                args.record.as_deref(),
            )?;
        }
        if args.mode == Mode::Headless {
            ensure!(
                args.resume_at.is_some() && args.ticks.is_some(),
                "Headless replay continuation requires --resume-at and --ticks"
            );
            sim.limit = args.ticks;
            sim.log.settings.mode = simulation::RunMode::Headless;
            while sim.remaining() > 0 {
                sim.advance(args.batch_size as usize, [[0; 4]; bridge::MAX_PLAYERS])?;
            }
            sim.finish("completed", None)?;
            ensure!(
                sim.recording_error.is_none(),
                "Replay recording failed: {:?}",
                sim.recording_error
            );
            if let Some(path) = &args.save_checkpoint {
                sim.save_checkpoint(path)?;
            }
            println!(
                "Continuation completed {} ticks; recording {}",
                sim.bridge.tick,
                sim.log.path.display()
            );
            return Ok(());
        }
        return present(sim, &args);
    }
    if args.compare.len() == 2 {
        return replay::compare(&args.compare[0], &args.compare[1]);
    }
    if let Some(helper) = &args.asset_helper {
        use std::io::Write;
        let request: serde_json::Value =
            serde_json::from_slice(&reverserally_engine::assets::records::read_bounded(
                args.helper_request.as_ref().unwrap(),
                1024 * 1024,
            )?)?;
        let result = if helper == "preview" {
            reverserally_engine::assets::visual::preview(&request)?
        } else {
            reverserally_engine::assets::records::reset(
                std::path::Path::new(request["track"].as_str().context("Missing track path")?),
                request["expected_sha256"]
                    .as_str()
                    .context("Missing expected track identity")?,
            )?
        };
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(args.helper_output.as_ref().unwrap())?;
        output.write_all(&serde_json::to_vec(&result)?)?;
        output.sync_all()?;
        return Ok(());
    }
    ensure!(
        args.save_checkpoint.is_none() || args.mode == Mode::Headless,
        "--save-checkpoint is for headless runs; use F5 during driving"
    );
    // The executable opens the menu before it prepares a session.
    #[cfg(feature = "graphics")]
    ensure!(
        !args.opens_menu(),
        "The menu opens from the game's launch, not from a session"
    );
    ensure!(
        args.mode == Mode::Headless
            || args.list_cars
            || args.track.is_some()
            || args.resume_checkpoint.is_some()
            || args.camera_mode() == CameraMode::Follow,
        "Track and custom cameras require --track"
    );
    let data_directory = paths::data_directory(args.data_dir.as_deref())?;
    args.car = absolute(args.car)?;
    if args.list_cars {
        let raw = reverserally_engine::assets::records::read_bounded(
            args.car.as_ref().unwrap(),
            16 * 1024 * 1024,
        )?;
        let cars = reverserally_engine::assets::car::decode_pack(&raw)?;
        let rows=cars.iter().enumerate().map(|(i,c)| -> Result<serde_json::Value> {let v=c.decoded_value(i)?;Ok(json!({"index":i,"name":c.name,"vertices":v["mesh"]["vertices"].as_array().unwrap().len(),"triangles":v["mesh"]["indices"].as_array().unwrap().len()/3}))}).collect::<Result<Vec<_>>>()?;
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(());
    }
    ensure!(
        args.resume_checkpoint.is_some()
            || ((args.car.is_some() || args.roster.is_some()) && args.track.is_some()),
        "Select --car or --roster with --track, or use --resume-checkpoint"
    );
    args.palette = absolute(args.palette)?;
    args.roster = absolute(args.roster)?;
    args.track = absolute(args.track)?;
    ensure!(
        args.palette.is_none() || args.car.is_some() || args.track.is_some(),
        "--palette requires --car or --track"
    );
    ensure!(args.ticks != Some(0), "--ticks must be positive");
    let scripted = args.scenario.is_some();
    ensure!(
        args.mode != Mode::Scripted || scripted || args.resume_checkpoint.is_some(),
        "Scripted mode requires --scenario or --resume-checkpoint"
    );
    ensure!(
        args.mode != Mode::Interactive || !scripted,
        "Use --mode scripted with a scenario"
    );
    ensure!(
        args.mode != Mode::Headless
            || scripted
            || args.ticks.is_some()
            || args.resume_checkpoint.is_some(),
        "Headless mode requires a scenario, checkpoint or --ticks"
    );
    ensure!(
        args.screenshot.is_none()
            || args.mode == Mode::Scripted
            || args.multiplayer_host()
            || args.is_android_spike(),
        "--screenshot requires scripted mode, a LAN session or the Android demo"
    );
    args.prepare_screenshots()?;
    #[cfg(not(feature = "graphics"))]
    ensure!(
        args.mode == Mode::Headless,
        "Build with the default graphics feature for a window"
    );
    args.scenario = absolute(args.scenario)?;
    args.resume_checkpoint = absolute(args.resume_checkpoint)?;
    if let Some(path) = &args.save_checkpoint {
        ensure!(!path.exists(), "Checkpoint output already exists");
    }
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let legacy = args.out.is_some();
    let recording = if args.benchmark.is_some() || args.is_android_spike() || args.test_drive {
        "off"
    } else if legacy {
        "legacy"
    } else if args.record.is_some() || args.preferences.replay.auto_save {
        "rrr"
    } else {
        "autosave"
    };
    let output = args
        .out
        .clone()
        .or_else(|| args.record.clone())
        .unwrap_or_else(|| {
            data_directory.join(if recording == "autosave" {
                "replays/autosave.rrr".into()
            } else {
                format!("replays/run-{timestamp}.rrr")
            })
        });
    if legacy && let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    if legacy {
        fs::create_dir(&output)
            .context("Output directory already exists or cannot be created; choose a new --out")?;
    }
    if recording == "rrr" {
        ensure!(
            !output.exists() && !output.with_extension("rrr.partial").exists(),
            "Replay output already exists"
        );
    }
    let mut options = session_options(&args, &data_directory);
    if args.multiplayer_host() {
        multiplayer::host_options(&args, &mut options, &data_directory)?;
    }
    if args.benchmark.is_some() {
        options["benchmark_consumables"] = json!(args.preferences.consumables);
        options["benchmark_recovery"] = json!(args.preferences.game.recovery);
        options["benchmark_lighting"] = json!(args.preferences.game.lighting);
        options["benchmark_gr2_ai_planning"] = json!(args.preferences.game.gr2_ai_planning);
        options["benchmark_weather"] = json!(args.preferences.game.weather);
        options["benchmark_human"] = json!(args.benchmark_human);
    }
    let metadata = json!({"schema":5, "status":"starting", "command":std::env::args().collect::<Vec<_>>(), "mode":format!("{:?}",args.mode).to_lowercase(), "backend":"native-rust-v1", "game_version":reverserally_engine::release::VERSION, "rustc":*reverserally_engine::release::RUSTC, "target":*reverserally_engine::release::TARGET, "bevy":"0.19.1", "render_fps":args.render_fps, "vsync":args.vsync, "view_height":args.view_height, "started_unix_ms":timestamp});
    let mut metadata = metadata;
    metadata["android_app"] = json!(args.android_app);
    metadata["recording"] = json!(recording);
    metadata["diagnostic_replay"] = json!(args.diagnostic_replay);
    metadata["replay_directory"] = json!(data_directory.join("replays"));
    metadata["profile_directory"] = json!(data_directory.join("settings/profiles"));
    metadata["lap_database_path"] =
        json!(data_directory.join(reverserally_engine::lap_database::FILE_NAME));
    metadata["ghosts"] = json!(args.preferences.ghosts);
    metadata["build_version"] = json!(*BUILD_VERSION);
    metadata["git_sha"] = json!(*reverserally_engine::release::GIT_SHA);
    if args.is_android_spike() {
        metadata["android_spike"] = json!(true);
        metadata["statistics_untracked"] = json!(true);
        metadata["lap_database_path"] = serde_json::Value::Null;
    }
    let graphics = args.graphics_settings();
    metadata["graphics"] = serde_json::to_value(graphics)?;
    metadata["settings_file"] = json!(args.settings_file);
    metadata["points"] = json!(args.preferences.points);
    if let Some(pole) = args.pole_position {
        metadata["pole"] = json!(pole);
    }
    metadata["window_size"] = json!(args.window_size);
    metadata["sound_launch"] = json!({
        "volume":args.sound_volume,
        "muted":args.muted(),
        "spatial":args.preferences.sound.spatial,
        "stereo_width":args.preferences.sound.stereo_width,
        "distance_falloff":args.preferences.sound.distance_falloff,
        "doppler":args.preferences.sound.doppler,
        "engine_volume":args.preferences.sound.engine_volume,
        "ai_volume":args.preferences.sound.ai_volume,
        "skid_volume":args.preferences.sound.skid_volume,
        "effects_volume":args.preferences.sound.effects_volume,
        "rain_volume":args.preferences.sound.rain_volume,
        "ambience_volume":args.preferences.sound.ambience_volume,
        "passby_volume":args.preferences.sound.passby_volume,
        "directory":args.sounds_dir,"directories":args.sound_directories()
    });
    metadata["camera_launch"] = json!({"tilt":args.camera_tilt, "rotation":args.camera_rotation, "span":args.view_height,
        "match_track_camera":args.match_track_camera, "dynamic":args.dynamic_zoom, "dynamic_pan":args.dynamic_pan, "mode":args.camera_mode()});
    if args.multiplayer_host() || args.test_drive {
        metadata["statistics_untracked"] = json!(true);
        metadata["lap_database_path"] = serde_json::Value::Null;
    }
    metadata["test_drive"] = json!(args.test_drive);
    if args.benchmark.is_some() {
        metadata["statistics_untracked"] = json!(true);
        metadata["effects_launch"] = json!(args.preferences.effects);
        metadata["benchmark_preferences"] = json!(args.preferences);
        metadata["lap_database_path"] = serde_json::Value::Null;
        metadata["benchmark"] = json!({"cars":args.benchmark,"human":args.benchmark_human,"seconds":args.benchmark_seconds,"warmup_seconds":args.benchmark_warmup,"skill":args.benchmark_skill,"report":args.benchmark_report,"uncapped":args.benchmark_uncapped,"gpu_timings":args.benchmark_gpu_timings});
    }
    if legacy {
        fs::write(output.join("manifest.json"), serde_json::to_vec(&metadata)?)?;
    }
    if let Some(report) = &args.benchmark_report {
        eprintln!(
            "Initializing benchmark physics… Report: {}",
            report.display()
        );
    } else {
        eprintln!("Initializing native physics… Logs: {}", output.display());
    }
    let result = (|| -> Result<()> {
        let (bridge, launch) = bridge::Bridge::start(&data_directory, options)?;
        let mut sim = Simulation::new(bridge, launch, &output, metadata, args.ticks, args.laps)?;
        if args.multiplayer_host() {
            sim.network = Some(Box::new(multiplayer::Network::host(
                &sim,
                &args,
                &data_directory,
            )?));
            if args.mode == Mode::Headless {
                return multiplayer::headless(sim);
            }
        }
        if args.benchmark.is_some() {
            sim.log.manifest["benchmark_setup"] =
                json!(benchmark_setup::Setup::capture(&args, &sim.log.launch)?);
            sim.log.manifest["benchmark_source_report"] = json!(args.benchmark_from);
        }
        ensure!(
            args.mode != Mode::Headless || sim.limit.is_some(),
            "Resumed live checkpoint requires --ticks in headless mode"
        );
        ensure!(
            args.mode != Mode::Scripted || sim.script.is_some(),
            "Scripted mode requires recorded controls"
        );
        ensure!(
            args.mode != Mode::Interactive || sim.script.is_none(),
            "Use --mode scripted to resume recorded controls"
        );
        {
            let track = &sim.log.launch.track;
            eprintln!("Track {:?}: {:?}.", track.name, track.handling_scope);
            eprintln!(
                "Omitted object kinds/counts: {:?}; unknown land IDs: {:?}",
                track.omitted_objects, track.unknown_land_ids
            );
            eprintln!(
                "Scenery: {:?}; approximate kinds/counts: {:?}",
                track.scenery.status, track.scenery.approximate_objects
            );
        }
        eprintln!("Physics ready. Mode: {:?}", args.mode);
        if args.mode == Mode::Headless {
            let run_result = (|| -> Result<()> {
                while sim.remaining() > 0 {
                    sim.advance(args.batch_size as usize, [[0; 4]; bridge::MAX_PLAYERS])?;
                }
                if let Some(path) = &args.save_checkpoint {
                    sim.save_checkpoint(path)?;
                }
                sim.finish("completed", None)?;
                ensure!(
                    sim.recording_error.is_none(),
                    "Replay recording failed: {:?}",
                    sim.recording_error
                );
                println!(
                    "Completed {} ticks. Logs: {}",
                    sim.bridge.tick,
                    sim.log.path.display()
                );
                Ok(())
            })();
            if let Err(ref error) = run_result {
                sim.finish("failed", Some(format!("{error:#}")))?;
            }
            return run_result;
        }
        present(sim, &args)
    })();
    if let Err(ref error) = result
        && legacy
    {
        let manifest_path = output.join("manifest.json");
        let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&manifest_path)?)?;
        manifest["status"] = json!("failed");
        manifest["error"] = json!(format!("{error:#}"));
        fs::write(manifest_path, serde_json::to_vec(&manifest)?)?;
    }
    result
}

/// The data folder a launch with these options uses, for add-ons to find
/// `rr.sqlite`, results and seasons.
pub fn data_folder(args: &Args) -> Result<String> {
    Ok(reverserally_engine::assets::display_path(
        &std::path::absolute(paths::data_directory(args.data_dir.as_deref())?)?,
    ))
}

/// A process exit status that needs no error report, such as an abandoned
/// race request.
#[derive(Debug)]
pub struct ExitStatus(pub i32);
impl std::fmt::Display for ExitStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "exit status {}", self.0)
    }
}
impl std::error::Error for ExitStatus {}
