//! The signed update feed. Its URL, format and trusted keys are fixed in every
//! build that ships them, so keep reading this format.
//!
//! A feed is `{"signed": STRING, "signatures": [{"key", "signature"}]}`. Each
//! signature is Ed25519 over the UTF-8 bytes of `signed`, the JSON release
//! description; `key` is the signer's raw public key in base64.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

pub const MAX_BYTES: usize = 64 * 1024;
/// Packages are a few hundred megabytes; refuse anything absurd.
pub const MAX_PACKAGE: u64 = 4 << 30;

#[derive(Deserialize)]
struct Envelope {
    signed: String,
    signatures: Vec<Signature>,
}

#[derive(Deserialize)]
struct Signature {
    key: String,
    signature: String,
}

/// A newer release, after its signature verified.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub schema: u32,
    pub platform: String,
    pub version: String,
    pub commit: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
    pub notes: String,
}

impl Release {
    /// What the release's executable prints after its program name for `--version`.
    pub fn build(&self) -> String {
        format!("{}+{}", self.version, &self.commit[..7])
    }

    /// The top folder inside its ZIP, as the release builder names it.
    pub fn folder(&self) -> String {
        format!("reverserally-v{}-{}", self.version, self.platform)
    }
}

fn base64(text: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.decode(text)?)
}

/// Every raw Ed25519 key in PEM SubjectPublicKeyInfo blocks, as
/// `openssl pkey -pubout` writes them.
pub fn trusted_keys(text: &str) -> Result<Vec<[u8; 32]>> {
    let mut keys = Vec::new();
    let mut block: Option<String> = None;
    for line in text.lines().map(str::trim) {
        match (line, &mut block) {
            ("-----BEGIN PUBLIC KEY-----", None) => block = Some(String::new()),
            ("-----END PUBLIC KEY-----", Some(body)) => {
                keys.push(public_key(body)?);
                block = None;
            }
            (line, Some(body)) => body.push_str(line),
            _ => (),
        }
    }
    ensure!(!keys.is_empty() && block.is_none(), "No trusted update key");
    Ok(keys)
}

fn public_key(body: &str) -> Result<[u8; 32]> {
    let der = base64(body)?;
    const PREFIX: [u8; 12] = [
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    ensure!(
        der.len() == 44 && der[..12] == PREFIX,
        "Expected an Ed25519 public key"
    );
    Ok(der[12..].try_into().unwrap())
}

/// Verify a feed against trusted keys and describe its release.
pub fn verify(bytes: &[u8], trusted: &[[u8; 32]]) -> Result<Release> {
    ensure!(bytes.len() <= MAX_BYTES, "Update feed is too large");
    let envelope: Envelope = serde_json::from_slice(bytes).context("Read update feed")?;
    let verified = envelope.signatures.iter().any(|signature| {
        let (Ok(key), Ok(value)) = (base64(&signature.key), base64(&signature.signature)) else {
            return false;
        };
        trusted.iter().any(|trusted| trusted.as_slice() == key)
            && ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key)
                .verify(envelope.signed.as_bytes(), &value)
                .is_ok()
    });
    ensure!(verified, "The update feed has no valid signature");
    let release: Release =
        serde_json::from_str(&envelope.signed).context("Read signed update description")?;
    ensure!(release.schema == 1, "Unknown update description schema");
    ensure!(
        semver::Version::parse(&release.version).is_ok(),
        "Invalid update version"
    );
    ensure!(
        release.commit.len() == 40 && release.commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid update commit"
    );
    ensure!(
        release.sha256.len() == 64
            && release
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Invalid update checksum"
    );
    ensure!(
        (1..=MAX_PACKAGE).contains(&release.bytes),
        "Invalid update size"
    );
    Ok(release)
}

