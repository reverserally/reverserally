use super::rng::random_word;
use anyhow::{Result, ensure};
/// Runtime material for each normalized GR2 land ID. Native GR2 maps already
/// contain authored surface patterns; GR1 editor imports bake their pattern into
/// those pixels before saving the track. Named Mud and Ice select their
/// car-coefficient endpoints. Interior shades remain available to GR1
/// generation and later material edits.
pub const GR2_MATERIAL: [u8; 16] = [2, 1, 8, 16, 15, 43, 20, 24, 27, 28, 32, 36, 0, 28, 28, 16];

pub fn generate(authored: &[u8], mut state: u32) -> Result<(Vec<u8>, u32)> {
    if authored.len() == crate::terrain_data::MAX_SURFACE_CELLS {
        ensure!(
            authored.iter().all(|&v| v < 16),
            "Invalid GR2 normalized land ID"
        );
        return Ok((
            authored.iter().map(|&v| GR2_MATERIAL[v as usize]).collect(),
            state,
        ));
    }
    ensure!(
        authored.len() == 262144 && authored.iter().all(|&v| v < 16),
        "Complete authored land IDs 0..15 required"
    );
    let mut result = vec![16u8; 262144];
    fn scatter(state: &mut u32, i: usize, width: i32) -> usize {
        let x = (i as i32 % 512 + (random_word(state) as i32 * width) / 32768 - width / 2)
            .clamp(0, 511);
        let z = (i as i32 / 512 + (random_word(state) as i32 * width) / 32768 - width / 2)
            .clamp(0, 511);
        (z * 512 + x) as usize
    }
    for (i, &kind) in authored.iter().enumerate() {
        match kind {
            0 | 1 => {
                result[i] = if result[i] >= 40 {
                    41
                } else if kind == 0 {
                    2
                } else {
                    1
                }
            }
            2 => {
                for _ in 0..3 {
                    let j = scatter(&mut state, i, 5);
                    if result[j] >= 40 {
                        result[j] = 42;
                    } else if result[j] == 16 {
                        result[j] = 8 + (random_word(&mut state) * 5 / 65536) as u8;
                    }
                }
            }
            // Original constructor leaves existing paint and RNG untouched.
            3 | 13..=15 => {}
            4 => {
                result[i] = if result[i] >= 40 {
                    42
                } else {
                    12 + (random_word(&mut state) * 2 / 32768) as u8
                }
            }
            5 => {
                let j = scatter(&mut state, i, 13);
                let v = result[j];
                if v < 40 {
                    result[j] = match v {
                        0 => 40,
                        1..=7 => 41,
                        8..=15 => 42,
                        16..=19 => 43,
                        20..=23 => 44,
                        24..=27 => v,
                        28..=31 => 45,
                        32..=35 => 46,
                        _ => 47,
                    };
                }
            }
            6 => {
                let j = scatter(&mut state, i, 7);
                if result[j] & 0xfc != 24 {
                    result[j] = 20 + (random_word(&mut state) * 5 / 65536) as u8;
                }
                result[i] = if result[i] >= 40 {
                    44
                } else {
                    20 + (random_word(&mut state) * 5 / 65536) as u8
                };
            }
            7 | 8 => {
                result[i] =
                    (if kind == 7 { 24 } else { 26 }) + (random_word(&mut state) * 2 / 32768) as u8
            }
            _ => {
                let (plain, loose) = match kind {
                    9 => (28, 45),
                    10 => (32, 46),
                    11 => (36, 47),
                    _ => (0, 40),
                };
                result[i] = if result[i] >= 40 { loose } else { plain };
            }
        }
    }
    Ok((result, state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gr2_coloured_tarmac_shares_painted_handling_without_rng_or_gr1_changes() {
        let mut land = vec![9; crate::terrain_data::MAX_SURFACE_CELLS];
        land[0] = 13;
        land[1] = 14;
        let (material, seed) = generate(&land, 1234).unwrap();
        assert!(material.iter().all(|&v| v == 28));
        assert_eq!(seed, 1234);
        // The same authored byte remains reserved in ordinary GR1 tracks.
        let (material, seed) = generate(&vec![13; 512 * 512], 1234).unwrap();
        assert!(material.iter().all(|&v| v == 16));
        assert_eq!(seed, 1234);
    }

    #[test]
    fn reserved_land_preserves_material_and_random_state() {
        let seed = 0x12345678;
        for kind in 13..=15 {
            let (material, state) = generate(&vec![kind; 262144], seed).unwrap();
            assert!(material.iter().all(|&v| v == 16));
            assert_eq!(state, seed);
        }
        let mut authored = vec![13; 262144];
        for i in (0..authored.len()).step_by(19) {
            authored[i] = 2;
        }
        for i in (7..authored.len()).step_by(23) {
            authored[i] = 5;
        }
        let expected = generate(&authored, seed).unwrap();
        assert!(expected.0.iter().any(|&v| v != 16));
        for kind in [14, 15] {
            let alternate: Vec<_> = authored
                .iter()
                .map(|&v| if v == 13 { kind } else { v })
                .collect();
            assert_eq!(generate(&alternate, seed).unwrap(), expected);
        }
        authored[0] = 16;
        assert!(generate(&authored, seed).is_err());
    }
}
