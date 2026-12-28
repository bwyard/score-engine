# Engine

The engine is everything in `crates`. It knows nothing of the programs that use it, and a test keeps it that way.

| | What belongs in it |
|---|---|
| **Prime** | Maths: numbers in, numbers out. It knows no instrument, song or style |
| **Engine** | Instruments, effects, playing notes and bars, scales and chords, and the list of settings: what any program that makes music needs |
| **Score Studio** | The song language, the editor and the app |

There is one engine. The others read its lists and keep no copy.

`crates/score-engine` turns bar plans into sound. `Engine::render` takes the engine, fills a list of stereo frames and returns the engine after them. It never allocates, reads a clock or draws an unseeded random number, so the sound depends only on the bars played and the time.

```
prepare(plan, sounds) → Bar → Feed → Player → Ahead → speakers
app thread                    all cores        audio thread, may not allocate or wait
```

`Ahead::fill` is the `HARDWARE BOUNDARY`: the only place that writes into a buffer the operating system owns.

## How bars change

- A bar can be sent again for the same bar number. The last one sent wins, so an edit takes effect at the next bar line even with bars already queued. It has to arrive before the line is worked out, which is 80 ms before it is heard. A later one is heard a bar later.
- When no bar has arrived in time, the last one plays again and the song keeps its place.
- Notes keep the settings they started with. An edit changes the next note, and a note that is already playing carries over the bar line untouched.
- A removed track rings out. A muted one goes quiet in 5 ms.
- **Tracks share the work between all cores**, 256 samples at a time, and are then added up in the same order as on one core. So the sound is the same bit for bit, whatever the number of cores.
- **The audio thread only copies.** `score-device` works 80 ms ahead, or as far as the program that uses it says. On Windows and macOS its threads go before those of other programs, on Windows through its service for sound. On Linux they do not, because that needs D-Bus. When the computer cannot keep up there is a gap, and the engine tells the program.
- **A late bar is waited for** until 40 ms of sound are left, or twice what the device takes at once when that is more, but never more than half of the time ahead. Then the last bar plays again.
- **The first buffer of a device is silent.** It can be longer than the time ahead, which would leave a gap in the first moment of the sound.
- **When the device is gone, playing stops** and says so. When only the default device changes, Windows plays on through the old one and says so. macOS and PipeWire move to the new one.
- `Feed::next_played` reports every bar line, when it is worked out. That log and the bars that were sent reproduce a live set sample for sample.

## Notes, scales and chords

`crates/score-theory` reads their names and knows what is in them: `read_note`, `read_key`, `read_chord`, and for a scale the nearest note, a step and the chord on a step. A test writes the tables to `fixtures/theory.json` with `SCORE_UPDATE=1`, and Score Studio makes its TypeScript from that file. The same file holds names that both sides have to read the same way.

## The list of settings

`Instrument::settings` and `effect_settings` say of every setting what it can be, its unit, and what it is when nobody sets it. They come from the same line of code that reads the setting to play it, so they cannot say something else than what sounds. A test sets everything to its usual value and checks that nothing changes.

`schema/settings.json` is the same list for other languages. A test writes it with `SCORE_UPDATE=1`, and Score Studio makes the ranges of its song language from it. A new setting has to become an option there, or a test asks why not.

A few have no usual value, because no number stands for it: the `fixed` pitch of an operator, the `decay` of an electric piano, which is two lengths, the `Q` of a `filter`, and what a `sample` does with its end.

## Instruments

The voices are a crate of their own, `crates/score-voices`. Other programs can play them by hand, without a song: `Instrument::named` sets one up, `Instrument::settings` lists what can be set, and a `LiveNote` starts, follows its knobs, and is let go at any time. That never allocates, so it can run on their audio thread. The same key, knobs and seed give the same sound. A held note can be turned further than a song goes, so it has bounds of its own: the resonance of a low-pass or high-pass filter stops at 30 dB, a note is held back while its filter rings at about twice its usual level, no note gets louder than 2.2, and a sound that goes by very fast is searched for a place to go on from at most 200 times a second. The sum of the notes still needs a limiter.

`LiveNotes` plays many of them by their keys: `many` holds up to 64 at once, and `one` plays only the newest key and goes back to the one before it. It knows the sustain pedal, and turns the knobs of all notes or of one. When it is full, one note ends in 3 ms: the old one of the same key, else one that was let go, else one that is held, the least heard first. The sum is held back the same way as a note, to 2.2, and up to 1.85 it is the plain sum, so one key sounds exactly as a `LiveNote`. That is still above full level, which is 1: three keys of a `bass-303` get to about 2.2, and six of a `supersaw` to 1.9. So the program that plays it turns it down or limits it to 1. The engine does that for songs with a limit of its own, which other programs cannot call.

Every instrument of the song language has a voice. Settings follow the original. `prepare` lists every setting or word that does nothing on its instrument, and an instrument that does not exist.