/// Whether a verified release is for this platform and newer than this build.
pub fn offered(release: &Release, platform: &str, running: &str) -> Result<bool> {
    if release.platform != platform {
        bail!(
            "The update feed is for {}, not {platform}",
            release.platform
        );
    }
    Ok(semver::Version::parse(&release.version)? > semver::Version::parse(running)?)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use ring::signature::KeyPair;

    const FIXTURE: &str = include_str!("../../../../tests/fixtures/update-feed/linux-x64.json");
    const FIXTURE_KEY: &str = include_str!("../../../../tests/fixtures/update-feed/test-key.pub");

    /// A key pair and a function signing release descriptions with it.
    pub(crate) fn signer() -> ([u8; 32], impl Fn(&serde_json::Value) -> Vec<u8>) {
        let document =
            ring::signature::Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new())
                .unwrap();
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap();
        let public: [u8; 32] = pair.public_key().as_ref().try_into().unwrap();
        let sign = move |release: &serde_json::Value| {
            use base64::Engine;
            let text = base64::engine::general_purpose::STANDARD;
            let signed = release.to_string();
            serde_json::to_vec(&serde_json::json!({
                "signed": signed,
                "signatures": [{
                    "key": text.encode(public),
                    "signature": text.encode(pair.sign(signed.as_bytes())),
                }],
            }))
            .unwrap()
        };
        (public, sign)
    }

    pub(crate) fn description(version: &str) -> serde_json::Value {
        serde_json::json!({
            "schema": 1, "platform": "linux-x64", "version": version,
            "commit": "0123456789abcdef0123456789abcdef01234567",
            "url": "https://downloads.example.org/prefix/package.zip",
            "bytes": 7, "sha256": "239f59ed55e737c77147cf55ad0c1b030b6d7ee748a7426952f9b852d5a935e5",
            "notes": "Notes",
        })
    }

    #[test]
    fn feeds_from_the_release_builder_verify_only_with_their_key() {
        let keys = trusted_keys(FIXTURE_KEY).unwrap();
        let release = verify(FIXTURE.as_bytes(), &keys).unwrap();
        assert_eq!(release.version, "0.5.0");
        assert_eq!(release.build(), "0.5.0+0123456");
        assert_eq!(release.folder(), "reverserally-v0.5.0-linux-x64");
        assert_eq!(release.bytes, 7);
        assert_eq!(release.notes, "Faster menus.\n\nFixed pits.");
        let shipped = crate::updater::trusted_keys().unwrap();
        assert!(verify(FIXTURE.as_bytes(), &shipped).is_err());
        let tampered = FIXTURE.replace(r#"\"bytes\":7"#, r#"\"bytes\":8"#);
        assert_ne!(tampered, FIXTURE);
        assert!(verify(tampered.as_bytes(), &keys).is_err());
        assert!(verify(b"{}", &keys).is_err());
    }

    #[test]
    fn trusted_key_files_list_one_or_more_ed25519_keys() {
        assert_eq!(crate::updater::trusted_keys().unwrap().len(), 1);
        let both = format!("{FIXTURE_KEY}\n{}", super::super::TRUSTED);
        assert_eq!(trusted_keys(&both).unwrap().len(), 2);
        assert!(trusted_keys("").is_err());
        assert!(
            trusted_keys("-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----").is_err()
        );
    }

    #[test]
    fn signed_descriptions_must_be_complete_and_bounded() {
        let (key, sign) = signer();
        assert!(verify(&sign(&description("0.5.0")), &[key]).is_ok());
        for (field, value) in [
            ("schema", serde_json::json!(2)),
            ("version", serde_json::json!("five")),
            ("commit", serde_json::json!("0123456")),
            ("sha256", serde_json::json!("ABC")),
            ("bytes", serde_json::json!(0)),
            ("bytes", serde_json::json!(MAX_PACKAGE + 1)),
        ] {
            let mut release = description("0.5.0");
            release[field] = value;
            assert!(verify(&sign(&release), &[key]).is_err(), "{field}");
        }
        let mut release = description("0.5.0");
        release["notes"] = "x".repeat(MAX_BYTES).into();
        assert!(verify(&sign(&release), &[key]).is_err());
        // A later builder may add fields; this build ignores them.
        let mut release = description("0.5.0");
        release["mirror"] = "https://example.org".into();
        assert!(verify(&sign(&release), &[key]).is_ok());
    }

    #[test]
    fn public_release_is_offered_to_installed_testers() {
        let (key, sign) = signer();
        for platform in ["windows-x64", "linux-x64"] {
            let mut data = description("1.0.0");
            data["platform"] = platform.into();
            data["url"] = format!("https://github.com/reverserally/reverserally/releases/download/v1.0.0/reverserally-v1.0.0-{platform}.zip").into();
            let release = verify(&sign(&data), &[key]).unwrap();
            assert!(offered(&release, platform, "0.6.5").unwrap());
            assert_eq!(release.folder(), format!("reverserally-v1.0.0-{platform}"));
            assert!(!offered(&release, platform, "1.0.0").unwrap());
        }
    }

    #[test]
    fn only_newer_releases_for_this_platform_are_offered() {
        let release: Release = serde_json::from_value(description("0.5.0")).unwrap();
        assert!(offered(&release, "linux-x64", "0.4.1").unwrap());
        assert!(!offered(&release, "linux-x64", "0.5.0").unwrap());
        // A withdrawn release points the feed back; nothing is downgraded.
        assert!(!offered(&release, "linux-x64", "0.5.1").unwrap());
        assert!(offered(&release, "linux-x64", "0.5.0-rc.1").unwrap());
        assert!(offered(&release, "windows-x64", "0.4.1").is_err());
    }
}
