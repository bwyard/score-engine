//! A swarm, played by hand: how far its saws go and how fast, and what comes out whatever the settings.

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
const NAME: &str = "swarm";
const SETTINGS: [&str; 3] = ["spread", "speed", "brightness"];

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

/// The part of the sound that is right at the pitch, piece by piece, because the saws are never in step.
fn in_tune(settings: &[(&str, f32)]) -> f32 {
    let sound = hear(&mut press(&set(settings), 440.0, 1, RATE), 480_000);
    let (pieces, _) = sound.as_chunks::<4_800>();
    let power: f32 = pieces.iter().map(|piece| at(piece, 440.0).powi(2)).sum();
    (power / pieces.len() as f32).sqrt() / loudness(&sound)
}

#[test]
fn spread_is_how_far_the_saws_are_from_the_pitch() {
    let [none, some, far] = [0.0, 0.5, 1.0].map(|spread| in_tune(&[("spread", spread)]));
    assert!(none > 1.5 * some && some > 1.3 * far, "{none} {some} {far}");
}

#[test]
fn without_spread_every_saw_is_on_the_pitch() {
    let still = set(&[("spread", 0.0), ("envelope.sustain", 1.0)]);
    let sound = hear(&mut press(&still, 480.0, 1, RATE), 48_000);
    // Waves of 100 samples, all alike.
    let (now, later) = (&sound[24_000..36_000], &sound[24_100..36_100]);
    let apart = now
        .iter()
        .zip(later)
        .fold(0.0_f32, |most, (a, b)| most.max((a[0] - b[0]).abs()));
    assert!(apart < 0.02 * peak(now), "{apart}");
}

/// Where the saws are half a second later, next to where they were: 1 if nothing has moved.
#[test]
fn speed_is_how_soon_they_go_somewhere_else() {
    let alike = |speed: f32, seed: u32| {
        let swarm = set(&[("speed", speed), ("spread", 0.6), ("brightness", 0.0)]);
        let sound = hear(&mut press(&swarm, 440.0, seed, RATE), 480_000);
        let (pieces, _) = sound[48_000..].as_chunks::<4_800>();
        // How much there is at every quarter tone, up to half an octave to either side.
        let places: Vec<Vec<f32>> = pieces
            .iter()
            .map(|piece| {
                (-12..=12_i8)
                    .map(|step| at(piece, 440.0 * (f32::from(step) / 24.0).exp2()))
                    .collect()
            })
            .collect();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let pairs = places.iter().zip(places.iter().skip(5));
        let sum: f32 = pairs
            .map(|(a, b)| dot(a, b) / (dot(a, a) * dot(b, b)).sqrt())
            .sum();
        sum / (places.len() - 5) as f32
    };
    let mean = |speed: f32| (1..=6).map(|seed| alike(speed, seed)).sum::<f32>() / 6.0;
    // Faster than this they go to several places within a piece, which this cannot tell apart.
    let [slow, faster, usual] = [0.0, 0.25, 0.5].map(mean);
    assert!(
        slow > faster + 0.04 && faster > usual + 0.04,
        "{slow} {faster} {usual}"
    );
}

#[test]
fn brightness_brings_out_the_highs() {
    let highs = |brightness: f32| {
        let swarm = set(&[("brightness", brightness), ("spread", 0.0)]);
        let sound = hear(&mut press(&swarm, 440.0, 1, RATE), 48_000);
        at(&sound, 4_400.0) / at(&sound, 440.0)
    };
    let [dull, usual, sharp] = [0.0, 0.5, 1.0].map(highs);
    assert!(
        1.5 * dull < usual && usual < sharp,
        "{dull} {usual} {sharp}"
    );
}

#[test]
fn a_seed_always_gives_the_same_swarm_and_another_seed_another() {
    let sound = |seed: u32| hear(&mut press(&set(&[]), 220.0, seed, RATE), 48_000);
    let one = sound(3);
    assert!(sound(3).iter().eq(&one));
    let apart: Vec<Frame> = one
        .iter()
        .zip(&sound(4))
        .map(|(a, b)| [a[0] - b[0], a[1] - b[1]])
        .collect();
    assert!(loudness(&apart) > 0.8 * loudness(&one));
}

/// A knob that is turned gives the sound that the setting or the key gives.
#[test]
fn every_knob_does_what_its_setting_does() {
    let of = |settings: &[(&str, f32)], hz: f32, knobs: Knobs| {
        let key = Key {
            hz: Some(hz),
            velocity: 1.0,
            seed: 5,
        };
        hear(
            &mut LiveNote::start(&set(settings), key, knobs, RATE),
            24_000,
        )
    };
    let still = Knobs::default();
    let pitch = Knobs {
        pitch: 12.0,
        ..still
    };
    let detune = Knobs {
        detune: 2.0,
        ..still
    };
    let filter = Knobs {
        filter: 3.0,
        ..still
    };
    for (name, turned, wanted) in [
        ("pitch", of(&[], 220.0, pitch), of(&[], 440.0, still)),
        (
            "detune",
            of(&[("spread", 0.3)], 220.0, detune),
            of(&[("spread", 0.6)], 220.0, still),
        ),
        (
            "filter",
            of(&[("brightness", 0.2)], 220.0, filter),
            of(&[("brightness", 0.7)], 220.0, still),
        ),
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

#[test]
fn no_note_is_louder_than_another_by_chance() {
    for (spread, most) in [(0.0, 0.1), (0.35, 4.0)] {
        for hz in [55.0, 440.0] {
            let swarm = set(&[("spread", spread)]);
            let levels: Vec<f32> = (0..100_u32)
                .map(|n| {
                    let seed = n.wrapping_mul(2_654_435_761);
                    let sound = hear(&mut press(&swarm, hz, seed, RATE), 24_000);
                    20.0 * loudness(&sound).log10()
                })
                .collect();
            let mean = levels.iter().sum::<f32>() / 100.0;
            let far = levels
                .iter()
                .fold(0.0_f32, |far, x| far.max((x - mean).abs()));
            assert!(far < most, "spread {spread}, {hz} Hz: {far} dB");
        }
    }
}

#[test]
fn it_is_heard_on_both_sides_and_as_loud_on_each() {
    let sound = hear(&mut press(&set(&[]), 220.0, 1, RATE), 480_000);
    let side = |side: fn(&Frame) -> f32| {
        let one: Vec<Frame> = sound.iter().map(|frame| [side(frame); 2]).collect();
        loudness(&one)
    };
    let ratio = side(|frame| frame[0]) / side(|frame| frame[1]);
    assert!((0.8..1.25).contains(&ratio), "{ratio}");
}
