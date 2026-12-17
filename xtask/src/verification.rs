//! Validation plans are deliberately conservative: unknown inputs select everything.
use super::workspace;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    io::{Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub(super) const HELP: &str = "cargo xtask verify [--quick | --affected [--base REF] | --full]\n  [--suite lib|game|native|xtask] [--filter NEXTEST_EXPRESSION]\n  [--features FEATURES] [--dry-run] [--test-threads N] [--top N] [--report NEW_JSON_PATH]\n  [--archive NEW_ARCHIVE | --from-archive ARCHIVE] [--partition NEXTEST_PARTITION]\n  [--targets bins|lib-integration] [--run-ignored only|all] [--no-capture]\nDefault: all delivery checks. --quick/--suite/--filter: focused graphics iteration.\n--affected: conservative changed-input selection; uncertain inputs run everything.\n--archive builds the selected tests into a nextest archive instead of running them;\n--from-archive runs that archive against this checkout without building.\n--targets selects one of two disjoint halves of the test targets.\n--run-ignored only|all also runs the filter's ignored tests (it needs --filter);\n--no-capture streams test output, running tests one at a time.\nUse --dry-run to inspect the selected checks without executing them.";

#[derive(Default, Debug)]
struct Options {
    quick: bool,
    affected: bool,
    full: bool,
    dry_run: bool,
    base: Option<String>,
    suite: Option<String>,
    filter: Option<String>,
    features: Option<String>,
    threads: Option<String>,
    top: usize,
    report: Option<PathBuf>,
    archive: Option<PathBuf>,
    from_archive: Option<PathBuf>,
    partition: Option<String>,
    targets: Option<String>,
    run_ignored: Option<String>,
    no_capture: bool,
}

impl Options {
    fn parse(args: &[OsString]) -> Result<Self> {
        let mut options = Self {
            top: 10,
            ..Self::default()
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let arg = arg.to_str().context("Verification option is not UTF-8")?;
            match arg {
                "--quick" => options.quick = true,
                "--affected" => options.affected = true,
                "--full" => options.full = true,
                "--dry-run" => options.dry_run = true,
                "--no-capture" => options.no_capture = true,
                "--base" | "--suite" | "--filter" | "--features" | "--test-threads" | "--top"
                | "--report" | "--archive" | "--from-archive" | "--partition" | "--targets"
                | "--run-ignored" => {
                    let value = args
                        .next()
                        .with_context(|| format!("{arg} requires a value"))?;
                    let path = match arg {
                        "--report" => Some(&mut options.report),
                        "--archive" => Some(&mut options.archive),
                        "--from-archive" => Some(&mut options.from_archive),
                        _ => None,
                    };
                    if let Some(path) = path {
                        ensure!(!value.is_empty(), "{arg} requires a nonempty value");
                        *path = Some(value.into());
                        continue;
                    }
                    let value = value
                        .to_str()
                        .context("Verification option value is not UTF-8")?;
                    ensure!(!value.is_empty(), "{arg} requires a nonempty value");
                    match arg {
                        "--base" => options.base = Some(value.into()),
                        "--suite" => {
                            ensure!(
                                matches!(value, "lib" | "game" | "native" | "xtask"),
                                "Suite must be lib, game, native or xtask"
                            );
                            options.suite = Some(value.into());
                        }
                        "--filter" => options.filter = Some(value.into()),
                        "--partition" => options.partition = Some(value.into()),
                        "--targets" => {
                            ensure!(
                                matches!(value, "bins" | "lib-integration"),
                                "Targets must be bins or lib-integration"
                            );
                            options.targets = Some(value.into());
                        }
                        "--features" => options.features = Some(value.into()),
                        "--run-ignored" => {
                            ensure!(
                                matches!(value, "only" | "all"),
                                "--run-ignored must be only or all"
                            );
                            options.run_ignored = Some(value.into());
                        }
                        "--test-threads" => {
                            ensure!(
                                value == "num-cpus" || value.parse::<usize>().is_ok_and(|n| n > 0),
                                "Invalid test concurrency"
                            );
                            options.threads = Some(value.into());
                        }
                        "--top" => {
                            options.top = value
                                .parse()
                                .context("--top must be a nonnegative integer")?
                        }
                        _ => unreachable!(),
                    }
                }
                _ => bail!("Unknown verify option {arg:?}; use cargo xtask --help"),
            }
        }
        ensure!(
            !options.full
                || !(options.quick
                    || options.affected
                    || options.suite.is_some()
                    || options.filter.is_some()),
            "--full cannot be combined with focused selection"
        );
        ensure!(
            !options.affected
                || !(options.quick || options.suite.is_some() || options.filter.is_some()),
            "--affected cannot be combined with explicit focused selection"
        );
        ensure!(
            options.base.is_none() || options.affected,
            "--base requires --affected"
        );
        ensure!(
            options.archive.is_none()
                || (options.from_archive.is_none()
                    && options.filter.is_none()
                    && options.partition.is_none()
                    && options.threads.is_none()
                    && options.run_ignored.is_none()
                    && !options.no_capture),
            "--archive only builds tests; filter, partition and run them with --from-archive"
        );
        // Ignored tests are GPU captures, measurements and diagnostics with their
        // own setup; run only the ones a filter names.
        ensure!(
            options.run_ignored.is_none() || options.filter.is_some(),
            "--run-ignored requires --filter naming the ignored tests to run"
        );
        ensure!(
            options.from_archive.is_none()
                || (options.suite.is_none() && options.features.is_none() && !options.affected),
            "--from-archive runs the archived targets; select suites and features with --archive"
        );
        ensure!(
            options.targets.is_none()
                || (options.suite.is_none() && options.from_archive.is_none() && !options.affected),
            "--targets replaces the suite selection; it excludes --suite, --affected and --from-archive"
        );
        Ok(options)
    }
}

#[derive(Debug)]
struct Stage {
    name: &'static str,
    args: Vec<String>,
}

impl Stage {
    fn new(name: &'static str, args: &[&str]) -> Self {
        Self {
            name,
            args: args.iter().map(|arg| (*arg).into()).collect(),
        }
    }
}

#[derive(Debug)]
struct Plan {
    full: bool,
    reasons: Vec<String>,
    paths: Vec<String>,
    stages: Vec<Stage>,
}

fn full_plan() -> Plan {
    Plan {
        full: true,
        reasons: vec!["Complete delivery validation".into()],
        paths: Vec::new(),
        stages: super::CHECKS
            .iter()
            .map(|(name, _, args)| {
                let mut stage = Stage::new(name, args);
                if *name == "headless-check" {
                    let at = stage.args.iter().position(|arg| arg == "lint").unwrap() + 1;
                    let packages = workspace::packages(
                        [workspace::GAME].into_iter().chain(workspace::HEADLESS),
                    );
                    stage
                        .args
                        .splice(at..at, packages.into_iter().map(String::from));
                }
                stage
            })
            .collect(),
    }
}

/// `lib` is the renderer-free libraries; `game` is presentation and the game binary.
fn suite_args(suite: &str) -> Vec<&'static str> {
    let mut args = match suite {
        "lib" => workspace::packages([workspace::GAME].into_iter().chain(workspace::HEADLESS)),
        "game" => workspace::packages([workspace::GAME].into_iter().chain(workspace::PRESENTATION)),
        "native" => return vec!["-p", workspace::GAME, "--test", "native"],
        "xtask" => return vec!["-p", "xtask", "--tests"],
        _ => unreachable!(),
    };
    args.push("--lib");
    if suite == "game" {
        args.extend(["--bin", workspace::GAME]);
    }
    args
}

