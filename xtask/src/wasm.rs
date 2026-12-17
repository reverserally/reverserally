//! Package the browser game, without user data.
use super::*;

/// Builds both browser runtimes. Keep the hosted browser check in sync.
const WASM_TOOLCHAIN: &str = "nightly-2026-09-05";
/// Peers on the serial and shared-memory runtimes race in one lockstep room,
/// so both use one pinned compiler and standard library source.
const SERIAL: &[&str] = &["web/browser.toml"];
const SHARED_MEMORY: &[&str] = &["web/browser.toml", "web/threaded.toml"];
const USAGE: &str = "Usage: cargo xtask wasm --check | [--verify] [--out NEW_DIRECTORY]";

pub(super) fn execute(root: &Path, args: &[OsString]) -> Result<i32> {
    if let [flag] = args
        && flag == "--check"
    {
        return check(root);
    }
    let (reference, args) = match args.split_first() {
        Some((flag, rest)) if flag == "--verify" => (true, rest),
        _ => (false, args),
    };
    let output = match args {
        [] => root.join("output/web"),
        [flag, path] if flag == "--out" => root.join(path),
        _ => anyhow::bail!(USAGE),
    };
    ensure!(
        !output.exists(),
        "Output already exists: {}; choose a new --out directory",
        output.display()
    );
    let bindgen = bindgen(root)?;
    let packages = install_web_packages(root)?;
    package(root, &output, &bindgen, &packages, reference)
}

/// Cargo on the browser toolchain. Only dist embeds player credentials and an
/// update feed.
fn browser_cargo() -> Command {
    let mut command = Command::new("rustup");
    command
        .env_remove("REVERSERALLY_EOS_CONFIG")
        .env_remove("REVERSERALLY_UPDATE_FEED")
        .args(["run", WASM_TOOLCHAIN, "cargo"]);
    command
}

fn browser_options(root: &Path, configs: &[&str]) -> Vec<OsString> {
    let mut options: Vec<OsString> = vec![
        "--no-default-features".into(),
        "--features".into(),
        "wasm-spike".into(),
        "--target".into(),
        "wasm32-unknown-unknown".into(),
    ];
    for config in configs {
        options.extend(["--config".into(), root.join(config).into_os_string()]);
    }
    options
}

/// Type-check both browser runtimes with warnings denied. Native builds never
/// compile their browser-only code, such as the GR2 forecast worker pool.
fn check(root: &Path) -> Result<i32> {
    let resources = resource_lock::Guard::acquire(root, resource_lock::Access::Shared)?;
    for configs in [SERIAL, SHARED_MEMORY] {
        let mut command = browser_cargo();
        resources.configure(&mut command);
        command
            .current_dir(root)
            .args(["check", "--locked", "--release", "--bin", "wasm-spike"])
            .args(browser_options(root, configs))
            .arg("--config")
            .arg(root.join("web/check.toml"));
        let code = command_status(&mut command)?;
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(0)
}

fn bindgen(root: &Path) -> Result<PathBuf> {
    let bindgen = env::var_os("WASM_BINDGEN_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let local = root
                .join(".tools/wasm-bindgen")
                .join(format!("wasm-bindgen{}", env::consts::EXE_SUFFIX));
            if local.is_file() {
                local
            } else {
                "wasm-bindgen".into()
            }
        });
    let lock = fs::read_to_string(root.join("Cargo.lock"))?;
    let package = lock
        .split("[[package]]")
        .find(|p| p.lines().any(|l| l == "name = \"wasm-bindgen\""))
        .context("wasm-bindgen in Cargo.lock")?;
    let version = package
        .lines()
        .find_map(|l| {
            l.strip_prefix("version = \"")
                .and_then(|v| v.strip_suffix('"'))
        })
        .context("wasm-bindgen version in Cargo.lock")?;
    let tool = Command::new(&bindgen)
        .arg("--version")
        .output()
        .context("Install wasm-bindgen-cli matching Cargo.lock, or set WASM_BINDGEN_BIN")?;
    ensure!(
        tool.status.success()
            && String::from_utf8_lossy(&tool.stdout).trim() == format!("wasm-bindgen {version}"),
        "wasm-bindgen-cli must match Cargo.lock version {version}"
    );
    Ok(bindgen)
}

/// Installs web/package-lock.json and returns its node_modules. mise.toml pins
/// the Node release.
fn install_web_packages(root: &Path) -> Result<PathBuf> {
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let status = Command::new(npm)
        .current_dir(root.join("web"))
        .args(["ci", "--no-audit", "--no-fund"])
        .status()
        .context("Install Node 24 (mise.toml) for the browser's npm packages")?;
    ensure!(status.success(), "npm ci in web/ failed");
    Ok(root.join("web/node_modules"))
}

