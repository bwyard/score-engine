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

/// How different two moments of a swarm are, each compared at the pitch and around it.
#[test]
fn speed_is_how_soon_they_go_somewhere_else() {
    let change = |speed: f32| {
        let swarm = set(&[("speed", speed), ("spread", 0.5), ("brightness", 0.0)]);
        let sound = hear(&mut press(&swarm, 440.0, 3, RATE), 480_000);
        let (pieces, _) = sound[48_000..].as_chunks::<4_800>();
        // The mean pitch of a piece, from how steep it is.
        let heights: Vec<f32> = pieces
            .iter()
            .map(|piece| {
                let edges: Vec<Frame> = piece
                    .iter()
                    .zip(piece.iter().skip(1))
                    .map(|(a, b)| [b[0] - a[0], b[1] - a[1]])
                    .collect();
                (loudness(&edges) / loudness(piece)).log2()
            })
            .collect();
        let steps = heights
            .iter()
            .zip(heights.iter().skip(1))
            .map(|(a, b)| (a - b).abs());
        steps.sum::<f32>() / heights.len() as f32
    };
    let [slow, fast] = [0.0, 0.6].map(change);
    assert!(fast > 1.2 * slow, "{slow} {fast}");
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