/// Clippy's targets for a suite: its code as it ships and as its tests build
/// it, with the workspace crates they depend on. Clippy cannot select one
/// target's test build, so `--tests` adds the packages' other test targets:
/// the game suite also lints the game's test-enabled tools and its native
/// integration tests. The lib suite leaves out the game package, whose test
/// targets need the renderer; its library only re-exports and holds no tests.
fn lint_args(suite: &str) -> Vec<&'static str> {
    match suite {
        "lib" => {
            let mut args = workspace::packages(workspace::HEADLESS);
            args.extend(["--lib", "--tests"]);
            args
        }
        "game" => {
            let mut args = suite_args(suite);
            args.push("--tests");
            args
        }
        _ => suite_args(suite),
    }
}

/// Two disjoint halves of `--tests`, so CI can build them on separate runners.
/// Together they equal `--tests` while no example or bench enables `test`.
/// `lib-integration` covers the renderer-free libraries, xtask and the
/// integration tests; `bins` covers the presentation libraries and the
/// test-enabled binaries. Both halves name the game, whose `--test` and `--bin`
/// targets need it selected, so `--lib` also builds its library's harness in
/// each: an explicit `--lib` overrides the `test = false` of its `[lib]`. That
/// library holds no tests, so the duplicate costs one link and runs nothing.
fn target_args(root: &Path, targets: &str, features: Option<&str>) -> Result<Vec<String>> {
    let mut args = if targets == "lib-integration" {
        let mut args = workspace::packages(
            [workspace::GAME, "xtask"]
                .into_iter()
                .chain(workspace::HEADLESS),
        );
        args.extend(["--lib", "--test", "*"]);
        args
    } else {
        let mut args =
            workspace::packages([workspace::GAME].into_iter().chain(workspace::PRESENTATION));
        args.push("--lib");
        args
    }
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    if targets == "bins" {
        let binaries = test_binaries(root, features)?;
        ensure!(!binaries.is_empty(), "No binary enables unit tests");
        args.extend(binaries.into_iter().flat_map(|name| ["--bin".into(), name]));
    }
    Ok(args)
}

/// The default members' binaries that `--tests` selects. `--bins` would also build
/// `test = false` binaries, and naming a binary whose required features are off is
/// an error instead of a skip.
fn test_binaries(root: &Path, features: Option<&str>) -> Result<Vec<String>> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .context("Start cargo metadata")?;
    ensure!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(String::from))
            .collect()
    };
    let members = strings(&metadata["workspace_default_members"]);
    let requested: Vec<&str> = features
        .unwrap_or_default()
        .split([',', ' '])
        .filter(|feature| !feature.is_empty())
        .collect();
    let mut binaries = Vec::new();
    for package in metadata["packages"].as_array().into_iter().flatten() {
        let id = package["id"].as_str().unwrap_or_default();
        if !members.iter().any(|member| member == id) {
            continue;
        }
        let name = package["name"].as_str().unwrap_or_default();
        // Enabled features: defaults plus requested ones, through feature-to-feature
        // entries; `dep:` and `crate/feature` entries enable dependencies, not features.
        let mut pending: Vec<String> = std::iter::once("default".to_owned())
            .chain(
                requested
                    .iter()
                    .filter_map(|feature| match feature.split_once('/') {
                        Some((package, feature)) => (package == name).then(|| feature.to_owned()),
                        None => Some((*feature).to_owned()),
                    }),
            )
            .collect();
        let mut enabled = BTreeSet::new();
        while let Some(feature) = pending.pop() {
            if enabled.insert(feature.clone()) {
                pending.extend(
                    strings(&package["features"][&feature])
                        .into_iter()
                        .filter(|entry| !entry.contains([':', '/'])),
                );
            }
        }
        for target in package["targets"].as_array().into_iter().flatten() {
            if strings(&target["kind"]).iter().any(|kind| kind == "bin")
                && target["test"].as_bool() == Some(true)
                && strings(&target["required-features"])
                    .iter()
                    .all(|feature| enabled.contains(feature))
            {
                binaries.extend(target["name"].as_str().map(String::from));
            }
        }
    }
    Ok(binaries)
}

fn focused_plan(suite: Option<&str>, filter: Option<&str>, headless: bool) -> Plan {
    let mut plan = full_plan();
    plan.full = false;
    plan.reasons = vec!["Explicit iteration scope; run full verify before delivery".into()];
    plan.stages
        .retain(|s| headless || s.name != "headless-check");
    if let Some(suite) = suite {
        for stage in &mut plan.stages {
            match stage.name {
                "test" => {
                    stage.args.retain(|arg| arg != "--tests");
                    stage
                        .args
                        .extend(suite_args(suite).into_iter().map(String::from));
                }
                "lint" | "headless-check" => {
                    stage.args = ["clippy", "--locked", "--profile", "lint"]
                        .map(String::from)
                        .to_vec();
                    stage
                        .args
                        .extend(lint_args(suite).into_iter().map(String::from));
                    if stage.name == "headless-check" {
                        stage.args.extend(
                            ["--no-default-features", "--target-dir", "target-headless"]
                                .map(String::from),
                        );
                    }
                    stage
                        .args
                        .extend(["--", "-D", "warnings"].map(String::from));
                }
                _ => {}
            }
        }
    }
    if let Some(filter) = filter {
        for stage in &mut plan.stages {
            if stage.name == "test" {
                stage.args.extend(["-E".into(), filter.into()]);
            }
        }
    }
    plan
}

