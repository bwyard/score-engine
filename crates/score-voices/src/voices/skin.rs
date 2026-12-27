//! Toms, congas, claves and the edge of a snare: a few tones that fall to their pitch, and the noise of the stick.

use super::hihat::Band;
use super::strike::{CURVED, RINGS, Strike, fall};
use super::{most, tuned, white_noise};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use prime_osc::{lfo_sine, osc_step};
use prime_signal::{SvfState, svf_step};

const TONES: usize = 3;

/// How many times higher than the pitch of the drum, how loud, and the share of its length in which it loses two thirds.
type Tone = (f32, f32, f32);

/// What makes one drum different from another, measured from recordings.
#[derive(Debug, PartialEq)]
struct Drum {
    hz: f32,
    tones: [Tone; TONES],
    /// Semitones above its pitch where it starts, and the seconds it takes to fall.
    pitch_from: f32,
    pitch_fall: f32,
    /// Centre, level, and the seconds in which it loses two thirds.
    stick: (f32, f32, f32),
    /// Noise below this pitch that outlasts the drum, its level, and the seconds in which it loses two thirds.
    room: (f32, f32, f32),
    length: f32,
    /// Shape of the fade.
    bend: f32,
    /// Level at which the tones are pressed against their limits, where they bend each other. 0 leaves them alone.
    pressed: f32,
}

/// A tone that lasts as long as the drum.
const LASTS: f32 = 1e9;

/// No sound of this kind.
const NONE: (f32, f32, f32) = (0.0, 0.0, 0.0);
const SILENT: Tone = (1.0, 0.0, LASTS);

static TOM: Drum = Drum {
    hz: 110.0,
    tones: [(1.0, 0.8, LASTS), (2.0, 0.4, 0.2), (3.0, 0.3, 0.2)],
    pitch_from: 5.0,
    pitch_fall: 0.2,
    stick: (900.0, 0.9, 0.02),
    room: NONE,
    length: 0.5,
    bend: CURVED,
    pressed: 0.0,
};
static CONGA: Drum = Drum {
    hz: 281.0,
    tones: [(1.0, 0.9, LASTS), (2.0, 0.0, 1.0), (3.0, 0.0, 1.0)],
    pitch_from: 4.0,
    pitch_fall: 0.012,
    stick: (900.0, 0.25, 0.003),
    room: NONE,
    length: 0.21,
    bend: CURVED,
    pressed: 0.0,
};
static RIMSHOT: Drum = Drum {
    hz: 231.0,
    tones: [(1.0, 0.45, 0.25), (2.07, 0.6, 0.1), (4.32, 0.9, 0.08)],
    pitch_from: 0.0,
    pitch_fall: 0.0,
    stick: (2_000.0, 1.1, 0.004),
    room: NONE,
    length: 0.1,
    bend: CURVED,
    pressed: 0.0,
};

/// A drum of the TR-808: one tone that rings and is left alone.
const fn ringing(hz: f32, level: f32, length: f32) -> Drum {
    Drum {
        hz,
        tones: [(1.0, level, LASTS), SILENT, SILENT],
        pitch_from: 0.05,
        pitch_fall: 0.1,
        stick: NONE,
        room: NONE,
        length,
        bend: RINGS,
        pressed: 0.0,
    }
}

/// The same circuit, which a tom lets fall a little and has a room for.
const fn tom808(hz: f32, level: f32, length: f32, room: f32) -> Drum {
    Drum {
        pitch_from: 0.5,
        pitch_fall: 0.25,
        room: (300.0, room, 0.13),
        ..ringing(hz, level, length)
    }
}

static TOMS808: [Drum; 3] = [
    tom808(88.5, 0.85, 0.6, 0.3),
    tom808(134.5, 0.85, 0.4, 0.3),
    tom808(187.0, 0.9, 0.3, 0.2),
];
static CONGAS808: [Drum; 3] = [
    ringing(200.5, 0.85, 0.53),
    ringing(281.0, 0.85, 0.27),
    ringing(412.0, 0.9, 0.24),
];
/// Two tones that are far too loud for what comes after them, which makes most of the others.
static RIMSHOT808: Drum = Drum {
    hz: 475.0,
    tones: [(1.0, 2.3, LASTS), (1.96, 0.87, LASTS), (3.604, 13.4, 0.2)],
    pitch_from: 0.0,
    pitch_fall: 0.0,
    stick: NONE,
    room: NONE,
    length: 0.013,
    bend: 0.5,
    pressed: 0.8,
};
static CLAVES808: Drum = Drum {
    pitch_from: 0.0,
    bend: 3.0,
    ..ringing(2_422.0, 0.8, 0.036)
};
const STICK_Q: f32 = 0.5;
const ROOM_Q: f32 = 0.7;
const INAUDIBLE: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinSettings {
    drum: &'static Drum,
    fade: Strike,
    pitch_from: f32,
    pitch_fall: f32,
}

