//! Authored terrain storage, shared by rendering and authoritative physics.
//! GR1 heights are 64² unsigned bytes; GR2 heights are 256² little-endian f32s.
//! Keeping the original encoding retains every sample bit in saves and replays.
use anyhow::{Result, ensure};

pub const MAX_SURFACE_CELLS: usize = 2048 * 2048;
/// Native GR2 surface IDs to normalized land IDs, preserving base gravel.
/// Green/blue paint keeps separate authored IDs while sharing white kerb physics.
pub const GR2_SURFACES: [u8; 14] = [0, 1, 2, 3, 6, 4, 7, 8, 12, 9, 11, 10, 13, 14];

/// Original RR paint colours for normalized GR2 land IDs 13 and 14.
pub const GR2_TARMAC_COLORS: [[u8; 3]; 2] = [[80, 123, 62], [60, 112, 170]];

/// Original RR road albedo for runtime materials 0..=7 on native GR2 tracks:
/// oil (0), Tarmac 2 (1), Tarmac 1 (2), then the darker rubber that tyre marks
/// advance towards 7. GR2 draws oil black and Tarmac 1 about a fifth darker
/// than Tarmac 2, and authors dither them into each other for racing lines,
/// run-off and aprons; the GR1 palette shades are too close to show it. After
/// the ground shader's dark lift, a clear-noon race renders these near GR2's
/// own previews.
pub const GR2_ROAD_SHADES: [[u8; 3]; 8] = [
    [0, 0, 0],
    [41, 41, 42],
    [31, 31, 32],
    [28, 28, 29],
    [25, 25, 26],
    [22, 22, 23],
    [19, 19, 20],
    [16, 16, 17],
];

/// Surface beneath GR1 loose material 40..47, whose filtered presentation
/// blends a loose particle with its surroundings. Seeding and wheel scatter
/// convert white, yellow and red paint to 45, 46 and 47 respectively. Loose
/// material over grass or dirt (42) blends with grass; physics restores it to
/// dirt 12. Every loose ID itself draws GR1's grey, including over paint.
pub const LOOSE_BASE: [u8; 8] = [0, 1, 8, 16, 20, 28, 32, 36];

/// Appearance stays tied to authored paint while physics uses white tarmac.
/// Loose material (45) covers the paint, as it does on GR1 markings.
pub fn gr2_paint_channel(authored: u8, material: u8, runtime: bool) -> Option<usize> {
    if matches!(authored, 13 | 14) && (!runtime || matches!(material, 28..=31)) {
        Some(usize::from(authored - 13))
    } else {
        None
    }
}

pub fn valid_surface_len(len: usize) -> bool {
    matches!(len, 262144 | MAX_SURFACE_CELLS)
}

pub fn surface_side(len: usize) -> usize {
    debug_assert!(valid_surface_len(len));
    match len {
        262144 => 512,
        MAX_SURFACE_CELLS => 2048,
        _ => len.isqrt(),
    }
}

pub fn height_side(bytes: &[u8]) -> usize {
    if bytes.len() == 4096 { 64 } else { 256 }
}

pub fn height_scale(bytes: &[u8]) -> f32 {
    if bytes.len() == 4096 { 0.05 } else { 18.0 }
}

pub fn height_sample(bytes: &[u8], index: usize) -> f32 {
    if bytes.len() == 4096 {
        f32::from(bytes[index])
    } else {
        f32::from_le_bytes(bytes[index * 4..index * 4 + 4].try_into().unwrap())
    }
}

pub fn validate_heights(bytes: &[u8]) -> Result<()> {
    ensure!(
        matches!(bytes.len(), 4096 | 262144),
        "Invalid heightmap encoding/size"
    );
    if bytes.len() != 4096 {
        ensure!(
            bytes.as_chunks::<4>().0.iter().all(|b| {
                let h = f32::from_le_bytes(*b);
                h.is_finite() && (0.0..=1.0).contains(&h)
            }),
            "GR2 height samples must be finite and normalized to 0..1"
        );
    }
    Ok(())
}
