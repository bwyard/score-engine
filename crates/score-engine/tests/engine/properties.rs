//! What must hold for every plan, however strange its numbers are.
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use score_engine::{Bar, Engine, Sound, Sounds, effect_settings, prepare};
use score_voices::{Accepts, Instrument, Listed};
use serde_json::{Value, json};
use std::sync::LazyLock;

const RATE: u32 = 8_000;
const FRAMES: usize = 4_000;

type Settings = Vec<(String, Listed)>;

/// Everything that plays, a bus and a name nobody has, each with its settings.
static INSTRUMENTS: LazyLock<Vec<(&str, Settings)>> = LazyLock::new(|| {
    let known = Instrument::names().iter().chain(&["sample"]);
    known
        .map(|name| (*name, Instrument::settings(name).expect("an instrument")))
        .chain(["bus", "kazoo"].map(|name| (name, Vec::new())))
        .collect()
});
static EFFECTS: LazyLock<Vec<(&str, Settings)>> = LazyLock::new(|| {
    score_engine::EFFECTS
        .iter()
        .map(|name| (*name, effect_settings(name).expect("an effect")))
        .chain([("sparkle", Vec::new())])
        .collect()
});

/// As loud as a file can be, and different on every frame.
static SOUNDS: LazyLock<Sounds> = LazyLock::new(|| {
    let frames = (0_u8..200).map(|n| {
        let loud = if n % 3 == 0 { -1.0 } else { 1.0 };
        [loud, f32::from(n) / 200.0]
    });
    Sounds::from([("noise.wav".to_string(), Ok(Sound::new(frames.collect())))])
});

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        4 => 0.0..2.0,
        2 => 0.0..20_000.0,
        1 => select(vec![0.0, -0.0, -1.0, 1e-300, 1e-30, 1e9, 1e300, -1e300, f64::MAX]),
    ]
}

/// What a setting can be, and at times something it cannot.
fn setting(listed: &Listed) -> BoxedStrategy<Value> {
    let any = prop_oneof![
        6 => number().prop_map(Value::from),
        1 => select(&["sine", "half", ""][..]).prop_map(Value::from),
        1 => any::<bool>().prop_map(Value::from),
        1 => Just(Value::Null),
    ];
    match &listed.accepts {
        Accepts::Words(words) => {
            prop_oneof![3 => select(words.clone()).prop_map(Value::from), 1 => any].boxed()
        }
        _ => any.boxed(),
    }
}

/// Some of the settings of an instrument or an effect. One with a dot in its name goes into a group.
fn settings(listed: &Settings) -> BoxedStrategy<Value> {
    if listed.is_empty() {
        return Just(json!({ "wobble": 1 })).boxed();
    }
    let one = select(listed.clone()).prop_flat_map(|(path, listed)| {
        setting(&listed).prop_map(move |value| (path.clone(), value))
    });
    vec(one, 0..8)
        .prop_map(|all| {
            all.into_iter()
                .fold(json!({}), |mut settings, (path, value)| {
                    let place = path
                        .split('.')
                        .fold(&mut settings, |group, name| &mut group[name]);
                    *place = value;
                    settings
                })
        })
        .boxed()
}

