#[cfg(test)]
mod tests {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Blob {
        #[serde(with = "crate::assets::bytes")]
        data: Vec<u8>,
    }

    #[test]
    fn recordings_store_raw_blobs_and_read_hexadecimal_text() {
        let blob = Blob {
            data: vec![0, 1, 254, 255],
        };
        let encoded = crate::recording::encode_typed(&blob).unwrap();
        // One map entry: the key, then tag 9 and the four raw bytes.
        assert!(encoded.ends_with(&[9, 4, 0, 0, 0, 0, 1, 254, 255]));
        assert_eq!(
            crate::recording::decode_typed::<Blob>(&encoded).unwrap(),
            blob
        );
        let legacy = serde_json::json!({"data":"0001feff"});
        assert_eq!(serde_json::from_value::<Blob>(legacy).unwrap(), blob);
        let value = crate::recording::decode_value(&encoded).unwrap();
        assert_eq!(serde_json::from_value::<Blob>(value).unwrap(), blob);
        assert!(serde_json::from_value::<Blob>(serde_json::json!({"data":"0g"})).is_err());
    }
}
