//! A struck bar, played by hand: its tones and how they fade, each of its settings, and what comes out whatever they are.

#![allow(clippy::unwrap_used, reason = "a failure here is a failed test")]
#![allow(clippy::indexing_slicing, reason = "the lengths are known")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small known numbers"
)]

use score_voices::{Frame, Instrument, Key, Knobs, LiveNote, Setting};
use std::f64::consts::TAU;

const RATE: f32 = 48_000.0;
const KINDS: [&str; 3] = ["marimba", "vibraphone", "glockenspiel"];
const SHARES: [&str; 6] = ["hardness", "position", "ring", "tremolo", "speed", "touch"];

type Settings<'a> = &'a [(&'a str, f32)];

fn set(kind: &str, settings: Settings) -> Instrument {
    let numbers = settings
        .iter()
        .map(|(name, value)| (*name, (*value).into()));
    let all: Vec<(&str, Setting)> = numbers.chain([("kind", kind.into())]).collect();
    Instrument::named("mallet", &all).unwrap()
}

fn press(instrument: &Instrument, hz: f32, velocity: f32, seed: u32, rate: f32) -> LiveNote {
    let key = Key {
        hz: Some(hz),
        velocity,
        seed,
    };
    LiveNote::start(instrument, key, Knobs::default(), rate)
}

fn hear(note: &mut LiveNote, rate: f32, seconds: f32) -> Vec<f32> {
    (0..(seconds * rate) as usize)
        .map(|_| note.step()[0])
        .collect()
}

/// A key that is held, as hard as usual.
fn play(kind: &str, settings: Settings, hz: f32, seconds: f32) -> Vec<f32> {
    let mut note = press(&set(kind, settings), hz, 1.0, 1, RATE);
    hear(&mut note, RATE, seconds)
}

fn decibels(level: f64) -> f64 {
    20.0 * level.max(1e-12).log10()
}

fn loudness(sound: &[f32]) -> f64 {
    let power: f64 = sound.iter().map(|x| f64::from(*x).powi(2)).sum();
    decibels((power / sound.len() as f64).sqrt())
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// The sine and the cosine of one tone in a part of a sound, which fades in and out so that the tones beside it count less.
fn wave(sound: &[f32], rate: f32, hz: f32, from: f32, seconds: f32) -> [f64; 2] {
    let first = (from * rate) as usize;
    let part = &sound[first..first + (seconds * rate) as usize];
    let count = part.len() as f64;
    let sum = (0_u32..).zip(part).fold([0.0; 2], |[s, c], (n, x)| {
        let n = f64::from(n);
        let window = 1.0 - (TAU * n / count).cos();
        let place = TAU * f64::from(hz) * (n + first as f64) / f64::from(rate);
        let (sine, cosine) = place.sin_cos();
        let x = f64::from(*x) * window;
        [s + x * sine, c + x * cosine]
    });
    sum.map(|x| 2.0 * x / count)
}

/// The level of one tone in decibels.
fn at(sound: &[f32], rate: f32, hz: f32, from: f32, seconds: f32) -> f64 {
    let [sine, cosine] = wave(sound, rate, hz, from, seconds);
    decibels(sine.hypot(cosine))
}

/// Seconds in which a tone loses 60 dB, from its levels at two moments, and its level at the very start.
fn fade(sound: &[f32], rate: f32, hz: f32, apart: f32) -> (f64, f64) {
    let long = apart.min(0.1);
    let [first, last] = [0.0, apart].map(|from| at(sound, rate, hz, from, long));
    let a_second = (first - last) / f64::from(apart);
    (60.0 / a_second, first + a_second * f64::from(long) / 2.0)
}

#[test]
fn it_never_gets_too_loud_and_always_ends() {
    for kind in KINDS {
        for ends in 0..64_u8 {
            let shares = (0..)
                .zip(SHARES)
                .map(|(place, name)| (name, f32::from(ends >> place & 1)));
            let settings: Vec<_> = shares.chain([("envelope.release", 0.1)]).collect();
            let instrument = set(kind, &settings);
            for rate in [1_000.0, 44_100.0, 192_000.0] {
                for hz in [1.0, 110.0, 1_760.0, 20_000.0] {
                    let mut note = press(&instrument, hz, 1.0, 9, rate);
                    let held = hear(&mut note, rate, 0.2);
                    assert!(held.iter().all(|x| x.is_finite()));
                    let most = peak(&held);
                    assert!(most < 1.0, "{kind} {settings:?} {hz} at {rate}: {most}");
                    note.release();
                    hear(&mut note, rate, 0.2);
                    assert!(note.is_over(), "{kind} {settings:?} {hz} at {rate}");
                }
            }
        }
    }
}

#[test]
fn it_is_silent_until_it_is_hit_and_at_its_loudest_soon_after() {
    for kind in KINDS {
        let sound = play(kind, &[], 440.0, 0.5);
        assert!(sound[0].abs() < 1e-6, "{kind}: {}", sound[0]);
        let most = peak(&sound);
        let place = sound.iter().position(|x| x.abs() >= most).unwrap();
        assert!(place < 480, "{kind}: {place}");
    }
}

/// Measured by how far its wave has turned away from one at the pitch, 0.2 seconds later.
#[test]
fn every_kind_is_on_its_pitch() {
    for kind in KINDS {
        for rate in [22_050.0, 48_000.0, 192_000.0] {
            for hz in [65.4, 220.0, 1_046.5, 2_093.0] {
                let mut note = press(&set(kind, &[("ring", 1.0)]), hz, 1.0, 1, rate);
                let sound = hear(&mut note, rate, 0.5);
                let [first, last] = [0.05, 0.25].map(|from| {
                    let [sine, cosine] = wave(&sound, rate, hz, from, 0.2);
                    cosine.atan2(sine) / TAU
                });
                let turned = (last - first + 0.5).rem_euclid(1.0) - 0.5;
                let cents = 1_200.0 * (1.0 + turned / 0.2 / f64::from(hz)).log2();
                assert!(cents.abs() < 0.5, "{kind} {hz} at {rate}: {cents} cents");
            }
        }
    }
}

/// What was measured of the recordings, or the middle of several: the pitch and level of a tone next to the lowest one,
/// and the seconds in which it loses 60 dB.
#[test]
fn its_tones_are_where_as_loud_and_as_long_as_those_of_the_recordings() {
    for (kind, hz, tones) in [
        (
            "marimba",
            130.8,
            &[(1.0, 0.0, 3.2), (4.0, -8.0, 0.94), (10.0, -4.0, 0.31)][..],
        ),
        ("marimba", 220.0, &[(1.0, 0.0, 2.0), (4.0, -14.0, 0.48)]),
        ("marimba", 880.0, &[(1.0, 0.0, 0.49)]),
        (
            "vibraphone",
            261.6,
            &[(1.0, 0.0, 19.3), (4.0, -19.0, 3.6), (10.0, 0.0, 0.38)],
        ),
        (
            "glockenspiel",
            1_046.5,
            &[
                (1.0, 0.0, 9.4),
                (3.12, -11.0, 0.73),
                (8.03, -14.0, 1.09),
                (9.7, -13.0, 0.43),
                (14.0, -14.0, 0.91),
            ],
        ),
    ] {
        let sound = play(kind, &[], hz, 1.0);
        let lowest = fade(&sound, RATE, hz, 0.2).1;
        for (ratio, level, seconds) in tones {
            let (found, from) = fade(&sound, RATE, ratio * hz, 0.2);
            let apart = from - lowest - level;
            assert!(apart.abs() < 6.0, "{kind} {hz} × {ratio}: {apart} dB");
            let times = found / seconds;
            assert!(
                (0.5..1.5).contains(&times),
                "{kind} {hz} × {ratio}: {found} s"
            );
        }
    }
}

#[test]
fn it_sounds_and_fades_the_same_at_every_sample_rate() {
    for (kind, ratio) in [
        ("marimba", 4.0),
        ("vibraphone", 10.0),
        ("glockenspiel", 3.12),
    ] {
        let of = |rate: f32| {
            let mut note = press(&set(kind, &[]), 330.0, 1.0, 1, rate);
            let sound = hear(&mut note, rate, 0.6);
            [1.0, ratio].map(|ratio| fade(&sound, rate, 330.0 * ratio, 0.2))
        };
        let usual = of(RATE);
        for rate in [11_025.0, 44_100.0, 192_000.0] {
            for ((seconds, level), (wanted, usual)) in of(rate).into_iter().zip(usual) {
                assert!((seconds / wanted - 1.0).abs() < 0.02, "{kind} at {rate}");
                assert!((level - usual).abs() < 0.1, "{kind} at {rate}: {level}");
            }
        }
    }
}

/// The tones above the pitch, next to it.
fn highs(sound: &[f32], hz: f32, ratios: &[f32]) -> f64 {
    let levels = ratios.iter().map(|ratio| {
        let level = at(sound, RATE, ratio * hz, 0.0, 0.04);
        10.0_f64.powf(level / 10.0)
    });
    10.0 * levels.sum::<f64>().log10() - at(sound, RATE, hz, 0.0, 0.04)
}

#[test]
fn a_harder_mallet_is_brighter() {
    for (kind, ratios) in [
        ("marimba", &[4.0, 10.0, 18.3][..]),
        ("vibraphone", &[4.0, 10.0, 18.0]),
        ("glockenspiel", &[3.12, 6.2, 8.03, 9.7]),
    ] {
        let of = |hardness| {
            highs(
                &play(kind, &[("hardness", hardness)], 440.0, 0.2),
                440.0,
                ratios,
            )
        };
        let [soft, usual, hard] = [0.0, 0.5, 1.0].map(of);
        assert!(soft < -20.0, "{kind}: {soft}");
        assert!(
            usual > soft + 12.0 && hard > usual + 3.0,
            "{kind}: {soft} {usual} {hard}"
        );
    }
}

#[test]
fn a_harder_hit_is_louder_and_brighter_by_its_touch() {
    let hit = |velocity: f32, touch: f32| {
        let mut note = press(
            &set("marimba", &[("touch", touch)]),
            220.0,
            velocity,
            1,
            RATE,
        );
        hear(&mut note, RATE, 0.2)
    };
    let brighter = |touch: f32| {
        let [soft, hard] = [0.25, 1.0].map(|v| highs(&hit(v, touch), 220.0, &[4.0, 10.0]));
        hard - soft
    };
    assert!(brighter(0.0).abs() < 0.01);
    assert!(brighter(0.5) > 6.0, "{}", brighter(0.5));
    assert!(brighter(1.0) > brighter(0.5) + 6.0, "{}", brighter(1.0));
    let [soft, usual] = [0.5, 1.0].map(|velocity| loudness(&hit(velocity, 0.5)));
    assert!((usual - soft - 6.02).abs() < 0.1, "{}", usual - soft);
}

/// In its middle a bar has a place that rests in the second way of swinging. Further out the lowest tone gets weaker.
#[test]
fn position_goes_from_the_middle_of_the_bar_towards_its_cord() {
    let second = |position: f32| {
        let sound = play("marimba", &[("position", position)], 220.0, 0.2);
        highs(&sound, 220.0, &[4.0])
    };
    let [middle, usual, out] = [0.0, 0.3, 1.0].map(second);
    assert!(middle < usual - 10.0, "{middle} {usual}");
    assert!((3.0..15.0).contains(&(out - usual)), "{usual} {out}");
}

#[test]
fn ring_goes_from_an_eighth_of_the_usual_time_to_eight_times_it() {
    for (kind, hz) in [("marimba", 220.0), ("glockenspiel", 1_046.5)] {
        let seconds = |ring: f32| fade(&play(kind, &[("ring", ring)], hz, 0.4), RATE, hz, 0.2).0;
        let [short, usual, long] = [0.0, 0.5, 1.0].map(seconds);
        assert!(
            (usual / short / 8.0 - 1.0).abs() < 0.05,
            "{kind}: {short} of {usual}"
        );
        // Nothing takes longer than a minute.
        let wanted = (8.0 * usual).min(60.0);
        assert!(
            (long / wanted - 1.0).abs() < 0.05,
            "{kind}: {long} of {usual}"
        );
    }
}

#[test]
fn every_note_ends_by_itself() {
    let mut note = press(&set("vibraphone", &[("ring", 1.0)]), 220.0, 1.0, 1, 1_000.0);
    let sound = hear(&mut note, 1_000.0, 60.0);
    assert!(peak(&sound[59_000..]) > 1e-5);
    hear(&mut note, 1_000.0, 25.0);
    assert!(note.is_over());
}

/// The level at the pitch in every hundredth of a second.
fn swell(settings: Settings, ratio: f32) -> Vec<f64> {
    let all = [&[("ring", 1.0)], settings].concat();
    let sound = play("vibraphone", &all, 1_000.0, 2.1);
    (0..200_u8)
        .map(|n| at(&sound, RATE, 1_000.0 * ratio, 0.01 * f32::from(n), 0.01))
        .collect()
}

#[test]
fn tremolo_is_how_far_the_pitch_goes_up_and_down_and_starts_open() {
    let depth = |tremolo: f32| {
        let level = swell(&[("tremolo", tremolo), ("speed", 0.6)], 1.0);
        let least = level.iter().copied().fold(f64::MAX, f64::min);
        level[0] - least
    };
    let [none, half, all] = [0.0, 0.5, 1.0].map(depth);
    assert!(
        none < 3.0 && (5.5..8.5).contains(&half) && all > 25.0,
        "{none} {half} {all}"
    );
    // The tube below the bar is tuned to its lowest tone only.
    let [still, moving] = [0.0, 1.0].map(|tremolo| swell(&[("tremolo", tremolo)], 4.0));
    let apart = |n: usize| (still[n] - moving[n]).abs();
    assert!((0..100).all(|n| apart(n) < 0.5));
}

#[test]
fn speed_goes_from_one_turn_in_a_second_to_ten() {
    for (speed, wanted) in [(0.0, 2), (0.5, 6), (1.0, 20)] {
        let level = swell(&[("tremolo", 0.8), ("speed", speed)], 1.0);
        let lows = level
            .windows(3)
            .filter(|three| three[1] < three[0] && three[1] <= three[2])
            .count();
        assert_eq!(lows, wanted, "in 2 seconds at {speed}");
    }
}

#[test]
fn release_is_how_long_it_takes_to_fall_silent_after_the_key_is_let_go() {
    for (release, wanted) in [(0.1, 0.1), (0.5, 0.5), (0.0, 0.004)] {
        let mut note = press(
            &set("vibraphone", &[("envelope.release", release)]),
            440.0,
            1.0,
            1,
            RATE,
        );
        let before = hear(&mut note, RATE, 0.5);
        note.release();
        let after = hear(&mut note, RATE, 1.0);
        let end = after
            .iter()
            .rposition(|x| x.abs() > 1e-3 * peak(&before))
            .unwrap();
        let seconds = end as f32 / RATE;
        assert!(
            (seconds - wanted).abs() < 0.15 * wanted + 0.001,
            "{release}: {seconds}"
        );
        let jump = (after[0] - before[before.len() - 1]).abs();
        assert!(jump < 0.1 * peak(&before), "{jump}");
    }
}

#[test]
fn a_seed_gives_the_same_sound_and_another_one_that_is_as_loud() {
    let of = |kind: &str, seed: u32| {
        let mut note = press(&set(kind, &[]), 440.0, 1.0, seed, RATE);
        hear(&mut note, RATE, 0.2)
    };
    for kind in KINDS {
        assert_eq!(of(kind, 7), of(kind, 7));
        let all: Vec<Vec<f32>> = (0..20).map(|seed| of(kind, seed)).collect();
        assert!(all.windows(2).all(|two| two[0] != two[1]), "{kind}");
        let usual = loudness(&all[0]);
        for sound in &all {
            assert!((loudness(sound) - usual).abs() < 0.1, "{kind}");
        }
        let second = all.iter().map(|sound| at(sound, RATE, 1_760.0, 0.0, 0.1));
        let (least, most) = second.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!(
            kind == "glockenspiel" || (0.3..3.0).contains(&(most - least)),
            "{kind}"
        );
    }
}

#[test]
fn it_is_as_loud_at_every_pitch_and_setting() {
    let of = |kind: &str, settings: Settings, hz: f32| loudness(&play(kind, settings, hz, 0.2));
    for kind in KINDS {
        for hardness in [0.0, 0.5, 1.0] {
            for position in [0.0, 1.0] {
                for hz in [55.0, 110.0, 440.0, 1_046.5, 2_093.0, 4_186.0] {
                    let settings = [("hardness", hardness), ("position", position)];
                    let level = of(kind, &settings, hz);
                    assert!(
                        (-26.0..-19.0).contains(&level),
                        "{kind} {settings:?} {hz}: {level}"
                    );
                }
            }
        }
    }
}

/// A tone that does not fit comes back as one that is in tune with nothing.
#[test]
fn there_are_no_false_tones_however_high_it_is() {
    for kind in KINDS {
        for (rate, hz) in [(48_000.0, 3_000.0), (48_000.0, 7_000.0), (8_000.0, 1_000.0)] {
            let mut note = press(
                &set(kind, &[("hardness", 1.0), ("ring", 1.0)]),
                hz,
                1.0,
                1,
                rate,
            );
            let sound = hear(&mut note, rate, 0.3);
            let own = at(&sound, rate, hz, 0.05, 0.2);
            let below = (1..20_u8)
                .map(|n| at(&sound, rate, hz * f32::from(n) / 22.0, 0.05, 0.2))
                .fold(f64::MIN, f64::max);
            assert!(below < own - 60.0, "{kind} {hz} at {rate}: {}", below - own);
        }
    }
}

/// Of a marimba the third tone would come back at 1,000 Hz here, and the others elsewhere.
#[test]
fn a_tone_that_does_not_fit_is_left_out() {
    let settings = [("hardness", 1.0), ("ring", 1.0)];
    let mut note = press(&set("marimba", &settings), 900.0, 1.0, 1, 8_000.0);
    let sound = hear(&mut note, 8_000.0, 0.5);
    let own = at(&sound, 8_000.0, 900.0, 0.0, 0.2);
    for hz in (50..80_u16).map(|n| 50.0 * f32::from(n)) {
        let level = at(&sound, 8_000.0, hz, 0.0, 0.2);
        // Its second tone would be at 3,600 Hz, where they end.
        assert!(level < own - 50.0, "{hz}: {}", level - own);
    }
    assert!(at(&sound, 8_000.0, 1_000.0, 0.0, 0.2) < own - 50.0);
}

#[test]
fn a_tone_gets_softer_over_the_last_fifth_below_the_highest() {
    let level = |share: f32| {
        let rate = 1_000.0 / 0.45 / share;
        let mut note = press(&set("vibraphone", &[]), 1_000.0, 1.0, 1, rate);
        at(&hear(&mut note, rate, 0.3), rate, 1_000.0, 0.0, 0.2)
    };
    let usual = level(0.5);
    for (share, wanted) in [(0.8, 0.0), (0.9, -6.02), (0.95, -12.04)] {
        let apart = level(share) - usual;
        assert!((apart - wanted).abs() < 0.2, "{share}: {apart}");
    }
}

/// Moves to another pitch without a click, and is as far through its fade as it was.
#[test]
fn a_bent_note_is_on_its_new_pitch() {
    let mut note = press(&set("vibraphone", &[]), 220.0, 1.0, 1, RATE);
    hear(&mut note, RATE, 0.1);
    note.turn(Knobs {
        pitch: 12.0,
        ..Knobs::default()
    });
    hear(&mut note, RATE, 0.3);
    let sound = hear(&mut note, RATE, 0.3);
    let [low, high] = [220.0, 440.0].map(|hz| at(&sound, RATE, hz, 0.0, 0.2));
    assert!(high > low + 60.0 && high > -30.0, "{low} {high}");
}

/// Too high to be heard is not over: the bar still swings.
#[test]
fn a_note_that_is_bent_out_of_hearing_comes_back() {
    for (hz, rate) in [(3_520.0, 44_100.0), (880.0, 8_000.0)] {
        let mut note = press(&set("vibraphone", &[]), hz, 1.0, 1, rate);
        hear(&mut note, rate, 0.05);
        let away = Knobs {
            pitch: 36.0,
            ..Knobs::default()
        };
        note.turn(away);
        hear(&mut note, rate, 0.3);
        assert!(peak(&hear(&mut note, rate, 0.1)) <= 0.0, "{hz} at {rate}");
        note.turn(Knobs::default());
        assert!(peak(&hear(&mut note, rate, 0.3)) > 0.05, "{hz} at {rate}");
    }
}

/// Left and right are the same.
#[test]
fn it_is_in_the_middle() {
    let mut note = press(&set("marimba", &[]), 220.0, 1.0, 1, RATE);
    let frames: Vec<Frame> = (0..1_000).map(|_| note.step()).collect();
    assert!(
        frames
            .iter()
            .all(|[left, right]| left.to_bits() == right.to_bits())
    );
}
