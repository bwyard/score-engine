//! A gate.

use crate::glide::Pace;
use crate::loudness::{FLOOR, Follow, HIGHEST_RATIO, decibels, loudest, pace, ratio};
use crate::slide::{Scale, Slide};
use crate::{Frame, clean, heard, mix, playable, within};

/// A closed gate lets this much through, in decibels.
const CLOSED: f32 = -80.0;
/// Seconds in which it forgets a peak. Longer than half a wave of the lowest bass.
const PEAK: f32 = 0.02;

/// How the gate works. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSettings {
    /// How much of the sound goes through the gate, from 0 for none of it to 1 for all of it.
    pub amount: f32,
    /// The level below which it closes, from -120 to 0 decibels, where 0 is full level.
    pub threshold: f32,
    /// How many decibels each one below the threshold becomes, from 1 for no change to 100.
    pub ratio: f32,
    /// Seconds until it is two thirds open, from 0 to 5.
    pub attack: f32,
    /// Seconds until it is two thirds closed, from 0 to 5.
    pub release: f32,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            threshold: -40.0,
            ratio: 10.0,
            attack: 0.001,
            release: 0.05,
        }
    }
}

/// Threshold and ratio, each within its range.
fn values(settings: GateSettings) -> [f32; 2] {
    [
        within(settings.threshold, FLOOR, 0.0),
        within(settings.ratio, 1.0, HIGHEST_RATIO),
    ]
}

/// Lets loud sound through and closes for what is quiet, such as noise between the notes. Left and right always change
/// together, so the sound stays in its place.
///
/// It begins closed. While it is off, it follows the sound.
#[derive(Clone, Debug)]
pub struct Gate {
    sample_rate: f32,
    pace: Pace,
    settings: GateSettings,
    /// Where the settings lead.
    wanted: [f32; 2],
    amount: f32,
    now: Slide<2>,
    follow: Follow,
    /// How much of a peak is left after one sample.
    hold: f32,
    peak: f32,
    /// How much it lets through, from 0 to 1.
    open: f32,
}

impl Gate {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: GateSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let wanted = values(settings);
        let [threshold, times] = wanted;
        Self {
            sample_rate,
            pace: Pace::at(sample_rate),
            settings,
            wanted,
            amount: within(settings.amount, 0.0, 1.0),
            now: Slide::still([(Scale::Decibels, threshold), (Scale::Octaves, times)]),
            follow: Follow::of(settings.attack, settings.release, sample_rate),
            hold: 1.0 - pace(PEAK, sample_rate),
            peak: 0.0,
            open: 0.0,
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. It stays as open as it is. Call [`Gate::silence`] too if it should
    /// not.
    pub fn jump_to(&mut self, settings: GateSettings) {
        self.want(settings);
        self.amount = within(settings.amount, 0.0, 1.0);
        self.now.jump_to(self.wanted);
    }

    /// Forget all sound and close, which is as quick as a step. While something is heard, that clicks.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.peak = 0.0;
        self.open = 0.0;
    }