| How it is made | Instruments |
|---|---|
| Fitted to recordings of the machine | `kick808`, `kick909`, `snare909`, `clap909`, `cowbell808`, `hihat808`, `hihatopen808`, `clap808`, `snare808`, `cymbal808` |
| Noise through three bands and a few tones that share no key, fitted to recordings | `hihat909`, `hihatopen909`, `crash`, `ride`, `shaker`, `tambourine`, `maracas808` |
| Up to three sines that fall to their pitch, and the noise of the stick, fitted to recordings | `tom`, `conga`, `rimshot`, `tom808`, `conga808`, `rimshot808`, `claves808` |
| The same sine as the 808 kick, pressed into a distortion | `kickHardstyle`, `kickHardcore` |
| Curves of our own | `kick`, `snare`, `hihat` |
| One wave through one filter | `synth`, `arp`, `sax`, `theremin`, `bass-303` |
| Up to eight waves a little out of tune, spread between left and right, through one filter | `subsynth`, `supersaw`, `pad`, `wobble`, `stab`, `wavetable`, `reese`, `hoover`, `synclead` |
| Three saws an octave apart that never leave each other, two copies of them that run a little faster and slower, and one filter for each side | `stringmachine` |
| 40 overtones, each as loud as the bell lets its pitch through, and brighter when louder | `trumpet`, `trombone`, `french-horn`, `flugelhorn` |
| A sine that bends the phase of another | `fmsynth`, `dx7-lead` |
| Six waves, each with its own pitch and envelope, that bend each other in one of 32 layouts | `fm6`, `donk` |
| A sine that falls to its pitch, pressed into a soft distortion | `bass808` |
| Noise through a filter, another one left and right | `noise` |
| Up to 32 overtones of a stiff string, a little too high, and the knock of a hammer | `piano` |
| A wave that goes round in a string, kept going by the friction of a bow, and three places where the body rings | `bowed` |
| A wave that goes round in a pipe, kept going by a reed or a jet of air | `blown` |
| Drops that fall by chance: 12 sines that ring and fade in turn, each with a splash of noise | `rain` |
| Noise through a narrow band that gusts make louder and higher, another one left and right | `wind` |
| Eight saws that each wander around the pitch, spread between left and right | `swarm` |
| A sine that is pushed so far that it folds back, again and again | `folded` |
| Up to six tones of a struck bar that each fade at their own pace, fitted to recordings | `mallet` |
| A bar or reed that swings past a magnet pickup | `rhodes`, `wurlitzer` |
| A plucked string: 40 overtones that each fade at their own pace, worked out from the age of the note | `pluck`, `karplus`, `guitar`, `acoustic-guitar`, `bass-guitar`, `clavinet` |
| Sines at the pitches of the drawbars | `hammond` |
| A sound file | `sample` |

`arp` is `synth` with a triangle wave in place of a saw, and nothing else. It plays the notes it is given, and no pattern of its own.

The brass and electric pianos are formulas with numbers fitted to recordings:

