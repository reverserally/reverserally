//! Hash the canonical field snapshot without materializing its bytes or JSON.
use crate::physics::{
    fields::{Data, View},
    world::World,
};
use anyhow::Result;
use sha2::{Digest, Sha256};

pub fn fingerprint(world: &World) -> Result<String> {
    hash_fields(world.field_views())
}

fn hash_fields(fields: Vec<View<'_>>) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(b"[");
    for (i, field) in fields.into_iter().enumerate() {
        if i != 0 {
            hash.update(b",");
        }
        // Match reference::Field's canonical serialization, including escaping.
        hash.update(b"{\"path\":");
        hash.update(serde_json::to_vec(&field.path)?);
        hash.update(b",\"layout\":");
        hash.update(serde_json::to_vec(&field.layout)?);
        hash.update(b",\"hex\":\"");
        match field.data {
            Data::Borrowed(bytes) => hex(&mut hash, bytes.iter().copied()),
            Data::Owned(bytes) => hex(&mut hash, bytes.into_iter()),
            Data::PagedBytes(bytes) => hex(&mut hash, bytes.iter().copied()),
            Data::PagedU16(words) => hex(&mut hash, words.iter().flat_map(|v| v.to_le_bytes())),
        }
        hash.update(b"\"}");
    }
    hash.update(b"]");
    Ok(crate::assets::hex(&hash.finalize()))
}

fn hex(hash: &mut Sha256, bytes: impl Iterator<Item = u8>) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut buffer = [0; 8192];
    let mut used = 0;
    for byte in bytes {
        buffer[used] = DIGITS[usize::from(byte >> 4)];
        buffer[used + 1] = DIGITS[usize::from(byte & 15)];
        used += 2;
        if used == buffer.len() {
            hash.update(buffer);
            used = 0;
        }
    }
    hash.update(&buffer[..used]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{physics::paged::Paged, reference::Field};

    fn digest(value: &impl serde::Serialize) -> Result<String> {
        Ok(crate::assets::sha256(&serde_json::to_vec(value)?))
    }

    #[test]
    fn streamed_fingerprint_matches_complete_gr1_and_gr2_worlds() {
        use crate::{
            assets::{car, track::Track},
            physics::world::Participant,
        };
        let root = std::path::Path::new(env!("GAME_ROOT")).join("assets");
        let car = car::decode_pack(&std::fs::read(root.join("cars/RR/ReverseRally.car")).unwrap())
            .unwrap()
            .remove(1);
        for path in ["tracks/RR/kaward.trk", "tracks/RR/Aragon.track"] {
            let track = Track::decode(&std::fs::read(root.join(path)).unwrap()).unwrap();
            let mut world = World::construct(
                &track,
                &[Participant {
                    id: "Player".into(),
                    car: car.clone(),
                    skill: None,
                }],
                0,
                Default::default(),
                0,
                Some(3),
                false,
            )
            .unwrap();
            let before = fingerprint(&world).unwrap();
            assert_eq!(before, digest(&super::super::capture(&world)).unwrap());
            world.material[4096] ^= 1;
            world.drawing.pixels[4096] ^= 1;
            world.drawing.depth[4096] ^= 0x1234;
            let after = fingerprint(&world).unwrap();
            assert_ne!(before, after);
            assert_eq!(after, digest(&super::super::capture(&world)).unwrap());
        }
    }

    #[test]
    fn streamed_fingerprint_matches_snapshot_encoding_for_all_field_spans() {
        let bytes: Vec<u8> = (0..8457).map(|n| n as u8).collect();
        let pages: Paged<u8> = bytes.clone().into();
        let words: Paged<u16> = (0..8457).map(|n| (n * 131) as u16).collect();
        let views = vec![
            View {
                path: "\"\\\nü".into(),
                layout: "u8".into(),
                data: Data::Borrowed(&bytes),
            },
            View {
                path: "owned".into(),
                layout: "\"\\\n".into(),
                data: Data::Owned(bytes.clone()),
            },
            View {
                path: "pages".into(),
                layout: "u8".into(),
                data: Data::PagedBytes(&pages),
            },
            View {
                path: "words".into(),
                layout: "<u2".into(),
                data: Data::PagedU16(&words),
            },
            View {
                path: "empty".into(),
                layout: "u8".into(),
                data: Data::Borrowed(&[]),
            },
        ];
        let fields: Vec<_> = views
            .iter()
            .map(|v| {
                let mut bytes = Vec::new();
                v.data.append_to(&mut bytes);
                Field {
                    path: v.path.clone(),
                    layout: v.layout.clone(),
                    hex: crate::assets::hex(&bytes),
                }
            })
            .collect();
        assert_eq!(hash_fields(views).unwrap(), digest(&fields).unwrap());
        assert_eq!(
            hash_fields(vec![]).unwrap(),
            digest(&Vec::<Field>::new()).unwrap()
        );
    }
}
