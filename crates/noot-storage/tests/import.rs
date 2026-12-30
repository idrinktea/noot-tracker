//! Sound files of other kinds than wav: FLAC, Ogg Vorbis and MP3. The files are made here,
//! or were made for these tests from a tone: none is a recording.

use noot_storage::import;
use std::f32::consts::TAU;

const RATE: u32 = 44_100;
const FRAMES: usize = 22_050;

/// Half a second of a tone at half of full level.
fn tone(hz: f32) -> Vec<f32> {
    (0..FRAMES).map(|i| 0.5 * (TAU * hz * i as f32 / RATE as f32).sin()).collect()
}

/// How many times a sound rises through zero.
fn waves(sound: &[f32]) -> usize {
    sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, value| peak.max(value.abs()))
}

#[test]
fn a_flac_file_gives_back_the_numbers_that_went_into_it() {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    // 440 Hz at the left and 660 Hz at the right, in 16 bits, a frame at a time.
    let whole = |value: &f32| (value * 32768.0) as i32;
    let (left, right): (Vec<i32>, Vec<i32>) =
        (tone(440.0).iter().map(whole).collect(), tone(660.0).iter().map(whole).collect());
    let together: Vec<i32> = left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect();
    let config = flacenc::config::Encoder::default().into_verified().unwrap();
    let source = flacenc::source::MemSource::from_samples(&together, 2, 16, RATE as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).unwrap();
    let mut bytes = flacenc::bitsink::ByteSink::new();
    stream.write(&mut bytes).unwrap();

    let sound = import(bytes.as_slice(), "flac").unwrap();
    assert_eq!((sound.channels, sound.rate, sound.bits, sound.frames()), (2, 44_100.0, 16, FRAMES));
    // A `Sample` holds a channel at a time: all of the left, then all of the right.
    let back: Vec<i32> = sound.data.iter().map(|value| (value * 32768.0) as i32).collect();
    assert_eq!(back, [left, right].concat());
}

#[test]
fn an_ogg_vorbis_file_gives_back_about_the_sound_that_went_into_it() {
    let (rate, two) = (std::num::NonZeroU32::new(RATE).unwrap(), std::num::NonZeroU8::new(2).unwrap());
    let mut bytes = Vec::new();
    let mut ogg = vorbis_rs::VorbisEncoderBuilder::new_with_serial(rate, two, &mut bytes, 1).build().unwrap();
    ogg.encode_audio_block([tone(440.0), tone(660.0)]).unwrap();
    ogg.finish().unwrap();

    let sound = import(&bytes, "ogg").unwrap();
    assert_eq!((sound.channels, sound.rate, sound.bits, sound.frames()), (2, 44_100.0, 16, FRAMES));
    let (left, right) = sound.data.split_at(FRAMES);
    // Half a second of 440 Hz and of 660 Hz, give or take the wave at an end.
    assert!(waves(left).abs_diff(220) <= 1 && waves(right).abs_diff(330) <= 1, "{} {}", waves(left), waves(right));
    assert!((peak(left) - 0.5).abs() < 0.02 && (peak(right) - 0.5).abs() < 0.02);
}

#[test]
fn an_mp3_file_gives_back_about_the_sound_that_went_into_it_and_as_long() {
    // The same two tones, written as an MP3 file of 128 kbit/s by LAME.
    let sound = import(include_bytes!("data/tone.mp3"), "mp3").unwrap();
    assert_eq!((sound.channels, sound.rate, sound.bits), (2, 44_100.0, 16));
    assert_eq!(sound.frames(), FRAMES, "what the file says was put before and after the sound is cut off");
    let (left, right) = sound.data.split_at(FRAMES);
    assert!(waves(left).abs_diff(220) <= 1 && waves(right).abs_diff(330) <= 1, "{} {}", waves(left), waves(right));
    assert!((peak(left) - 0.5).abs() < 0.03 && (peak(right) - 0.5).abs() < 0.03, "{} {}", peak(left), peak(right));
}

#[test]
fn a_file_that_is_not_what_its_name_says_is_refused_with_the_reason() {
    let not_sound = b"This is a text, and no sound.";
    assert!(import(not_sound, "flac").unwrap_err().starts_with("not a FLAC file it can read"));
    assert!(import(not_sound, "ogg").unwrap_err().starts_with("not an Ogg Vorbis file it can read"));
    assert_eq!(import(not_sound, "mp3").unwrap_err(), "not an MP3 file it can read");
    assert_eq!(import(not_sound, "txt").unwrap_err(), "a .txt file is not a sound file it can read");
}
