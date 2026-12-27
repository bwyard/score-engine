//! A bar that is struck with a mallet: marimba, vibraphone and glockenspiel.
//!
//! A bar swings in a few ways at once, each with a pitch of its own and a pace at which it fades. The sound is their sum,
//! and a function of its age. The pitches, levels and paces are fitted to recordings.

use super::harmonics::HIGHEST;
use super::line::EVERY;
use super::turning::Turning;
use super::{Note, most, moved, white_noise};
use crate::convert::{approximate, narrow};
use crate::motion::Motion;
use crate::params::Params;
use prime_osc::lfo_cosine;
use std::f32::consts::{LN_10, PI};

const TONES: usize = 6;

/// One way in which a bar swings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    /// Times the pitch of the bar.
    ratio: f32,
    /// How loud it is next to the lowest, for a hit at the end of the bar with something hard.
    level: f32,
    /// Decibels it loses in a second, and how many more for every 1,000 Hz, which counts a little more the higher it is.
    steady: f32,
    rising: f32,
}

const fn tone(ratio: f32, level: f32, steady: f32, rising: f32) -> Tone {
    Tone {
        ratio,
        level,
        steady,
        rising,
    }
}

type Bar = [Tone; TONES];

const NONE: Tone = tone(1.0, 0.0, 0.0, 0.0);
/// Wood, hollowed out below so that its second and third tone are two octaves and three octaves and a third up. How fast
/// a tone fades depends on its pitch alone.
static MARIMBA: Bar = [
    tone(1.0, 1.0, 8.0, 132.0),
    tone(4.0, 0.46, 8.0, 132.0),
    tone(10.0, 0.62, 8.0, 132.0),
    tone(18.3, 1.24, 8.0, 132.0),
    tone(29.5, 1.2, 8.0, 132.0),
    NONE,
];
/// Aluminium, hollowed out in the same way.
static VIBRAPHONE: Bar = [
    tone(1.0, 1.0, 3.5, 0.5),
    tone(4.0, 0.18, 5.0, 22.0),
    tone(10.0, 0.98, 0.0, 40.0),
    tone(18.0, 0.68, 0.0, 65.0),
    NONE,
    NONE,
];
/// Steel, and nearly flat.
static GLOCKENSPIEL: Bar = [
    tone(1.0, 1.0, 5.0, 1.5),
    tone(3.12, 0.46, 100.0, 10.0),
    tone(6.2, 1.64, 300.0, 0.0),
    tone(8.03, 0.52, 50.0, 0.0),
    tone(9.7, 2.03, 130.0, 0.0),
    tone(14.0, 0.86, 70.0, 0.0),
];
/// How much more a higher tone counts in `rising`.
const STEEPER: f32 = 1.2;

/// The A below middle C, for which the mallet is given.
const MIDDLE: f32 = 220.0;
/// Hz above which a mallet with `hardness` at 0 is too soft, and how many times higher that is at 1.
const SOFTEST: f32 = 375.0;
const HARDER: f32 = 64.0;
/// How far from the middle the bar is hit with `position` at 1, as a share of its length. At 0.224 it rests on its cord,
/// and its pitch would be gone.
const FURTHEST: f32 = 0.2;
/// How far a hit misses its place at most.
const MISSED: f32 = 0.005;
/// How many times longer it rings with `ring` at 1 than at 0.5, and shorter at 0.
const LONGER: f32 = 8.0;
/// Decibels in a second that it loses at least, so that every note ends.
const SLOWEST: f32 = 1.0;
/// Turns of the tremolo in a second with `speed` at 0, and how many times more at 1.
const FEWEST: f32 = 1.0;
const MORE: f32 = 10.0;
/// Decibels in the natural logarithm of a level.
const DECIBELS: f32 = 20.0 / LN_10;
/// Every note is as loud as the others in its first so many seconds.
const FRONT: f32 = 0.2;
/// So that it is about as loud as the other instruments. And the most that its tones get to together, for one that fades
/// too fast to be made as loud.
const LEVEL: f32 = 0.6;
const MOST: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MalletSettings {
    bar: &'static Bar,
    hardness: f32,
    position: f32,
    /// How many times faster than usual it fades.
    fading: f32,
    tremolo: f32,
    /// Turns of the tremolo in a second.
    speed: f32,
    /// How much brighter a hard hit is.
    touch: f32,
    release: f32,
}

