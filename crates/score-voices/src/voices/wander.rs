//! A value that wanders by chance.

use super::white_noise;
use prime_osc::lfo_cosine;

/// Goes from one chance value between -1 and 1 to the next without a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wander {
    from: f32,
    to: f32,
    way: f32,
}

impl Wander {
    /// On its way from `from`. Also gives the seed after it.
    pub fn start(from: f32, seed: u32) -> (Self, u32) {
        let (to, seed) = white_noise(seed);
        (Self { from, to, way: 0.0 }, seed)
    }

    pub fn now(self) -> f32 {
        let done = 0.5 - 0.5 * lfo_cosine(self.way / 2.0);
        self.from + (self.to - self.from) * done
    }

    /// `step` is which part of the way to the next value it goes.
    pub fn next(self, step: f32, seed: u32) -> (Self, u32) {
        let way = self.way + step;
        if way < 1.0 {
            return (Self { way, ..self }, seed);
        }
        let (next, seed) = Self::start(self.to, seed);
        (
            Self {
                way: way.fract(),
                ..next
            },
            seed,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_all_over_the_range_without_a_jump() {
        let (start, seed) = Wander::start(0.5, 1);
        assert!((start.now() - 0.5).abs() < 1e-6);
        let path: Vec<f32> = std::iter::successors(Some((start, seed)), |(now, seed)| {
            Some(now.next(0.01, *seed))
        })
        .take(20_000)
        .map(|(now, _)| now.now())
        .collect();
        let least = path.iter().copied().fold(0.0, f32::min);
        let most = path.iter().copied().fold(0.0, f32::max);
        assert!((-1.0..-0.9).contains(&least) && (0.9..=1.0).contains(&most));
        // The steepest place of a half circle over a way of 2.
        let steepest = std::f32::consts::PI * 0.01 + 1e-4;
        let jump = path
            .iter()
            .zip(path.iter().skip(1))
            .fold(0.0_f32, |jump, (a, b)| jump.max((a - b).abs()));
        assert!(jump < steepest, "{jump}");
    }

    #[test]
    fn what_is_left_of_a_step_goes_to_the_next_way() {
        let (start, seed) = Wander::start(0.5, 1);
        let (next, after) = Wander::start(start.to, seed);
        for (step, left) in [(0.5, 0.0), (0.75, 0.5)] {
            let (halfway, same) = start.next(step, seed);
            assert_eq!((halfway, same), (Wander { way: step, ..start }, seed));
            let arrived = halfway.next(step, same);
            assert_eq!(arrived, (Wander { way: left, ..next }, after));
        }
    }
}
