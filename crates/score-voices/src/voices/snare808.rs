use super::strike::{RINGS, Strike};
use super::{most, tuned, white_noise};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use prime_osc::{lfo_sine, osc_step};
use prime_signal::{SvfState, svf_step};

/// The pitch it is tuned to.
pub const PITCH: f32 = 172.0;
/// The two tones of the skin, their levels, and how much of its length each takes. Measured from recordings of the
/// machine, as all numbers here.
const TONES: [(f32, f32, f32); 2] = [(PITCH, 0.6, 0.87), (339.0, 1.0, 0.27)];
/// What is left of a tone when the knob is all the way over to the other.
const LEFT: [f32; 2] = [0.18, 0.2];
/// Bend of the knob between the tones.
const BENT: f32 = 1.7;
/// Centre, resonance and level of the rattle.
const HISS: (f32, f32, f32) = (3_400.0, 0.75, 2.3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snare808Settings {
    length: f32,
    /// Level of each tone.
    tones: [f32; TONES.len()],
    rattle: f32,
}

impl Snare808Settings {
    pub fn read(params: Params) -> Self {
        let brightness = params.number_or("brightness", 0.0..=1.0, 0.5);
        let [low, high] = TONES;
        let [low_left, high_left] = LEFT;
        let turned = |left: f32, way: f32| left + (1.0 - left) * way.powf(BENT);
        Self {
            length: params.seconds_or("decay", 0.23),
            tones: [
                low.1 * turned(low_left, 1.0 - brightness),
                high.1 * turned(high_left, brightness),
            ],
            rattle: HISS.2 * snapped(params.number_or("snappy", 0.0..=1.0, 0.5)),
        }
    }
}

/// How far the knob opens the rattle. The first fifth of the way lets almost nothing through, as in the machine.
fn snapped(knob: f32) -> f32 {
    (0.15 * knob).max((knob - 0.2) / 0.8)
}

/// Two tones that ring and fade, each at its own pace, and the rattle of the wires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snare808 {
    settings: Snare808Settings,
    age: u32,
    phases: [f32; TONES.len()],
    filter: SvfState,
    noise: u32,
}

impl Snare808 {
    pub fn start(settings: Snare808Settings, seed: u32) -> Self {
        Self {
            settings,
            age: 0,
            phases: [0.0; TONES.len()],
            filter: SvfState::REST,
            noise: seed,
        }
    }

    #[inline]
    pub fn step(self, sample_rate: f32, motion: Motion) -> (f32, Option<Self>) {
        let settings = &self.settings;
        let age = approximate(self.age) / sample_rate;
        let fade = |share: f32| Strike {
            attack: 0.0,
            hold: 0.0,
            length: share * settings.length,
            bend: RINGS,
        };
        let mut phases = self.phases;
        let skin: f32 = phases
            .iter_mut()
            .zip(TONES)
            .zip(settings.tones)
            .map(|((place, (hz, _, share)), level)| {
                let (sine, phase) = osc_step(*place, tuned(hz, motion), sample_rate, lfo_sine);
                *place = phase;
                sine * level * fade(share).level(age) * most(hz * motion.pitch)
            })
            .sum();
        let (hiss, noise) = white_noise(self.noise);
        let (centre, q, _) = HISS;
        let (out, filter) = svf_step(self.filter, hiss, tuned(centre, motion), q, sample_rate);
        let whole = fade(1.0);
        let sound = skin + settings.rattle * out.band * whole.level(age);
        let next = Self {
            settings: self.settings,
            age: self.age.saturating_add(1),
            phases,
            filter,
            noise,
        };
        (sound, (!whole.is_over(age)).then_some(next))
    }
}
