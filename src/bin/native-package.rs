//! Package a prebuilt game with its checksum manifest.
use anyhow::{Context, Result, ensure};
use clap::Parser;
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Parser)]
struct Args {
    #[arg(long)]
    binary: PathBuf,
    #[arg(long)]
    out: PathBuf,
    /// Optional prebuilt local add-on bridge for the distribution.
    #[arg(long, requires = "dist_assets")]
    server: Option<PathBuf>,
    /// Curated source assets to copy; run from the repository root by default.
    #[arg(long, conflicts_with = "dist_assets")]
    asset_root: Option<PathBuf>,
    /// Package the cars, palettes, tracks, sounds and credits from this folder's RR sets.
    #[arg(long)]
    dist_assets: Option<PathBuf>,
    /// Include terrain preparation support files in a distribution package.
    #[arg(long, requires = "dist_assets")]
    terrain_tools: Option<PathBuf>,
    /// Dependency licenses generated for the target by tools/rust-notices.py.
    #[arg(long, requires = "dist_assets")]
    rust_notices: Option<PathBuf>,
    /// Local EOS SDK root containing SDK/Bin and ThirdPartyNotices.
    #[arg(long)]
    eos_sdk: Option<PathBuf>,
}
fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(args.binary.is_file(), "Build the game executable first");
    reverserally_game::settings::defaults()?;
    reverserally_game::profiles::defaults()?;
    let name = if args.dist_assets.is_some() {
        format!(
            "reverserally{}",
            args.binary
                .extension()
                .map_or(String::new(), |ext| format!(".{}", ext.to_string_lossy()))
        )
    } else {
        args.binary
            .file_name()
            .context("Missing binary name")?
            .to_string_lossy()
            .into_owned()
    };
    fs::create_dir(&args.out).context("Package output must be a new directory")?;
    fs::copy(&args.binary, args.out.join(&name))?;
    if let Some(server) = &args.server {
        let tools = args.out.join("tools");
        fs::create_dir(&tools)?;
        let suffix = if name.ends_with(".exe") { ".exe" } else { "" };
        fs::copy(server, tools.join(format!("reverserally-server{suffix}")))?;
        fs::write(
            tools.join("add-ons.html"),
            include_bytes!(concat!(env!("OUT_DIR"), "/add-ons.html")),
        )?;
        fs::create_dir(tools.join("fonts"))?;
        fs::write(
            tools.join("fonts/FiraMono-Medium.ttf"),
            include_bytes!("../../resources/fonts/FiraMono-Medium.ttf"),
        )?;
        fs::create_dir(tools.join("quick-race"))?;
        fs::write(
            tools.join("quick-race/index.html"),
            include_bytes!("../../resources/quick-race/index.html"),
        )?;
    }
    if cfg!(windows) {
        let notices = args.out.join("licenses/dxc");
        fs::create_dir_all(&notices)?;
        for (name, bytes) in [
            (
                "LICENSE-LLVM.txt",
                include_bytes!("../../third_party/dxc/LICENSE-LLVM.txt").as_slice(),
            ),
            (
                "LICENSE-MIT.txt",
                include_bytes!("../../third_party/dxc/LICENSE-MIT.txt").as_slice(),
            ),
            (
                "LICENSE-MS.txt",
                include_bytes!("../../third_party/dxc/LICENSE-MS.txt").as_slice(),
            ),
            (
                "manifest.json",
                include_bytes!("../../third_party/dxc/manifest.json").as_slice(),
            ),
        ] {
            fs::write(notices.join(name), bytes)?;
        }
    }
    // Desktop games embed the editor's interface fonts.
    {
        let notices = args.out.join("licenses/editor-fonts");
        fs::create_dir_all(&notices)?;
        for (name, bytes) in [
            (
                "emoji-icon-font-mit-license.txt",
                include_bytes!("../../resources/fonts/editor/emoji-icon-font-mit-license.txt")
                    .as_slice(),
            ),
            (
                "Hack-Regular.txt",
                include_bytes!("../../resources/fonts/editor/Hack-Regular.txt").as_slice(),
            ),
            (
                "OFL.txt",
                include_bytes!("../../resources/fonts/editor/OFL.txt").as_slice(),
            ),
            (
                "UFL.txt",
                include_bytes!("../../resources/fonts/editor/UFL.txt").as_slice(),
            ),
        ] {
            fs::write(notices.join(name), bytes)?;
        }
    }
    if let Some(source) = &args.eos_sdk {
        copy_eos(source, &args.out.join("eos"))?;
    }
    fs::write(
        args.out.join("FiraMono-LICENSE.txt"),
        include_bytes!("../../resources/fonts/LICENSE"),
    )?;
    fs::write(
        args.out.join("Barlow-LICENSE.txt"),
        include_bytes!("../../resources/fonts/Barlow-LICENSE"),
    )?;
    for directory in [
        "settings",
        "replays",
        "assets/cars",
        "assets/tracks",
        "assets/sounds",
        "assets/palettes",
    ] {
        fs::create_dir_all(args.out.join(directory))?;
    }
    if let Some(source) = &args.dist_assets {
        reverserally_game::assets::distribution::copy_distribution(
            source,
            &args.out.join("assets"),
        )?;
        fs::write(
            args.out.join("assets/sounds/README.md"),
            include_bytes!("../../assets/sounds/README.md"),
        )?;
        for (name, bytes) in [
            ("README.md", include_bytes!("../../README.md").as_slice()),
            ("LICENSE", include_bytes!("../../LICENSE").as_slice()),
            ("CREDITS.md", include_bytes!("../../CREDITS.md").as_slice()),
        ] {
            fs::write(args.out.join(name), bytes)?;
        }
        if let Some(notices) = &args.rust_notices {
            let licenses = args.out.join("licenses");
            fs::create_dir_all(&licenses)?;
            fs::copy(notices, licenses.join("rust.txt"))?;
        }
        // Add-ons validate their files against these; see docs/ADDONS.md.
        fs::create_dir_all(args.out.join("schemas"))?;
        for (name, bytes) in [
            (
                "catalog.v1.json",
                &include_bytes!("../../schemas/catalog.v1.json")[..],
            ),
            (
                "previews.v1.json",
                include_bytes!("../../schemas/previews.v1.json"),
            ),
            (
                "race-request.v1.json",
                include_bytes!("../../schemas/race-request.v1.json"),
            ),
            (
                "race-result.v1.json",
                include_bytes!("../../schemas/race-result.v1.json"),
            ),
            (
                "result-invalidated.v1.json",
                include_bytes!("../../schemas/result-invalidated.v1.json"),
            ),
            (
                "result-snapshot.v1.json",
                include_bytes!("../../schemas/result-snapshot.v1.json"),
            ),
        ] {
            fs::write(args.out.join("schemas").join(name), bytes)?;
        }
        if let Some(source) = &args.terrain_tools {
            reverserally_game::assets::defaults::copy_missing(
                source,
                &args.out.join("assets/terrain-tools"),
            )?;
        }
    } else {
        reverserally_game::assets::defaults::copy_missing(
            args.asset_root.as_deref().unwrap_or(Path::new("assets")),
            &args.out.join("assets"),
        )?;
    }
    fs::write(
        args.out.join("settings/settings.json"),
        reverserally_game::settings::default_bytes()?,
    )?;
    reverserally_game::profiles::initialize(&args.out.join("settings/profiles"))?;
    let mut payload = std::collections::BTreeMap::new();
    checksum_files(&args.out, &args.out, &mut payload)?;
    fs::write(
        args.out.join("package.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"schema":3,"executable":name,"files":payload}),
        )?,
    )?;
    println!("Packaged {}", args.out.display());
    Ok(())
}

