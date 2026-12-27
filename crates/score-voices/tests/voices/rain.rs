//! Rain, played by hand: the drops, and what comes out whatever the settings.

use crate::common::{self, RATE, Settings, at, hear, loudness, peak, press};
use score_voices::{Frame, Instrument};
use std::f32::consts::TAU;

fn set(settings: Settings) -> Instrument {
    common::set("rain", settings)
}

/// How many drops there are: a dull, short click each, so the sound falls silent in between.
fn drops(sound: &[Frame]) -> usize {
    let blocks: Vec<bool> = sound.chunks(240).map(|block| peak(block) > 0.01).collect();
    blocks.windows(2).filter(|two| two[1] && !two[0]).count() + usize::from(blocks[0])
}

#[test]
fn density_goes_from_a_drop_a_second_to_a_downpour() {
    let count = |density: f32| {
        let short = set(&[("density", density), ("ring", 0.0), ("brightness", 0.0)]);
        (0..20)
            .map(|seed| drops(&hear(&mut press(&short, 1_000.0, seed, RATE), 192_000)))
            .sum::<usize>()
    };
    // 80 seconds, and one more drop at the start of each of 20 notes.
    let few = count(0.0);
    assert!((70..=130).contains(&few), "{few}");
    let more = count(0.3);
    assert!((550..=700).contains(&more), "{more}");
}

#[test]
fn the_first_drop_falls_at_once_at_the_pitch_of_the_note() {
    for seed in 0..8 {
        let one = set(&[
            ("density", 0.0),
            ("spread", 1.0),
            ("ring", 0.8),
            ("brightness", 0.2),
        ]);
        let sound = hear(&mut press(&one, 1_000.0, seed, RATE), 2_400);
        assert!(peak(&sound[..240]) > 0.1, "{seed}");
        let own = at(&sound, 1_000.0);
        assert!(
            own > 5.0 * at(&sound, 1_200.0).max(at(&sound, 830.0)),
            "{seed}"
        );
    }
}

#[test]
fn the_drops_fall_at_the_same_time_at_every_sample_rate() {
    let rain = set(&[("density", 0.1), ("brightness", 0.0), ("spread", 0.0)]);
    let levels = |rate: f32| -> Vec<f32> {
        hear(&mut press(&rain, 440.0, 5, rate), (4.0 * rate) as usize)
            .chunks((rate / 50.0) as usize)
            .map(loudness)
            .collect()
    };
    let usual = levels(48_000.0);
    for rate in [8_000.0, 96_000.0, 192_000.0] {
        for (n, (a, b)) in usual.iter().zip(levels(rate)).enumerate() {
            assert!((a - b).abs() < 0.02, "{rate} at {n}: {a} and {b}");
        }
    }
}

#[test]
fn spread_is_how_far_the_drops_are_from_the_pitch() {
    let away = |spread: f32| {
        let rain = set(&[("spread", spread), ("ring", 0.8), ("brightness", 0.5)]);
        let sound = hear(&mut press(&rain, 880.0, 1, RATE), 48_000);
        let around = at(&sound[..48_000], 880.0);
        around / loudness(&sound)
    };
    assert!(away(0.0) > 2.0 * away(0.5), "{} {}", away(0.0), away(0.5));
}

#[test]
fn ring_is_how_long_a_drop_is_heard() {
    let after = |ring: f32| {
        let one = set(&[("density", 0.0), ("ring", ring), ("brightness", 0.0)]);
        // A seed whose second drop is late.
        let sound = hear(&mut press(&one, 880.0, 2, RATE), 9_600);
        loudness(&sound[7_200..]) / loudness(&sound[..2_400])
    };
    let [click, usual, long] = [0.0, 0.5, 1.0].map(after);
    assert!(
        click < 1e-4 && usual < 0.05 && long > 0.5,
        "{click} {usual} {long}"
    );
}

#[test]
fn brightness_brings_out_the_highs() {
    let highs = |brightness: f32| {
        let rain = set(&[("brightness", brightness)]);
        let sound = hear(&mut press(&rain, 440.0, 1, RATE), 48_000);
        // Twice what changes from sample to sample: 12 dB more for every octave up.
        let edges = |sound: &[Frame]| -> Vec<Frame> {
            sound
                .windows(2)
                .map(|two| [two[1][0] - two[0][0]; 2])
                .collect()
        };
        loudness(&edges(&edges(&sound))) / loudness(&sound)
    };
    let [dull, usual, sharp] = [0.0, 0.5, 1.0].map(highs);
    assert!(
        dull * 1.3 < usual && usual * 1.3 < sharp,
        "{dull} {usual} {sharp}"
    );
}

#[test]
fn a_downpour_is_about_as_loud_as_a_few_drops() {
    for ring in [0.0, 0.5, 1.0] {
        let peaks = [0.0, 0.3, 0.6, 1.0].map(|density| {
            let rain = set(&[("density", density), ("ring", ring)]);
            peak(&hear(&mut press(&rain, 880.0, 1, RATE), 96_000))
        });
        let (least, most) = peaks
            .iter()
            .fold((f32::MAX, 0.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(most < 2.0 * least, "{ring}: {peaks:?}");
    }
}

/// In a downpour every drop lands on one that still rings.
#[test]
fn a_drop_on_a_ringing_one_does_not_click() {
    let dense = set(&[("density", 1.0), ("ring", 1.0), ("brightness", 0.0)]);
    for hz in [55.0, 220.0] {
        let sound = hear(&mut press(&dense, hz, 1, RATE), 96_000);
        let jump = sound
            .windows(2)
            .fold(0.0_f32, |most, two| most.max((two[1][0] - two[0][0]).abs()));
        // No faster than a sine two octaves up.
        let sine = TAU * 4.0 * hz / RATE * peak(&sound);
        assert!(jump < sine, "{hz}: {jump} and {sine}");
    }
}
