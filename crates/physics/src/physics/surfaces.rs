use super::records::Definition;
use anyhow::{Result, ensure};
pub fn index(material: u8) -> usize {
    match material {
        0 => 0,
        1..=7 => 2,
        8..=15 => 4,
        16..=19 => 6,
        20..=23 => 8,
        24..=27 => 10,
        28..=39 => 12,
        _ => 6,
    }
}
pub fn coefficient(definition: &Definition, material: u8, base: usize) -> Result<f32> {
    ensure!(
        material < 48 && [0x2c, 0x64].contains(&base),
        "Invalid surface coefficient request"
    );
    let v = usize::from(material);
    let (o, i, d) = match v {
        0 => return Ok(definition.get(base)),
        1..=7 => (4, v - 1, 6),
        8..=15 => (12, v - 8, 7),
        16..=19 => (20, v - 16, 3),
        20..=23 => (28, v - 20, 3),
        24..=27 => (36, v - 24, 3),
        28..=39 => (44, (v - 28) % 4, 3),
        _ => return Ok(definition.get(base + 52)),
    };
    let (lo, hi) = (definition.get(base + o), definition.get(base + o + 4));
    Ok(((hi - lo) * i as f32) / d as f32 + lo)
}
