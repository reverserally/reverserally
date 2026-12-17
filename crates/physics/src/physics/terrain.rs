use super::math::{V3, sqrt};
use crate::terrain_data::{height_sample, height_scale, height_side, validate_heights};
use anyhow::{Result, ensure};

#[derive(Clone, Debug)]
pub struct Heightmap {
    pub samples: Vec<u8>,
    pub size: f32,
}
impl Heightmap {
    pub fn new(samples: &[u8], size: f32) -> Result<Self> {
        validate_heights(samples)?;
        ensure!(
            size.is_finite() && (1.0..=255.0).contains(&size),
            "Invalid world size"
        );
        let data = samples.to_vec();
        Ok(Self {
            samples: data,
            size,
        })
    }
    fn coordinates(&self, point: V3) -> (V3, usize, usize, f32, f32) {
        let mut point = point;
        for i in [0, 2] {
            point[i] = point[i].clamp(0.0, self.size - 0.001);
        }
        let (gx, gz) = (
            point[0] / (self.size / (height_side(&self.samples) - 1) as f32),
            point[2] / (self.size / (height_side(&self.samples) - 1) as f32),
        );
        let (ix, iz) = (gx as usize, gz as usize);
        (point, ix, iz, gx - ix as f32, gz - iz as f32)
    }
    #[expect(
        clippy::if_same_then_else,
        reason = "native pit setup deliberately uses the opposite first-addend order"
    )]
    pub fn height(&self, point: V3, swapped: bool) -> f32 {
        let (_, ix, iz, x, z) = self.coordinates(point);
        let (a, b) = (1.0 - x, 1.0 - z);
        let h = |dx, dz| {
            height_sample(
                &self.samples,
                (iz + dz) * height_side(&self.samples) + ix + dx,
            )
        };
        let (first, second) = ((h(0, 0) * a) * b, (h(1, 0) * x) * b);
        let total = if swapped {
            second + first
        } else {
            first + second
        };
        ((total + (h(0, 1) * a) * z) + (h(1, 1) * x) * z) * height_scale(&self.samples)
    }
    pub fn query(&self, point: V3) -> Result<(V3, V3)> {
        ensure!(
            point.iter().all(|v| v.is_finite()),
            "Nonfinite terrain query"
        );
        let (mut point, ix, iz, x, z) = self.coordinates(point);
        let (a, b) = (1.0 - x, 1.0 - z);
        let h = |dx, dz| {
            height_sample(
                &self.samples,
                (iz + dz) * height_side(&self.samples) + ix + dx,
            )
        };
        let (h00, h10, h01, h11) = (h(0, 0), h(1, 0), h(0, 1), h(1, 1));
        point[1] = ((((h00 * a) * b + (h10 * x) * b) + (h01 * a) * z) + (h11 * x) * z)
            * height_scale(&self.samples);
        let dx = if ix > height_side(&self.samples) - 3 {
            (h11 - h01) * z + (h10 - h00) * b
        } else {
            ((((h(2, 0) - h10) * x) * b + ((h10 - h00) * a) * b) + ((h11 - h01) * a) * z)
                + ((h(2, 1) - h11) * x) * z
        };
        let dx = (dx * height_scale(&self.samples))
            / (self.size / (height_side(&self.samples) - 1) as f32);
        let dz = if iz > height_side(&self.samples) - 3 {
            (h11 - h10) * x + (h01 - h00) * a
        } else {
            ((((h(0, 2) - h01) * z) * a + ((h01 - h00) * b) * a) + ((h11 - h10) * b) * x)
                + ((h(1, 2) - h11) * z) * x
        };
        let dz = (dz * height_scale(&self.samples))
            / (self.size / (height_side(&self.samples) - 1) as f32);
        let length = sqrt((dx * dx + 1.0) + dz * dz);
        Ok((point, [-dx / length, 1.0 / length, -dz / length]))
    }
}
