//! The game's crates, grouped the way the checks select them.

/// The root package: the game binary and its integration-test home.
pub const GAME: &str = "reverserally-game";

/// Libraries that build without the renderer. The headless check covers them
/// with default features off.
pub const HEADLESS: [&str; 6] = [
    "reverserally-physics",
    "reverserally-engine",
    "reverserally-net",
    "reverserally-editor-core",
    "reverserally-visual",
    "reverserally-core",
];

/// Presentation libraries, built only with graphics.
pub const PRESENTATION: [&str; 5] = [
    "reverserally-audio",
    "reverserally-race-ui",
    "reverserally-render",
    "reverserally-menu",
    EDITOR,
];

/// The desktop-only editor, which Android and the browser leave out.
pub const EDITOR: &str = "reverserally-editor";

/// Unit-test support that no check selects by name.
#[cfg(test)]
const SUPPORT: [&str; 1] = ["reverserally-test-identity"];

/// `-p NAME` for each crate.
pub fn packages<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    names.into_iter().flat_map(|name| ["-p", name]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crate_belongs_to_one_group() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates");
        let mut found: Vec<String> = std::fs::read_dir(crates)
            .unwrap()
            .map(|entry| {
                let manifest = std::fs::read_to_string(entry.unwrap().path().join("Cargo.toml"));
                let manifest = manifest.unwrap();
                let name = manifest
                    .lines()
                    .find_map(|line| line.strip_prefix("name = "))
                    .unwrap();
                name.trim_matches('"').to_owned()
            })
            .collect();
        found.sort();
        let mut grouped: Vec<&str> = HEADLESS
            .iter()
            .chain(&PRESENTATION)
            .chain(&SUPPORT)
            .copied()
            .collect();
        grouped.sort();
        assert_eq!(found, grouped);
    }
}
