# The kits of the drum machine

The drum machine (`src/drum_machine`) plays these sounds. All of them are in the public domain: the person who recorded each one gave it up to the public domain with the Creative Commons Zero licence (CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/). The licence asks for no credit. This file gives it all the same, and says where each sound is from.

The pages were read on 2026-12-30. The page of each sound from Freesound named CC0 on that day. For the kit "acoustic", the `README.md` of the samples of Sonic Pi says that its sounds are CC0, and names the page of each.

The names of the kits in the program name no maker and no machine. This file names them, to say what each sound is a recording of.

## How the files were made

`make.py` made each kit file from the sounds as they were downloaded:

- Each sound is one channel at 44100 frames a second.
- It starts just before its first frame that is over 1 % of its peak. It ends after its last frame that is over 0.1 % of its peak, and after 2.5 seconds at the latest. Its end fades out.
- It is as loud as it can be, with 1 dB to spare.
- The sounds of a kit are in one file, one after the other, with 2048 frames of silence between two. The file is Ogg Vorbis at quality 7. `KIT.txt` has the name of each sound and its length in frames.

The sounds from Freesound are from its previews (Ogg Vorbis, the kind marked "hq"), because the files as they were uploaded need an account. They were packed twice, then. With the uploaded files and `make.py`, the kit files can be made again from the first copy.

## The sounds

### analog-1980: the kit "analog 1980"

A Roland TR-08, which is a copy by its maker of the TR-808 of 1980. The pack "Roland TR08 100% gain, default tuning" by Karman_Lyne on Freesound: https://freesound.org/people/Karman_Lyne/packs/29226/.

| Sound | From | By |
|---|---|---|
| kick | "TR08_Kd01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519306/ | Karman_Lyne |
| rimshot | "TR08_RimShot01.WAV", https://freesound.org/people/Karman_Lyne/sounds/520172/ | Karman_Lyne |
| snare | "TR08_Snr01.WAV", https://freesound.org/people/Karman_Lyne/sounds/520171/ | Karman_Lyne |
| clap | "TR08_Clap01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519305/ | Karman_Lyne |
| clave | "TR08_Clave01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519304/ | Karman_Lyne |
| low-tom | "TR08_LTom02.WAV", https://freesound.org/people/Karman_Lyne/sounds/520168/ | Karman_Lyne |
| closed-hat | "TR08_HhClosed01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519308/ | Karman_Lyne |
| mid-tom | "TR08_MTom01.WAV", https://freesound.org/people/Karman_Lyne/sounds/520174/ | Karman_Lyne |
| cowbell | "TR08_CowBell01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519303/ | Karman_Lyne |
| high-tom | "TR08_HTom02.WAV", https://freesound.org/people/Karman_Lyne/sounds/520170/ | Karman_Lyne |
| open-hat | "TR08_HhOpen01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519307/ | Karman_Lyne |
| cymbal | "TR08_Cymbal01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519302/ | Karman_Lyne |
| maracas | "TR08_Maracas01.WAV", https://freesound.org/people/Karman_Lyne/sounds/520173/ | Karman_Lyne |
| low-conga | "TR08_LConga02.WAV", https://freesound.org/people/Karman_Lyne/sounds/519310/ | Karman_Lyne |
| mid-conga | "TR08_MConga01.WAV", https://freesound.org/people/Karman_Lyne/sounds/520167/ | Karman_Lyne |
| high-conga | "TR08_HConga01.WAV", https://freesound.org/people/Karman_Lyne/sounds/519309/ | Karman_Lyne |

### analog-1981: the kit "analog 1981"

A Behringer RD-6, which is a copy of the Roland TR-606 of 1981. The pack "Behringer RD-6 Analog Drum Machine" by o-toener on Freesound: https://freesound.org/people/o-toener/packs/31348/.

| Sound | From | By |
|---|---|---|
| kick | "BD_RD-6.wav", https://freesound.org/people/o-toener/sounds/558222/ | o-toener |
| snare | "SD_RD-6.wav", https://freesound.org/people/o-toener/sounds/558223/ | o-toener |
| clap | "CLAP_RD-6.wav", https://freesound.org/people/o-toener/sounds/558220/ | o-toener |
| low-tom | "LT_RD-6.wav", https://freesound.org/people/o-toener/sounds/558225/ | o-toener |
| closed-hat | "CHH_RD-6.wav", https://freesound.org/people/o-toener/sounds/558221/ | o-toener |
| high-tom | "HT_RD-6.wav", https://freesound.org/people/o-toener/sounds/558226/ | o-toener |
| open-hat | "OHH_RD-6.wav", https://freesound.org/people/o-toener/sounds/558224/ | o-toener |
| cymbal | "CYMBAL_RD-6.wav", https://freesound.org/people/o-toener/sounds/558219/ | o-toener |

### rhythm-box-1978: the kit "rhythm box 1978"

A Roland CR-78, of 1978. The pack "Roland CR78 Sounds" by wikter on Freesound: https://freesound.org/people/wikter/packs/40417/.

