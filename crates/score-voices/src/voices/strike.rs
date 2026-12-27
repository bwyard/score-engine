use crate::params::Params;
use prime_osc::exp_curve;

/// Bend of a fall that has lost two thirds of its way after a fifth of its time.
pub const CURVED: f32 = 5.0;
/// Bend of a fall that loses 6 decibels in every tenth of its time, as a circuit does that rings and is left alone.
pub const RINGS: f32 = 7.0;

/// Level of a sound that is struck and then left alone, as a function of its age in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub attack: f32,
    /// Share of the length at full level before the fade.
    pub hold: f32,
    pub length: f32,
    /// Shape of the fade: 0 is a straight line, higher falls faster at first.
    pub bend: f32,
}

impl Strike {
    pub fn level(&self, age: f32) -> f32 {
        let rise = (age / self.attack.max(1e-4)).min(1.0);
        let held = self.hold * self.length;
        rise * fall(1.0, 0.0, self.length - held, self.bend, age - held)
    }

    pub fn is_over(&self, age: f32) -> bool {
        age >= self.length
    }
}

/// Seconds that a drum lasts at least. Any shorter is a click, or nothing at all.
const SHORTEST: f32 = 0.005;

/// How long a drum lasts whose sound is all in one fade. One with a second sound can do without either of them.
pub fn decay(params: Params, usual: f32) -> f32 {
    params.seconds_or("decay", usual).max(SHORTEST)
}

/// From one value to another in `seconds`, which it then holds.
pub fn fall(from: f32, to: f32, seconds: f32, bend: f32, age: f32) -> f32 {
    if age <= 0.0 {
        from
    } else if age >= seconds {
        to
    } else {
        from + (to - from) * exp_curve(age / seconds, bend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PLAIN: Strike = Strike {
        attack: 0.01,
        hold: 0.25,
        length: 0.4,
        bend: 0.0,
    };

    #[test]
    fn a_strike_rises_holds_and_fades() {
        let expected = [
            (0.0, 0.0),
            (0.005, 0.5),
            (0.01, 1.0),
            (0.1, 1.0),
            (0.25, 0.5),
            (0.4, 0.0),
            (9.0, 0.0),
        ];
        for (age, level) in expected {
            assert!((PLAIN.level(age) - level).abs() < 1e-5, "at {age} s");
        }
        assert!(!PLAIN.is_over(0.399) && PLAIN.is_over(0.4));
    }

    #[test]
    fn a_curved_fall_has_lost_two_thirds_after_a_fifth() {
        assert!((fall(300.0, 100.0, 1.0, CURVED, 0.2) - 172.7).abs() < 0.1);
        assert!((fall(300.0, 100.0, 1.0, CURVED, 1.0) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_drum_lasts_as_long_as_a_song_says_but_never_too_short_to_hear() {
        for (given, seconds) in [
            (json!({}), 0.3),
            (json!({ "decay": 0 }), 0.005),
            (json!({ "decay": 0.004 }), 0.005),
            (json!({ "decay": 0.006 }), 0.006),
            (json!({ "decay": 2 }), 2.0),
        ] {
            let params = Params::new(given.as_object().expect("settings"));
            assert_eq!(decay(params, 0.3), seconds, "{given}");
        }
    }

    /// As the rattle of a snare that a song leaves out.
    #[test]
    fn no_time_at_all_is_over_at_once_and_stays_finite() {
        let instant = Strike {
            attack: 0.0,
            length: 0.0,
            ..PLAIN
        };
        assert!(instant.is_over(0.0) && instant.level(0.0) == 0.0);
        assert!((fall(80.0, 40.0, 0.0, CURVED, 0.001) - 40.0).abs() < 1e-4);
    }
}
