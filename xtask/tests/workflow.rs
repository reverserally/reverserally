//! Exercise the actual Rust runner and Cargo in disposable, asset-free checkouts.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    base: PathBuf,
    root: PathBuf,
    target: PathBuf,
    build: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let base = repository.join("output/xtask-tests").join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = base.join("repo with spaces");
        for name in [
            "src/bin/reverserally-server",
            "crates/net/src/eos_probe",
            ".cargo",
            "settings",
            "resources",
            "assets/tracks",
        ] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        for name in [
            "build.rs",
            "crates/net/src/eos_probe/config.rs",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            ".cargo/worktree-rustc.rs",
            "resources/app-icon.ico",
            "settings/default-settings.json",
            "settings/default-profiles.json",
        ] {
            fs::copy(repository.join(name), root.join(name)).unwrap();
        }
        // These disposable games have no add-on docs or server to embed them in.
        fs::write(
            root.join("src/bin/reverserally-server/guide.rs"),
            "pub fn generate() {}",
        )
        .unwrap();
        fs::write(
            root.join("Cargo.toml"),
            r#"[package]
name = "reverserally-game"
version = "0.0.0"
edition = "2024"
[workspace]
[build-dependencies]
anyhow = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sha2 = "0.10.9"
winresource = "=0.1.34"

# These disposable binaries exercise packaging and launch, so skip symbols
# and optimization while retaining separate development and release builds.
[profile.dev]
debug = 0
incremental = false

[profile.release]
opt-level = 0
debug = 0
"#,
        )
        .unwrap();
        fs::write(root.join("notes.txt"), "tracked documentation").unwrap();
        fs::write(
            root.join("assets/tracks/default.trk"),
            b"curated track fixture",
        )
        .unwrap();
        fs::write(
            root.join("src/main.rs"),
            r#"
fn main() {
    println!("LAUNCHED:{}:source-v1", env!("GAME_GIT_REVISION"));
    println!("SOURCE_ID:{}", env!("GAME_SOURCE_ID"));
    println!("CWD:{}", std::env::current_dir().unwrap().display());
    println!("ASSET_ROOT:{}", std::env::var("REVERSERALLY_EXTERNAL_ASSETS").unwrap_or_default());
    for arg in std::env::args().skip(1) { println!("ARG:{arg}"); }
    if std::env::args().any(|arg| arg == "--fail") { std::process::exit(23); }
}
"#,
        )
        .unwrap();
        fs::write(
            root.join("src/bin/helper.rs"),
            "compile_error!(\"launcher must build only the game\"); fn main() {}",
        )
        .unwrap();
        fs::write(
            root.join("src/bin/native-default-benchmark.rs"),
            r#"
fn main() {
    println!("BENCHMARK_CWD:{}", std::env::current_dir().unwrap().display());
    for arg in std::env::args().skip(1) { println!("BENCHMARK_ARG:{arg}"); }
    if std::env::args().any(|arg| arg == "--fail") { std::process::exit(23); }
}
"#,
        )
        .unwrap();
        let fixture = Self {
            target: base.join("custom target"),
            build: dependency_build(repository),
            base,
            root,
        };
        fixture.git(&["init", "-q", "--initial-branch=launcher-test"]);
        fixture.git(&["config", "user.name", "Launcher fixture"]);
        fixture.git(&["config", "user.email", "launcher-fixture@example.invalid"]);
        fixture.git(&["config", "commit.gpgsign", "false"]);
        // The shared runner can bootstrap another checkout without Cargo first.
        xtask::bootstrap(&fixture.root).unwrap();
        let mut cargo = fixture.command(env!("CARGO"), &fixture.root);
        cargo.args(["generate-lockfile", "--offline"]);
        success(cargo.output().unwrap());
        // A fresh invocation must also recreate missing wrapper files itself.
        fs::remove_file(
            fixture
                .root
                .join(format!(".tools/worktree_rustc{}", env::consts::EXE_SUFFIX)),
        )
        .unwrap();
        fs::remove_file(fixture.root.join(".tools/worktree-rustc.source")).unwrap();
        fixture.git(&["add", "--all"]);
        fixture.git(&["commit", "-qm", "initial"]);
        fixture
    }
}

/// Each test (named by its libtest thread) keeps its fixture dependencies compiled
/// between runs, so only the fixture crate rebuilds. Tests sharing a name would only
/// serialize on Cargo's lock. The fixture crate's units hash the disposable checkout
/// path and are never reused; remove earlier runs' copies to keep this bounded.
fn dependency_build(repository: &Path) -> PathBuf {
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("unnamed").replace("::", "-");
    let build = repository
        .join("output/xtask-tests/dependencies")
        .join(test);
    for profile in fs::read_dir(&build).into_iter().flatten().flatten() {
        for kind in fs::read_dir(profile.path()).into_iter().flatten().flatten() {
            for unit in fs::read_dir(kind.path()).into_iter().flatten().flatten() {
                let name = unit.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("reverserally-game-") || name.starts_with("reverserally_game-")
                {
                    let path = unit.path();
                    let _ = if path.is_dir() {
                        fs::remove_dir_all(path)
                    } else {
                        fs::remove_file(path)
                    };
                }
            }
        }
    }
    build
}

