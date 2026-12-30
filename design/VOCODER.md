# The vocoder

Research and design for the module "Vocoder" (`noot.vocoder`). It was asked for on 2026-12-30: "Create a vocoder module. I'd expect it to have two inputs (carrier and modulator, see if there are more snappy standard names?) and an output. Do some research on more advanced features and parameters."

It is built as S6.85 of the [plan](IMPLEMENTATION_PLAN.md). Its code is `crates/noot-modules/src/vocoder/v1/mod.rs`.

## 1. What a vocoder does

A vocoder takes two sounds. It listens to the first, and it lets the second through.

- It cuts both sounds into bands, from low to high.
- In each band it measures how loud the first sound is at this moment.
- It lets the second sound through in that band as loud as the first sound is there.

So the second sound gets the vowels and the rhythm of the first, and keeps its own notes. With a voice as the first sound and a chord of a synth as the second, the chord speaks.

## 2. The names of the two inputs

The question was whether there are shorter standard names than "carrier" and "modulator". There are none.

| Where | The sound that is listened to | The sound that is let through |
|---|---|---|
| Almost all software, and the module synths of today | Modulator | Carrier |
| Two classic machines of the 1970s | Program | Carrier |
| Two other classic machines | Speech | Excitation, or replacement sound |
| Machines and pedals for players | Mic | Inst, keyboard, external synth |
| One software vocoder | Analysis | Synthesis |

"Carrier" is close to universal. The name of the other input is what changes: modulator, program, speech, analysis, mic.

**What the module has: "voice" and "carrier".**

- "Carrier" is the standard name, so it stays.
- "Modulator" is already the name of something else in this program: a module that moves the knobs of other modules, such as an LFO. A port with the name MODULATOR would say that an LFO belongs there.
- "Voice" says what goes in most of the time, as the players' machines say "mic". A drum loop is also good there, and the help says so.
- The help of the module says once that other vocoders call the voice the modulator.

Each of the two inputs has its name beside its port on the box, in capitals. The voice input is the first input, so a link that is let go anywhere on the box goes to it. A link for the carrier is let go on the small port at the top left.

## 3. What other vocoders have

This is what the research found, with the most common first. "Built" says what the module has of it.

| Feature | What it does | Built |
|---|---|---|
| Number of bands | Few bands are coarse, as a robot. Many are smooth. 16 to 20 is the sound of the classic machines | "bands", 4 to 40, starts at 16 |
| Attack and release | How fast a band follows the voice. Short is clear and can be rough. Long is a pad | "attack" and "release" |
| Dry voice in the output | Adds the voice itself | "mix" |
| A level for each band | Shapes the tone | No: it needs a graph, and an equaliser after the module does the same |
| A carrier inside | The module works with one input linked | "carrier wave" and "carrier note", used while nothing is linked to the carrier input |
| Freeze | Holds the vowel of the moment | "freeze" |
| Formant shift | The voice of a smaller or a larger mouth | "formant", 12 semitones each way |
| Range of the bands | What is listened to | "bands low" and "bands high" |
| Width of the bands | Narrow bands ring and whistle. Wide bands are soft | "bands width" |
| Noise for s, f and t | Words stay clear with a dull carrier | "sibilance": a hiss in the high bands of the carrier |
| The highs of the voice passed through | The real s and t of the voice | "highs" |
| Gate | Breath and noise do not open the bands | "threshold" |
| Emphasis | Lifts the highs of the voice before it is measured | "emphasis" |
| Bands to the left and to the right | A wide sound from one voice | "spread" |
| Compression of the voice | A steadier level | No: a compressor before the module does it |
| A depth of the envelopes | From no shape to only the peaks | No |
| A patch field between the bands | Scrambled spectra | No: much screen for a rare use |
| A carrier that follows the pitch of the voice | The carrier sings the tune | No: it is hard to make it right, and AutoNoot is the module for pitch |
| A mode by FFT | Very clear speech, with a delay of 20 ms | No: the module adds no delay |

## 4. The settings

Seventeen settings, in four groups and two at the end.

| Group | Setting | Range | Starts at |
|---|---|---|---|
| bands | bands | 4 to 40 | 16 |
| | bands low | 40 to 500 Hz | 80 Hz |
| | bands high | 2 to 16 kHz | 8 kHz |
| | bands width | 0.25 to 2 times | 1 |
| | formant | -12 to +12 semitones | 0 |
| | spread | 0 to 100 % | 0 |
| follow | attack | 0.5 to 200 ms | 2 ms |
| | release | 5 ms to 5 s | 30 ms |
| | threshold | -80 to -20 dB | -80 dB, which is off |
| | freeze | off, on | off |
| clear | emphasis | 0 to 12 dB | 6 dB |
| | sibilance | 0 to 100 % | 30 % |
| | highs | 0 to 100 % | 0 |
| carrier | carrier wave | saw, square, noise | saw |
| | carrier note | a note | C-3 |
| | mix | 0 to 100 % | 100 % |
| | volume | -24 to +24 dB | 0 dB |

Five presets come with it: Classic (a new module), Robot, Whisper, Smooth and Pad.

## 5. How it works

- **The bands.** Each is as wide in octaves as the next, between "bands low" and "bands high". A band is two filters one after the other, one tuned a little under the middle of the band and one a little over (a Butterworth band pass of the fourth order). The band is flat across its width, falls by 3 dB at its edges, and by 12 dB for each octave after that.
- **Where two bands meet,** the one is a half turn of the wave behind the other. Every second band of the carrier is turned over, so that the two add up there and leave no hole.
- **The voice** is made mono, lifted in its highs by "emphasis" (a shelf from 2 kHz), and cut into the bands. Each band is made all positive and smoothed: fast up by "attack", slow down by "release". A band is never faster than two turns of its own wave. Faster, it would follow each turn, and that is heard as a rasp.
- **The carrier** is cut into the same bands, left and right apart. Each band is made as loud as the voice is in it, and all are added.
- **"formant"** does not move a filter. Band 9 of the carrier takes its loudness from between two bands of the voice that are lower or higher. So the notes of the carrier stay, and the shape of the mouth moves.
- **"sibilance"** is a hiss that is added to the carrier in the bands above 3 kHz. No detector says when an s is spoken: the voice opens those bands only when it has highs itself.
- **"highs"** is the voice above "bands high", as it came in.
- **The loudness.** With more bands, each has less of the voice and less of the carrier. The output is made up by the square root of the number of bands. With a voice and one note of a saw at the levels that the modules of the program give, the output is about as loud as the voice.
- **No delay.** The module works on filters and not on an FFT, so its output is in step with its input.
- **Cost.** Each band is six small filters a frame: two for the voice and two for each side of the carrier. Forty bands are 240 filters.

## 6. Limits

- The wave inside plays one note, "carrier note". It takes no notes from a pattern. For a tune or for chords, link a synth to the carrier input.
- A carrier with few overtones speaks badly: a sine has nothing for the bands to shape. A saw, a pulse, a string pad or noise are good carriers.
- How loud the output is depends on where the notes of the carrier lie against the tones of the voice. With one steady voice and one saw, it was between 0.6 and 1.5 times as loud as the voice.
- A change of "bands" while sound goes through starts all bands again, which is heard as a short gap.
- The module was measured in tests and was not listened to.

## 7. Sources

The research read the manuals and the pages of about twenty-five vocoders, in hardware and in software, and the notes of two open designs on their filters and their envelope followers. The figures for speech are from the studies of speech through few bands: three bands carry words for a trained listener, ten or more are understood with little practice, and above about thirty a vocoder gets smoother and not clearer.
