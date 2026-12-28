//! What is true of every instrument, with every setting it has. A new one is in here by itself.

use crate::common::{RATE, apart, decibels, hann, hear, key, loudness, peak, press, set};
use score_voices::{Accepts, Frame, Instrument, Listed, Setting, Unit};

type Way = Vec<(String, Choice)>;

#[derive(Clone, Debug)]
enum Choice {
    Number(f32),
    Word(String),
    Switch(bool),
}

impl Choice {
    fn setting(&self) -> Setting<'_> {
        match self {
            Self::Number(number) => (*number).into(),
            Self::Word(word) => word.as_str().into(),
            Self::Switch(is_on) => (*is_on).into(),
        }
    }
}

/// A second at most, so that a note ends while one waits for it.
fn ends(accepts: &Accepts) -> Vec<Choice> {
    match accepts {
        Accepts::Number(range) | Accepts::Whole(range) => [*range.start(), *range.end()]
            .map(|end| Choice::Number(if end == 60.0 { 1.0 } else { end }))
            .into(),
        Accepts::Numbers(numbers) => numbers.iter().copied().map(Choice::Number).collect(),
        Accepts::Words(words) => words.iter().cloned().map(Choice::Word).collect(),
        Accepts::Switch => [false, true].map(Choice::Switch).into(),
        other => panic!("{other:?} is new"),
    }
}

/// As it is, each setting at each of its ends, and every mix of the ends of those that are a share or a word.
fn ways(name: &str) -> Vec<Way> {
    let settings = Instrument::settings(name).expect("an instrument");
    // What is inside a group, as the six operators of an FM, has more mixes than one can try.
    let is_mixed = |name: &str, accepts: &Accepts| {
        !name.contains('.')
            && match accepts {
                Accepts::Number(range) => *range == (0.0..=1.0),
                accepts => matches!(accepts, Accepts::Words(_)),
            }
    };
    let alone = settings.iter().flat_map(|(name, listed)| {
        ends(&listed.accepts)
            .into_iter()
            .map(|end| vec![(name.clone(), end)])
    });
    let mixed = settings
        .iter()
        .filter(|(name, listed)| is_mixed(name, &listed.accepts))
        .fold(vec![Way::new()], |ways, (name, listed)| {
            let ends = ends(&listed.accepts);
            ways.iter()
                .flat_map(|way| {
                    ends.iter()
                        .map(|end| [way.clone(), vec![(name.clone(), end.clone())]].concat())
                })
                .collect()
        });
    std::iter::once(Way::new())
        .chain(alone)
        .chain(mixed)
        .collect()
}

fn made(name: &str, way: &Way) -> Instrument {
    let settings: Vec<(&str, Setting)> = way
        .iter()
        .map(|(name, choice)| (name.as_str(), choice.setting()))
        .collect();
    Instrument::named(name, &settings).unwrap_or_else(|error| panic!("{name} {way:?}: {error}"))
}

