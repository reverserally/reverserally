//! Supplies compiler and target identity for standalone library unit-test
//! executables without reading the workspace source fingerprint.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let rustc = std::env::var_os("RUSTC").expect("Cargo supplies RUSTC");
    let output = std::process::Command::new(rustc)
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
        std::env::var("TARGET").unwrap()
    );
}
