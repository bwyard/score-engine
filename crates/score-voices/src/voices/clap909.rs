use super::{tuned, white_noise};
use crate::convert::approximate;
use crate::motion::Motion;
use crate::params::Params;
use prime_signal::{SvfState, svf_step};

const HANDS: f32 = 4.0;
const BURST_FADE: f32 = 0.0025;

/// What sets one machine apart from another, which make their claps in the same way. Fitted to recordings of them.
#[derive(Debug, PartialEq)]
struct Clap {
    /// Seconds between the hands. A burst loses two thirds in `BURST_FADE`, and the last one in `last`.
    apart: f32,
    last: f32,
    /// Level of the room behind them, and where its middle is next to that of the hands.
    room: f32,
    below: f32,
    /// How narrow the hands are, and the room.
    q: (f32, f32),
    tone: f32,
    length: f32,
}

static TR909: Clap = Clap {
    apart: 0.010_7,
    last: 0.011,
    room: 0.22,
    below: 0.85,
    q: (1.1, 2.2),
    tone: 1_150.0,
    length: 0.6,
};
static TR808: Clap = Clap {
    apart: 0.0115,
    last: 0.012,
    room: 0.1,
    below: 0.83,
    q: (1.3, 2.7),
    tone: 1_250.0,
    length: 0.7,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clap909Settings {
    clap: &'static Clap,
    tone: f32,
    /// Seconds until the room has lost two thirds.
    fade: f32,
}

impl Clap909Settings {
    pub fn read(params: Params) -> Self {
        Self::of(&TR909, params)
    }

    /// That of the TR-808.
    pub fn older(params: Params) -> Self {
        Self::of(&TR808, params)
    }

    fn of(clap: &'static Clap, params: Params) -> Self {
        Self {
            clap,
            tone: params.number_or("tone", 100.0..=20_000.0, clap.tone),
            fade: params.seconds_or("decay", clap.length) / 5.0,
        }
    }
}

/// Four bursts of noise, as several hands never quite together, and the room behind them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clap909 {
    settings: Clap909Settings,
    age: u32,
    front: SvfState,
    room: SvfState,
    noise: u32,
}

impl Clap909 {
    pub fn start(settings: Clap909Settings, seed: u32) -> Self {
        Self {
            settings,
            age: 0,
            front: SvfState::REST,
            room: SvfState::REST,
            noise: seed,
        }
    }

    #[inline]
    pub fn step(self, sample_rate: f32, motion: Motion) -> (f32, Option<Self>) {
        let settings = &self.settings;
        let clap = settings.clap;
        let age = approximate(self.age) / sample_rate;
        let hand = (age / clap.apart).floor().min(HANDS - 1.0);
        let since = age - hand * clap.apart;
        let fade = if hand < HANDS - 1.0 {
            BURST_FADE
        } else {
            clap.last
        };
        let bursts = (-since / fade).exp();
        let room = clap.room * (-age / settings.fade.max(1e-3)).exp() * (age / clap.apart).min(1.0);
        let tone = tuned(settings.tone, motion);
        let (hiss, noise) = white_noise(self.noise);
        let (front, front_filter) =
            svf_step(self.front, hiss * bursts, tone, clap.q.0, sample_rate);
        // The room keeps the middle and loses the rest.
        let (behind, room_filter) = svf_step(
            self.room,
            hiss * room,
            tone * clap.below,
            clap.q.1,
            sample_rate,
        );
        let next = Self {
            settings: self.settings,
            age: self.age.saturating_add(1),
            front: front_filter,
            room: room_filter,
            noise,
        };
        let ended = bursts.max(room) < 1e-3;
        (2.0 * (front.band + behind.band), (!ended).then_some(next))
    }
}
