//! A sine that turns by the same angle every sample. Then only its first sample needs a sine, and the others a few products.

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    sine: f32,
    cosine: f32,
    by_sine: f32,
    by_cosine: f32,
}

impl Turning {
    /// From a place in the wave, and how far it goes in a sample, both in turns.
    pub fn from(place: f32, by: f32) -> Self {
        let (sine, cosine) = (place * TAU).sin_cos();
        let (by_sine, by_cosine) = (by * TAU).sin_cos();
        Self {
            sine,
            cosine,
            by_sine,
            by_cosine,
        }
    }

    #[inline]
    pub fn now(self) -> f32 {
        self.sine
    }

    #[inline]
    pub fn next(self) -> Self {
        Self {
            sine: self.sine * self.by_cosine + self.cosine * self.by_sine,
            cosine: self.cosine * self.by_cosine - self.sine * self.by_sine,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_the_sine() {
        let mut wave = Turning::from(0.2, 0.013);
        for n in 0..100_u8 {
            let wanted = (TAU * (0.2 + 0.013 * f32::from(n))).sin();
            assert!((wave.now() - wanted).abs() < 1e-4, "{} at {n}", wave.now());
            wave = wave.next();
        }
    }
}
