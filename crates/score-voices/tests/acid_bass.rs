//! The acid bass through its diodes, played by hand, next to its usual filter.

#![allow(clippy::unwrap_used, reason = "a failure here is a failed test")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small known numbers"
)]

use score_voices::{Frame, Instrument, Key, Knobs, LiveNote, Setting};

const RATE: f32 = 48_000.0;

fn bass(filter: &str, settings: &[(&str, f32)]) -> Instrument {
    let all: Vec<(&str, Setting)> = settings
        .iter()
        .map(|(name, value)| (*name, (*value).into()))
        .chain([("filterType", filter.into())])
        .collect();
    Instrument::named("bass-303", &all).unwrap()
}

/// `seconds` of a note that is let go halfway.
fn hear(instrument: &Instrument, hz: f32, knobs: Knobs, rate: f32, seconds: f32) -> Vec<Frame> {
    let key = Key {
        hz: Some(hz),
        velocity: 1.0,
        seed: 1,
    };
    let mut note = LiveNote::start(instrument, key, knobs, rate);
    let frames = (seconds * rate) as usize;
    (0..frames)
        .map(|n| {
            if n == frames / 2 {
                note.release();
            }
            note.step()
        })
        .collect()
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

/// How much changes from sample to sample, next to how loud it is.
fn highs(sound: &[Frame]) -> f32 {
    let edges: Vec<Frame> = sound
        .windows(2)
        .map(|two| match two {
            [a, b] => [b[0] - a[0], b[1] - a[1]],
            _ => [0.0; 2],
        })
        .collect();
    loudness(&edges) / loudness(sound)
}

/// A high resonance is pressed, so there they are softer.
#[test]
fn the_diodes_are_about_as_loud_as_the_usual_filter() {
    for hz in [41.2, 110.0, 220.0] {
        for (resonance, softest) in [(0.0, -3.0), (12.0, -3.0), (24.0, -6.0)] {
            let of = |filter: &str| {
                let bass = bass(filter, &[("resonance", resonance)]);
                loudness(&hear(&bass, hz, Knobs::default(), RATE, 0.4))
            };
            let apart = 20.0 * (of("diode") / of("lowpass")).log10();
            assert!(
                (softest..3.0).contains(&apart),
                "{hz} Hz, {resonance}: {apart} dB"
            );
        }
    }
}

#[test]
fn the_filter_knob_and_the_cutoff_open_the_diodes() {
    let of = |cutoff: f32, filter: f32| {
        let bass = bass("diode", &[("cutoff", cutoff)]);
        let knobs = Knobs {
            filter,
            ..Knobs::default()
        };
        highs(&hear(&bass, 55.0, knobs, RATE, 0.4))
    };
    let [closed, usual, open] = [-2.0, 0.0, 2.0].map(|knob| of(400.0, knob));
    assert!(
        1.3 * closed < usual && 1.3 * usual < open,
        "{closed} {usual} {open}"
    );
    assert!(1.3 * of(200.0, 0.0) < of(800.0, 0.0));
}

#[test]
fn the_diodes_never_get_too_loud_and_always_end() {
    for resonance in [0.0, 12.0, 30.0] {
        for cutoff in [1.0, 400.0, 20_000.0] {
            let bass = bass("diode", &[("resonance", resonance), ("cutoff", cutoff)]);
            for rate in [1_000.0, 44_100.0, 192_000.0] {
                for hz in [1.0, 55.0, 880.0, 20_000.0] {
                    let sound = hear(&bass, hz, Knobs::default(), rate, 2.0);
                    let name = format!("{resonance} dB, {cutoff} Hz, {hz} Hz at {rate}");
                    assert!(sound.iter().flatten().all(|x| x.is_finite()), "{name}");
                    assert!(peak(&sound) < 4.0, "{name}: {}", peak(&sound));
                    let end = sound.len() - sound.len() / 20;
                    assert!(peak(&sound[end..]) < 1e-3, "{name} goes on");
                }
            }
        }
    }
}
