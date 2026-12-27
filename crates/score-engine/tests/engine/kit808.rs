//! The kit of the TR-808 against numbers measured from recordings of one, with its knobs in the middle. How far each may
//! be off comes from how far the recordings are from each other, and from a second set made with a later copy of the
//! machine by its maker.

use crate::common::{at, level, peak, sound, strongest, track};
use crate::real_drums::{decibels, hit, power, quieter};
use serde_json::{Value, json};

/// Decibels of the loudness between two moments.
fn loud(heard: &[f32], from: f32, to: f32) -> f64 {
    let part = &heard[at(from)..at(to)];
    let sum: f64 = part.iter().map(|x| f64::from(*x).powi(2)).sum();
    decibels(sum / part.len() as f64 + 1e-14)
}

/// Decibels of one pitch, in four waves from a moment on.
fn tone(heard: &[f32], hz: f32, from: f32) -> f64 {
    2.0 * decibels(level(&heard[at(from)..at(from + 4.0 / hz)], hz))
}

/// Decibels that a pitch loses in a second.
fn fades(heard: &[f32], hz: f32, from: f32, to: f32) -> f64 {
    (tone(heard, hz, from) - tone(heard, hz, to)) / f64::from(to - from)
}

/// Decibels of each stretch of pitches, next to all of them.
fn shares(part: &[f32], edges: &[u32]) -> Vec<f64> {
    let powers: Vec<f64> = edges.windows(2).map(|e| power(part, e[0]..e[1])).collect();
    let all: f64 = powers.iter().sum();
    powers.iter().map(|power| decibels(power / all)).collect()
}

fn assert_near(what: &str, heard: &[f64], recorded: &[f64], allowed: f64) {
    assert_eq!(heard.len(), recorded.len(), "{what}");
    for (place, (heard, recorded)) in heard.iter().zip(recorded).enumerate() {
        assert!(
            (heard - recorded).abs() < allowed,
            "{what}, number {place}: {heard:.1}, recorded {recorded}"
        );
    }
}

/// Anywhere between the machine and its copy is right, and a little outside of them.
fn assert_between(what: &str, heard: &[f64], recorded: &[f64], copy: &[f64], allowed: f64) {
    for (place, heard) in heard.iter().enumerate() {
        let (one, other) = (recorded[place], copy[place]);
        assert!(
            (one.min(other) - allowed..one.max(other) + allowed).contains(heard),
            "{what}, number {place}: {heard:.1}, recorded {one}, the copy {other}"
        );
    }
}

/// Fades the ends of a part, for a loud pitch not to be heard in all the others.
fn faded(part: &[f32]) -> Vec<f32> {
    part.iter()
        .enumerate()
        .map(|(n, x)| {
            let turn = std::f32::consts::TAU * n as f32 / part.len() as f32;
            x * (0.5 - 0.5 * turn.cos())
        })
        .collect()
}

/// Name, word, pitch in Hz, and the decibels it loses in a second.
const SKINS: [(&str, &str, f32, f64); 6] = [
    ("tom808", "low", 89.0, 100.0),
    ("tom808", "mid", 135.0, 153.0),
    ("tom808", "high", 188.0, 214.0),
    ("conga808", "low", 200.0, 113.0),
    ("conga808", "mid", 281.0, 224.0),
    ("conga808", "high", 412.0, 254.0),
];

/// The copy has the same pitches to within 6%, and the five tunings of one drum fade within 10% of each other.
#[test]
fn toms_and_congas_have_the_pitch_and_the_fade_of_the_machine() {
    for (name, word, hz, lost) in SKINS {
        let drum = hit(name, json!({ "sound": word }));
        let found = strongest(&drum[at(0.02)..at(0.12)], 60..600) as f32;
        assert!(
            (found / hz - 1.0).abs() < 0.02,
            "{word} {name}: {found} and not {hz} Hz"
        );
        let faded = fades(&drum, hz, 0.02, 0.12);
        assert!(
            (faded / lost - 1.0).abs() < 0.1,
            "{word} {name} loses {faded} dB, recorded {lost}"
        );
    }
}

