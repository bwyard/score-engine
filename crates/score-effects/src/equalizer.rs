//! Lows, mids and highs.

use crate::band::{Band, Charge, MOST_DECIBELS, Shape};
use crate::glide::Pace;
use crate::slide::{Scale, Slide};
use crate::{FilterKind, Frame, clean, mix, playable, within};

/// Where the bands turn, in Hz.
const LOW: f32 = 320.0;
const MID: f32 = 1_000.0;
const HIGH: f32 = 3_200.0;

/// How the equalizer works. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualizerSettings {
    /// How much of the sound is changed, from 0 for none of it to 1 for all of it.
    pub amount: f32,
    /// How much louder everything well below 320 Hz gets, from -40 to 40 decibels. At 320 Hz it is half of that.
    pub low: f32,
    /// How much louder it gets around 1,000 Hz, from -40 to 40 decibels.
    pub mid: f32,
    /// How much louder everything well above 3,200 Hz gets, from -40 to 40 decibels. At 3,200 Hz it is half of that.
    pub high: f32,
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            low: 0.0,
            mid: 0.0,
            high: 0.0,
        }
    }
}

fn values(settings: EqualizerSettings) -> [f32; 3] {
    [settings.low, settings.mid, settings.high]
        .map(|gain| within(gain, -MOST_DECIBELS, MOST_DECIBELS))
}

fn shapes([low, mid, high]: [f32; 3], sample_rate: f32) -> [Shape; 3] {
    let shape = |kind, hz, gain| Shape::of(kind, Band { hz, q: 1.0, gain }, sample_rate);
    [
        shape(FilterKind::LowShelf, LOW, low),
        shape(FilterKind::Peak, MID, mid),
        shape(FilterKind::HighShelf, HIGH, high),
    ]
}

/// Makes lows, mids and highs louder or softer, each by itself. With all three at 0 the sound stays exactly as it is.
#[derive(Clone, Debug)]
pub struct Equalizer {
    sample_rate: f32,
    pace: Pace,
    amount: f32,
    gains: Slide<3>,
    shapes: [Shape; 3],
    charges: [Charge; 3],
}

impl Equalizer {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: EqualizerSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let gains = values(settings);
        Self {
            sample_rate,
            pace: Pace::at(sample_rate),
            amount: within(settings.amount, 0.0, 1.0),
            gains: Slide::still(gains.map(|gain| (Scale::Decibels, gain))),
            shapes: shapes(gains, sample_rate),
            charges: Default::default(),
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. The sound in it stays. Call [`Equalizer::silence`] too if it should
    /// not.
    pub fn jump_to(&mut self, settings: EqualizerSettings) {
        let gains = values(settings);
        self.amount = within(settings.amount, 0.0, 1.0);
        self.gains.jump_to(gains);
        self.shapes = shapes(gains, self.sample_rate);
    }

    /// Forget all sound, which is as quick as a step. While something is heard, that clicks.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.charges = Default::default();
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: EqualizerSettings) -> Frame {
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        if self.gains.toward(values(settings), self.pace) {
            self.shapes = shapes(self.gains.now(), self.sample_rate);
        }
        let input = clean(input);
        let bands = self.shapes.iter().zip(&mut self.charges);
        let output = bands.fold(input, |frame, (shape, charge)| {
            let (output, next) = shape.step(*charge, frame);
            *charge = next;
            output
        });
        mix(input, output, self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound, tone_gain};

    const FLAT: EqualizerSettings = EqualizerSettings {
        amount: 1.0,
        low: 0.0,
        mid: 0.0,
        high: 0.0,
    };

    #[test]
    fn lows_mids_and_highs_change_apart() {
        let low = EqualizerSettings { low: -12.0, ..FLAT };
        let mid = EqualizerSettings { mid: 6.0, ..FLAT };
        let high = EqualizerSettings { high: 9.0, ..FLAT };
        for (settings, hz, decibels) in [
            (low, 30.0, -12.0),
            (low, 320.0, -6.0),
            (low, 5_000.0, 0.0),
            (mid, 1_000.0, 6.0),
            (mid, 30.0, 0.0),
            (mid, 18_000.0, 0.0),
            (high, 100.0, 0.0),
            (high, 3_200.0, 4.5),
            (high, 18_000.0, 9.0),
        ] {
            let mut equalizer = Equalizer::new(settings, RATE);
            let heard = tone_gain(hz, |input| equalizer.step(input, settings));
            assert!(
                (heard - decibels).abs() < 0.4,
                "{heard} dB at {hz} Hz: {settings:?}"
            );
        }
    }

    #[test]
    fn a_flat_one_and_one_that_is_off_leave_the_sound_as_it_is() {
        let off = EqualizerSettings {
            amount: 0.0,
            low: 40.0,
            ..FLAT
        };
        for settings in [FLAT, off] {
            let mut equalizer = Equalizer::new(settings, RATE);
            for (_, input) in sound(5_000) {
                assert_eq!(equalizer.step(input, settings), input);
            }
        }
    }

    #[test]
    fn nothing_clicks_when_a_band_is_killed_or_brought_back_at_any_rate() {
        let turned = [
            EqualizerSettings { low: -40.0, ..FLAT },
            EqualizerSettings { mid: -40.0, ..FLAT },
            EqualizerSettings {
                high: -40.0,
                ..FLAT
            },
            EqualizerSettings { low: 12.0, ..FLAT },
        ];
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in turned.into_iter().flat_map(|to| [(FLAT, to), (to, FLAT)]) {
                let mut equalizer = Equalizer::new(from, rate);
                let sharper = sharpest_turn(rate, |input, is_turned, _| {
                    equalizer.step(input, if is_turned { to } else { from })
                });
                assert!(sharper < 2.0, "{sharper} at {rate}: {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives() {
        let from = FLAT;
        for to in [
            EqualizerSettings { low: -40.0, ..from },
            EqualizerSettings { mid: 6.0, ..from },
            EqualizerSettings { high: 9.0, ..from },
        ] {
            let mut turned = Equalizer::new(from, RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            turned.silence();
            let mut fresh = Equalizer::new(to, RATE);
            for (_, input) in sound(1_000) {
                assert_eq!(turned.step(input, to), fresh.step(input, to), "{to:?}");
            }
        }
    }

    #[test]
    fn a_jump_is_there_at_once_and_silence_forgets_the_sound() {
        let low = EqualizerSettings { low: 9.0, ..FLAT };
        let mut turned = Equalizer::new(FLAT, RATE);
        turned.step([1.0; 2], FLAT);
        turned.jump_to(low);
        turned.silence();
        let mut fresh = Equalizer::new(low, RATE);
        for (_, input) in sound(1_000) {
            assert_eq!(turned.step(input, low), fresh.step(input, low));
        }
    }

    #[test]
    fn it_recovers_from_any_sound_and_any_settings() {
        for wild in [f32::NAN, f32::INFINITY, -1e30] {
            let settings = EqualizerSettings {
                amount: wild,
                low: wild,
                mid: wild,
                high: wild,
            };
            let mut equalizer = Equalizer::new(FLAT, RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(equalizer.step([x; 2], settings)[0].is_finite());
            }
            for _ in 0..96_000 {
                equalizer.step([0.0; 2], FLAT);
            }
            assert_eq!(equalizer.step([0.05; 2], FLAT), [0.05; 2]);
        }
    }
}
