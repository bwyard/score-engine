# Roadmap

The engine is for programs that make music. A step is done when a test proves it and a program can use it.

| | What | Why |
|---|---|---|
| 0.2.0 | Twelve more instruments, the turning speaker, and saws that are as loud on both sides | A song needs its drums and basses, and it has to sit in the middle |
| 0.3.0 | The rest of the effects in `score-effects`: equalizer, filter, compressor, gate, bitcrusher, widener and autopan | A mixer needs them without the rest of the engine |
| 0.4.0 | Cables, as a crate of its own: any effect into any other, back into itself through a limiter, and movement on any setting | Today effects stand in a row, and of their settings only those of a filter move |
| Next | Measure how many tracks a small ARM computer plays | The tests pass on an emulated one, which says nothing about speed |
| Next | Use the ladder filter and delay of [Prime](https://github.com/bwyard/prime), as it does the oscillator sync | The maths belongs there |
| Then | Effects that leave the dry sound as it is | So that several can work side by side |
| Later | Buses on several cores | Today they are worked out one after the other |
| Later | Publish on crates.io | When names and settings have stopped changing |

What belongs somewhere else: maths without a sound in [Prime](https://github.com/bwyard/prime), and the song language, the editor and the app in [Score Studio](https://github.com/bwyard/score-studio).

## Proven libraries first

If a good library exists, use it. It has to pass these checks, because the engine's guarantees depend on them:

1. Its licence allows use in an Apache 2.0 program.
2. It never allocates or locks while playing.
3. It is seeded, and shares no hidden state between notes.
4. Its state can be copied, so that a save continues exactly.
5. It gives the same samples for any block size.

The tests in `crates/score-engine/tests` check allocation and 3 to 5 for whatever is inside the engine. Licences and locks have to be checked by reading.

| Job | Library | Licence |
|---|---|---|
| Sound output | `cpal` | Apache 2.0 |
| Passing bars to the audio thread | `rtrb` | MIT or Apache 2.0 |
| Oscillators, envelopes, filters, seeded noise | `prime` | Ours |
| Reading sound files | `symphonia` | MPL 2.0, fine when unmodified |
| Changing sample rate | `rubato` | MIT or Apache 2.0 |
| Writing WAV | `hound` | Apache 2.0 |

Not usable because of their licence: SuperCollider and SuperSonic (GPL, AGPL), `superdough` (AGPL), `synfx-dsp` (GPL) and Ableton Link through `rusty_link` (GPL).