fn affected_plan(paths: Vec<String>) -> Plan {
    let mut reason = Vec::new();
    let mut docs_only = true;
    let mut xtask_only = true;
    let mut native_only = true;
    let native_modules = [
        "native_assets",
        "native_foundations",
        "native_scenery",
        "native_session",
        "native_settings",
    ];
    let mut modules = BTreeSet::new();
    for path in &paths {
        // Only prose in topic docs is known independent of executable checks.
        // Build/usage/test/contributor instructions can contain executable examples.
        let doc = path.starts_with("docs/") && path.ends_with(".md") && path != "docs/SETUP.md";
        let xtask = path.starts_with("xtask/tests/") && path.ends_with(".rs")
            || matches!(path.as_str(), "xtask/src/local_assets_tests.rs");
        let module = path
            .strip_prefix("tests/")
            .and_then(|p| p.strip_suffix(".rs"));
        let native =
            module.is_some_and(|module| module == "native" || native_modules.contains(&module));
        docs_only &= doc;
        xtask_only &= doc || xtask;
        native_only &= doc || native;
        if let Some(module) = module.filter(|module| native_modules.contains(module)) {
            modules.insert(module.to_owned());
        }
        if !doc && !xtask && !native {
            reason.push(format!(
                "{path}: shared, executable/configuration or unknown input; full validation"
            ));
        }
    }
    let mut plan = if paths.is_empty() || docs_only {
        let mut plan = full_plan();
        plan.full = false;
        plan.stages.retain(|stage| stage.name == "fmt-check");
        plan.reasons = vec![
            if paths.is_empty() {
                "No changes against base or in the working tree"
            } else {
                "Only topic prose changed; no mapped executable inputs"
            }
            .into(),
        ];
        plan
    } else if xtask_only {
        let mut plan = focused_plan(Some("xtask"), None, false);
        plan.reasons = vec![
            "Only xtask test code changed; task-runner tests and lint cover its dependencies"
                .into(),
        ];
        plan
    } else if native_only {
        let filter = (!paths.iter().any(|p| p == "tests/native.rs")).then(|| {
            modules
                .iter()
                .map(|module| format!("test(/{module}::/)"))
                .collect::<Vec<_>>()
                .join(" or ")
        });
        let mut plan = focused_plan(Some("native"), filter.as_deref(), true);
        plan.reasons = vec!["Only native integration tests changed; selected suites run in the graphics build and the integration target is linted in both configurations".into()];
        plan
    } else {
        let mut plan = full_plan();
        plan.reasons = if reason.is_empty() {
            vec!["Changes span independent test areas; full validation".into()]
        } else {
            reason
        };
        plan
    };
    plan.paths = paths;
    plan
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .output()
        .context("Start Git")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    String::from_utf8(output.stdout).context("Git output is not UTF-8")
}

fn changed_paths(root: &Path, base: &str) -> Result<Vec<String>> {
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    ensure!(
        Path::new(top.trim()).canonicalize()? == root.canonicalize()?,
        "The checkout is not the Git repository root"
    );
    // --end-of-options prevents a ref from becoming a Git option.
    let base = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{base}^{{commit}}"),
        ],
    )?;
    let ancestor = git(root, &["merge-base", base.trim(), "HEAD"])?;
    let mut paths = BTreeSet::new();
    for args in [
        vec![
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            ancestor.trim(),
            "HEAD",
            "--",
        ],
        vec![
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--no-renames",
            "--",
        ],
        vec!["diff", "--name-only", "-z", "--no-renames", "--"],
        vec!["ls-files", "--others", "--exclude-standard", "-z", "--"],
    ] {
        let names = git(root, &args)?;
        paths.extend(
            names
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(String::from),
        );
    }
    Ok(paths.into_iter().collect())
}

fn plan(root: &Path, options: &Options) -> Plan {
    if options.affected {
        let base = options.base.as_deref().unwrap_or("origin/main");
        match changed_paths(root, base) {
            Ok(paths) => {
                let mut plan = affected_plan(paths);
                plan.reasons.insert(
                    0,
                    format!("Merge base with {base}, plus staged, unstaged and untracked files"),
                );
                plan
            }
            Err(error) => {
                let mut plan = full_plan();
                plan.reasons = vec![format!(
                    "Cannot determine affected inputs: {error:#}; full validation"
                )];
                plan
            }
        }
    } else if options.quick || options.suite.is_some() || options.filter.is_some() {
        focused_plan(options.suite.as_deref(), options.filter.as_deref(), false)
    } else {
        full_plan()
    }
}

pub(super) fn execute(root: &Path, args: &[OsString], selected: Option<&str>) -> Result<i32> {
    if args.len() == 1 && matches!(args[0].to_str(), Some("--help" | "-h")) {
        println!("{HELP}");
        return Ok(0);
    }
    execute_with(root, args, selected, provenance, |args, resources, log| {
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let mut command = Command::new(cargo);
        resources.configure(command.current_dir(root).args(args));
        if let Some(log) = log {
            let file =
                fs::File::create(log).with_context(|| format!("Create {}", log.display()))?;
            command.stdout(file.try_clone()?).stderr(file);
        }
        super::command_status(&mut command)
    })
}

/// Stages that start with the test stage and run beside it. They compile under
/// their own Cargo profile, whose build lock is separate from the test build's.
const BESIDE_TESTS: [&str; 2] = ["lint", "headless-check"];

/// The checkout revision, working tree and tool versions a report records.
fn provenance(root: &Path) -> Value {
    json!({
        "revision": git(root, &["rev-parse", "HEAD"]).ok().map(|s| s.trim().to_owned()),
        "working_tree": git(root, &["status", "--porcelain"]).ok(),
        "tool_versions": {
            "rustc": version(root, "rustc", &["--version"]),
            "cargo": version(root, "cargo", &["--version"]),
            "nextest": version(root, "cargo", &["nextest", "--version"]),
        },
    })
}

