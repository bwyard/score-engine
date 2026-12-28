# Testing

Every change starts with a test that fails. A bug fix keeps the test that showed the bug.

## What can go wrong, and what catches it

| Risk | Caught by |
|---|---|
| A sample that hurts: too loud, or not a number | `properties.rs` plays random plans with absurd numbers. The `plan` fuzz target plays random text |
| The same song sounds different the second time, or when it starts in the middle | `thesis.rs`, `properties.rs` |
| A dropout, because the audio thread waited for memory | `audio_thread.rs` counts allocations while playing |
| A dropout, because the engine is too slow | `cargo run --release -p score-engine --example load`. By hand, see below |
| A click after an edit | `bars.rs`, `effects.rs` |
| An instrument or effect that does not do what its settings say | `voices.rs`, `basic_voices.rs`, `effects.rs`, and the tests in each file of `src/effects` |
| A note played by hand that clicks, hurts, never ends or is lost | `crates/score-voices/tests/voices/every.rs` plays every instrument with every setting. `crates/score-voices/src/live/tests.rs` turns every knob to its ends and makes calls in random order. `stack.rs` in the same crate plays them all on a small stack, and `audio_thread.rs` counts allocations |
| Many notes played by hand: one that is stuck, a click when one makes room for another, a sum that is too loud | `crates/score-voices/src/live/notes/tests.rs` presses, lets go and turns in random order, in blocks of random size |
| Sound that gets lost, doubled or late on its way through a bus | `buses.rs` |
| A drum that no longer sounds like its machine | `real_drums.rs` and `kit808.rs` compare it with numbers measured from recordings |
| An instrument whose tone changes without anybody meaning it | `timbres.rs` compares ten frequency bands of every instrument, from the front of a note to its end, with `fixtures/timbres.json` |
| A sound file that plays wrong, or is damaged | `files.rs` writes its own files and damages them at random. `samples.rs` plays them through the engine |
| A setting that does nothing, without a word | `basic_voices.rs`, `effects.rs`, `conduct.rs` |
| A file that is not what plays live | `render.rs` compares them sample for sample |
| Movement that jumps at a bar line or when a bar is late, clicks, or goes the wrong way | `movement.rs` measures level, pan, pitch and filter against the formula |
| Ducking that is late, clicks, or follows the wrong track | `ducking.rs` measures the level against the formula, sample for sample |
| A song that sounds different after a change: late or wrong notes, another balance, an overdriven output | `songs.rs` renders 64 bars of every stored song and measures them |
| A set that drifts: late after an hour, or slowly louder, quieter or duller | `bars.rs` plays an hour. `songs.rs` compares every repeated bar with the first time it played |
| A setting that does not do what its documentation says | `options.rs` plays the options that shape the sound with their usual values and at both ends of their ranges. `fixtures/unmoved.json` lists the instruments on which a command does nothing |
| A command the engine quietly ignores | `commands.rs` gives the engine every documented command of Score Studio. `fixtures/ignored.json` lists what it leaves out |
| A plan that is read wrong | `plans.rs` reads every stored plan |
| A stored song that no longer plays in full | `examples.rs` |
| Music that stops after a mistake in an edit | `conduct.rs` |
| An engine that gets a quarter slower, or no longer shares its work between cores | `tools/speed.mjs`, on every pull request |
| A dependency with a known hole or an unsuitable licence | `cargo xtask deny` |
| A test that passes whatever the code does | `cargo xtask mutants` |

The tests of the engine are one program, `crates/score-engine/tests/engine`, with a file for each subject. A new file is a `mod` in its `main.rs`. As programs of their own each had to be linked after every change, and mutation tests do that hundreds of times. `audio_thread.rs` stays apart, because it counts what the whole program allocates.

## What no test covers

- **Whether it sounds good.** The tests check numbers. Someone has to listen.
- **Real audio devices.** `conduct.rs` plays through a made-up one. Before a release, play a song on Windows, macOS and Linux.
- **How fast it is on a real computer.** CI only compares: with the branch it is for on the same machine, and all cores with one. Run the `load` example for real numbers: 32 tracks have to stay under 25% of real time.

## Running

| Command | When |
|---|---|
| `cargo xtask check` | Before a push. Format, lints, tests, dependencies. Two working copies need a `CARGO_TARGET_DIR` each: in one that they share, Cargo runs the tests of the other. `cargo xtask` stops there and says so |
| `cargo xtask test-repeat 5` | After adding a test that uses threads or time |
| `cargo xtask mutants` | After changing the engine. With `XTASK_BASE_REF=origin/dev`, only what changed |
| `cargo xtask coverage` | To find code no test reaches |
| `cargo xtask fuzz plan 300` | After changing how plans are read. Linux and macOS only |

After an intended change to how something sounds, run `SCORE_UPDATE=1 cargo test -p score-engine --test engine -- songs:: timbres::` and read the diff in `fixtures/balance.json` and `fixtures/timbres.json`. They are in decibels per frequency band.

A random plan that failed is stored in `properties.proptest-regressions` and tried first from then on. Commit it. A plan that crashed the fuzz target becomes a test.

The plans and commands in `fixtures` were written by Score Studio. New ones are copied from there.

CI runs these too. Once a week it fuzzes for half an hour and mutates everything.
