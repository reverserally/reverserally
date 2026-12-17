//! Release-number versions.
//!
//! A versioned format, contract or identity names the game release that last
//! changed it. Use the plain release number under development, without the
//! Cargo package's `-dev` or `-rc.N` suffix. A second change in the same cycle
//! edits that release's step instead of adding another.
//!
//! What a build writes is a `Version` stamp: the release, marked `-dev` while
//! that release is still under development. A `-dev` stamp means the file was
//! written before the release was cut and may predate its final step, so any
//! build whose steps reach that release re-applies the step, and a release
//! build restamps it without the suffix. Release builds never write `-dev`.
//! A release candidate (`X-rc.N`) is still developing X and stamps `X-dev`.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{cmp::Ordering, fmt};

/// A game release, `MAJOR.MINOR.PATCH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Release {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl Release {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    const fn same(self, other: Self) -> bool {
        self.major == other.major && self.minor == other.minor && self.patch == other.patch
    }

    /// Strict `MAJOR.MINOR.PATCH` with no suffix or leading zeros.
    pub fn parse(text: &str) -> Result<Self> {
        let invalid = || format!("Expected a MAJOR.MINOR.PATCH release, found {text:?}");
        let mut parts = text.split('.');
        let mut next = || -> Result<u16> {
            let part = parts.next().with_context(invalid)?;
            ensure!(
                !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
                    && (part == "0" || !part.starts_with('0')),
                "{}",
                invalid()
            );
            part.parse().with_context(invalid)
        };
        let release = Self::new(next()?, next()?, next()?);
        ensure!(parts.next().is_none(), "{}", invalid());
        Ok(release)
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A stamp in a file: a release, `-dev` while it was under development.
/// `1.0.1-dev` sorts after `1.0.0` and before `1.0.1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    pub release: Release,
    pub development: bool,
}

impl Version {
    /// Parse `MAJOR.MINOR.PATCH` or `MAJOR.MINOR.PATCH-dev`.
    pub fn parse(text: &str) -> Result<Self> {
        let (release, development) = match text.strip_suffix("-dev") {
            Some(release) => (release, true),
            None => (text, false),
        };
        Ok(Self {
            release: Release::parse(release).with_context(|| {
                format!("Expected MAJOR.MINOR.PATCH with an optional -dev suffix, found {text:?}")
            })?,
            development,
        })
    }

    /// The integer SQLite keeps in `PRAGMA user_version`; it orders like the
    /// versions. The last digit is 0 for development builds and 1 for releases.
    pub const fn code(self) -> u32 {
        let r = self.release;
        (r.major as u32 * 1_000_000 + r.minor as u32 * 1_000 + r.patch as u32) * 10
            + if self.development { 0 } else { 1 }
    }

