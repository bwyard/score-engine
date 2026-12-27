//! A speaker that turns, as in the cabinet of an electric organ.

use crate::glide::{Fade, Pace, has_arrived};
use crate::sweep::turn;
use crate::{Frame, Past, clean, heard, mix, narrow, playable, samples, within};
use prime_osc::lfo_cosine;
use std::f32::consts::PI;

/// What is above this many hertz goes to the horn, and what is below to the drum.
const SPLIT: f32 = 800.0;
/// Turns a second of the horn and of the drum, slow and fast.
const HORN: (f32, f32) = (0.8, 6.67);
const DRUM: (f32, f32) = (0.67, 5.7);
/// Seconds in which each covers two thirds of the way to another speed. The drum is heavier.
const HORN_STARTS: f32 = 0.35;
const DRUM_STARTS: f32 = 1.7;
/// Seconds that sound takes from the mouth of the horn to the middle: 19 cm.
const ARM: f32 = 0.19 / 343.0;
/// Hertz up to which the horn is heard when it points away.
const DULL: f32 = 2_000.0;
/// How much softer each is at full depth when it points away.
const HORN_FADES: f32 = 0.8;
const DRUM_FADES: f32 = 0.6;

/// How the speaker sounds. A value out of its range counts as the nearest one within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotarySettings {
    /// How much is heard of the speaker, from 0 for none to 1 for nothing else.
    pub amount: f32,
    /// How fast it turns, from 0 for slow, 48 turns of the horn in a minute, to 1 for fast, which is 400.
    pub speed: f32,
    /// How much softer and duller it gets when it points away, from 0 to 1.
    pub depth: f32,
}

impl Default for RotarySettings {
    fn default() -> Self {
        Self {
            amount: 1.0,
            speed: 1.0,
            depth: 0.5,
        }
    }
}

/// How far into its turn each part is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Places {
    horn: f32,
    drum: f32,
}

/// One part, turning by itself.
#[derive(Clone, Copy, Debug)]
struct Wheel {
    /// Turns a second.
    rate: f32,
    place: f64,
}

impl Wheel {
    fn tick(&mut self, wanted: f32, starts: f32, sample_rate: f32) -> f32 {
        self.rate += (wanted - self.rate) / (starts * sample_rate).max(1.0);
        let now = narrow(self.place);
        self.place = (self.place + f64::from(self.rate) / f64::from(sample_rate)).fract();
        now
    }
}

/// Turns a second at this speed. Halfway is as many times faster than slow as fast is than halfway.
fn rate((slow, fast): (f32, f32), speed: f32) -> f32 {
    slow * (fast / slow).powf(speed)
}

/// How much it points at the listener, from 0 to 1.
fn facing(turn: f32) -> f32 {
    f32::midpoint(1.0, lfo_cosine(turn.fract()))
}

/// How loud a part is that points this much at the listener. Over a whole turn it has the power that comes in.
fn level(facing: f32, fades: f32) -> f32 {
    (1.0 - fades * (1.0 - facing)) / (1.0 - fades + 0.375 * fades * fades).sqrt()
}

/// What is left of the sound below a pitch. Taking that away from the sound leaves all of the highs.
#[derive(Clone, Copy, Debug, Default)]
struct Below(f32);

impl Below {
    fn step(&mut self, input: f32, part: f32) -> f32 {
        let way = part * (input - self.0);
        let low = self.0 + way;
        self.0 = heard(low + way);
        low
    }
}

/// A horn for the highs and a drum for the lows, both turning. The pitch of the horn goes up while its mouth comes
/// closer and down while it goes away. The drum only gets louder and softer. It hears both sides as one, and is heard
/// from two places a quarter of a turn apart.
#[derive(Clone, Debug)]
pub struct Rotary {
    /// The horn as it sounds from the front, and from behind.
    past: Past<Frame>,
    sample_rate: f32,
    pace: Pace,
    /// Which part of the way to the split, and to the dull horn, one sample goes.
    split: f32,
    dull: f32,
    lows: [Below; 2],
    highs: [Below; 2],
    behind: Below,
    horn: Wheel,
    drum: Wheel,
    amount: f32,
    depth: f32,
    speed: Fade<f32>,
}

impl Rotary {
    /// The longest it looks back, in seconds.
    pub const REACH: f32 = 2.0 * ARM;

