//! A folded wave, played by hand: its folds, its lean and its sweep, and what comes out whatever the settings.

#![allow(clippy::unwrap_used, reason = "a failure here is a failed test")]
#![allow(clippy::indexing_slicing, reason = "the lengths are known")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small known numbers"
)]

use score_voices::{Frame, Instrument, Key, Knobs, LiveNote, Setting};
use std::f32::consts::TAU;

const RATE: f32 = 48_000.0;
const NAME: &str = "folded";
const SETTINGS: [&str; 3] = ["fold", "lean", "sweep"];

fn set(settings: &[(&str, f32)]) -> Instrument {
    let all: Vec<(&str, Setting)> = settings
        .iter()
        .map(|(name, value)| (*name, (*value).into()))
        .collect();
    Instrument::named(NAME, &all).unwrap()
}

/// As it is, and all settings at each of their ends.
fn ways() -> Vec<(String, Instrument)> {
    let ends = (0..8_u8).map(|ends| -> Vec<(&str, f32)> {
        (0..)
            .zip(SETTINGS)
            .map(|(place, name)| (name, f32::from(ends >> place & 1)))
            .collect()
    });
    std::iter::once(Vec::new())
        .chain(ends)
        .map(|settings| (format!("{settings:?}"), set(&settings)))
        .collect()
}

fn press(instrument: &Instrument, hz: f32, seed: u32, rate: f32) -> LiveNote {
    let key = Key {
        hz: Some(hz),
        velocity: 1.0,
        seed,
    };
    LiveNote::start(instrument, key, Knobs::default(), rate)
}

fn hear(note: &mut LiveNote, count: usize) -> Vec<Frame> {
    (0..count).map(|_| note.step()).collect()
}

fn loudness(sound: &[Frame]) -> f32 {
    let power: f64 = sound.iter().flatten().map(|x| f64::from(x * x)).sum();
    (power / (2 * sound.len()) as f64).sqrt() as f32
}

fn peak(sound: &[Frame]) -> f32 {
    sound
        .iter()
        .flatten()
        .fold(0.0, |most, x| most.max(x.abs()))
}

/// A knob that is turned gives the sound that the setting or the key gives.
#[test]
fn every_knob_does_what_its_setting_does() {
    let of = |fold: f32, hz: f32, knobs: Knobs| {
        let key = Key {
            hz: Some(hz),
            velocity: 1.0,
            seed: 5,
        };
        let folded = set(&[("fold", fold)]);
        hear(&mut LiveNote::start(&folded, key, knobs, RATE), 24_000)
    };
    let still = Knobs::default();
    let pitch = Knobs {
        pitch: 12.0,
        ..still
    };
    let index = Knobs {
        index: 4.0,
        ..still
    };
    for (name, turned, wanted) in [
        ("pitch", of(0.5, 110.0, pitch), of(0.5, 220.0, still)),
        // The folds grow with the square of the setting.
        ("index", of(0.3, 110.0, index), of(0.6, 110.0, still)),
    ] {
        let apart: Vec<Frame> = turned
            .iter()
            .zip(&wanted)
            .map(|(a, b)| [a[0] - b[0], a[1] - b[1]])
            .collect();
        let far = loudness(&apart) / loudness(&wanted);
        assert!(far < 0.02, "{name}: {far}");
    }
}

/// The level at one pitch on the left. Over a second, or a part of one that whole waves fit in.
fn at(sound: &[Frame], hz: f32) -> f32 {
    let step = f64::from(hz) / f64::from(RATE);
    let [sine, cosine] = (0_u32..)
        .zip(sound)
        .fold([0.0_f32; 2], |[s, c], (n, [left, _])| {
            let turn = (step * f64::from(n)).fract() as f32;
            let (sine, cosine) = (TAU * turn).sin_cos();
            [s + left * sine, c + left * cosine]
        });
    2.0 * sine.hypot(cosine) / sound.len() as f32
}

#[test]
fn it_never_gets_too_loud_and_always_ends() {
    for (name, instrument) in ways() {
        for rate in [1_000.0, 44_100.0, 192_000.0] {
            for hz in [1.0, 27.5, 440.0, 4_186.0, 20_000.0] {
                let mut note = press(&instrument, hz, 9, rate);
                let held = hear(&mut note, rate as usize);
                assert!(held.iter().flatten().all(|x| x.is_finite()));
                assert!(peak(&held) < 1.0, "{name} {hz} at {rate}: {}", peak(&held));
                note.release();
                let after = hear(&mut note, (0.5 * rate) as usize);
                assert!(note.is_over(), "{name}");
                assert!(peak(&after) < 1.0);
            }
        }
    }
}