fn package(
    root: &Path,
    output: &Path,
    bindgen: &Path,
    packages: &Path,
    reference: bool,
) -> Result<i32> {
    // The host packager stamps the verification fixture with its sources and
    // compiler. The browser accepts it only from the browser's compiler.
    let (code, native) = build_with(
        browser_cargo(),
        root,
        &["wasm-spike"],
        &[
            "--no-default-features".into(),
            "--features".into(),
            "wasm-fixture".into(),
        ],
    )?;
    if code != 0 {
        return Ok(code);
    }
    fs::create_dir_all(output.parent().context("WASM output parent")?)?;
    let code = command_status(
        Command::new(&native[0])
            .current_dir(root)
            .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
            .arg(if reference { "--verify" } else { "--package" })
            .arg(output),
    )?;
    if code != 0 {
        return Ok(code);
    }
    let browser = |configs: &[&str]| {
        let mut options = vec!["--release".into()];
        options.extend(browser_options(root, configs));
        build_with(browser_cargo(), root, &["wasm-spike"], &options)
    };
    let (code, wasm) = browser(SERIAL)?;
    if code != 0 {
        return Ok(code);
    }
    let bindings = |module: &Path, name: &str| {
        command_status(
            Command::new(bindgen)
                .arg(module)
                .arg("--remove-name-section")
                .args(["--target", "web", "--out-name", name, "--out-dir"])
                .arg(output),
        )
    };
    let code = bindings(&wasm[0], "wasm_spike")?;
    if code != 0 {
        return Ok(code);
    }
    let (code, shared) = browser(SHARED_MEMORY)?;
    if code != 0 {
        return Ok(code);
    }
    let code = bindings(&shared[0], "wasm_parallel")?;
    if code != 0 {
        return Ok(code);
    }
    for name in [
        "_headers",
        "index.html",
        "menu.css",
        "setup.css",
        "menu.js",
        "setup-view.js",
        "rooms.js",
        "room-setup.js",
        "room-race.js",
        "peer-link.js",
        "lobbies.js",
        "room-network.json",
        "race.js",
        "race.css",
        "pickers.js",
        "save.js",
        "save-worker.js",
        "worker.js",
        "admission.js",
        "wasm-runtime.js",
        "forecast-worker.js",
        "sound.js",
    ] {
        fs::copy(root.join("web").join(name), output.join(name))?;
    }
    use sha2::{Digest, Sha256};
    let mut room_build = Sha256::new();
    for name in [
        "wasm_spike_bg.wasm",
        "wasm_parallel_bg.wasm",
        "wasm-runtime.js",
        "forecast-worker.js",
        "menu.js",
        "setup-view.js",
        "rooms.js",
        "room-setup.js",
        "room-race.js",
        "peer-link.js",
        "lobbies.js",
        "worker.js",
        "admission.js",
    ] {
        room_build.update(Sha256::digest(fs::read(output.join(name))?));
    }
    fs::write(
        output.join("room-build.txt"),
        format!("{:x}", room_build.finalize()),
    )?;
    fs::create_dir(output.join("vendor"))?;
    fs::copy(
        packages.join("peerjs/dist/peerjs.min.js"),
        output.join("vendor/peerjs.min.js"),
    )?;
    // PeerJS's own LICENSE omits the packages its bundle includes.
    fs::copy(
        root.join("web/vendor/PeerJS-LICENSE.txt"),
        output.join("vendor/PeerJS-LICENSE.txt"),
    )?;
    fs::create_dir(output.join("vendor/sqlite"))?;
    let sqlite = packages.join("@sqlite.org/sqlite-wasm/dist");
    for name in ["index.mjs", "sqlite3.wasm", "sqlite3-opfs-async-proxy.js"] {
        fs::copy(sqlite.join(name), output.join("vendor/sqlite").join(name))?;
    }
    // The npm package declares Apache-2.0 without shipping the text.
    fs::copy(
        root.join("web/vendor/SQLite-WASM-LICENSE.txt"),
        output.join("vendor/sqlite/LICENSE.txt"),
    )?;
    for name in ["laps.sql", "insert_lap.sql", "records.sql", "pace.sql"] {
        fs::copy(
            root.join("crates/engine/src/lap_database").join(name),
            output.join(name),
        )?;
    }
    let mut defaults: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("settings/default-settings.json"))?)?;
    crate::stamp_seed(
        &mut defaults,
        "schema_version",
        crate::development_release(root)?.as_deref(),
    )?;
    fs::write(output.join("defaults.json"), serde_json::to_vec(&defaults)?)?;
    for name in [
        "FiraMono-Medium.ttf",
        "BarlowSemiCondensed-Italic.ttf",
        "BarlowSemiCondensed-Regular.ttf",
        "BarlowSemiCondensed-SemiBold.ttf",
        "Barlow-LICENSE",
    ] {
        fs::copy(root.join("resources/fonts").join(name), output.join(name))?;
    }
    fs::copy(
        root.join("resources/fonts/LICENSE"),
        output.join("FiraMono-LICENSE.txt"),
    )?;
    println!(
        "Browser game: {}\nServe this directory over HTTP on localhost, or HTTPS.",
        output.display()
    );
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_existing_output_before_invoking_tools() {
        let directory = env::temp_dir().join(format!("wasm-output-{}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        let sentinel = directory.join("keep.txt");
        fs::write(&sentinel, "unrelated output").unwrap();
        let error = execute(
            &directory,
            &["--out".into(), directory.as_os_str().to_owned()],
        )
        .unwrap_err();
        assert!(error.to_string().contains("Output already exists"));
        assert_eq!(fs::read_to_string(sentinel).unwrap(), "unrelated output");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rejects_unknown_options_before_invoking_tools() {
        let error = execute(Path::new("."), &["--renderer".into(), "webgl2".into()]).unwrap_err();
        assert!(error.to_string().starts_with("Usage:"));
    }
}
