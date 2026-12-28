//! The filter that [`Filter`](crate::Filter) and [`Equalizer`](crate::Equalizer) are made of.
//!
//! All kinds are one state-variable filter whose outputs are mixed in other proportions, solved with trapezoidal
//! integration (Andrew Simper, "Solving the continuous SVF equations using trapezoidal integration", 2013).

use crate::{FilterKind, Frame, heard};
use std::f32::consts::{FRAC_1_SQRT_2, PI};

/// Decibels up or down.
pub const MOST_DECIBELS: f32 = 40.0;

/// Square root of a change in level that is given in decibels.
fn boost(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 40.0)
}

/// Where a filter is and how much it does, whatever its kind and the sample rate.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub hz: f32,
    pub q: f32,
    /// Decibels.
    pub gain: f32,
}

/// Charge of the two integrators, for left and right.
pub type Charge = [[f32; 2]; 2];

/// A band of some kind at one sample rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    first: f32,
    second: f32,
    third: f32,
    /// How much of the input, the band-pass and the low-pass is heard.
    shares: [f32; 3],
}

impl Shape {
    pub fn of(kind: FilterKind, Band { hz, q, gain }: Band, sample_rate: f32) -> Self {
        let (q, a) = match kind {
            FilterKind::Peak => (q, boost(gain)),
            FilterKind::LowShelf | FilterKind::HighShelf => (FRAC_1_SQRT_2, boost(gain)),
            _ => (q, 1.0),
        };
        let turn = (PI * (hz / sample_rate).min(0.49)).tan();
        let g = match kind {
            FilterKind::LowShelf => turn / a.sqrt(),
            FilterKind::HighShelf => turn * a.sqrt(),
            _ => turn,
        };
        let k = match kind {
            FilterKind::Peak => 1.0 / (q * a),
            _ => 1.0 / q,
        };
        let first = 1.0 / (1.0 + g * (g + k));
        Self {
            first,
            second: g * first,
            third: g * g * first,
            shares: match kind {
                FilterKind::LowPass => [0.0, 0.0, 1.0],
                FilterKind::HighPass => [1.0, -k, -1.0],
                FilterKind::BandPass => [0.0, k, 0.0],
                FilterKind::Notch => [1.0, -k, 0.0],
                FilterKind::AllPass => [1.0, -2.0 * k, 0.0],
                FilterKind::Peak => [1.0, k * (a * a - 1.0), 0.0],
                FilterKind::LowShelf => [1.0, k * (a - 1.0), a * a - 1.0],
                FilterKind::HighShelf => [a * a, k * (1.0 - a) * a, 1.0 - a * a],
            },
        }
    }

    fn side(self, [band, low]: [f32; 2], input: f32) -> (f32, [f32; 2]) {
        let rest = input - low;
        let through_band = self.first * band + self.second * rest;
        let through_low = low + self.second * band + self.third * rest;
        let [dry, middle, bottom] = self.shares;
        (
            dry * input + middle * through_band + bottom * through_low,
            [2.0 * through_band - band, 2.0 * through_low - low].map(heard),
        )
    }

    pub fn step(self, [left, right]: Charge, [a, b]: Frame) -> (Frame, Charge) {
        let (a, left) = self.side(left, a);
        let (b, right) = self.side(right, b);
        ([a, b], [left, right])
    }
}