impl Drop for Fixture {
    // Keep disposable checkouts and targets only as failure evidence, minus
    // `.git` so a failed run never leaves a nested repository in the worktree.
    fn drop(&mut self) {
        if std::thread::panicking() {
            let git = self.root.join(".git");
            if let Err(error) = xtask::remove_test_tree(&git) {
                eprintln!(
                    "failed to remove nested test repository {}: {error}",
                    git.display()
                );
            }
        } else if let Err(error) = xtask::remove_test_tree(&self.base) {
            panic!(
                "failed to remove disposable test directory {}: {error}",
                self.base.display()
            );
        }
    }
}

impl Fixture {
    fn command(&self, program: impl AsRef<std::ffi::OsStr>, caller: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(caller)
            .env("CARGO_BUILD_BUILD_DIR", &self.build)
            .env("CARGO_TARGET_DIR", &self.target)
            .env_remove("REVERSERALLY_EXTERNAL_ASSETS")
            .env_remove("REVERSERALLY_EOS_CONFIG")
            .env_remove("REVERSERALLY_MACOS_SIGNING_IDENTITY");
        let slot = env::var("GIT_CONFIG_COUNT")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        command
            .env("GIT_CONFIG_COUNT", (slot + 1).to_string())
            .env(format!("GIT_CONFIG_KEY_{slot}"), "safe.directory")
            .env(format!("GIT_CONFIG_VALUE_{slot}"), &self.root);
        command
    }

    fn runner(&self, root: &Path, caller: &Path, args: &[&str]) -> Command {
        let mut command = self.command(env!("CARGO_BIN_EXE_xtask"), caller);
        command.arg("--repository").arg(root).args(args);
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let mut git = self.command("git", &self.root);
        git.args(args);
        success(git.output().unwrap()).trim().to_owned()
    }

    fn launch(
        &self,
        name: &str,
        root: &Path,
        caller: &Path,
        args: &[&str],
        rebuild: impl Into<Option<bool>>,
        expected: &str,
    ) -> String {
        let output = self.runner(root, caller, args).output().unwrap();
        let text = log(&output);
        fs::write(self.base.join(format!("{name}.log")), &text).unwrap();
        assert!(output.status.success(), "{name}: {text}");
        assert!(
            text.contains(&format!("LAUNCHED:{expected}")),
            "{name}: {text}"
        );
        if let Some(rebuild) = rebuild.into() {
            assert_eq!(
                text.contains("Compiling reverserally-game"),
                rebuild,
                "{name}: {text}"
            );
        }
        let cwd = text
            .lines()
            .find_map(|line| line.strip_prefix("CWD:"))
            .unwrap();
        assert_eq!(
            Path::new(cwd).canonicalize().unwrap(),
            caller.canonicalize().unwrap()
        );
        text
    }

    fn standard_launch(&self, name: &str, rebuild: bool, expected: &str) -> String {
        self.launch(
            name,
            &self.root,
            &self.root,
            &["run", "--", "--version"],
            rebuild,
            expected,
        )
    }

    fn export(&self, name: &str) -> PathBuf {
        let root = self.base.join(name);
        for directory in [
            "src/bin/reverserally-server",
            "crates/net/src/eos_probe",
            ".cargo",
            "settings",
            "resources",
            "assets/tracks",
        ] {
            fs::create_dir_all(root.join(directory)).unwrap();
        }
        for name in [
            "build.rs",
            "crates/net/src/eos_probe/config.rs",
            "rust-toolchain.toml",
            "Cargo.toml",
            "Cargo.lock",
            "src/main.rs",
            "src/bin/reverserally-server/guide.rs",
            ".cargo/config.toml",
            ".cargo/worktree-rustc.rs",
            "resources/app-icon.ico",
            "settings/default-settings.json",
            "settings/default-profiles.json",
            "assets/tracks/default.trk",
        ] {
            fs::copy(self.root.join(name), root.join(name)).unwrap();
        }
        root
    }
}

