use super::{
    ScratchDir,
    local_assets::{asset_root, parse, parse_setting, setting},
};
use std::{fs, process::Command};
#[test]
fn local_defaults_are_literal_and_reject_ambiguous_values() {
    assert_eq!(parse("\u{feff}# ignored\nDEFAULT_REVERSERALLY_EXTERNAL_ASSETS = 'assets with spaces\\$literal'\nREVERSERALLY_F1_ASSETS=other").unwrap().as_deref(), Some("assets with spaces\\$literal"));
    assert_eq!(
        parse("DEFAULT_REVERSERALLY_EXTERNAL_ASSETS=''\n").unwrap(),
        None
    );
    assert!(parse("DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='unterminated").is_err());
    assert!(
        parse("DEFAULT_REVERSERALLY_EXTERNAL_ASSETS=a\nDEFAULT_REVERSERALLY_EXTERNAL_ASSETS=b")
            .is_err()
    );
    assert!(
        parse("DEFAULT_REVERSERALLY_EXTERNAL_ASSETS=\nDEFAULT_REVERSERALLY_EXTERNAL_ASSETS=b")
            .is_err()
    );
}

#[test]
fn checkout_defaults_override_primary_and_explicit_values_skip_invalid_files() {
    let base = ScratchDir::new("output/xtask-tests", "assets-");
    let primary = base.join("primary");
    let checkout = base.join("checkout");
    fs::create_dir_all(&primary).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&primary)
            .args(["-c", "safe.directory=*"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--allow-empty",
        "-qm",
        "fixture",
    ]);
    git(&[
        "worktree",
        "add",
        "--quiet",
        "--detach",
        checkout.to_str().unwrap(),
        "HEAD",
    ]);
    fs::write(
        primary.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='shared assets'",
    )
    .unwrap();
    assert_eq!(
        asset_root(&checkout, None, None).unwrap().unwrap(),
        primary.join("shared assets")
    );
    fs::write(
        checkout.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='local assets'",
    )
    .unwrap();
    assert_eq!(
        asset_root(&checkout, None, None).unwrap().unwrap(),
        checkout.join("local assets")
    );
    fs::write(
        checkout.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='' ",
    )
    .unwrap();
    assert_eq!(asset_root(&checkout, None, None).unwrap(), None);
    fs::write(
        checkout.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS='invalid",
    )
    .unwrap();
    assert!(asset_root(&checkout, None, None).is_err());
    assert_eq!(
        asset_root(
            &checkout,
            Some("explicit override".into()),
            Some("environment override".into())
        )
        .unwrap(),
        Some("explicit override".into())
    );
    assert_eq!(
        asset_root(&checkout, None, Some("environment override".into())).unwrap(),
        Some("environment override".into())
    );
    assert!(asset_root(&checkout, None, Some("".into())).is_err());
    fs::write(
        checkout.join(".env"),
        "DEFAULT_REVERSERALLY_EXTERNAL_ASSETS=empty env fallback",
    )
    .unwrap();
    assert_eq!(
        asset_root(&checkout, None, Some("".into())).unwrap(),
        Some(checkout.join("empty env fallback"))
    );
    fs::remove_file(checkout.join(".env")).unwrap();
    fs::write(
        primary.join(".env"),
        "REVERSERALLY_MACOS_SIGNING_IDENTITY='literal \\ $HOME'\n",
    )
    .unwrap();
    assert_eq!(
        setting(&checkout, "REVERSERALLY_MACOS_SIGNING_IDENTITY")
            .unwrap()
            .as_deref(),
        Some("literal \\ $HOME")
    );
    fs::write(
        checkout.join(".env"),
        "REVERSERALLY_MACOS_SIGNING_IDENTITY=\n",
    )
    .unwrap();
    assert_eq!(
        setting(&checkout, "REVERSERALLY_MACOS_SIGNING_IDENTITY").unwrap(),
        None
    );
    assert!(parse_setting("IDENTITY=a\nIDENTITY=b", "IDENTITY").is_err());
    assert!(parse_setting("IDENTITY='unmatched", "IDENTITY").is_err());
    fs::write(checkout.join(".env"), vec![b'x'; 65537]).unwrap();
    assert!(asset_root(&checkout, None, None).is_err());
}