    /// Silence, with all the memory it will need.
    ///
    /// The sample rate can be 1,000 to 768,000. One outside counts as the nearest of those.
    #[must_use]
    pub fn new(settings: RotarySettings, sample_rate: f32) -> Self {
        let sample_rate = playable(sample_rate);
        let part = |hz: f32| {
            let opening = (PI * (hz / sample_rate).min(0.49)).tan();
            opening / (1.0 + opening)
        };
        let still = Wheel {
            rate: 0.0,
            place: 0.0,
        };
        let mut new = Self {
            // One for the value on the other side of a place between two samples, and one for rounding.
            past: Past::silent(samples(Self::REACH, sample_rate) + 3),
            sample_rate,
            pace: Pace::at(sample_rate),
            split: part(SPLIT),
            dull: part(DULL),
            lows: Default::default(),
            highs: Default::default(),
            behind: Below::default(),
            horn: still,
            drum: still,
            amount: 0.0,
            depth: 0.0,
            speed: Fade::still(0.0),
        };
        new.jump_to(settings);
        new
    }

    /// Take these settings at once, without gliding, and turn at that speed. While something is heard, that clicks.
    ///
    /// Settings only glide while `step` is called. A program that stops calling it during silence calls this instead,
    /// or the next sound begins with the old settings.
    pub fn jump_to(&mut self, settings: RotarySettings) {
        let speed = within(settings.speed, 0.0, 1.0);
        self.amount = within(settings.amount, 0.0, 1.0);
        self.depth = within(settings.depth, 0.0, 1.0);
        self.speed = Fade::still(speed);
        self.horn.rate = rate(HORN, speed);
        self.drum.rate = rate(DRUM, speed);
    }

    /// Forget all sound, which is as quick as a step. While something is heard, that clicks. The horn and the drum of
    /// [`Rotary::step`] point at the listener again.
    ///
    /// Settings still glide. Call `jump_to` too for a fresh start.
    pub fn silence(&mut self) {
        self.past.silence();
        self.lows = Default::default();
        self.highs = Default::default();
        self.behind = Below::default();
        self.horn.place = 0.0;
        self.drum.place = 0.0;
    }

    /// The next frame. A new `speed` is reached as in a real one: the horn takes about a second, and the drum about
    /// five.
    pub fn step(&mut self, input: Frame, settings: RotarySettings) -> Frame {
        let speed = within(settings.speed, 0.0, 1.0);
        let places = Places {
            horn: self
                .horn
                .tick(rate(HORN, speed), HORN_STARTS, self.sample_rate),
            drum: self
                .drum
                .tick(rate(DRUM, speed), DRUM_STARTS, self.sample_rate),
        };
        self.play(input, settings, Fade::still(places))
    }

    /// The next frame at a moment of a song: the same time gives the same place in the turn.
    ///
    /// `seconds` has to be exact and new for every frame, not for every block. Work it out from the number of samples
    /// so far, in `f64`. A jump in time clicks. A new `speed` is there after 50 ms, because what came before cannot
    /// count. To let it run up by hand, use [`Rotary::step`].
    pub fn step_at(&mut self, input: Frame, settings: RotarySettings, seconds: f64) -> Frame {
        self.speed
            .toward(within(settings.speed, 0.0, 1.0), self.pace);
        let places = self.speed.map(|speed| Places {
            horn: turn(seconds, rate(HORN, speed)),
            drum: turn(seconds, rate(DRUM, speed)),
        });
        self.play(input, settings, places)
    }

    fn play(&mut self, input: Frame, settings: RotarySettings, places: Fade<Places>) -> Frame {
        self.amount = self
            .pace
            .toward(self.amount, within(settings.amount, 0.0, 1.0));
        self.depth = self
            .pace
            .toward(self.depth, within(settings.depth, 0.0, 1.0));
        let input = clean(input);
        let sound = f32::midpoint(input[0], input[1]);

        // Two gentle filters each way, whose sum is as loud at every pitch.
        let [first, second] = &mut self.lows;
        let half = first.step(sound, self.split);
        let low = second.step(half, self.split);
        let [first, second] = &mut self.highs;
        let half = sound - first.step(sound, self.split);
        let high = second.step(half, self.split) - half;
        self.past.append([high, self.behind.step(high, self.dull)]);

        if has_arrived(self.amount, 0.0) {
            return input;
        }
        let turned = places.hear_frame(|places| {
            [0.0, 0.25].map(|side| self.from(places.horn + side, places.drum + side, low))
        });
        mix(input, turned, self.amount)
    }

