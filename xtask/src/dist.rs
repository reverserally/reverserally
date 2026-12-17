//! Assemble portable distributions without copying development runtime data.
use super::*;

pub(super) fn execute(root: &Path, cargo: &OsStr, args: &[OsString]) -> Result<i32> {
    let mut output = None;
    let mut eos_config = None;
    let mut rust_notices = None;
    let mut feeds = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if matches!(arg.to_str(), Some("--help" | "-h")) {
            println!(
                "cargo xtask dist --eos-config FILE [--update-feed URL]... [--out DIR] [--rust-notices FILE]\nBuild the native release game (including its editor) and package EOS online support in a new folder (default: output/dist).\nSelect a configuration whose client policy you have approved for distribution. It will be compiled into the game; its client secret remains recoverable.\n--update-feed names the https folder holding PLATFORM.json feeds. Repeat once for a fallback if the first offers no verified update. Without it the package never checks.\nPaths are relative to the repository. Windows x64, macOS and Linux x64 include terrain preparation tools."
            );
            return Ok(0);
        } else if arg == "--rust-notices" {
            ensure!(rust_notices.is_none(), "Specify --rust-notices only once");
            let path = root.join(args.next().context("--rust-notices requires a file")?);
            ensure!(path.is_file(), "Missing Rust dependency notices");
            rust_notices = Some(path);
        } else if arg == "--out" {
            ensure!(output.is_none(), "Specify --out only once");
            let path = args.next().context("--out requires a new directory")?;
            ensure!(!path.is_empty(), "--out requires a nonempty directory");
            output = Some(root.join(path));
        } else if arg == "--update-feed" {
            ensure!(feeds.len() < 2, "Specify at most two --update-feed URLs");
            let url = args
                .next()
                .and_then(|url| url.to_str())
                .context("--update-feed requires a URL")?;
            let local = ["http://127.0.0.1:", "http://localhost:"]
                .iter()
                .any(|prefix| url.starts_with(prefix));
            ensure!(
                (url.starts_with("https://") || local)
                    && url.ends_with('/')
                    && !url.contains(['?', '#', '"'])
                    && !url.contains(char::is_whitespace),
                "--update-feed requires an https folder URL ending in /"
            );
            feeds.push(url);
        } else if arg == "--eos-config" {
            ensure!(eos_config.is_none(), "Specify --eos-config only once");
            let path = args.next().context("--eos-config requires a file")?;
            ensure!(
                !path.is_empty() && !path.to_string_lossy().starts_with("--"),
                "--eos-config requires a file"
            );
            eos_config = Some(root.join(path));
        } else {
            anyhow::bail!("Unknown dist option {arg:?}; use cargo xtask dist --help");
        }
    }
    let eos_config = eos_config.context("dist requires --eos-config FILE; select a client configuration approved for distribution. Its client secret will be packaged. Development configuration is not selected automatically")?;
    let output = output.unwrap_or_else(|| root.join("output/dist"));
    ensure!(
        !output.try_exists()?,
        "Distribution output must be a new directory: {}",
        output.display()
    );
    let tools = root.join("assets/terrain-tools");
    let terrain_tools = cfg!(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(
            target_os = "macos",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ),
        all(target_os = "linux", target_arch = "x86_64")
    ));
    if terrain_tools {
        ensure!(
            tools.is_dir(),
            "Missing terrain preparation support folder: {}",
            tools.display()
        );
    }
    let eos_sdk = root.join("third_party/eos");
    ensure!(
        eos_sdk.join("SDK/Bin").is_dir() && eos_sdk.join("ThirdPartyNotices").is_dir(),
        "Missing EOS runtime files. Run .github/scripts/install-eos.py as described in docs/SETUP.md"
    );
    eos_config::Config::read(&eos_config)?.validate_for_distribution()?;
    let signing = signing::Configuration::load(root, "reverserally-game")?;
    let update_feed = (!feeds.is_empty()).then(|| feeds.join(" "));
    let (code, binaries) = build_binaries(
        cargo,
        root,
        &["reverserally-game", "native-package"],
        &["--profile".into(), "dist".into()],
        Some((&eos_config, update_feed.as_deref())),
    )?;
    if code != 0 {
        return Ok(code);
    }
    let (code, server) = build_binaries(
        cargo,
        root,
        &["reverserally-server"],
        &["--profile".into(), "dist-server".into()],
        None,
    )?;
    if code != 0 {
        return Ok(code);
    }
    if let Some(signing) = signing {
        signing.apply(&binaries[0])?;
    }
    fs::create_dir_all(
        output
            .parent()
            .context("Distribution output needs a parent directory")?,
    )?;
    let mut package = Command::new(&binaries[1]);
    package
        .current_dir(root)
        .arg("--binary")
        .arg(&binaries[0])
        .arg("--server")
        .arg(&server[0])
        .arg("--out")
        .arg(&output)
        .arg("--dist-assets")
        .arg(root.join("assets"))
        .arg("--eos-sdk")
        .arg(eos_sdk);
    if terrain_tools {
        package.arg("--terrain-tools").arg(tools);
    }
    if let Some(notices) = rust_notices {
        package.arg("--rust-notices").arg(notices);
    }
    command_status(&mut package)
}
