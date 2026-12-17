use sha2::{Digest, Sha256};
use std::{env, path::Path, process::Command};
#[path = "src/bin/reverserally-server/guide.rs"]
mod addon_guide;
#[path = "crates/net/src/eos_probe/config.rs"]
mod eos_config;

fn embed_eos_config() {
    println!("cargo:rerun-if-env-changed=REVERSERALLY_EOS_CONFIG");
    let bytes = match env::var_os("REVERSERALLY_EOS_CONFIG") {
        Some(path) => {
            let path = Path::new(&path);
            println!("cargo:rerun-if-changed={}", path.display());
            let config = eos_config::Config::read(path).expect("Read selected EOS configuration");
            config
                .validate_for_distribution()
                .expect("EOS distribution configuration");
            serde_json::to_vec(&config).expect("Encode EOS configuration")
        }
        None => Vec::new(),
    };
    let output = std::path::PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("eos-player.json");
    std::fs::write(output, bytes).expect("Write build-local EOS configuration");
}

fn source_identity(root: &Path) -> String {
    fn visit(root: &Path, path: &Path, files: &mut Vec<String>) {
        let metadata = std::fs::symlink_metadata(path).expect("source metadata");
        assert!(
            !metadata.file_type().is_symlink(),
            "source fingerprint does not follow symlinks"
        );
        println!("cargo:rerun-if-changed={}", path.display());
        if metadata.is_dir() {
            for entry in std::fs::read_dir(path).expect("source directory") {
                visit(root, &entry.expect("source entry").path(), files);
            }
        } else {
            files.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
    let mut files = Vec::new();
    visit(root, &root.join("src"), &mut files);
    // Only each crate's sources and manifests, watched one by one: its tests run
    // in the crate's folder and leave untracked output beside them, and a
    // watched directory counts every file below it. A new crate changes the
    // workspace members in Cargo.toml.
    let crates = root.join("crates");
    if crates.is_dir() {
        for entry in std::fs::read_dir(&crates).expect("crates directory") {
            let member = entry.expect("crate entry").path();
            for name in ["src", "Cargo.toml", "build.rs"] {
                if member.join(name).exists() {
                    visit(root, &member.join(name), &mut files);
                }
            }
        }
    }
    for name in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "rust-toolchain.toml",
        "settings/default-settings.json",
        "settings/default-profiles.json",
        "third_party/dxc/manifest.json",
    ] {
        let path = root.join(name);
        if path.exists() {
            visit(root, &path, &mut files);
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    hash.update(b"reverserally-source-v1\0");
    for name in files {
        let bytes = std::fs::read(root.join(&name)).expect("source bytes");
        // Equivalent Windows/macOS text checkouts must agree despite Git EOL settings.
        let normalized = std::str::from_utf8(&bytes)
            .ok()
            .map(|s| s.replace("\r\n", "\n"));
        let bytes = normalized
            .as_ref()
            .map_or(bytes.as_slice(), |s| s.as_bytes());
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    format!("{:x}", hash.finalize())
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .output()
        .ok()?;
    output.status.success().then_some(())?;
    String::from_utf8(output.stdout).ok()
}

fn git_version(root: &Path) -> Option<String> {
    // An exported source tree may sit inside another repository. Never stamp
    // that enclosing repository's revision onto this game.
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    if Path::new(top.trim()).canonicalize().ok()? != root.canonicalize().ok()? {
        return None;
    }
    // Resolve Git paths instead of assuming .git is a directory. HEAD handles
    // branch switches/detached commits. The index is not a build input: staging
    // files or refreshing its stat cache must not recompile the game.
    let head = git(root, &["rev-parse", "--git-path", "HEAD"])?;
    let head = root.join(head.trim());
    if head.exists() {
        println!("cargo:rerun-if-changed={}", head.display());
    }
    // Other worktrees and fetches update unrelated refs. Watch only our branch.
    if let Some(branch) = git(root, &["symbolic-ref", "--quiet", "HEAD"]) {
        let path = git(root, &["rev-parse", "--git-path", branch.trim()])?;
        let mut path = root.join(path.trim());
        if !path.exists() {
            // A packed branch has no loose ref yet. Watch packed-refs and the
            // nearest existing parent so creating its loose ref is detected.
            // Watching the missing file itself would rerun on every build.
            let packed = git(root, &["rev-parse", "--git-path", "packed-refs"])?;
            let packed = root.join(packed.trim());
            if packed.exists() {
                println!("cargo:rerun-if-changed={}", packed.display());
            }
            while !path.exists() {
                if !path.pop() {
                    return None;
                }
            }
        }
        println!("cargo:rerun-if-changed={}", path.display());
    }
    // Cargo fingerprints Rust sources and dependencies itself. Watching every
    // tracked file for a dirty suffix made docs, research and deleted files
    // invalidate otherwise fresh builds.
    let sha = git(root, &["rev-parse", "--verify", "HEAD"])?;
    let sha = sha.trim();
    if sha.len() < 7 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(sha.to_owned())
}

/// Desktop graphics builds include the editor mode; Android and WASM do not.
fn editor_cfg() {
    println!("cargo:rustc-check-cfg=cfg(editor)");
    let desktop = env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32");
    if desktop && env::var_os("CARGO_FEATURE_GRAPHICS").is_some() {
        println!("cargo:rustc-cfg=editor");
    }
}

/// A space separates the primary and optional fallback folder. Neither URL
/// can contain literal whitespace, and single-feed builds keep their old value.
fn embed_update_feed() {
    println!("cargo:rerun-if-env-changed=REVERSERALLY_UPDATE_FEED");
    if let Some(value) = env::var_os("REVERSERALLY_UPDATE_FEED").filter(|v| !v.is_empty()) {
        let feeds = value.into_string().expect("Update feed URLs must be UTF-8");
        for url in feeds.splitn(2, ' ') {
            let loopback = ["http://127.0.0.1:", "http://localhost:"]
                .iter()
                .any(|prefix| url.starts_with(prefix));
            assert!(
                (url.starts_with("https://") || loopback)
                    && url.ends_with('/')
                    && !url.contains(['?', '#', '"'])
                    && !url.contains(char::is_whitespace),
                "REVERSERALLY_UPDATE_FEED requires one or two https folder URLs ending in /"
            );
        }
        println!("cargo:rustc-env=GAME_UPDATE_FEED={feeds}");
    }
}

fn main() {
    addon_guide::generate();
    embed_eos_config();
    embed_update_feed();
    editor_cfg();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=resources/app-icon.ico");
        winresource::WindowsResource::new()
            .set_icon("resources/app-icon.ico")
            .compile()
            .expect("compile the Windows application icon");
    }
    let rustc = env::var("RUSTC").expect("Cargo supplies RUSTC");
    let output = Command::new(rustc)
        .arg("--version")
        .output()
        .expect("rustc version");
    assert!(output.status.success());
    println!(
        "cargo:rustc-env=GAME_RUSTC={}",
        String::from_utf8(output.stdout).unwrap().trim()
    );
    println!(
        "cargo:rustc-env=GAME_TARGET={}",
        env::var("TARGET").unwrap()
    );
    // Shared intermediates can otherwise reuse another checkout's game when its
    // source files are newer. Cargo resolves this config value per checkout;
    // watching it makes a worktree switch rerun this script and rebuild the game.
    println!("cargo:rerun-if-env-changed=REVERSERALLY_BUILD_ROOT");
    // Cargo already fingerprints the Rust toolchain. Unrelated PATH changes
    // must not rebuild the game just because Git is used for version metadata.
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    // The active crate lives at the Git repository root.
    let root = Path::new(&manifest);
    println!("cargo:rustc-env=GAME_SOURCE_ID={}", source_identity(root));
    println!("cargo:rerun-if-changed={}", root.join("build.rs").display());
    let sha = git_version(root).unwrap_or_else(|| "unknown".into());
    let revision = &sha[..7];
    println!("cargo:rustc-env=GAME_GIT_SHA={sha}");
    println!("cargo:rustc-env=GAME_GIT_REVISION={revision}");
}
