//! What the effects that follow how loud the sound is have in common.

use crate::{Frame, narrow, within};

/// Quieter than anyone can hear, in decibels.
pub const FLOOR: f32 = -120.0;
/// How many decibels can become one, at most.
pub const HIGHEST_RATIO: f32 = 100.0;
/// The slowest attack or release, in seconds.
const SLOWEST: f32 = 5.0;

/// A level in decibels, where 0 is full.
pub fn decibels(level: f32) -> f32 {
    20.0 * level.max(1e-6).log10()
}

/// How many times as loud some decibels are.
pub fn ratio(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

pub fn loudest([left, right]: Frame) -> f32 {
    left.abs().max(right.abs())
}

/// How fast something follows the sound: parts of the way that it goes in one sample.
#[derive(Clone, Copy, Debug)]
pub struct Follow {
    attack: f32,
    release: f32,
}

impl Follow {
    /// 63% of the way after these seconds, up and down.
    pub fn of(attack: f32, release: f32, sample_rate: f32) -> Self {
        let pace = |seconds| pace(within(seconds, 0.0, SLOWEST), sample_rate);
        Self {
            attack: pace(attack),
            release: pace(release),
        }
    }

    /// One sample closer.
    pub fn toward(self, now: f32, wanted: f32) -> f32 {
        let pace = if wanted > now {
            self.attack
        } else {
            self.release
        };
        now + (wanted - now) * pace
    }
}

/// Part of the way to go in one sample, to be 63% there after some seconds.
pub fn pace(seconds: f32, sample_rate: f32) -> f32 {
    if seconds <= 0.0 {
        1.0
    } else {
        narrow(-(-1.0 / (f64::from(seconds) * f64::from(sample_rate))).exp_m1())
    }
}
