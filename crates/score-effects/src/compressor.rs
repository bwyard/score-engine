//! A compressor.
//!
//! It works in decibels, with its attack and release on the gain (Giannoulis, Massberg and Reiss, "Digital dynamic
//! range compressor design", 2012).

use crate::glide::Pace;
use crate::loudness::{FLOOR, Follow, HIGHEST_RATIO, decibels, loudest, ratio};
use crate::slide::{Scale, Slide};
use crate::{Frame, clean, heard, mix, playable, within};

/// Decibels.
const WIDEST_KNEE: f32 = 40.0;
const MOST_MAKEUP: f32 = 40.0;

/// How the compressor works. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompressorSettings {
    /// How much of the sound is compressed, from 0 for none of it to 1 for all of it. In between, the sound itself
    /// keeps its punch, and the compressed one fills it up.
    pub amount: f32,
    /// The level above which it turns the sound down, from -120 to 0 decibels, where 0 is full level.
    pub threshold: f32,
    /// How many decibels above the threshold become one, from 1 for no change to 100.
    pub ratio: f32,
    /// How many decibels around the threshold it takes to begin softly, from 0 to 40.
    pub knee: f32,
    /// Seconds until two thirds of the way down, from 0 to 5. A longer one lets the beginning of a drum through.
    pub attack: f32,
    /// Seconds until two thirds of what was turned down is back, from 0 to 5.
    pub release: f32,
    /// How much louder everything gets after that, from 0 to 40 decibels.
    pub makeup: f32,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            threshold: -24.0,
            ratio: 4.0,
            knee: 6.0,
            attack: 0.003,
            release: 0.25,
            makeup: 0.0,
        }
    }
}

/// Threshold, ratio, knee and makeup, each within its range.
fn values(settings: CompressorSettings) -> [f32; 4] {
    [
        within(settings.threshold, FLOOR, 0.0),
        within(settings.ratio, 1.0, HIGHEST_RATIO),
        within(settings.knee, 0.0, WIDEST_KNEE),
        within(settings.makeup, 0.0, MOST_MAKEUP),
    ]
}

fn slide([threshold, times, knee, makeup]: [f32; 4]) -> Slide<4> {
    Slide::still([
        (Scale::Decibels, threshold),
        (Scale::Octaves, times),
        (Scale::Decibels, knee),
        (Scale::Decibels, makeup),
    ])
}

/// How much is taken away at each level.
#[derive(Clone, Copy, Debug)]
struct Curve {
    threshold: f32,
    /// How much of what is above the threshold goes away, from 0 to 1.
    strength: f32,
    knee: f32,
    /// How many times as loud it gets after that.
    makeup: f32,
}

impl Curve {
    fn of([threshold, times, knee, makeup]: [f32; 4]) -> Self {
        Self {
            threshold,
            strength: 1.0 - 1.0 / times,
            knee,
            makeup: ratio(makeup),
        }
    }

    /// Decibels to take away from a steady sound of some level.
    fn taken(self, level: f32) -> f32 {
        let over = level - self.threshold;
        if 2.0 * over <= -self.knee {
            0.0
        } else if 2.0 * over < self.knee {
            self.strength * (over + self.knee / 2.0).powi(2) / (2.0 * self.knee)
        } else {
            self.strength * over
        }
    }
}

/// Turns loud moments down, so that the rest can be louder. Left and right always change together, so the sound stays
/// in its place.
///
/// What comes before the attack passes, so end with a [`Limiter`](crate::Limiter) where nothing may be too loud. It
/// follows the sound while it is off.
#[derive(Clone, Debug)]
pub struct Compressor {
    sample_rate: f32,
    pace: Pace,
    settings: CompressorSettings,
    /// Where the settings lead.
    wanted: [f32; 4],
    amount: f32,
    now: Slide<4>,
    curve: Curve,
    follow: Follow,
    /// Decibels it is taking away.
    taken: f32,
}

impl Compressor {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: CompressorSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let wanted = values(settings);
        Self {
            sample_rate,
            pace: Pace::at(sample_rate),
            settings,
            wanted,
            amount: within(settings.amount, 0.0, 1.0),
            now: slide(wanted),
            curve: Curve::of(wanted),
            follow: Follow::of(settings.attack, settings.release, sample_rate),
            taken: 0.0,
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. What is turned down stays so. Call [`Compressor::silence`] too if it
    /// should not.
    pub fn jump_to(&mut self, settings: CompressorSettings) {
        self.want(settings);
        self.amount = within(settings.amount, 0.0, 1.0);
        self.now.jump_to(self.wanted);
        self.curve = Curve::of(self.wanted);
    }

    /// Forget all sound, which is as quick as a step. While something is heard, that clicks. Nothing is turned down any
    /// more.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.taken = 0.0;
    }

    /// How many decibels it is turning the sound down now, for a meter.
    #[must_use]
    pub fn reduction(&self) -> f32 {
        self.taken
    }

