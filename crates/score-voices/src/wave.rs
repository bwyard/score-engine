//! One wave of an instrument, to draw.

use crate::instrument::Instrument;
use crate::live::{Key, Knobs, LiveNote};
use std::f32::consts::TAU;

/// How many values one wave has.
const VALUES: u16 = 256;
const RATE: f32 = 48_000.0;
/// How many looks at a note there are, each of two waves. The last is the one to draw, a quarter of a second after the
/// note began: most have begun by then, and those that fade are not gone yet.
const LOOKS: u16 = 24;
/// Samples before the first look.
const BEFORE: u16 = 224;
/// Softer than this is silence.
const SILENCE: f32 = 1e-6;

/// Where a wave of so many values starts to rise, by the lowest of its tones.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to the length"
)]
fn rise(sound: &[f32]) -> usize {
    let [sine, cosine] = (0..VALUES).zip(sound).fold([0.0; 2], |[s, c], (n, x)| {
        let (sine, cosine) = (TAU * f32::from(n) / f32::from(VALUES)).sin_cos();
        [s + x * sine, c + x * cosine]
    });
    let along = cosine.atan2(sine) / TAU;
    (f32::from(VALUES) * (-along).rem_euclid(1.0)) as usize
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

impl Instrument {
    /// One wave of a held note, to draw: 256 values from -1 to 1, beginning where its lowest tone rises. The same settings
    /// and knobs always give the same wave.
    ///
    /// It is that of a note near the F sharp below middle C, a quarter of a second after it began, with both sides as one
    /// and made as loud as fits. One that is over by then is taken where it was loudest. `knobs.pitch` does nothing. An
    /// instrument that changes all the time, such as `supersaw` or `wind`, has no wave that repeats, so its end does not
    /// meet its beginning. One that also sounds an octave lower, such as `hammond`, shows half of its wave.
    ///
    /// A drum and a sound file have none. What makes no sound is a line of zeros.
    ///
    /// It plays about 12,500 samples of the note, so call it away from the audio thread.
    ///
    /// ```
    /// use score_voices::{Instrument, Knobs};
    ///
    /// let synth = Instrument::named("synth", &[("wave", "sine".into())])?;
    /// let wave = synth.wave(Knobs::default()).ok_or("a drum")?;
    /// assert!(wave[64] > 0.99 && wave[192] < -0.99);
    /// assert!(Instrument::named("kick", &[])?.wave(Knobs::default()).is_none());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn wave(&self, knobs: Knobs) -> Option<[f32; VALUES as usize]> {
        if self.kind.own_pitch().is_some() {
            return None;
        }
        let key = Key {
            hz: Some(RATE / f32::from(VALUES)),
            ..Key::default()
        };
        let knobs = Knobs {
            pitch: 0.0,
            ..knobs
        };
        let mut note = LiveNote::start(self, key, knobs, RATE);
        let mut next = || {
            let [left, right] = note.step();
            f32::midpoint(left, right)
        };
        (0..BEFORE).for_each(|_| {
            next();
        });
        let mut look = || -> [f32; 2 * VALUES as usize] { std::array::from_fn(|_| next()) };
        let silence = [0.0; 2 * VALUES as usize];
        let (loudest, last) = (0..LOOKS).fold((silence, silence), |(loudest, _), _| {
            let now = look();
            let is_louder = peak(&now) > peak(&loudest);
            (if is_louder { now } else { loudest }, now)
        });
        let is_over = last
            .iter()
            .rev()
            .take(VALUES.into())
            .all(|x| x.abs() < SILENCE);
        let sound = if is_over { loudest } else { last };
        let start = rise(&sound);
        let wave: [f32; VALUES as usize] =
            std::array::from_fn(|n| sound.get(start + n).copied().unwrap_or(0.0));
        let peak = peak(&wave);
        Some(if peak > SILENCE {
            wave.map(|x| x / peak)
        } else {
            [0.0; VALUES as usize]
        })
    }
}