/// Also covers `cargo xtask benchmark`, which reuses the release dependencies
/// that this test's `build --release` compiles.
#[test]
fn dist_packages_without_development_content_and_benchmark_reuses_its_release_build() {
    let fixture = Fixture::new();
    let launcher_main = fs::read(fixture.root.join("src/main.rs")).unwrap();
    fs::write(fixture.root.join("src/main.rs"), r#"fn main() { std::fs::write("embedded-test.json", include_bytes!(concat!(env!("OUT_DIR"), "/eos-player.json"))).unwrap(); std::fs::write("embedded-feed.txt", option_env!("GAME_UPDATE_FEED").unwrap_or("")).unwrap(); }
"#).unwrap();
    let manifest = fs::read_to_string(fixture.root.join("Cargo.toml")).unwrap();
    fs::write(
        fixture.root.join("Cargo.toml"),
        format!(
            r#"{manifest}
[features]
default = ["graphics"]
graphics = []
[profile.dist]
inherits = "release"
[profile.dist-server]
inherits = "dist"
"#
        ),
    )
    .unwrap();
    fs::create_dir_all(fixture.root.join("third_party/eos/SDK/Bin")).unwrap();
    fs::create_dir_all(fixture.root.join("third_party/eos/ThirdPartyNotices")).unwrap();
    fs::create_dir_all(fixture.root.join(".eos")).unwrap();
    fs::write(
        fixture.root.join(".eos/config.json"),
        "development credentials must not be selected automatically",
    )
    .unwrap();
    let mut player = serde_json::json!({"product_id":"fixture", "sandbox_id":"fixture", "deployment_id":"fixture", "client_id":"fixture", "client_secret":"distribution-fixture-secret"});
    let config = fixture.root.join("distribution-player.json");
    fs::create_dir_all(fixture.root.join("assets/terrain-tools")).unwrap();
    fs::write(
        fixture.root.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='invalid",
    )
    .unwrap();
    fs::write(
        fixture.root.join("src/bin/reverserally-server.rs"),
        r#"#[cfg(feature = "graphics")]
compile_error!("the server must build separately without graphics");
fn main() {}"#,
    )
    .unwrap();
    fs::write(
        fixture.root.join("src/bin/native-package.rs"),
        r#"
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    for arg in &args { println!("PACKAGE_ARG:{}", arg.to_string_lossy()); }
    let output = args.windows(2).find(|args| args[0] == "--out").unwrap();
    if output[1].to_string_lossy().ends_with("failure") { std::process::exit(23); }
    std::fs::create_dir(&output[1]).unwrap();
    std::fs::write(std::path::Path::new(&output[1]).join("marker"), b"package fixture").unwrap();
    let binary = args.windows(2).find(|args| args[0] == "--binary").unwrap();
    std::fs::copy(&binary[1], std::path::Path::new(&output[1]).join(format!("game{}", std::env::consts::EXE_SUFFIX))).unwrap();
}
"#,
    )
    .unwrap();
    let feed = "https://downloads.example.org/prefix/updates/";
    let public = "https://reverserally.dev/updates/";
    for (secret, output) in [
        ("distribution-fixture-secret", Some("output/test dist")),
        ("updated-distribution-fixture-secret", None),
    ] {
        player["client_secret"] = serde_json::json!(secret);
        fs::write(&config, serde_json::to_vec(&player).unwrap()).unwrap();
        let mut options = vec!["dist", "--eos-config", "distribution-player.json"];
        if let Some(path) = output {
            options.extend([
                "--out",
                path,
                "--update-feed",
                public,
                "--update-feed",
                feed,
            ]);
        }
        let text = success(
            fixture
                .runner(&fixture.root, &fixture.base, &options)
                .output()
                .unwrap(),
        );
        let package = fixture.root.join(output.unwrap_or("output/dist"));
        let args: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("PACKAGE_ARG:"))
            .collect();
        let mut expected_args = vec![
            (
                "--binary",
                fixture
                    .target
                    .join("dist")
                    .join(format!("reverserally-game{}", env::consts::EXE_SUFFIX)),
            ),
            (
                "--server",
                fixture
                    .target
                    .join("dist-server")
                    .join(format!("reverserally-server{}", env::consts::EXE_SUFFIX)),
            ),
            ("--out", package.clone()),
            ("--dist-assets", fixture.root.join("assets")),
            ("--eos-sdk", fixture.root.join("third_party/eos")),
        ];
        let terrain = cfg!(any(
            all(target_os = "windows", target_arch = "x86_64"),
            all(
                target_os = "macos",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ),
            all(target_os = "linux", target_arch = "x86_64")
        ));
        if terrain {
            expected_args.push(("--terrain-tools", fixture.root.join("assets/terrain-tools")));
        }
        assert!(!args.contains(&"--eos-config"));
        assert_eq!(args.len(), expected_args.len() * 2);
        for (flag, expected) in expected_args {
            let position = args.iter().position(|arg| *arg == flag).unwrap();
            assert_eq!(
                Path::new(args[position + 1]).canonicalize().unwrap(),
                expected.canonicalize().unwrap()
            );
        }
        assert!(!text.contains("LAUNCHED:"));
        assert!(!fixture.target.join("dist/assets").exists());
        assert!(!fixture.target.join("dist/settings").exists());
        success(
            fixture
                .command(
                    package.join(format!("game{}", env::consts::EXE_SUFFIX)),
                    &fixture.base,
                )
                .output()
                .unwrap(),
        );
        let embedded: serde_json::Value =
            serde_json::from_slice(&fs::read(fixture.base.join("embedded-test.json")).unwrap())
                .unwrap();
        assert_eq!(embedded["client_secret"], secret);
        assert_eq!(
            fs::read_to_string(fixture.base.join("embedded-feed.txt")).unwrap(),
            if output.is_some() {
                format!("{public} {feed}")
            } else {
                String::new()
            }
        );
    }
    success(
        fixture
            .runner(&fixture.root, &fixture.base, &["build", "--release"])
            .env("REVERSERALLY_EOS_CONFIG", &config)
            .env("REVERSERALLY_UPDATE_FEED", feed)
            .output()
            .unwrap(),
    );
    success(
        fixture
            .command(
                fixture
                    .target
                    .join("release")
                    .join(format!("reverserally-game{}", env::consts::EXE_SUFFIX)),
                &fixture.base,
            )
            .output()
            .unwrap(),
    );
    assert!(
        fs::read(fixture.base.join("embedded-test.json"))
            .unwrap()
            .is_empty()
    );
    assert!(
        fs::read(fixture.base.join("embedded-feed.txt"))
            .unwrap()
            .is_empty()
    );
    for invalid in [
        b"invalid-sensitive-fixture".to_vec(),
        serde_json::to_vec(&serde_json::json!({"product_id":"fixture", "sandbox_id":"fixture", "deployment_id":"fixture", "client_id":"fixture", "client_secret":"fixture-secret", "developer_auth":{"address":"127.0.0.1:6547", "credential":"private-fixture"}})).unwrap(),
        vec![b' '; 16_385],
    ] {
        fs::write(fixture.root.join("invalid-config.json"), invalid).unwrap();
        let result = fixture.runner(&fixture.root, &fixture.base, &["dist", "--eos-config", "invalid-config.json", "--out", "output/invalid-config"]).output().unwrap();
        assert!(!result.status.success());
        assert!(!log(&result).contains("Compiling reverserally-game"));
        assert!(!log(&result).contains("invalid-sensitive-fixture"));
        assert!(!log(&result).contains("private-fixture"));
        assert!(!fixture.root.join("output/invalid-config").exists());
    }
    let result = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &[
                "dist",
                "--out",
                "output/failure",
                "--eos-config",
                "distribution-player.json",
            ],
        )
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(23), "{}", log(&result));
    for args in [
        vec!["dist"],
        vec!["dist", "--out"],
        vec!["dist", "--out", ""],
        vec!["dist", "--release"],
        vec!["dist", "--out", "a", "--out", "b"],
        vec!["dist", "--eos-config"],
        vec!["dist", "--eos-config", "--out", "missing-config"],
        vec!["dist", "--eos-config", "a", "--eos-config", "b"],
        vec!["dist", "--out", "output/no-implicit-development-config"],
    ] {
        let result = fixture
            .runner(&fixture.root, &fixture.base, &args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{}", log(&result));
        assert!(!log(&result).contains("PACKAGE_ARG:"));
        assert!(!log(&result).contains("Compiling reverserally-game"));
    }
    assert!(
        !fixture
            .root
            .join("output/no-implicit-development-config")
            .exists()
    );
    fs::write(
        fixture.root.join("src/main.rs"),
        "compile_error!(\"failed distribution build\"); fn main() {}",
    )
    .unwrap();
    let result = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &[
                "dist",
                "--out",
                "output/build failure",
                "--eos-config",
                "distribution-player.json",
            ],
        )
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(101), "{}", log(&result));
    assert!(!log(&result).contains("PACKAGE_ARG:"));
    assert!(!fixture.root.join("output/build failure").exists());

    // Folded benchmark test: `cargo xtask benchmark` builds both release binaries
    // with the release dependencies compiled above. The launcher fixture's game
    // reports a launch, which shows that the benchmark never runs it.
    fs::write(fixture.root.join("src/main.rs"), launcher_main).unwrap();
    let arguments = [
        "benchmark",
        "--",
        "--label",
        "spaces Unicode å quotes \" $HOME; &",
        "",
        "--baseline",
        "relative baseline.json",
        "--game",
        "a different game.exe",
        "trailing\\",
    ];
    let mut command = fixture.runner(&fixture.root, &fixture.base, &arguments);
    // The native helper's explicit asset override must remain able to skip .env.
    fs::write(
        fixture.root.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='invalid",
    )
    .unwrap();
    command.args(["--asset-root", "explicit assets"]);
    let output = command.output().unwrap();
    let text = success(output);
    assert_eq!(
        fs::read(fixture.target.join("release/assets/tracks/default.trk")).unwrap(),
        b"curated track fixture"
    );
    fs::write(fixture.base.join("benchmark.log"), &text).unwrap();
    let cwd = text
        .lines()
        .find_map(|line| line.strip_prefix("BENCHMARK_CWD:"))
        .unwrap();
    assert_eq!(
        Path::new(cwd).canonicalize().unwrap(),
        fixture.root.canonicalize().unwrap()
    );
    let actual: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("BENCHMARK_ARG:"))
        .collect();
    let expected: Vec<_> = arguments[2..]
        .iter()
        .copied()
        .chain(["--asset-root", "explicit assets"])
        .collect();
    assert_eq!(actual, expected);
    assert!(!text.contains("LAUNCHED:"), "{text}");
    for name in ["reverserally-game", "native-default-benchmark"] {
        assert!(
            fixture
                .target
                .join("release")
                .join(format!("{name}{}", env::consts::EXE_SUFFIX))
                .is_file()
        );
    }
    let output = fixture
        .runner(&fixture.root, &fixture.base, &["benchmark", "--", "--fail"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(23), "{}", log(&output));
    let output = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &["benchmark", "--label", "invalid"],
        )
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", log(&output));
    assert!(!log(&output).contains("BENCHMARK_CWD:"));
    for name in ["src/main.rs", "src/bin/native-default-benchmark.rs"] {
        let source = fixture.root.join(name);
        let original = fs::read(&source).unwrap();
        fs::write(
            &source,
            "compile_error!(\"failed benchmark build\"); fn main() {}",
        )
        .unwrap();
        let output = fixture
            .runner(&fixture.root, &fixture.base, &["benchmark", "--", "--help"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(101), "{}", log(&output));
        assert!(!log(&output).contains("BENCHMARK_CWD:"));
        fs::write(&source, original).unwrap();
    }
}

