//! What songs say about the bitcrusher and the widener.

use crate::params::Params;
use score_effects::{CrusherSettings, WidenerSettings};

pub fn crusher(params: Params, amount: f32) -> CrusherSettings {
    CrusherSettings {
        amount,
        bits: params.number_or("bits", 1.0..=32.0, 8.0),
    }
}

pub fn widener(params: Params) -> WidenerSettings {
    WidenerSettings {
        amount: 1.0,
        width: params.number_or("width", 0.0..=2.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_song_sets_the_bits_and_the_width() {
        let (none, given) = (json!({}), json!({ "bits": 3, "width": 0.5 }));
        let none = Params::new(none.as_object().expect("settings"));
        let given = Params::new(given.as_object().expect("settings"));
        assert_eq!(crusher(none, 1.0), CrusherSettings::default());
        assert_eq!(widener(none), WidenerSettings::default());
        let expected = CrusherSettings {
            amount: 0.4,
            bits: 3.0,
        };
        assert_eq!(crusher(given, 0.4), expected);
        let expected = WidenerSettings {
            amount: 1.0,
            width: 0.5,
        };
        assert_eq!(widener(given), expected);
    }
}
