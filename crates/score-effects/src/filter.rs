//! A filter of eight kinds.

use crate::band::{Band, Charge, MOST_DECIBELS, Shape};
use crate::glide::{Fade, Pace};
use crate::slide::{Scale, Slide};
use crate::{Frame, clean, mix, playable, within};
use std::f32::consts::FRAC_1_SQRT_2;

const LOWEST: f32 = 20.0;
const HIGHEST: f32 = 20_000.0;
/// The widest and the narrowest.
const RESONANCES: (f32, f32) = (0.01, 1_000.0);

/// What a filter does with the sound around its pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterKind {
    /// Takes away what is higher, by 12 dB in each octave.
    #[default]
    LowPass,
    /// Takes away what is lower, by 12 dB in each octave.
    HighPass,
    /// Leaves only what is near.
    BandPass,
    /// Takes away only what is near.
    Notch,
    /// Keeps every pitch as loud, and only turns their phases. Mixed with the sound itself it takes away what is near.
    AllPass,
    /// Makes what is near louder or softer.
    Peak,
    /// Makes what is lower louder or softer.
    LowShelf,
    /// Makes what is higher louder or softer.
    HighShelf,
}

/// How the filter works. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    /// How much of the sound is filtered, from 0 for none of it to 1 for all of it.
    pub amount: f32,
    /// What it does. Another kind fades in over 50 ms.
    pub kind: FilterKind,
    /// Where it does that, from 20 to 20,000 Hz. It slides to a new one by equal intervals.
    pub pitch: f32,
    /// From 0.01 to 1,000. In a low-pass or high-pass, how many times as loud the pitch itself gets, where 0.707 has no
    /// peak. In a band-pass, notch, all-pass or peak, how narrow it is, where 1 is about an octave and a third. Shelves
    /// have none.
    pub resonance: f32,
    /// How much louder a peak or a shelf makes its part of the sound, from -40 to 40 decibels. The other kinds have
    /// none.
    pub gain: f32,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            kind: FilterKind::LowPass,
            pitch: 1_000.0,
            resonance: FRAC_1_SQRT_2,
            gain: 0.0,
        }
    }
}

/// Pitch, resonance and gain, each within its range.
fn values(settings: FilterSettings) -> [f32; 3] {
    let (widest, narrowest) = RESONANCES;
    [
        within(settings.pitch, LOWEST, HIGHEST),
        within(settings.resonance, widest, narrowest),
        within(settings.gain, -MOST_DECIBELS, MOST_DECIBELS),
    ]
}

fn slide([pitch, resonance, gain]: [f32; 3]) -> Slide<3> {
    Slide::still([
        (Scale::Octaves, pitch),
        (Scale::Octaves, resonance),
        (Scale::Decibels, gain),
    ])
}

/// A filter that can be turned at every sample. It keeps its shape up to the highest sounds, and does not delay.
///
/// With much resonance a tone at its pitch gets as many times as loud, so put a [`Limiter`](crate::Limiter) behind it.
#[derive(Clone, Debug)]
pub struct Filter {
    sample_rate: f32,
    pace: Pace,
    settings: FilterSettings,
    /// Where the settings lead.
    wanted: [f32; 3],
    amount: f32,
    now: Slide<3>,
    kind: Fade<FilterKind>,
    shapes: Fade<Shape>,
    /// The shapes are not where the settings are.
    is_moved: bool,
    charge: Charge,
    /// Of the kind that fades out. The same as the other while nothing fades.
    old_charge: Charge,
}

impl Filter {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: FilterSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let wanted = values(settings);
        let shape = Shape::of(settings.kind, band(wanted), sample_rate);
        Self {
            sample_rate,
            pace: Pace::at(sample_rate),
            settings,
            wanted,
            amount: within(settings.amount, 0.0, 1.0),
            now: slide(wanted),
            kind: Fade::still(settings.kind),
            shapes: Fade::still(shape),
            is_moved: false,
            charge: Charge::default(),
            old_charge: Charge::default(),
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called. The sound in it stays. Call [`Filter::silence`] too if it should not.
    pub fn jump_to(&mut self, settings: FilterSettings) {
        self.want(settings);
        self.amount = within(settings.amount, 0.0, 1.0);
        self.now.jump_to(self.wanted);
        self.kind = Fade::still(settings.kind);
        self.old_charge = self.charge;
        self.shape(|now| now);
        self.is_moved = false;
    }

    /// Forget all sound, which is as quick as a step. While something is heard, that clicks.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.charge = Charge::default();
        self.old_charge = Charge::default();
    }

