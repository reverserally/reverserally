//! Build or check the optional offline Android race experiment.
use super::*;

const USAGE: &str = "Usage: cargo xtask apk [--check | --profile]";
const APK: &str = "reverserally-android-spike.apk";
const CARGO_APK: [&str; 4] = ["--example", "android-spike", "--features", "android-spike"];
const CARGO_APK_PROFILE: [&str; 4] = [
    "--example",
    "android-spike",
    "--features",
    "android-spike,ai-profile",
];
const TARGET: &str = "aarch64-linux-android";
/// Keep in step with `min_sdk_version` in Cargo.toml's APK metadata.
const MIN_SDK: u32 = 28;

pub(super) fn execute(root: &Path, cargo: &OsStr, args: &[OsString]) -> Result<i32> {
    let profile = match args {
        [] => false,
        [flag] if flag == "--check" => return check(root, cargo),
        [flag] if flag == "--profile" => true,
        _ => anyhow::bail!(USAGE),
    };
    let tools = Tools::new(
        env::var_os("ANDROID_HOME"),
        env::var_os("ANDROID_NDK_ROOT"),
        env::var_os("JAVA_HOME"),
    )?;
    ensure!(
        on_path(&format!("cargo-apk{}", env::consts::EXE_SUFFIX)),
        "Install cargo-apk: cargo install cargo-apk --locked"
    );
    let work = fresh_directory(&root.join("output"))?;
    tools.compile_bridge(root, &work)?;
    // Only the font notices. All game content is imported by the user.
    android_assets::stage(root)?;
    let keystore = tools.debug_keystore()?;
    // cargo-apk 0.10 scans Cargo's legacy build/ directory even when xtask
    // builds in a shared slot. This app links only Android system libraries,
    // so an empty scan directory is sufficient. Unresolved non-system shared
    // libraries remain errors.
    let target = root.join("target");
    fs::create_dir_all(target.join("aarch64-linux-android/release/build"))?;
    let mut signing: Vec<(&str, &OsStr)> = vec![
        ("CARGO_APK_RELEASE_KEYSTORE", keystore.as_os_str()),
        ("CARGO_APK_RELEASE_KEYSTORE_PASSWORD", OsStr::new("android")),
    ];
    if profile {
        signing.push((
            "CARGO_PROFILE_RELEASE_DEBUG",
            OsStr::new("line-tables-only"),
        ));
    }
    let build = [
        "build".into(),
        "--release".into(),
        "--target-dir".into(),
        target.clone().into(),
    ];
    let cargo_apk_args = if profile {
        &CARGO_APK_PROFILE
    } else {
        &CARGO_APK
    };
    let code = cargo_apk(root, cargo, &tools, &build, cargo_apk_args, &signing)?;
    if code != 0 {
        return Ok(code);
    }
    let native = work.join("native.apk");
    fs::copy(target.join("release/apk/examples").join(APK), &native)
        .context("Copy the cargo-apk output")?;
    if profile {
        let manifest_src = target.join("release/apk/examples/AndroidManifest.xml");
        let xml = fs::read_to_string(&manifest_src)
            .with_context(|| format!("Read {}", manifest_src.display()))?;
        let patched = xml.replace(
            "</application>",
            "<profileable android:shell=\"true\"/></application>",
        );
        ensure!(
            patched != xml,
            "Inject <profileable> into {}",
            manifest_src.display()
        );
        let manifest_dir = work.join("manifest");
        fs::create_dir(&manifest_dir)?;
        let patched_xml = manifest_dir.join("AndroidManifest.xml");
        fs::write(&patched_xml, patched)?;
        let manifest_apk = manifest_dir.join("manifest.apk");
        run(Command::new(tools.build_tool("aapt2"))
            .arg("link")
            .arg("-I")
            .arg(&tools.android_jar)
            .arg("--manifest")
            .arg(&patched_xml)
            .arg("-o")
            .arg(&manifest_apk))?;
        let binary_dir = manifest_dir.join("bin");
        fs::create_dir(&binary_dir)?;
        run(tools
            .java("jar")
            .current_dir(&binary_dir)
            .args(["xf"])
            .arg(&manifest_apk)
            .arg("AndroidManifest.xml"))?;
        run(Command::new(tools.build_tool("aapt"))
            .arg("remove")
            .arg(&native)
            .arg("AndroidManifest.xml"))?;
        run(Command::new(tools.build_tool("aapt"))
            .current_dir(&binary_dir)
            .arg("add")
            .arg(&native)
            .arg("AndroidManifest.xml"))?;
    }
    // aapt stores the path as given, so run it beside classes.dex.
    run(Command::new(tools.build_tool("aapt"))
        .current_dir(work.join("dex"))
        .arg("add")
        .arg(&native)
        .arg("classes.dex"))?;
    let apk = work.join(APK);
    run(Command::new(tools.build_tool("zipalign"))
        .args(["-f", "-p", "4"])
        .arg(&native)
        .arg(&apk))?;
    let apksigner = tools.build_tools.join("lib/apksigner.jar");
    run(tools
        .java("java")
        .arg("-jar")
        .arg(&apksigner)
        .args(["sign", "--ks"])
        .arg(&keystore)
        .args([
            "--ks-key-alias",
            "androiddebugkey",
            "--ks-pass",
            "pass:android",
            "--key-pass",
            "pass:android",
        ])
        .arg(&apk))?;
    run(tools
        .java("java")
        .arg("-jar")
        .arg(&apksigner)
        .arg("verify")
        .arg(&apk))?;
    println!("\nAPK: {}", apk.display());
    Ok(0)
}

