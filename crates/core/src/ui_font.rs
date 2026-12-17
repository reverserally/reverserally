//! Embedded fonts shared by every UI label, including loading and race overlays.
use bevy::{asset::AssetId, prelude::*};

/// Semi-condensed face for Modern HUD names and labels. Numbers stay in Fira Mono.
pub const LABEL: Handle<Font> = bevy::asset::uuid_handle!("6f0e3c55-63f4-4c3b-9d31-2b1d0e6c8a41");
pub const BARLOW_REGULAR: Handle<Font> =
    bevy::asset::uuid_handle!("51084ad2-24a0-449d-87eb-af2ff080ec77");
pub const BARLOW_ITALIC: Handle<Font> =
    bevy::asset::uuid_handle!("ba9546f8-3463-4cfd-8736-c4585cefc21e");

/// Codepoints present in the embedded Barlow Semi Condensed SemiBold face.
/// Text with any other character uses Fira Mono instead of missing glyphs.
const LABEL_COVERAGE: &[(u32, u32)] = &[
    (0x20, 0x7e),
    (0xa0, 0x113),
    (0x116, 0x12b),
    (0x12d, 0x131),
    (0x133, 0x137),
    (0x139, 0x13e),
    (0x140, 0x148),
    (0x14a, 0x14d),
    (0x14f, 0x17e),
    (0x18f, 0x18f),
    (0x192, 0x192),
    (0x1a0, 0x1a1),
    (0x1af, 0x1b0),
    (0x1cd, 0x1ce),
    (0x1d4, 0x1d4),
    (0x1e5, 0x1e5),
    (0x1e7, 0x1e7),
    (0x1e9, 0x1e9),
    (0x1ef, 0x1ef),
    (0x1ff, 0x1ff),
    (0x218, 0x21b),
    (0x21f, 0x21f),
    (0x228, 0x229),
    (0x237, 0x237),
    (0x259, 0x259),
    (0x292, 0x292),
    (0x1e80, 0x1e85),
    (0x1ea0, 0x1ef9),
    (0x2010, 0x2010),
    (0x2013, 0x2014),
    (0x2018, 0x201a),
    (0x201c, 0x201e),
    (0x2020, 0x2022),
    (0x2026, 0x2026),
    (0x2039, 0x203a),
    (0x20ac, 0x20ac),
];

pub fn label_covers(text: &str) -> bool {
    text.chars().all(|c| {
        let c = u32::from(c);
        LABEL_COVERAGE
            .iter()
            .any(|&(first, last)| (first..=last).contains(&c))
    })
}

pub fn configure(app: &mut App) {
    // All UI text uses the default handle. Replace its ASCII-only subset before
    // the first layout so existing widgets keep their sizing and font selection.
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    fonts
        .insert(
            AssetId::default(),
            Font::from_bytes(
                include_bytes!("../../../resources/fonts/FiraMono-Medium.ttf").to_vec(),
            ),
        )
        .expect("The default font asset accepts the embedded Fira Mono font");
    for (handle, bytes) in [
        (
            &LABEL,
            include_bytes!("../../../resources/fonts/BarlowSemiCondensed-SemiBold.ttf").as_slice(),
        ),
        (
            &BARLOW_REGULAR,
            include_bytes!("../../../resources/fonts/BarlowSemiCondensed-Regular.ttf").as_slice(),
        ),
        (
            &BARLOW_ITALIC,
            include_bytes!("../../../resources/fonts/BarlowSemiCondensed-Italic.ttf").as_slice(),
        ),
    ] {
        fonts
            .insert(handle, Font::from_bytes(bytes.to_vec()))
            .expect("Embedded Barlow font");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn label_coverage_accepts_latin_names_and_rejects_scripts_it_lacks() {
        assert!(super::label_covers("ÅB3 Mikael Ölander Đặng"));
        assert!(!super::label_covers("Δ01"));
        assert!(!super::label_covers("Жук"));
        assert!(!super::label_covers("Ĭ"));
    }
}