fn log(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}
fn success(output: Output) -> String {
    assert!(output.status.success(), "{}", log(&output));
    String::from_utf8(output.stdout).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn workspace_cache_reuses_unchanged_tests_and_rebuilds_older_changed_inputs() {
    let mut fixture = Fixture::new();
    let root = &fixture.root;
    fixture.target = root.join("target");
    fixture.build = fixture.target.join("ci-build");
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/scripts/test-workspace-cache.sh");
    let cache = |action: &str, matched: &str| {
        success(
            fixture
                .command("bash", root)
                .arg(&script)
                .arg(action)
                .env("WORKSPACE_CACHE_KEY", matched)
                .output()
                .unwrap(),
        );
    };
    let archive = |name: &str| {
        let output = fixture
            .runner(root, root, &["test", "--archive", name])
            .env("CARGO_INCREMENTAL", "0")
            .output()
            .unwrap();
        let text = log(&output);
        success(output);
        text
    };

    // Keep the real wrapper and nextest archive path, with no registry dependencies.
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "reverserally-game"
version = "0.0.0"
edition = "2024"
autobins = false
build = false
[workspace]
members = ["crates/*"]
default-members = [".", "crates/*"]
[dependencies]
reverserally-engine = { path = "crates/engine" }
reverserally-menu = { path = "crates/menu" }
"#,
    )
    .unwrap();
    for name in ["engine", "menu", "net", "render"] {
        let dir = root.join("crates").join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        let manifest = format!(
            "[package]\nname = \"reverserally-{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"
        );
        fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    }
    let unchanged = root.join("crates/net/src/lib.rs");
    let source = root.join("crates/engine/src/lib.rs");
    let data = root.join("menu title.txt");
    fs::write(&unchanged, "#[test] fn still_runs() {}").unwrap();
    fs::write(
        root.join("crates/net/build.rs"),
        r#"fn main() { println!("cargo:rerun-if-changed=build.rs"); }"#,
    )
    .unwrap();
    fs::write(root.join("crates/render/src/lib.rs"), "").unwrap();
    let added = root.join("crates/render/src/new.rs");
    fs::write(&added, "// not in the old dep-info").unwrap();
    fs::write(&source, "pub const N: u32 = 1;").unwrap();
    fs::write(&data, "branch").unwrap();
    fs::write(
        root.join("crates/menu/src/lib.rs"),
        r#"pub const TITLE: &str = include_str!("../../../menu title.txt");"#,
    )
    .unwrap();
    fs::write(
        root.join("src/lib.rs"),
        r#"
#[test] fn linked_values() {
    assert_eq!(reverserally_engine::N, 1);
    assert_eq!(reverserally_menu::TITLE, "branch");
}
"#,
    )
    .unwrap();
    success(
        fixture
            .command(env!("CARGO"), root)
            .args(["generate-lockfile", "--offline"])
            .output()
            .unwrap(),
    );
    fixture.git(&["add", "--all"]);
    fixture.git(&["commit", "-qm", "older branch"]);
    fs::remove_file(added).unwrap();
    fs::write(&source, "pub const N: u32 = 2;").unwrap();
    fs::write(&data, "cached").unwrap();
    fixture.git(&["commit", "-qam", "main"]);
    cache("prepare", "");
    let first = archive("output/main.tar.zst");
    assert!(first.contains("Compiling reverserally-net"), "{first}");
    cache("collect", "");

    // Restore only the snapshot. Give the identical file a fresh checkout time
    // and both changed files times older than every artifact in the cache.
    fs::rename(&fixture.target, fixture.base.join("old target")).unwrap();
    fs::create_dir(&fixture.target).unwrap();
    fs::rename(
        fixture.base.join("old target/test-workspace"),
        fixture.target.join("test-workspace"),
    )
    .unwrap();
    fixture.git(&["checkout", "-q", "--detach", "HEAD^"]);
    fs::write(&unchanged, fs::read(&unchanged).unwrap()).unwrap();
    for file in [source, data] {
        fs::File::open(file)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();
    }
    cache("prepare", "main");
    let second = archive("output/branch.tar.zst");
    assert!(!second.contains("Compiling reverserally-net"), "{second}");
    for name in ["engine", "menu", "render", "game"] {
        assert!(
            second.contains(&format!("Compiling reverserally-{name}")),
            "{second}"
        );
    }
    success(
        fixture
            .runner(
                root,
                root,
                &["test", "--from-archive", "output/branch.tar.zst"],
            )
            .output()
            .unwrap(),
    );
}

