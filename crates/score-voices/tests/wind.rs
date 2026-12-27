//! Wind, played by hand: its gusts and its whistle, and what comes out whatever the settings.

#![allow(clippy::unwrap_used, reason = "a failure here is a failed test")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small known numbers"
)]

use score_voices::{Frame, Instrument, Key, Knobs, LiveNote, Setting};
use std::f32::consts::TAU;

const RATE: f32 = 48_000.0;
const NAMES: [&str; 4] = ["gusts", "speed", "whistle", "brightness"];

fn set(settings: &[(&str, f32)]) -> Instrument {
    let all: Vec<(&str, Setting)> = settings
        .iter()
        .map(|(name, value)| (*name, (*value).into()))
        .collect();
    Instrument::named("wind", &all).unwrap()
}

/// As it is, and all settings at each of their ends.
fn ways() -> Vec<(String, Instrument)> {
    let ends = (0..16_u8).map(|ends| -> Vec<(&str, f32)> {
        (0..)
            .zip(NAMES)
            .map(|(place, name)| (name, f32::from(ends >> place & 1)))
            .collect()
    });
    std::iter::once(Vec::new())
        .chain(ends)
        .map(|settings| (format!("{settings:?}"), set(&settings)))
        .collect()
}

fn turned(instrument: &Instrument, hz: f32, seed: u32, rate: f32, knobs: Knobs) -> LiveNote {
    let key = Key {
        hz: Some(hz),
        velocity: 1.0,
        seed,
    };
    LiveNote::start(instrument, key, knobs, rate)
}

fn press(instrument: &Instrument, hz: f32, seed: u32, rate: f32) -> LiveNote {
    turned(instrument, hz, seed, rate, Knobs::default())
}

/// `seconds` of a note, after the one in which it rises.
fn hear(instrument: &Instrument, hz: f32, seed: u32, rate: f32, seconds: f32) -> Vec<Frame> {
    let mut note = press(instrument, hz, seed, rate);
    (0..((1.0 + seconds) * rate) as usize)
        .map(|_| note.step())
        .skip(rate as usize)
        .collect()
}

fn loudness(sound: &[Frame]) -> f32 {
    let power: f64 = sound.iter().flatten().map(|x| f64::from(x * x)).sum();
    (power / (2 * sound.len()) as f64).sqrt() as f32
}