| Sound | From | By |
|---|---|---|
| kick | "CR78_Bassdrum", https://freesound.org/people/wikter/sounds/723610/ | wikter |
| rimshot | "CR78_Rimshot", https://freesound.org/people/wikter/sounds/723618/ | wikter |
| snare | "CR78_Snare drum", https://freesound.org/people/wikter/sounds/723619/ | wikter |
| clave | "CR78_Clave", https://freesound.org/people/wikter/sounds/723611/ | wikter |
| low-conga | "CR78_Low conga", https://freesound.org/people/wikter/sounds/723616/ | wikter |
| hat | "CR78_Hhat", https://freesound.org/people/wikter/sounds/723614/ | wikter |
| low-bongo | "CR78_Low bongo", https://freesound.org/people/wikter/sounds/723615/ | wikter |
| high-bongo | "CR78_Hb Hi Bongo", https://freesound.org/people/wikter/sounds/723613/ | wikter |
| cymbal | "CR78_Cymbal", https://freesound.org/people/wikter/sounds/723612/ | wikter |
| maracas | "CR78_Maraca", https://freesound.org/people/wikter/sounds/723617/ | wikter |

### modern-analog: the kit "modern analog"

An Arturia DrumBrute. The pack "Drumbrute Sample Pack" by deLargeBC on Freesound: https://freesound.org/people/deLargeBC/packs/21856/.

| Sound | From | By |
|---|---|---|
| kick | "Kick 1", https://freesound.org/people/deLargeBC/sounds/388431/ | deLargeBC |
| rimshot | "Rimshot", https://freesound.org/people/deLargeBC/sounds/388447/ | deLargeBC |
| snare | "Snare 1", https://freesound.org/people/deLargeBC/sounds/388446/ | deLargeBC |
| clap | "Clap 1", https://freesound.org/people/deLargeBC/sounds/388430/ | deLargeBC |
| maracas | "Maraca", https://freesound.org/people/deLargeBC/sounds/388443/ | deLargeBC |
| low-tom | "Tom Lo", https://freesound.org/people/deLargeBC/sounds/388440/ | deLargeBC |
| closed-hat | "Closed Hat 1", https://freesound.org/people/deLargeBC/sounds/388428/ | deLargeBC |
| high-tom | "Tom Hi", https://freesound.org/people/deLargeBC/sounds/388439/ | deLargeBC |
| open-hat | "Open Hat 2", https://freesound.org/people/deLargeBC/sounds/388441/ | deLargeBC |
| cymbal | "Cymbal", https://freesound.org/people/deLargeBC/sounds/388432/ | deLargeBC |
| kick-2 | "Kick 2", https://freesound.org/people/deLargeBC/sounds/388436/ | deLargeBC |
| snare-2 | "Snare 2", https://freesound.org/people/deLargeBC/sounds/388445/ | deLargeBC |
| clap-2 | "Clap 2", https://freesound.org/people/deLargeBC/sounds/388429/ | deLargeBC |
| tambourine | "Tambourine 1", https://freesound.org/people/deLargeBC/sounds/388450/ | deLargeBC |
| low-conga | "Conga Lo", https://freesound.org/people/deLargeBC/sounds/388433/ | deLargeBC |
| closed-hat-2 | "Closed Hat 2", https://freesound.org/people/deLargeBC/sounds/388427/ | deLargeBC |
| high-conga | "Conga Hi", https://freesound.org/people/deLargeBC/sounds/388434/ | deLargeBC |
| tambourine-2 | "Tambourine 2", https://freesound.org/people/deLargeBC/sounds/388449/ | deLargeBC |
| zap | "Zap 1", https://freesound.org/people/deLargeBC/sounds/388437/ | deLargeBC |
| open-hat-2 | "Open Hat 1", https://freesound.org/people/deLargeBC/sounds/388442/ | deLargeBC |
| reverse-cymbal | "Reverse Cymbal", https://freesound.org/people/deLargeBC/sounds/388448/ | deLargeBC |

### acoustic: the kit "acoustic"

A kit of real drums. The samples of Sonic Pi (https://github.com/sonic-pi-net/sonic-pi, folder `etc/samples`), which are sounds from Freesound that were cut for Sonic Pi. Its `README.md` names the sound that each one is from.

| Sound | From | By |
|---|---|---|
| kick | `drum_bass_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100051/ | menegass |
| kick-soft | `drum_bass_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100052/ | menegass |
| snare | `drum_snare_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100058/ | menegass |
| snare-soft | `drum_snare_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100059/ | menegass |
| pedal-hat | `drum_cymbal_pedal.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100054/ | menegass |
| low-tom | `drum_tom_lo_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100064/ | menegass |
| low-tom-soft | `drum_tom_lo_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100065/ | menegass |
| closed-hat | `drum_cymbal_closed.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100053/ | menegass |
| mid-tom | `drum_tom_mid_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100066/ | menegass |
| mid-tom-soft | `drum_tom_mid_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100067/ | menegass |
| cowbell | `drum_cowbell.flac` of Sonic Pi, from https://freesound.org/people/Neotone/sounds/75338/ | Neotone |
| high-tom | `drum_tom_hi_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100062/ | menegass |
| high-tom-soft | `drum_tom_hi_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100063/ | menegass |
| open-hat | `drum_cymbal_open.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100055/ | menegass |
| cymbal | `drum_cymbal_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100056/ | menegass |
| cymbal-soft | `drum_cymbal_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100057/ | menegass |
| heavy-kick | `drum_heavy_kick.flac` of Sonic Pi, from https://freesound.org/people/Zajo/sounds/4832/ | Zajo |
| splash | `drum_splash_hard.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100060/ | menegass |
| splash-soft | `drum_splash_soft.flac` of Sonic Pi, from https://freesound.org/people/menegass/sounds/100061/ | menegass |