/// A second of it, half a second after it began.
fn held(settings: &[(&str, f32)], hz: f32) -> Vec<Frame> {
    let steady = [&[("envelope.sustain", 1.0)], settings].concat();
    let mut note = press(&set(&steady), hz, 1, RATE);
    hear(&mut note, 24_000);
    hear(&mut note, 48_000)
}

/// The level of each overtone next to the loudest.
fn overtones(sound: &[Frame], hz: f32, count: u8) -> Vec<f32> {
    let levels: Vec<f32> = (1..=count).map(|n| at(sound, hz * f32::from(n))).collect();
    let most = levels.iter().copied().fold(0.0, f32::max);
    levels.iter().map(|level| level / most).collect()
}

#[test]
fn fold_goes_from_nearly_a_sine_to_many_overtones() {
    let count = |fold: f32| {
        let sound = held(&[("fold", fold), ("lean", 0.3)], 220.0);
        overtones(&sound, 220.0, 30)
            .iter()
            .filter(|level| **level > 0.1)
            .count()
    };
    let [none, some, all] = [0.0, 0.5, 1.0].map(count);
    assert!(
        none <= 2 && (4..10).contains(&some) && all > 13,
        "{none} {some} {all}"
    );
}

#[test]
fn lean_brings_in_the_even_overtones() {
    let even = |lean: f32| {
        let sound = held(&[("fold", 0.5), ("lean", lean)], 220.0);
        let levels = overtones(&sound, 220.0, 10);
        levels
            .iter()
            .skip(1)
            .step_by(2)
            .copied()
            .fold(0.0, f32::max)
    };
    let [none, some, all] = [0.0, 0.3, 1.0].map(even);
    assert!(
        none < 1e-3 && some > 0.1 && all > 2.0 * some,
        "{none} {some} {all}"
    );
}

#[test]
fn sweep_is_how_far_the_folds_follow_the_envelope() {
    let fade = |sweep: f32| {
        let settings = [
            ("sweep", sweep),
            ("envelope.decay", 0.4),
            ("envelope.sustain", 0.2),
        ];
        let mut note = press(&set(&settings), 220.0, 1, RATE);
        let highs = |sound: &[Frame]| overtones(sound, 220.0, 12).iter().skip(4).sum::<f32>();
        let front = hear(&mut note, 2_400);
        hear(&mut note, 24_000);
        highs(&hear(&mut note, 2_400)) / highs(&front)
    };
    let [none, all] = [0.0, 1.0].map(fade);
    assert!(none > 0.6 && all < 0.3 * none, "{none} {all}");
}

/// Overtones that do not fit come back as tones that are in tune with nothing.
#[test]
fn there_are_no_false_tones_however_high_it_is() {
    for hz in [110.0, 1_000.0, 3_000.0, 7_000.0] {
        let sound = held(&[("fold", 1.0), ("lean", 0.5), ("sweep", 0.0)], hz);
        // A tenth of it, which whole waves fit in, and in which rounding does not move the pitch.
        let sound = &sound[..4_800];
        let all: f32 = loudness(sound).powi(2);
        let count = (0.5 * RATE / hz) as u16;
        let own: f32 = (1..=count)
            .map(|n| at(sound, hz * f32::from(n)).powi(2) / 2.0)
            .sum();
        let others = 10.0 * ((all - own).abs() / all).log10();
        assert!(others < -45.0, "{hz}: {others} dB");
    }
}

/// The seventh is at 14,000 Hz, and the ninth would still fit.
#[test]
fn a_high_note_is_folded_as_far_as_its_overtones_fit() {
    let sound = held(&[("fold", 1.0), ("lean", 0.0), ("sweep", 0.0)], 2_000.0);
    let seventh = overtones(&sound[..4_800], 2_000.0, 11)[6];
    assert!(seventh > 0.3, "{seventh}");
}

#[test]
fn it_is_about_as_loud_however_far_it_is_folded() {
    let level = |fold: f32, lean: f32| {
        20.0 * loudness(&held(&[("fold", fold), ("lean", lean)], 220.0)).log10()
    };
    let usual = level(0.5, 0.2);
    for fold in [0.0, 0.2, 0.35, 0.5, 0.7, 1.0] {
        for lean in [0.0, 0.5, 1.0] {
            let apart = level(fold, lean) - usual;
            assert!(apart.abs() < 3.0, "{fold} {lean}: {apart} dB");
        }
    }
}

#[test]
fn it_stays_around_its_middle() {
    for lean in [0.0, 0.5, 1.0] {
        let sound = held(&[("lean", lean)], 220.0);
        let mean = sound.iter().map(|frame| frame[0]).sum::<f32>() / 48_000.0;
        assert!(mean.abs() < 1e-3, "{lean}: {mean}");
    }
}