#[test]
fn toms_fall_a_little_and_congas_do_not() {
    // How much higher they are after 20 ms than after 120, in the middle of eight hits: noise moves the zero crossings.
    for (name, word, recorded) in [
        ("tom808", "low", 1.010),
        ("tom808", "high", 1.008),
        ("conga808", "low", 1.002),
        ("conga808", "mid", 1.001),
        ("conga808", "high", 1.001),
    ] {
        let hits: Vec<Value> = (0..8).map(|beat| json!({ "beat": beat })).collect();
        let heard = sound(track("a", name, json!({ "sound": word }), json!(hits)), 4.0);
        let fallen: f32 = (0_u8..8)
            .map(|hit| {
                let start = f32::from(hit) * 0.5;
                four_waves(&heard, start + 0.02) / four_waves(&heard, start + 0.12)
            })
            .sum();
        let found = fallen / 8.0;
        assert!(
            (found - recorded).abs() < 0.004,
            "{word} {name}: {found} and not {recorded}"
        );
    }
}

/// Pitch over the four waves that start at `seconds`.
fn four_waves(heard: &[f32], seconds: f32) -> f32 {
    let part = &heard[at(seconds)..];
    let mut crossings = part
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(n, pair)| n as f32 + pair[0] / (pair[0] - pair[1]));
    let first = crossings.next().expect("a wave");
    4.0 / (crossings.nth(3).expect("four more") - first)
}

/// The only thing besides the tuning that sets them apart.
#[test]
fn toms_have_a_dark_noise_under_them_and_congas_none() {
    let under = |heard: &[f32], hz: f32, from: f32| {
        let part = faded(&heard[at(from)..at(from + 0.1)]);
        let own = power(&part, (hz * 0.7) as u32..(hz * 1.3) as u32);
        let noise = |range| decibels(power(&part, range) / own);
        [noise(400.max(3 * hz as u32)..1_000), noise(1_000..2_000)]
    };
    for (word, hz, recorded) in [
        ("low", 89.0, [-34.6, -54.7]),
        ("mid", 135.0, [-30.8, -48.1]),
        ("high", 188.0, [-33.8, -42.0]),
    ] {
        let noise = under(&hit("tom808", json!({ "sound": word })), hz, 0.05);
        // From 1 kHz on, where next to nothing is left, it is up to 7 dB louder than the machine.
        assert_near(word, &noise[..1], &recorded[..1], 5.0);
        assert_near(word, &noise[1..], &recorded[1..], 9.0);
    }
    for (word, hz) in [("low", 200.0), ("mid", 281.0)] {
        let [noise, _] = under(&hit("conga808", json!({ "sound": word })), hz, 0.05);
        assert!(noise < -60.0, "{word}: {noise} dB");
    }
}

/// Without this, a short tom ends in a click.
#[test]
fn the_noise_of_a_tom_goes_on_after_a_short_tone() {
    let tom = hit("tom808", json!({ "decay": 0.05 }));
    let after = [0.05, 0.18, 0.31].map(|from| loud(&tom, from, from + 0.13));
    for (one, next) in after.iter().zip(&after[1..]) {
        // It loses two thirds in 130 ms.
        assert!((one - next - 8.7).abs() < 3.0, "{after:.1?} dB");
    }
    assert!(peak(&tom[at(0.8)..]) == 0.0);
}

#[test]
fn a_snare_is_two_tones_that_fade_at_their_own_pace() {
    let snare = hit("snare808", json!({ "snappy": 0 }));
    let low = strongest(&snare[at(0.01)..at(0.06)], 140..220);
    let high = strongest(&snare[..at(0.03)], 280..400);
    assert!((169..=175).contains(&low), "{low}");
    assert!((332..=346).contains(&high), "{high}");
    let (low, high) = (
        fades(&snare, 172.0, 0.012, 0.06),
        fades(&snare, 339.0, 0.004, 0.02),
    );
    assert!((low / 306.0 - 1.0).abs() < 0.1, "{low} dB");
    assert!((high / 983.0 - 1.0).abs() < 0.15, "{high} dB");
}

/// From the lower tone to the higher one, at five places of the knob.
#[test]
fn the_brightness_of_a_snare_goes_from_one_tone_to_the_other() {
    for (brightness, recorded) in [
        (0.0, -14.0),
        (0.25, -11.4),
        (0.5, -2.9),
        (0.75, 5.3),
        (1.0, 11.9),
    ] {
        let snare = hit("snare808", json!({ "snappy": 0, "brightness": brightness }));
        let front = &snare[..at(0.024)];
        let found = 2.0 * decibels(level(front, 339.0) / level(front, 172.0));
        assert!(
            (found - recorded).abs() < 3.0,
            "{found} dB at {brightness}, recorded {recorded}"
        );
    }
}

const RATTLE: [u32; 8] = [1_250, 2_500, 3_500, 5_000, 7_000, 9_000, 12_000, 16_000];

