//! A swarm: eight saws that each wander around the pitch on a way of their own, spread between left and right.

use super::line::{EVERY, Line};
use super::strike::CURVED;
use super::wander::Wander;
use super::{Note, has_ended, moved, white_noise};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use crate::sound::Frame;
use prime_osc::{AdsrParams, AdsrState, adsr_curve_step, saw_step};
use prime_random::prng_next;
use std::f32::consts::TAU;

const VOICES: usize = 8;
/// Octaves to either side of the note with `spread` at 1. It grows with the square, so that a chorus has room too.
const WIDEST: f32 = 1.0;
/// New ways in a second with `speed` at 0, and how many times more there are at 1.
const FEWEST: f32 = 0.2;
const MORE: f32 = 50.0;
/// Octaves above the pitch up to which the highs are heard with `brightness` at 0, and how many more at 1.
const DARKEST: f32 = 0.5;
const BRIGHTER: f32 = 6.0;
/// How loud each saw is on the left. The other way round on the right.
const LEFT: [f32; VOICES] = [1.38, 0.62, 1.18, 0.9, 1.1, 0.79, 1.27, 0.31];
/// Where in its wave each saw starts. By chance some notes would be 10 dB louder than others. From here each of the first 16
/// overtones is within 4 dB of the level of eight saws that are not in step, left and right.
const STARTS: [f32; VOICES] = [0.0, 0.269, 0.525, 0.517, 0.947, 0.139, 0.164, 0.44];
/// So that it is about as loud as the other instruments.
const LEVEL: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwarmSettings {
    pub level: AdsrParams,
    spread: f32,
    speed: f32,
    brightness: f32,
}

impl SwarmSettings {
    pub fn read(params: Params) -> Self {
        let share = |name: &str, usual: f32| params.number_or(name, 0.0..=1.0, usual);
        Self {
            level: params.group("envelope").envelope(AdsrParams {
                attack: 0.05,
                decay: 0.2,
                sustain: 0.8,
                release: 0.3,
            }),
            spread: share("spread", 0.35),
            speed: share("speed", 0.5),
            brightness: share("brightness", 0.6),
        }
    }
}

/// One saw.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bee {
    phase: f32,
    hz: Line,
    place: Wander,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swarm {
    settings: SwarmSettings,
    hz: f32,
    chance: u32,
    bees: [Bee; VOICES],
    passes: Line,
    heard: Frame,
    level: AdsrState,
    gain: Line,
    pub age: u32,
    pub gate: u32,
}

impl Swarm {
    pub fn start(settings: SwarmSettings, note: Note) -> Self {
        let mut chance = prng_next(note.seed).1;
        let bees = STARTS.map(|phase| {
            let (from, seed) = white_noise(chance);
            let (place, seed) = Wander::start(from, seed);
            chance = seed;
            Bee {
                phase,
                hz: Line::at(0.0),
                place,
            }
        });
        Self {
            settings,
            hz: note.frequency.unwrap_or(220.0),
            chance,
            bees,
            passes: Line::at(0.0),
            heard: [0.0; 2],
            level: AdsrState::IDLE,
            gain: Line::at(0.0),
            age: 0,
            gate: note.gate,
        }
    }

    fn look_ahead(&mut self, sample_rate: f32, motion: Motion) {
        let settings = self.settings;
        let dt = approximate(EVERY) / sample_rate;
        let (gain, level) = adsr_curve_step(self.level, &settings.level, CURVED, self.gate > 0, dt);
        self.level = level;
        self.gain = self.gain.towards(gain);

        let spread = (settings.spread * motion.detune).clamp(0.0, 1.0);
        let step = FEWEST * MORE.powf(settings.speed) * dt;
        let is_new = self.age == 0;
        for bee in &mut self.bees {
            let apart = (WIDEST * spread * spread * bee.place.now()).exp2();
            let hz = moved(self.hz * motion.pitch, apart);
            let before = if is_new { Line::at(hz) } else { bee.hz };
            bee.hz = before.towards(hz);
            (bee.place, self.chance) = bee.place.next(step, self.chance);
        }

        let open = (DARKEST + BRIGHTER * settings.brightness).exp2() * motion.filter;
        let highest = moved(self.hz * motion.pitch, open);
        let passes = 1.0 - (-TAU * highest / sample_rate).exp();
        let before = if is_new {
            Line::at(passes)
        } else {
            self.passes
        };
        self.passes = before.towards(passes);
    }

    /// The next frame, or nothing when the note is over.
    #[inline]
    pub fn step(&mut self, sample_rate: f32, motion: Motion) -> Option<Frame> {
        if self.age.is_multiple_of(EVERY) {
            if self.age > 0 && has_ended(&self.level) {
                return None;
            }
            self.look_ahead(sample_rate, motion);
        }
        let mut sides = [0.0; 2];
        for (bee, (left, right)) in self.bees.iter_mut().zip(LEFT.iter().zip(LEFT.iter().rev())) {
            let (saw, phase) = saw_step(bee.phase, bee.hz.now(), sample_rate);
            bee.phase = phase;
            bee.hz = bee.hz.next();
            sides = [sides[0] + saw * left, sides[1] + saw * right];
        }
        let passes = self.passes.now();
        for (heard, side) in self.heard.iter_mut().zip(sides) {
            *heard += passes * (side - *heard);
        }
        let gain = LEVEL * self.gain.now();
        self.passes = self.passes.next();
        self.gain = self.gain.next();
        self.age = self.age.saturating_add(1);
        self.gate = self.gate.saturating_sub(1);
        Some(self.heard.map(|x| x * gain))
    }
}