    /// What is heard from one place.
    fn from(&self, horn: f32, drum: f32, low: f32) -> f32 {
        let front = facing(horn);
        let late = Self::REACH * (1.0 - front) * self.sample_rate;
        // The last value added is one sample ago.
        let [bright, dull] = self.past.between(1.0 + late);
        let away = self.depth * (1.0 - front);
        let high = bright + (dull - bright) * away;
        high * level(front, HORN_FADES * self.depth)
            + low * level(facing(drum), DRUM_FADES * self.depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{RATE, sharpest_sweep, sharpest_turn, sound};
    use std::f32::consts::TAU;

    const FAST: RotarySettings = RotarySettings {
        amount: 1.0,
        speed: 1.0,
        depth: 1.0,
    };
    const OFF: RotarySettings = RotarySettings {
        amount: 0.0,
        ..FAST
    };

    /// Four seconds of a sine through it, after one to settle. Left and right.
    fn tone(hz: f32, settings: RotarySettings) -> Vec<Frame> {
        let mut rotary = Rotary::new(settings, RATE);
        (0..240_000_u32)
            .map(|n| {
                let seconds = f64::from(n) / f64::from(RATE);
                let sine = (TAU * narrow((seconds * f64::from(hz)).fract())).sin();
                rotary.step_at([sine; 2], settings, seconds)
            })
            .skip(48_000)
            .collect()
    }

    /// The power of every 5 ms, on one side.
    fn powers(heard: &[Frame], side: usize) -> Vec<f32> {
        let power = |part: &[Frame]| part.iter().map(|x| x[side] * x[side]).sum::<f32>() / 240.0;
        heard
            .as_chunks::<240>()
            .0
            .iter()
            .map(|x| power(x))
            .collect()
    }

    /// Times a second that a level comes up through its mean.
    fn swells(levels: &[f32]) -> f32 {
        let mean = levels.iter().sum::<f32>() / 800.0;
        let ups = levels.windows(2).filter(|x| x[0] < mean && x[1] >= mean);
        f32::from(u16::try_from(ups.count()).expect("a few")) / 4.0
    }

    /// The highest and the lowest pitch, in cents from the middle one, from the samples between 40 waves.
    #[expect(clippy::cast_precision_loss, reason = "a few seconds of samples")]
    fn bends(heard: &[Frame], hz: f32) -> [f32; 2] {
        let ups: Vec<f32> = heard
            .windows(2)
            .enumerate()
            .filter(|(_, x)| x[0][0] < 0.0 && x[1][0] >= 0.0)
            .map(|(n, x)| n as f32 + x[0][0] / (x[0][0] - x[1][0]))
            .collect();
        ups.windows(41)
            .map(|x| 1_200.0 * (40.0 * RATE / (x[40] - x[0]) / hz).log2())
            .fold([0.0, 0.0], |[most, least], x| [most.max(x), least.min(x)])
    }

    #[test]
    fn the_horn_turns_400_times_a_minute_and_the_drum_340() {
        for (speed, horn, drum) in [(1.0, 6.67, 5.7), (0.0, 0.8, 0.67)] {
            let settings = RotarySettings { speed, ..FAST };
            for (hz, expected) in [(4_000.0, horn), (100.0, drum)] {
                let found = swells(&powers(&tone(hz, settings), 0));
                assert!((found - expected).abs() < 0.3, "{hz} Hz: {found}");
            }
        }
    }

    /// The mouth of the horn moves at `2π · 0.19 m · 6.67` a second, 2.3% of the speed of sound.
    #[test]
    fn the_pitch_of_the_horn_bends_as_its_speed_says_and_that_of_the_drum_does_not() {
        let still = RotarySettings { depth: 0.0, ..FAST };
        let [up, down] = bends(&tone(5_000.0, still), 5_000.0);
        assert!(
            (37.0..42.0).contains(&up) && (37.0..42.0).contains(&-down),
            "{up} {down}"
        );
        let slow = RotarySettings {
            speed: 0.0,
            ..still
        };
        let [up, down] = bends(&tone(5_000.0, slow), 5_000.0);
        assert!(
            (4.0..6.0).contains(&up) && (4.0..6.0).contains(&-down),
            "{up} {down}"
        );
        let [up, down] = bends(&tone(100.0, still), 100.0);
        assert!(up < 1.0 && down > -1.0, "{up} {down}");
    }

    /// At the split both are heard, and are not in step while the horn is further away. High notes get duller with depth.
    #[test]
    fn it_is_about_as_loud_as_what_comes_in() {
        for (hz, depth, softest) in [
            (60.0, 0.0, -0.5),
            (60.0, 1.0, -0.5),
            (300.0, 0.5, -2.0),
            (800.0, 0.0, -3.5),
            (1_500.0, 0.5, -3.5),
            (5_000.0, 0.0, -1.0),
            (5_000.0, 1.0, -3.5),
        ] {
            let levels = powers(&tone(hz, RotarySettings { depth, ..FAST }), 0);
            let power = levels.iter().sum::<f32>() / 800.0;
            let apart = 10.0 * (power / 0.5).log10();
            assert!(
                (softest..0.5).contains(&apart),
                "{hz} Hz, depth {depth}: {apart} dB"
            );
        }
    }

    #[test]
    fn depth_is_how_much_softer_it_gets_when_it_points_away() {
        let swing = |hz: f32, depth: f32| {
            let levels = powers(&tone(hz, RotarySettings { depth, ..FAST }), 0);
            let [most, least] = levels
                .iter()
                .fold([0.0_f32, f32::MAX], |[a, b], x| [a.max(*x), b.min(*x)]);
            10.0 * (most / least).log10()
        };
        for hz in [100.0, 4_000.0] {
            let [none, half, all] = [0.0, 0.5, 1.0].map(|depth| swing(hz, depth));
            assert!(
                none < 1.0 && half > 3.0 && all > 1.8 * half,
                "{hz}: {none} {half} {all}"
            );
        }
    }

    #[test]
    fn the_right_side_is_a_quarter_of_a_turn_ahead() {
        // A quarter of a turn of the drum is 44 ms, and one of the horn 37.
        for (hz, expected) in [(100.0, 8..=10), (4_000.0, 7..=8)] {
            let heard = tone(hz, FAST);
            let (left, right) = (powers(&heard, 0), powers(&heard, 1));
            let alike = |lag: usize| -> f32 {
                left.iter()
                    .skip(lag)
                    .zip(&right)
                    .map(|(a, b)| a * b)
                    .sum::<f32>()
                    / f32::from(u16::try_from(800 - lag).expect("a few"))
            };
            let best = (0..30).max_by(|a, b| alike(*a).total_cmp(&alike(*b)));
            assert!(
                best.is_some_and(|lag| expected.contains(&lag)),
                "{hz} Hz: {best:?}"
            );
        }
    }

    /// From behind, sound goes 38 cm further than from the front: 53.2 samples.
    #[test]
    fn the_horn_is_heard_later_from_behind() {
        let even = RotarySettings { depth: 0.0, ..FAST };
        let mut rotary = Rotary::new(even, RATE);
        let mut loudest = |horn: f32| {
            rotary.silence();
            (0..100_u8)
                .map(|n| {
                    rotary.step_at([f32::from(u8::from(n == 0)); 2], even, 0.0);
                    (n, rotary.from(horn, 0.0, 0.0).abs())
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(n, _)| n)
        };
        assert_eq!([loudest(0.0), loudest(0.5)], [Some(0), Some(53)]);
    }

    #[test]
    fn by_hand_the_horn_is_up_to_speed_in_a_second_and_the_drum_in_five() {
        let slow = RotarySettings { speed: 0.0, ..FAST };
        let mut rotary = Rotary::new(slow, RATE);
        let mut rates = |seconds: u32| {
            for _ in 0..seconds * 48_000 {
                rotary.step([0.0; 2], FAST);
            }
            [rotary.horn.rate, rotary.drum.rate]
        };
        let [horn, drum] = rates(1);
        assert!(horn > 6.0 && (2.0..4.0).contains(&drum), "{horn} {drum}");
        let [horn, drum] = rates(4);
        assert!(horn > 6.6 && drum > 5.3, "{horn} {drum}");
    }

    #[test]
    fn by_hand_at_one_speed_it_sounds_as_in_a_song() {
        let (mut hand, mut song) = (Rotary::new(FAST, RATE), Rotary::new(FAST, RATE));
        for (n, input) in sound(96_000) {
            let found = hand.step(input, FAST);
            let expected = song.step_at(input, FAST, f64::from(n) / f64::from(RATE));
            assert!(
                (0..2).all(|side| (found[side] - expected[side]).abs() < 1e-3),
                "{n}: {found:?} {expected:?}"
            );
        }
    }

    #[test]
    fn the_amount_goes_from_the_sound_to_the_speaker() {
        let mut off = Rotary::new(OFF, RATE);
        for (_, input) in sound(2_000) {
            assert_eq!(off.step_at(input, OFF, 0.1), input);
        }
        let half = RotarySettings {
            amount: 0.5,
            ..FAST
        };
        let (mut some, mut all) = (Rotary::new(half, RATE), Rotary::new(FAST, RATE));
        for (_, input) in sound(2_000) {
            let expected = mix(input, all.step_at(input, FAST, 0.1), 0.5);
            assert_eq!(some.step_at(input, half, 0.1), expected);
        }
    }

    #[test]
    fn it_sounds_the_same_at_the_same_time_whatever_came_before() {
        let other = RotarySettings {
            amount: 0.2,
            speed: 0.3,
            depth: 0.1,
        };
        let (mut turned, mut still) = (Rotary::new(other, RATE), Rotary::new(FAST, RATE));
        for (n, input) in sound(60_000) {
            let seconds = f64::from(n) / f64::from(RATE);
            let asked = if n < 10_000 { other } else { FAST };
            let heard = turned.step_at(input, asked, seconds);
            let expected = still.step_at(input, FAST, seconds);
            assert!(n < 40_000 || heard == expected, "{n}");
        }
    }

    #[test]
    fn nothing_clicks_when_a_setting_is_turned_at_any_rate() {
        for rate in [8_000.0, 48_000.0, 192_000.0] {
            for (still, turned) in [
                (OFF, FAST),
                (FAST, OFF),
                (FAST, RotarySettings { depth: 0.0, ..FAST }),
                (FAST, RotarySettings { speed: 0.0, ..FAST }),
            ] {
                let mut song = Rotary::new(still, rate);
                let bend = sharpest_sweep(rate, |input, is_turned, _, seconds| {
                    song.step_at(input, if is_turned { turned } else { still }, seconds)
                });
                assert!(bend < 2.0, "{still:?} to {turned:?} at {rate}: {bend}");
                let mut hand = Rotary::new(still, rate);
                let bend = sharpest_turn(rate, |input, is_turned, _| {
                    hand.step(input, if is_turned { turned } else { still })
                });
                assert!(
                    bend < 2.0,
                    "{still:?} to {turned:?} by hand at {rate}: {bend}"
                );
            }
        }
    }

    #[test]
    fn it_recovers_from_any_sound_any_setting_and_any_time() {
        for wild in [f32::NAN, f32::INFINITY, -1.0, 1e30] {
            let settings = RotarySettings {
                amount: wild,
                speed: wild,
                depth: wild,
            };
            let mut rotary = Rotary::new(FAST, RATE);
            for x in [f32::NAN, f32::MAX, f32::NEG_INFINITY, 1.0].repeat(5_000) {
                let frames = [
                    rotary.step_at([x; 2], settings, f64::from(wild)),
                    rotary.step([x; 2], settings),
                ];
                assert!(
                    frames.as_flattened().iter().all(|x| x.abs() < 1e7),
                    "{wild}: {frames:?}"
                );
            }
            for _ in 0..48_000 {
                rotary.step_at([0.0; 2], FAST, 0.0);
            }
            assert_eq!(rotary.step_at([0.0; 2], FAST, 0.0), [0.0; 2]);
        }
    }

    #[test]
    fn after_silence_it_is_as_good_as_new() {
        let mut used = Rotary::new(FAST, RATE);
        for (_, input) in sound(30_000) {
            used.step(input, FAST);
        }
        used.silence();
        let mut new = Rotary::new(FAST, RATE);
        for (n, input) in sound(20_000) {
            assert_eq!(used.step(input, FAST), new.step(input, FAST), "{n}");
        }
    }

    #[test]
    fn it_jumps_to_settings_without_a_glide() {
        let far = RotarySettings {
            speed: 0.0,
            depth: 0.0,
            ..OFF
        };
        let mut rotary = Rotary::new(far, RATE);
        rotary.jump_to(FAST);
        let mut other = Rotary::new(FAST, RATE);
        for (_, input) in sound(2_000) {
            assert_eq!(rotary.step(input, FAST), other.step(input, FAST));
        }
    }
}
