//! A folded wave: a sine that is pushed so far that it folds back, again and again.
//!
//! The folds are a sine too. So its overtones end soon after the number of folds, and it can be folded just as far as they
//! fit below the highest tone there is.

use super::line::{EVERY, Line};
use super::strike::CURVED;
use super::{Note, has_ended, moved};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use prime_osc::{AdsrParams, AdsrState, adsr_curve_step, lfo_sine};
use prime_signal::high_pass;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

/// How far the sine is pushed, in radians, with `fold` at 0 and how much more at 1. It grows with the square, so that the
/// first folds have room.
const LEAST: f32 = 0.5;
const MORE: f32 = 16.0;
/// Overtones that are still heard above the number of radians, and how much of the sample rate they may fill.
const ABOVE: f32 = 4.0;
const ROOM: f32 = 0.45;
/// Seconds in which the wave finds its middle again. Without that, one that folds more on one side is off it.
const MIDDLE: f32 = 0.02;
/// So that it is about as loud as the other instruments.
const LEVEL: f32 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldedSettings {
    pub level: AdsrParams,
    fold: f32,
    lean: f32,
    sweep: f32,
}

impl FoldedSettings {
    pub fn read(params: Params) -> Self {
        let share = |name: &str, usual: f32| params.number_or(name, 0.0..=1.0, usual);
        Self {
            level: params.group("envelope").envelope(AdsrParams {
                attack: 0.005,
                decay: 0.5,
                sustain: 0.6,
                release: 0.2,
            }),
            fold: share("fold", 0.5),
            lean: share("lean", 0.2),
            sweep: share("sweep", 0.6),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folded {
    settings: FoldedSettings,
    note_hz: f32,
    phase: f32,
    hz: Line,
    /// How far the sine is pushed, and how much louder that makes a soft one.
    push: Line,
    times: Line,
    /// Where the middle of the wave is.
    middle: f32,
    level: AdsrState,
    gain: Line,
    pub age: u32,
    pub gate: u32,
}

impl Folded {
    pub fn start(settings: FoldedSettings, note: Note) -> Self {
        let still = Line::at(0.0);
        Self {
            settings,
            note_hz: note.frequency.unwrap_or(220.0),
            phase: 0.0,
            hz: still,
            push: still,
            times: still,
            middle: (settings.lean * FRAC_PI_4).sin(),
            level: AdsrState::IDLE,
            gain: still,
            age: 0,
            gate: note.gate,
        }
    }

    /// Where the middle of the sine is folded from.
    fn lean(&self) -> f32 {
        self.settings.lean * FRAC_PI_4
    }

    fn look_ahead(&mut self, sample_rate: f32, motion: Motion) {
        let settings = self.settings;
        let dt = approximate(EVERY) / sample_rate;
        let (gain, level) = adsr_curve_step(self.level, &settings.level, CURVED, self.gate > 0, dt);
        self.level = level;
        self.gain = self.gain.towards(gain);

        let hz = moved(self.note_hz, motion.pitch);
        let swept = 1.0 - settings.sweep * (1.0 - gain);
        let folds = MORE * settings.fold * settings.fold * motion.index * swept;
        let most = (ROOM * sample_rate / hz - ABOVE).max(LEAST);
        let push = (LEAST + folds).min(most);
        // From half the way between its top and its bottom to the top. That is 1 as soon as both are folded.
        let height = |push: f32| push.min(FRAC_PI_2).sin();
        let times = 2.0 / (height(push + self.lean()) + height(push - self.lean()));
        for (line, target) in [
            (&mut self.hz, hz),
            (&mut self.push, push),
            (&mut self.times, times),
        ] {
            if self.age == 0 {
                *line = Line::at(target);
            }
            *line = line.towards(target);
        }
    }

    /// The next sample, or nothing when the note is over.
    #[inline]
    pub fn step(&mut self, sample_rate: f32, motion: Motion) -> Option<f32> {
        if self.age.is_multiple_of(EVERY) {
            if self.age > 0 && has_ended(&self.level) {
                return None;
            }
            self.look_ahead(sample_rate, motion);
        }
        let wave = (self.push.now() * lfo_sine(self.phase) + self.lean()).sin();
        let (sound, middle) = high_pass(self.middle, wave, MIDDLE, 1.0 / sample_rate);
        let gain = LEVEL * self.times.now() * self.gain.now();
        self.middle = middle;
        self.phase = (self.phase + self.hz.now() / sample_rate).fract();
        for line in [
            &mut self.hz,
            &mut self.push,
            &mut self.times,
            &mut self.gain,
        ] {
            *line = line.next();
        }
        self.age = self.age.saturating_add(1);
        self.gate = self.gate.saturating_sub(1);
        Some(sound * gain)
    }
}