/// Also covers a selected helper binary (the EOS probe), which shares this
/// fixture's development dependencies.
#[test]
fn native_launcher_and_probe_preserve_build_identity_arguments_assets_and_runtime_files() {
    let fixture = Fixture::new();

    // Folded probe test, part 1: a selected helper builds and runs without the
    // game, its assets or settings. It runs before the game is first built, so
    // the launcher's initial launch below still compiles the game.
    fs::write(
        fixture.root.join("src/bin/native-eos-probe.rs"),
        r#"fn main() {
        println!("PROBE:{}", std::env::args().skip(1).collect::<Vec<_>>().join("|"));
        if std::env::args().any(|arg| arg == "--fail") { std::process::exit(27); }
    }"#,
    )
    .unwrap();
    fs::write(
        fixture.root.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='invalid\n",
    )
    .unwrap();
    let output = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &[
                "run",
                "--bin",
                "native-eos-probe",
                "--",
                "offline",
                "literal $HOME; å",
            ],
        )
        .output()
        .unwrap();
    assert!(success(output).contains("PROBE:offline|literal $HOME; å"));
    assert!(!fixture.target.join("debug/settings").exists());
    assert!(!fixture.target.join("debug/assets").exists());
    let output = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &["build", "--bin=native-eos-probe"],
        )
        .output()
        .unwrap();
    assert!(!success(output).contains("PROBE:"));
    let output = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &["run", "--bin=native-eos-probe", "--", "--fail"],
        )
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(27), "{}", log(&output));
    for args in [
        vec!["run", "--bin"],
        vec!["run", "--bin="],
        vec!["run", "--bin", "helper", "--bin", "native-eos-probe"],
        vec!["run", "--bins"],
        vec!["build", "--example=helper"],
    ] {
        let output = fixture
            .runner(&fixture.root, &fixture.base, &args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{}", log(&output));
        assert!(!log(&output).contains("PROBE:"));
    }
    fs::write(
        fixture.root.join(".env"),
        "REVERSERALLY_MACOS_SIGNING_IDENTITY=0000000000000000000000000000000000000000\n",
    )
    .unwrap();
    let output = fixture
        .runner(
            &fixture.root,
            &fixture.base,
            &["run", "--bin", "native-eos-probe"],
        )
        .output()
        .unwrap();
    if cfg!(target_os = "macos") {
        assert!(!output.status.success(), "{}", log(&output));
        assert!(
            log(&output).contains("macOS signing failed"),
            "{}",
            log(&output)
        );
        assert!(!log(&output).contains("PROBE:"));
        let output = fixture
            .runner(
                &fixture.root,
                &fixture.base,
                &["build", "--bin", "native-eos-probe"],
            )
            .output()
            .unwrap();
        assert!(!output.status.success(), "{}", log(&output));
        fs::write(
            fixture.root.join(".env"),
            "REVERSERALLY_MACOS_SIGNING_IDENTITY=-\n",
        )
        .unwrap();
        let output = fixture
            .runner(
                &fixture.root,
                &fixture.base,
                &["run", "--bin", "native-eos-probe"],
            )
            .output()
            .unwrap();
        assert!(
            !output.status.success() && log(&output).contains("40-digit SHA-1"),
            "{}",
            log(&output)
        );
    } else {
        assert!(success(output).contains("PROBE:"));
    }
    fs::remove_file(fixture.root.join(".env")).unwrap();

    let mut revision = fixture.git(&["rev-parse", "--short=7", "HEAD"]);
    let source_id = |output: &str| {
        output
            .lines()
            .find_map(|line| line.strip_prefix("SOURCE_ID:"))
            .unwrap()
            .to_owned()
    };
    let original_id =
        source_id(&fixture.standard_launch("initial", true, &format!("{revision}:source-v1")));
    fixture.standard_launch("unchanged", false, &format!("{revision}:source-v1"));

    // Folded probe test, part 2: the configured signing identity also protects
    // game launches, while other helpers ignore it.
    fs::write(
        fixture.root.join(".env"),
        "REVERSERALLY_MACOS_SIGNING_IDENTITY=0000000000000000000000000000000000000000\n",
    )
    .unwrap();
    let output = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .output()
        .unwrap();
    if cfg!(target_os = "macos") {
        assert!(!output.status.success(), "{}", log(&output));
        assert!(
            log(&output).contains("macOS signing failed"),
            "{}",
            log(&output)
        );
        assert!(!log(&output).contains("LAUNCHED:"));
    } else {
        assert!(success(output).contains("LAUNCHED:"));
    }
    success(
        fixture
            .runner(
                &fixture.root,
                &fixture.root,
                &["build", "--bin", "native-default-benchmark"],
            )
            .output()
            .unwrap(),
    );
    fs::remove_file(fixture.root.join(".env")).unwrap();

    let settings = fixture.target.join("debug/settings/settings.json");
    let track = fixture.target.join("debug/assets/tracks/default.trk");
    assert_eq!(fs::read(&track).unwrap(), b"curated track fixture");
    fs::write(&track, b"saved user track records").unwrap();
    fs::create_dir_all(fixture.root.join("assets/cars/extra")).unwrap();
    fs::create_dir_all(fixture.root.join("assets/tracks/extra/empty")).unwrap();
    fs::write(
        fixture.root.join("assets/cars/extra/Cars.car"),
        b"new car pack",
    )
    .unwrap();
    fs::write(
        fixture.root.join("assets/tracks/extra/new.trk"),
        b"new track",
    )
    .unwrap();
    fs::write(
        fixture.root.join("assets/tracks/extra/notes.txt"),
        b"new metadata",
    )
    .unwrap();
    fixture.standard_launch(
        "new-assets-without-manifest",
        false,
        &format!("{revision}:source-v1"),
    );
    assert_eq!(
        fs::read(fixture.target.join("debug/assets/cars/extra/Cars.car")).unwrap(),
        b"new car pack"
    );
    assert_eq!(
        fs::read(fixture.target.join("debug/assets/tracks/extra/new.trk")).unwrap(),
        b"new track"
    );
    assert_eq!(
        fs::read(fixture.target.join("debug/assets/tracks/extra/notes.txt")).unwrap(),
        b"new metadata"
    );
    assert!(
        fixture
            .target
            .join("debug/assets/tracks/extra/empty")
            .is_dir()
    );
    let profile = fixture
        .target
        .join("debug/settings/profiles/default-01.json");
    assert_eq!(
        fs::read(&settings).unwrap(),
        fs::read(fixture.root.join("settings/default-settings.json")).unwrap()
    );
    let seeded: serde_json::Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
    assert_eq!(seeded["name"], "Player");
    fs::write(&settings, "preserved user settings").unwrap();
    fs::write(&profile, "preserved user profile").unwrap();
    for directory in [
        "replays",
        "assets/cars",
        "assets/tracks",
        "assets/sounds",
        "assets/palettes",
    ] {
        fs::write(
            fixture
                .target
                .join("debug")
                .join(directory)
                .join("preserve.txt"),
            "local content",
        )
        .unwrap();
    }
    fixture.launch(
        "release",
        &fixture.root,
        &fixture.root,
        &["run", "--release", "--", "--version"],
        true,
        &format!("{revision}:source-v1"),
    );
    assert!(
        fixture
            .target
            .join(format!(
                "release/reverserally-game{}",
                env::consts::EXE_SUFFIX
            ))
            .is_file()
    );
    fixture.standard_launch(
        "development-after-release",
        false,
        &format!("{revision}:source-v1"),
    );
    assert_eq!(fs::read(&track).unwrap(), b"saved user track records");
    assert_eq!(
        fs::read(fixture.target.join("release/assets/tracks/default.trk")).unwrap(),
        b"curated track fixture"
    );
    let failed = fixture
        .runner(&fixture.root, &fixture.root, &["run", "--", "--fail"])
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(23), "{}", log(&failed));

    fs::write(
        fixture.root.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='asset collection with spaces'\n",
    )
    .unwrap();
    let text = fixture.standard_launch("dotenv-default", false, &format!("{revision}:source-v1"));
    let asset_root = text
        .lines()
        .find_map(|line| line.strip_prefix("ASSET_ROOT:"))
        .unwrap();
    assert_eq!(
        Path::new(asset_root),
        fixture
            .root
            .canonicalize()
            .unwrap()
            .join("asset collection with spaces")
    );
    fs::write(
        fixture.root.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='unterminated",
    )
    .unwrap();
    let overridden = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .env("REVERSERALLY_EXTERNAL_ASSETS", "explicit override")
        .output()
        .unwrap();
    assert!(success(overridden).contains("ASSET_ROOT:explicit override"));
    let invalid = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .output()
        .unwrap();
    assert!(!invalid.status.success() && !log(&invalid).contains("LAUNCHED:"));
    fs::remove_file(fixture.root.join(".env")).unwrap();
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "preserved user settings"
    );
    assert_eq!(
        fs::read_to_string(&profile).unwrap(),
        "preserved user profile"
    );
    for directory in [
        "replays",
        "assets/cars",
        "assets/tracks",
        "assets/sounds",
        "assets/palettes",
    ] {
        assert_eq!(
            fs::read_to_string(
                fixture
                    .target
                    .join("debug")
                    .join(directory)
                    .join("preserve.txt")
            )
            .unwrap(),
            "local content"
        );
    }
    fs::remove_file(&settings).unwrap();
    fs::remove_file(&profile).unwrap();
    fixture.standard_launch("missing-settings", false, &format!("{revision}:source-v1"));
    assert!(settings.is_file());
    assert!(!profile.exists(), "Deleted profile was recreated");

    let mut paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap()).collect();
    paths.push(fixture.base.clone());
    let path_only = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .env("PATH", env::join_paths(paths).unwrap())
        .output()
        .unwrap();
    assert!(!log(&path_only).contains("Compiling reverserally-game"));
    success(path_only);
    fixture.git(&["update-ref", "refs/remotes/fixture/unrelated", "HEAD"]);
    fixture.standard_launch("unrelated-ref", false, &format!("{revision}:source-v1"));
    fixture.git(&["commit", "--allow-empty", "-qm", "next"]);
    revision = fixture.git(&["rev-parse", "--short=7", "HEAD"]);
    fixture.standard_launch("current-ref", true, &format!("{revision}:source-v1"));
    fixture.git(&["pack-refs", "--all", "--prune"]);
    fixture.standard_launch("packed-ref", true, &format!("{revision}:source-v1"));
    fixture.standard_launch("packed-unchanged", false, &format!("{revision}:source-v1"));
    fixture.git(&["commit", "--allow-empty", "-qm", "after-pack"]);
    revision = fixture.git(&["rev-parse", "--short=7", "HEAD"]);
    fixture.standard_launch("loose-ref-created", true, &format!("{revision}:source-v1"));
    fixture.git(&["checkout", "-q", "--detach", "HEAD"]);
    fixture.standard_launch("detached", true, &format!("{revision}:source-v1"));
    fixture.git(&["commit", "--allow-empty", "-qm", "detached-change"]);
    revision = fixture.git(&["rev-parse", "--short=7", "HEAD"]);
    fixture.standard_launch("detached-commit", true, &format!("{revision}:source-v1"));
    fs::write(fixture.root.join("notes.txt"), "changed documentation").unwrap();
    assert_eq!(
        original_id,
        source_id(&fixture.standard_launch("dirty-docs", false, &format!("{revision}:source-v1")))
    );
    fixture.git(&["add", "notes.txt"]);
    fixture.standard_launch("staged-docs", false, &format!("{revision}:source-v1"));
    fs::remove_file(fixture.root.join("notes.txt")).unwrap();
    fixture.standard_launch("deleted-docs", false, &format!("{revision}:source-v1"));
    let source_path = fixture.root.join("src/main.rs");
    let source = fs::read_to_string(&source_path)
        .unwrap()
        .replace("source-v1", "source-v2");
    fs::write(&source_path, &source).unwrap();
    let changed_id = source_id(&fixture.standard_launch(
        "source-change",
        true,
        &format!("{revision}:source-v2"),
    ));
    assert_ne!(
        original_id, changed_id,
        "Uncommitted code must change LAN admission identity"
    );
    fs::write(
        &source_path,
        source.replace("\r\n", "\n").replace('\n', "\r\n"),
    )
    .unwrap();
    assert_eq!(
        changed_id,
        source_id(&fixture.standard_launch(
            "windows-line-endings",
            true,
            &format!("{revision}:source-v2")
        ))
    );
    fs::write(
        fixture.root.join("src/pending.rs"),
        "// Untracked source is part of the identity\n",
    )
    .unwrap();
    assert_ne!(
        changed_id,
        source_id(&fixture.standard_launch(
            "untracked-source",
            true,
            &format!("{revision}:source-v2")
        ))
    );
    fs::remove_file(fixture.root.join("src/pending.rs")).unwrap();
    fs::write(&source_path, &source).unwrap();
    assert_eq!(
        changed_id,
        source_id(&fixture.standard_launch(
            "source-restored",
            true,
            &format!("{revision}:source-v2")
        ))
    );
    fixture.git(&["add", "src/main.rs"]);
    fixture.standard_launch("staged-source", false, &format!("{revision}:source-v2"));
    fs::write(
        &source_path,
        format!("{source}\ncompile_error!(\"intentional fixture failure\");\n"),
    )
    .unwrap();
    let invalid = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(101), "{}", log(&invalid));
    assert!(!log(&invalid).contains("LAUNCHED:"));
    fs::write(&source_path, &source).unwrap();
    fixture.standard_launch("restored-source", true, &format!("{revision}:source-v2"));

    let custom_target = fixture.base.join("explicit target with spaces");
    let mut build = fixture.runner(&fixture.root, &fixture.root, &["build", "--target-dir"]);
    build.arg(&custom_target);
    success(build.output().unwrap());
    assert!(custom_target.join("debug/settings/settings.json").is_file());
    assert!(
        custom_target
            .join("debug/settings/profiles/default-01.json")
            .is_file()
    );
    let caller = fixture.base.join("caller with spaces");
    fs::create_dir(&caller).unwrap();
    let arguments = [
        "relative file.trk",
        "",
        "literal $HOME",
        "literal \"quotes\"",
        "literal &|<>;",
        "Mäkelä track",
        "trailing path\\",
    ];
    let mut command = fixture.runner(&fixture.root, &caller, &["run", "--"]);
    command.args(arguments);
    let text = success(command.output().unwrap());
    let cwd = text
        .lines()
        .find_map(|line| line.strip_prefix("CWD:"))
        .unwrap();
    assert_eq!(
        Path::new(cwd).canonicalize().unwrap(),
        caller.canonicalize().unwrap()
    );
    for arg in arguments {
        assert!(
            text.lines().any(|line| line == format!("ARG:{arg}")),
            "Lost argument {arg:?}: {text}"
        );
    }
    let default_target = fixture
        .runner(&fixture.root, &caller, &["run"])
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .unwrap();
    assert!(success(default_target).contains("source-v2"));
    assert!(
        fixture
            .root
            .join(format!(
                "target/debug/reverserally-game{}",
                env::consts::EXE_SUFFIX
            ))
            .is_file()
    );

    let export = fixture.export("export with spaces");
    let second_export = fixture.export("second export");
    fs::write(
        second_export.join("src/main.rs"),
        source.replace("source-v2", "source-v3"),
    )
    .unwrap();
    fixture.launch(
        "exported-source",
        &export,
        &caller,
        &["run"],
        true,
        "unknown:source-v2",
    );
    fixture.launch(
        "exported-unchanged",
        &export,
        &caller,
        &["run"],
        false,
        "unknown:source-v2",
    );
    fixture.launch(
        "shared-root-switch",
        &second_export,
        &caller,
        &["run"],
        true,
        "unknown:source-v3",
    );
    fixture.launch(
        // Cargo may reuse this checkout's correct artifact when switching back.
        // The source-v2 assertion below still rejects the other export's code.
        "shared-root-switch-back",
        &export,
        &caller,
        &["run"],
        None,
        "unknown:source-v2",
    );
    fixture.launch(
        "shared-root-unchanged",
        &export,
        &caller,
        &["run"],
        false,
        "unknown:source-v2",
    );
    let wrapper_source = fixture.root.join(".cargo/worktree-rustc.rs");
    let wrapper_path = fixture
        .root
        .join(format!(".tools/worktree_rustc{}", env::consts::EXE_SUFFIX));
    let wrapper_bytes = fs::read(&wrapper_path).unwrap();
    let wrapper_text = fs::read_to_string(&wrapper_source).unwrap();
    fs::write(
        &wrapper_source,
        format!("{wrapper_text}\ncompile_error!(\"intentional bootstrap failure\");"),
    )
    .unwrap();
    let failed = fixture
        .runner(&fixture.root, &fixture.root, &["run"])
        .output()
        .unwrap();
    assert!(!failed.status.success() && !log(&failed).contains("LAUNCHED:"));
    assert_eq!(
        fs::read(&wrapper_path).unwrap(),
        wrapper_bytes,
        "Failed bootstrap replaced the working wrapper"
    );
}