- **Brass** follows the curve of Fletcher and Tarnopolsky, ["Blowing pressure, power, and spectrum in trumpet playing"](https://www.phys.unsw.edu.au/music/people/publications/Fletcheretal1999.pdf) (1999): overtones get louder up to a pitch that belongs to the instrument, 1.4 to 1.6 kHz on a trumpet, and quieter above it. The numbers come from the [University of Iowa recordings](https://theremin.music.uiowa.edu/MIS.html). The flugelhorn had no recordings and is a guess between trumpet and horn.
- **Electric pianos** use the field of a small magnet. Six other formulas were tried, some with more settings, and none was clearly better on keys it had not been fitted to. The numbers come from [jRhodes3d](https://github.com/sfzinstruments/jlearman.jRhodes3d) by Jeff Learman and the [Wurlitzer EP200](https://github.com/sfzinstruments/GregSullivan.E-Pianos) by Greg Sullivan, both CC BY. No sound of theirs is in this repository.
- **The clavinet** has the missing overtones its pickup causes, after [a study of the instrument](https://aaltodoc.aalto.fi/items/55f52afb-f5f2-43d4-8c18-617bef3e9eba). The acoustic guitar fades as slowly as the Iowa recordings. The other strings, the organ and the synths follow no recording.

The finished sounds were then compared with 22 recorded notes that no number was fitted to. This is how far their overtones are from the recording on average. "Earlier" is the first version of these instruments, a filtered wave or two FM sines. The last column compares two recordings of the same note: two takes on the trumpet, a loud and a softer hit on the pianos.

| | Earlier | Now | Two recordings |
|---|---|---|---|
| Trumpet, 4 notes | 4.7 dB | 1.6 dB | 1.0 dB |
| Trombone, 4 notes | 5.4 dB | 2.9 dB | |
| French horn, 5 notes | 6.6 dB | 3.3 dB | |
| Rhodes, 5 notes | 9.8 dB | 7.5 dB | 5.8 dB |
| Wurlitzer, 4 notes | 12.9 dB | 6.7 dB | 5.7 dB |

One of the 22 got worse, the G below middle C on the Rhodes: on the recorded piano that bar sits differently from its neighbours. This compares held notes and how they fade, not the first milliseconds.

### Six operators

`fm6` is built like a DX7, but is no copy of one:

- **The 32 layouts** are the same, with the same numbers. They were checked against the table in Google's [music synthesizer for Android](https://github.com/google/music-synthesizer-for-android), whose authors measured a real one.
- **The loop** of an operator that bends itself uses the mean of its last two samples, as [the hardware does](https://github.com/google/music-synthesizer-for-android/blob/master/wiki/Dx7Hardware.wiki). `feedback` is in radians: 1.5 is close to a sawtooth, and from about 3 on it turns into noise. The steps 1 to 7 of a DX7 are 0.1, 0.2, 0.4, 0.8, 1.6, 3.1 and 6.3. The loop has the envelope of its operator but not its `level`, which on a DX7 makes it weaker too. In the layouts 4 and 6 it goes around several operators, and turns into noise earlier.
- **`level` is a plain share**, and `modIndex` is how many radians a level of 1 bends. On a DX7 the level is in steps of 0.75 dB, so 8 steps less is half as far.
- **Envelopes** have an attack, decay, sustain and release. A DX7 has four levels and four rates, and can make high notes shorter and softer, which this does not.
- **High notes are bent less**, all operators by the same share, when their overtones would not fit below 45% of the sample rate and come back as false lower tones. Of a wave that is no sine, as many overtones are left as there is room for.
- **The sounds** are our own settings, and follow no recording and no DX7 patch.
- **It stays in the middle.** A sine that is bent by one at the same pitch is more above zero than below, or the other way round. That part, below 2 Hz, is taken out. The same goes for `fmsynth` and `dx7-lead`.

A note played harder is brighter on the FM instruments: `touch` is the power of the velocity that `modIndex` is multiplied by. Songs that use `.vel()` on `fm` or `lead` sound a little softer than before it was there. `.touch(0)` brings that back.

### A string machine

`stringmachine` is built like the string keyboards of the 1970s, but is no copy of one:

- **The registers** `cello`, `viola` and `violin` are saws an octave below the note, at it and an octave above. As in a machine that divides one clock, they are always in step.
- **The ensemble** of such a machine is a set of delays that get longer and shorter, one swing slow (0.625 a second) and one fast (6 a second). A saw that is late is the same saw at another place in its wave. So nothing is kept: each late copy is a saw that runs up to 13 cents faster or slower, and comes back. How late it is comes from the time alone, so it never drifts away from the note, however long that is held.
- **The swings follow the time in the song**, not that of the note, so a whole chord shimmers together, and a song that starts in the middle is where it would have been. Played by hand, they start with each note.

`ensemble` can move. The movement is multiplied with the setting, as with `pressure`.

### A bow and a breath

`bowed` and `blown` are physical models: a wave goes round in a loop, and a bow, a reed or a jet of air keeps it going. They follow no recording.

- **The loop always has the same whole number of steps**, 256 for low notes and 64 for high ones. The pitch is how fast the steps follow each other, and the output is read between them. So a note is within 3 cents at every key, setting and sample rate, and it needs no memory from outside.
- **False tones.** All that arises in the loop are true overtones. Those that are too high for the output are filtered out before it is read. What is left comes back as false lower tones at least 46 dB below the pitch, up to the highest key of a piano with `brightness` at 1.
- **A note that is turned far up** by a knob or a movement stops at 2,000 Hz if it began at 200 Hz or lower, at 4,000 Hz up to 400 Hz, and else at 8,000 Hz. Its loop has more steps, and would take too long to work out above that. What counts is where it begins after `.pitch()`. With `.glide()` it is where the slide ends: one that comes down from a very high note to a low one starts at 2,000 or 4,000 Hz at most, and stays there until the slide gets lower. A shorter loop would reach higher, but make the low note it ends on darker.
- **The string** has the friction of rosin from [Serafin, Smith and Woodhouse](https://ccrma.stanford.edu/~serafin/SerafinEtAl.pdf) (1999), which falls as the string slips faster. How soon it falls is our own choice. `position` puts the bow at 6 to 20% of the string. `pressure` goes from the least to the most pull that keeps the note on its pitch there, so there is no setting at which it croaks or whistles. On a real string both exist, and a hard pressed note goes a little flat.
- **The string is as wide at every place of the bow.** On a real one a bow near the bridge is louder.
- **The string remembers.** After `pressure` or `position` was turned, it can keep a little of how bright it was, up to 2 dB of its highs, until the next note.
- **The clarinet** has a reed that lets in less air the further the breath shuts it, after [Taillard and Kergomard](https://arxiv.org/abs/1307.6325) (2015). Its even overtones are 60 dB or more below the pitch. A real one has more of them, from its bell and its holes. The model sounds as hollow in every register. A real one does so in its low notes, and much less in its high ones, from about A4 on (the clarino register).
- **The flute** has a jet of air whose edge is off its middle, as in Fletcher and Douglas (1980), which makes the even overtones. High overtones get out of the pipe better than low ones. With the usual `breath`, the second and third overtone are 5 to 13 dB below the pitch at C4 and C5, and closer when it is blown harder. [Fletcher](https://www.phys.unsw.edu.au/music/people/publications/Fletcher1975.pdf) (1975) measured them within about 10 dB. In loud low notes he found the pitch itself weaker than its overtones, which the model does not reach: there the pitch stays the loudest. Its fifth overtone is weaker than on a real one. Blown harder it gets brighter, but never jumps an octave up as a real one does.
- **Both start in motion**, as after a perfect attack. The note is on its pitch from the first wave on, and a low one is at its level after about 0.1 seconds.

`pressure` and `breath` can move. The movement is multiplied with the setting, so `.pressure(lfo(1))` goes from 0 to the setting and never above it: for the whole range, write `.pressure(1).pressure(lfo(1))`. The other settings cannot move. In a song `position` is set for a note or a bar. Played by hand, both sound until they are let go, and more can be turned meanwhile: the pressure or the breath with the knob `drive`, the `position` of the bow, the `air` in the pipe, and the brightness with `filter`.

### An acid bass

`bass-303` has two filters. As usual it is a plain one with two poles. With `filterType` at `diode` it is the filter of a TB-303, worked out from its circuit: four capacitors with diodes between them, the lowest half as big as the others.

- **It is within 0.2 dB of the formula** that [Tim Stinchcombe](https://www.timstinchcombe.co.uk/index.php?pge=diode) worked out from the circuit, tested from three octaves below the cutoff to two above. It ends up falling 24 dB an octave, but bends so slowly that it sounds softer than that.
- **`resonance` means the same with both**: how many decibels the cutoff is above the lows. The lows stay as loud, where a real one gets thinner.
- **What goes round in it is pressed softly**, so it growls at a high resonance and never gets out of bounds. There it is also softer than the usual filter: up to 5 dB at a resonance of 24.
- **What is missing:** a real one has more capacitors between its parts, which take away lows and add a small peak near 10 Hz. Nothing here was compared with a recording of one.

### Rain

`rain` is many short drops, like the particles of a Mutable Instruments Plaits, but worked out in its own way.

- **All chance comes from the seed of the note.** The first drop falls when the note starts, at its pitch. The waits after it are drawn so that a drop is as likely at one moment as at any other. The time between drops is counted in seconds, so the sample rate moves them by less than a sample each.
- **Twelve rings take turns.** In a downpour a drop often lands on one that still rings. It then gets another push and another pitch, and its wave goes on from where it is, so there is no click. With `ring` near 1 and many drops, tones are therefore shorter than `ring` says.
- **More drops are each softer**, so a downpour is about as loud as a few drops.

`density` and `spread` can move. The movement is multiplied with the setting, as for `pressure` and `breath`. Played by hand, the knob `drive` turns the density, `detune` the spread, and `filter` the brightness. In a song, a filter that moves, as with `.wobble()`, is the one behind the rain, and the drops stay as bright as they were set.

### Wind

`wind` is noise through one band, the usual way to make the whistle of wind past an edge. It was compared with eight recordings of real wind, among them a forest, a mast and wires.

- **`whistle` is how narrow the band is**, from a rush of air to nearly a tone at the pitch of the note. A narrow or low band lets less noise through. How much less follows from the formula of the filter, and is made up for, so the wind stays within 3 dB as loud, tested from 110 to 1,760 Hz and from 8,000 to 192,000 samples a second.
- **`gusts` is how far the wind swells.** A stronger gust is louder and also higher, up to an octave above and below the note with `gusts` at 1. At 0 the wind is steady and stays at its pitch. With gusts it goes up and down by about 3 dB as usual and by 6 at 1. In the recordings that is 2.4 to 10 dB. A wind with gusts is a few decibels softer on the whole.
- **`speed` is how soon the next gust comes**: one in 10 seconds at 0, one in 4 seconds as usual, and 4 a second at 1. Each has smaller ones in it, about three times as fast.
- **All chance comes from the seed of the note.** Every note starts at its own pitch and has gusts of its own, so the notes of a chord swell one after the other. They are counted in seconds, so they come at the same time at every sample rate.
- **`brightness`** adds the hiss of the air and lets more highs through.

With the pitch, `whistle` and `brightness` that fit best, how loud each octave from 125 Hz to 8 kHz is differs by 1.5 to 2.9 dB from the recordings. Two halves of one recording differ by 0.2 to 2.4 dB. All fit best with `whistle` at 0 to 0.15. For wind over snow: a note of 310 Hz with `whistle` 0 and `brightness` 0.15.

`gusts` can move. The movement is multiplied with the setting, as for `density`. Played by hand, the knob `drive` turns the gusts and `filter` the brightness. In a song, a filter that moves is the one behind the wind.

### A swarm

`swarm` is eight saws that never stay in one place. In a `supersaw` each is out of tune by an amount that stays.

- **`spread` is how far they go from the pitch**: 1.5 semitones as usual, and an octave to either side at 1. It grows with the square, so the lower half goes from one pitch to a wide chorus.
- **`speed` is how soon each goes somewhere else**: from once in 5 seconds to 10 times a second, and about 1.4 times as usual. Each goes its own way, which comes from the seed of the note.
- **`brightness`** lets more highs through.

`spread` can move, with `detune`. Played by hand, the knob `detune` turns the spread and `filter` the brightness.

### A folded wave

`folded` starts as nearly a sine. The further it is pushed, the more often its top and bottom fold back, and each fold adds overtones. It follows no machine.

- **`fold` is how far it is pushed**, up to 16.5 radians, which is about ten folds in every wave. It grows with the square, so the first folds have room.
- **`lean` pushes one side further than the other**, which brings in the even overtones. At 0 there are only odd ones, as in a square wave.
- **`sweep` is how far the folds follow the envelope**, so a note is brighter at its front.
- **No false tones.** The fold is a sine too, so the overtones end soon after the number of radians. High notes are pushed only as far as their overtones fit. What is false is at least 45 dB below the note, tested up to 7,000 Hz.

`fold` can move, with `index`: the movement is multiplied with the number of radians. The knob `index` does the same.

### A struck bar

`mallet` is a bar that is hit and left alone. It swings in a few ways at once, and each is a tone that fades at its own pace. The others are far above the pitch, with nothing in between, which is what makes it sound like a bar and not like a string.

- **`kind` is what it is made of.** The pitches, levels and fades are fitted to 24 notes of the [University of Iowa recordings](https://theremin.music.uiowa.edu/MIS.html), which are free to use. No sound of theirs is in this repository.

| `kind` | Tones, next to the pitch | The pitch fades by 60 dB in |
|---|---|---|
| `marimba` | 4, 10, 18.3 and 29.5 | 3 seconds at C3, 1.7 at C4 and 0.4 at C6 |
| `vibraphone` | 4, 10 and 18 | 17 seconds |
| `glockenspiel` | 3.12, 6.2, 8.03, 9.7 and 14 | 9 seconds at C6 |

- **A marimba and a vibraphone are hollowed out** below, which puts their second and third tone [at 4 and 10 times the pitch](https://hyperphysics.gsu.edu/hbase/Music/xylo.html). A plain bar has them at 2.76 and 5.40. The recorded glockenspiel does not: from one bar to the next its second tone is at 2.5 to 3.3 times the pitch. The numbers here are those of one bar, its C6, and are used for all.
- **On wood a tone fades by its pitch alone**, whichever way of swinging it comes from. So one formula fits all tones of the marimba. On metal each has a pace of its own.
- **`hardness` is how hard the mallet is**: a soft one leaves only the pitch. A hard hit does the same as a harder mallet, by `touch`.
- **`position` goes from the middle of the bar to near its cord.** In the middle the second tone is missing. How far a bar moves at each place is the formula for one that is as thick everywhere.
- **`ring` is how long it rings**: as on the recordings at 0.5, an eighth of that at 0 and eight times at 1, but never more than a minute. When a note ends, it is damped in `envelope.release`.
- **`tremolo` is the disc that turns in the tube** below a bar of a vibraphone, once to ten times a second with `speed`. It moves only the pitch, because the tube is not tuned to the other tones. On a real one all discs turn together. Here each note starts with its tube open, so all are as loud.
- **Every hit misses its place a little**, by the seed of the note, so its second tone differs by up to 3 dB from hit to hit. In the middle of the bar it differs more.
- **All notes are as loud in their first 0.2 seconds**, from the lowest to the highest, though the high ones of a marimba are gone by then. With a hard mallet or a short `ring` they are softer, by up to 6.5 dB with the usual `ring`, because their front would get too loud.

It was then compared with 14 more notes, to which no number was fitted. This is how far its tones are from them on average, next to the pitch. The last column compares the recording with that of the bar beside it, a semitone up. That is how much real bars differ.

| | Level | Fade | The bar beside it |
|---|---|---|---|
| Marimba, 5 notes | 4.6 dB | 1.2 times | 8.7 dB, 1.1 times |
| Vibraphone, 4 notes | 14.7 dB | 1.5 times | 11.9 dB, 1.8 times |
| Glockenspiel, 5 notes | 8.6 dB | 1.9 times | 10.6 dB, 1.4 times |

The recorded vibraphone differs most from bar to bar: its third tone is 9 dB above the pitch on one and 37 dB below it on another. The glockenspiel here is brighter than most of the recorded bars, and `hardness` at 0.3 brings its levels to 4.7 dB. The knock of the mallet itself is missing.

No setting of `mallet` can move. Played by hand, it follows the pitch and the level.

### All instruments

`tests/engine/instruments.rs` holds every instrument with a pitch to the same rules: it plays in tune, ends, brings no false low tones on high notes, and is about as loud as the others.

What differs from the original:

- **Oscillators are band-limited**, so high notes have far fewer false tones.
- **The 303 plays one note at a time.** A new note cuts the last one off in 3 ms, and a slide glides without starting the envelopes again. The original started a new voice for every note, and slides did not reach it.
- **Accents are audible by default.** `accentAmount` defaults to 1.5. In the original it was 1, which made an accented note slightly quieter.
- **At most four hits of a drum overlap, and sixteen notes of anything else.** One more cuts off the oldest. Sixteen leave room for a chord of eight to ring into the next. The 303, sax, theremin and sound files play one note at a time.
- **The output is limited per sample** instead of by a compressor: untouched up to 0.8, then bent so it never passes 1.

- **`Kick` reads `synth: { frequency, pitchDrop }`.** The original took these settings and ignored them. `frequency` is the pitch it settles on, 50 Hz unless the song says otherwise. It starts two octaves higher.
- **`gain` and `volume` both count.** With both on one instrument, the track plays at their product. In the original the last one written won.
- **A slide takes the accent of the note it leads to.** In the first version of this engine it kept the old one.
- **`Kick` volume is applied once.** The original applied it twice, so 0.5 came out as 0.25.
- **A `Synth` note is one release longer.** Its release starts when the note ends. In the original it finished there.
- **A sax and a theremin are as loud as the other lead sounds.** At the original level of 0.4 the theremin was 7 dB louder and the sax 7 dB quieter. A song that sets their level is not affected.
- **A theremin glides between notes** in 50 ms, or in its `glide` time. New vibrato settings are heard from the next bar.

## Where the drum sounds come from

The original's kicks fell in a straight line from 65 or 80 Hz, and almost all of their sound was below 200 Hz, where small speakers play nothing. The numbers here are measured from [recordings of the machines](https://github.com/ritchse/tidal-drum-machines), and `tests/engine/real_drums.rs` holds the engine to them. No recording is part of Score.

| Sound | Pitch | Level |
|---|---|---|
| `kick909` | `56 + 234 × e^(-t / 30 ms)` Hz, overtones at -25 and -28 dB | full for 65 ms, then loses two thirds every 90 ms. A click of a few milliseconds |
| `hihat808` | six square waves at the pitches [Werner, Abel and Smith](http://speech.di.uoa.gr/ICMC-SMC-2014/images/VOL_2/1453.pdf) give for the TR-808, filtered to within 2 dB of the recordings from 3 to 16 kHz | closed: a curve. Open: almost a straight line, as in the machine |
| `kick808` | `49.6 + 20.4 × e^(-t / 34 ms)` Hz, a plain sine | loses 2 dB every 50 ms |
| `snare909` | tones that fall to 190 and 285 Hz in 15 ms | the tones are gone in 0.1 s, under noise around 6.5 kHz that takes 0.3 s |
| `clap909` | noise around 1.1 kHz | four bursts, 10.7 ms apart, and a room that loses two thirds every 120 ms |
| `cowbell808` | square waves at 540 and 800 Hz through one filter | drops in 30 ms, then loses two thirds every 110 ms |
| `snare` | two steady tones at 182 and 330 Hz | gone in 0.1 s, under noise that lasts for `decay` |
| `hihat909` | noise around 0.7, 3.9 and 7 kHz, and four tones from 4.8 to 7.7 kHz | closed: gone in 0.12 s. Open, with other bands: 0.6 s |
| `crash` | noise around 0.6, 3.7 and 7 kHz, four tones from 3.4 to 7.6 kHz, and three from 455 to 783 Hz in the hit | 1.2 s. The three tones of the hit lose two thirds in 25 ms |
| `ride` | noise around 0.6, 5 and 7 kHz, and four tones from 2.8 to 7.2 kHz | 1.3 s. The tones last longer than the noise |
| `tom` | falls 5 semitones to 110 Hz in 0.2 s, with two overtones | 0.5 s. The overtones are gone after 0.1 s |
| `conga` | falls 4 semitones to 281 Hz in 12 ms, a plain sine | 0.21 s |
| `rimshot` | steady tones at 231, 478 and 998 Hz | 0.1 s, the higher ones much shorter |
| `shaker` | noise around 7, 10 and 11 kHz | rises for 22 ms, then gone in 80 ms |
| `tambourine` | noise around 6.4, 6.6 and 10.5 kHz | gone in 0.17 s |

`kick` and `hihat` have no machine to follow. They use the same kinds of curve.

The hats, crash, ride, tom and rimshot follow a TR-909, and the conga a TR-808. The shaker and tambourine follow the middle of several machines. The hats and cymbals of a TR-909 are recordings themselves, so noise and a few tones come close to their balance and length, and not to every detail.

**Fades are curves.** A decay or release falls fast at first and then levels out, as in analogue synths, and ends exactly when the song says. A drum that is all in one fade lasts at least 5 ms, or nobody would hear it. The 303's filter moves by equal intervals instead of equal numbers of Hz, because that is how pitch is heard.

Low-pass and high-pass resonance is in decibels, as in Web Audio. Band-pass resonance is a plain ratio.

### The rest of the TR-808

These follow recordings of one TR-808, number 103852, which Michael Fischer made at Technopolis in 1994, one drum at a time, with every knob in five positions. He gives them away: "these samples are absolutely free". How much one machine may be off comes from a second set, [the TR-08](https://freesound.org/people/Karman_Lyne/packs/29226/) that Roland made later, recorded by Karman_Lyne, in the public domain (CC0). `tests/engine/kit808.rs` has the numbers.

| Sound | What it is | Length |
|---|---|---|
| `snare808` | two steady tones at 172 and 339 Hz, and noise from 1.2 kHz up. `brightness` turns from the lower tone to the higher, and `snappy` opens the noise | the tones lose 31 and 98 dB in 0.1 s, the noise 28 dB |
| `clap808` | noise around 1.25 kHz, narrower than that of the 909 | four bursts, 11.5 ms apart, and a room behind them, which is all that `decay` changes |
| `tom808` | one sine at 88.5, 134.5 or 187 Hz, as `sound` says: `low`, `mid` or `high`. It falls by about 1%, over a dark noise 31 to 35 dB under it | loses 10, 15 or 21 dB in 0.1 s |
| `conga808` | the same circuit at 200.5, 281 or 412 Hz, without the noise and the fall | loses 11, 22 or 25 dB in 0.1 s |
| `rimshot808` | tones at 475, 931 and 1,712 Hz, so loud that they press each other flat | shuts after 13 ms |
| `claves808` | one sine at 2,422 Hz | loses 25 dB in 30 ms |
| `maracas808` | noise that gets louder up to 16 kHz | rises for 20 ms, then gone in 10 |
| `cymbal808` | the six squares of the hats in three bands, around 3 and 6.7 kHz and above 9.8, which fade apart, as [Werner, Abel and Smith](http://speech.di.uoa.gr/ICMC-SMC-2014/images/VOL_2/1453.pdf) found in the circuit. `brightness` takes the lower two down | the hiss loses 12 dB in 0.2 s. The lower band swells for 0.1 s and rings on for `decay` |

That a tom is a conga with a quiet dark noise in place of a room is from [an analysis of the circuit](https://baratatronix.squarespace.com/blog/808-tom-synthesis).

What is still different from the recordings: the room of the clap is up to 9 dB brighter above 5 kHz, though darker than that of the TR-08. The hands of the clap have 6 dB more below 640 Hz. The rimshot is silent after 13 ms, where the machine goes on at -50 dB. The lower tone of the rimshot is 5% higher. Its pressed tones bring false ones, 40 dB below the hit at its usual pitch, and 30 dB an octave higher. The highest band of the cymbal rings on 5 dB louder after a second. No two hits of the machine are the same, and those here without noise are.

## Sound files that follow the tempo

`sample('break.wav').fit(2)` lasts two bars at every tempo and keeps its pitch, as key lock on a DJ player does. `.pitch()` then moves only the pitch.

- **It works while it plays.** For every sample the engine asks where in the file the tempo wants it to be, so the tempo can change in the middle of a note. No stretched copy is made ahead of time.
- **The file is played as it is** until it is 12 ms early or late. Then it goes on from a place nearby where the sound is alike, with a crossfade of at most 20 ms. At its own tempo and pitch it is the file, bit for bit.
- **Every hit that is found starts within about 3 ms of its time and is heard once**, up to a pitch three octaves above the tempo. Hits are found when the file is loaded, by listening in eight bands. A quiet one under a loud sound can be missed, and is then moved with the sound around it. It starts again after its bars, or where its pattern says. `.rev()` and `.shift()` make a pattern of one bar. After a hit, 20 ms are played before anything is skipped or repeated, unless the next hit is too close. Two hits within about 40 ms count as one, so a drag slows down with the sound around it.
- **A sudden jump in tempo or pitch** just before a hit can still bring that one hit a few milliseconds early.
- **`.keyLock(false)`** plays it as a record: faster is higher. `.keyLock()` on a file without `.fit()` lets `.pitch()` and `.rate()` move on their own.

Its weak spot is half or double the tempo, where a lot has to be repeated or skipped. For chords no place in the file matches every note at once.

## Ducking

`Bass303('A2').duckWith(kick)` makes room for the kick: the bass drops when the kick starts a note, and comes back.

- **The level depends only on the time since the last hit**, `t`. With `amount` a, `attack` A and `release` R it falls in a straight line during A, and is then `1 - a × (1 - (t - A) / R)²` until it is back at 1. There is no level follower, so it is on the exact sample and the same every time.
- **It follows notes, not loudness.** A kick with volume 0 still ducks the bass, which gives the pumping without the kick. A muted kick does not.
- **The whole track ducks**, its echoes too.
- **A hit during the way back** starts from the level it has then. An edit moves to the new level in 5 ms.
- `.swellWith()` is the same curve upside down: quiet until the hit.

## Movement

`bass('a2').wobble(4)` moves the filter. A bar plan says where a setting is at every moment of the bar, and the engine follows it. It works the movement out for every 16th sample, a third of a millisecond, and goes in a straight line in between.

When the next bar is late, the last one plays again. Waves go on through that. Swells, curves and fades wait where they got to, instead of starting again.

| Setting | How it moves |
|---|---|
| Level | Multiplied. It takes at most 5 ms to jump the whole way, so a square wave does not click |
| Pan | Added to the pan of the track, with the same loudness everywhere |
| Pitch | In semitones |
| Filter | In octaves from where it is set. In every note of the instruments made with a filter, else in the first effect |
| Resonance | Multiplied, in decibels. Where the resonance is a ratio, as in a band-pass, the ratio is. Decibels below 0 go up to 0 |
| Index | Multiplied: how far one sine bends another in the FM sounds, and how far `folded` is pushed. In `lead` it moves both pairs, and `.modIndex()` sets the first |
| Detune | Multiplied: how far the waves of pads, supersaws and the like are apart, the operators of `fm6` out of tune, the drops of `rain` and the saws of a `swarm` from the pitch, and the `ensemble` of a string machine |
| Drive | Multiplied: how hard the 808 and hard kicks are pressed, the `pressure` of a bow, the `breath` in a pipe, the `density` of rain and the `gusts` of wind. At most the setting itself |

The last four take at most 5 ms too, also into a bar where they do not move.

A drive between 0 and 1 is on the way from the plain sine to the pressed one, and as loud as both. Before, a kick got quieter the nearer it was to 0, and was loud again at 0.

Notes that are sounding move too. A drum keeps its length when its pitch moves, and a sound file plays faster and slower. Their filter is an effect, which moves too.

## Sound files

`Sample('./clap.wav')` plays WAV, AIFF, FLAC, MP3 or Ogg Vorbis. The path starts from the folder the song is in.

- **A playing sample is a function of its age.** Its position is `age × rate`, on a smooth curve through the four nearest frames. At rate 1 it plays the file exactly.
- **A new hit ends the one before it**, in 3 ms. `loop` repeats the file until the next hit. When the track is removed, a loop stops at the end of its bar.
- **Files are read before the first bar that uses them**, by `crates/score-samples`, and changed to the engine's sample rate then. `prepare` is given the sounds, so it still depends only on what it is given. The audio thread never reads a file or frees one.
- **A file that cannot be played** is named with the reason, and everything else plays. It is tried again with every bar, so it can be added while the song plays.
- **Known limits.** A file is read once, so a changed file is heard after a restart, and it stays in memory until then. Ten minutes is the longest. While a long file is read the last bar may repeat. Of a file with more than two channels, the first two are heard. A sample played faster than it was recorded (`rate` above 1) is not filtered, so very high sounds in it can come back as false lower tones.

Sound is stereo from the instrument on. The other instruments are the same on both sides, and `pan` moves them.

## Effects

All of these work in the order the song lists them. A track's volume comes after its effects, so turning it down does not change how it sounds. In the original, the `gain` of a synth also set how hard it was distorted.

- **A delay is the sound's own past:** `y(t) = x(t) + feedback × y(t − d)`. It keeps a list of recent values that is only ever added to. Effects take their state and return the next one, as voices do.
- **Echoes carry on** over bar lines, and after their track is removed. An effect has ended when nothing above -100 dB can follow.
- **Edits do not click.** When effects are added, taken away or put in another order, the step that would cause is spread over 5 ms. When only the settings of effects change, they glide there instead: levels go two thirds of the way in 20 ms. Pitches glide by equal intervals. A new delay time, room size, sweep rate, curve, type of filter or number of bits fades in over 50 ms. A new delay time keeps the echoes, unless it needs more memory than the effect has. An effect that stays keeps its past when others are added or taken away around it. Settings changed in silence are there at once for the next note.
- **The effects are a crate of their own,** `crates/score-effects`, with typed settings. Other programs can use them without the engine, on their audio thread too. With an `amount` of 0 they are off, so they can be played like keys. Outside the engine, chorus, flanger, phaser, rotary and autopan move by a clock of their own. More feedback of a flanger or phaser rings more there without getting much louder or softer. Songs ask for the full level of their feedback, and give the time. The crate also has grains, and a resonator, a string or bar that rings when it is hit or a sound is sent through it. A hit rings at its full level. What is sent through is turned down so far that no steady sound gets more than about twice as loud, so noise and drums come out soft. A boost brings them up, and held tones with them. No song can ask for these two yet.
- **Memory comes with the bar.** `prepare` sets it aside, and the audio thread swaps it with what it no longer needs. That goes back with the bar and is freed on the app thread.
- **Distortion adds few false tones.** It uses the average of the curve between two samples (antiderivative anti-aliasing).

| Effect | How it works |
|---|---|
| `distortion`, `saturation` | A curve that bends the sound |
| `filter`, `eq` | Filters that keep their shape up to the highest sounds and can move without clicking. The EQ has a shelf at 320 Hz, a bell at 1 kHz and a shelf at 3.2 kHz |
| `compressor` | Louder than `threshold` gets turned down by `ratio`. Both sides together, so the sound stays in its place. `makeup` turns the result up |
| `limiter` | Turns down the moment the ceiling would be passed. No sample passes a ceiling that stands still. One that is turned down is within 1 dB after a fifth of a second, and until then nothing passes the older one. Adds no delay. Between samples the wave can be 2 to 5 dB higher |
| `gate` | Turns down what is quieter than `threshold` |
| `chorus`, `flanger`, `phaser`, `autopan` | Go back and forth with the time in the song, so they are the same every time, also in a song that starts in the middle. After a change of tempo such a start can be off, as it takes every bar before it to be as long |
| `rotary` | The turning speaker of an electric organ. Above 800 Hz a horn turns, and its pitch bends by up to 40 cents while its mouth comes closer and goes away: `arm × turns × 2π / speed of sound`. Below that a drum only gets louder and softer. `speed` goes from 48 turns of the horn a minute to 400, and of the drum from 40 to 340. The arm of 19 cm is chosen. In a song another speed is there at once. By hand the horn takes about a second and the drum five. Around 800 Hz, where both are heard, it is up to 3 dB softer. The echoes inside the cabinet are missing |
| `reverb` | Eight echoes that feed each other (a feedback delay network). `decay` is the time until it is 60 dB quieter |
| `stereo-widener` | Makes the difference between the sides larger, and adds one to a sound that has none. In mono nothing changes |
| `bitcrusher` | Rounds to fewer levels |

They are new, not ported. In the original the bitcrusher did nothing, chorus, flanger and phaser stood still, and the reverb was six echoes.

## Buses

A bus is a track that plays no notes. Others play into it, or send it a share of their sound.

- **A sample takes no time to get through.** The engine works out every track first and then the buses, in the order of the bar plan. A bus must come after everything that plays into it, which Score Studio takes care of. One that does not is named, and the sound goes to the output.
- **A send is taken after the level and ducking of the track.** A track has at most four.
- **A removed bus rings out**, and a track that rings out stays in its bus, also when both go at once.
- **Changes of route do not click.** The way a sound no longer goes fades out while the new one fades in. The exception is an edit that turns the way between two buses round: the old way stops at once.
- **A quiet bus costs nothing.** Its effects wait until something comes in.
- **A bus can do what a track can**: duck, move, fade, and send to other buses.

## Load

`cargo run --release -p score-engine --example load` measures it with every track on every 16th note at 140 BPM, which is heavier than a song. On the development PC, this much of real time:

| Tracks | 32, one core | 32, all cores | 60, one core | 60, all cores | 120, all cores |
|---|---|---|---|---|---|
| Kicks, hi-hats and basses, every bass moving in all four ways | 22% | 7% | 41% | 9% | 15% |
| The same in two groups with a compressor and an EQ, all sent to one hall | 23% | 8% | 42% | 12% | 19% |
| The first, every track moving in every way it can | 23% | 7% | 44% | 9% | |
| The first, with a reverb of its own on every track instead of the bass effects | 27% | 9% | 51% | 12% | 21% |
| Only basses with distortion and delay, moving in all four ways | 30% | 8% | 54% | 11% | |
| Nothing but chords of four notes, a new one on every beat | 97% | 17% | 187% | 27% | 47% |
| An EDM drop: drums, layered basses, stacked supersaws, pads, arps and leads, ducked, in three groups with a hall | 46% | 14% | 85% | 18% | 28% |

A bar holds at most 128 tracks. The engine has twice as many places, so tracks that an edit takes out ring out beside the new ones.

Playing and writing a file use all cores. With only a few tracks the work stays on one, because waking the others costs more than it saves.

A chord costs more than a drum. Eight tracks that each play a new chord of four notes on every beat, on the supersaw, pad, guitar, FM synth, organ, trumpet, Rhodes and subsynth, take almost 30% of one core. Part of that is the sixteen notes a track can hold, so that one chord rings into the next. To keep it down, envelopes and filters of instruments with many parts are worked out for every 16th sample, with straight lines in between.

So share a room with `.send('room')` rather than giving every track its own.

### On a busy computer

`cargo run --release -p score-device --example soak -- 60 600 16 80` plays 60 tracks of that EDM drop for 600 seconds, 80 ms ahead, while 16 other threads each keep a core busy. The last word can be `speakers`; without it a simulated device takes the sound at the same speed. On the development PC, which runs 16 threads at once:

| Device | Time | Busy threads | Ahead | Gaps |
|---|---|---|---|---|
| Simulated | 11 min | 16 | 80 ms | None |
| Simulated, 120 tracks | 3 min | 16 | 80 ms | None |
| Speakers | 3 min | 16 | 80 ms | None |
| Simulated | 7.5 min | 16 | 40 ms | 2, together 7 ms |
| Speakers | 2 min | 16 | 40 ms | None |
| Speakers | 2 min | None | 40 ms | None |
| Speakers | 2 min | None | 20 ms | None |

Without the higher priority of its threads, the simulated device missed about a fifth of the sound beside 16 busy threads. So 80 ms is the standard, and 40 or 20 ms is for a computer that has little else to do. This was measured on Windows only.

The limit is 25% of one core for 32 tracks of kick, hi-hat and bass.
