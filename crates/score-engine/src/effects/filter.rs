//! What songs say about filters and the equaliser.

use crate::params::Params;
use score_effects::{EqualizerSettings, FilterKind, FilterSettings};
use score_voices::engine::louder;
use std::f32::consts::FRAC_1_SQRT_2;

const MOST_DECIBELS: f32 = 40.0;

/// Resonance that songs give in decibels, as Web Audio does.
fn resonance(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

pub fn filter(params: Params) -> FilterSettings {
    let kinds = [
        ("lowpass", FilterKind::LowPass),
        ("highpass", FilterKind::HighPass),
        ("bandpass", FilterKind::BandPass),
        ("notch", FilterKind::Notch),
        ("allpass", FilterKind::AllPass),
        ("peaking", FilterKind::Peak),
        ("lowshelf", FilterKind::LowShelf),
        ("highshelf", FilterKind::HighShelf),
    ];
    let kind = params.one_of_or("type", &kinds, FilterKind::LowPass);
    let pitch = params.number_or("frequency", 20.0..=20_000.0, 1_000.0);
    let q = || params.number("Q", 0.0..=30.0);
    FilterSettings {
        amount: 1.0,
        kind,
        pitch,
        resonance: match kind {
            FilterKind::LowPass | FilterKind::HighPass => q().map_or(FRAC_1_SQRT_2, resonance),
            FilterKind::LowShelf | FilterKind::HighShelf => FRAC_1_SQRT_2,
            FilterKind::BandPass | FilterKind::Notch | FilterKind::AllPass | FilterKind::Peak => {
                q().unwrap_or(1.0)
            }
        },
        gain: match kind {
            FilterKind::Peak | FilterKind::LowShelf | FilterKind::HighShelf => {
                params.number_or("gain", -MOST_DECIBELS..=MOST_DECIBELS, 0.0)
            }
            FilterKind::LowPass
            | FilterKind::HighPass
            | FilterKind::BandPass
            | FilterKind::Notch
            | FilterKind::AllPass => 0.0,
        },
    }
}

/// Lows, mids and highs, each louder or quieter by some decibels.
pub fn equaliser(params: Params) -> EqualizerSettings {
    let gain = |name| params.number_or(name, -MOST_DECIBELS..=MOST_DECIBELS, 0.0);
    EqualizerSettings {
        amount: 1.0,
        low: gain("low"),
        mid: gain("mid"),
        high: gain("high"),
    }
}

/// The same filter, `times` higher and with `resonance` times the decibels, or the ratio where it has one.
pub fn moved(now: FilterSettings, times: f32, resonance: f32) -> FilterSettings {
    FilterSettings {
        pitch: now.pitch * times,
        resonance: match now.kind {
            FilterKind::LowPass | FilterKind::HighPass => louder(now.resonance, resonance),
            FilterKind::BandPass
            | FilterKind::Notch
            | FilterKind::AllPass
            | FilterKind::Peak
            | FilterKind::LowShelf
            | FilterKind::HighShelf => now.resonance * resonance,
        },
        ..now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[expect(
        clippy::needless_pass_by_value,
        reason = "settings read better without a borrow"
    )]
    fn read<T>(params: Value, read: fn(Params) -> T) -> T {
        read(Params::new(params.as_object().expect("settings")))
    }

    #[test]
    fn a_filter_is_a_low_pass_at_1000_hz_without_a_peak_unless_told_otherwise() {
        assert_eq!(read(json!({}), filter), FilterSettings::default());
    }

    #[test]
    fn every_kind_has_a_word_and_only_the_settings_it_uses() {
        for (word, kind, resonance, gain) in [
            ("lowpass", FilterKind::LowPass, 10.0, 0.0),
            ("highpass", FilterKind::HighPass, 10.0, 0.0),
            ("bandpass", FilterKind::BandPass, 20.0, 0.0),
            ("notch", FilterKind::Notch, 20.0, 0.0),
            ("allpass", FilterKind::AllPass, 20.0, 0.0),
            ("peaking", FilterKind::Peak, 20.0, 6.0),
            ("lowshelf", FilterKind::LowShelf, FRAC_1_SQRT_2, 6.0),
            ("highshelf", FilterKind::HighShelf, FRAC_1_SQRT_2, 6.0),
        ] {
            let given = json!({ "type": word, "frequency": 500, "Q": 20, "gain": 6 });
            let expected = FilterSettings {
                amount: 1.0,
                kind,
                pitch: 500.0,
                resonance,
                gain,
            };
            assert_eq!(read(given, filter), expected, "{word}");
        }
    }

    #[test]
    fn the_equaliser_has_a_word_for_each_band() {
        let expected = EqualizerSettings {
            amount: 1.0,
            low: -12.0,
            mid: 6.0,
            high: 9.0,
        };
        let given = json!({ "low": -12, "mid": 6, "high": 9 });
        assert_eq!(read(given, equaliser), expected);
        assert_eq!(read(json!({}), equaliser), EqualizerSettings::default());
    }

    #[test]
    fn a_moved_filter_is_higher_and_has_times_the_decibels_or_the_ratio() {
        let at = |kind| FilterSettings {
            kind,
            resonance: 4.0,
            ..FilterSettings::default()
        };
        for (kind, resonance) in [
            (FilterKind::LowPass, 16.0),
            (FilterKind::HighPass, 16.0),
            (FilterKind::BandPass, 8.0),
            (FilterKind::Peak, 8.0),
        ] {
            let expected = FilterSettings {
                pitch: 3_000.0,
                resonance,
                ..at(kind)
            };
            assert_eq!(moved(at(kind), 3.0, 2.0), expected);
        }
    }
}
