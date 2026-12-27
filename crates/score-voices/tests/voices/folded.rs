//! A folded wave, played by hand: its folds, its lean and its sweep, and what comes out whatever the settings.

use crate::common::{self, RATE, Settings, apart, at, hear, loudness, press};
use score_voices::{Frame, Instrument, Key, Knobs, LiveNote};

fn set(settings: Settings) -> Instrument {
    common::set("folded", settings)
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
        let far = loudness(&apart(&turned, &wanted)) / loudness(&wanted);
        assert!(far < 0.02, "{name}: {far}");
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
