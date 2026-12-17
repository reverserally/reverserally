//! Round each arithmetic step to f32 to keep handling deterministic.
pub type V3 = [f32; 3];
pub fn sqrt(x: f32) -> f32 {
    f64::from(x).sqrt() as f32
}
pub fn sin(x: f32) -> f32 {
    f64::from(x).sin() as f32
}
pub fn cos(x: f32) -> f32 {
    f64::from(x).cos() as f32
}
pub fn xyz(a: V3, b: V3) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}
pub fn yxz(a: V3, b: V3) -> f32 {
    (a[1] * b[1] + a[0] * b[0]) + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn scale(a: V3, s: f32) -> V3 {
    a.map(|v| v * s)
}
pub fn divide(a: V3, s: f32) -> V3 {
    a.map(|v| v / s)
}

/// Native CVTTSS2SI: unlike Rust's saturating `as`, invalid inputs give INT_MIN.
pub fn cvtt_i32(x: f32) -> i32 {
    if !x.is_finite() || !(-2147483648.0..2147483648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversion_boundaries_are_not_saturating_casts() {
        assert_eq!(cvtt_i32(f32::NAN), i32::MIN);
        assert_eq!(cvtt_i32(f32::INFINITY), i32::MIN);
        assert_eq!(cvtt_i32(2147483648.0), i32::MIN);
        assert_eq!(cvtt_i32(2147483520.0), 2147483520);
        assert_eq!(cvtt_i32(-1.9), -1);
        assert_eq!(sqrt(-0.0).to_bits(), 0x80000000);
    }
}
