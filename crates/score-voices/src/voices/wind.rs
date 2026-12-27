//! Wind: noise through a narrow band, another one left and right. Gusts make it louder and higher, as wind that whistles
//! past an edge.

use super::line::{EVERY, Line};
use super::strike::CURVED;
use super::synth::{Filter, Keep};
use super::{Note, has_ended, moved, white_noise};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use crate::sound::Frame;
use prime_osc::{AdsrParams, AdsrState, adsr_curve_step, lfo_cosine};
use prime_random::prng_next;
use prime_signal::SvfState;
use std::f32::consts::TAU;

/// Gusts in a second with `speed` at 0, and how many times more there are at 1.
const FEWEST: f32 = 0.1;
const MORE: f32 = 40.0;
/// Within each gust there are smaller ones: how many, and how strong they are.
const FLUTTERS: f32 = 3.1;
const FLUTTER: f32 = 0.4;
/// Octaves above and below the note, and doublings of the level from the weakest gust to the strongest, with `gusts` at 1.
const HIGHER: f32 = 1.0;
const LOUDER: f32 = 5.0;
/// The strength at which a gust is as loud as steady wind. Above the middle, so that gusts are about as loud on the
/// whole and the strongest are not too loud.
const STEADY: f32 = 0.4;
/// How narrow the band is with `whistle` at 0, and how many times narrower at 1.
const WIDEST: f32 = 0.7;
const NARROWER: f32 = 100.0;
/// Octaves above the pitch up to which the highs are heard with `brightness` at 0, and how many more at 1.
const DARKEST: f32 = 0.5;
const BRIGHTER: f32 = 6.0;
/// Level of the hiss with `brightness` at 1, next to a band at 1.
const HISS: f32 = 0.6;
/// The power of noise between -1 and 1.
const NOISE: f32 = 1.0 / 3.0;
/// Makes the noise on the right another one.
const RIGHT: u32 = 0x9E37_79B9;
/// So that it is about as loud as the other instruments.
const LEVEL: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindSettings {
    pub level: AdsrParams,
    gusts: f32,
    speed: f32,
    whistle: f32,
    brightness: f32,
}

impl WindSettings {
    pub fn read(params: Params) -> Self {
        let share = |name: &str, usual: f32| params.number_or(name, 0.0..=1.0, usual);
        Self {
            level: params.group("envelope").envelope(AdsrParams {
                attack: 0.3,
                decay: 0.2,
                sustain: 1.0,
                release: 0.8,
            }),
            gusts: share("gusts", 0.5),
            speed: share("speed", 0.25),
            whistle: share("whistle", 0.5),
            brightness: share("brightness", 0.5),
        }
    }

    fn band(&self) -> Filter {
        Filter {
            keep: Keep::Band,
            q: WIDEST * NARROWER.powf(self.whistle),
            ..Filter::PLAIN
        }
    }
}

/// A strength from -1 to 1 that goes from one chance value to the next without a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wander {
    from: f32,
    to: f32,
    way: f32,
}

impl Wander {
    fn start(chance: u32) -> (Self, u32) {
        let (to, chance) = white_noise(chance);
        let start = Self {
            from: 0.0,
            to,
            way: 0.0,
        };
        (start, chance)
    }

    fn now(self) -> f32 {
        let done = 0.5 - 0.5 * lfo_cosine(self.way / 2.0);
        self.from + (self.to - self.from) * done
    }

