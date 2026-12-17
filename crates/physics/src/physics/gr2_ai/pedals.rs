//! Binary pedals with a short commitment between ordinary speed corrections.
use super::{Reader, Writer};
use anyhow::Result;
use serde::{Deserialize, Serialize};

const COMMIT_TICKS: u64 = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    throttle: bool,
    change_after: u64,
}

impl State {
    pub(super) fn retarget(&mut self, tick: u64, previous: f32, target: f32) {
        // A cleared hazard or corner exit can replace the reason for a lift.
        // Small target noise cannot cancel it; a new acceleration plan can.
        if !self.throttle && target > previous + 3. {
            self.change_after = self.change_after.min(tick);
        }
    }

    pub(super) fn action(
        &mut self,
        tick: u64,
        speed: f32,
        target: f32,
        wheel_brake: bool,
        urgent: bool,
    ) -> i32 {
        // Native coasting sheds roughly (0.01 * speed + 0.05) m/s per tick
        // before tyre/surface effects. Centre a sustained lift around the
        // target instead of spending the entire lift below it.
        let lift_reserve = ((0.01 * target + 0.05) * COMMIT_TICKS as f32 * 0.5).clamp(0.45, 1.5);
        // A new hazard or substantial overspeed must never wait for commitment.
        if speed > target + if urgent { 0.25 } else { lift_reserve + 0.6 } {
            // Count the lift from throttle release, not the final braking tick.
            self.set(tick, false);
            return if wheel_brake { 0 } else { 1 };
        }
        let release = speed > target + lift_reserve || (urgent && speed >= target - 0.15);
        let apply = speed < target + if urgent { -0.15 } else { 0.15 };
        if (tick >= self.change_after || (urgent && self.throttle && release))
            && ((self.throttle && release) || (!self.throttle && apply))
        {
            self.set(tick, !self.throttle);
        }
        if self.throttle { 100 } else { 1 }
    }

    pub(super) fn set(&mut self, tick: u64, throttle: bool) {
        if self.throttle != throttle {
            self.throttle = throttle;
            self.change_after = tick.saturating_add(COMMIT_TICKS);
        }
    }

    pub(super) fn write(&self, w: &mut Writer) {
        w.bool(self.throttle);
        w.u64(self.change_after);
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            throttle: r.bool()?,
            change_after: r.u64()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noisy_corner_target_cannot_chatter_the_throttle() {
        let mut state = State::default();
        let mut previous = false;
        let mut changed = None;
        let mut switches = 0;
        for tick in 0..300 {
            let target = if tick % 2 == 0 { 20.3 } else { 18.4 };
            let throttle = state.action(tick, 20., target, true, false) == 100;
            if throttle != previous {
                if let Some(last) = changed {
                    assert!(tick - last >= COMMIT_TICKS);
                }
                changed = Some(tick);
                switches += 1;
            }
            previous = throttle;
        }
        assert!(switches > 2 && switches <= 300 / COMMIT_TICKS);
    }

    #[test]
    fn braking_and_hazards_interrupt_commitment_immediately() {
        for urgent in [false, true] {
            let mut state = State::default();
            assert_eq!(state.action(0, 19., 20., true, false), 100);
            assert_eq!(state.action(1, 23., 20., true, urgent), 0);
            assert_eq!(state.action(2, 19.9, 20., true, false), 1);
        }
        let mut state = State::default();
        assert_eq!(state.action(0, 19., 20., true, false), 100);
        assert_eq!(state.action(1, 20.3, 20., true, true), 0);
        assert_eq!(state.action(2, 25., 20., false, false), 1);
    }

    #[test]
    fn starts_and_clear_corner_exits_apply_full_throttle() {
        let mut state = State::default();
        assert_eq!(state.action(0, 0., 20., true, false), 100);
        for tick in 1..100 {
            assert_eq!(
                state.action(tick, 10. + tick as f32 * 0.05, 20., true, false),
                100
            );
        }
    }

    #[test]
    fn sustained_braking_does_not_delay_the_corner_exit() {
        let mut state = State::default();
        assert_eq!(state.action(0, 19., 20., true, false), 100);
        for tick in 1..30 {
            assert_eq!(state.action(tick, 25., 20., true, true), 0);
        }
        assert_eq!(state.action(30, 19., 20., true, false), 100);
        assert_eq!(state.action(31, 20.3, 20., true, true), 0);
        assert_eq!(state.action(32, 19.9, 20., true, true), 1);
    }

    #[test]
    fn only_a_materially_faster_plan_can_cancel_a_lift() {
        let mut state = State::default();
        state.set(0, true);
        assert_eq!(state.action(1, 25., 20., true, true), 0);
        state.retarget(2, 20., 20.1);
        assert_eq!(state.action(2, 19., 20.1, true, false), 1);
        state.retarget(3, 20.1, 25.);
        assert_eq!(state.action(3, 19., 25., true, false), 100);
        assert_eq!(state.action(4, 25., 20., true, true), 0);
    }
}
