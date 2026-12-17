//! Fixed-width little-endian records for mutable world state.
use anyhow::{Result, ensure};

#[derive(Default)]
pub(super) struct Writer(pub Vec<u8>);
impl Writer {
    pub fn usize(&mut self, value: usize) {
        self.u64(value as u64);
    }
    pub fn u64(&mut self, value: u64) {
        self.0.extend(value.to_le_bytes());
    }
    pub fn bool(&mut self, value: bool) {
        self.0.push(u8::from(value));
    }
    pub fn f32(&mut self, value: f32) {
        self.0.extend(value.to_le_bytes());
    }
    pub fn f64(&mut self, value: f64) {
        self.0.extend(value.to_le_bytes());
    }
    pub fn optional_u64(&mut self, value: Option<u64>) {
        self.bool(value.is_some());
        self.u64(value.unwrap_or(0));
    }
    pub fn optional_usize(&mut self, value: Option<usize>) {
        self.optional_u64(value.map(|v| v as u64));
    }
}

pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
    pub fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self
            .offset
            .checked_add(N)
            .ok_or_else(|| anyhow::anyhow!("State record overflow"))?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| anyhow::anyhow!("Truncated state record"))?;
        self.offset = end;
        Ok(bytes.try_into()?)
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    pub fn usize(&mut self) -> Result<usize> {
        Ok(self.u64()?.try_into()?)
    }
    pub fn bool(&mut self) -> Result<bool> {
        let [value] = self.bytes()?;
        ensure!(value <= 1, "Invalid state flag");
        Ok(value != 0)
    }
    pub fn f32(&mut self) -> Result<f32> {
        let value = f32::from_le_bytes(self.bytes()?);
        ensure!(value.is_finite(), "Nonfinite state coordinate");
        Ok(value)
    }
    pub fn f64(&mut self) -> Result<f64> {
        let value = f64::from_le_bytes(self.bytes()?);
        ensure!(value.is_finite(), "Nonfinite state coordinate");
        Ok(value)
    }
    pub fn optional_u64(&mut self) -> Result<Option<u64>> {
        let present = self.bool()?;
        let value = self.u64()?;
        ensure!(present || value == 0, "Nonzero absent state value");
        Ok(present.then_some(value))
    }
    pub fn optional_usize(&mut self) -> Result<Option<usize>> {
        self.optional_u64()?
            .map(usize::try_from)
            .transpose()
            .map_err(Into::into)
    }
    pub fn count(&mut self, stride: usize) -> Result<usize> {
        let count = self.usize()?;
        ensure!(
            count <= (self.bytes.len() - self.offset) / stride,
            "Invalid state record count"
        );
        Ok(count)
    }
    pub fn finish(self) -> Result<()> {
        ensure!(
            self.offset == self.bytes.len(),
            "Trailing state record bytes"
        );
        Ok(())
    }
}
