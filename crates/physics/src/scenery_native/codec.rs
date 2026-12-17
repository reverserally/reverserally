//! Lossless, bounded geometry transport. Coordinates retain their float32 bits.
use super::{MAX_PRIMITIVES, Primitive};
use anyhow::{Result, ensure};

fn valid_kind(kind: u8) -> bool {
    matches!(kind, 1..=30 | 32 | 34..=36) || crate::gr2_objects::get(kind).is_some()
}
fn valid_color(color: u32) -> bool {
    color <= 255 || (0x01000000..=0x01ffffff).contains(&color)
}

const CHUNK_BYTES: usize = 512 * 1024;
pub const MAX_BYTES: usize = 4 + MAX_PRIMITIVES * 54;

pub fn encode(primitives: &[Primitive]) -> Result<Vec<u8>> {
    ensure!(
        primitives.len() <= MAX_PRIMITIVES,
        "Scenery primitive budget exceeded"
    );
    let mut bytes = Vec::with_capacity(4 + primitives.len() * 42);
    bytes.extend_from_slice(&(primitives.len() as u32).to_le_bytes());
    for primitive in primitives {
        let count = match primitive.shape.as_str() {
            "triangle" => 3,
            "box" => 4,
            _ => anyhow::bail!("Invalid scenery shape"),
        };
        ensure!(primitive.points.len() == count, "Invalid scenery primitive");
        ensure!(valid_kind(primitive.kind), "Invalid scenery kind");
        ensure!(valid_color(primitive.color), "Invalid scenery colour");
        bytes.extend_from_slice(&[primitive.kind, count as u8]);
        bytes.extend_from_slice(&primitive.color.to_le_bytes());
        for value in primitive.points.iter().flatten() {
            ensure!(
                value.is_finite() && value.abs() <= 65536.,
                "Invalid scenery coordinate"
            );
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Primitive>> {
    ensure!(
        (4..=MAX_BYTES).contains(&bytes.len()),
        "Invalid scenery size"
    );
    let count = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    ensure!(
        count <= MAX_PRIMITIVES && count <= (bytes.len() - 4) / 42,
        "Invalid scenery count"
    );
    let mut reader = crate::assets::Reader::new(bytes, 4, bytes.len())?;
    let mut primitives = Vec::with_capacity(count);
    for _ in 0..count {
        let kind = reader.u8()?;
        let count = reader.u8()?;
        let color = u32::from_le_bytes(reader.take(4)?.try_into()?);
        ensure!(valid_color(color), "Invalid scenery colour");
        ensure!(valid_kind(kind), "Invalid scenery kind");
        ensure!(matches!(count, 3 | 4), "Invalid scenery shape");
        let mut points = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let mut point = [0.; 3];
            for value in &mut point {
                *value = f32::from_le_bytes(reader.take(4)?.try_into()?);
                ensure!(
                    value.is_finite() && value.abs() <= 65536.,
                    "Invalid scenery coordinate"
                );
            }
            points.push(point);
        }
        primitives.push(Primitive {
            kind,
            shape: if count == 3 { "triangle" } else { "box" }.into(),
            color,
            points,
        });
    }
    ensure!(reader.pos == bytes.len(), "Trailing scenery bytes");
    Ok(primitives)
}

// Bounded string chunks also fit the replay container's per-value limit, even
// when a track uses the maximum admitted geometry budget.
pub fn pack(primitives: &[Primitive]) -> Result<Vec<String>> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    Ok(encode(primitives)?
        .chunks(CHUNK_BYTES)
        .map(|chunk| {
            let mut text = String::with_capacity(chunk.len() * 2);
            for byte in chunk {
                text.push(HEX[(byte >> 4) as usize] as char);
                text.push(HEX[(byte & 15) as usize] as char);
            }
            text
        })
        .collect())
}

pub fn unpack(chunks: &[String]) -> Result<Vec<Primitive>> {
    let mut bytes = Vec::new();
    ensure!(
        chunks.len() <= MAX_BYTES.div_ceil(CHUNK_BYTES),
        "Scenery chunk budget exceeded"
    );
    for chunk in chunks {
        ensure!(
            chunk.len() <= CHUNK_BYTES * 2 && !chunk.is_empty(),
            "Invalid scenery chunk size"
        );
        ensure!(
            bytes.len() + chunk.len() / 2 <= MAX_BYTES,
            "Scenery byte budget exceeded"
        );
        bytes.extend_from_slice(&crate::reference::unhex(chunk)?);
    }
    decode(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_bits_and_chunk_boundaries_round_trip() {
        let p = Primitive {
            kind: 5,
            shape: "triangle".into(),
            color: 255,
            points: vec![[-0., 0.1, -0.1], [65536., -65536., 1.], [2., 3., 4.]],
        };
        let original = vec![p; CHUNK_BYTES / 42 + 1];
        let packed = pack(&original).unwrap();
        assert!(packed.len() > 1);
        let loaded = unpack(&packed).unwrap();
        assert_eq!(encode(&loaded).unwrap(), encode(&original).unwrap());
        assert_eq!(loaded[0].points[0][0].to_bits(), (-0.0f32).to_bits());
    }

    #[test]
    fn malformed_geometry_is_rejected_before_count_allocation() {
        assert!(decode(&u32::MAX.to_le_bytes()).is_err());
        assert!(decode(&[0, 0, 0, 0, 1]).is_err());
        assert!(unpack(&["x0".into()]).is_err());
        assert!(unpack(&["0".into()]).is_err());
        let p = Primitive {
            kind: 1,
            shape: "box".into(),
            color: 0,
            points: vec![[0.; 3]; 4],
        };
        let valid = encode(&[p]).unwrap();
        for length in 0..valid.len() {
            assert!(decode(&valid[..length]).is_err());
        }
        for (offset, value) in [(4, 31), (5, 2)] {
            let mut bytes = valid.clone();
            bytes[offset] = value;
            assert!(decode(&bytes).is_err());
        }
        for value in [f32::NAN, f32::INFINITY, 65537.] {
            let mut bytes = valid.clone();
            bytes[10..14].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&bytes).is_err());
        }
    }
}
