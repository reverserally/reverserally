pub fn next_seed(state: u32) -> u32 {
    state.wrapping_mul(214013).wrapping_add(2531011)
}
pub fn random_word(state: &mut u32) -> u32 {
    *state = next_seed(*state);
    (*state >> 16) & 32767
}

#[derive(Clone, Debug)]
pub struct RandomState {
    pub table: [f32; 256],
    pub cursor: u8,
}
impl RandomState {
    pub fn from_seed(mut seed: u32) -> (Self, u32) {
        let table = std::array::from_fn(|_| random_word(&mut seed) as f32 * (1.0 / 32768.0));
        (Self { table, cursor: 0 }, seed)
    }
    pub fn take(&mut self) -> f32 {
        self.cursor = self.cursor.wrapping_add(1);
        self.table[usize::from(self.cursor)]
    }
    /// Physics startup's scenery cadence. Rendering must use a separate RNG.
    pub fn scenery(&mut self, kinds: &[u8]) {
        #[expect(
            clippy::assign_op_pattern,
            reason = "retain the source operand order rather than swapping it with +="
        )]
        fn audience(rng: &mut RandomState, mut value: f32, end: f32) {
            while value < end {
                rng.take();
                rng.take();
                rng.take();
                value = (rng.take() * 0.8 + 0.8) + value;
            }
        }
        for kind in kinds {
            match kind {
                4 | 5 | 6 | 19 => {
                    let count = match kind {
                        4 => 30,
                        5 => 2400,
                        6 => 1200,
                        _ => 150,
                    };
                    self.cursor = self.cursor.wrapping_add(count as u8);
                }
                14 => {
                    for _ in 0..2 {
                        let start = self.take() * 0.8 - 7.3;
                        audience(self, start, 7.5);
                    }
                    for _ in 0..4 {
                        let start = self.take() * 0.8 - 7.3;
                        audience(self, start, -1.5);
                        let start = self.take() * 0.8 + 1.7;
                        audience(self, start, 7.5);
                    }
                    for _ in 0..3 {
                        let start = self.take() * 0.8 - 7.5;
                        audience(self, start, 7.5);
                    }
                }
                20 => {
                    let (mut y, mut distance) = (18.0, -6.0);
                    loop {
                        self.take();
                        let value = self.take();
                        let radius = (value * 0.3 + 0.6) - (distance * distance) / 60.0;
                        y -= radius * 0.2;
                        distance = 12.0 - y;
                        if y <= 6.0 {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
