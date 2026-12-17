//! Optional local development identities for EOS executables; never touches credentials.
use anyhow::{Context, Result, ensure};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

const SETTING: &str = "REVERSERALLY_MACOS_SIGNING_IDENTITY";
fn identifier(binary: &str) -> Option<&'static str> {
    match binary {
        "reverserally-game" => Some("fi.reverserally.game"),
        "native-eos-probe" => Some("fi.reverserally.native-eos-probe"),
        _ => None,
    }
}

pub(crate) struct Configuration {
    fingerprint: String,
    identifier: &'static str,
}

impl Configuration {
    pub(crate) fn load(root: &Path, binary: &str) -> Result<Option<Self>> {
        if !cfg!(target_os = "macos") {
            return Ok(None);
        }
        let Some(identifier) = identifier(binary) else {
            return Ok(None);
        };
        let identity = match env::var_os(SETTING).filter(|value| !value.is_empty()) {
            Some(value) => Some(
                value
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("{SETTING} is not UTF-8"))?,
            ),
            None => super::local_assets::setting(root, SETTING)?,
        };
        identity
            .map(|value| Self::new(&value, identifier))
            .transpose()
    }

    fn new(fingerprint: &str, identifier: &'static str) -> Result<Self> {
        ensure!(
            fingerprint.len() == 40 && fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{SETTING} must be the 40-digit SHA-1 certificate fingerprint from security find-identity -v -p codesigning; ad hoc signing is not a persistent identity"
        );
        Ok(Self {
            fingerprint: fingerprint.to_ascii_uppercase(),
            identifier,
        })
    }

    fn requirement(&self) -> String {
        format!(
            "identifier \"{}\" and certificate leaf = H\"{}\"",
            self.identifier, self.fingerprint
        )
    }

    pub(crate) fn apply(&self, executable: &Path) -> Result<()> {
        self.apply_with(executable, Path::new("/usr/bin/codesign"))
    }

    fn apply_with(&self, executable: &Path, codesign: &Path) -> Result<()> {
        // Cargo can hard-link its final output to shared intermediates. Replace only
        // this checkout's copy before codesign mutates it, leaving cached code intact.
        let copy = private_copy(executable)?;
        let result = (|| -> Result<()> {
            let status = Command::new(codesign)
                .args([
                    "--force",
                    "--sign",
                    &self.fingerprint,
                    "--identifier",
                    self.identifier,
                    "--requirements",
                    &format!("=designated => {}", self.requirement()),
                    "--timestamp=none",
                ])
                .arg(&copy)
                .status()
                .context("Start macOS codesign")?;
            ensure!(
                status.success(),
                "macOS signing failed for {SETTING}; check that the configured certificate and private key are available in your unlocked keychain; executable was not launched"
            );
            let status = Command::new(codesign)
                .args([
                    "--verify",
                    "--strict",
                    "--test-requirement",
                    &format!("=anchor apple generic and ({})", self.requirement()),
                ])
                .arg(&copy)
                .status()
                .context("Verify macOS development signature")?;
            ensure!(
                status.success(),
                "macOS signature verification failed: EOS Keychain approval retention needs an Apple-issued code-signing identity (for example Apple Development from Xcode); self-signed identities use a changing cdhash partition even with a stable designated requirement; executable was not launched"
            );
            std::fs::rename(&copy, executable).context("Publish signed executable")?;
            Ok(())
        })();
        if copy.exists() {
            std::fs::remove_file(&copy).context("Remove signing staging file")?;
        }
        result
    }
}

fn private_copy(executable: &Path) -> Result<PathBuf> {
    use std::{
        fs,
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };
    let copy = executable.with_file_name(format!(
        ".eos-sign-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&copy)
        .context("Reserve signing staging file")?;
    let result = (|| -> Result<()> {
        let mut source = fs::File::open(executable)?;
        std::io::copy(&mut source, &mut output)?;
        output.flush()?;
        output.set_permissions(source.metadata()?.permissions())?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&copy);
        return Err(error).context("Make private executable copy for signing");
    }
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_requirement_pins_certificate_and_identifier() {
        let config = Configuration::new(
            "abcdef0123456789abcdef0123456789abcdef01",
            "fi.reverserally.native-eos-probe",
        )
        .unwrap();
        assert_eq!(
            config.requirement(),
            "identifier \"fi.reverserally.native-eos-probe\" and certificate leaf = H\"ABCDEF0123456789ABCDEF0123456789ABCDEF01\""
        );
        for invalid in [
            "",
            "-",
            "Developer ID",
            "abcdef",
            "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        ] {
            assert!(Configuration::new(invalid, config.identifier).is_err());
        }
    }
    #[test]
    fn game_and_probe_have_distinct_stable_identities() {
        let fingerprint = "abcdef0123456789abcdef0123456789abcdef01";
        let game =
            Configuration::new(fingerprint, identifier("reverserally-game").unwrap()).unwrap();
        let probe =
            Configuration::new(fingerprint, identifier("native-eos-probe").unwrap()).unwrap();
        assert_eq!(game.identifier, "fi.reverserally.game");
        assert_eq!(probe.identifier, "fi.reverserally.native-eos-probe");
        assert_ne!(game.requirement(), probe.requirement());
        assert!(identifier("native-default-benchmark").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn signing_is_transactional_and_never_mutates_shared_cargo_artifacts() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let directory = crate::ScratchDir::new("output/xtask-tests", "signing-");
        let config = Configuration::new(
            "abcdef0123456789abcdef0123456789abcdef01",
            "fi.reverserally.native-eos-probe",
        )
        .unwrap();
        let executable = directory.join("probe with spaces");
        let cached = directory.join("shared artifact");
        let tool = directory.join("codesign fixture");
        for failure in ["sign", "verify", "none"] {
            fs::write(&cached, "original executable").unwrap();
            if executable.exists() {
                fs::remove_file(&executable).unwrap();
            }
            fs::hard_link(&cached, &executable).unwrap();
            fs::write(
                &tool,
                format!(
                    r#"#!/bin/sh
printf '%s\n' "$@" >> "$0.log"
for last do :; done
if [ "$1" = --force ]; then
    printf signed >> "$last"
    [ "{failure}" != sign ] || exit 12
else
    [ "{failure}" != verify ] || exit 13
fi
"#
                ),
            )
            .unwrap();
            fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
            let result = config.apply_with(&executable, &tool);
            assert_eq!(result.is_ok(), failure == "none", "{result:?}");
            assert_eq!(fs::read_to_string(&cached).unwrap(), "original executable");
            assert_eq!(
                fs::read_to_string(&executable).unwrap(),
                if failure == "none" {
                    "original executablesigned"
                } else {
                    "original executable"
                }
            );
            assert!(fs::read_dir(&directory).unwrap().all(|file| {
                !file
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".eos-sign-")
            }));
        }
        let log = fs::read_to_string(tool.with_file_name("codesign fixture.log")).unwrap();
        assert!(log.contains("--timestamp=none"));
        assert!(log.contains("--test-requirement"));
        assert!(log.contains("=anchor apple generic and ("));
        assert!(log.contains(&config.requirement()));
    }
}