fn execute_with(
    root: &Path,
    args: &[OsString],
    selected: Option<&str>,
    // Report provenance; tests pass a stand-in that spawns no Git or toolchain processes.
    provenance: impl FnOnce(&Path) -> Value,
    // One Cargo invocation; output goes to the log path instead of the console when given.
    run: impl Fn(&[String], &super::resource_lock::Guard, Option<&Path>) -> Result<i32> + Sync,
) -> Result<i32> {
    let options = Options::parse(args)?;
    let mut plan = plan(root, &options);
    if let Some(selected) = selected {
        plan.full = false;
        plan.stages.retain(|stage| stage.name == selected);
        plan.reasons = vec![format!("Explicit stage: {selected}")];
    }
    if let Some(features) = &options.features {
        for stage in &mut plan.stages {
            if matches!(stage.name, "test" | "lint" | "headless-check") {
                let index = stage
                    .args
                    .iter()
                    .position(|arg| arg == "--")
                    .unwrap_or(stage.args.len());
                stage
                    .args
                    .splice(index..index, ["--features".into(), features.clone()]);
            }
        }
    }
    if let Some(threads) = &options.threads {
        for stage in &mut plan.stages {
            if stage.name == "test" {
                stage
                    .args
                    .extend(["--test-threads".into(), threads.clone()]);
            }
        }
    }
    let targets = options
        .targets
        .as_deref()
        .filter(|_| plan.stages.iter().any(|stage| stage.name == "test"))
        .map(|targets| target_args(root, targets, options.features.as_deref()))
        .transpose()?;
    for stage in plan.stages.iter_mut().filter(|stage| stage.name == "test") {
        if let Some(targets) = &targets {
            stage.args.retain(|arg| arg != "--tests");
            stage.args.extend(targets.iter().cloned());
        }
        if let Some(archive) = &options.archive {
            stage.args[1] = "archive".into();
            stage.args.extend([
                "--archive-file".into(),
                root.join(archive).display().to_string(),
            ]);
        }
        if let Some(archive) = &options.from_archive {
            // The archive fixes the build. Its tests embed this checkout's path and
            // `env!("CARGO_BIN_EXE_*")` paths under target/, so extract it there.
            stage
                .args
                .retain(|arg| arg != "--locked" && arg != "--tests");
            stage.args.splice(
                2..2,
                [
                    "--archive-file".into(),
                    root.join(archive).display().to_string(),
                    "--workspace-remap".into(),
                    root.display().to_string(),
                    "--extract-to".into(),
                    root.display().to_string(),
                    "--extract-overwrite".into(),
                ],
            );
        }
        if let Some(partition) = &options.partition {
            stage.args.extend(["--partition".into(), partition.clone()]);
        }
        if let Some(ignored) = &options.run_ignored {
            stage.args.extend(["--run-ignored".into(), ignored.clone()]);
        }
        if options.no_capture {
            stage.args.push("--no-capture".into());
        }
    }
    // An archive build, half of the targets or one partition is not complete validation.
    if options.archive.is_some() || options.partition.is_some() || options.targets.is_some() {
        plan.full = false;
    }
    println!(
        "{} validation plan:",
        if plan.full { "Full" } else { "Focused" }
    );
    for reason in &plan.reasons {
        println!("  {reason}");
    }
    for stage in &plan.stages {
        println!("  RUN {}: cargo {}", stage.name, stage.args.join(" "));
    }
    for (name, _, _) in super::CHECKS {
        if !plan.stages.iter().any(|s| s.name == name) {
            println!("  SKIP {name}: outside selected scope");
        }
    }
    if options.dry_run {
        println!("Dry run: no validation stages executed.");
        return Ok(0);
    }
    if let Some(archive) = &options.archive {
        // Never replace an earlier build's archive.
        let archive = root.join(archive);
        ensure!(
            !archive.exists(),
            "Archive {} already exists",
            archive.display()
        );
        if let Some(parent) = archive.parent() {
            fs::create_dir_all(parent)?;
        }
    }
    let resources =
        super::resource_lock::Guard::acquire(root, super::resource_lock::Access::Exclusive)?;
    let started = Instant::now();
    let directory = run_directory(root)?;
    let report_path = options
        .report
        .as_ref()
        .map(|p| root.join(p))
        .unwrap_or_else(|| directory.join("report.json"));
    // Refuse to clobber another run's evidence, including explicit destinations.
    let mut report_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&report_path)
        .with_context(|| format!("Create {}", report_path.display()))?;
    let identity = provenance(root);
    let mut report = json!({
        "schema": 1, "full": plan.full, "reasons": plan.reasons, "changed_paths": plan.paths,
        "revision": identity["revision"],
        "working_tree": identity["working_tree"],
        "os": env::consts::OS, "arch": env::consts::ARCH,
        "available_parallelism": std::thread::available_parallelism().ok().map(usize::from),
        "processor": env::var("PROCESSOR_IDENTIFIER").ok(),
        "tool_versions": identity["tool_versions"],
        "resource_policy": "Exclusive temporary-directory xtask lock (xtask builds share it); nested fixtures inherit ownership; direct Cargo and unrelated activity require caller coordination",
        "build_directory": resources.build_directory(),
        "test_threads_override": options.threads,
        "archive": options.archive, "from_archive": options.from_archive,
        "partition": options.partition, "targets": options.targets,
        "cache_note": "Warm build slot retained; default nextest worker bound applies unless explicitly overridden",
        "stages": [], "status": "running",
    });
    save_report(&mut report_file, &report)?;
    let mut code = 0;
    let mut spawn_error = None;
    let has_test = plan.stages.iter().any(|stage| stage.name == "test");
    let beside = |stage: &Stage| has_test && BESIDE_TESTS.contains(&stage.name);
    let background: Vec<&Stage> = plan.stages.iter().filter(|s| beside(s)).collect();
    let foreground: Vec<&Stage> = plan.stages.iter().filter(|s| !beside(s)).collect();
    for (index, stage) in foreground.iter().enumerate() {
        let mut args = stage.args.clone();
        let test = stage.name == "test";
        // Building an archive runs no tests, so it has no JUnit report.
        let runs_tests = test && options.archive.is_none();
        let junit = directory.join(format!("{}.xml", stage.name));
        if runs_tests {
            let config = directory.join(format!("{}.toml", stage.name));
            // JSON quoting is valid for these TOML basic strings (paths only).
            fs::write(
                &config,
                format!(
                    "[profile.default.junit]\npath = {}\n",
                    serde_json::to_string(&junit.to_string_lossy())?
                ),
            )?;
            args.extend([
                "--profile".into(),
                "default".into(),
                "--tool-config-file".into(),
                format!("xtask:{}", config.display()),
            ]);
        }
        let alongside = if test { background.as_slice() } else { &[] };
        let names: Vec<_> = std::iter::once(stage.name)
            .chain(alongside.iter().map(|s| s.name))
            .collect();
        println!("[{}/{}] {}", index + 1, foreground.len(), names.join(" + "));
        std::io::stdout().flush()?;
        report["running_stage"] = json!(names.join(", "));
        save_report(&mut report_file, &report)?;
        let (result, seconds, beside_results) = std::thread::scope(|scope| {
            // Captured, so their output cannot interleave with the test stream.
            let worker = (!alongside.is_empty()).then(|| {
                scope.spawn(|| {
                    alongside
                        .iter()
                        .map(|stage| {
                            let log = directory.join(format!("{}.log", stage.name));
                            let timer = Instant::now();
                            let result = run(&stage.args, &resources, Some(&log));
                            (*stage, log, result, timer.elapsed().as_secs_f64())
                        })
                        .collect::<Vec<_>>()
                })
            });
            let timer = Instant::now();
            let result = run(&args, &resources, None);
            let seconds = timer.elapsed().as_secs_f64();
            let beside_results = worker.map_or_else(Vec::new, |worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            });
            (result, seconds, beside_results)
        });
        let mut stage_code = match result {
            Ok(code) => code,
            Err(error) => {
                spawn_error.get_or_insert(format!("{error:#}"));
                1
            }
        };
        let mut row = json!({ "name": stage.name, "args": args, "seconds": seconds, "exit_code": stage_code });
        if runs_tests && junit.is_file() {
            match test_timings(&junit) {
                Ok((execution, tests)) => {
                    println!(
                        "  Test execution: {execution:.3}s; stage including build/discovery: {seconds:.3}s"
                    );
                    for test in tests.iter().take(options.top) {
                        println!(
                            "  {:8.3}s {}::{}",
                            test["seconds"].as_f64().unwrap(),
                            test["binary"].as_str().unwrap(),
                            test["name"].as_str().unwrap()
                        );
                    }
                    row["test_execution_seconds"] = json!(execution);
                    row["tests"] = json!(tests);
                }
                Err(error) => {
                    eprintln!("xtask: Cannot read test timings: {error:#}");
                    row["timing_error"] = json!(format!("{error:#}"));
                    // A reporting failure must never turn a failed test run green.
                    if stage_code == 0 {
                        stage_code = 1;
                        row["exit_code"] = json!(stage_code);
                    }
                }
            }
        } else if runs_tests {
            row["timing_error"] = json!("No JUnit report; build/discovery may have failed");
            if stage_code == 0 {
                stage_code = 1;
                row["exit_code"] = json!(stage_code);
            }
        }
        println!("  {}: {seconds:.3}s (exit {stage_code})", stage.name);
        let mut rows = vec![(row, stage_code)];
        for (stage, log, result, seconds) in beside_results {
            let stage_code = match result {
                Ok(code) => code,
                Err(error) => {
                    spawn_error.get_or_insert(format!("{error:#}"));
                    1
                }
            };
            if stage_code != 0 {
                // Show the diagnostics; successful Clippy output is only progress lines.
                if let Ok(text) = fs::read_to_string(&log) {
                    print!("{text}");
                }
            }
            println!(
                "  {}: {seconds:.3}s beside tests (exit {stage_code}); output: {}",
                stage.name,
                log.display()
            );
            rows.push((
                json!({ "name": stage.name, "args": stage.args, "seconds": seconds,
                    "exit_code": stage_code, "beside": "test", "log": log }),
                stage_code,
            ));
        }
        for (row, stage_code) in rows {
            report["stages"].as_array_mut().unwrap().push(row);
            if code == 0 {
                code = stage_code;
            }
        }
        report["seconds"] = json!(started.elapsed().as_secs_f64());
        report["running_stage"] = Value::Null;
        if code != 0 {
            report["status"] = json!("failed");
            report["exit_code"] = json!(code);
        }
        if let Err(error) = save_report(&mut report_file, &report) {
            if code != 0 {
                eprintln!("xtask: Cannot save failed-stage report: {error:#}");
                return Ok(code);
            }
            return Err(error).context("Save validation progress");
        }
        if code != 0 {
            break;
        }
    }
    report["seconds"] = json!(started.elapsed().as_secs_f64());
    report["exit_code"] = json!(code);
    report["status"] = json!(if code == 0 { "passed" } else { "failed" });
    report["error"] = json!(spawn_error);
    if let Err(error) = save_report(&mut report_file, &report) {
        eprintln!("xtask: Cannot save final report: {error:#}");
        if code == 0 {
            code = 1;
        }
    }
    println!(
        "{} checks {} in {:.3}s. Report: {}",
        if plan.full {
            "Full verification"
        } else {
            "Focused"
        },
        if code == 0 { "passed" } else { "failed" },
        report["seconds"].as_f64().unwrap(),
        report_path.display()
    );
    Ok(code)
}