fn decibels(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

fn peak(sound: &[Frame]) -> f32 {
    sound
        .iter()
        .flatten()
        .fold(0.0, |most, x| most.max(x.abs()))
}

/// The part of the sound that is within a few hertz of a pitch: its level there, block by block, against all of it.
fn near(sound: &[Frame], hz: f32) -> f32 {
    let blocks: Vec<f32> = sound
        .as_chunks::<4_800>()
        .0
        .iter()
        .map(|block| {
            let [sine, cosine] = (0_u16..)
                .zip(block)
                .fold([0.0; 2], |[s, c], (n, [left, _])| {
                    let (sine, cosine) = (TAU * (hz * f32::from(n) / RATE).fract()).sin_cos();
                    [s + left * sine, c + left * cosine]
                });
            (sine * sine + cosine * cosine) / (4_800.0 * 4_800.0)
        })
        .collect();
    (blocks.iter().sum::<f32>() / blocks.len() as f32).sqrt() / loudness(sound)
}

/// How much changes from sample to sample: 6 dB more for every octave up.
fn highs(sound: &[Frame]) -> f32 {
    let edges: Vec<Frame> = sound
        .iter()
        .zip(sound.iter().skip(1))
        .map(|(a, b)| [b[0] - a[0], b[1] - a[1]])
        .collect();
    loudness(&edges) / loudness(sound)
}

/// The levels of every tenth of a second, in decibels.
fn levels(sound: &[Frame], rate: f32) -> Vec<f32> {
    sound
        .chunks_exact((rate / 10.0) as usize)
        .map(|block| decibels(loudness(block)))
        .collect()
}

/// How far the levels are from their mean.
fn uneven(levels: &[f32]) -> f32 {
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    let far: f32 = levels.iter().map(|level| (level - mean).powi(2)).sum();
    (far / levels.len() as f32).sqrt()
}

#[test]
fn a_seed_always_gives_the_same_wind_and_another_seed_another() {
    let sound = |seed: u32| hear(&set(&[]), 440.0, seed, RATE, 1.0);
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
fn without_gusts_it_is_steady_and_with_them_it_swells() {
    let of = |gusts: f32| {
        let wind = set(&[("gusts", gusts), ("whistle", 0.0)]);
        uneven(&levels(&hear(&wind, 880.0, 1, RATE, 20.0), RATE))
    };
    let [none, usual, all] = [0.0, 0.5, 1.0].map(of);
    assert!(none < 1.0, "{none}");
    assert!(usual > 1.5 && all > 1.6 * usual, "{usual} {all}");
}

/// Eight recordings of wind go up and down by 2.4 to 10 dB, and half of that is mostly forgotten after 1 to 6 seconds.
#[test]
fn gusts_are_as_strong_and_as_long_as_those_of_real_wind() {
    let of = |gusts: f32| {
        let all = (1..=6).map(|seed| {
            let wind = set(&[("gusts", gusts)]);
            let levels = levels(&hear(&wind, 440.0, seed, 8_000.0, 60.0), 8_000.0);
            let mean = levels.iter().sum::<f32>() / levels.len() as f32;
            let alike = |lag: usize| -> f32 {
                let pairs = levels.iter().zip(levels.iter().skip(lag));
                let sum: f32 = pairs.map(|(a, b)| (a - mean) * (b - mean)).sum();
                sum / (levels.len() - lag) as f32 / uneven(&levels).powi(2)
            };
            let lasts = (1..levels.len()).find(|lag| alike(*lag) < 0.5).unwrap();
            [uneven(&levels), lasts as f32 / 10.0]
        });
        all.fold([0.0; 2], |sum, one| {
            [sum[0] + one[0] / 6.0, sum[1] + one[1] / 6.0]
        })
    };
    let [usual, all] = [0.5, 1.0].map(of);
    assert!((2.4..5.0).contains(&usual[0]), "{usual:?}");
    assert!((5.0..10.0).contains(&all[0]), "{all:?}");
    assert!((1.0..6.0).contains(&usual[1]), "{usual:?}");
}

#[test]
fn every_knob_turns_its_own_way() {
    let of = |settings: &[(&str, f32)], knobs: Knobs| -> Vec<Frame> {
        let mut note = turned(&set(settings), 440.0, 1, RATE, knobs);
        (0..15 * 48_000).map(|_| note.step()).skip(48_000).collect()
    };
    let usual = Knobs::default();
    let gusts = |drive: f32| uneven(&levels(&of(&[], Knobs { drive, ..usual }), RATE));
    let [less, more] = [0.5, 2.0].map(gusts);
    assert!(more > 1.5 * less, "drive: {less} {more}");
    let steady = [("gusts", 0.0), ("whistle", 0.8), ("brightness", 0.0)];
    let pitch = |pitch: f32| near(&of(&steady, Knobs { pitch, ..usual }), 880.0);
    let [down, up] = [-12.0, 12.0].map(pitch);
    assert!(up > 5.0 * down, "pitch: {down} {up}");
    let filter = |filter: f32| highs(&of(&[("gusts", 0.0)], Knobs { filter, ..usual }));
    let [closed, open] = [-2.0, 2.0].map(filter);
    assert!(open > 1.5 * closed, "filter: {closed} {open}");
}

/// Close to the highest tone there is, a band is no longer as wide as its formula says for low ones.
#[test]
fn a_high_rush_is_as_loud_next_to_its_hiss_as_a_low_one() {
    for hz in [220.0, 1_760.0, 3_000.0] {
        let level = |whistle: f32| {
            let wind = set(&[("gusts", 0.0), ("whistle", whistle), ("brightness", 1.0)]);
            decibels(loudness(&hear(&wind, hz, 1, 8_000.0, 20.0)))
        };
        let apart = level(0.0) - level(1.0);
        assert!((0.0..2.5).contains(&apart), "{hz} Hz: {apart} dB");
    }
}

#[test]
fn a_whistle_close_to_the_highest_tone_is_as_loud_as_a_low_one() {
    let whistle = set(&[("gusts", 0.0), ("whistle", 0.5), ("brightness", 0.0)]);
    let level = |hz: f32| decibels(loudness(&hear(&whistle, hz, 1, 8_000.0, 20.0)));
    let apart = level(3_000.0) - level(220.0);
    assert!(apart.abs() < 3.0, "{apart} dB");
}

#[test]
fn a_gust_that_is_louder_is_also_higher() {
    let wind = set(&[
        ("gusts", 1.0),
        ("whistle", 0.6),
        ("brightness", 0.0),
        ("speed", 0.2),
    ]);
    let sound = hear(&wind, 440.0, 2, RATE, 30.0);
    let blocks: Vec<(f32, f32)> = sound
        .as_chunks::<9_600>()
        .0
        .iter()
        .map(|block| {
            let level = loudness(block);
            (level, highs(block))
        })
        .collect();
    let usual = blocks.iter().map(|block| block.0).sum::<f32>() / blocks.len() as f32;
    let height = |is_loud: bool| {
        let some: Vec<f32> = blocks
            .iter()
            .filter(|block| (block.0 > usual) == is_loud)
            .map(|block| block.1)
            .collect();
        some.iter().sum::<f32>() / some.len() as f32
    };
    let (loud, soft) = (height(true), height(false));
    assert!(loud > 1.3 * soft, "{loud} {soft}");
}

#[test]
fn speed_is_how_soon_the_next_gust_comes() {
    // How far the level goes from one tenth of a second to the next, on average.
    let change = |speed: f32| {
        let wind = set(&[("gusts", 1.0), ("whistle", 0.0), ("speed", speed)]);
        let levels = levels(&hear(&wind, 880.0, 1, RATE, 40.0), RATE);
        let steps = levels.windows(2).map(|two| match two {
            [a, b] => (a - b).abs(),
            _ => 0.0,
        });
        steps.sum::<f32>() / levels.len() as f32
    };
    let [slow, usual, fast] = [0.0, 0.4, 0.8].map(change);
    assert!(
        1.5 * slow < usual && 1.5 * usual < fast,
        "{slow} {usual} {fast}"
    );
}

#[test]
fn whistle_goes_from_a_rush_to_a_tone_at_the_pitch_of_the_note() {
    let of = |whistle: f32| {
        let wind = set(&[("gusts", 0.0), ("whistle", whistle), ("brightness", 0.2)]);
        let sound = hear(&wind, 880.0, 1, RATE, 5.0);
        (
            near(&sound, 880.0),
            near(&sound, 660.0).max(near(&sound, 1_175.0)),
        )
    };
    let [rush, usual, tone] = [0.0, 0.5, 1.0].map(of);
    assert!(
        1.5 * rush.0 < usual.0 && 1.5 * usual.0 < tone.0,
        "{rush:?} {usual:?} {tone:?}"
    );
    assert!(tone.0 > 8.0 * tone.1, "{tone:?}");
}

#[test]
fn brightness_brings_out_the_highs() {
    let of = |brightness: f32| {
        let sound = hear(
            &set(&[("brightness", brightness), ("gusts", 0.0)]),
            440.0,
            1,
            RATE,
            2.0,
        );
        highs(&sound)
    };
    let [dull, usual, sharp] = [0.0, 0.5, 1.0].map(of);
    assert!(
        dull * 1.3 < usual && usual * 1.3 < sharp,
        "{dull} {usual} {sharp}"
    );
}

/// A narrow band lets less noise through, and so does a low one.
#[test]
fn it_is_about_as_loud_at_every_pitch_width_and_sample_rate() {
    let level = |hz: f32, whistle: f32, rate: f32| {
        let wind = set(&[("gusts", 0.0), ("whistle", whistle), ("brightness", 0.3)]);
        decibels(loudness(&hear(&wind, hz, 1, rate, 10.0)))
    };
    let usual = level(440.0, 0.5, RATE);
    for hz in [110.0, 440.0, 1_760.0] {
        for whistle in [0.0, 0.5, 1.0] {
            for rate in [8_000.0, RATE, 192_000.0] {
                let apart = level(hz, whistle, rate) - usual;
                assert!(
                    apart.abs() < 3.0,
                    "{hz} Hz, {whistle}, at {rate}: {apart} dB"
                );
            }
        }
    }
}

#[test]
fn the_gusts_come_at_the_same_time_at_every_sample_rate() {
    let wind = set(&[("gusts", 1.0), ("whistle", 0.0), ("speed", 0.3)]);
    let of = |rate: f32| levels(&hear(&wind, 440.0, 5, rate, 10.0), rate);
    let usual = of(RATE);
    for rate in [8_000.0, 96_000.0] {
        let apart: Vec<f32> = usual.iter().zip(of(rate)).map(|(a, b)| a - b).collect();
        assert!(uneven(&apart) < 0.35 * uneven(&usual), "{rate}: {apart:?}");
    }
}

#[test]
fn it_never_gets_too_loud_and_always_ends() {
    for (name, wind) in ways() {
        for rate in [1_000.0, 44_100.0, 192_000.0] {
            for hz in [1.0, 27.5, 440.0, 4_186.0, 20_000.0] {
                let mut note = press(&wind, hz, 9, rate);
                let mut hear = |seconds: f32| -> Vec<Frame> {
                    (0..(seconds * rate) as usize)
                        .map(|_| note.step())
                        .collect()
                };
                let held = hear(3.0);
                assert!(held.iter().flatten().all(|x| x.is_finite()));
                assert!(peak(&held) < 1.0, "{name} {hz} at {rate}: {}", peak(&held));
                note.release();
                let after: Vec<Frame> = (0..(1.2 * rate) as usize).map(|_| note.step()).collect();
                assert!(note.is_over(), "{name}");
                assert!(peak(&after) < 1.0);
            }
        }
    }
}

#[test]
fn it_is_heard_on_both_sides_and_as_loud_on_each() {
    let sound = hear(&set(&[]), 880.0, 1, RATE, 10.0);
    let side = |side: fn(&Frame) -> f32| {
        let one: Vec<Frame> = sound.iter().map(|frame| [side(frame); 2]).collect();
        loudness(&one)
    };
    let ratio = side(|frame| frame[0]) / side(|frame| frame[1]);
    assert!((0.8..1.25).contains(&ratio), "{ratio}");
    let apart: Vec<Frame> = sound.iter().map(|[a, b]| [a - b; 2]).collect();
    assert!(loudness(&apart) > loudness(&sound));
}
