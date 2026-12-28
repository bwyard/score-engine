//! A sound that goes from side to side.

use crate::glide::{Fade, Pace};
use crate::sweep::{Clock, FASTEST, turn};
use crate::{Frame, clean, mix, playable, within};
use prime_osc::{lfo_sine, lfo_triangle};
use std::f32::consts::{FRAC_PI_4, SQRT_2};

/// How loud a sound is on the left and on the right when it stands at a place, from -1 for left over 0 for the middle
/// to 1 for right. It keeps its power as it moves, and in the middle it stays as it is. A place that is not a number counts
/// as the middle.
///
/// ```
/// use score_effects::pan;
///
/// assert_eq!(pan(0.0), [1.0, 1.0]);
/// let [left, right] = pan(1.0);
/// assert!(left.abs() < 1e-6 && (right - 2.0_f32.sqrt()).abs() < 1e-6);
/// ```
#[must_use]
pub fn pan(place: f32) -> Frame {
    if place == 0.0 || place.is_nan() {
        return [1.0, 1.0];
    }
    let angle = (place.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    [angle.cos(), angle.sin()].map(|side| side * SQRT_2)
}

/// How the sound goes from one side to the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sway {
    /// Slower near the sides.
    #[default]
    Sine,
    /// Always as fast.
    Triangle,
}

/// How the sound moves. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPanSettings {
    /// How much of the sound moves, from 0 for none of it to 1 for all of it.
    pub amount: f32,
    /// How often it goes to both sides and back in a second, from 0 to 50.
    pub rate: f32,
    /// How far it goes, from 0 for nowhere to 1 for all the way.
    pub depth: f32,
    /// The way it goes. Another one fades in over 50 ms.
    pub sway: Sway,
}

impl Default for AutoPanSettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            rate: 1.0,
            depth: 0.5,
            sway: Sway::Sine,
        }
    }
}

/// How fast it moves, and in which way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Movement {
    rate: f32,
    sway: Sway,
}

impl Movement {
    fn of(settings: AutoPanSettings) -> Self {
        Self {
            rate: within(settings.rate, 0.0, FASTEST),
            sway: settings.sway,
        }
    }

    /// From -1 to 1, this far into the turn.
    fn place(self, turn: f32) -> f32 {
        match self.sway {
            Sway::Sine => lfo_sine(turn),
            Sway::Triangle => lfo_triangle(turn),
        }
    }
}

/// Moves the whole sound from side to side. What is only on one side gets louder and softer, and does not go to the
/// other.
#[derive(Clone, Debug)]
pub struct AutoPan {
    clock: Clock,
    sample_rate: f32,
    pace: Pace,
    amount: f32,
    depth: f32,
    movement: Fade<Movement>,
}

