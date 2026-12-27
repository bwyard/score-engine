//! A swarm, played by hand: how far its saws go and how fast, and what comes out whatever the settings.

use crate::common::{self, RATE, Settings, apart, at, decibels, hear, loudness, peak, press};
use score_voices::{Instrument, Key, Knobs, LiveNote};

fn set(settings: Settings) -> Instrument {
    common::set("swarm", settings)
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
        let far = loudness(&apart(&turned, &wanted)) / loudness(&wanted);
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
                    decibels(loudness(&sound))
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
