//! A bitcrusher.

use crate::glide::{Fade, Pace};
use crate::{Frame, clean, mix, playable, within};

const FEWEST_BITS: f32 = 1.0;
const MOST_BITS: f32 = 32.0;

/// How the bitcrusher sounds. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrusherSettings {
    /// How much is heard of the crushed sound, from 0 for none of it to 1 for nothing else.
    pub amount: f32,
    /// How many bits each sample is rounded to, from 1 to 32. Rounded to a whole number. Another one fades in over
    /// 50 ms.
    pub bits: f32,
}

impl Default for CrusherSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            bits: 8.0,
        }
    }
}

/// Between two levels. The full range is 2, from -1 to 1.
fn level_step(settings: CrusherSettings) -> f32 {
    (1.0 - within(settings.bits, FEWEST_BITS, MOST_BITS).round()).exp2()
}

/// Rounds the sound to the levels that fit in a number of bits, like an old sampler or game. What is softer than half a
/// level is gone.
#[derive(Clone, Debug)]
pub struct Crusher {
    pace: Pace,
    amount: f32,
    step: Fade<f32>,
}

impl Crusher {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: CrusherSettings, sample_rate: f32) -> Self {
        Self {
            pace: Pace::at(playable(sample_rate)),
            amount: within(settings.amount, 0.0, 1.0),
            step: Fade::still(level_step(settings)),
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. It keeps no sound, so there is nothing to silence.
    pub fn jump_to(&mut self, settings: CrusherSettings) {
        self.amount = within(settings.amount, 0.0, 1.0);
        self.step = Fade::still(level_step(settings));
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: CrusherSettings) -> Frame {
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        self.step.toward(level_step(settings), self.pace);
        let input = clean(input);
        let crushed = self
            .step
            .hear_frame(|step| input.map(|x| (x / step).round() * step));
        mix(input, crushed, self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound};

    fn bits(bits: f32) -> CrusherSettings {
        CrusherSettings { amount: 1.0, bits }
    }

    #[test]
    fn it_keeps_only_the_levels_that_fit() {
        for (count, x, expected) in [
            (1.0, 0.4, 0.0),
            (1.0, 0.6, 1.0),
            (2.0, 0.3, 0.5),
            (3.0, 0.3, 0.25),
            (3.4, 0.3, 0.25),
            (0.0, 0.6, 1.0),
        ] {
            let heard = Crusher::new(bits(count), RATE).step([x, -x], bits(count));
            assert_eq!(heard, [expected, -expected], "{x} with {count} bits");
        }
        let [left, _] = Crusher::new(bits(16.0), RATE).step([0.3; 2], bits(16.0));
        assert!((left - 0.3).abs() < 1e-4 && left != 0.3, "{left}");
    }

    #[test]
    fn the_amount_goes_from_the_sound_to_the_crushed_sound() {
        for (amount, expected) in [(0.0, 0.3), (0.5, 0.4), (1.0, 0.5)] {
            let settings = CrusherSettings { amount, bits: 2.0 };
            let [left, _] = Crusher::new(settings, RATE).step([0.3; 2], settings);
            assert!((left - expected).abs() < 1e-6, "{left} at {amount}");
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        let off = CrusherSettings {
            amount: 0.0,
            ..bits(4.0)
        };
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in [
                (off, bits(4.0)),
                (bits(4.0), off),
                (bits(4.0), bits(12.0)),
                (bits(12.0), bits(4.0)),
            ] {
                let mut crusher = Crusher::new(from, rate);
                let sharper = sharpest_turn(rate, |input, is_turned, _| {
                    crusher.step(input, if is_turned { to } else { from })
                });
                assert!(sharper < 2.0, "{sharper} at {rate}: {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives_and_a_jump_is_there_at_once() {
        for to in [
            bits(3.0),
            CrusherSettings {
                amount: 0.5,
                ..bits(8.0)
            },
        ] {
            let mut turned = Crusher::new(bits(8.0), RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            let mut jumped = Crusher::new(bits(8.0), RATE);
            jumped.jump_to(to);
            let mut fresh = Crusher::new(to, RATE);
            for (_, input) in sound(1_000) {
                let expected = fresh.step(input, to);
                assert_eq!(turned.step(input, to), expected, "{to:?}");
                assert_eq!(jumped.step(input, to), expected, "{to:?}");
            }
        }
    }

    #[test]
    fn it_stays_finite_with_any_sound_and_any_settings() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = CrusherSettings {
                amount: wild,
                bits: wild,
            };
            let mut crusher = Crusher::new(bits(8.0), RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(crusher.step([x; 2], settings)[0].is_finite());
            }
        }
    }
}
