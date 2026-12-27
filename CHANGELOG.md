# Changelog

## Not yet released

- Fixed: `hoover`, `stab`, `supersaw` and `wavetable` were 3 to 5 dB louder on the left. Both sides are as loud now, and in mono nothing changes.
- Fixed: `autopan`, `chorus`, `flanger` and `phaser` began again wherever a song was started. Now they are where they would be if it had played from the beginning. From the first bar nothing changes.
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
