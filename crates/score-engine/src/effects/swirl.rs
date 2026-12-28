//! Effects that move by themselves. Where they are is a function of the time alone, so nothing can drift.

use crate::params::Params;
use score_effects::{
    AutoPanSettings, ChorusSettings, FlangerSettings, PhaserSettings, RotarySettings, Sway,
};

const FASTEST: f32 = 50.0;

/// A moment of the song.
#[derive(Clone, Copy, Debug)]
pub struct Time {
    /// Since the start of the song.
    pub samples: f64,
    pub sample_rate: f32,
}

impl Time {
    pub fn seconds(self) -> f64 {
        self.samples / f64::from(self.sample_rate)
    }
}

fn rate(params: Params, usual: f32) -> f32 {
    params.number_or("rate", 0.0..=FASTEST, usual)
}

fn depth(params: Params) -> f32 {
    params.number_or("depth", 0.0..=1.0, 0.5)
}

pub fn chorus(params: Params, amount: f32) -> ChorusSettings {
    ChorusSettings {
        amount,
        rate: rate(params, 0.8),
        depth: depth(params),
        voices: params.whole_or("voices", 2.0..=4.0, 3.0),
    }
}

pub fn flanger(params: Params, amount: f32) -> FlangerSettings {
    FlangerSettings {
        amount,
        rate: rate(params, 0.25),
        depth: depth(params),
        feedback: params.number_or("feedback", 0.0..=0.95, 0.5),
    }
}

pub fn phaser(params: Params, amount: f32) -> PhaserSettings {
    PhaserSettings {
        amount,
        rate: rate(params, 1.0),
        depth: depth(params),
        stages: params.whole_or("stages", 2.0..=12.0, 4.0),
        feedback: params.number_or("feedback", 0.0..=0.95, 0.3),
    }
}

pub fn rotary(params: Params, amount: f32) -> RotarySettings {
    RotarySettings {
        amount,
        speed: params.number_or("speed", 0.0..=1.0, 1.0),
        depth: depth(params),
    }
}

pub fn autopan(params: Params) -> AutoPanSettings {
    AutoPanSettings {
        amount: 1.0,
        rate: rate(params, 1.0),
        depth: depth(params),
        sway: params.one_of_or(
            "shape",
            &[("sine", Sway::Sine), ("triangle", Sway::Triangle)],
            Sway::Sine,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_song_sets_the_chorus() {
        let read = |params: Value| chorus(Params::new(params.as_object().expect("settings")), 0.5);
        assert_eq!(read(json!({})), ChorusSettings::default());
        let expected = ChorusSettings {
            amount: 0.5,
            rate: 2.0,
            depth: 1.0,
            voices: 4.0,
        };
        assert_eq!(
            read(json!({ "rate": 2, "depth": 1, "voices": 4 })),
            expected
        );
    }

    #[test]
    fn a_song_sets_the_flanger() {
        let read = |params: Value| flanger(Params::new(params.as_object().expect("settings")), 0.5);
        assert_eq!(read(json!({})), FlangerSettings::default());
        let expected = FlangerSettings {
            amount: 0.5,
            rate: 2.0,
            depth: 1.0,
            feedback: 0.9,
        };
        assert_eq!(
            read(json!({ "rate": 2, "depth": 1, "feedback": 0.9 })),
            expected
        );
    }

    #[test]
    fn a_song_sets_the_phaser() {
        let read = |params: Value| phaser(Params::new(params.as_object().expect("settings")), 0.5);
        assert_eq!(read(json!({})), PhaserSettings::default());
        let expected = PhaserSettings {
            amount: 0.5,
            rate: 2.0,
            depth: 1.0,
            stages: 8.0,
            feedback: 0.9,
        };
        assert_eq!(
            read(json!({ "rate": 2, "depth": 1, "stages": 8, "feedback": 0.9 })),
            expected
        );
    }

    #[test]
    fn a_song_sets_the_speaker() {
        let read = |params: Value| rotary(Params::new(params.as_object().expect("settings")), 1.0);
        assert_eq!(read(json!({})), RotarySettings::default());
        let expected = RotarySettings {
            amount: 1.0,
            speed: 0.0,
            depth: 0.9,
        };
        assert_eq!(read(json!({ "speed": 0, "depth": 0.9 })), expected);
    }

    #[test]
    fn a_song_sets_the_autopan() {
        let read = |params: Value| autopan(Params::new(params.as_object().expect("settings")));
        assert_eq!(read(json!({})), AutoPanSettings::default());
        let expected = AutoPanSettings {
            amount: 1.0,
            rate: 2.0,
            depth: 1.0,
            sway: Sway::Triangle,
        };
        assert_eq!(
            read(json!({ "rate": 2, "depth": 1, "shape": "triangle" })),
            expected
        );
    }
}
