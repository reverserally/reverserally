//! Bounded, presentation-only lap paths. These cannot restore a physics world.
use anyhow::{Result, ensure};
use glam::{Mat3, Quat, Vec3};
use std::io::Read;

pub const SAMPLE_TICKS: u64 = 5;
pub const MAX_TICKS: u64 = 60_000;
const MAX_SAMPLES: usize = MAX_TICKS as usize / SAMPLE_TICKS as usize + 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub tick: u32,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}
impl Sample {
    pub fn telemetry(tick: u32, v: &[f64; 25]) -> Self {
        let reflected = |i: usize| Vec3::new(v[i] as f32, v[i + 1] as f32, -v[i + 2] as f32);
        let forward = reflected(15).normalize_or_zero();
        let right = reflected(12).cross(forward).normalize_or_zero();
        let up = forward.cross(right).normalize_or_zero();
        let rotation = if right == Vec3::ZERO || forward == Vec3::ZERO {
            Quat::IDENTITY
        } else {
            Quat::from_mat3(&Mat3::from_cols(right, up, forward)).normalize()
        };
        Self {
            tick,
            position: reflected(0).to_array(),
            rotation: rotation.to_array(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trajectory(pub Vec<Sample>);
impl Trajectory {
    pub fn validate(&self, duration: u64) -> Result<()> {
        ensure!(
            (1..=MAX_TICKS).contains(&duration),
            "Ghost lap duration exceeds capture limit"
        );
        ensure!(
            (2..=MAX_SAMPLES).contains(&self.0.len()),
            "Invalid ghost sample count"
        );
        ensure!(
            self.0[0].tick == 0 && u64::from(self.0.last().unwrap().tick) == duration,
            "Incomplete ghost lap"
        );
        ensure!(
            self.0.windows(2).all(|s| s[0].tick < s[1].tick),
            "Unordered ghost samples"
        );
        for sample in &self.0 {
            ensure!(
                sample
                    .position
                    .iter()
                    .chain(&sample.rotation)
                    .all(|v| v.is_finite()),
                "Nonfinite ghost pose"
            );
            ensure!(
                (Quat::from_array(sample.rotation).length_squared() - 1.).abs() < 0.001,
                "Invalid ghost orientation"
            );
        }
        Ok(())
    }
    pub fn encode(&self, duration: u64) -> Result<Vec<u8>> {
        self.validate(duration)?;
        let mut bytes = Vec::with_capacity(self.0.len() * 32);
        for s in &self.0 {
            bytes.extend_from_slice(&s.tick.to_le_bytes());
            for value in s.position.iter().chain(&s.rotation) {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        Ok(zstd::stream::encode_all(bytes.as_slice(), 3)?)
    }
    pub fn decode(bytes: &[u8], duration: u64) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_SAMPLES * 32 + 1024,
            "Oversized ghost blob"
        );
        let mut raw = Vec::new();
        zstd::stream::read::Decoder::new(bytes)?
            .take((MAX_SAMPLES * 32 + 1) as u64)
            .read_to_end(&mut raw)?;
        ensure!(
            raw.len() <= MAX_SAMPLES * 32 && raw.len().is_multiple_of(32),
            "Invalid ghost payload"
        );
        let samples = raw
            .as_chunks::<32>()
            .0
            .iter()
            .map(|b| {
                let f = |i| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
                Sample {
                    tick: u32::from_le_bytes(b[..4].try_into().unwrap()),
                    position: [f(4), f(8), f(12)],
                    rotation: [f(16), f(20), f(24), f(28)],
                }
            })
            .collect();
        let result = Self(samples);
        result.validate(duration)?;
        Ok(result)
    }
    /// No extrapolation past the finish. Binary search is independent of sample count.
    pub fn pose(&self, tick: f64) -> Option<(Vec3, Quat)> {
        if !tick.is_finite() || tick < 0. || tick > f64::from(self.0.last()?.tick) {
            return None;
        }
        let end = self
            .0
            .partition_point(|s| f64::from(s.tick) < tick)
            .min(self.0.len() - 1);
        let a = self.0[end.saturating_sub(1)];
        let b = self.0[end];
        let alpha = if a.tick == b.tick {
            0.
        } else {
            ((tick - f64::from(a.tick)) / f64::from(b.tick - a.tick)) as f32
        };
        Some((
            Vec3::from_array(a.position).lerp(Vec3::from_array(b.position), alpha),
            Quat::from_array(a.rotation).slerp(Quat::from_array(b.rotation), alpha),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compressed_path_preserves_endpoints_and_shortest_rotation_interpolation() {
        let path = Trajectory(vec![
            Sample {
                tick: 0,
                position: [0.; 3],
                rotation: Quat::IDENTITY.to_array(),
            },
            Sample {
                tick: 7,
                position: [7., 0., 0.],
                rotation: (-Quat::IDENTITY).to_array(),
            },
        ]);
        let decoded = Trajectory::decode(&path.encode(7).unwrap(), 7).unwrap();
        assert_eq!(decoded, path);
        let (position, rotation) = decoded.pose(3.5).unwrap();
        assert_eq!(position, Vec3::new(3.5, 0., 0.));
        assert!(rotation.abs_diff_eq(Quat::IDENTITY, 0.00001));
        assert!(decoded.pose(8.).is_none());
        assert!(Trajectory::decode(&[1, 2, 3], 7).is_err());
        assert!(decoded.encode(6).is_err());
    }
}
