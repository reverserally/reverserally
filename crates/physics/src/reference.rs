//! Lossless named fields for world snapshots, replay and diagnostic logs.
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub path: String,
    pub layout: String,
    pub hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bytes {
    pub layout: String,
    #[serde(with = "crate::assets::bytes")]
    pub data: Vec<u8>,
}
pub type World = BTreeMap<String, Bytes>;

pub fn unhex(s: &str) -> Result<Vec<u8>> {
    ensure!(s.len().is_multiple_of(2), "Odd hexadecimal length");
    s.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| {
            fn digit(c: u8) -> Result<u8> {
                match c {
                    b'0'..=b'9' => Ok(c - b'0'),
                    b'a'..=b'f' => Ok(c - b'a' + 10),
                    _ => bail!("Noncanonical hexadecimal digit"),
                }
            }
            Ok(digit(b[0])? * 16 + digit(b[1])?)
        })
        .collect()
}