struct Tools {
    android_jar: PathBuf,
    build_tools: PathBuf,
    java_bin: PathBuf,
    path: OsString,
}

impl Tools {
    fn new(
        android_home: Option<OsString>,
        ndk: Option<OsString>,
        java_home: Option<OsString>,
    ) -> Result<Self> {
        let required = |value: Option<OsString>, message: &str| {
            value
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .context(message.to_owned())
        };
        let android_home = required(
            android_home,
            "Set ANDROID_HOME to the Android SDK directory",
        )?;
        // cargo-apk reads the NDK itself; check it before any build work.
        required(
            ndk,
            "Set ANDROID_NDK_ROOT to the installed Android NDK directory",
        )?;
        let java_bin = required(java_home, "Set JAVA_HOME to a JDK directory")?.join("bin");
        let build_tools = latest_version(&android_home.join("build-tools"))?;
        // cargo-apk and the SDK tools find java/keytool through PATH.
        let path = env::join_paths(
            std::iter::once(java_bin.clone())
                .chain(env::var_os("PATH").iter().flat_map(env::split_paths)),
        )?;
        Ok(Self {
            android_jar: android_home.join("platforms/android-35/android.jar"),
            build_tools,
            java_bin,
            path,
        })
    }

    fn java(&self, name: &str) -> Command {
        let mut command = Command::new(
            self.java_bin
                .join(format!("{name}{}", env::consts::EXE_SUFFIX)),
        );
        command.env("PATH", &self.path);
        command
    }

    fn build_tool(&self, name: &str) -> PathBuf {
        self.build_tools
            .join(format!("{name}{}", env::consts::EXE_SUFFIX))
    }

    /// cargo-apk packages native libraries only. Compile the document-picker
    /// bridge separately; its DEX is added before alignment and signing.
    fn compile_bridge(&self, root: &Path, work: &Path) -> Result<()> {
        let classes = work.join("java");
        let dex = work.join("dex");
        fs::create_dir(&classes)?;
        fs::create_dir(&dex)?;
        run(self
            .java("javac")
            .args([
                "-source",
                "8",
                "-target",
                "8",
                "-Xlint:-options",
                "-classpath",
            ])
            .arg(&self.android_jar)
            .arg("-d")
            .arg(&classes)
            .arg(root.join("tools/android/AssetActivity.java")))?;
        let jar = work.join("activity.jar");
        run(self
            .java("jar")
            .args(["--create", "--file"])
            .arg(&jar)
            .arg("-C")
            .arg(&classes)
            .arg("."))?;
        run(self
            .java("java")
            .arg("-cp")
            .arg(self.build_tools.join("lib/d8.jar"))
            .args([
                "com.android.tools.r8.D8",
                "--release",
                "--min-api",
                "28",
                "--lib",
            ])
            .arg(&self.android_jar)
            .arg("--output")
            .arg(&dex)
            .arg(&jar))
    }