    /// Note where these settings lead.
    fn want(&mut self, settings: GateSettings) {
        if self.settings != settings {
            self.settings = settings;
            self.wanted = values(settings);
            self.follow = Follow::of(settings.attack, settings.release, self.sample_rate);
        }
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: GateSettings) -> Frame {
        self.want(settings);
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        self.now.toward(self.wanted, self.pace);
        let [threshold, times] = self.now.now();
        let input = clean(input);
        self.peak = heard(loudest(input).max(self.peak * self.hold));
        let under = threshold - decibels(self.peak);
        let wanted = if under <= 0.0 {
            1.0
        } else {
            ratio((-under * (times - 1.0)).max(CLOSED))
        };
        self.open = self.follow.toward(self.open, wanted);
        mix(input, input.map(|x| x * self.open), self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound};

    const QUICK: GateSettings = GateSettings {
        amount: 1.0,
        threshold: -20.0,
        ratio: 10.0,
        attack: 0.001,
        release: 0.01,
    };

    fn assert_near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} is not {b}");
    }

    /// How far it is open after some samples of this level, in decibels.
    fn after(gate: &mut Gate, settings: GateSettings, level: f32, samples: u32) -> f32 {
        for _ in 0..samples {
            gate.step([level; 2], settings);
        }
        decibels(gate.open)
    }

    #[test]
    fn it_opens_for_loud_sound_and_closes_after_it_at_any_rate() {
        for (rate, millisecond) in [(1_000.0, 1), (48_000.0, 48), (192_000.0, 192)] {
            let mut gate = Gate::new(QUICK, rate);
            assert_near(after(&mut gate, QUICK, 0.5, 20 * millisecond), 0.0);
            let [left, right] = gate.step([0.5, -0.25], QUICK);
            assert_near(left, 0.5);
            assert_near(right, -0.25);
            // It holds through the quiet moments within a wave.
            assert!(after(&mut gate, QUICK, 0.0, 10 * millisecond) > -0.1);
            // 2 dB below the threshold becomes 20 below it. Far below, it is closed.
            let (near, far) = (ratio(-22.0), ratio(-35.0));
            assert_near(after(&mut gate, QUICK, near, 2_000 * millisecond), -18.0);
            assert_near(after(&mut gate, QUICK, far, 2_000 * millisecond), CLOSED);
        }
    }

    #[test]
    fn it_is_two_thirds_open_after_its_attack() {
        let slow = GateSettings {
            attack: 0.1,
            ..QUICK
        };
        let mut gate = Gate::new(slow, RATE);
        after(&mut gate, slow, 1.0, 4_800);
        assert_near(gate.open, 0.632);
    }

    #[test]
    fn at_an_amount_of_0_the_sound_stays_as_it_is() {
        let off = GateSettings {
            amount: 0.0,
            ..QUICK
        };
        let mut gate = Gate::new(off, RATE);
        for (_, input) in sound(1_000) {
            assert_eq!(gate.step(input, off), input);
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        let still = GateSettings {
            attack: 0.05,
            release: 0.5,
            ..QUICK
        };
        let turned = [
            GateSettings {
                amount: 0.0,
                threshold: 0.0,
                ..still
            },
            GateSettings {
                threshold: 0.0,
                ..still
            },
            GateSettings {
                threshold: 0.0,
                ratio: 2.0,
                ..still
            },
        ];
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in turned.into_iter().flat_map(|to| [(still, to), (to, still)]) {
                let mut gate = Gate::new(from, rate);
                let sharper = sharpest_turn(rate, |input, is_turned, _| {
                    gate.step(input, if is_turned { to } else { from })
                });
                assert!(sharper < 2.0, "{sharper} at {rate}: {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives() {
        let from = QUICK;
        for to in [
            GateSettings {
                threshold: -6.0,
                ..from
            },
            GateSettings {
                threshold: -6.0,
                ratio: 2.0,
                ..from
            },
            GateSettings {
                attack: 0.1,
                ..from
            },
        ] {
            let mut turned = Gate::new(from, RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            turned.silence();
            let mut fresh = Gate::new(to, RATE);
            for (_, input) in sound(1_000) {
                assert_eq!(turned.step(input, to), fresh.step(input, to), "{to:?}");
            }
        }
    }

    #[test]
    fn a_jump_is_there_at_once_and_silence_closes_it() {
        let closed = GateSettings {
            threshold: 0.0,
            ..QUICK
        };
        let mut turned = Gate::new(closed, RATE);
        turned.step([1.0; 2], closed);
        turned.jump_to(QUICK);
        turned.silence();
        let mut fresh = Gate::new(QUICK, RATE);
        for (_, input) in sound(1_000) {
            assert_eq!(turned.step(input, QUICK), fresh.step(input, QUICK));
        }
    }

    #[test]
    fn it_recovers_from_any_sound_and_any_settings() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = GateSettings {
                amount: wild,
                threshold: wild,
                ratio: wild,
                attack: wild,
                release: wild,
            };
            let mut gate = Gate::new(QUICK, RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(gate.step([x; 2], settings)[0].is_finite());
            }
            assert_near(after(&mut gate, QUICK, 0.5, 96_000), 0.0);
        }
    }
}
