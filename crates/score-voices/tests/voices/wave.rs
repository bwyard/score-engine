//! The wave of an instrument, to draw.

use score_voices::{Instrument, Knobs, Setting};
use std::f32::consts::TAU;

const DRUMS: [&str; 28] = [
    "clap808",
    "clap909",
    "claves808",
    "conga",
    "conga808",
    "cowbell808",
    "crash",
    "cymbal808",
    "hihat",
    "hihat808",
    "hihat909",
    "hihatopen808",
    "hihatopen909",
    "kick",
    "kick808",
    "kick909",
    "kickHardcore",
    "kickHardstyle",
    "maracas808",
    "ride",
    "rimshot",
    "rimshot808",
    "shaker",
    "snare",
    "snare808",
    "snare909",
    "tambourine",
    "tom",
];

fn wave(name: &str, settings: &[(&str, Setting)]) -> [f32; 256] {
    let instrument = Instrument::named(name, settings).unwrap();
    instrument.wave(Knobs::default()).unwrap()
}

/// How far it is on average from one value to the next.
fn roughness(wave: &[f32]) -> f32 {
    wave.windows(2).map(|x| (x[1] - x[0]).powi(2)).sum::<f32>()
}

/// Where its lowest tone starts to rise, as a share of the wave, from -0.5 to 0.5.
fn rise(wave: &[f32]) -> f32 {
    let [sine, cosine] = (0_u16..).zip(wave).fold([0.0; 2], |[s, c], (n, x)| {
        let place = TAU * f32::from(n) / 256.0;
        [s + x * place.sin(), c + x * place.cos()]
    });
    -cosine.atan2(sine) / TAU
}

#[test]
fn every_instrument_with_a_pitch_has_one_and_no_drum_does() {
    for name in Instrument::names() {
        let instrument = Instrument::named(name, &[]).unwrap();
        let found = instrument.wave(Knobs::default());
        let is_drum = DRUMS.contains(name) || *name == "tom808";
        assert_eq!(found.is_none(), is_drum, "{name}");
        if let Some(wave) = found {
            let peak = wave.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
            assert!((peak - 1.0).abs() < 1e-6, "{name}: {peak}");
            assert_eq!(instrument.wave(Knobs::default()), found, "{name}");
        }
    }
}

#[test]
fn the_plain_waves_look_as_they_should() {
    let open = [("filter.frequency", 20_000.0.into())];
    let of = |name: &'static str| wave("synth", &[&open[..], &[("wave", name.into())]].concat());
    let sine = of("sine");
    for (n, x) in (0_u16..).zip(sine) {
        let wanted = (TAU * f32::from(n) / 256.0).sin();
        assert!((x - wanted).abs() < 0.05, "{n}: {x}");
    }
    let square = of("square");
    assert!(square[20..108].iter().all(|x| *x > 0.5) && square[148..236].iter().all(|x| *x < -0.5));
    let [sine, square, saw] = [sine, square, of("sawtooth")].map(|wave| roughness(&wave));
    assert!(
        square > 10.0 * sine && saw > 10.0 * sine,
        "{sine} {square} {saw}"
    );
}

#[test]
fn it_begins_where_its_lowest_tone_rises() {
    for name in ["synth", "bass-303", "folded", "bowed", "piano", "mallet"] {
        let place = rise(&wave(name, &[]));
        assert!(place.abs() < 0.02, "{name}: {place}");
    }
}

#[test]
fn a_wave_that_repeats_ends_where_it_begins() {
    for name in ["synth", "folded"] {
        let wave = wave(name, &[]);
        let most = wave
            .windows(2)
            .map(|x| (x[1] - x[0]).abs())
            .fold(0.0, f32::max);
        assert!((wave[0] - wave[255]).abs() <= 1.1 * most, "{name}");
    }
}

#[test]
fn settings_and_knobs_change_it_and_the_pitch_does_not() {
    let [dark, bright] = [300.0, 6_000.0].map(|hz| {
        roughness(&wave(
            "synth",
            &[("wave", "sawtooth".into()), ("filter.frequency", hz.into())],
        ))
    });
    assert!(bright > 2.0 * dark, "{dark} {bright}");

    let folded = Instrument::named("folded", &[]).unwrap();
    let with = |knobs: Knobs| folded.wave(knobs).unwrap();
    let usual = with(Knobs::default());
    assert!(
        roughness(&usual)
            > 2.0
                * roughness(&with(Knobs {
                    index: 0.0,
                    ..Knobs::default()
                }))
    );
    assert_eq!(
        usual,
        with(Knobs {
            pitch: 7.0,
            ..Knobs::default()
        })
    );
}

/// It is over long before the moment that is drawn. While it is drawn it fades, so it only has the shape of one that is held.
#[test]
fn a_short_note_has_one_too() {
    let usual = [("wave", "sine".into())];
    let short = [
        ("envelope.attack", 0.0.into()),
        ("envelope.decay", 0.05.into()),
        ("envelope.sustain", 0.0.into()),
    ];
    let [short, held] = [&[&usual[..], &short].concat()[..], &usual].map(|all| wave("synth", all));
    let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let alike = sum(&short, &held) / (sum(&short, &short) * sum(&held, &held)).sqrt();
    assert!(alike > 0.98, "{alike}");
}

#[test]
fn what_makes_no_sound_is_a_line() {
    let synth = Instrument::named("synth", &[]).unwrap();
    let silent = Knobs {
        level: 0.0,
        ..Knobs::default()
    };
    assert_eq!(synth.wave(silent), Some([0.0; 256]));
}
