use anyhow::{Context, Result, ensure};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

mod android_assets;
#[path = "../../crates/engine/src/android_bundle.rs"]
pub mod android_bundle;
mod apk;
pub mod assets;
mod build_slots;
mod dist;
#[path = "../../crates/net/src/eos_probe/config.rs"]
mod eos_config;
#[path = "../../.cargo/local-assets.rs"]
mod local_assets;
#[cfg(test)]
mod local_assets_tests;
mod release;
mod resource_lock;
mod signing;
mod verification;
mod wasm;
mod workspace;

// Each test runs once, in the graphics build that ships. The renderer-free
// configuration has no separate runtime behaviour to test, so it is linted
// (all targets, including test code) instead of rebuilt and re-run in release.
// Clippy uses the `lint` profile so it can run beside the test stage.
const CHECKS: [(&str, &str, &[&str]); 4] = [
    (
        "fmt-check",
        "Checking formatting",
        &["fmt", "--all", "--", "--check"],
    ),
    (
        "test",
        "Running native tests",
        &["nextest", "run", "--locked", "--tests"],
    ),
    (
        "lint",
        "Checking all targets with Clippy",
        &[
            "clippy",
            "--locked",
            "--profile",
            "lint",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ),
    (
        "headless-check",
        "Checking all renderer-free targets with Clippy",
        &[
            "clippy",
            "--locked",
            "--profile",
            "lint",
            // verification::full_plan adds the game and workspace::HEADLESS.
            "--all-targets",
            "--no-default-features",
            "--target-dir",
            "target-headless",
            "--",
            "-D",
            "warnings",
        ],
    ),
];

pub fn execute(root: &Path, args: &[OsString]) -> Result<i32> {
    let task = match args.first() {
        Some(arg) => arg.to_str().context("Task name is not valid UTF-8")?,
        None => "help",
    };
    if matches!(task, "help" | "--help" | "-h") {
        println!(
            "{}\ncargo xtask run [--bin NAME] [Cargo build options] -- [binary arguments]\ncargo xtask build [--bin NAME] [Cargo build options]\ncargo xtask dist --eos-config FILE [--out DIR]\ncargo xtask android-assets\ncargo xtask apk [--check | --profile]\ncargo xtask wasm --check | [--verify] [--out NEW_DIRECTORY]\ncargo xtask benchmark -- [benchmark arguments]\ncargo xtask fmt-check|test|lint|headless-check [verify options]\n{}",
            verification::HELP,
            release::HELP
        );
        return Ok(0);
    }
    ensure!(
        task == "verify"
            || task == "run"
            || task == "build"
            || task == "benchmark"
            || task == "dist"
            || task == "android-assets"
            || task == "apk"
            || task == "wasm"
            || task == "release"
            || CHECKS.iter().any(|check| check.0 == task),
        "Unknown task {task:?}; use cargo xtask --help"
    );
    if !matches!(
        task,
        "run" | "build" | "benchmark" | "verify" | "dist" | "wasm" | "apk" | "release"
    ) && !CHECKS.iter().any(|check| check.0 == task)
    {
        ensure!(args.len() == 1, "{task} takes no arguments");
    }
    if task == "benchmark" {
        ensure!(
            args.len() == 1 || args[1] == "--",
            "benchmark arguments must follow --"
        );
    }
    let root = root.canonicalize().context("Find repository directory")?;
    bootstrap(&root)?;
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    match task {
        "wasm" => wasm::execute(&root, &args[1..]),
        "apk" => apk::execute(&root, &cargo, &args[1..]),
        "android-assets" => {
            android_assets::stage(&root)?;
            Ok(0)
        }
        "dist" => dist::execute(&root, &cargo, &args[1..]),
        "release" => release::execute(&root, &cargo, &args[1..]),
        "verify" => verification::execute(&root, &args[1..], None),
        "benchmark" => {
            let names = ["reverserally-game", "native-default-benchmark"];
            let (code, executables) =
                build_binaries(&cargo, &root, &names, &["--release".into()], None)?;
            if code != 0 {
                return Ok(code);
            }
            seed_runtime(
                &root,
                executables[0]
                    .parent()
                    .context("Game executable has no directory")?,
            )?;
            command_status(
                Command::new(&executables[1])
                    .current_dir(&root)
                    .args(args.get(2..).unwrap_or_default()),
            )
        }
        "run" | "build" => {
            let separator = args
                .iter()
                .position(|arg| arg == "--")
                .unwrap_or(args.len());
            ensure!(
                task == "run" || separator == args.len(),
                "build takes Cargo options, not game arguments"
            );
            let (name, options) = selected_binary(&args[1..separator])?;
            let signing = signing::Configuration::load(&root, &name)?;
            let assets = if task == "run" && name == "reverserally-game" {
                local_assets::asset_root(&root, None, env::var_os("REVERSERALLY_EXTERNAL_ASSETS"))?
            } else {
                None
            };
            let (code, executables) = build_binaries(&cargo, &root, &[&name], &options, None)?;
            if code != 0 {
                return Ok(code);
            }
            let executable = &executables[0];
            if let Some(signing) = signing {
                signing.apply(executable)?;
            }
            if name == "reverserally-game" {
                seed_runtime(
                    &root,
                    executable
                        .parent()
                        .context("Game executable has no directory")?,
                )?;
            }
            if task == "build" {
                return Ok(0);
            }
            let game_args = args.get(separator + 1..).unwrap_or_default();
            let mut game = Command::new(executable);
            game.args(game_args);
            if let Some(assets) = assets {
                game.env("REVERSERALLY_EXTERNAL_ASSETS", assets);
            }
            // Only Cargo changes directory; the game inherits the original caller.
            command_status(&mut game)
        }
        _ => verification::execute(&root, &args[1..], Some(task)),
    }
}

fn selected_binary(args: &[OsString]) -> Result<(String, Vec<OsString>)> {
    let mut name = None;
    let mut options = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = if arg == "--bin" {
            Some(
                args.next()
                    .context("--bin requires a binary name")?
                    .as_os_str(),
            )
        } else {
            arg.to_str()
                .and_then(|arg| arg.strip_prefix("--bin="))
                .map(OsStr::new)
        };
        if let Some(value) = value {
            ensure!(name.is_none(), "Select exactly one --bin for build/run");
            let value = value.to_str().context("Binary name is not valid UTF-8")?;
            ensure!(
                !value.is_empty()
                    && value
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')),
                "Invalid binary name {value:?}"
            );
            name = Some(value.to_owned());
        } else {
            ensure!(
                !matches!(
                    arg.to_str(),
                    Some(
                        "--bins"
                            | "--all-targets"
                            | "--lib"
                            | "--tests"
                            | "--examples"
                            | "--benches"
                            | "--test"
                            | "--example"
                            | "--bench"
                    )
                ) && !arg
                    .to_str()
                    .is_some_and(|arg| ["--test=", "--example=", "--bench="]
                        .iter()
                        .any(|prefix| arg.starts_with(prefix))),
                "build/run selects a single binary; use --bin NAME"
            );
            options.push(arg.clone());
        }
    }
    Ok((
        name.unwrap_or_else(|| "reverserally-game".to_owned()),
        options,
    ))
}

