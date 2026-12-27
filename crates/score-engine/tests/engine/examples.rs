//! Every stored song has to play in full.

use score_engine::{Sounds, prepare};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn song_names() -> Vec<String> {
    let text = fs::read_to_string(root().join("fixtures/order.json")).expect("the stored songs");
    let order: BTreeMap<String, Vec<usize>> = serde_json::from_str(&text).expect("songs by name");
    order.into_keys().collect()
}

fn left_out(name: &str) -> Vec<String> {
    let path = root().join(format!("fixtures/plans/{name}.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("no stored plans for {name}"));
    let plans: Vec<Value> = serde_json::from_str(&text).expect("a list of plans");
    plans
        .iter()
        .flat_map(|plan| {
            let plan = score_plan::read_plan(&plan.to_string()).expect("a valid plan");
            prepare(&plan, 48_000, &Sounds::new())
                .expect("a playable plan")
                .skipped
        })
        .map(|skipped| skipped.to_string())
        .collect()
}

#[test]
fn every_song_plays_in_full() {
    let names = song_names();
    assert!(names.len() >= 10);
    for name in names {
        assert_eq!(left_out(&name), Vec::<String>::new(), "{name}");
    }
}
