//! One tick of driver input. Transport keeps the original off/full bytes (0/1)
//! and sets the high bit on percentages 1 through 99.
use anyhow::{Result, ensure};

pub fn valid(value: u8) -> bool {
    matches!(value, 0 | 1 | 0x81..=0xe3)
}

pub fn valid_frame(inputs: &[[u8; 4]], drivers: usize) -> bool {
    inputs.len() == drivers && inputs.iter().flatten().copied().all(valid)
}

pub fn encode(percent: u8) -> u8 {
    match percent {
        0 => 0,
        100 => 1,
        1..=99 => 0x80 | percent,
        _ => panic!("Driving input exceeds 100 percent"),
    }
}

/// A held value supersedes a pending tap. Never OR two encoded magnitudes.
pub fn with_tap(held: u8, tap: u8) -> u8 {
    if held == 0 { tap } else { held }
}

/// A stick can cross centre between ticks. Use both halves of the latest
/// steering sample together, while keeping independent digital taps intact.
pub fn with_taps(current: [u8; 4], pending: [u8; 4]) -> [u8; 4] {
    let mut result = std::array::from_fn(|i| with_tap(current[i], pending[i]));
    if current[2..] != [0, 0] && result[2..].iter().any(|&v| v > 1) {
        result[2..].copy_from_slice(&current[2..]);
    }
    result
}

/// Decoded percentages in throttle, brake, left, right order.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Drive(pub(super) [u8; 4]);

impl Drive {
    pub fn decode(values: [u8; 4]) -> Result<Self> {
        ensure!(values.into_iter().all(valid), "Invalid driving input");
        Ok(Self(values.map(|v| if v == 1 { 100 } else { v & 0x7f })))
    }

    // Subtract the quantized halves first.
    // Represent coasting as zero internally, keeping the AI action codes separate.
    pub(super) fn commands(self) -> (i32, f32) {
        let [throttle, brake, left, right] = self.0.map(i32::from);
        let net = throttle - brake;
        (
            if net.abs() <= 10 { 0 } else { net },
            (left - right) as f32 * 0.01,
        )
    }
}

impl From<[bool; 4]> for Drive {
    fn from(keys: [bool; 4]) -> Self {
        Self(keys.map(|key| u8::from(key) * 100))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analog_reversal_keeps_the_latest_direction_and_independent_pedal_taps() {
        let left = [0, 30, 20, 0].map(encode);
        let right = [0, 0, 0, 45].map(encode);
        assert_eq!(with_taps(right, left), [0, 30, 0, 45].map(encode));
        assert_eq!(with_taps([0; 4], left), left);
        assert_eq!(with_taps([0, 0, 1, 1], right), [0, 0, 1, 1]);
    }

    #[test]
    fn analog_encoding_has_one_representation_per_percentage() {
        for byte in 0..=u8::MAX {
            let decoded = Drive::decode([byte; 4]);
            assert_eq!(decoded.is_ok(), matches!(byte, 0 | 1 | 129..=227));
            if let Ok(value) = decoded {
                assert_eq!(value.0.map(encode), [byte; 4]);
            }
        }
        assert_eq!(
            Drive::decode([1, 0, 0, 1]).unwrap(),
            Drive::from([true, false, false, true])
        );
    }

    #[test]
    fn analog_pedals_cancel_before_the_dead_zone_and_steering_has_none() {
        for (throttle, brake, action) in [
            (50, 50, 0),
            (90, 80, 0),
            (80, 90, 0),
            (91, 80, 11),
            (80, 91, -11),
        ] {
            let keys = Drive::decode([throttle, brake, 50, 49].map(encode)).unwrap();
            assert_eq!(keys.commands(), (action, 0.01));
        }
    }
}
