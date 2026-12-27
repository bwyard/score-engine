//! The acid bass through its diodes, played by hand, next to its usual filter.

use crate::common::{RATE, Settings, highs, loudness, named, peak};
use score_voices::{Frame, Instrument, Key, Knobs, LiveNote};

fn bass(filter: &str, settings: Settings) -> Instrument {
    named("bass-303", &[("filterType", filter)], settings)
}

/// `seconds` of a note that is let go halfway.
fn hear(instrument: &Instrument, hz: f32, knobs: Knobs, rate: f32, seconds: f32) -> Vec<Frame> {
    let key = Key {
        hz: Some(hz),
        velocity: 1.0,
        seed: 1,
    };
    let mut note = LiveNote::start(instrument, key, knobs, rate);
    let frames = (seconds * rate) as usize;
    (0..frames)
        .map(|n| {
            if n == frames / 2 {
                note.release();
            }
            note.step()
        })
        .collect()
}

/// A high resonance is pressed, so there they are softer.
#[test]
fn the_diodes_are_about_as_loud_as_the_usual_filter() {
    for hz in [41.2, 110.0, 220.0] {
        for (resonance, softest) in [(0.0, -3.0), (12.0, -3.0), (24.0, -6.0)] {
            let of = |filter: &str| {
                let bass = bass(filter, &[("resonance", resonance)]);
                loudness(&hear(&bass, hz, Knobs::default(), RATE, 0.4))
            };
            let apart = 20.0 * (of("diode") / of("lowpass")).log10();
            assert!(
                (softest..3.0).contains(&apart),
                "{hz} Hz, {resonance}: {apart} dB"
            );
        }
    }
}

#[test]
fn the_filter_knob_and_the_cutoff_open_the_diodes() {
    let of = |cutoff: f32, filter: f32| {
        let bass = bass("diode", &[("cutoff", cutoff)]);
        let knobs = Knobs {
            filter,
            ..Knobs::default()
        };
        highs(&hear(&bass, 55.0, knobs, RATE, 0.4))
    };
    let [closed, usual, open] = [-2.0, 0.0, 2.0].map(|knob| of(400.0, knob));
    assert!(
        1.3 * closed < usual && 1.3 * usual < open,
        "{closed} {usual} {open}"
    );
    assert!(1.3 * of(200.0, 0.0) < of(800.0, 0.0));
}

/// With every mix of the two, which each have too many values for the tests of every instrument.
#[test]
fn the_diodes_always_end_whatever_the_cutoff_and_the_resonance() {
    for resonance in [0.0, 12.0, 30.0] {
        for cutoff in [1.0, 400.0, 20_000.0] {
            let bass = bass("diode", &[("resonance", resonance), ("cutoff", cutoff)]);
            for rate in [1_000.0, 44_100.0, 192_000.0] {
                for hz in [1.0, 55.0, 880.0, 20_000.0] {
                    let sound = hear(&bass, hz, Knobs::default(), rate, 2.0);
                    let end = &sound[sound.len() - sound.len() / 20..];
                    assert!(
                        peak(end) < 1e-3,
                        "{resonance} dB, {cutoff} Hz, {hz} Hz at {rate} goes on"
                    );
                }
            }
        }
    }
}
