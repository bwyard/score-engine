//! The filter of an acid bass: four capacitors with diodes between them, the lowest half as big as the others.
//!
//! No stage is separate from the next one, so all four move together. Without feedback the sound that is left is
//! `1 / (s⁴ + 6.727 s³ + 14.142 s² + 9.514 s + 1)`, as [Tim Stinchcombe](https://www.timstinchcombe.co.uk/index.php?pge=diode)
//! worked out from the circuit.

use std::f32::consts::{PI, SQRT_2};

/// The feedback at which it would ring for ever. It then turns the sound over at `1/√2` of the pace of a stage.
const RINGS: f32 = 17.0;

/// Charge of the four capacitors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Diodes([f32; 4]);

impl Diodes {
    /// The next sample. `q` is how much louder the cutoff is than what is far below it, which stays as loud as it comes in.
    ///
    /// The cutoff rings at its pitch at every sample rate. What goes round in it is pressed softly, so it stays in bounds.
    #[inline]
    pub fn step(self, input: f32, hz: f32, q: f32, sample_rate: f32) -> (f32, Self) {
        // From the least feedback there is to nearly all it takes to ring.
        let feedback = ((RINGS * q - 1.0) / (1.0 + q)).max(0.0);
        let first = SQRT_2 * (PI * (hz / sample_rate).min(0.49)).tan();
        let pace = first / 2.0;
        let around = 1.0 + 2.0 * pace;
        let [was_one, was_two, was_three, was_four] = self.0;

        // Each is `rest + share * the one before it`, from the last to the first.
        let last = (was_four / around, pace / around);
        let above = |charge: f32, (rest, share): (f32, f32)| {
            let whole = around - pace * share;
            ((charge + pace * rest) / whole, pace / whole)
        };
        let third = above(was_three, last);
        let second = above(was_two, third);
        let whole = 1.0 + first - first * second.1;
        let lowest = ((was_one + first * second.0) / whole, first / whole);

        // What comes out if nothing is pressed, and from that what goes in.
        let through = |x: f32, (rest, share): (f32, f32)| rest + share * x;
        let rest = [second, third, last].into_iter().fold(lowest.0, through);
        let share = lowest.1 * second.1 * third.1 * last.1;
        let into = ((input - feedback * rest) / (1.0 + feedback * share)).tanh();

        let one = through(into, lowest);
        let two = through(one, second);
        let three = through(two, third);
        let four = through(three, last);
        let next = [
            (one, was_one),
            (two, was_two),
            (three, was_three),
            (four, was_four),
        ]
        .map(|(now, was)| 2.0 * now - was);
        (four * (1.0 + feedback), Self(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// How loud a soft sine comes out.
    fn response(hz: f32, cutoff: f32, q: f32) -> f32 {
        let turn = |phase: f32| (phase + hz / RATE).fract();
        let phases = std::iter::successors(Some(0.0), |phase| Some(turn(*phase)));
        let (_, sums) = phases.take(96_000).enumerate().fold(
            (Diodes::default(), [0.0_f32; 2]),
            |(filter, [s, c]), (n, phase)| {
                let (sine, cosine) = (TAU * phase).sin_cos();
                let (out, next) = filter.step(0.001 * sine, cutoff, q, RATE);
                let heard = if n < 48_000 { 0.0 } else { out };
                (next, [s + heard * sine, c + heard * cosine])
            },
        );
        sums[0].hypot(sums[1]) / 24.0
    }

    /// The size of `1 / (s⁴ + 6.727 s³ + 14.142 s² + 9.514 s + 1 + k)` next to that at rest.
    fn formula(times: f32, q: f32) -> f32 {
        let feedback = (17.0 * q - 1.0) / (1.0 + q);
        // The formula counts from another pace: it rings where `6.727 s² = 9.514`.
        let s = times * (9.514_f32 / 6.727).sqrt();
        let real = s.powi(4) - 14.142 * s * s + 1.0 + feedback;
        let other = 9.514 * s - 6.727 * s.powi(3);
        (1.0 + feedback) / real.hypot(other)
    }

    #[test]
    fn it_is_the_filter_of_the_circuit() {
        for q in [1.0, 4.0, 16.0] {
            for times in [0.1, 0.25, 0.5, 0.8, 1.0, 1.25, 2.0, 4.0] {
                // Low enough that the sample rate bends nothing.
                let (is, wanted) = (response(500.0 * times, 500.0, q), formula(times, q));
                let apart = 20.0 * (is / wanted).log10();
                assert!(apart.abs() < 0.2, "{q} at {times}: {apart} dB");
            }
        }
    }

    /// Up there the sample rate bends the pitches, the cutoff's too.
    #[test]
    fn it_is_the_same_filter_close_to_the_highest_tone() {
        let bent = |hz: f32| (PI * hz / RATE).tan();
        let cutoff = 12_000.0;
        for q in [1.0, 4.0, 16.0] {
            for hz in [3_000.0, 6_000.0, 12_000.0, 15_000.0] {
                let wanted = formula(bent(hz) / bent(cutoff), q);
                let apart = 20.0 * (response(hz, cutoff, q) / wanted).log10();
                assert!(apart.abs() < 0.2, "{q} at {hz}: {apart} dB");
            }
        }
    }

    #[test]
    fn it_ends_up_taking_away_24_decibels_an_octave() {
        let fall = 20.0 * (response(2_000.0, 50.0, 1.0) / response(1_000.0, 50.0, 1.0)).log10();
        assert!((-26.0..-23.0).contains(&fall), "{fall}");
    }

    #[test]
    fn it_rings_at_the_cutoff_and_never_out_of_bounds() {
        for rate in [8_000.0, RATE, 192_000.0] {
            for hz in [20.0, 500.0, 3_000.0, 20_000.0] {
                let hit = |n: u32| if n < 4 { 100.0 } else { 0.0 };
                let mut filter = Diodes::default();
                for n in 0..48_000 {
                    let (out, next) = filter.step(hit(n), hz, 1_000.0, rate);
                    assert!(out.abs() < 25.0, "{hz} at {rate}: {out}");
                    filter = next;
                }
            }
        }
    }
}