impl AutoPan {
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: AutoPanSettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let movement = Movement::of(settings);
        Self {
            clock: Clock::at(movement.rate),
            sample_rate,
            pace: Pace::at(sample_rate),
            amount: within(settings.amount, 0.0, 1.0),
            depth: within(settings.depth, 0.0, 1.0),
            movement: Fade::still(movement),
        }
    }

    /// Take these settings at once, without gliding. While something is heard, that can click.
    ///
    /// Settings only glide while `step` is called.
    pub fn jump_to(&mut self, settings: AutoPanSettings) {
        let movement = Movement::of(settings);
        self.clock.rate = movement.rate;
        self.amount = within(settings.amount, 0.0, 1.0);
        self.depth = within(settings.depth, 0.0, 1.0);
        self.movement = Fade::still(movement);
    }

    /// The clock of [`AutoPan::step`] starts over, in the middle. It keeps no sound. While something is heard, that can
    /// click.
    pub fn silence(&mut self) {
        self.clock.place = 0.0;
    }

    /// The next frame. It moves by a clock of its own, so `rate` can be turned at any time.
    pub fn step(&mut self, input: Frame, settings: AutoPanSettings) -> Frame {
        let wanted = Movement::of(settings);
        self.movement.toward(wanted, self.pace);
        let turn = self.clock.tick(wanted.rate, self.pace, self.sample_rate);
        let places = self.movement.map(|movement| movement.place(turn));
        self.play(input, settings, places)
    }

    /// The next frame at a moment of a song: the same time gives the same place.
    ///
    /// `seconds` has to be exact and new for every frame, not for every block. Work it out from the number of samples
    /// so far, in `f64`. A jump in time clicks. A new `rate` changes the place, and more so the later it is, which
    /// fades over 50 ms. To turn `rate` by hand, use [`AutoPan::step`].
    pub fn step_at(&mut self, input: Frame, settings: AutoPanSettings, seconds: f64) -> Frame {
        self.movement.toward(Movement::of(settings), self.pace);
        let places = self
            .movement
            .map(|movement| movement.place(turn(seconds, movement.rate)));
        self.play(input, settings, places)
    }

    fn play(&mut self, input: Frame, settings: AutoPanSettings, places: Fade<f32>) -> Frame {
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        self.depth = self
            .pace
            .toward(self.depth, within(settings.depth, 0.0, 1.0));
        let [left, right] = clean(input);
        let [a, b] = places.hear_frame(|place| pan(self.depth * place));
        mix([left, right], [left * a, right * b], self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_sweep, sharpest_turn, sound};

    const FAR: AutoPanSettings = AutoPanSettings {
        amount: 1.0,
        rate: 1.0,
        depth: 1.0,
        sway: Sway::Sine,
    };

    fn assert_near([left, right]: Frame, expected: Frame) {
        assert!(
            (left - expected[0]).abs() < 1e-3 && (right - expected[1]).abs() < 1e-3,
            "{left}, {right} is not {expected:?}"
        );
    }

    #[test]
    fn a_place_keeps_the_power_of_the_sound() {
        for place in [-3.0, -1.0, -0.4, 0.0, 0.2, 1.0] {
            let [left, right] = pan(place);
            assert!((left * left + right * right - 2.0).abs() < 1e-5, "{place}");
        }
        assert_near(pan(-1.0), [SQRT_2, 0.0]);
        assert_eq!(pan(f32::NAN), [1.0, 1.0]);
    }

    #[test]
    fn it_goes_from_side_to_side_with_the_time() {
        let fast = AutoPanSettings { rate: 2.0, ..FAR };
        let half = AutoPanSettings { depth: 0.5, ..FAR };
        let straight = AutoPanSettings {
            sway: Sway::Triangle,
            ..FAR
        };
        for (settings, seconds, expected) in [
            (FAR, 0.0, [1.0, 1.0]),
            (FAR, 0.25, [0.0, SQRT_2]),
            (FAR, 0.75, [SQRT_2, 0.0]),
            (FAR, 100.25, [0.0, SQRT_2]),
            (fast, 0.125, [0.0, SQRT_2]),
            (half, 0.25, pan(0.5)),
        ] {
            let heard = AutoPan::new(settings, RATE).step_at([1.0; 2], settings, seconds);
            assert_near(heard, expected);
        }
        // A straight line covers the same way in every part of the time between two sides.
        let place = |seconds: f64| {
            let [left, right] = AutoPan::new(straight, RATE).step_at([1.0; 2], straight, seconds);
            right.atan2(left) / FRAC_PI_4 - 1.0
        };
        let (start, middle, end) = (place(0.30), place(0.45), place(0.60));
        assert!(((middle - start) - (end - middle)).abs() < 1e-3);
        assert!((start - middle).abs() > 0.5);
    }

    #[test]
    fn its_own_clock_goes_as_fast_as_the_time() {
        let (mut by_hand, mut in_song) = (AutoPan::new(FAR, RATE), AutoPan::new(FAR, RATE));
        for (n, input) in sound(48_000) {
            let seconds = f64::from(n) / f64::from(RATE);
            let (a, b) = (
                by_hand.step(input, FAR),
                in_song.step_at(input, FAR, seconds),
            );
            assert_near(a, b);
        }
        by_hand.silence();
        assert_near(by_hand.step([1.0; 2], FAR), [1.0; 2]);
    }

    #[test]
    fn at_an_amount_or_a_depth_of_0_the_sound_stays_as_it_is() {
        let off = AutoPanSettings { amount: 0.0, ..FAR };
        let still = AutoPanSettings { depth: 0.0, ..FAR };
        for settings in [off, still] {
            let mut panner = AutoPan::new(settings, RATE);
            for (_, input) in sound(20_000) {
                assert_eq!(panner.step(input, settings), input);
            }
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        let turned = [
            AutoPanSettings { amount: 0.0, ..FAR },
            AutoPanSettings { depth: 0.0, ..FAR },
            AutoPanSettings { rate: 7.0, ..FAR },
            AutoPanSettings {
                sway: Sway::Triangle,
                ..FAR
            },
        ];
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (from, to) in turned.into_iter().flat_map(|to| [(FAR, to), (to, FAR)]) {
                let mut by_hand = AutoPan::new(from, rate);
                let mut in_song = AutoPan::new(from, rate);
                let choose = |is_turned: bool| if is_turned { to } else { from };
                let bends = [
                    sharpest_turn(rate, |input, is_turned, _| {
                        by_hand.step(input, choose(is_turned))
                    }),
                    sharpest_sweep(rate, |input, is_turned, _, seconds| {
                        in_song.step_at(input, choose(is_turned), seconds)
                    }),
                ];
                for bend in bends {
                    assert!(bend < 2.0, "{bend} at {rate}: {from:?} to {to:?}");
                }
            }
        }
    }

    #[test]
    fn a_turned_setting_arrives_and_a_jump_is_there_at_once() {
        for to in [
            AutoPanSettings { amount: 0.5, ..FAR },
            AutoPanSettings { depth: 0.3, ..FAR },
            AutoPanSettings { rate: 3.0, ..FAR },
            AutoPanSettings {
                sway: Sway::Triangle,
                ..FAR
            },
        ] {
            let mut turned = AutoPan::new(FAR, RATE);
            for (_, input) in sound(48_000) {
                turned.step(input, to);
            }
            turned.silence();
            let mut jumped = AutoPan::new(FAR, RATE);
            jumped.jump_to(to);
            let mut fresh = AutoPan::new(to, RATE);
            for (_, input) in sound(20_000) {
                let expected = fresh.step(input, to);
                assert_eq!(turned.step(input, to), expected, "{to:?}");
                assert_eq!(jumped.step(input, to), expected, "{to:?}");
            }
        }
    }

    #[test]
    fn it_stays_finite_with_any_sound_any_settings_and_any_time() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = AutoPanSettings {
                amount: wild,
                rate: wild,
                depth: wild,
                sway: Sway::Triangle,
            };
            let mut panner = AutoPan::new(FAR, RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                assert!(panner.step([x; 2], settings)[0].is_finite());
                let heard = panner.step_at([x; 2], settings, f64::from(wild));
                assert!(heard[1].is_finite());
            }
        }
    }
}
