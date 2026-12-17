//! Byte buffers in serialized data, for `#[serde(with = "...")]`. Recording
//! and network encoders keep them as raw blobs. Values written before typed
//! buffers carried hexadecimal text, which still reads.
use serde::{Deserializer, Serializer, de};

pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    // JSON text hands a byte request the characters of a string, so text
    // formats say what they hold: hexadecimal text or an array of numbers.
    if deserializer.is_human_readable() {
        deserializer.deserialize_any(Visitor)
    } else {
        deserializer.deserialize_byte_buf(Visitor)
    }
}

struct Visitor;
impl<'de> de::Visitor<'de> for Visitor {
    type Value = Vec<u8>;
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("bytes or hexadecimal text")
    }
    fn visit_bytes<E: de::Error>(self, value: &[u8]) -> Result<Vec<u8>, E> {
        Ok(value.to_vec())
    }
    fn visit_byte_buf<E: de::Error>(self, value: Vec<u8>) -> Result<Vec<u8>, E> {
        Ok(value)
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<Vec<u8>, E> {
        crate::reference::unhex(value).map_err(E::custom)
    }
    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<u8>, A::Error> {
        let mut bytes = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1 << 20));
        while let Some(byte) = seq.next_element()? {
            bytes.push(byte);
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Blob {
        #[serde(with = "super")]
        data: Vec<u8>,
    }

    #[test]
    fn json_text_reads_hexadecimal_and_arrays_as_the_bytes_they_name() {
        let blob = Blob {
            data: vec![0, 1, 254, 255],
        };
        for text in [r#"{"data":"0001feff"}"#, r#"{"data":[0,1,254,255]}"#] {
            assert_eq!(serde_json::from_str::<Blob>(text).unwrap(), blob);
            assert_eq!(
                serde_json::from_slice::<Blob>(text.as_bytes()).unwrap(),
                blob
            );
            assert_eq!(
                serde_json::from_reader::<_, Blob>(text.as_bytes()).unwrap(),
                blob
            );
        }
        // What JSON writers produce reads back the same.
        let written = serde_json::to_vec(&blob).unwrap();
        assert_eq!(serde_json::from_slice::<Blob>(&written).unwrap(), blob);
        assert!(serde_json::from_slice::<Blob>(br#"{"data":"0g"}"#).is_err());
    }
}
