use super::hihat808::Squares;
use super::strike::Strike;
use super::tuned;
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use prime_signal::{SvfState, svf_step};

/// Pitch and resonance of the filter that takes the low end off, and of the lower band, the middle one, and what is above
/// the highest. The machine has the same three, each with a fade of its own, as in Werner, Abel and Smith (2014). The
/// numbers are fitted to recordings of it.
const THIN: (f32, f32) = (2_630.0, 0.5);
/// The same for the middle band alone, which would otherwise be heard in place of the lower one.
const APART: (f32, f32) = (4_500.0, 0.7);
const LOW: (f32, f32) = (2_990.0, 5.5);
const MIDDLE: (f32, f32) = (6_700.0, 7.0);
const HIGH: (f32, f32) = (9_800.0, 1.7);
const LEVEL: f32 = 12.0;
/// Level of the lower band next to the middle one, and the seconds in which it swells.
const DARK: f32 = 0.22;
const SWELLS: f32 = 0.08;
/// Level of the highest band.
const BRIGHT: f32 = 0.58;
/// Seconds in which the two upper bands lose two thirds, and what stays of each for as long as the lower one.
const HISS_SECONDS: f32 = 0.12;
const STAYS: [f32; 2] = [0.22, 0.13];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cymbal808Settings {
    ring: Strike,
    /// Level of the middle band. The lower one changes twice as much, and the highest not at all.
    dark: f32,
}

impl Cymbal808Settings {
    pub fn read(params: Params) -> Self {
        let brightness = params.number_or("brightness", 0.0..=1.0, 0.5);
        Self {
            ring: Strike {
                attack: 0.0005,
                hold: 0.0,
                length: params.seconds_or("decay", 2.2),
                bend: 1.0,
            },
            dark: 1.0 - 0.47 * brightness * brightness,
        }
    }
}

/// The six squares of the hats through three bands that fade apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cymbal808 {
    settings: Cymbal808Settings,
    age: u32,
    squares: Squares,
    filters: [SvfState; 5],
}

impl Cymbal808 {
    pub fn start(settings: Cymbal808Settings) -> Self {
        Self {
            settings,
            age: 0,
            squares: Squares::start(),
            filters: [SvfState::REST; 5],
        }
    }

    #[inline]
    pub fn step(self, sample_rate: f32, motion: Motion) -> (f32, Option<Self>) {
        let Cymbal808Settings { ring, dark } = self.settings;
        let age = approximate(self.age) / sample_rate;
        let (metal, squares) = self.squares.step(sample_rate, motion);
        let [thin, low, apart, middle, high] = self.filters;
        let through = |state, sound, (hz, q): (f32, f32)| {
            svf_step(state, sound, tuned(hz, motion), q, sample_rate)
        };
        let (thinned, thin) = through(thin, metal, THIN);
        let (below, low) = through(low, thinned.high, LOW);
        let (parted, apart) = through(apart, thinned.high, APART);
        let (around, middle) = through(middle, parted.high, MIDDLE);
        let (above, high) = through(high, thinned.high, HIGH);
        let long = ring.level(age);
        let struck = (-age / HISS_SECONDS).exp();
        let [around, above] = [around.band / MIDDLE.1, above.high / HIGH.1];
        let [middle_level, high_level] = STAYS.map(|stays| long * (struck + stays * long));
        let swell = (age / SWELLS).min(1.0);
        let sound = LEVEL
            * (DARK * dark * dark * swell * long * below.band / LOW.1
                + dark * middle_level * around
                + BRIGHT * high_level * above);
        let next = Self {
            settings: self.settings,
            age: self.age.saturating_add(1),
            squares,
            filters: [thin, low, apart, middle, high],
        };
        (sound, (!ring.is_over(age)).then_some(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An octave down at half the sample rate, every wave and filter is where it was, sample by sample.
    #[test]
    fn all_of_a_cymbal_is_tuned() {
        const RATE: f32 = 48_000.0;
        // Fades are in seconds, so it starts once the hit is over and the rest has all but stopped fading.
        const LATER: usize = 60_000;
        let heard = |rate: f32, pitch: f32| -> Vec<f32> {
            let motion = Motion {
                pitch,
                ..Motion::STILL
            };
            let settings = Cymbal808Settings {
                ring: Strike {
                    attack: 0.0,
                    hold: 0.0,
                    length: 1e6,
                    bend: 1.0,
                },
                dark: 1.0,
            };
            let first = Some(Cymbal808::start(settings));
            std::iter::successors(Some((0.0, first)), |(_, cymbal)| {
                cymbal.map(|cymbal| cymbal.step(rate, motion))
            })
            .skip(LATER)
            .take(2_000)
            .map(|(sound, _)| sound)
            .collect()
        };
        let (usual, low) = (heard(RATE, 1.0), heard(RATE / 2.0, 0.5));
        let most = usual.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
        assert!(most > 0.1, "{most}");
        for (usual, low) in usual.iter().zip(&low) {
            assert!((usual - low).abs() < 0.02 * most, "{usual} and {low}");
        }
    }
}
