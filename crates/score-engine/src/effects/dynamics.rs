//! What songs say about the effects that follow how loud the sound is.

use crate::params::Params;
use score_effects::{CompressorSettings, GateSettings, LimiterSettings};
use std::ops::RangeInclusive;

/// From quieter than anyone can hear to full level, in decibels.
const LEVELS: RangeInclusive<f32> = -120.0..=0.0;
const RATIOS: RangeInclusive<f32> = 1.0..=100.0;
const SECONDS: RangeInclusive<f32> = 0.0..=5.0;

pub fn compressor(params: Params) -> CompressorSettings {
    CompressorSettings {
        amount: 1.0,
        threshold: params.number_or("threshold", LEVELS, -24.0),
        ratio: params.number_or("ratio", RATIOS, 4.0),
        knee: params.number_or("knee", 0.0..=40.0, 6.0),
        attack: params.number_or("attack", SECONDS, 0.003),
        release: params.number_or("release", SECONDS, 0.25),
        makeup: params.number_or("makeup", 0.0..=40.0, 0.0),
    }
}

pub fn limiter(params: Params) -> LimiterSettings {
    LimiterSettings {
        amount: 1.0,
        ceiling: params.number_or("ceiling", -60.0..=0.0, -0.3),
        release: params.number_or("release", SECONDS, 0.1),
    }
}

pub fn gate(params: Params) -> GateSettings {
    GateSettings {
        amount: 1.0,
        threshold: params.number_or("threshold", LEVELS, -40.0),
        ratio: params.number_or("ratio", RATIOS, 10.0),
        attack: params.number_or("attack", SECONDS, 0.001),
        release: params.number_or("release", SECONDS, 0.05),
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
    fn without_settings_they_start_where_the_effects_do() {
        assert_eq!(read(json!({}), compressor), CompressorSettings::default());
        assert_eq!(read(json!({}), limiter), LimiterSettings::default());
        assert_eq!(read(json!({}), gate), GateSettings::default());
    }

    #[test]
    fn every_setting_has_its_word() {
        let given = json!({
            "threshold": -20, "ratio": 2, "knee": 10, "attack": 0.5, "release": 0.25, "makeup": 6, "ceiling": -6,
        });
        let expected = CompressorSettings {
            amount: 1.0,
            threshold: -20.0,
            ratio: 2.0,
            knee: 10.0,
            attack: 0.5,
            release: 0.25,
            makeup: 6.0,
        };
        assert_eq!(read(given.clone(), compressor), expected);
        let expected = LimiterSettings {
            amount: 1.0,
            ceiling: -6.0,
            release: 0.25,
        };
        assert_eq!(read(given.clone(), limiter), expected);
        let expected = GateSettings {
            amount: 1.0,
            threshold: -20.0,
            ratio: 2.0,
            attack: 0.5,
            release: 0.25,
        };
        assert_eq!(read(given, gate), expected);
    }
}