    /// Note where these settings lead.
    fn want(&mut self, settings: FilterSettings) {
        if self.settings != settings {
            self.settings = settings;
            self.wanted = values(settings);
        }
    }

    /// The next frame.
    pub fn step(&mut self, input: Frame, settings: FilterSettings) -> Frame {
        if self.glide(settings) || self.is_moved {
            self.shape(|now| now);
            self.is_moved = false;
        }
        self.hear(input)
    }

    /// The next frame of a filter that something moves, such as an envelope or a wave. The settings glide as always.
    /// `moved` gets them as they are now and says how they are heard, at once. Of what it gives back, only pitch,
    /// resonance and gain count.
    ///
    /// ```
    /// use score_effects::{Filter, FilterSettings};
    ///
    /// let settings = FilterSettings { pitch: 400.0, ..FilterSettings::default() };
    /// let mut filter = Filter::new(settings, 48_000.0);
    /// for n in 0..480_u16 {
    ///     let octaves = (f32::from(n) * 0.001).sin();
    ///     let higher = |now: FilterSettings| FilterSettings { pitch: now.pitch * octaves.exp2(), ..now };
    ///     let frame = filter.step_moved([0.2; 2], settings, higher);
    ///     # assert!(frame[0] > 0.0);
    /// }
    /// ```
    pub fn step_moved(
        &mut self,
        input: Frame,
        settings: FilterSettings,
        moved: impl Fn(FilterSettings) -> FilterSettings,
    ) -> Frame {
        self.glide(settings);
        self.shape(moved);
        self.is_moved = true;
        self.hear(input)
    }

    /// One sample closer to these settings. True when the filter changes its shape for that.
    fn glide(&mut self, settings: FilterSettings) -> bool {
        self.want(settings);
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        let is_fading = !self.kind.is_at(settings.kind);
        self.kind.toward(settings.kind, self.pace);
        self.now.toward(self.wanted, self.pace) || is_fading
    }

    fn shape(&mut self, moved: impl Fn(FilterSettings) -> FilterSettings) {
        let [pitch, resonance, gain] = self.now.now();
        self.shapes = self.kind.map(|kind| {
            let now = FilterSettings {
                amount: self.amount,
                kind,
                pitch,
                resonance,
                gain,
            };
            Shape::of(kind, band(values(moved(now))), self.sample_rate)
        });
    }

    fn hear(&mut self, input: Frame) -> Frame {
        let input = clean(input);
        let (new, charge) = self.shapes.aim().step(self.charge, input);
        self.charge = charge;
        let output = if let Some((shape, share)) = self.shapes.behind() {
            let (old, old_charge) = shape.step(self.old_charge, input);
            self.old_charge = old_charge;
            mix(old, new, share)
        } else {
            self.old_charge = charge;
            new
        };
        mix(input, output, self.amount)
    }
}