    /// Release optimization with a local development signature for
    /// sideloading. This well-known password protects only the disposable
    /// Android debug identity; keep the key to update an installed app.
    fn debug_keystore(&self) -> Result<PathBuf> {
        let directory = match env::var_os("ANDROID_USER_HOME").filter(|value| !value.is_empty()) {
            Some(directory) => PathBuf::from(directory),
            None => env::home_dir()
                .context("Set ANDROID_USER_HOME or HOME for the Android debug keystore")?
                .join(".android"),
        };
        fs::create_dir_all(&directory)?;
        let keystore = directory.join("debug.keystore");
        if !keystore.exists() {
            run(self
                .java("keytool")
                .args(["-genkeypair", "-keystore"])
                .arg(&keystore)
                .args([
                    "-storepass",
                    "android",
                    "-alias",
                    "androiddebugkey",
                    "-keypass",
                    "android",
                    "-dname",
                    "CN=Android Debug,O=Android,C=US",
                    "-keyalg",
                    "RSA",
                    "-keysize",
                    "2048",
                    "-validity",
                    "10000",
                ]))?;
        }
        Ok(keystore)
    }
}

/// Lint the APK's Rust code for Android with warnings denied, like the desktop
/// lint. Desktop builds never compile its Android-only code. This needs only
/// the Rust target and the NDK's C compiler, not the SDK, Java or cargo-apk.
fn check(root: &Path, cargo: &OsStr) -> Result<i32> {
    let (cc, ar) = ndk_compilers(env::var_os("ANDROID_NDK_ROOT"))?;
    let resources = resource_lock::Guard::acquire(root, resource_lock::Access::Shared)?;
    let mut command = Command::new(cargo);
    resources.configure(&mut command);
    let target = TARGET.replace('-', "_");
    command
        .current_dir(root)
        // Native dependencies such as zstd compile C for the target.
        .env(format!("CC_{target}"), cc)
        .env(format!("AR_{target}"), ar)
        .args([
            "clippy",
            "--locked",
            "--profile",
            "lint",
            "--target",
            TARGET,
        ])
        // Every library the APK links; the editor is desktop-only.
        .args(workspace::packages(
            [workspace::GAME]
                .into_iter()
                .chain(workspace::HEADLESS)
                .chain(workspace::PRESENTATION)
                .filter(|name| *name != workspace::EDITOR),
        ))
        .arg("--lib")
        .args(CARGO_APK)
        .args(["--", "-D", "warnings"]);
    command_status(&mut command)
}

/// The NDK's C compiler and archiver for the target on this host.
fn ndk_compilers(ndk: Option<OsString>) -> Result<(PathBuf, PathBuf)> {
    let ndk = ndk
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .context("Set ANDROID_NDK_ROOT to the installed Android NDK directory")?;
    let host = match env::consts::OS {
        "windows" => "windows-x86_64",
        "macos" => "darwin-x86_64",
        _ => "linux-x86_64",
    };
    let bin = ndk.join("toolchains/llvm/prebuilt").join(host).join("bin");
    // The NDK's clang wrappers are batch files on Windows.
    let script = if cfg!(windows) { ".cmd" } else { "" };
    let cc = bin.join(format!("{TARGET}{MIN_SDK}-clang{script}"));
    let ar = bin.join(format!("llvm-ar{}", env::consts::EXE_SUFFIX));
    for tool in [&cc, &ar] {
        ensure!(
            tool.is_file(),
            "Find {} in ANDROID_NDK_ROOT",
            tool.display()
        );
    }
    Ok((cc, ar))
}

/// Run cargo-apk in a build slot with this checkout's workspace wrapper.
fn cargo_apk(
    root: &Path,
    cargo: &OsStr,
    tools: &Tools,
    args: &[OsString],
    apk_args: &[&str],
    env: &[(&str, &OsStr)],
) -> Result<i32> {
    let resources = resource_lock::Guard::acquire(root, resource_lock::Access::Shared)?;
    let mut command = Command::new(cargo);
    resources.configure(&mut command);
    command
        .current_dir(root)
        .env("PATH", &tools.path)
        .envs(env.iter().copied())
        .arg("apk")
        .args(args)
        .args(apk_args);
    command_status(&mut command)
}

