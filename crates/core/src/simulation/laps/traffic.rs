//! Read-only proximity approximation; accepts any roster size and allocates no sample buffers.
pub(super) const SAMPLE_TICKS: u64 = 10;
pub(super) const NEARBY_LENGTHS: f64 = 3.;

#[derive(Clone, Copy)]
pub(super) struct Car {
    pub position: [f64; 3],
    pub length: f64,
}

pub(super) fn sample(cars: &[Car], nearby: &mut [bool]) {
    assert_eq!(cars.len(), nearby.len());
    nearby.fill(false);
    for (i, a) in cars.iter().enumerate() {
        for (j, b) in cars.iter().enumerate().skip(i + 1) {
            let radius = NEARBY_LENGTHS * a.length.max(b.length);
            let x = a.position[0] - b.position[0];
            let y = a.position[1] - b.position[1];
            let z = a.position[2] - b.position[2];
            if x * x + y * y + z * z <= radius * radius {
                nearby[i] = true;
                nearby[j] = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proximity_handles_twenty_four_cars_without_self_or_multiple_neighbor_counts() {
        let mut cars: Vec<_> = (0..24)
            .map(|i| Car {
                position: [i as f64 * 100., 0., 0.],
                length: 4.,
            })
            .collect();
        let mut nearby = vec![true; cars.len()];
        sample(&cars, &mut nearby);
        assert!(nearby.iter().all(|v| !v));
        cars[1].position = [12., 0., 0.]; // Exactly three lengths.
        cars[2].position = [6., 0., 0.];
        cars[23].position = [0., 13., 0.]; // Vertically separated.
        sample(&cars, &mut nearby);
        assert_eq!(nearby.iter().filter(|v| **v).count(), 3);
        assert!(nearby[..3].iter().all(|v| *v));
        sample(&cars[..1], &mut nearby[..1]);
        assert!(!nearby[0]);
    }
}
