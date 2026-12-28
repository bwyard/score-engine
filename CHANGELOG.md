# Changelog

## Not yet released

Songs with `piano`, `fm6`, `donk`, `fmsynth` or `dx7-lead` sound a little different.

### Changed

- Fixed: `piano` was up to 1.1 dB louder on the left. Now no key is more than half a decibel louder on one side. Its lowest overtone is in the middle, and some of the others changed sides.
- Fixed: `fm6` and `dx7-lead` were off the middle, by up to 0.012 and 0.04 of full level. What is below 2 Hz is taken out of them, and of `donk` and `fmsynth`. Less than 0.005 is left.

## 0.3.0 (2026-12-27)

Seven more effects for programs that do not use the rest of the engine. Two things in songs sound different: the moment when one of these seven is turned while it plays, and a `lowshelf` or `highshelf` in a track that moves its resonance.

### Changed

- `filter`, `eq`, `compressor` and `gate` glide to new settings, two thirds of the way in 20 milliseconds, and another `type` of filter fades in over 50. So do `autopan`, `bitcrusher` and `stereo-widener`, where other `bits`, or another `rate` or `shape` of the autopan, fade in over 50. Until now the step was spread over 5 milliseconds.
- A `lowshelf` or `highshelf` no longer changes when the track moves the resonance. A shelf has none.

### New in `score-effects`

- `Filter`, of eight kinds. `step_moved` lets an envelope or a wave move it at every sample.
- `Equalizer`: lows, mids and highs, each up to 40 decibels up or down.
- `Compressor`, with `reduction` for a meter.
- `Gate`.
- `Crusher`, `Widener` and `AutoPan`. With these every effect of a song is there for other programs.
- `pan`: how loud a sound is on each side when it stands at a place.

## 0.2.0 (2026-12-27)

Twelve new instruments, an effect and a filter. Some songs from 0.1.0 sound different: those with one of the seven instruments of stacked saws below, with drums whose `decay` is below 5 milliseconds, with high notes of `synclead`, or started in the middle with an effect that moves.

### Changed

- Fixed: `hoover`, `stab`, `supersaw` and `wavetable` were 3 to 5 dB louder on the left. Both sides are as loud now.
- Fixed: the first moment of a note of `hoover`, `pad`, `stab`, `supersaw`, `wavetable`, `wobble`, and of `subsynth` with a `unison` of 2 or 4, could lean to one side or have a hole in it, because of where its saws started. They start elsewhere now, so these sound a little different. `reese`, `synclead` and `subsynth` with one pair stay as they were.
- Fixed: `autopan`, `chorus`, `flanger` and `phaser` began again wherever a song was started. Now they are where they would be if it had played from the beginning. From the first bar nothing changes.
- Fixed: most drums were silent, or a click of one sample, with a `decay` of 0. Now the shortest is 5 milliseconds, a short tick.
- `synclead` uses the hard sync of [Prime](https://github.com/bwyard/prime) 1.3, which takes about 12% more time. It sounds the same up to 2 kHz, and its highest notes are up to 0.7 dB quieter.

### New

- `wind`: a rush or a whistle of air, in gusts.
- `bass-303`: `filterType` `diode`, the filter of a TB-303.
- `Instrument::wave`: one wave of an instrument with its settings, to draw.
- `rotary`: an effect, the turning speaker of an electric organ.
- `swarm`: eight saws that wander around the pitch.
- `folded`: a sine that folds back on itself.
- `mallet`: a struck bar, as a marimba, a vibraphone or a glockenspiel.
- The rest of the TR-808: `snare808`, `clap808`, `tom808`, `conga808`, `rimshot808`, `claves808`, `maracas808` and `cymbal808`. The toms and congas have a `sound`: `low`, `mid` or `high`.

## 0.1.0 (2026-12-26)

The first version of its own. Until now the engine was part of [Score Studio](https://github.com/bwyard/score-studio), and it sounds exactly as it did there.