fn command_status(command: &mut Command) -> Result<i32> {
    let status = command
        .status()
        .with_context(|| format!("Start {command:?}"))?;
    Ok(status.code().unwrap_or(1))
}

fn build_binaries(
    cargo: &OsStr,
    root: &Path,
    names: &[&str],
    options: &[OsString],
    distribution: Option<(&Path, Option<&str>)>,
) -> Result<(i32, Vec<PathBuf>)> {
    let mut command = Command::new(cargo);
    // Only dist embeds player credentials and an update feed.
    command
        .env_remove("REVERSERALLY_EOS_CONFIG")
        .env_remove("REVERSERALLY_UPDATE_FEED");
    if let Some((config, feed)) = distribution {
        command.env("REVERSERALLY_EOS_CONFIG", config);
        if let Some(feed) = feed {
            command.env("REVERSERALLY_UPDATE_FEED", feed);
        }
    }
    build_with(command, root, names, options)
}

fn build_with(
    mut command: Command,
    root: &Path,
    names: &[&str],
    options: &[OsString],
) -> Result<(i32, Vec<PathBuf>)> {
    let resources = resource_lock::Guard::acquire(root, resource_lock::Access::Shared)?;
    resources.configure(&mut command);
    command.current_dir(root).args([
        "build",
        "--locked",
        "--message-format=json-render-diagnostics",
    ]);
    // The bridge asks the game to render. Select only the root package so the
    // workspace's presentation crates cannot enable graphics via feature unification.
    if names == ["reverserally-server"] {
        command.args(["-p", "reverserally-game"]);
        if !options.iter().any(|arg| arg == "--no-default-features") {
            command.arg("--no-default-features");
        }
    }
    for name in names {
        command.args(["--bin", name]);
    }
    let mut child = command
        .args(options)
        .stdout(Stdio::piped())
        .spawn()
        .context("Start Cargo build")?;
    let mut executables = vec![None; names.len()];
    let read_result = (|| -> Result<()> {
        for line in BufReader::new(child.stdout.take().context("Capture Cargo artifacts")?).lines()
        {
            let line = line.context("Read Cargo artifact message")?;
            if let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) {
                if message["reason"] == "compiler-artifact"
                    && let Some(index) = names
                        .iter()
                        .position(|name| message["target"]["name"] == *name)
                    && let Some(path) = message["executable"].as_str()
                {
                    executables[index] = Some(PathBuf::from(path));
                }
            } else {
                eprintln!("{line}");
            }
        }
        Ok(())
    })();
    if read_result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().context("Wait for Cargo build")?;
    read_result?;
    if !status.success() {
        eprintln!(
            "xtask: Build failed (exit {}); executable was not launched",
            status.code().unwrap_or(1)
        );
        return Ok((status.code().unwrap_or(1), Vec::new()));
    }
    let executables = names
        .iter()
        .zip(executables)
        .map(|(name, path)| {
            let path =
                path.with_context(|| format!("Cargo did not report the {name} executable"))?;
            Ok(if path.is_absolute() {
                path
            } else {
                root.join(path)
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((0, executables))
}

/// The checkout-local workspace wrapper. xtask passes it to every Cargo command
/// it runs; its path gives workspace artifacts checkout-specific hashes in the
/// shared build directories while dependency artifacts stay shared.
fn workspace_wrapper(root: &Path) -> PathBuf {
    root.join(format!(".tools/worktree_rustc{}", env::consts::EXE_SUFFIX))
}

/// Compile the workspace wrapper when it is missing or its source changed.
pub fn bootstrap(root: &Path) -> Result<()> {
    let source = root.join(".cargo/worktree-rustc.rs");
    let bytes = fs::read(&source).context("Read the compiler wrapper source")?;
    let executable = workspace_wrapper(root);
    let directory = executable.parent().unwrap().to_owned();
    let identity = directory.join("worktree-rustc.source");
    if executable.is_file() && fs::read(&identity).is_ok_and(|cached| cached == bytes) {
        return Ok(());
    }
    fs::create_dir_all(&directory)?;
    let stage = directory.join(format!(
        "worktree-wrapper-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        let mut compile = Command::new("rustc");
        compile
            .current_dir(root)
            .args(["--crate-name", "worktree_rustc"])
            .arg(&source)
            .args([
                "--crate-type",
                "bin",
                "--edition=2024",
                "--emit=link",
                "--out-dir",
            ])
            .arg(&stage)
            .args(["-C", "opt-level=1", "-C", "debuginfo=0"]);
        if cfg!(windows) {
            if let Some(linker) = env::var_os("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER") {
                let mut flag = OsString::from("linker=");
                flag.push(linker);
                compile
                    .arg("-C")
                    .arg(flag)
                    .args(["-C", "link-self-contained=yes"]);
            } else {
                compile.args(["-C", "linker=rust-lld.exe"]);
            }
        }
        ensure!(
            command_status(&mut compile)? == 0,
            "Could not compile the workspace wrapper with rustc"
        );
        fs::copy(stage.join(executable.file_name().unwrap()), &executable)?;
        fs::write(&identity, bytes)?;
        Ok(())
    })();
    // Remove only known compiler outputs and the empty directory we created.
    for name in [
        executable.file_name().unwrap().to_owned(),
        OsString::from("worktree_rustc.pdb"),
    ] {
        match fs::remove_file(stage.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("Clean compiler wrapper output"),
        }
    }
    fs::remove_dir(&stage).context("Clean compiler wrapper staging directory")?;
    result
}

fn create_if_missing(path: &Path, bytes: &[u8]) -> Result<()> {
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => {
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Create {}", path.display())),
    }
}

/// The release the root package is developing: `X` for a version `X-dev` or
/// a release candidate `X-rc.N`. Keep in step with `release::DEVELOPMENT`.
pub(crate) fn development_release(root: &Path) -> Result<Option<String>> {
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let version = manifest
        .split("\n[")
        .next()
        .and_then(|package| {
            package
                .lines()
                .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        })
        .context("Cargo.toml has no package version")?;
    Ok(developing(version).map(str::to_owned))
}

pub(crate) fn developing(version: &str) -> Option<&str> {
    version.strip_suffix("-dev").or_else(|| {
        let (release, candidate) = version.split_once("-rc.")?;
        let number = !candidate.is_empty()
            && !candidate.starts_with('0')
            && candidate.bytes().all(|b| b.is_ascii_digit());
        number.then_some(release)
    })
}

/// The game stamps a tracked seed, which names the plain release that last
/// changed its format, with `-dev` while that release is under development.
/// Keep in step with `release::stamp` in the game.
pub(crate) fn stamp_seed(
    document: &mut serde_json::Value,
    field: &str,
    development: Option<&str>,
) -> Result<()> {
    let release = document[field]
        .as_str()
        .with_context(|| format!("Seed {field} must name a release"))?
        .to_owned();
    if development == Some(release.as_str()) {
        document[field] = format!("{release}-dev").into();
    }
    Ok(())
}

fn seed_runtime(root: &Path, directory: &Path) -> Result<()> {
    assets::defaults::copy_missing(&root.join("assets"), &directory.join("assets"))?;
    for name in [
        "settings",
        "replays",
        "assets/cars",
        "assets/tracks",
        "assets/sounds",
        "assets/palettes",
    ] {
        fs::create_dir_all(directory.join(name))?;
    }
    let development = development_release(root)?;
    // Keep the tracked layout; only the stamp may change.
    let settings = fs::read_to_string(root.join("settings/default-settings.json"))?;
    let mut seed: serde_json::Value = serde_json::from_str(&settings)?;
    let plain = seed["schema_version"].clone();
    stamp_seed(&mut seed, "schema_version", development.as_deref())?;
    let settings = settings.replacen(
        &format!("\"schema_version\": {plain}"),
        &format!("\"schema_version\": {}", seed["schema_version"]),
        1,
    );
    create_if_missing(
        &directory.join("settings/settings.json"),
        settings.as_bytes(),
    )?;
    let profiles = directory.join("settings/profiles");
    let marker = profiles.join(".initialized");
    if !marker.exists() {
        let seed: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("settings/default-profiles.json"))?)?;
        fs::create_dir_all(&profiles)?;
        for profile in seed["profiles"]
            .as_array()
            .context("Default profiles must be an array")?
        {
            let id = profile["id"]
                .as_str()
                .context("Default profile has no ID")?;
            ensure!(
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
                "Invalid default profile ID"
            );
            let mut profile = profile.clone();
            stamp_seed(&mut profile, "schema_version", development.as_deref())?;
            create_if_missing(
                &profiles.join(format!("{id}.json")),
                &serde_json::to_vec_pretty(&profile)?,
            )?;
        }
        create_if_missing(&marker, b"1")?;
    }
    Ok(())
}

/// Remove a disposable test directory, clearing read-only bits first so Git's
/// read-only object files delete cleanly on Windows.
#[doc(hidden)]
pub fn remove_test_tree(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => {}
    }
    clear_readonly(path);
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn clear_readonly(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        return;
    }
    make_writable(path, &metadata);
    if file_type.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            clear_readonly(&entry.path());
        }
    }
}