    /// Note where these settings lead.
    fn want(&mut self, settings: CompressorSettings) {
        if self.settings != settings {
            self.settings = settings;
            self.wanted = values(settings);
            self.follow = Follow::of(settings.attack, settings.release, self.sample_rate);
        }
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: CompressorSettings) -> Frame {
        self.want(settings);
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        if self.now.toward(self.wanted, self.pace) {
            self.curve = Curve::of(self.now.now());
        }
        let input = clean(input);
        let wanted = self.curve.taken(decibels(loudest(input)));
        self.taken = heard(self.follow.toward(self.taken, wanted));
        let gain = ratio(-self.taken) * self.curve.makeup;
        mix(input, input.map(|x| x * gain), self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound};

    /// Without a knee, and with next to nothing left above a tenth of full level.
    const HARD: CompressorSettings = CompressorSettings {
        amount: 1.0,
        threshold: -20.0,
        ratio: 100.0,
        knee: 0.0,
        attack: 0.01,
        release: 0.1,
        makeup: 0.0,
    };

    fn assert_near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} is not {b}");
    }

    fn taken(settings: CompressorSettings, level: f32) -> f32 {
        Curve::of(values(settings)).taken(level)
    }

    fn after(compressor: &mut Compressor, settings: CompressorSettings, level: f32, n: u32) -> f32 {
        for _ in 0..n {
            compressor.step([level, 0.0], settings);
        }
        compressor.reduction()
    }

    #[test]
    fn it_takes_away_what_is_above_its_threshold() {
        let settings = CompressorSettings { ratio: 4.0, ..HARD };
        for (level, expected) in [(-40.0, 0.0), (-20.0, 0.0), (-12.0, 6.0), (0.0, 15.0)] {
            assert_near(taken(settings, level), expected);
        }
    }

    #[test]
    fn a_knee_bends_the_curve_without_a_step() {
        let settings = CompressorSettings {
            ratio: 2.0,
            knee: 10.0,
            ..HARD
        };
        for (level, expected) in [
            (-27.0, 0.0),
            (-25.0, 0.0),
            (-20.0, 0.625),
            (-17.5, 1.406),
            (-15.0, 2.5),
            (-13.0, 3.5),
            (-10.0, 5.0),
        ] {
            assert_near(taken(settings, level), expected);
        }
    }

    #[test]
    fn it_moves_at_the_pace_of_its_attack_and_release_at_any_rate() {
        let settled = 0.99 * 20.0;
        for (rate, samples) in [(1_000.0, 10), (48_000.0, 480), (192_000.0, 1_920)] {
            let mut compressor = Compressor::new(HARD, rate);
            // 63% of the way after the attack, and 37% left after the release.
            let down = after(&mut compressor, HARD, 1.0, samples);
            assert_near(down / settled, 0.632);
            let left = after(&mut compressor, HARD, 0.0, 10 * samples);
            assert_near(left / down, 0.368);
        }
    }

    #[test]
    fn both_sides_are_turned_down_together_and_made_up_for() {
        let settings = CompressorSettings {
            attack: 0.0,
            makeup: 6.0,
            ..HARD
        };
        let [left, right] = Compressor::new(settings, RATE).step([1.0, -0.5], settings);
        assert_near(decibels(left), 6.0 - 19.8);
        assert_near(right / left, -0.5);
    }

    #[test]
    fn a_sound_below_the_threshold_and_one_that_is_not_compressed_stay_as_they_are() {
        let off = CompressorSettings {
            amount: 0.0,
            ..HARD
        };
        for (settings, level) in [(HARD, 0.09), (off, 1.0)] {
            let mut compressor = Compressor::new(settings, RATE);
            for (_, input) in sound(5_000) {
                let input = input.map(|x| x * level);
                assert_eq!(compressor.step(input, settings), input);
            }
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        // Slow enough that it does not bend the tone itself.
        let still = CompressorSettings {
            attack: 0.05,
            release: 0.5,
            ..HARD
        };
        let turned = [
            CompressorSettings {
                amount: 0.0,
                ..still
            },
            CompressorSettings {
                threshold: -50.0,
                ..still
            },
            CompressorSettings {
                ratio: 1.0,
                ..still
            },
            CompressorSettings {
                knee: 40.0,
                ..still
            },
            CompressorSettings {
                makeup: 20.0,
                ..still
            },
            CompressorSettings {
                release: 5.0,
                ..still
            },
        ];
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in turned.into_iter().flat_map(|to| [(still, to), (to, still)]) {
                let mut compressor = Compressor::new(from, rate);
                let sharper = sharpest_turn(rate, |input, is_turned, _| {
                    compressor.step(input, if is_turned { to } else { from })
                });
                assert!(sharper < 2.0, "{sharper} at {rate}: {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives() {
        let from = HARD;
        for to in [
            CompressorSettings {
                threshold: -40.0,
                ..from
            },
            CompressorSettings { ratio: 2.0, ..from },
            CompressorSettings { knee: 40.0, ..from },
            CompressorSettings {
                makeup: 12.0,
                ..from
            },
            CompressorSettings {
                attack: 0.0,
                ..from
            },
            CompressorSettings {
                release: 1.0,
                ..from
            },
        ] {
            let mut turned = Compressor::new(from, RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            turned.silence();
            let mut fresh = Compressor::new(to, RATE);
            for (_, input) in sound(1_000) {
                assert_eq!(turned.step(input, to), fresh.step(input, to), "{to:?}");
            }
        }
    }

    #[test]
    fn a_jump_is_there_at_once_and_silence_forgets_the_sound() {
        let mut turned = Compressor::new(CompressorSettings::default(), RATE);
        turned.step([1.0; 2], CompressorSettings::default());
        turned.jump_to(HARD);
        turned.silence();
        let mut fresh = Compressor::new(HARD, RATE);
        for (_, input) in sound(1_000) {
            assert_eq!(turned.step(input, HARD), fresh.step(input, HARD));
        }
    }

    #[test]
    fn it_recovers_from_any_sound_and_any_settings() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = CompressorSettings {
                amount: wild,
                threshold: wild,
                ratio: wild,
                knee: wild,
                attack: wild,
                release: wild,
                makeup: wild,
            };
            let mut compressor = Compressor::new(HARD, RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(compressor.step([x; 2], settings)[0].is_finite());
            }
            assert_eq!(after(&mut compressor, HARD, 0.0, 480_000), 0.0);
        }
    }
}
