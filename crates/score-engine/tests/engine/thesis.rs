//! The tests that make "a song is a pure function of time" checkable.

use crate::common::{ROUND, SAMPLE_RATE, assert_same, bar, everything, frames, plan, track};
use score_engine::{Bar, EFFECTS, Engine, Feed, Player, effect_settings, player};
use score_voices::Instrument;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const BAR: usize = 96_000;

/// Offline render of bars 0, 1, 2 …
fn render(bars: u64) -> Vec<[f32; 2]> {
    let start = (Vec::new(), Engine::new(bar(&everything(0)), SAMPLE_RATE));
    (0..bars)
        .fold(start, |(done, engine), number| {
            let engine = if number == 0 {
                engine
            } else {
                engine.next_bar(Some(bar(&everything(number)))).0
            };
            let (new, engine) = frames(engine, BAR);
            ([done, new].concat(), engine)
        })
        .0
}

#[test]
fn the_test_signal_has_every_instrument_and_effect() {
    let all: Vec<Value> = (0..ROUND as u64).map(everything).collect();
    let tracks = || {
        all.iter()
            .filter_map(|bar| bar["tracks"].as_array())
            .flatten()
    };
    for name in Instrument::names() {
        assert!(tracks().any(|track| track["instrument"] == *name), "{name}");
    }
    for name in EFFECTS {
        let mut effects = tracks()
            .filter_map(|track| track["effects"].as_array())
            .flatten();
        assert!(effects.any(|effect| effect["effect"] == name), "{name}");
    }
}

fn in_blocks(player: &mut Player, frames: usize, size: usize) -> Vec<[f32; 2]> {
    let mut output = vec![0.0; frames * 2];
    output
        .chunks_mut(size * 2)
        .for_each(|block| player.fill(block, 2));
    output.chunks(2).map(|pair| [pair[0], pair[1]]).collect()
}

fn queued(bars: u64) -> (Feed, Player) {
    let (mut feed, player) = player(bar(&everything(0)), SAMPLE_RATE);
    (1..bars).for_each(|number| {
        feed.send(bar(&everything(number)))
            .expect("room in the queue");
    });
    (feed, player)
}

#[test]
fn rendering_twice_gives_identical_samples() {
    let first = render(2);
    assert!(first.iter().any(|frame| frame[0].abs() > 0.1));
    assert!(first == render(2));
}

#[test]
fn any_block_size_gives_identical_samples() {
    let expected = render(2);
    for size in [1, 64, 441, 480, 1_024, 200_000] {
        let (_feed, mut player) = queued(2);
        assert!(
            in_blocks(&mut player, 2 * BAR, size) == expected,
            "blocks of {size}"
        );
    }
}

#[test]
fn a_short_render_is_the_exact_start_of_a_longer_one() {
    let long = render(8);
    assert!(render(4) == long[..4 * BAR]);
}

#[test]
fn stopping_and_continuing_matches_an_unbroken_render() {
    let whole = frames(Engine::new(bar(&everything(0)), SAMPLE_RATE), BAR).0;
    for stop in [1, 5_000, 33_333, 60_001] {
        let (before, engine) = frames(Engine::new(bar(&everything(0)), SAMPLE_RATE), stop);
        let saved = engine.clone();
        drop(engine);
        let after = frames(saved, BAR - stop).0;
        assert!([before, after].concat() == whole, "stopped at {stop}");
    }
}

#[test]
fn replaying_the_log_reproduces_a_live_set() {
    let edited = |number| {
        let notes = json!([{ "beat": 0 }, { "beat": 1.5 }]);
        plan(
            number,
            vec![track("kick", "kick909", json!({ "decay": 1.5 }), notes)],
        )
    };
    let mut sent: BTreeMap<u64, Box<Bar>> = BTreeMap::new();
    let first = bar(&everything(0));
    sent.insert(0, first.clone());
    let (mut feed, mut player) = player(first, SAMPLE_RATE);
    let mut deliver = |feed: &mut Feed, bar: Box<Bar>| {
        let revision = feed.send(bar.clone()).expect("room in the queue");
        sent.insert(revision, bar);
    };

    deliver(&mut feed, bar(&everything(1)));
    deliver(&mut feed, bar(&everything(2)));
    let mut live = in_blocks(&mut player, 30_000, 333);
    // An edit during bar 0 replaces the queued bars 1 and 2, and nothing arrives for bar 3.
    deliver(&mut feed, bar(&edited(1)));
    deliver(&mut feed, bar(&edited(2)));
    live.extend(in_blocks(&mut player, 4 * BAR - 30_000, 512));

    let log: Vec<_> = std::iter::from_fn(|| feed.next_played()).collect();
    let summary: Vec<_> = log
        .iter()
        .map(|played| (played.bar, played.revision, played.repeated))
        .collect();
    assert_eq!(summary, [(1, 3, false), (2, 4, false), (3, 4, true)]);

    let replay = log.iter().fold(
        frames(Engine::new(sent[&0].clone(), SAMPLE_RATE), BAR),
        |(done, engine), played| {
            let (engine, _) = engine.next_bar(Some(sent[&played.revision].clone()));
            let (new, engine) = frames(engine, BAR);
            ([done, new].concat(), engine)
        },
    );
    assert!(replay.0 == live);
}

/// A bar in the middle of a song, played from there and after the bars before it. Those are silent, so an echo of them
/// is no difference.
fn assert_same_from_the_middle(what: &str, track: &Value) {
    const FIRST: u64 = 3;
    let at = |number| {
        let mut track = track.clone();
        if number < FIRST {
            track["notes"] = json!([]);
        }
        bar(&plan(number, vec![track]))
    };
    let own = frames(Engine::new(at(FIRST), SAMPLE_RATE), BAR).0;
    let after_the_start = (1..=FIRST).fold(Engine::new(at(0), SAMPLE_RATE), |engine, number| {
        frames(engine, BAR).1.next_bar(Some(at(number))).0
    });
    let whole = frames(after_the_start, BAR).0;
    assert!(
        whole.iter().any(|frame| frame[0].abs() > 1e-3),
        "{what} is silent"
    );
    assert_same(&own, &whole, what);
}

fn a_note() -> Value {
    json!([{ "beat": 0.5, "seconds": 0.6, "frequency": 220 }])
}

#[test]
fn every_effect_is_the_same_in_a_song_that_starts_in_the_middle() {
    for effect in EFFECTS {
        let mut track = track("a", "synth", json!({}), a_note());
        let has_rate = effect_settings(effect)
            .expect("an effect")
            .iter()
            .any(|(name, _)| name == "rate");
        // Not a whole number of turns in a bar, which would hide a clock that starts again.
        let params = if has_rate {
            json!({ "rate": 0.7 })
        } else {
            json!({})
        };
        track["effects"] = json!([{ "effect": effect, "params": params }]);
        assert_same_from_the_middle(effect, &track);
    }
}

#[test]
fn every_instrument_is_the_same_in_a_song_that_starts_in_the_middle() {
    for name in Instrument::names() {
        assert_same_from_the_middle(name, &track("a", name, json!({}), a_note()));
    }
}