#[test]
fn the_rattle_of_a_snare_has_the_level_the_balance_and_the_fade_of_the_machine() {
    let rattle = |heard: &[f32], from: f32, to: f32| {
        decibels(power(&heard[at(from)..at(to)], 1_250..16_000))
    };
    let low = |heard: &[f32]| 2.0 * decibels(level(&heard[..at(0.05)], 172.0));
    let usual = hit("snare808", json!({}));
    // Next to the lower tone, with the knob at the middle, higher, and at its end.
    let told: Vec<f64> = [0.5, 0.75, 1.0]
        .map(|snappy| {
            let snare = hit("snare808", json!({ "snappy": snappy }));
            rattle(&snare, 0.0, 0.05) - low(&snare) - rattle(&usual, 0.0, 0.05) + low(&usual)
        })
        .into();
    assert_near("more rattle", &told, &[0.0, 5.8, 9.2], 2.0);
    let part = &usual[..at(0.05)];
    let of_all = decibels(power(part, 1_250..16_000) / power(part, 100..450));
    assert!((of_all + 4.4).abs() < 2.5, "{of_all} dB of rattle");
    let balance = shares(&usual[..at(0.06)], &RATTLE);
    // The recordings of 20 settings are up to 1.5 dB from their middle.
    let recorded = [-9.4, -6.8, -5.7, -6.8, -9.8, -12.2, -15.9];
    assert_near("rattle", &balance, &recorded, 2.5);
    let start = rattle(&usual, 0.0, 0.02);
    let lost: Vec<f64> = [0.02, 0.06, 0.1]
        .map(|from| rattle(&usual, from, from + 0.02) - start)
        .into();
    assert_near("fade", &lost, &[-5.2, -15.9, -27.3], 3.0);
}

const PITCHES: [u32; 10] = [
    320, 640, 1_250, 2_500, 3_500, 5_000, 7_000, 9_000, 12_000, 16_000,
];

#[test]
fn a_clap_is_four_hands_and_a_narrow_room() {
    let clap = hit("clap808", json!({}));
    for hand in 0_u8..4 {
        let start = f32::from(hand) * 0.0115;
        let (now, before) = (
            loud(&clap, start, start + 0.003),
            loud(&clap, (start - 0.002).max(0.0), start),
        );
        assert!(hand == 0 || now > before + 8.0, "{now} after {before} dB");
    }
    let front = loud(&clap, 0.0, 0.06);
    let room: Vec<f64> = [0.06, 0.1, 0.15, 0.2, 0.3, 0.4]
        .map(|from| loud(&clap, from, from + 0.03) - front)
        .into();
    let recorded = [-10.6, -19.3, -23.3, -26.8, -33.3, -36.9];
    let copy = [-1.8, -11.0, -21.9, -25.6, -29.8, -31.5];
    assert_between("room", &room, &recorded, &copy, 3.0);
    let balance = shares(&clap[..at(0.06)], &PITCHES);
    let recorded = [-21.7, -4.5, -4.3, -9.5, -12.0, -13.6, -15.9, -19.4, -21.9];
    let copy = [-18.4, -4.8, -4.3, -10.3, -11.4, -12.8, -15.2, -16.3, -17.8];
    assert_between("hands", &balance, &recorded, &copy, 4.0);
    let balance = shares(&clap[at(0.1)..at(0.3)], &PITCHES);
    let recorded = [-14.4, -1.8, -5.8, -15.3, -19.8, -23.6, -27.5, -30.8, -34.7];
    let copy = [-15.6, -3.8, -4.5, -11.7, -12.7, -13.9, -18.0, -18.2, -20.4];
    assert_between("sound of the room", &balance, &recorded, &copy, 3.0);
}

#[test]
fn a_rimshot_is_three_tones_and_shuts_after_a_moment() {
    let rim = hit("rimshot808", json!({}));
    for (range, hz) in [(380..560, 464), (800..1_100, 905), (1_500..1_950, 1_712)] {
        let found = strongest(&rim[..at(0.012)], range);
        assert!(found.abs_diff(hz) < hz / 12, "{found} and not {hz} Hz");
    }
    let high = |from: f32, to: f32| {
        let part = &rim[at(from)..at(to)];
        2.0 * decibels(level(part, 1_712.0) / level(part, 475.0))
    };
    let found = [high(0.0, 0.005), high(0.005, 0.01)];
    assert_between("the high tone", &found, &[12.4, -9.6], &[7.6, -17.4], 3.0);
    let start = loud(&rim, 0.0, 0.002);
    let fade: Vec<f64> = [0.002, 0.004, 0.006, 0.008, 0.01, 0.012]
        .map(|from| loud(&rim, from, from + 0.002) - start)
        .into();
    let recorded = [0.2, -4.0, -7.3, -10.3, -19.9, -32.3];
    let copy = [-2.1, -4.9, -8.4, -13.8, -20.8, -27.4];
    assert_between("fade", &fade, &recorded, &copy, 4.0);
    assert!(peak(&rim[at(0.02)..]) < 1e-3 * peak(&rim));
}