/// A new folder of its own for one run's reports, configs and logs, named for
/// when and which process started it. Runs a process starts within one
/// millisecond, as tests do, take numbered siblings.
fn run_directory(root: &Path) -> Result<PathBuf> {
    let parent = root.join("output/verification");
    fs::create_dir_all(&parent)?;
    let stamp = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
        std::process::id()
    );
    let mut sibling = 0;
    loop {
        let directory = parent.join(if sibling == 0 {
            stamp.clone()
        } else {
            format!("{stamp}-{sibling}")
        });
        match fs::create_dir(&directory) {
            Ok(()) => return Ok(directory),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => sibling += 1,
            Err(error) => {
                return Err(error).with_context(|| format!("Create {}", directory.display()));
            }
        }
    }
}

fn save_report(file: &mut fs::File, report: &Value) -> Result<()> {
    file.rewind()?;
    file.set_len(0)?;
    serde_json::to_writer_pretty(&mut *file, report)?;
    file.write_all(b"\n")?;
    file.flush()?;
    Ok(())
}

fn version(root: &Path, tool: &str, args: &[&str]) -> Option<String> {
    Command::new(tool)
        .current_dir(root)
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn test_timings(path: &Path) -> Result<(f64, Vec<Value>)> {
    let text = fs::read_to_string(path)?;
    let document = roxmltree::Document::parse(&text)?;
    let root = document.root_element();
    ensure!(root.has_tag_name("testsuites"), "No JUnit test run");
    let duration = |node: roxmltree::Node<'_, '_>| -> Result<f64> {
        let seconds: f64 = node
            .attribute("time")
            .context("Missing JUnit time")?
            .parse()?;
        ensure!(
            seconds.is_finite() && seconds >= 0.0,
            "Invalid JUnit duration"
        );
        Ok(seconds)
    };
    let execution = duration(root)?;
    let mut tests = Vec::new();
    for test in root
        .descendants()
        .filter(|node| node.has_tag_name("testcase"))
    {
        tests.push(json!({
            "binary": test.attribute("classname").context("Missing JUnit classname")?,
            "name": test.attribute("name").context("Missing JUnit name")?,
            "seconds": duration(test)?,
        }));
    }
    tests.sort_by(|a, b| {
        b["seconds"]
            .as_f64()
            .unwrap()
            .total_cmp(&a["seconds"].as_f64().unwrap())
    });
    Ok((execution, tests))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Options {
        Options::parse(&args.iter().map(OsString::from).collect::<Vec<_>>()).unwrap()
    }

    fn affected(paths: &[&str]) -> Plan {
        affected_plan(paths.iter().map(|p| (*p).to_owned()).collect())
    }

    /// Run with empty report provenance, which no test inspects.
    fn execute_with_runner(
        root: &Path,
        args: &[OsString],
        selected: Option<&str>,
        run: impl Fn(&[String], &crate::resource_lock::Guard, Option<&Path>) -> Result<i32> + Sync,
    ) -> Result<i32> {
        execute_with(root, args, selected, |_| json!({}), run)
    }

    fn scratch() -> crate::ScratchDir {
        crate::ScratchDir::new("output/verification-tests", "")
    }

    #[test]
    fn full_is_default_and_ambiguous_inputs_never_narrow_it() {
        let full = full_plan();
        assert!(full.full);
        assert_eq!(full.stages.len(), super::super::CHECKS.len());
        for path in [
            "src/main.rs",
            "src/linked.rs",
            "crates/core/src/simulation.rs",
            "crates/physics/src/physics/vehicle.rs",
            "crates/menu/src/menu.rs",
            "crates/engine/Cargo.toml",
            "crates/engine/build.rs",
            "Cargo.toml",
            "Cargo.lock",
            "xtask/Cargo.toml",
            "xtask/src/lib.rs",
            "xtask/src/verification.rs",
            "build.rs",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            ".cargo/worktree-rustc.rs",
            ".config/nextest.toml",
            "settings/default-settings.json",
            "resources/app-icon.ico",
            "fixtures/native-foundations-v1.json",
            "tests/new_suite.rs",
            "unknown file å.txt",
            "docs/SETUP.md",
            "AGENTS.md",
            "README.md",
        ] {
            let plan = affected(&[path]);
            assert!(plan.full, "{path}");
            assert_eq!(plan.stages.len(), full.stages.len());
        }
        assert!(affected(&["tests/native_session.rs", "xtask/tests/workflow.rs"]).full);
    }

    #[test]
    fn library_tests_include_the_linked_game_and_lint_reads_the_engine_test_code() {
        let plan = focused_plan(Some("lib"), None, true);
        let stage = |name| &plan.stages.iter().find(|s| s.name == name).unwrap().args;
        let selects = |args: &Vec<String>, package| args.windows(2).any(|p| p == ["-p", package]);
        assert!(stage("test").iter().any(|arg| arg == "--lib"));
        assert!(selects(stage("test"), "reverserally-game"));
        for name in ["test", "lint", "headless-check"] {
            assert!(selects(stage(name), "reverserally-engine"));
        }
        // Clippy reads the libraries' test code too, without the game's
        // renderer-bound test targets.
        for name in ["lint", "headless-check"] {
            for flag in ["--lib", "--tests"] {
                assert!(stage(name).iter().any(|arg| arg == flag), "{name} {flag}");
            }
            assert!(!selects(stage(name), "reverserally-game"), "{name}");
        }
    }

    #[test]
    fn game_lint_reads_the_test_code_the_suite_runs() {
        let plan = focused_plan(Some("game"), Some("test(ui_script::)"), false);
        let lint = &plan.stages.iter().find(|s| s.name == "lint").unwrap().args;
        for flag in ["--lib", "--tests"] {
            assert!(lint.iter().any(|arg| arg == flag), "{flag}");
        }
        assert!(
            lint.windows(2)
                .any(|pair| pair == ["--bin", "reverserally-game"])
        );
        assert!(
            lint.windows(2)
                .any(|pair| pair == ["-p", "reverserally-menu"])
        );
        assert!(!lint.iter().any(|arg| arg == "-E"));
    }

    #[test]
    fn test_only_changes_cover_dependencies_and_both_game_configurations() {
        let plan = affected(&[
            "tests/native_session.rs",
            "tests/native_assets.rs",
            "docs/REPLAY.md",
        ]);
        assert!(!plan.full);
        assert_eq!(plan.stages.len(), 4);
        for name in ["test", "lint", "headless-check"] {
            let args = &plan.stages.iter().find(|s| s.name == name).unwrap().args;
            assert!(args.windows(2).any(|pair| pair == ["--test", "native"]));
        }
        let args = &plan.stages.iter().find(|s| s.name == "test").unwrap().args;
        let expression = &args[args.iter().position(|arg| arg == "-E").unwrap() + 1];
        assert!(expression.contains("native_session::") && expression.contains("native_assets::"));
        let headless = &plan
            .stages
            .iter()
            .find(|s| s.name == "headless-check")
            .unwrap()
            .args;
        assert_eq!(headless[0], "clippy");
        assert!(headless.iter().any(|arg| arg == "--no-default-features"));
        assert!(!headless.iter().any(|arg| arg == "-E"));
        let all_native = affected(&["tests/native.rs", "tests/native_session.rs"]);
        assert!(
            !all_native
                .stages
                .iter()
                .find(|s| s.name == "test")
                .unwrap()
                .args
                .iter()
                .any(|arg| arg == "-E")
        );
        let task = affected(&["xtask/tests/workflow.rs"]);
        assert_eq!(task.stages.len(), 3);
        assert!(
            task.stages
                .iter()
                .find(|s| s.name == "test")
                .unwrap()
                .args
                .windows(2)
                .any(|pair| pair == ["-p", "xtask"])
        );
        let docs = affected(&["docs/REPLAY.md"]);
        assert_eq!(docs.stages.len(), 1);
        assert_eq!(docs.stages[0].name, "fmt-check");
        assert_eq!(affected(&[]).stages.len(), 1);
    }

    #[test]
    fn explicit_scope_has_validation_and_keeps_filter_literal() {
        for args in [
            vec!["--top", "abc"],
            vec!["--suite", "typo"],
            vec!["--filter"],
            vec!["--base", "main"],
            vec!["--full", "--quick"],
            vec!["--affected", "--filter", "all()"],
            vec!["--test-threads", "0"],
            vec!["--unknown"],
        ] {
            assert!(
                Options::parse(&args.iter().map(OsString::from).collect::<Vec<_>>()).is_err(),
                "{args:?}"
            );
        }
        let options = options(&[
            "--quick",
            "--suite",
            "game",
            "--filter",
            "test(/spaces and $literal/)",
            "--top",
            "3",
        ]);
        assert_eq!(options.top, 3);
        let plan = focused_plan(options.suite.as_deref(), options.filter.as_deref(), false);
        assert!(!plan.full);
        assert_eq!(plan.stages.len(), 3);
        let args = &plan.stages.iter().find(|s| s.name == "test").unwrap().args;
        assert_eq!(args.last().unwrap(), "test(/spaces and $literal/)");
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--bin", "reverserally-game"])
        );
    }

    #[test]
    fn git_selection_includes_committed_staged_unstaged_untracked_deleted_and_renamed_inputs() {
        let root = scratch();
        git(&root, &["init", "-q"]).unwrap();
        git(&root, &["config", "user.name", "Validation fixture"]).unwrap();
        git(
            &root,
            &["config", "user.email", "validation@example.invalid"],
        )
        .unwrap();
        git(&root, &["config", "commit.gpgsign", "false"]).unwrap();
        for name in [
            "staged",
            "unstaged",
            "deleted",
            "rename from å",
            "committed",
        ] {
            fs::write(root.join(name), "base").unwrap();
        }
        git(&root, &["add", "--all"]).unwrap();
        git(&root, &["commit", "-qm", "base"]).unwrap();
        let base = git(&root, &["rev-parse", "HEAD"]).unwrap();
        fs::write(root.join("committed"), "new").unwrap();
        git(&root, &["add", "committed"]).unwrap();
        git(&root, &["commit", "-qm", "work"]).unwrap();
        fs::write(root.join("staged"), "staged version").unwrap();
        git(&root, &["add", "staged"]).unwrap();
        // The working copy can match base while its index still differs.
        fs::write(root.join("staged"), "base").unwrap();
        fs::write(root.join("unstaged"), "modified").unwrap();
        fs::remove_file(root.join("deleted")).unwrap();
        git(&root, &["mv", "rename from å", "rename to å"]).unwrap();
        fs::write(root.join("untracked space å"), "new").unwrap();
        assert_eq!(
            changed_paths(&root, base.trim()).unwrap(),
            [
                "committed",
                "deleted",
                "rename from å",
                "rename to å",
                "staged",
                "unstaged",
                "untracked space å"
            ]
        );
        assert!(plan(&root, &options(&["--affected", "--base", "missing-ref"])).full);
        assert!(
            plan(
                &root,
                &options(&["--affected", "--base", "--not-an-option"])
            )
            .full
        );
    }

    #[test]
    fn junit_timings_are_ranked_and_xml_entities_are_decoded() {
        let root = scratch();
        let path = root.join("tests.xml");
        fs::write(&path, r#"<testsuites time="3.5"><testsuite><testcase name="short" classname="bin" time="0.1"/><testcase name="slow&amp;steady" classname="other" time="3.2"><failure>an error</failure></testcase></testsuite></testsuites>"#).unwrap();
        let (elapsed, tests) = test_timings(&path).unwrap();
        assert_eq!(elapsed, 3.5);
        assert_eq!(tests[0]["name"], "slow&steady");
        assert_eq!(tests[0]["seconds"], 3.2);
        for text in [
            r#"<testsuites time="NaN"/>"#,
            "<testsuites>",
            r#"<testsuites time="1"><testcase name="bad" time="-1"/></testsuites>"#,
        ] {
            fs::write(&path, text).unwrap();
            assert!(test_timings(&path).is_err());
        }
    }

    fn fake_junit(root: &Path) {
        for entry in fs::read_dir(root.join("output/verification")).unwrap() {
            let directory = entry.unwrap().path();
            if directory.join("test.toml").is_file() {
                fs::write(directory.join("test.xml"), r#"<testsuites time="0.001"><testsuite><testcase name="example" classname="bin" time="0.001"/></testsuite></testsuites>"#).unwrap();
            }
        }
    }

    fn stage_name(args: &[String]) -> &'static str {
        match args[0].as_str() {
            "fmt" => "fmt-check",
            "nextest" => "test",
            "clippy" if args.iter().any(|arg| arg == "--no-default-features") => "headless-check",
            "clippy" => "lint",
            other => panic!("Unexpected stage {other}"),
        }
    }

    #[test]
    fn failures_preserve_status_timings_and_only_formatting_stops_clippy() {
        // Clippy runs beside the tests with captured output, so a test or Clippy
        // failure still reports all three; a formatting failure runs nothing else.
        for (failing, expected) in [
            ("fmt-check", 1),
            ("test", 4),
            ("lint", 4),
            ("headless-check", 4),
        ] {
            let root = scratch();
            let runs = std::sync::Mutex::new(Vec::new());
            let code = execute_with_runner(
                &root,
                &["--report".into(), "report.json".into()],
                None,
                |args, _, log| {
                    let name = stage_name(args);
                    assert_eq!(log.is_some(), matches!(name, "lint" | "headless-check"));
                    runs.lock().unwrap().push(name);
                    fake_junit(&root);
                    Ok(if name == failing { 17 } else { 0 })
                },
            )
            .unwrap();
            assert_eq!(code, 17, "{failing}");
            assert_eq!(runs.lock().unwrap().len(), expected, "{failing}");
            let report: Value =
                serde_json::from_slice(&fs::read(root.join("report.json")).unwrap()).unwrap();
            assert_eq!(report["status"], "failed");
            assert_eq!(report["exit_code"], 17);
            let stages: Vec<_> = report["stages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|stage| stage["name"].as_str().unwrap())
                .collect();
            assert_eq!(
                stages,
                ["fmt-check", "test", "lint", "headless-check"][..expected],
                "{failing}"
            );
            assert!(report["seconds"].as_f64().unwrap() >= 0.0);
        }
        let root = scratch();
        let code = execute_with_runner(
            &root,
            &["--report".into(), "report.json".into()],
            None,
            |_, _, _| bail!("cannot spawn Cargo"),
        )
        .unwrap();
        assert_eq!(code, 1);
        let report: Value =
            serde_json::from_slice(&fs::read(root.join("report.json")).unwrap()).unwrap();
        assert!(
            report["error"]
                .as_str()
                .unwrap()
                .contains("cannot spawn Cargo")
        );
    }

    #[test]
    fn dry_run_never_executes_and_successful_focus_is_not_full() {
        let root = scratch();
        assert_eq!(
            execute_with_runner(&root, &["--dry-run".into()], None, |_, _, _| panic!(
                "dry run spawned Cargo"
            ))
            .unwrap(),
            0
        );
        assert!(!root.join("output").exists());
        let args = [
            "--suite".into(),
            "xtask".into(),
            "--report".into(),
            "report.json".into(),
        ];
        assert_eq!(
            execute_with_runner(&root, &args, None, |_, _, _| {
                fake_junit(&root);
                Ok(0)
            })
            .unwrap(),
            0
        );
        let report: Value =
            serde_json::from_slice(&fs::read(root.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["full"], false);
        assert_eq!(report["status"], "passed");
        assert_eq!(report["stages"].as_array().unwrap().len(), 3);
        assert!(
            execute_with_runner(&root, &args, None, |_, _, _| panic!(
                "overwriting report spawned Cargo"
            ))
            .is_err()
        );
    }

    #[test]
    fn individual_stage_keeps_headless_configuration_and_does_not_run_other_checks() {
        let root = scratch();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        assert_eq!(
            execute_with_runner(&root, &[], Some("headless-check"), |args, _, log| {
                calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                assert!(log.is_none(), "an explicit stage streams its output");
                assert_eq!(args[0], "clippy");
                assert!(args.iter().any(|arg| arg == "--all-targets"));
                assert!(args.iter().any(|arg| arg == "target-headless"));
                assert!(args.iter().any(|arg| arg == "--no-default-features"));
                Ok(0)
            })
            .unwrap(),
            0
        );
        assert_eq!(calls.into_inner(), 1);
    }
    #[test]
    fn optional_features_reach_cargo_before_the_clippy_separator() {
        let root = scratch();
        let code = execute_with_runner(
            &root,
            &["--features".into(), "android-spike".into()],
            Some("lint"),
            |args, _, _| {
                let feature = args.iter().position(|arg| arg == "--features").unwrap();
                assert_eq!(args[feature + 1], "android-spike");
                assert!(feature < args.iter().position(|arg| arg == "--").unwrap());
                Ok(0)
            },
        )
        .unwrap();
        assert_eq!(code, 0);
    }

    #[test]
    fn runs_started_together_keep_their_own_report_folders() {
        let root = scratch();
        let folders: Vec<_> = (0..3).map(|_| run_directory(&root).unwrap()).collect();
        for (i, folder) in folders.iter().enumerate() {
            assert!(folder.is_dir());
            assert!(!folders[i + 1..].contains(folder), "{folders:?}");
        }
    }

    #[test]
    fn archives_build_once_and_partitions_run_against_this_checkout() {
        for args in [
            vec!["--archive", "a.tar.zst", "--from-archive", "a.tar.zst"],
            vec!["--archive", "a.tar.zst", "--partition", "count:1/2"],
            vec!["--archive", "a.tar.zst", "--filter", "all()"],
            vec!["--archive", "a.tar.zst", "--test-threads", "2"],
            vec!["--from-archive", "a.tar.zst", "--suite", "lib"],
            vec!["--from-archive", "a.tar.zst", "--features", "android-spike"],
            vec!["--archive", ""],
            vec!["--partition", ""],
            vec!["--targets", "examples"],
            vec!["--targets", "bins", "--suite", "lib"],
            vec!["--targets", "bins", "--from-archive", "a.tar.zst"],
            vec!["--targets", "bins", "--affected"],
        ] {
            assert!(
                Options::parse(&args.iter().map(OsString::from).collect::<Vec<_>>()).is_err(),
                "{args:?}"
            );
        }
        let root = scratch();
        let build = |args: &[&str]| {
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();
            execute_with_runner(&root, &args, Some("test"), |args, _, _| {
                assert_eq!(args[..2], ["nextest", "archive"]);
                assert!(args.iter().any(|arg| arg == "--tests"));
                assert!(args.windows(2).any(|pair| pair[0] == "--archive-file"
                    && Path::new(&pair[1]) == root.join("ci/tests.tar.zst")));
                assert!(!args.iter().any(|arg| arg == "--tool-config-file"));
                Ok(0)
            })
        };
        // No JUnit report is expected from a build.
        assert_eq!(build(&["--archive", "ci/tests.tar.zst"]).unwrap(), 0);
        assert!(root.join("ci").is_dir(), "the archive directory is created");
        fs::write(root.join("ci/tests.tar.zst"), "earlier build").unwrap();
        assert!(build(&["--archive", "ci/tests.tar.zst"]).is_err());
        let code = execute_with_runner(
            &root,
            &[
                "--from-archive".into(),
                "tests.tar.zst".into(),
                "--partition".into(),
                "count:2/4".into(),
                "--filter".into(),
                "all()".into(),
            ],
            Some("test"),
            |args, _, _| {
                assert_eq!(args[..2], ["nextest", "run"]);
                assert!(!args.iter().any(|arg| arg == "--tests" || arg == "--locked"));
                let remap = args
                    .iter()
                    .position(|arg| arg == "--workspace-remap")
                    .unwrap();
                assert_eq!(Path::new(&args[remap + 1]), &*root);
                let extract = args.iter().position(|arg| arg == "--extract-to").unwrap();
                assert_eq!(Path::new(&args[extract + 1]), &*root);
                for pair in [["--partition", "count:2/4"], ["-E", "all()"]] {
                    assert!(args.windows(2).any(|window| window == pair), "{pair:?}");
                }
                fake_junit(&root);
                Ok(0)
            },
        )
        .unwrap();
        assert_eq!(code, 0);
    }

    #[test]
    fn ignored_tests_run_only_when_a_filter_names_them() {
        for args in [
            vec!["--run-ignored", "only"],
            vec!["--suite", "lib", "--run-ignored", "all"],
            vec!["--filter", "all()", "--run-ignored", "some"],
            vec!["--archive", "a.tar.zst", "--no-capture"],
        ] {
            assert!(
                Options::parse(&args.iter().map(OsString::from).collect::<Vec<_>>()).is_err(),
                "{args:?}"
            );
        }
        let root = scratch();
        let code = execute_with_runner(
            &root,
            &[
                "--suite",
                "lib",
                "--filter",
                "test(measure)",
                "--run-ignored",
                "only",
                "--no-capture",
            ]
            .map(OsString::from),
            Some("test"),
            |args, _, _| {
                assert_eq!(args[..2], ["nextest", "run"]);
                for pair in [["-E", "test(measure)"], ["--run-ignored", "only"]] {
                    assert!(args.windows(2).any(|window| window == pair), "{pair:?}");
                }
                assert!(args.iter().any(|arg| arg == "--no-capture"));
                fake_junit(&root);
                Ok(0)
            },
        )
        .unwrap();
        assert_eq!(code, 0);
    }

    #[test]
    fn target_halves_select_what_tests_selects_and_nothing_else() {
        let root = scratch();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        let mut manifest = String::from(
            "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
             [workspace]\n\n[features]\ndefault = [\"base\"]\nbase = []\n\
             extra = [\"dep:unused\"]\nvia = [\"extra\"]\n\n\
             [dependencies]\nunused = { path = \"unused\", optional = true }\n",
        );
        for (name, extra) in [
            ("tested", ""),
            ("untested", "test = false\n"),
            ("needs-base", "required-features = [\"base\"]\n"),
            ("needs-extra", "required-features = [\"extra\"]\n"),
        ] {
            manifest += &format!("\n[[bin]]\nname = \"{name}\"\npath = \"src/main.rs\"\n{extra}");
        }
        fs::write(root.join("Cargo.toml"), manifest).unwrap();
        fs::create_dir_all(root.join("unused/src")).unwrap();
        fs::write(
            root.join("unused/Cargo.toml"),
            "[package]\nname = \"unused\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        fs::write(root.join("unused/src/lib.rs"), "").unwrap();
        let bins = |features: Option<&str>| {
            let args = target_args(&root, "bins", features).unwrap();
            let at = args.iter().position(|arg| arg == "--lib").unwrap() + 1;
            assert!(
                args[at..].chunks(2).all(|pair| pair[0] == "--bin"),
                "{args:?}"
            );
            let mut names: Vec<String> = args[at..].chunks(2).map(|pair| pair[1].clone()).collect();
            names.sort();
            names
        };
        // test = false binaries and those whose required features are off are left out.
        assert_eq!(bins(None), ["needs-base", "tested"]);
        assert_eq!(bins(Some("other/extra")), ["needs-base", "tested"]);
        for features in ["extra", "fixture/via", "base, via"] {
            assert_eq!(
                bins(Some(features)),
                ["needs-base", "needs-extra", "tested"],
                "{features}"
            );
        }
        let halves = ["lib-integration", "bins"].map(|targets| {
            let args = target_args(&root, targets, None).unwrap();
            args.windows(2)
                .filter(|pair| pair[0] == "-p")
                .map(|pair| pair[1].clone())
                .collect::<BTreeSet<_>>()
        });
        // Both halves name the game for its integration tests and binaries;
        // every library crate is in exactly one.
        assert_eq!(
            halves[0].intersection(&halves[1]).collect::<Vec<_>>(),
            [workspace::GAME]
        );
        assert!(
            target_args(&root, "lib-integration", None)
                .unwrap()
                .ends_with(&["--lib".into(), "--test".into(), "*".into()])
        );
        let args: Vec<OsString> = ["--archive", "bins.tar.zst", "--targets", "bins"]
            .iter()
            .map(OsString::from)
            .collect();
        let code = execute_with_runner(&root, &args, Some("test"), |args, _, _| {
            assert!(!args.iter().any(|arg| arg == "--tests" || arg == "--bins"));
            assert!(args.windows(2).any(|pair| pair == ["--bin", "tested"]));
            Ok(0)
        })
        .unwrap();
        assert_eq!(code, 0);
    }
}