#[cfg(windows)]
#[expect(
    clippy::permissions_set_readonly_false,
    reason = "Windows-only; Unix repairs directory bits via PermissionsExt"
)]
fn make_writable(path: &Path, metadata: &fs::Metadata) {
    let mut permissions = metadata.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

#[cfg(unix)]
fn make_writable(path: &Path, metadata: &fs::Metadata) {
    use std::os::unix::fs::PermissionsExt;
    if !metadata.file_type().is_dir() {
        return;
    }
    let mode = metadata.permissions().mode();
    if mode & 0o700 != 0o700 {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o700));
    }
}

#[cfg(not(any(windows, unix)))]
fn make_writable(_path: &Path, _metadata: &fs::Metadata) {}

#[cfg(test)]
pub(crate) struct ScratchDir(PathBuf);

#[cfg(test)]
impl ScratchDir {
    pub(crate) fn new(relative_parent: &str, prefix: &str) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join(relative_parent)
            .join(format!(
                "{prefix}{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
        fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }
}

#[cfg(test)]
impl std::ops::Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl AsRef<Path> for ScratchDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(error) = remove_test_tree(&self.0) {
            if std::thread::panicking() {
                eprintln!(
                    "failed to remove disposable test directory {}: {error}",
                    self.0.display()
                );
            } else {
                panic!(
                    "failed to remove disposable test directory {}: {error}",
                    self.0.display()
                );
            }
        }
    }
}