#[test]
fn claves_are_one_short_pure_tone() {
    let claves = hit("claves808", json!({}));
    let found = strongest(&claves[..at(0.02)], 1_000..4_000);
    // The copy is at 2,505.
    assert!((2_380..=2_470).contains(&found), "{found}");
    let start = loud(&claves, 0.001, 0.003);
    let fade: Vec<f64> = [0.007, 0.013, 0.019, 0.025]
        .map(|from| loud(&claves, from, from + 0.002) - start)
        .into();
    assert_near("fade", &fade, &[-5.1, -10.3, -15.7, -21.2], 4.0);
    let part = faded(&claves[at(0.002)..at(0.02)]);
    let rest = power(&part, 100..1_600) + power(&part, 3_300..16_000);
    let share = decibels(rest / power(&part, 2_000..2_900));
    // -59 dB in the recording.
    assert!(share < -55.0, "{share} dB besides the tone");
}

#[test]
fn maracas_rise_for_20_ms_and_stop_at_once() {
    let maracas = hit("maracas808", json!({}));
    let all = loud(&maracas, 0.0, 0.03);
    let shape: Vec<f64> = [0.003, 0.009, 0.015, 0.018, 0.021, 0.024]
        .map(|from| loud(&maracas, from, from + 0.003) - all)
        .into();
    let recorded = [-5.2, 0.9, 3.3, 4.6, -1.3, -7.8];
    let copy = [-1.5, 2.1, 2.5, 2.6, -0.2, -6.1];
    assert_between("shape", &shape, &recorded, &copy, 3.0);
    assert!(loud(&maracas, 0.033, 0.036) < all - 30.0);
    let edges = [2_500, 3_500, 5_000, 7_000, 9_000, 12_000, 16_000];
    let recorded = [-24.0, -16.5, -10.2, -7.7, -3.5, -5.9];
    let copy = [-20.5, -15.0, -11.6, -7.8, -4.5, -4.5];
    let balance = shares(&maracas[..at(0.03)], &edges);
    assert_between("noise", &balance, &recorded, &copy, 2.0);
}

fn cymbal(params: Value) -> Vec<f32> {
    sound(track("a", "cymbal808", params, json!([{ "beat": 0 }])), 2.0)
}

/// Decibels between these pitches in a tenth of a second.
fn band(heard: &[f32], range: std::ops::Range<u32>, from: f32) -> f64 {
    decibels(power(&heard[at(from)..at(from + 0.1)], range))
}

/// The knob of the decay only moves the lower band and what is left of the others. A short one was measured for as long
/// as the recording can be told from its noise.
#[test]
fn the_low_ring_of_a_cymbal_outlasts_its_hiss() {
    let when = [0.1, 0.2, 0.4, 0.6, 0.8, 1.1];
    for (decay, low, middle) in [
        (
            0.9,
            vec![1.3, 0.3, -4.8, -12.1, -23.9],
            vec![-8.2, -14.7, -29.6, -40.2],
        ),
        (
            2.2,
            vec![2.7, 3.0, 1.2, -1.1, -3.4, -6.7],
            vec![-6.1, -10.8, -17.1, -22.0, -26.4, -34.8],
        ),
        (
            3.6,
            vec![2.5, 2.6, 2.1, 0.6, -0.7, -3.6],
            vec![-5.9, -10.1, -14.6, -18.0, -20.7, -26.1],
        ),
    ] {
        let heard = cymbal(json!({ "decay": decay }));
        for (what, range, recorded) in
            [("low", 1_250..3_500, low), ("middle", 5_000..7_000, middle)]
        {
            let start = band(&heard, range.clone(), 0.0);
            let found: Vec<f64> = when
                .iter()
                .take(recorded.len())
                .map(|from| band(&heard, range.clone(), *from) - start)
                .collect();
            assert_near(
                &format!("{what} at a decay of {decay}"),
                &found,
                &recorded,
                5.0,
            );
        }
    }
}

