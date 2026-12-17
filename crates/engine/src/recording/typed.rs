//! Direct Serde encoding and decoding of the recording's bounded binary value format.
//! No intermediate JSON tree; object fields retain canonical key ordering.
use serde::ser::{self, Serialize, SerializeMap, SerializeSeq, SerializeStruct};
use std::{collections::BTreeMap, fmt};

#[derive(Debug)]
pub struct Error(String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for Error {}
impl ser::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}
type Result<T> = std::result::Result<T, Error>;
fn error(message: &str) -> Error {
    Error(message.into())
}

pub fn encode<T: Serialize + ?Sized>(value: &T) -> anyhow::Result<Vec<u8>> {
    encode_limited(value, super::LIMIT)
}
/// Encode with a larger bound than ordinary recording values, for complete
/// checkpoints and initial embedded assets.
pub fn encode_limited<T: Serialize + ?Sized>(value: &T, limit: usize) -> anyhow::Result<Vec<u8>> {
    let mut encoder = Encoder {
        out: Vec::new(),
        depth: 0,
        hex: false,
        limit,
    };
    value.serialize(&mut encoder)?;
    Ok(encoder.out)
}
struct Encoder {
    out: Vec<u8>,
    depth: usize,
    hex: bool,
    limit: usize,
}
impl Encoder {
    fn append(&mut self, bytes: &[u8]) -> Result<()> {
        if self.out.len().saturating_add(bytes.len()) > self.limit || self.depth >= 64 {
            return Err(error("Replay metadata limit"));
        }
        self.out.extend_from_slice(bytes);
        Ok(())
    }
    fn blob(&mut self, bytes: &[u8]) -> Result<()> {
        let len = u32::try_from(bytes.len()).map_err(|_| error("Replay value too large"))?;
        self.append(&len.to_le_bytes())?;
        self.append(bytes)
    }
    fn compound(&mut self, object: bool) -> Result<Compound<'_>> {
        self.append(&[if object { 8 } else { 7 }])?;
        let at = self.out.len();
        self.append(&[0; 4])?;
        self.depth += 1;
        Ok(Compound {
            encoder: self,
            at,
            count: 0,
            fields: object.then(BTreeMap::new),
            key: None,
            bytes: 0,
        })
    }
}
struct Compound<'a> {
    encoder: &'a mut Encoder,
    at: usize,
    count: u32,
    fields: Option<BTreeMap<String, Vec<u8>>>,
    key: Option<String>,
    bytes: usize,
}
impl Compound<'_> {
    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.count = self
            .count
            .checked_add(1)
            .ok_or_else(|| error("Replay array limit"))?;
        value.serialize(&mut *self.encoder)
    }
    fn field<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) -> Result<()> {
        if key.len() > 1024 {
            return Err(error("Oversized replay key"));
        }
        let mut child = Encoder {
            out: Vec::new(),
            depth: self.encoder.depth,
            hex: key == "hex" || key.ends_with("_hex"),
            limit: self.encoder.limit,
        };
        value.serialize(&mut child)?;
        self.bytes = self.bytes.saturating_add(4 + key.len() + child.out.len());
        if self.bytes > self.encoder.limit {
            return Err(error("Replay metadata limit"));
        }
        if self
            .fields
            .as_mut()
            .unwrap()
            .insert(key.into(), child.out)
            .is_some()
        {
            return Err(error("Duplicate replay key"));
        }
        self.count += 1;
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        self.encoder.depth -= 1;
        self.encoder.out[self.at..self.at + 4].copy_from_slice(&self.count.to_le_bytes());
        if let Some(fields) = self.fields.take() {
            for (key, value) in fields {
                self.encoder.blob(key.as_bytes())?;
                self.encoder.append(&value)?;
            }
        }
        Ok(())
    }
}
macro_rules! signed {
    ($($name:ident($ty:ty)),*) => { $(fn $name(self, value: $ty) -> Result<()> { self.serialize_i64(i64::from(value)) })* };
}
macro_rules! unsigned {
    ($($name:ident($ty:ty)),*) => { $(fn $name(self, value: $ty) -> Result<()> { self.serialize_u64(u64::from(value)) })* };
}
impl<'a> ser::Serializer for &'a mut Encoder {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Variant<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Variant<'a>;
    /// A binary format: byte buffers stay raw blobs rather than text.
    fn is_human_readable(&self) -> bool {
        false
    }
    fn serialize_bool(self, value: bool) -> Result<()> {
        self.append(&[if value { 2 } else { 1 }])
    }
    signed!(serialize_i8(i8), serialize_i16(i16), serialize_i32(i32));
    unsigned!(serialize_u8(u8), serialize_u16(u16), serialize_u32(u32));
    fn serialize_i64(self, value: i64) -> Result<()> {
        if value >= 0 {
            return self.serialize_u64(value as u64);
        }
        self.append(&[3])?;
        self.append(&value.to_le_bytes())
    }
    fn serialize_u64(self, value: u64) -> Result<()> {
        self.append(&[4])?;
        self.append(&value.to_le_bytes())
    }
    fn serialize_f32(self, value: f32) -> Result<()> {
        self.serialize_f64(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<()> {
        if !value.is_finite() {
            return Err(error("Nonfinite metadata"));
        }
        self.append(&[5])?;
        self.append(&value.to_le_bytes())
    }
    fn serialize_char(self, value: char) -> Result<()> {
        self.serialize_str(value.encode_utf8(&mut [0; 4]))
    }
    fn serialize_str(self, value: &str) -> Result<()> {
        if self.hex {
            self.append(&[9])?;
            self.blob(&crate::reference::unhex(value).map_err(|e| error(&e.to_string()))?)
        } else {
            self.append(&[6])?;
            self.blob(value.as_bytes())
        }
    }
    /// Byte buffers are one raw blob, as hexadecimal fields are.
    fn serialize_bytes(self, value: &[u8]) -> Result<()> {
        self.append(&[9])?;
        self.blob(value)
    }
    fn serialize_none(self) -> Result<()> {
        self.serialize_unit()
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<()> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<()> {
        self.append(&[0])
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<()> {
        self.serialize_unit()
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, variant: &'static str) -> Result<()> {
        self.serialize_str(variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<()> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<()> {
        let mut map = self.compound(true)?;
        map.field(variant, value)?;
        map.finish()
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>> {
        self.compound(false)
    }
    fn serialize_tuple(self, len: usize) -> Result<Compound<'a>> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<Compound<'a>> {
        self.serialize_seq(Some(len))
    }
    /// Data-carrying variants are one-entry maps from the variant name, as
    /// in JSON.
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Variant<'a>> {
        Ok(Variant {
            encoder: self,
            variant,
            object: false,
            items: Vec::new(),
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Compound<'a>> {
        self.compound(true)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Compound<'a>> {
        self.compound(true)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Variant<'a>> {
        Ok(Variant {
            encoder: self,
            variant,
            object: true,
            items: Vec::new(),
        })
    }
}
/// A tuple or struct variant, written once complete as `{variant: [..]}` or
/// `{variant: {..}}`.
struct Variant<'a> {
    encoder: &'a mut Encoder,
    variant: &'static str,
    object: bool,
    items: Vec<(&'static str, Vec<u8>)>,
}
impl Variant<'_> {
    fn item<T: Serialize + ?Sized>(&mut self, key: &'static str, value: &T) -> Result<()> {
        let mut child = Encoder {
            out: Vec::new(),
            depth: self.encoder.depth + 2,
            hex: key == "hex" || key.ends_with("_hex"),
            limit: self.encoder.limit,
        };
        value.serialize(&mut child)?;
        self.items.push((key, child.out));
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        let count = u32::try_from(self.items.len()).map_err(|_| error("Replay array limit"))?;
        let encoder = self.encoder;
        encoder.append(&[8])?;
        encoder.append(&1u32.to_le_bytes())?;
        encoder.blob(self.variant.as_bytes())?;
        encoder.append(&[if self.object { 8 } else { 7 }])?;
        encoder.append(&count.to_le_bytes())?;
        if self.object {
            self.items.sort_by_key(|(key, _)| *key);
            if self.items.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                return Err(error("Duplicate replay key"));
            }
        }
        for (key, value) in self.items {
            if self.object {
                encoder.blob(key.as_bytes())?;
            }
            encoder.append(&value)?;
        }
        Ok(())
    }
}
impl ser::SerializeTupleVariant for Variant<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.item("", value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl ser::SerializeStructVariant for Variant<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<()> {
        self.item(key, value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.element(value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl ser::SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.element(value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl ser::SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        self.element(value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<()> {
        self.field(key, value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}
impl SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<()> {
        let mut encoder = Encoder {
            out: Vec::new(),
            depth: self.encoder.depth,
            hex: false,
            limit: self.encoder.limit,
        };
        key.serialize(&mut encoder)?;
        // Integer and boolean keys are their text, as JSON object keys are.
        let number = |bytes: &[u8]| -> [u8; 8] { bytes[1..9].try_into().unwrap() };
        self.key = Some(match encoder.out.first() {
            Some(6) => String::from_utf8(encoder.out[5..].to_vec())
                .map_err(|_| error("Invalid replay key"))?,
            Some(3) => i64::from_le_bytes(number(&encoder.out)).to_string(),
            Some(4) => u64::from_le_bytes(number(&encoder.out)).to_string(),
            Some(1) => "false".into(),
            Some(2) => "true".into(),
            _ => return Err(error("Replay keys must be strings")),
        });
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<()> {
        let key = self.key.take().ok_or_else(|| error("Missing replay key"))?;
        self.field(&key, value)
    }
    fn end(self) -> Result<()> {
        self.finish()
    }
}

use serde::de::{self, DeserializeSeed, IntoDeserializer, Visitor};
impl de::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> anyhow::Result<T> {
    decode_limited(bytes, super::LIMIT, 8_000_000)
}
/// Decode with explicit byte and value-count bounds.
pub fn decode_limited<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    limit: usize,
    nodes: usize,
) -> anyhow::Result<T> {
    if bytes.len() > limit {
        return Err(error("Replay metadata limit").into());
    }
    let mut decoder = Decoder {
        bytes,
        at: 0,
        depth: 0,
        nodes: bytes.len().min(nodes),
    };
    let value = T::deserialize(&mut decoder)?;
    if decoder.at != bytes.len() {
        return Err(error("Trailing binary metadata").into());
    }
    Ok(value)
}
struct Decoder<'de> {
    bytes: &'de [u8],
    at: usize,
    depth: usize,
    nodes: usize,
}
impl<'de> Decoder<'de> {
    fn take(&mut self, count: usize) -> Result<&'de [u8]> {
        let end = self
            .at
            .checked_add(count)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| error("Invalid replay length"))?;
        let bytes = &self.bytes[self.at..end];
        self.at = end;
        Ok(bytes)
    }
    fn number<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn count(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.number()?) as usize)
    }
    fn blob(&mut self) -> Result<&'de [u8]> {
        let count = self.count()?;
        self.take(count)
    }
    fn start(&mut self) -> Result<u8> {
        if self.depth >= 64 || self.nodes == 0 {
            return Err(error("Replay metadata limit"));
        }
        self.nodes -= 1;
        Ok(self.take(1)?[0])
    }
}
struct Sequence<'a, 'de> {
    decoder: &'a mut Decoder<'de>,
    remaining: usize,
}
impl<'de> de::SeqAccess<'de> for &mut Sequence<'_, 'de> {
    type Error = Error;
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        if self.remaining == 0 {
            return Ok(None);
        }
        self.remaining -= 1;
        seed.deserialize(&mut *self.decoder).map(Some)
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining.min(4096))
    }
}
struct Mapping<'a, 'de> {
    decoder: &'a mut Decoder<'de>,
    remaining: usize,
    pending: bool,
    keys: std::collections::BTreeSet<&'de str>,
}
impl<'de> de::MapAccess<'de> for &mut Mapping<'_, 'de> {
    type Error = Error;
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>> {
        if self.pending {
            return Err(error("Missing replay map value"));
        }
        if self.remaining == 0 {
            return Ok(None);
        }
        let key =
            std::str::from_utf8(self.decoder.blob()?).map_err(|_| error("Invalid replay key"))?;
        if key.len() > 1024 || !self.keys.insert(key) {
            return Err(error("Duplicate or oversized replay key"));
        }
        self.pending = true;
        seed.deserialize(Key(key)).map(Some)
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value> {
        if !self.pending {
            return Err(error("Missing replay map key"));
        }
        self.pending = false;
        self.remaining -= 1;
        seed.deserialize(&mut *self.decoder)
    }
    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining.min(4096))
    }
}
/// A map key: text, which integer and boolean keys parse from, as JSON
/// object keys do.
struct Key<'de>(&'de str);
macro_rules! parsed_key {
    ($($method:ident => $visit:ident),*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
            visitor.$visit(self.0.parse().map_err(|_| error("Invalid replay key"))?)
        }
    )*};
}
impl<'de> de::Deserializer<'de> for Key<'de> {
    type Error = Error;
    fn is_human_readable(&self) -> bool {
        false
    }
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_borrowed_str(self.0)
    }
    parsed_key! {
        deserialize_bool => visit_bool,
        deserialize_i8 => visit_i8, deserialize_i16 => visit_i16,
        deserialize_i32 => visit_i32, deserialize_i64 => visit_i64,
        deserialize_u8 => visit_u8, deserialize_u16 => visit_u16,
        deserialize_u32 => visit_u32, deserialize_u64 => visit_u64
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_enum(de::value::BorrowedStrDeserializer::new(self.0))
    }
    serde::forward_to_deserialize_any! {
        i128 u128 f32 f64 char str string bytes byte_buf option unit unit_struct
        seq tuple tuple_struct map struct identifier ignored_any
    }
}
/// A data-carrying variant: the name, then its value.
struct Tagged<'a, 'de> {
    decoder: &'a mut Decoder<'de>,
    name: &'de str,
}
impl<'a, 'de> de::EnumAccess<'de> for Tagged<'a, 'de> {
    type Error = Error;
    type Variant = Self;
    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self)> {
        let name = seed.deserialize(de::value::BorrowedStrDeserializer::<Error>::new(self.name))?;
        Ok((name, self))
    }
}
impl<'de> de::VariantAccess<'de> for Tagged<'_, 'de> {
    type Error = Error;
    fn unit_variant(self) -> Result<()> {
        <() as serde::Deserialize>::deserialize(&mut *self.decoder)
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value> {
        seed.deserialize(&mut *self.decoder)
    }
    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value> {
        de::Deserializer::deserialize_any(&mut *self.decoder, visitor)
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        de::Deserializer::deserialize_any(&mut *self.decoder, visitor)
    }
}
impl<'de> de::Deserializer<'de> for &mut Decoder<'de> {
    type Error = Error;
    /// A binary format: byte buffers arrive as raw blobs rather than text.
    fn is_human_readable(&self) -> bool {
        false
    }
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match self.start()? {
            0 => visitor.visit_unit(),
            1 => visitor.visit_bool(false),
            2 => visitor.visit_bool(true),
            3 => visitor.visit_i64(i64::from_le_bytes(self.number()?)),
            4 => visitor.visit_u64(u64::from_le_bytes(self.number()?)),
            5 => {
                let value = f64::from_le_bytes(self.number()?);
                if !value.is_finite() {
                    return Err(error("Nonfinite metadata"));
                }
                visitor.visit_f64(value)
            }
            10 => {
                let value = f32::from_le_bytes(self.number()?);
                if !value.is_finite() {
                    return Err(error("Nonfinite metadata"));
                }
                visitor.visit_f64(f64::from(value))
            }
            6 => visitor.visit_borrowed_str(
                std::str::from_utf8(self.blob()?).map_err(|_| error("Invalid replay text"))?,
            ),
            9 => visitor.visit_string(crate::assets::hex(self.blob()?)),
            7 => {
                let remaining = self.count()?;
                if remaining > self.nodes {
                    return Err(error("Replay array limit"));
                }
                self.depth += 1;
                let mut sequence = Sequence {
                    decoder: self,
                    remaining,
                };
                let value = visitor.visit_seq(&mut sequence)?;
                if sequence.remaining != 0 {
                    return Err(error("Unconsumed replay array"));
                }
                self.depth -= 1;
                Ok(value)
            }
            8 => {
                let remaining = self.count()?;
                if remaining > self.nodes {
                    return Err(error("Replay map limit"));
                }
                self.depth += 1;
                let mut map = Mapping {
                    decoder: self,
                    remaining,
                    pending: false,
                    keys: Default::default(),
                };
                let value = visitor.visit_map(&mut map)?;
                if map.remaining != 0 || map.pending {
                    return Err(error("Unconsumed replay map"));
                }
                self.depth -= 1;
                Ok(value)
            }
            _ => Err(error("Unknown binary value tag")),
        }
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        if self.bytes.get(self.at) == Some(&0) {
            self.start()?;
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        // A unit variant is its name; a data-carrying one, a one-entry map.
        if self.bytes.get(self.at) != Some(&8) {
            let value = <String as serde::Deserialize>::deserialize(self)?;
            return visitor.visit_enum(value.into_deserializer());
        }
        self.start()?;
        if self.count()? != 1 {
            return Err(error("Invalid replay enum"));
        }
        let name = std::str::from_utf8(self.blob()?).map_err(|_| error("Invalid replay key"))?;
        self.depth += 1;
        let value = visitor.visit_enum(Tagged {
            decoder: &mut *self,
            name,
        })?;
        self.depth -= 1;
        Ok(value)
    }
    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        if self.bytes.get(self.at) == Some(&9) {
            self.start()?;
            return visitor.visit_borrowed_bytes(self.blob()?);
        }
        self.deserialize_any(visitor)
    }
    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_bytes(visitor)
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string
        unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_values_match_canonical_binary_metadata() {
        #[derive(serde::Serialize)]
        struct Data<'a> {
            zero: f64,
            signed: i64,
            bytes_hex: &'a str,
            empty: Option<u8>,
            values: Vec<(bool, f64)>,
        }
        let typed = Data {
            zero: -0.,
            signed: -42,
            bytes_hex: "00abff",
            empty: None,
            values: vec![(true, f64::MIN_POSITIVE), (false, 0.1)],
        };
        let reference = serde_json::to_value(&typed).unwrap();
        assert_eq!(
            encode(&typed).unwrap(),
            crate::recording::encode_value(&reference).unwrap()
        );
        for value in [
            json!(null),
            json!([0, u64::MAX, i64::MIN, [], {}, "åäö"]),
            reference,
        ] {
            let bytes = encode(&value).unwrap();
            assert_eq!(bytes, crate::recording::encode_value(&value).unwrap());
            assert_eq!(crate::recording::decode_value(&bytes).unwrap(), value);
        }
    }

    #[test]
    fn typed_values_take_integer_keys_and_data_variants_as_json_does() {
        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        enum Shape {
            Unit,
            Newtype(u8),
            Tuple(i32, f64),
            Struct { name: String, bytes_hex: String },
        }
        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct Data {
            styles: BTreeMap<usize, u8>,
            signed: BTreeMap<i64, bool>,
            shapes: Vec<Shape>,
            keyed: BTreeMap<String, Shape>,
        }
        let data = Data {
            styles: [(7, 2), (12, 0)].into(),
            signed: [(-3, true), (40, false)].into(),
            shapes: vec![
                Shape::Unit,
                Shape::Newtype(4),
                Shape::Tuple(-1, 0.5),
                Shape::Struct {
                    name: "a".into(),
                    bytes_hex: "00ff".into(),
                },
            ],
            keyed: [("x".into(), Shape::Newtype(1))].into(),
        };
        let bytes = encode(&data).unwrap();
        let json = serde_json::to_value(&data).unwrap();
        assert_eq!(bytes, crate::recording::encode_value(&json).unwrap());
        assert_eq!(decode::<Data>(&bytes).unwrap(), data);
        assert_eq!(crate::recording::decode_value(&bytes).unwrap(), json);
        let flags: BTreeMap<bool, u8> = [(false, 0), (true, 1)].into();
        assert_eq!(
            decode::<BTreeMap<bool, u8>>(&encode(&flags).unwrap()).unwrap(),
            flags
        );
        // A variant map holds exactly one entry.
        let two = crate::recording::encode_value(&json!({"Newtype": 1, "Unit": null})).unwrap();
        assert!(decode::<Shape>(&two).is_err());
        assert!(decode::<BTreeMap<usize, u8>>(&encode(&json!({"x": 1})).unwrap()).is_err());
    }

    #[test]
    fn typed_encoder_rejects_nonfinite_deep_and_oversized_values() {
        assert!(encode(&f64::NAN).is_err());
        assert!(encode(&f64::INFINITY).is_err());
        let mut nested = json!(null);
        for _ in 0..64 {
            nested = json!([nested]);
        }
        assert!(encode(&nested).is_err());
        assert!(encode(&"x".repeat(super::super::LIMIT)).is_err());
    }

    #[test]
    fn typed_decoder_preserves_values_and_rejects_malformed_input() {
        use serde_json::Value;
        let value =
            json!({"nested":[null, true, -42, u64::MAX, -0.0, 0.1, "åäö", {"bytes_hex":"00ff"}]});
        let bytes = crate::recording::encode_value(&value).unwrap();
        assert_eq!(decode::<Value>(&bytes).unwrap(), value);
        assert_eq!(
            decode::<Vec<f64>>(&encode(&vec![-0.0, f64::MIN_POSITIVE]).unwrap())
                .unwrap()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            vec![(-0.0f64).to_bits(), f64::MIN_POSITIVE.to_bits()]
        );
        for end in 0..bytes.len() {
            assert!(
                decode::<Value>(&bytes[..end]).is_err(),
                "Accepted truncation at {end}"
            );
        }
        let mut trailing = bytes;
        trailing.push(0);
        assert!(decode::<Value>(&trailing).is_err());
        // Duplicate keys, impossible lengths, unknown tags, nonfinite numbers,
        // and nesting limits must fail before unbounded allocation or recursion.
        for invalid in [
            vec![8, 2, 0, 0, 0, 1, 0, 0, 0, b'a', 0, 1, 0, 0, 0, b'a', 0],
            vec![7, 255, 255, 255, 255],
            vec![6, 255, 255, 255, 255],
            vec![255],
            [vec![5], f64::NAN.to_le_bytes().to_vec()].concat(),
            [[7, 1, 0, 0, 0].repeat(64), vec![0]].concat(),
        ] {
            assert!(decode::<Value>(&invalid).is_err());
        }
    }
}
