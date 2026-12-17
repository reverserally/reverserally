use super::math::V3;
use anyhow::{Result, ensure};

/// Byte ownership is explicit. No platform struct layout, casts or unsafe views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record<const N: usize> {
    pub raw: [u8; N],
}
impl<const N: usize> Default for Record<N> {
    fn default() -> Self {
        Self { raw: [0; N] }
    }
}
impl<const N: usize> Record<N> {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() == N,
            "Expected {N} record bytes, got {}",
            bytes.len()
        );
        let mut record = Self::default();
        record.raw.copy_from_slice(bytes);
        Ok(record)
    }
    pub fn u16(&self, o: usize) -> u16 {
        u16::from_le_bytes(self.raw[o..o + 2].try_into().expect("record offset"))
    }
    pub fn set_u16(&mut self, o: usize, v: u16) {
        self.raw[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&self, o: usize) -> u32 {
        u32::from_le_bytes(self.raw[o..o + 4].try_into().expect("record offset"))
    }
    pub fn set_u32(&mut self, o: usize, v: u32) {
        self.raw[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn get(&self, o: usize) -> f32 {
        f32::from_bits(self.u32(o))
    }
    pub fn set(&mut self, o: usize, v: f32) {
        self.set_u32(o, v.to_bits());
    }
    pub fn vec(&self, o: usize) -> V3 {
        [self.get(o), self.get(o + 4), self.get(o + 8)]
    }
    pub fn set_vec(&mut self, o: usize, v: V3) {
        for (i, v) in v.into_iter().enumerate() {
            self.set(o + 4 * i, v);
        }
    }
}
pub type CarRecord = Record<404>;
pub type Definition = Record<1344>;
pub type ObjectRecord = Record<52>;
pub type PitRecord = Record<392>;
pub type ParticleRecord = Record<28>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vehicle {
    pub state: CarRecord,
    pub definition: Definition,
}
impl Vehicle {
    pub fn from_bytes(state: &[u8], definition: &[u8]) -> Result<Self> {
        let definition = Definition::from_bytes(definition)?;
        ensure!(
            definition.raw[0xbd] <= 10,
            "Wheel point layout exceeds car record"
        );
        Ok(Self {
            state: CarRecord::from_bytes(state)?,
            definition,
        })
    }
    pub fn param(&self, o: usize) -> f32 {
        self.definition.get(o)
    }
    pub fn point_offset(&self) -> usize {
        0xe8 + 12 * usize::from(self.definition.raw[0xbd])
    }
    pub fn point(&self, i: usize) -> V3 {
        assert!(i < 4);
        self.state.vec(self.point_offset() + 12 * i)
    }
    pub fn set_point(&mut self, i: usize, v: V3) {
        assert!(i < 4);
        self.state.set_vec(self.point_offset() + 12 * i, v);
    }
    pub fn wheel(&self, i: usize) -> V3 {
        assert!(i < 4);
        self.definition.vec(0x504 + 12 * i)
    }
    pub fn basis(&self, i: usize) -> V3 {
        assert!(i < 3);
        self.state.vec(0x7c + 12 * i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_bits_and_clone_ownership() {
        let mut car = CarRecord::default();
        car.set_u32(0x58, 0xffc01234);
        car.set(0x64, -0.0);
        let mut copy = car.clone();
        copy.set(0x64, 1.0);
        assert_eq!(car.u32(0x58), 0xffc01234);
        assert_eq!(car.get(0x64).to_bits(), 0x80000000);
        assert_ne!(copy, car);
        assert!(CarRecord::from_bytes(&[0; 403]).is_err());
    }
    #[test]
    fn largest_point_layout_stays_inside_record() {
        let mut definition = [0; 1344];
        definition[0xbd] = 10;
        let mut v = Vehicle::from_bytes(&[0; 404], &definition).unwrap();
        v.set_point(3, [1., 2., 3.]);
        assert_eq!(v.point(3), [1., 2., 3.]);
        assert_eq!(v.point_offset() + 48, 400);
        definition[0xbd] = 11;
        assert!(Vehicle::from_bytes(&[0; 404], &definition).is_err());
    }
}
