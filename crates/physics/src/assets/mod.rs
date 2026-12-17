//! Core bounded legacy asset decoders needed by physics and higher engine crates.
pub mod bytes;
pub mod car;
pub mod car_hd;
pub mod files;
pub mod gr2;
pub mod hex_text;
pub mod track;

pub fn display_path(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    {
        text.strip_prefix("\\\\?\\").unwrap_or(&text).to_owned()
    }
    #[cfg(not(windows))]
    {
        text.into_owned()
    }
}

use anyhow::{Result, ensure};

pub struct Reader<'a> {
    data: &'a [u8],
    pub pos: usize,
    end: usize,
}
impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], start: usize, end: usize) -> Result<Self> {
        ensure!(start <= end && end <= data.len(), "Invalid block bounds");
        Ok(Self {
            data,
            pos: start,
            end,
        })
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("Block overflow"))?;
        ensure!(
            end <= self.end,
            "Truncated asset at {:#x}: need {n} bytes",
            self.pos
        );
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?))
    }
    pub fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into()?))
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
}

pub fn cp1252(bytes: &[u8], replace_invalid: bool) -> Result<String> {
    const SPECIAL: [u32; 32] = [
        0x20ac, 0xfffd, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160,
        0x2039, 0x152, 0xfffd, 0x17d, 0xfffd, 0xfffd, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022,
        0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0xfffd, 0x17e, 0x178,
    ];
    let mut result = String::new();
    for &b in bytes.iter().take_while(|&&v| v != 0) {
        let code = if (128..160).contains(&b) {
            SPECIAL[usize::from(b - 128)]
        } else {
            u32::from(b)
        };
        ensure!(
            code != 0xfffd || replace_invalid,
            "Undefined CP1252 name byte {b:#x}"
        );
        result.push(char::from_u32(code).expect("CP1252 scalar"));
    }
    Ok(result)
}

/// The CP1252 byte for `c`, or none outside the code page.
pub fn cp1252_byte(c: char) -> Option<u8> {
    let code = u32::from(c);
    if code < 0x80 || (0xa0..=0xff).contains(&code) {
        return u8::try_from(code).ok();
    }
    (0x80u8..0xa0).find(|&b| cp1252(&[b], false).ok().and_then(|s| s.chars().next()) == Some(c))
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    // Complete-world captures encode megabytes; avoid per-character String pushes.
    let mut digits = vec![0; bytes.len() * 2];
    for (pair, &byte) in digits.as_chunks_mut::<2>().0.iter_mut().zip(bytes) {
        *pair = [
            DIGITS[usize::from(byte >> 4)],
            DIGITS[usize::from(byte & 15)],
        ];
    }
    String::from_utf8(digits).expect("hexadecimal digits are ASCII")
}

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}

#[cfg(test)]
mod hex_tests {
    #[test]
    fn canonical_hex_preserves_all_bytes_and_known_fingerprints() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(super::hex(&[]), "");
        assert_eq!(
            super::hex(&bytes),
            bytes.iter().map(|v| format!("{v:02x}")).collect::<String>()
        );
        assert_eq!(crate::reference::unhex(&super::hex(&bytes)).unwrap(), bytes);
        assert_eq!(
            super::sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