#[cfg(test)]
mod scratch_tests {
    use super::*;

    #[test]
    fn scratch_dir_removes_nested_readonly_files_on_drop() {
        let path = {
            let dir = ScratchDir::new("output/xtask-tests", "scratch-");
            let nested = dir.join(".git/objects/aa");
            fs::create_dir_all(&nested).unwrap();
            let object = nested.join("object");
            fs::write(&object, b"readonly object").unwrap();
            let mut permissions = fs::metadata(&object).unwrap().permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&object, permissions).unwrap();
            dir.to_path_buf()
        };
        assert!(!path.exists(), "scratch dir survived drop: {path:?}");
    }

    #[test]
    fn scratch_dir_cleans_up_during_panic() {
        let mut recorded = PathBuf::new();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let dir = ScratchDir::new("output/xtask-tests", "scratch-panic-");
            let nested = dir.join(".git/objects/bb");
            fs::create_dir_all(&nested).unwrap();
            let object = nested.join("object");
            fs::write(&object, b"readonly object").unwrap();
            let mut permissions = fs::metadata(&object).unwrap().permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&object, permissions).unwrap();
            recorded = dir.to_path_buf();
            panic!("simulated test failure");
        }));
        assert!(panicked.is_err());
        assert!(
            !recorded.exists(),
            "scratch dir survived panic: {recorded:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn scratch_dir_repairs_non_traversable_dirs_without_touching_symlink_targets() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let outer = ScratchDir::new("output/xtask-tests", "scratch-outer-");
        let target = outer.join("external");
        fs::write(&target, b"keep permissions").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o400)).unwrap();

        let inner_path = {
            let inner = ScratchDir::new("output/xtask-tests", "scratch-inner-");
            let locked = inner.join("locked");
            fs::create_dir_all(&locked).unwrap();
            fs::write(locked.join("file"), b"data").unwrap();
            symlink(&target, inner.join("link")).unwrap();
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            inner.to_path_buf()
        };

        assert!(!inner_path.exists(), "inner scratch dir survived drop");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o400
        );
    }
}