fn named(all: &[(&'static str, Settings)]) -> impl Strategy<Value = (&'static str, Settings)> {
    select(all.to_vec())
}

fn note(listed: &Settings) -> impl Strategy<Value = Value> + use<> {
    (
        number(),
        number().prop_filter("above 0", |hz| *hz > 0.0),
        number(),
        any::<bool>(),
        any::<bool>(),
        (number(), -1.0..=1.0, number()),
        prop_oneof![2 => Just(json!({})), 1 => settings(listed)],
    )
        .prop_map(|(beat, frequency, seconds, accent, slide, (level, pan, filter), params)| {
            json!({
                "beat": beat, "frequency": frequency, "seconds": seconds, "accent": accent, "slide": slide,
                "level": level, "pan": pan, "filter": filter, "params": params
            })
        })
}

fn duck() -> impl Strategy<Value = Value> {
    let sources = vec(select(&["track-0", "track-1", "track-2", "gone"][..]), 0..3);
    (sources, 0.0..=1.0, number(), number(), any::<bool>()).prop_map(
        |(sources, amount, attack, release, rises)| {
            json!({ "sources": sources, "amount": amount, "attack": attack, "release": release, "rises": rises })
        },
    )
}

fn movement() -> impl Strategy<Value = Value> {
    let shapes = select(&["sine", "triangle", "square", "sawtooth"][..]);
    let wave = (shapes, 0.0..=1.0, number()).prop_map(
        |(shape, phase, turns)| json!({ "shape": shape, "phase": phase, "turns": turns }),
    );
    let curve = vec(0.0..=1.0, 2..5).prop_map(|points| json!({ "points": points }));
    (
        select(
            &[
                "level", "pan", "pitch", "filter", "resonance", "index", "detune", "drive",
            ][..],
        ),
        (-1e9..1e9, -1e9..1e9),
        prop_oneof![wave, curve],
    )
        .prop_map(|(setting, (low, high), source)| {
            json!({ "setting": setting, "low": low, "high": high, "source": source })
        })
}

fn track() -> impl Strategy<Value = Value> {
    let effect = named(&EFFECTS).prop_flat_map(|(effect, listed)| {
        settings(&listed).prop_map(move |params| json!({ "effect": effect, "params": params }))
    });
    let played = named(&INSTRUMENTS).prop_flat_map(|(instrument, listed)| {
        (
            Just(instrument),
            settings(&listed),
            vec(note(&listed), 0..6),
        )
    });
    (
        played,
        vec(effect, 0..3),
        (number(), -1.0..=1.0),
        (0.0..=1.0, 0.0..=1.0),
        (
            proptest::option::of(select(&["a", "b"][..])),
            proptest::option::of(duck()),
            vec(movement(), 0..4),
        ),
        (proptest::option::of(0_usize..5), vec((0_usize..5, 0.0..=1.0), 0..6)),
    )
        .prop_map(|((instrument, params, notes), effects, (gain, pan), (from, to), (choke, duck, movement), (out, sends))| {
            let mut track = json!({
                "id": "", "instrument": instrument, "muted": false, "params": params, "effects": effects,
                "notes": notes, "gain": gain, "pan": pan, "fade": { "from": from, "to": to }
            });
            if instrument == "sample" {
                track["params"]["path"] = json!("noise.wav");
            }
            track["movement"] = json!(movement);
            if let Some(duck) = duck {
                track["duck"] = duck;
            }
            // Also to tracks that are no bus, that come before it, or that are not there.
            if let Some(out) = out {
                track["out"] = json!(format!("track-{out}"));
            }
            track["sends"] = sends
                .iter()
                .map(|(to, amount)| json!({ "to": format!("track-{to}"), "amount": amount }))
                .collect();
            if let Some(choke) = choke {
                track["chokeGroup"] = json!(choke);
            }
            track
        })
}

fn plan(number: u64) -> impl Strategy<Value = Value> {
    (vec(track(), 0..5), 300.0..1_000.0, 1_u64..3, any::<i64>()).prop_map(
        move |(mut tracks, bpm, beats, seed)| {
            for (index, track) in tracks.iter_mut().enumerate() {
                track["id"] = json!(format!("track-{index}"));
            }
            json!({ "version": 1, "bar": number, "bpm": bpm, "beatsPerBar": beats, "seed": seed, "tracks": tracks })
        },
    )
}

fn bar(plan: &Value) -> Box<Bar> {
    let plan = score_plan::read_plan(&plan.to_string()).expect("a valid plan");
    prepare(&plan, RATE, &SOUNDS).expect("a playable plan").bar
}

/// Changes to the second bar as soon as it is due, then repeats it.
fn play(first: &Value, second: &Value) -> Vec<[f32; 2]> {
    let start = (Engine::new(bar(first), RATE), Some(bar(second)));
    (0..FRAMES)
        .scan(Some(start), |state, _| {
            let (engine, waiting) = state.take()?;
            let (engine, waiting) = if engine.at_bar_line() && waiting.is_some() {
                (engine.next_bar(waiting).0, None)
            } else {
                (engine, waiting)
            };
            let (frame, engine) = engine.step();
            *state = Some((engine, waiting));
            Some(frame)
        })
        .collect()
}

proptest! {
    #[test]
    fn every_sample_is_a_number_between_minus_one_and_one(first in plan(0), second in plan(1)) {
        let frames = play(&first, &second);
        let bad = frames
            .iter()
            .position(|frame| frame.iter().any(|x| !x.is_finite() || x.abs() > 1.0));
        prop_assert_eq!(bad.map(|place| (place, frames[place])), None);
    }

    #[test]
    fn the_same_bars_always_give_the_same_sound(first in plan(0), second in plan(1)) {
        prop_assert!(play(&first, &second) == play(&first, &second));
    }

    #[test]
    fn a_silent_mix_is_silent(plan in plan(0)) {
        let mut silent = plan;
        for track in silent["tracks"].as_array_mut().expect("tracks") {
            track["gain"] = json!(0);
        }
        prop_assert!(play(&silent, &silent).iter().all(|frame| *frame == [0.0; 2]));
    }
}