impl MalletSettings {
    pub fn read(params: Params) -> Self {
        let share = |name: &str, usual: f32| params.number_or(name, 0.0..=1.0, usual);
        let kinds = [
            ("marimba", &MARIMBA),
            ("vibraphone", &VIBRAPHONE),
            ("glockenspiel", &GLOCKENSPIEL),
        ];
        Self {
            bar: params.one_of_or("kind", &kinds, &MARIMBA),
            hardness: share("hardness", 0.5),
            position: share("position", 0.3),
            fading: LONGER.powf(1.0 - 2.0 * share("ring", 0.5)),
            tremolo: share("tremolo", 0.0),
            speed: FEWEST * MORE.powf(share("speed", 0.6)),
            touch: share("touch", 0.5),
            // Any faster is a click.
            release: params
                .group("envelope")
                .seconds_or("release", 1.0)
                .max(0.004),
        }
    }

    /// Seconds until a low note has faded by 60 dB.
    pub fn seconds(&self) -> f32 {
        let [lowest, ..] = self.bar;
        60.0 / (DECIBELS * self.pace(lowest, MIDDLE / 2.0))
    }

    /// How fast a tone fades, as the power of e that it loses in a second.
    fn pace(&self, tone: &Tone, hz: f32) -> f32 {
        let lost = tone.steady + tone.rising * (tone.ratio * hz / 1_000.0).powf(STEEPER);
        (lost * self.fading).max(SLOWEST) / DECIBELS
    }
}