#[test]
fn a_cymbal_has_the_balance_of_the_machine() {
    let usual = cymbal(json!({}));
    let edges = &PITCHES[2..];
    let recorded = [-26.1, -19.6, -14.8, -3.6, -7.7, -6.7, -8.7];
    assert_near("front", &shares(&usual[..at(0.1)], edges), &recorded, 3.0);
    let recorded = [-10.1, -4.6, -9.5, -5.6, -10.9, -13.1, -14.5];
    assert_near(
        "ring",
        &shares(&usual[at(0.3)..at(0.6)], edges),
        &recorded,
        3.5,
    );
    // The highest pitches next to the lowest, at both ends of the knob.
    let turned: Vec<f64> = [0.0, 0.5, 1.0]
        .map(|brightness| {
            let heard = cymbal(json!({ "brightness": brightness }));
            band(&heard, 9_000..16_000, 0.0) - band(&heard, 1_250..3_500, 0.0)
        })
        .into();
    assert_near("brightness", &turned, &[9.8, 12.9, 18.0], 3.0);
}

/// Seconds until they are 12 and 30 dB quieter. The cymbal beats too much for this and has its own test.
#[test]
fn the_kit_is_as_long_as_the_machine() {
    for (name, params, twelve, thirty) in [
        ("snare808", json!({}), 0.028, 0.092),
        ("clap808", json!({}), 0.056, 0.216),
        ("tom808", json!({ "sound": "low" }), 0.12, 0.308),
        ("tom808", json!({}), 0.076, 0.196),
        ("tom808", json!({ "sound": "high" }), 0.06, 0.14),
        ("conga808", json!({ "sound": "low" }), 0.104, 0.264),
        ("conga808", json!({}), 0.052, 0.132),
        ("conga808", json!({ "sound": "high" }), 0.048, 0.12),
        ("claves808", json!({}), 0.012, 0.028),
    ] {
        let heard = sound(
            track("a", name, params.clone(), json!([{ "beat": 0 }])),
            2.0,
        );
        for (under, expected) in [(12.0, twelve), (30.0, thirty)] {
            let found = quieter(&heard, under);
            assert!(
                (found - expected).abs() < 0.006 + 0.27 * expected,
                "{name} {params} is {under} dB down after {found} s, recorded {expected}"
            );
        }
    }
}

#[test]
fn the_decay_of_a_drum_stretches_it() {
    for name in [
        "snare808",
        "tom808",
        "conga808",
        "rimshot808",
        "claves808",
        "maracas808",
        "cymbal808",
    ] {
        let length = |decay: f64| quieter(&hit(name, json!({ "decay": decay })), 30.0);
        let (short, long) = (length(0.1), length(0.4));
        assert!(long > 2.5 * short, "{name}: {short} and {long} s");
    }
    // The hands stay, and only the room behind them changes.
    let length = |decay: f64| quieter(&hit("clap808", json!({ "decay": decay })), 30.0);
    assert!(length(0.1) < 0.09 && length(1.4) > 0.3);
}

#[test]
fn a_part_of_the_kit_without_noise_is_always_the_same_and_the_rest_never() {
    let twice = |name: &str| {
        let notes = json!([{ "beat": 0 }, { "beat": 1 }]);
        let heard = sound(track("a", name, json!({ "decay": 0.03 }), notes), 1.0);
        let (first, second) = (&heard[..at(0.03)], &heard[at(0.5)..at(0.53)]);
        let apart = first.iter().zip(second).map(|(a, b)| (a - b).abs());
        apart.fold(0.0, f32::max) / peak(first)
    };
    for name in ["conga808", "claves808", "cymbal808"] {
        assert!(twice(name) < 1e-3, "{name}");
    }
    for name in ["snare808", "clap808", "maracas808"] {
        assert!(twice(name) > 0.02, "{name}");
    }
}

/// What has no pitch of its own is recorded at middle C, so the C above it is an octave up.
#[test]
fn a_part_without_a_pitch_counts_from_middle_c() {
    for name in ["clap808", "maracas808", "cymbal808"] {
        let heard = |note: Value| sound(track("a", name, json!({}), json!([note])), 0.5);
        let asked = heard(json!({ "beat": 0, "frequency": 523.251_1 }));
        let moved = heard(json!({ "beat": 0, "pitch": 12 }));
        let apart = asked.iter().zip(&moved).map(|(a, b)| (a - b).abs());
        assert!(apart.fold(0.0, f32::max) < 0.01 * peak(&moved), "{name}");
        assert_ne!(asked, heard(json!({ "beat": 0 })), "{name}");
    }
}
