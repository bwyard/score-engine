# Score Engine

Instruments, effects and playback for programs that make music, in Rust. It is the engine of [Score Studio](https://github.com/bwyard/score-studio), and other programs use its parts by themselves.

It is early: version 0.x, used from this repository, and not on crates.io.

| Crate | What it does |
|---|---|
| `score-voices` | The instruments, one note at a time or many by their keys |
| `score-effects` | Reverb, delay, chorus, flanger, phaser, a speaker that turns, autopan, widener, distortion, bitcrusher, filter, equalizer, compressor, gate, limiter, grains and a body that rings |
| `score-theory` | Note names, scales and chords |
| `score-engine` | Plays bars: many tracks, buses, ducking and movement, on all cores |
| `score-plan` | The format of a bar, from `schema/bar-plan.schema.json` |
| `score-samples` | Reads WAV, AIFF, FLAC, MP3 and Ogg Vorbis |
| `score-device` | Sends the sound to the speakers or to a WAV file |

The same input gives the same sound, bit for bit on the same computer. Another one may round the last digits differently. Nothing on the audio thread allocates memory or waits.

## Using it

```toml
[dependencies]
score-effects = { git = "https://github.com/bwyard/score-engine", tag = "v0.3.0" }
score-voices = { git = "https://github.com/bwyard/score-engine", tag = "v0.3.0" }
```

`cargo doc --open` explains every crate with examples. [Engine](docs/engine.md) explains how the sound is made.

Other languages can read [`schema/settings.json`](schema/settings.json), everything that can be set with its range, unit and usual value, and `fixtures/theory.json`, the notes, scales and chords. The engine writes both.

## Versions

A version comes when there is enough for one, not with every change. Until then changes wait on `dev`, and a program that needs one early can use its commit: `rev = "..."` in place of `tag`.

While it is 0.x, a new middle number can change how things are called or how an instrument sounds, and the [changelog](CHANGELOG.md) says what. A new last number never makes a song sound different.

## Working on it

Pull requests go to `dev`, one small one for each feature. When there is enough for a version, `dev` is merged into `main` and gets its tag there.

Needs Rust. On Linux, also `libasound2-dev`.

```
cargo xtask tools
cargo xtask check
```

`cargo xtask` alone lists every task. `tools` is needed once, and installs with [cargo-binstall](https://github.com/cargo-bins/cargo-binstall). [Testing](TESTING.md) explains what the tests are for, and the [roadmap](docs/ROADMAP.md) what comes next.

### Rust rules, and where they are broken

No `unsafe`, no panics, no unchecked indexing, no silent number conversions, no public item without documentation. `Cargo.toml` and `clippy.toml` hold the full list. The exceptions:

| Where | What | Why |
|---|---|---|
| `tests/audio_thread.rs` | `unsafe` | The only way to count allocations |
| `src/convert.rs` | Number conversions that can lose something | Sound needs them. All of them are here, each with its reason |
| `Effect::step`, `Slot::advance`, `Slot::fill`, `Slot::give`, `Sounding::advance`, `Voice::advance`, `Engine::fill`, `Player::fill` | Change memory in place | Copying every track and note for every sample costs too much. The larger instruments do so too. The others take their state and return the next |
| Tests and examples | `unwrap`, `expect`, `panic`, indexing, exact comparisons | A failure there is a failed test |

## License

Apache 2.0. See [LICENSE](LICENSE). No recording is part of it.