impl SkinSettings {
    pub fn read(name: &str, params: Params) -> Option<Self> {
        let sound = |[low, mid, high]: &'static [Drum; 3]| {
            params.one_of_or("sound", &[("low", low), ("mid", mid), ("high", high)], mid)
        };
        let drum = match name {
            "tom" => &TOM,
            "conga" => &CONGA,
            "rimshot" => &RIMSHOT,
            "tom808" => sound(&TOMS808),
            "conga808" => sound(&CONGAS808),
            "rimshot808" => &RIMSHOT808,
            "claves808" => &CLAVES808,
            _ => return None,
        };
        let bent = (!matches!(name, "rimshot" | "rimshot808" | "claves808")).then_some(params);
        Some(Self {
            drum,
            fade: Strike {
                attack: 0.0005,
                hold: 0.0,
                length: params.seconds_or("decay", drum.length),
                bend: drum.bend,
            },
            pitch_from: bent.map_or(drum.pitch_from, |params| {
                params.number_or("pitchFrom", -48.0..=48.0, drum.pitch_from)
            }),
            pitch_fall: bent.map_or(drum.pitch_fall, |params| {
                params.seconds_or("pitchFall", drum.pitch_fall)
            }),
        })
    }

    pub fn pitch(&self) -> f32 {
        self.drum.hz
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    settings: SkinSettings,
    age: u32,
    noise: u32,
    phases: [f32; TONES],
    stick: Band,
    room: SvfState,
}

impl Skin {
    pub fn start(settings: SkinSettings, seed: u32) -> Self {
        let (stick, noise) = Band::detuned((settings.drum.stick.0, STICK_Q), seed);
        Self {
            settings,
            age: 0,
            noise,
            phases: [0.0; TONES],
            stick,
            room: SvfState::REST,
        }
    }

    #[inline]
    pub fn step(mut self, sample_rate: f32, motion: Motion) -> (f32, Option<Self>) {
        let SkinSettings { drum, fade, .. } = self.settings;
        let age = approximate(self.age) / sample_rate;
        let above = fall(
            self.settings.pitch_from,
            0.0,
            self.settings.pitch_fall,
            CURVED,
            age,
        );
        let hz = drum.hz * (above / 12.0).exp2();
        let mut tones = 0.0;
        for (place, (times, level, share)) in self.phases.iter_mut().zip(drum.tones) {
            if level > 0.0 {
                let (sine, phase) =
                    osc_step(*place, tuned(hz * times, motion), sample_rate, lfo_sine);
                *place = phase;
                let lost = (-age / (share * fade.length).max(1e-4)).exp();
                tones += sine * level * lost * most(hz * times * motion.pitch);
            }
        }
        if drum.pressed > 0.0 {
            tones = drum.pressed * tones.tanh();
        }
        let (_, level, seconds) = drum.stick;
        // Inaudible after this.
        if age < 12.0 * seconds {
            let (hiss, noise) = white_noise(self.noise);
            let (passed, stick) = self.stick.step(hiss, sample_rate, motion);
            tones += passed * level * (-age / seconds).exp();
            self.noise = noise;
            self.stick = stick;
        }
        let mut sound = tones * fade.level(age);
        let (hz, level, seconds) = drum.room;
        let left = level * (-age / seconds.max(1e-3)).exp();
        if left > INAUDIBLE {
            let (hiss, noise) = white_noise(self.noise);
            let (out, room) = svf_step(self.room, hiss, tuned(hz, motion), ROOM_Q, sample_rate);
            sound += out.low * left;
            self.noise = noise;
            self.room = room;
        }
        self.age = self.age.saturating_add(1);
        let ended = fade.is_over(age) && left <= INAUDIBLE;
        (sound, (!ended).then_some(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn toms_and_congas_start_where_the_song_says_and_a_rimshot_never_falls() {
        let bent = json!({ "pitchFrom": 12, "pitchFall": 0.5 });
        let params = Params::new(bent.as_object().expect("settings"));
        for (name, expected) in [("tom", 12.0), ("conga", 12.0), ("rimshot", 0.0)] {
            let settings = SkinSettings::read(name, params).expect("a drum");
            assert_eq!(settings.pitch_from, expected, "{name}");
        }
    }
}