/// On four threads, as one alone would take minutes.
fn for_every(check: impl Fn(&'static str) + Sync) {
    let check = &check;
    std::thread::scope(|threads| {
        for first in 0..4 {
            threads.spawn(move || {
                for name in Instrument::names().iter().skip(first).step_by(4) {
                    check(name);
                }
            });
        }
    });
}

/// The level that no note of it passes, where that is more than 1. At 2.2 a note is held back, so those get as loud as one
/// can be.
const LOUD: [(&str, f32); 13] = [
    ("bass-303", 2.2),
    ("clap808", 1.1),
    ("clap909", 1.2),
    ("cowbell808", 1.8),
    ("cymbal808", 2.2),
    ("kick909", 2.2),
    ("maracas808", 1.4),
    // Drops at 1 Hz all swing together.
    ("rain", 1.4),
    ("rimshot", 1.5),
    ("sax", 1.5),
    ("snare808", 1.1),
    ("snare909", 1.4),
    ("tom", 1.4),
];

/// The first is so low that nothing above 500 Hz fits. How many seconds a key is held is enough for the slow gusts of the
/// wind there, and little where a second takes long to work out.
const RATES: [(f32, f32); 3] = [(1_000.0, 3.0), (44_100.0, 0.25), (192_000.0, 0.1)];

/// A voice that makes what is not a number ends the program, see `LiveNote::step`.
#[test]
fn it_never_gets_too_loud_and_always_ends() {
    for_every(|name| {
        let loud = LOUD.iter().find(|(loud, _)| *loud == name);
        let most = loud.map_or(1.0, |(_, most)| *most);
        for way in ways(name) {
            let instrument = made(name, &way);
            // The highest rate takes long, so the mixes do without.
            let rates = if way.len() < 2 { 3 } else { 2 };
            for (rate, seconds) in RATES.into_iter().take(rates) {
                for hz in [1.0, 27.5, 440.0, 4_186.0, 20_000.0] {
                    let what = format!("{name} {way:?}, {hz} Hz at {rate}");
                    let mut note = press(&instrument, hz, 9, rate);
                    let held = peak(&hear(&mut note, (seconds * rate) as usize));
                    note.release();
                    // No setting here is longer than a second.
                    let after = (0..(2.5 * rate) as usize)
                        .map_while(|_| (!note.is_over()).then(|| peak(&note.step())))
                        .fold(0.0, f32::max);
                    assert!(note.is_over(), "{what} goes on");
                    assert!(held.max(after) <= most, "{what}: {held}, {after} let go");
                }
            }
        }
    });
}

/// Those that are nothing but chance, so that no two notes are alike.
const BY_CHANCE: [&str; 3] = ["rain", "swarm", "wind"];

#[test]
fn a_seed_always_gives_the_same_sound() {
    for_every(|name| {
        let sound = |seed: u32| hear(&mut press(&set(name, &[]), 220.0, seed, RATE), 48_000);
        let one = sound(3);
        assert!(sound(3) == one, "{name}");
        if BY_CHANCE.contains(&name) {
            let other = loudness(&apart(&one, &sound(4))) / loudness(&one);
            assert!(other > 0.8, "{name}: {other}");
        }
    });
}

#[test]
fn it_is_about_as_loud_on_both_sides() {
    for_every(|name| {
        let sound = hear(&mut press(&set(name, &[]), 220.0, 1, RATE), 480_000);
        let [left, right] = [0, 1].map(|side| {
            let side: Vec<f32> = sound.iter().map(|frame| frame[side]).collect();
            decibels(loudness(&side))
        });
        assert!((left - right).abs() < 1.0, "{name}: {left} and {right} dB");
    });
}

/// What is chance is left out: one note of it can be anywhere.
#[test]
fn no_key_leans_to_a_side_or_is_off_the_middle() {
    for_every(|name| {
        if BY_CHANCE.contains(&name) {
            return;
        }
        let instrument = set(name, &[]);
        for n in (3..88).step_by(12) {
            let notes =
                [0, 1, 2].map(|seed| hear(&mut press(&instrument, key(n), seed, RATE), 96_000));
            let lean = |sound: &Vec<Frame>| {
                let [left, right] = [0, 1].map(|side| {
                    let side: Vec<f32> = sound.iter().map(|frame| frame[side]).collect();
                    loudness(&side)
                });
                decibels(left / right)
            };
            let lean = notes.iter().map(lean).sum::<f32>() / 3.0;
            assert!(
                lean.abs() < 0.8,
                "{name}, key {n}: {lean} dB more on the left"
            );
            // After a second, when it has found its middle. The ends count less, because a wave is cut off there.
            for sound in notes.iter().filter_map(|sound| sound.get(48_000..)) {
                let count = sound.len() as f64;
                let sum: f64 = (0..)
                    .zip(sound)
                    .map(|(n, [left, right])| {
                        f64::from(f32::midpoint(*left, *right)) * hann(f64::from(n) / count)
                    })
                    .sum();
                let middle = sum / count;
                assert!(middle.abs() < 0.005, "{name}, key {n}: {middle}");
            }
        }
    });
}

/// More than the click of a single sample, in the first tenth of a second.
fn is_heard(name: &str, way: &Way, hz: f32) -> bool {
    let sound = hear(&mut press(&made(name, way), hz, 9, RATE), 4_800);
    sound.iter().filter(|frame| peak(*frame) > 1e-5).count() >= 10
}

/// Two drums in one, each with a time of its own: with one turned down and no time for the other, nothing is left.
const IN_TWO: [(&str, &str); 1] = [("snare909", "toneNoiseRatio")];

/// By itself, and with each word, switch and share. What is silent with its usual time too is left out, such as the bell
/// of a `ride` tuned so high that nobody can hear it.
#[test]
fn no_time_at_all_does_not_make_it_silent() {
    for_every(|name| {
        let settings = Instrument::settings(name).expect("an instrument");
        let is_kind = |setting: &str| {
            let found = settings.iter().find(|(path, _)| path == setting);
            let is_number = |listed: &Listed| matches!(listed.accepts, Accepts::Number(_));
            found.is_some_and(|(_, listed)| listed.unit == Unit::Share || !is_number(listed))
                && !IN_TWO.contains(&(name, setting))
        };
        let times = || {
            settings
                .iter()
                .filter(|(_, listed)| listed.unit == Unit::Seconds)
        };
        let kinds = ways(name)
            .into_iter()
            .filter(|way| way.iter().all(|(setting, _)| is_kind(setting)));
        let silent: Vec<String> = kinds
            .flat_map(|way| times().map(move |(time, _)| (way.clone(), time)))
            .flat_map(|(way, time)| {
                let short = [&way[..], &[(time.clone(), Choice::Number(0.0))]].concat();
                [27.5, 110.0, 440.0, 1_760.0, 4_186.0]
                    .into_iter()
                    .filter(|hz| !is_heard(name, &short, *hz) && is_heard(name, &way, *hz))
                    .map(|hz| format!("{short:?} at {hz} Hz"))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(silent.is_empty(), "{name}: {silent:#?}");
    });
}