/// How far a bar with free ends moves at a place, next to its ends, in its way of swinging number `n`. The place is
/// counted from its middle, in lengths of the bar.
fn swing(n: u8, place: f32) -> f32 {
    // The first is the only one that is not close to an odd number of quarter waves.
    let waves = if n == 1 {
        4.730
    } else {
        (f32::from(n) + 0.5) * PI
    };
    let (here, end) = (waves * place, waves / 2.0);
    let shape = if n.is_multiple_of(2) {
        here.sin() / end.sin() + here.sinh() / end.sinh()
    } else {
        here.cos() / end.cos() + here.cosh() / end.cosh()
    };
    shape.abs() / 2.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ringing {
    ratio: f32,
    /// How loud it is when the mallet leaves it, and how fast it fades.
    struck: f32,
    pace: f32,
    now: f32,
}

/// Samples that are worked out at once.
const TOGETHER: usize = EVERY as usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mallet {
    settings: MalletSettings,
    hz: f32,
    /// How often the bar has swung. It stays exact for as long as a note lasts.
    turns: f64,
    tones: [Ringing; TONES],
    ready: [f32; TOGETHER],
    pub age: u32,
    pub gate: u32,
}

impl Mallet {
    pub fn start(settings: MalletSettings, note: Note) -> Self {
        let hz = note.frequency.unwrap_or(MIDDLE);
        let passes = SOFTEST
            * HARDER.powf(settings.hardness)
            * (hz / MIDDLE).sqrt()
            * note.velocity.powf(2.0 * settings.touch);
        let spot = FURTHEST * settings.position + MISSED * white_noise(note.seed).0;
        let mut tones = [Ringing::default(); TONES];
        let (mut front, mut all) = (0.0, 0.0);
        for ((ringing, tone), n) in tones.iter_mut().zip(settings.bar).zip(1_u8..) {
            let soft = 1.0 + (tone.ratio * hz / passes.max(1.0)).powi(2);
            let heard = most(tone.ratio * hz);
            let struck = heard * tone.level * swing(n, spot) / soft;
            let pace = settings.pace(tone, hz);
            let lost = 2.0 * pace * FRONT;
            front += struck * struck * (1.0 - (-lost).exp()) / lost;
            all += struck;
            *ringing = Ringing {
                ratio: tone.ratio,
                struck,
                pace,
                now: 0.0,
            };
        }
        // Above the highest pitch there is nothing to make louder.
        let times = if all > 0.0 {
            (LEVEL / front.sqrt()).min(MOST / all)
        } else {
            0.0
        };
        for tone in &mut tones {
            tone.struck *= times;
        }
        Self {
            settings,
            hz,
            turns: 0.0,
            tones,
            ready: [0.0; TOGETHER],
            age: 0,
            gate: note.gate,
        }
    }

    /// How loud it is so many samples after it began, next to one that is held and does not fade. First its pitch, which
    /// the tube below the bar makes louder and softer, and then its other tones.
    fn levels(&self, age: u32, sample_rate: f32) -> [f32; 2] {
        let since = approximate(age.saturating_sub(self.gate)) / sample_rate;
        let held = (-60.0 / DECIBELS * since / self.settings.release).exp();
        let turned = (approximate(age) / sample_rate * self.settings.speed).fract();
        let open = 1.0 - self.settings.tremolo * (0.5 - 0.5 * lfo_cosine(turned));
        [held * open, held]
    }

    /// Work out the next [`TOGETHER`] samples. Returns how loud its loudest tone still is.
    fn ring(&mut self, sample_rate: f32, hz: f32) -> f32 {
        self.ready = [0.0; TOGETHER];
        let end = self.age.saturating_add(EVERY);
        let [first, others] = self.levels(end, sample_rate);
        let seconds = approximate(end) / sample_rate;
        let highest = HIGHEST * sample_rate;
        let mut loudest = 0.0_f32;
        for (n, tone) in self.tones.iter_mut().enumerate() {
            // One that is too high to be heard fades out before it comes back as a false lower one.
            let room = (5.0 * (1.0 - tone.ratio * hz / highest)).clamp(0.0, 1.0);
            let left = tone.struck * (-tone.pace * seconds).exp();
            loudest = loudest.max(left * others);
            let next = room * left * if n == 0 { first } else { others };
            let before = if self.age == 0 {
                room * tone.struck
            } else {
                tone.now
            };
            tone.now = next;
            if before.max(next) <= 1e-5 {
                continue;
            }
            let place = narrow((self.turns * f64::from(tone.ratio)).fract());
            let mut wave = Turning::from(place, tone.ratio * hz / sample_rate);
            let change = (next - before) / approximate(EVERY);
            let mut now = before;
            for sample in &mut self.ready {
                *sample += wave.now() * now;
                wave = wave.next();
                now += change;
            }
        }
        self.turns += f64::from(hz / sample_rate) * f64::from(EVERY);
        loudest
    }

    /// The next sample, or nothing when the note is over.
    #[inline]
    pub fn step(&mut self, sample_rate: f32, motion: Motion) -> Option<f32> {
        let place = self.age as usize % TOGETHER;
        if place == 0 && self.ring(sample_rate, moved(self.hz, motion.pitch)) < 1e-4 {
            return None;
        }
        self.age = self.age.saturating_add(1);
        self.ready.get(place).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn above_the_highest_pitch_every_tone_is_silent() {
        let settings = MalletSettings::read(Params::new(&serde_json::Map::new()));
        let note = Note {
            frequency: Some(30_000.0),
            bend: 1.0,
            velocity: 1.0,
            gate: 100,
            seed: 1,
            accent: false,
            slide: false,
            time: 0.0,
        };
        let bar = Mallet::start(settings, note);
        assert!(bar.tones.iter().all(|tone| tone.struck <= 0.0), "{bar:?}");
    }

    /// What the textbooks have for a bar with free ends: where it rests, in lengths from its middle.
    #[test]
    fn a_free_bar_swings_most_at_its_ends_and_rests_where_it_should() {
        for (n, rests) in [
            (1, &[0.2758][..]),
            (2, &[0.0, 0.3679]),
            (3, &[0.1442, 0.4056]),
            (4, &[0.0, 0.2235, 0.4265]),
        ] {
            assert!((swing(n, 0.5) - 1.0).abs() < 1e-3, "{n}: {}", swing(n, 0.5));
            for place in rests {
                assert!(swing(n, *place) < 5e-3, "{n}: {}", swing(n, *place));
            }
        }
        assert!((swing(1, 0.0) - 0.6078).abs() < 1e-3, "{}", swing(1, 0.0));
        assert!((swing(3, 0.0) - 0.7113).abs() < 1e-3, "{}", swing(3, 0.0));
    }
}
