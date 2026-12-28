//! Settings that slide to their new values together.

use crate::glide::{Pace, has_arrived};

/// How the way from one value to another is measured, so that every part of it is heard as equally far. It also keeps
/// the numbers small: a step of a glide would be lost in the rounding of large ones.
#[derive(Clone, Copy, Debug)]
pub enum Scale {
    /// For pitches and other ratios.
    Octaves,
    /// For what is in decibels already.
    Decibels,
}

impl Scale {
    fn place(self, value: f32) -> f32 {
        match self {
            Self::Octaves => value.log2(),
            Self::Decibels => value / 40.0,
        }
    }

    fn value(self, place: f32) -> f32 {
        match self {
            Self::Octaves => place.exp2(),
            Self::Decibels => place * 40.0,
        }
    }
}

/// One setting on its way.
#[derive(Clone, Copy, Debug)]
struct Setting {
    scale: Scale,
    now: f32,
    place: f32,
    /// Goes ahead of the place, which follows it. So a slide begins gently, and not even a large one clicks.
    ahead: f32,
}

impl Setting {
    /// Set off from where it is.
    fn begin(&mut self) {
        self.place = self.scale.place(self.now);
        self.ahead = self.place;
    }

    fn toward(&mut self, wanted: f32, pace: Pace) {
        let aim = self.scale.place(wanted);
        self.ahead = pace.toward(self.ahead, aim);
        self.place = pace.toward(self.place, self.ahead);
        self.now = if has_arrived(self.place, aim) {
            wanted
        } else {
            self.scale.value(self.place)
        };
    }
}

/// Settings on their way.
#[derive(Clone, Copy, Debug)]
pub struct Slide<const N: usize> {
    settings: [Setting; N],
    is_moving: bool,
}

impl<const N: usize> Slide<N> {
    /// Each with its scale and where it is.
    pub fn still(settings: [(Scale, f32); N]) -> Self {
        Self {
            settings: settings.map(|(scale, now)| Setting {
                scale,
                now,
                place: now,
                ahead: now,
            }),
            is_moving: false,
        }
    }

    pub fn now(&self) -> [f32; N] {
        self.settings.map(|setting| setting.now)
    }

    pub fn jump_to(&mut self, wanted: [f32; N]) {
        for (setting, wanted) in self.settings.iter_mut().zip(wanted) {
            setting.now = wanted;
        }
        self.is_moving = false;
    }

    /// One sample closer. True when something moved. At the end each is exactly what is wanted.
    pub fn toward(&mut self, wanted: [f32; N], pace: Pace) -> bool {
        let mut all = self.settings.iter().zip(wanted);
        if all.all(|(setting, wanted)| has_arrived(setting.now, wanted)) {
            self.is_moving = false;
            return false;
        }
        if !self.is_moving {
            self.settings.iter_mut().for_each(Setting::begin);
            self.is_moving = true;
        }
        for (setting, wanted) in self.settings.iter_mut().zip(wanted) {
            setting.toward(wanted, pace.of_two());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::RATE;

    fn samples_until_there(scale: Scale, from: f32, to: f32) -> Option<u32> {
        let mut slide = Slide::still([(scale, from)]);
        (0..200_000).find(|_| !slide.toward([to], Pace::at(RATE)) && slide.now() == [to])
    }

    /// Steps that are lost in rounding would leave it just short of the end.
    #[test]
    fn it_always_arrives() {
        for (scale, from, to) in [
            (Scale::Octaves, 20.0, 20_000.0),
            (Scale::Octaves, 20_000.0, 19_999.0),
            (Scale::Octaves, 0.01, 1_000.0),
            (Scale::Decibels, -120.0, 0.0),
            (Scale::Decibels, 0.0, -119.999),
            (Scale::Decibels, 99.0, 40.0),
        ] {
            for (from, to) in [(from, to), (to, from)] {
                let samples = samples_until_there(scale, from, to);
                assert!(
                    samples.is_some_and(|n| n < 20_000),
                    "{from} to {to}: {samples:?}"
                );
            }
        }
    }

    #[test]
    fn a_pitch_slides_by_equal_intervals() {
        let mut slide = Slide::still([(Scale::Octaves, 100.0)]);
        // 59% of the way after 20 ms, and the way is four octaves.
        for _ in 0..960 {
            slide.toward([1_600.0], Pace::at(RATE));
        }
        let [hz] = slide.now();
        assert!(((hz / 100.0).log2() - 4.0 * 0.594).abs() < 0.01, "{hz}");
    }

    #[test]
    fn a_new_aim_on_the_way_turns_it_around_without_a_jump() {
        let mut slide = Slide::still([(Scale::Decibels, 0.0)]);
        for _ in 0..500 {
            slide.toward([-40.0], Pace::at(RATE));
        }
        let [turn] = slide.now();
        let (last, sharpest) = (0..20_000).fold((turn, 0.0_f32), |(last, sharpest), _| {
            slide.toward([0.0], Pace::at(RATE));
            let [now] = slide.now();
            (now, sharpest.max((now - last).abs()))
        });
        assert!(turn < -10.0 && last == 0.0, "{turn} {last}");
        assert!(sharpest < 0.05, "{sharpest}");
    }
}