    /// The version a `code` names, if it names one.
    pub fn from_code(code: u32) -> Option<Self> {
        let development = match code % 10 {
            0 => true,
            1 => false,
            _ => return None,
        };
        let release = code / 10;
        let (major, minor, patch) = (
            release / 1_000_000,
            release / 1_000 % 1_000,
            release % 1_000,
        );
        Some(Self {
            release: Release::new(u16::try_from(major).ok()?, minor as u16, patch as u16),
            development,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.release
            .cmp(&other.release)
            .then(other.development.cmp(&self.development))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            self.release,
            if self.development { "-dev" } else { "" }
        )
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// The Cargo package version split into its release and whether that release
/// is still under development: `X-dev` between releases, or `X-rc.N` for a
/// release candidate of X, the only pre-release suffixes the game uses. A
/// candidate stamps like `X-dev`, so X itself re-applies its steps to what
/// a candidate wrote.
const fn cargo(text: &str) -> (Release, bool) {
    let bytes = text.as_bytes();
    let mut parts = [0u16; 3];
    let mut part = 0;
    let mut digits = 0;
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        if bytes[i] == b'.' {
            assert!(part < 2 && digits > 0, "Expected MAJOR.MINOR.PATCH");
            part += 1;
            digits = 0;
        } else {
            parts[part] = parts[part] * 10 + (bytes[i] - b'0') as u16;
            digits += 1;
        }
        i += 1;
    }
    assert!(part == 2 && digits > 0, "Expected MAJOR.MINOR.PATCH");
    let development = i < bytes.len();
    assert!(
        !development || suffix(bytes, i, b"-dev") || candidate(bytes, i),
        "The package version is MAJOR.MINOR.PATCH, MAJOR.MINOR.PATCH-dev or MAJOR.MINOR.PATCH-rc.N"
    );
    (Release::new(parts[0], parts[1], parts[2]), development)
}

/// Whether `bytes` holds exactly `expected` from `start` to its end.
const fn suffix(bytes: &[u8], start: usize, expected: &[u8]) -> bool {
    bytes.len() == start + expected.len() && starts(bytes, start, expected)
}

/// Whether `bytes` holds `-rc.N` from `start` to its end, N a positive number
/// without leading zeros. The dot keeps semver ordering numeric, so rc.10
/// follows rc.9 for the updater.
const fn candidate(bytes: &[u8], start: usize) -> bool {
    let digits = start + 4;
    if bytes.len() <= digits || bytes[digits] == b'0' || !starts(bytes, start, b"-rc.") {
        return false;
    }
    let mut i = digits;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `bytes` holds `expected` from `start`.
const fn starts(bytes: &[u8], start: usize, expected: &[u8]) -> bool {
    if bytes.len() < start + expected.len() {
        return false;
    }
    let mut i = 0;
    while i < expected.len() {
        if bytes[start + i] != expected[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The game package version (`Cargo.toml` at the repository root). Inner
/// workspace crates are unversioned, so never use their `CARGO_PKG_VERSION`.
pub const VERSION: &str = env!("GAME_VERSION");

const PACKAGE: (Release, bool) = cargo(VERSION);

/// The release this build is, or is developing.
pub const BUILD: Release = PACKAGE.0;

/// Whether the package version is `BUILD-dev` or a candidate `BUILD-rc.N`, so
/// `BUILD` is still under development.
pub const DEVELOPMENT: bool = PACKAGE.1;

// SAFETY: the final game package defines each immutable symbol exactly once,
// with the same Rust type. Missing definitions fail at link time.
unsafe extern "Rust" {
    /// This build's sources and compiler, the same on every platform. Network
    /// admission binds to it, so Windows, Linux and macOS players can race
    /// together, and any source change separates builds without a number.
    #[link_name = "reverserally_sources"]
    pub safe static SOURCES: &'static str;
    /// `SOURCES` with the target. Checkpoints, diagnostic traces, live rewind and
    /// pending statistics bind to it.
    #[link_name = "reverserally_identity"]
    pub safe static IDENTITY: &'static str;
    /// Package version plus short Git revision, stamped by the final package.
    #[link_name = "reverserally_build_version"]
    pub safe static BUILD_VERSION: &'static str;
    /// Full Git commit SHA, stamped by the final package.
    #[link_name = "reverserally_git_sha"]
    pub safe static GIT_SHA: &'static str;
    /// Compiler version string stamped by the final package.
    #[link_name = "reverserally_rustc"]
    pub safe static RUSTC: &'static str;
    /// Target triple stamped by the final package.
    #[link_name = "reverserally_target"]
    pub safe static TARGET: &'static str;
    #[cfg(not(target_arch = "wasm32"))]
    #[link_name = "reverserally_eos_config"]
    pub safe static EOS_CONFIG: &'static [u8];
    #[cfg(all(
        feature = "graphics",
        not(target_os = "android"),
        not(target_arch = "wasm32")
    ))]
    #[link_name = "reverserally_update_feed"]
    pub safe static UPDATE_FEED: Option<&'static str>;
}

/// Whether `build`, an `IDENTITY` stamped by any target, shares this build's
/// sources and compiler, as network peers must.
pub fn same_sources(build: &str) -> bool {
    build
        .strip_prefix(SOURCES)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|target| !target.is_empty() && !target.contains('/'))
}

/// The first release whose player data and replays later builds read. Data
/// stamped before it, or with the integer versions earlier builds used, is
/// refused unchanged.
pub const BASELINE: Release = Release::new(0, 5, 0);

/// What this build writes for something `release` last changed.
pub const fn stamp(release: Release) -> Version {
    stamp_for(release, BUILD, DEVELOPMENT)
}

/// What a build of `build` writes for something `release` last changed.
pub const fn stamp_for(release: Release, build: Release, development: bool) -> Version {
    Version {
        release,
        development: development && release.same(build),
    }
}

/// Every versioned contract the library owns and the release that last
/// changed it.
pub fn current() -> Vec<(&'static str, Release)> {
    let mut versions = vec![
        ("physics", crate::session::PHYSICS),
        ("race rules", crate::session::RACE_RULES),
    ];
    let replay = &crate::recording::view::FORMAT;
    for format in crate::data_migration::formats().into_iter().chain([replay]) {
        versions.push((format.name, format.current()));
        versions.extend(
            format
                .steps
                .iter()
                .map(|(release, _)| (format.name, *release)),
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        versions.push(("lap database", crate::lap_database::schema::VERSION));
        versions.extend(crate::lap_database::schema::steps().map(|r| ("lap database", r)));
    }
    versions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_parse_strictly_order_like_semver_and_round_trip_through_sqlite_codes() {
        assert_eq!(Release::parse("0.5.12").unwrap(), Release::new(0, 5, 12));
        for bad in [
            "0.5",
            "0.5.0.1",
            "0.5.0-dev",
            "v0.5.0",
            "00.5.0",
            "0.5.x",
            "",
        ] {
            assert!(Release::parse(bad).is_err(), "{bad}");
        }
        for bad in ["0.5.0-rc.1", "0.5.0-", "0.5-dev", "0.5.0-dev-dev"] {
            assert!(Version::parse(bad).is_err(), "{bad}");
        }
        let ordered = [
            "0.4.9",
            "0.5.0-dev",
            "0.5.0",
            "0.5.1-dev",
            "0.5.1",
            "0.5.10",
            "1.0.0-dev",
        ];
        for pair in ordered.windows(2) {
            assert!(version(pair[0]) < version(pair[1]), "{pair:?}");
            assert!(
                version(pair[0]).code() < version(pair[1]).code(),
                "{pair:?}"
            );
        }
        for text in ordered {
            let parsed = version(text);
            assert_eq!(parsed.to_string(), text);
            assert_eq!(Version::from_code(parsed.code()), Some(parsed));
            assert_eq!(
                serde_json::to_value(parsed).unwrap(),
                serde_json::json!(text)
            );
        }
        assert_eq!(version("0.5.0").code(), 50_001);
        assert_eq!(version("0.5.0-dev").code(), 50_000);
        assert_eq!(Version::from_code(50_002), None);
        assert!(serde_json::from_value::<Version>(serde_json::json!(4)).is_err());
        assert_eq!(cargo("0.5.1-dev"), (Release::new(0, 5, 1), true));
        assert_eq!(cargo("1.20.3"), (Release::new(1, 20, 3), false));
        assert_eq!(cargo("0.5.0-rc.1"), (Release::new(0, 5, 0), true));
        assert_eq!(cargo("0.5.0-rc.12"), (Release::new(0, 5, 0), true));
        for bad in [
            "0.5.0-rc1",
            "0.5.0-rc.",
            "0.5.0-rc.0",
            "0.5.0-rc.01",
            "0.5.0-rc.1a",
            "0.5.0-rc.1-dev",
            "0.5.0-beta.1",
            "0.5.0-de",
            "0.5.0-devx",
        ] {
            assert!(
                !candidate(bad.as_bytes(), 5) && !suffix(bad.as_bytes(), 5, b"-dev"),
                "{bad}"
            );
        }
    }

    #[test]
    fn only_the_release_under_development_is_stamped_dev_and_release_builds_never_are() {
        let open = Release::new(0, 5, 1);
        let earlier = Release::new(0, 5, 0);
        assert_eq!(stamp_for(open, open, true).to_string(), "0.5.1-dev");
        assert_eq!(stamp_for(earlier, open, true).to_string(), "0.5.0");
        assert_eq!(stamp_for(open, open, false).to_string(), "0.5.1");
        // Whatever a release build of any version writes is plain.
        for (_, release) in current() {
            for build in [release, BUILD, BASELINE] {
                assert!(!stamp_for(release, build, false).development);
            }
        }
    }

    /// Code names only releases up to the one under development, so the
    /// first change after a release must move Cargo to the next `-dev`
    /// version, which the release builder refuses to publish.
    #[test]
    fn no_version_names_a_release_after_the_package_version() {
        assert!(BUILD >= BASELINE);
        for (name, release) in current() {
            assert!(release >= BASELINE, "{name} {release} predates {BASELINE}");
            assert!(
                release <= BUILD,
                "{name} names {release}, after the package version {BUILD}; \
                 set Cargo.toml to {release}-dev first"
            );
        }
    }
}