fn copy_eos(source: &Path, destination: &Path) -> Result<()> {
    let library = reverserally_game::eos::library_filename();
    fs::create_dir_all(destination)?;
    fs::copy(
        source.join("SDK/Bin").join(library),
        destination.join(library),
    )
    .context("Copy platform EOS runtime library")?;
    if cfg!(target_os = "windows") {
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        };
        reverserally_game::assets::defaults::copy_missing(
            &source.join("SDK/Bin").join(arch),
            &destination.join(arch),
        )?;
    }
    reverserally_game::assets::defaults::copy_missing(
        &source.join("ThirdPartyNotices"),
        &destination.join("ThirdPartyNotices"),
    )?;
    Ok(())
}

fn checksum_files(
    root: &Path,
    directory: &Path,
    files: &mut std::collections::BTreeMap<String, serde_json::Value>,
) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            checksum_files(root, &entry.path(), files)?;
        } else {
            ensure!(
                kind.is_file(),
                "Package payload must contain only regular files"
            );
            let path = entry.path();
            let name = path
                .strip_prefix(root)?
                .to_str()
                .context("Package path must be UTF-8")?
                .replace('\\', "/");
            let bytes = fs::read(&path)?;
            files.insert(name, serde_json::json!({"bytes":bytes.len(), "sha256":reverserally_game::assets::sha256(&bytes)}));
        }
    }
    Ok(())
}