    fn next(self, step: f32, chance: u32) -> (Self, u32) {
        let way = self.way + step;
        if way < 1.0 {
            return (Self { way, ..self }, chance);
        }
        let (to, chance) = white_noise(chance);
        let next = Self {
            from: self.to,
            to,
            way: way.fract(),
        };
        (next, chance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    settings: WindSettings,
    band: Filter,
    hz: f32,
    /// Chance of the gusts, and noise left and right.
    chance: u32,
    seeds: [u32; 2],
    gust: Wander,
    flutter: Wander,
    filters: [SvfState; 2],
    /// How far the band is open, and what makes up for how little noise it lets through.
    opening: Line,
    whistle: Line,
    /// The hiss next to it, and how much of both gets past the last filter.
    hiss: Line,
    passes: Line,
    heard: Frame,
    level: AdsrState,
    gain: Line,
    pub age: u32,
    pub gate: u32,
}

impl Wind {
    pub fn start(settings: WindSettings, note: Note) -> Self {
        let (gust, chance) = Wander::start(prng_next(note.seed).1);
        let (flutter, chance) = Wander::start(chance);
        let still = Line::at(0.0);
        Self {
            settings,
            band: settings.band(),
            hz: note.frequency.unwrap_or(440.0),
            chance,
            seeds: [note.seed, note.seed ^ RIGHT],
            gust,
            flutter,
            filters: [SvfState::REST; 2],
            opening: still,
            whistle: still,
            hiss: still,
            passes: still,
            heard: [0.0; 2],
            level: AdsrState::IDLE,
            gain: still,
            age: 0,
            gate: note.gate,
        }
    }

    fn look_ahead(&mut self, sample_rate: f32, motion: Motion) {
        let settings = self.settings;
        let dt = approximate(EVERY) / sample_rate;
        let (level, state) =
            adsr_curve_step(self.level, &settings.level, CURVED, self.gate > 0, dt);
        self.level = state;

        let strength = (self.gust.now() + FLUTTER * self.flutter.now()) / (1.0 + FLUTTER);
        let gusts = (settings.gusts * motion.drive).clamp(0.0, 1.0);
        let step = FEWEST * MORE.powf(settings.speed) * dt;
        (self.gust, self.chance) = self.gust.next(step, self.chance);
        (self.flutter, self.chance) = self.flutter.next(FLUTTERS * step, self.chance);

        let hz = moved(self.hz * motion.pitch, (HIGHER * gusts * strength).exp2());
        let opening = Filter::opening(hz, sample_rate);
        let damping = 1.0 / self.band.q;
        // The power that the band lets through, worked out from its formula.
        let through = NOISE * opening * damping / (1.0 + opening * (opening + damping));
        let open = (DARKEST + BRIGHTER * settings.brightness).exp2() * motion.filter;
        let passes = 1.0 - (-TAU * moved(hz, open) / sample_rate).exp();
        // As loud at every sample rate, however little of it gets past the last filter.
        let hiss = HISS * settings.brightness * ((2.0 - passes) / (passes * NOISE)).sqrt();
        let gain = level * (LOUDER * gusts * (strength - STEADY) / 2.0).exp2();
        let lines = [
            (&mut self.opening, opening),
            (&mut self.whistle, through.sqrt().recip()),
            (&mut self.hiss, hiss),
            (&mut self.passes, passes),
        ];
        for (line, target) in lines {
            if self.age == 0 {
                *line = Line::at(target);
            }
            *line = line.towards(target);
        }
        self.gain = self.gain.towards(gain);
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
        let [opening, whistle, hiss, passes] =
            [self.opening, self.whistle, self.hiss, self.passes].map(Line::now);
        let gain = LEVEL * self.gain.now();
        let sides = self.seeds.iter_mut().zip(&mut self.filters);
        for ((seed, filter), heard) in sides.zip(&mut self.heard) {
            let (noise, next) = white_noise(*seed);
            let (band, state) = self.band.step_open(*filter, noise, opening);
            (*seed, *filter) = (next, state);
            *heard += passes * (whistle * band + hiss * noise - *heard);
        }
        for line in [
            &mut self.opening,
            &mut self.whistle,
            &mut self.hiss,
            &mut self.passes,
            &mut self.gain,
        ] {
            *line = line.next();
        }
        self.age = self.age.saturating_add(1);
        self.gate = self.gate.saturating_sub(1);
        Some(self.heard.map(|x| x * gain))
    }
}
