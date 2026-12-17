//! Borrow authoritative image fields through decoding and complete-world validation.
use super::{decode_value, slice};
use crate::physics::persistence::{RestoreField, RestoreFields};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::{borrow::Cow, io::Cursor};

pub(super) fn fields<'a>(
    schema: &[(String, String)],
    image: &'a [u8],
) -> Result<(RestoreFields<'a>, Value)> {
    fields_with_race(schema, image, decode_value)
}

pub(super) fn fields_with_race<'a, R>(
    schema: &[(String, String)],
    image: &'a [u8],
    decode_race: impl FnOnce(&'a [u8]) -> Result<R>,
) -> Result<(RestoreFields<'a>, R)> {
    let mut cursor = Cursor::new(image);
    let mut fields = RestoreFields::new();
    for (path, layout) in schema {
        let bytes = slice(&mut cursor)?;
        let data = if layout == "integer" {
            ensure!(bytes.len() == 8, "Invalid integer field");
            Cow::Owned(
                i64::from_le_bytes(bytes.try_into()?)
                    .to_string()
                    .into_bytes(),
            )
        } else {
            Cow::Borrowed(bytes)
        };
        ensure!(
            fields
                .insert(
                    path.clone(),
                    RestoreField {
                        layout: layout.clone(),
                        data
                    }
                )
                .is_none(),
            "Duplicate image field"
        );
    }
    let race = decode_race(slice(&mut cursor)?)?;
    ensure!(
        cursor.position() == image.len() as u64,
        "Trailing state data"
    );
    Ok((fields, race))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::{blob, encode_value};
    use serde_json::json;

    #[test]
    fn borrowed_restore_fields_preserve_bytes_and_reject_bad_framing() {
        let schema = vec![
            ("bytes".into(), "bytes".into()),
            ("count".into(), "integer".into()),
        ];
        let payload = [0, 255, 1, 128, 2];
        let race = json!({"tick":7,"finished":false});
        let mut image = Vec::new();
        blob(&mut image, &payload).unwrap();
        blob(&mut image, &(-123_i64).to_le_bytes()).unwrap();
        blob(&mut image, &encode_value(&race).unwrap()).unwrap();
        let (decoded, restored_race) = fields(&schema, &image).unwrap();
        assert_eq!(restored_race, race);
        assert_eq!(decoded["bytes"].data.as_ref(), payload);
        assert!(matches!(decoded["bytes"].data, Cow::Borrowed(_)));
        assert_eq!(decoded["bytes"].data.as_ptr(), image[4..].as_ptr());
        assert_eq!(decoded["count"].data.as_ref(), b"-123");
        for end in 0..image.len() {
            assert!(fields(&schema, &image[..end]).is_err());
        }
        let mut extra = image.clone();
        extra.push(0);
        assert!(fields(&schema, &extra).is_err());
        let duplicate = vec![("x".into(), "bytes".into()); 2];
        assert!(fields(&duplicate, &image).is_err());
        let mut bad_length = image.clone();
        bad_length[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(fields(&schema, &bad_length).is_err());
        let integer = vec![("x".into(), "integer".into())];
        assert!(fields(&integer, &image).is_err());
    }
}