fn band([hz, q, gain]: [f32; 3]) -> Band {
    Band { hz, q, gain }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_turn, sound, tone_gain};

    const ALL: [FilterKind; 8] = [
        FilterKind::LowPass,
        FilterKind::HighPass,
        FilterKind::BandPass,
        FilterKind::Notch,
        FilterKind::AllPass,
        FilterKind::Peak,
        FilterKind::LowShelf,
        FilterKind::HighShelf,
    ];

    fn assert_gains(settings: FilterSettings, expected: &[(f32, f32)]) {
        for (hz, decibels) in expected {
            let mut filter = Filter::new(settings, RATE);
            let heard = tone_gain(*hz, |input| filter.step(input, settings));
            assert!(
                (heard - decibels).abs() < 0.4,
                "{heard} dB at {hz} Hz, not {decibels}: {settings:?}"
            );
        }
    }

    #[test]
    fn each_kind_lets_through_what_it_should() {
        let at_1000 = |kind| FilterSettings {
            kind,
            resonance: match kind {
                FilterKind::LowPass | FilterKind::HighPass => FRAC_1_SQRT_2,
                _ => 1.0,
            },
            gain: 12.0,
            ..FilterSettings::default()
        };
        let same = [(100.0, 0.0), (1_000.0, 0.0), (9_000.0, 0.0)];
        // 12 dB for every octave away from 1 kHz.
        for (kind, gains) in [
            (
                FilterKind::LowPass,
                [(100.0, 0.0), (1_000.0, -3.0), (4_000.0, -24.5)],
            ),
            (
                FilterKind::HighPass,
                [(10_000.0, 0.0), (1_000.0, -3.0), (250.0, -24.1)],
            ),
            (
                FilterKind::BandPass,
                [(1_000.0, 0.0), (100.0, -20.0), (100.0, -20.0)],
            ),
            (
                FilterKind::Notch,
                [(50.0, 0.0), (15_000.0, 0.0), (15_000.0, 0.0)],
            ),
            (FilterKind::AllPass, same),
            (
                FilterKind::Peak,
                [(1_000.0, 12.0), (50.0, 0.0), (50.0, 0.0)],
            ),
            (
                FilterKind::LowShelf,
                [(40.0, 12.0), (1_000.0, 6.0), (15_000.0, 0.0)],
            ),
            (
                FilterKind::HighShelf,
                [(40.0, 0.0), (1_000.0, 6.0), (15_000.0, 12.0)],
            ),
        ] {
            assert_gains(at_1000(kind), &gains);
        }
        let mut notch = Filter::new(at_1000(FilterKind::Notch), RATE);
        let left = tone_gain(1_000.0, |input| {
            notch.step(input, at_1000(FilterKind::Notch))
        });
        assert!(left < -40.0, "{left}");
    }

    #[test]
    fn a_peak_is_as_narrow_as_its_resonance() {
        // The curve of the "Audio EQ Cookbook" (Bristow-Johnson), an octave below the peak.
        for (resonance, decibels) in [(1.0, 3.96), (2.0, 1.47)] {
            for gain in [12.0, -12.0_f32] {
                let peak = FilterSettings {
                    kind: FilterKind::Peak,
                    resonance,
                    gain,
                    ..FilterSettings::default()
                };
                let beside = decibels * gain.signum();
                assert_gains(peak, &[(1_000.0, gain), (500.0, beside)]);
            }
        }
    }

    #[test]
    fn resonance_lifts_the_pitch_by_as_much_and_leaves_a_shelf_alone() {
        let loud = |kind, resonance, gain| FilterSettings {
            kind,
            resonance,
            gain,
            ..FilterSettings::default()
        };
        assert_gains(loud(FilterKind::LowPass, 4.0, 0.0), &[(1_000.0, 12.04)]);
        assert_gains(loud(FilterKind::HighPass, 4.0, 0.0), &[(1_000.0, 12.04)]);
        assert_gains(
            loud(FilterKind::LowShelf, 9.0, 6.0),
            &[(1_000.0, 3.0), (40.0, 6.0)],
        );
        let narrow = [(500.0, 0.0), (1_000.0, 0.0), (1_300.0, 0.0)];
        assert_gains(loud(FilterKind::AllPass, 4.0, 0.0), &narrow);
    }

    #[test]
    fn at_an_amount_of_0_the_sound_stays_as_it_is() {
        let off = FilterSettings {
            amount: 0.0,
            ..FilterSettings::default()
        };
        let mut filter = Filter::new(off, RATE);
        for x in [0.5, -0.25, 0.125] {
            assert_eq!(filter.step([x, -x], off), [x, -x]);
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        let start = FilterSettings {
            pitch: 400.0,
            gain: 6.0,
            ..FilterSettings::default()
        };
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for from in ALL {
                let still = FilterSettings {
                    kind: from,
                    ..start
                };
                let turns = ALL.map(|kind| FilterSettings { kind, ..still });
                let others = [
                    FilterSettings {
                        amount: 0.0,
                        ..still
                    },
                    FilterSettings {
                        pitch: 3_000.0,
                        ..still
                    },
                    FilterSettings {
                        resonance: 5.0,
                        ..still
                    },
                    FilterSettings {
                        gain: -12.0,
                        ..still
                    },
                ];
                for turned in turns.into_iter().chain(others) {
                    let mut filter = Filter::new(still, rate);
                    let sharper = sharpest_turn(rate, |input, is_turned, _| {
                        filter.step(input, if is_turned { turned } else { still })
                    });
                    assert!(
                        sharper < 2.0,
                        "{sharper} at {rate}: {still:?} to {turned:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_moved_filter_is_the_same_filter_elsewhere_and_comes_back() {
        let still = FilterSettings::default();
        let higher = FilterSettings {
            pitch: 2_000.0,
            ..still
        };
        let twice = |now: FilterSettings| FilterSettings {
            pitch: now.pitch * 2.0,
            ..now
        };
        let (mut moved, mut there) = (Filter::new(still, RATE), Filter::new(higher, RATE));
        for (_, input) in sound(1_000) {
            assert_eq!(
                moved.step_moved(input, still, twice),
                there.step(input, higher)
            );
        }
        let mut back = Filter::new(still, RATE);
        moved.silence();
        for (_, input) in sound(1_000) {
            assert_eq!(moved.step(input, still), back.step(input, still));
        }
    }

    #[test]
    fn another_kind_does_not_click_in_a_filter_that_moves() {
        let still = FilterSettings::default();
        let high = FilterSettings {
            kind: FilterKind::HighPass,
            ..still
        };
        let mut filter = Filter::new(still, RATE);
        let sharper = sharpest_turn(RATE, |input, is_turned, _| {
            let settings = if is_turned { high } else { still };
            filter.step_moved(input, settings, |now| FilterSettings {
                pitch: now.pitch * 1.5,
                ..now
            })
        });
        assert!(sharper < 2.0, "{sharper}");
    }

    /// With all settings turned at every sample, and what is not a number.
    #[test]
    fn it_never_runs_away() {
        let mut filter = Filter::new(FilterSettings::default(), RATE);
        for n in 0..200_000_u32 {
            let odd = [f32::NAN, f32::INFINITY, -1.0, 0.0, 30.0, 1e9];
            let pick = |step: u32| odd[(n / step % 6) as usize];
            let settings = FilterSettings {
                amount: 1.0,
                kind: ALL[(n / 7 % 8) as usize],
                pitch: if n % 2 == 0 { 20_000.0 } else { pick(3) },
                resonance: pick(5).min(4.0),
                gain: pick(11).min(12.0),
            };
            if n % 3 == 0 {
                filter.jump_to(settings);
            }
            let loud = if n % 100 < 50 { 1.0 } else { -1.0 };
            let [left, right] = filter.step([loud, pick(13)], settings);
            assert!(
                left.is_finite() && right.is_finite() && left.abs() < 1e3,
                "{left} {right} after {n}"
            );
        }
    }

    #[test]
    fn a_turned_setting_arrives() {
        let from = FilterSettings {
            kind: FilterKind::Peak,
            gain: 6.0,
            ..FilterSettings::default()
        };
        for to in [
            FilterSettings {
                kind: FilterKind::HighPass,
                ..from
            },
            FilterSettings {
                pitch: 3_000.0,
                ..from
            },
            FilterSettings {
                resonance: 4.0,
                ..from
            },
            FilterSettings {
                gain: -12.0,
                ..from
            },
            FilterSettings {
                amount: 0.5,
                ..from
            },
        ] {
            let mut turned = Filter::new(from, RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            turned.silence();
            let mut fresh = Filter::new(to, RATE);
            for (_, input) in sound(1_000) {
                assert_eq!(turned.step(input, to), fresh.step(input, to), "{to:?}");
            }
        }
    }

    #[test]
    fn a_jump_is_there_at_once_and_silence_forgets_the_sound() {
        let high = FilterSettings {
            pitch: 5_000.0,
            resonance: 3.0,
            ..FilterSettings::default()
        };
        let mut turned = Filter::new(FilterSettings::default(), RATE);
        turned.step([1.0; 2], FilterSettings::default());
        turned.jump_to(high);
        turned.silence();
        let mut fresh = Filter::new(high, RATE);
        for x in [1.0, 0.3, -0.5, 0.0] {
            assert_eq!(turned.step([x; 2], high), fresh.step([x; 2], high));
        }
    }
}