fn run(command: &mut Command) -> Result<()> {
    let code = command_status(command)?;
    ensure!(code == 0, "{command:?} failed with exit code {code}");
    Ok(())
}

fn on_path(name: &str) -> bool {
    env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .any(|directory| directory.join(name).is_file())
}

/// A new directory under `parent`; every APK build keeps its own output.
fn fresh_directory(parent: &Path) -> Result<PathBuf> {
    fs::create_dir_all(parent)?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = parent.join(format!("android-spike-{}-{nanos}", std::process::id()));
    fs::create_dir(&directory).with_context(|| format!("Create {}", directory.display()))?;
    Ok(directory)
}

/// The newest installed version directory, comparing numeric components.
fn latest_version(directory: &Path) -> Result<PathBuf> {
    let key = |name: &str| -> Vec<u64> {
        name.split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().unwrap_or(u64::MAX))
            .collect()
    };
    let mut versions = fs::read_dir(directory)
        .with_context(|| format!("Find Android Build-Tools in {}", directory.display()))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    versions.sort_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.cmp(b)));
    let latest = versions
        .pop()
        .with_context(|| format!("No Android Build-Tools in {}", directory.display()))?;
    Ok(directory.join(latest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let directory = env::temp_dir().join(format!(
            "apk-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        directory
    }

    #[test]
    fn rejects_unknown_options_before_invoking_tools() {
        for args in [
            vec!["--release"],
            vec!["--check", "--check"],
            vec!["--check", "--profile"],
            vec!["--profile", "--profile"],
        ] {
            let args = args.into_iter().map(OsString::from).collect::<Vec<_>>();
            let error =
                execute(Path::new("."), OsStr::new("must-not-run-cargo"), &args).unwrap_err();
            assert_eq!(error.to_string(), USAGE);
        }
    }

    #[test]
    fn missing_or_empty_tool_roots_are_named() {
        let sdk = scratch("sdk");
        fs::create_dir_all(sdk.join("build-tools/35.0.0")).unwrap();
        let some = |value: &Path| Some(value.as_os_str().to_owned());
        for (android, ndk, java, expected) in [
            (None, some(&sdk), some(&sdk), "ANDROID_HOME"),
            (
                some(&sdk),
                Some(OsString::new()),
                some(&sdk),
                "ANDROID_NDK_ROOT",
            ),
            (some(&sdk), some(&sdk), None, "JAVA_HOME"),
        ] {
            let error = Tools::new(android, ndk, java).err().unwrap();
            assert!(error.to_string().contains(expected), "{error}");
        }
        let tools = Tools::new(some(&sdk), some(&sdk), some(&sdk)).unwrap();
        assert_eq!(tools.build_tools, sdk.join("build-tools/35.0.0"));
        assert_eq!(
            tools.android_jar,
            sdk.join("platforms/android-35/android.jar")
        );
        assert_eq!(env::split_paths(&tools.path).next(), Some(sdk.join("bin")));
        fs::remove_dir_all(sdk).unwrap();
    }

    #[test]
    fn the_check_names_missing_ndk_compilers() {
        for ndk in [None, Some(OsString::new())] {
            let error = ndk_compilers(ndk).unwrap_err();
            assert!(error.to_string().contains("ANDROID_NDK_ROOT"), "{error}");
        }
        let ndk = scratch("ndk");
        let error = ndk_compilers(Some(ndk.clone().into())).unwrap_err();
        assert!(error.to_string().contains("clang"), "{error}");
        fs::remove_dir_all(ndk).unwrap();
    }

    #[test]
    fn newest_build_tools_compare_numerically() {
        let directory = scratch("build-tools");
        for name in ["9.0.0", "35.0.0", "35.0.1", "36.0.0-rc1", "36.0.0"] {
            fs::create_dir(directory.join(name)).unwrap();
        }
        fs::write(directory.join("99.0.0"), "not a directory").unwrap();
        assert_eq!(
            latest_version(&directory).unwrap(),
            directory.join("36.0.0-rc1")
        );
        fs::remove_dir(directory.join("36.0.0-rc1")).unwrap();
        assert_eq!(
            latest_version(&directory).unwrap(),
            directory.join("36.0.0")
        );
        fs::remove_dir_all(directory).unwrap();
    }
}
