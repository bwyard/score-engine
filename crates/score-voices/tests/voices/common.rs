//! Playing a note, and measuring what is heard.

use score_voices::{Frame, Instrument, Key, Knobs, LiveNote, Setting};
use std::f64::consts::TAU;

pub const RATE: f32 = 48_000.0;

pub type Settings<'a> = &'a [(&'a str, f32)];

/// An instrument with some settings that are words, and some that are numbers.
pub fn named(name: &str, words: &[(&str, &str)], settings: Settings) -> Instrument {
    let words = words.iter().map(|(name, word)| (*name, (*word).into()));
    let numbers = settings
        .iter()
        .map(|(name, value)| (*name, (*value).into()));
    let all: Vec<(&str, Setting)> = words.chain(numbers).collect();
    Instrument::named(name, &all).unwrap_or_else(|error| panic!("{name}: {error}"))
}

pub fn set(name: &str, settings: Settings) -> Instrument {
    named(name, &[], settings)
}

/// The pitch of a key of a piano, from 0.
pub fn key(n: u8) -> f32 {
    27.5 * (f32::from(n) / 12.0).exp2()
}

pub fn hit(instrument: &Instrument, hz: f32, velocity: f32, seed: u32, rate: f32) -> LiveNote {
    let key = Key {
        hz: Some(hz),
        velocity,
        seed,
    };
    LiveNote::start(instrument, key, Knobs::default(), rate)
}

/// As hard as usual.
pub fn press(instrument: &Instrument, hz: f32, seed: u32, rate: f32) -> LiveNote {
    hit(instrument, hz, 1.0, seed, rate)
}

pub fn hear(note: &mut LiveNote, count: usize) -> Vec<Frame> {
    (0..count).map(|_| note.step()).collect()
}

pub fn left(sound: &[Frame]) -> Vec<f32> {
    sound.iter().map(|frame| frame[0]).collect()
}

/// One side of a sound, or both.
pub trait Samples {
    fn samples(&self) -> &[f32];
}

impl Samples for [f32] {
    fn samples(&self) -> &[f32] {
        self
    }
}

impl Samples for [Frame] {
    fn samples(&self) -> &[f32] {
        self.as_flattened()
    }
}

impl<T, const N: usize> Samples for [T; N]
where
    [T]: Samples,
{
    fn samples(&self) -> &[f32] {
        self.as_slice().samples()
    }
}

impl<T> Samples for Vec<T>
where
    [T]: Samples,
{
    fn samples(&self) -> &[f32] {
        self.as_slice().samples()
    }
}

pub fn peak<S: Samples + ?Sized>(sound: &S) -> f32 {
    sound
        .samples()
        .iter()
        .fold(0.0, |most, x| most.max(x.abs()))
}

pub fn loudness<S: Samples + ?Sized>(sound: &S) -> f32 {
    let samples = sound.samples();
    let power: f64 = samples.iter().map(|x| f64::from(x * x)).sum();
    (power / samples.len() as f64).sqrt() as f32
}

pub fn decibels(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

/// What is left of one sound without the other.
pub fn apart(a: &[Frame], b: &[Frame]) -> Vec<Frame> {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| [a[0] - b[0], a[1] - b[1]])
        .collect()
}

/// How much changes from sample to sample, next to how loud it is: 6 dB more for every octave up.
pub fn highs(sound: &[Frame]) -> f32 {
    let (_, later) = sound.split_first().expect("a sound");
    loudness(&apart(later, &sound[..later.len()])) / loudness(sound)
}

/// The level at one pitch on the left. Over a second, or a part of one that whole waves fit in.
pub fn at(sound: &[Frame], hz: f32) -> f32 {
    let step = f64::from(hz) / f64::from(RATE);
    let [sine, cosine] = (0_u32..)
        .zip(sound)
        .fold([0.0; 2], |[s, c], (n, [left, _])| {
            let (sine, cosine) = (TAU * step * f64::from(n)).sin_cos();
            let left = f64::from(*left);
            [s + left * sine, c + left * cosine]
        });
    (2.0 * sine.hypot(cosine) / sound.len() as f64) as f32
}

/// How much each part of a sound counts, from its start at 0 to its end at 1, so that the tones beside one count less.
pub type Window = fn(f64) -> f64;

/// For short sounds, and tones that are far apart.
pub fn hann(place: f64) -> f64 {
    1.0 - (TAU * place).cos()
}

/// What is 4 steps away is 92 dB lower.
pub fn blackman_harris(place: f64) -> f64 {
    let turn = TAU * place;
    let sum = 0.358_75 - 0.488_29 * turn.cos() + 0.141_28 * (2.0 * turn).cos()
        - 0.011_68 * (3.0 * turn).cos();
    sum / 0.358_75
}

/// Height and angle of the wave at `hz`, `from` samples into a sound.
pub fn wave(window: Window, sound: &[f32], from: usize, hz: f64, rate: f32) -> (f64, f64) {
    let count = sound.len() as f64;
    let [sine, cosine] = (from..).zip(sound).fold([0.0, 0.0], |[s, c], (n, x)| {
        let (sine, cosine) = (TAU * hz * n as f64 / f64::from(rate)).sin_cos();
        let x = f64::from(*x) * window((n - from) as f64 / count);
        [s + x * sine, c + x * cosine]
    });
    (2.0 * sine.hypot(cosine) / count, cosine.atan2(sine))
}

/// Cents that a sound is above `hz`, when it is within half a semitone of it.
pub fn cents(window: Window, sound: &[f32], hz: f64, rate: f32) -> f64 {
    // The further apart the two looks are, the finer. A wave within 3% of `hz` turns by less than half in between.
    let apart = ((f64::from(rate) / hz * 12.0) as usize).min(sound.len() / 2);
    let long = sound.len() - apart;
    let angle = |from: usize| wave(window, &sound[from..from + long], from, hz, rate).1;
    let turned = (angle(apart) - angle(0) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
    let off = turned / TAU * f64::from(rate) / apart as f64;
    1_200.0 * (1.0 + off / hz).log2()
}
