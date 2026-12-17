//! Only the release number and compiler are needed to compile the engine.
//! The executable links the source fingerprint and distribution inputs.
fn main() {
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    // The release tool updates the game's [package] version. Like xtask's
    // development_release, read only that section, never a dependency version.
    let version = include_str!("../../Cargo.toml")
        .split("\n[")
        .next()
        .unwrap()
        .lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("Root package version");
    println!("cargo:rustc-env=GAME_VERSION={version}");
    let rustc = std::env::var_os("RUSTC").unwrap();
    let output = std::process::Command::new(rustc)
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    println!(
        "cargo:rustc-env=GAME_RUSTC={}",
        String::from_utf8(output.stdout).unwrap().trim()
    );
}
