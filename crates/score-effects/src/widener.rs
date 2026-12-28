//! A stereo widener.

use crate::glide::Pace;
use crate::{Frame, Past, clean, mix, playable, samples, within};

/// How wide the sound is. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidenerSettings {
    /// How much of the sound is changed, from 0 for none of it to 1 for all of it.
    pub amount: f32,
    /// From 0 for mono, over 1 for the sound as it is, to 2 for as wide as it gets.
    pub width: f32,
}

impl Default for WidenerSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            width: 1.0,
        }
    }
}

/// Makes the sound narrower or wider. A sound that is the same on both sides has no width to grow, so above 1 a late
/// copy is added on the left and taken away on the right. Played in mono, that copy is gone.
#[derive(Clone, Debug)]
pub struct Widener {
    past: Past<Frame>,
    pace: Pace,
    /// Samples between the sound and its copy.
    late: usize,
    amount: f32,
    width: f32,
}

impl Widener {
    /// The longest it looks back, in seconds.
    pub const REACH: f32 = 0.013;

    /// Silence, with all the memory it will need.
    ///
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: WidenerSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let late = samples((Self::REACH * sample_rate).ceil(), 1.0);
        Self {
            past: Past::silent(late),
            pace: Pace::at(sample_rate),
            late,
            amount: within(settings.amount, 0.0, 1.0),
            width: within(settings.width, 0.0, 2.0),
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. The sound in it stays. Call [`Widener::silence`] too if it should
    /// not.
    pub fn jump_to(&mut self, settings: WidenerSettings) {
        self.amount = within(settings.amount, 0.0, 1.0);
        self.width = within(settings.width, 0.0, 2.0);
    }

    /// Forget all sound, which is as quick as a step. While something is heard, that clicks.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.past.silence();
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: WidenerSettings) -> Frame {
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        self.width = self
            .pace
            .toward(self.width, within(settings.width, 0.0, 2.0));
        let input = clean(input);
        let late = self.past.ago(self.late);
        self.past.append(input);
        mix(input, widened(input, late, self.width), self.amount)
    }
}

/// `late` is the sound a moment ago.
fn widened([left, right]: Frame, late: Frame, width: f32) -> Frame {
    let middle = f32::midpoint(left, right);
    let copy = f32::midpoint(late[0], late[1]) * (width - 1.0).max(0.0) * 0.7;
    let side = (left - right) / 2.0 * width + copy;
    [middle + side, middle - side]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound};

    fn width(width: f32) -> WidenerSettings {
        WidenerSettings { amount: 1.0, width }
    }

    fn assert_near(frame: Frame, [left, right]: Frame) {
        assert!(
            (frame[0] - left).abs() < 1e-6 && (frame[1] - right).abs() < 1e-6,
            "{frame:?} is not {left}, {right}"
        );
    }

    #[test]
    fn it_goes_from_mono_to_wide() {
        let (now, late) = ([0.5, 0.1], [0.2, 0.2]);
        assert_near(widened(now, late, 0.0), [0.3, 0.3]);
        assert_near(widened(now, late, 1.0), now);
        assert_near(widened(now, late, 2.0), [0.84, -0.24]);
    }

    #[test]
    fn a_wide_sound_is_the_same_in_mono() {
        let mut widener = Widener::new(width(1.6), RATE);
        let mut most = 0.0_f32;
        for (_, [x, _]) in sound(5_000) {
            let [left, right] = widener.step([x; 2], width(1.6));
            assert!((left + right - 2.0 * x).abs() < 1e-6);
            most = most.max((left - right).abs());
        }
        assert!(most > 0.1, "{most}");
    }

    #[test]
    fn the_copy_comes_13_milliseconds_later_at_any_rate() {
        for (rate, late) in [(1_000.0, 13), (44_100.0, 574), (48_000.0, 624)] {
            let mut widener = Widener::new(width(2.0), rate);
            let copy = (0..2_000).find(|n| {
                let [left, right] = widener.step([if *n == 0 { 1.0 } else { 0.0 }; 2], width(2.0));
                left > 0.1 && right < -0.1
            });
            assert_eq!(copy, Some(late), "{rate}");
        }
    }

    #[test]
    fn at_a_width_of_1_and_at_an_amount_of_0_the_sound_stays_as_it_is() {
        let off = WidenerSettings {
            amount: 0.0,
            width: 2.0,
        };
        for settings in [width(1.0), off] {
            let mut widener = Widener::new(settings, RATE);
            for (_, input) in sound(5_000) {
                assert_near(widener.step(input, settings), input);
            }
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        let off = WidenerSettings {
            amount: 0.0,
            width: 2.0,
        };
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in [
                (off, width(2.0)),
                (width(2.0), off),
                (width(0.0), width(2.0)),
                (width(2.0), width(0.0)),
            ] {
                let mut widener = Widener::new(from, rate);
                let sharper = sharpest_turn(rate, |input, is_turned, _| {
                    widener.step(input, if is_turned { to } else { from })
                });
                assert!(sharper < 2.0, "{sharper} at {rate}: {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives_a_jump_is_there_at_once_and_silence_forgets_the_sound() {
        for to in [
            width(2.0),
            width(0.0),
            WidenerSettings {
                amount: 0.5,
                width: 0.0,
            },
        ] {
            let mut turned = Widener::new(width(1.0), RATE);
            let mut jumped = turned.clone();
            for (_, input) in sound(48_000) {
                turned.step(input, to);
                jumped.step(input, width(1.0));
            }
            turned.silence();
            jumped.silence();
            jumped.jump_to(to);
            let mut fresh = Widener::new(to, RATE);
            for (_, input) in sound(2_000) {
                let expected = fresh.step(input, to);
                assert_eq!(turned.step(input, to), expected, "{to:?}");
                assert_eq!(jumped.step(input, to), expected, "{to:?}");
            }
        }
    }

    #[test]
    fn it_recovers_from_any_sound_and_any_settings() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = WidenerSettings {
                amount: wild,
                width: wild,
            };
            let mut widener = Widener::new(width(1.0), RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(widener.step([x; 2], settings)[0].is_finite());
            }
            for _ in 0..48_000 {
                widener.step([0.0; 2], width(1.0));
            }
            assert_near(widener.step([0.5, -0.2], width(1.0)), [0.5, -0.2]);
        }
    }
}
