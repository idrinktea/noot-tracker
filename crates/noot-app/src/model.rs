//! Stems from the Spleeter model: the voice, the drums, the bass and the rest of a mix.
//!
//! The model is four files, a net for each stem. A net is shown how strong each pitch of the
//! mix is over time, in pieces of 12 seconds, and says how strong it is in its stem. The
//! share of each stem in a pitch is then taken out of the mix itself, so that the four stems
//! add up to the mix. (The model is that of R. Hennequin, A. Khlif, F. Voituret and
//! M. Moussallam of Deezer, 2020. The program has no model in it: the user gets the files.)

use crate::App;
use crate::analysis::fft;
use crate::files::Done;
use crate::sample::{like, part_of, remade};
use crate::stems::in_place;
use noot_core::Sample;
use rten::Model;
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
use std::f32::consts::TAU;
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// The stems, in the order of the files of the model.
pub const MODEL_STEMS: [&str; 4] = ["vocals", "drums", "bass", "other"];

/// What the nets were trained on: sound at this rate, in two channels,
const RATE: f64 = 44_100.0;
/// in looks of this many frames, one every fourth of that,
const SIZE: usize = 4096;
const HOP: usize = SIZE / 4;
/// in pieces of this many looks,
const LOOKS: usize = 512;
/// and the lowest pitches of a look, up to 16 kHz. Above them, a stem gets the share that it
/// has in a look on the whole.
const PITCHES: usize = 1536;

/// One file of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelFile {
    pub name: String,
    pub bytes: u64,
    /// The blake3 hash of the file. A file with another hash is not used.
    pub hash: String,
}

/// Where the model comes from, and what the user is told before the program fetches it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelSource {
    /// The address of the folder that the files are in. The program fetches from it only
    /// when it starts with "https://".
    pub address: String,
    /// The files, in the order of the stems.
    pub files: Vec<ModelFile>,
    /// The programs that can fetch a file, in the order in which they are tried.
    pub fetchers: Vec<PathBuf>,
}

/// The page of the files, for a person to read.
pub const MODEL_PAGE: &str = "https://huggingface.co/Best-Practice/spleeter-4stems-onnx";
/// Who serves the files.
pub const MODEL_SERVED_BY: &str = "Hugging Face, from the account \"Best-Practice\". This is the account of a third \
                                   person: not of Deezer, who made the model, and not of the makers of NootTracker.";
/// The licence, as its makers state it.
pub const MODEL_LICENCE: &str = "The files say Apache-2.0. The paper of Deezer says that the trained model is under \
                                 the MIT licence. The page of Deezer names the licence of the code only.";

impl Default for ModelSource {
    fn default() -> Self {
        let file = |name: &str, bytes: u64, hash: &str| ModelFile { name: name.into(), bytes, hash: hash.into() };
        Self {
            address: "https://huggingface.co/Best-Practice/spleeter-4stems-onnx/resolve/\
                      486643021f18a4d057d282fff1d11b89a30e9887"
                .into(),
            files: vec![
                file(
                    "vocals.wide.fp16.onnx",
                    19_681_064,
                    "4f220ad3756fde6ebbd4156ebc0da98837d33eb67ddc5851496e26e500d8eba4",
                ),
                file(
                    "drums.wide.fp16.onnx",
                    19_681_063,
                    "a67090de4d66f6604466fe4f921a98cb8e9f725beb8dde4b4f2f88ba4d62a1c5",
                ),
                file(
                    "bass.wide.fp16.onnx",
                    19_681_062,
                    "1228985758cbefd97e40e29d78fb804a20a5fd7e4f7228111cdc265ee97014bc",
                ),
                file(
                    "other.wide.fp16.onnx",
                    19_681_063,
                    "75b451c4e76a2f75f4c989473d557afd84eb3a8c897c6eac67010b2ae095458f",
                ),
            ],
            fetchers: vec!["curl".into(), "wget".into()],
        }
    }
}

impl ModelSource {
    /// The size of all files together, in bytes.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
}

/// The nets of the model, read from a folder. A file that is not the one the program knows
/// is not read as a net.
pub(crate) fn nets(folder: &Path, source: &ModelSource) -> Result<Vec<Model>, String> {
    let net = |file: &ModelFile| {
        let bytes = std::fs::read(folder.join(&file.name)).map_err(|e| format!("{}: {e}", file.name))?;
        if noot_storage::hash(&bytes) != file.hash {
            return Err(format!("{} is not the file that this version of the program knows", file.name));
        }
        Model::load(bytes).map_err(|e| format!("{}: {e}", file.name))
    };
    source.files.iter().map(net).collect()
}

/// The stems of a sound in two channels at the rate of the nets, but for the last stem: for
/// each stem, its two channels. `progress` hears how far the work is, from 0 to 1. When it
/// answers false the work stops, and nothing is returned.
fn separated(
    nets: &[Model],
    wave: [&[f32]; 2],
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Option<Vec<[Vec<f32>; 2]>>, String> {
    let length = wave[0].len();
    // With this window on the way in and on the way out, the looks that cover a frame add
    // up to 1.5 times the frame.
    let window: Vec<f32> = (0..SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()).collect();
    // The first look ends one step into the sound, and the last one starts before its end:
    // so each frame is in four looks.
    let looks = (length + SIZE).div_ceil(HOP) - 1;
    let start_of = |look: usize| ((look + 1) * HOP) as isize - SIZE as isize;
    let pieces = looks.div_ceil(LOOKS);

    let mut made = vec![[vec![0.0f32; length], vec![0.0f32; length]]; nets.len() - 1];
    let mut spectra = vec![(vec![0.0f32; SIZE], vec![0.0f32; SIZE]); 2 * LOOKS];
    let mut shares = vec![vec![0.0f32; PITCHES]; made.len()];
    let (mut re, mut im) = (vec![0.0f32; SIZE], vec![0.0f32; SIZE]);
    for piece in 0..pieces {
        let first = piece * LOOKS;
        let count = LOOKS.min(looks - first);
        // How strong each pitch is, for each channel and each look of the piece. The looks
        // that a short last piece does not have are silent.
        let mut strength = vec![0.0f32; 2 * LOOKS * PITCHES];
        for channel in 0..2 {
            for look in 0..count {
                let start = start_of(first + look);
                for i in 0..SIZE {
                    let at = start + i as isize;
                    re[i] =
                        if (0..length as isize).contains(&at) { wave[channel][at as usize] * window[i] } else { 0.0 };
                }
                im.fill(0.0);
                fft(&mut re, &mut im);
                let row = &mut strength[(channel * LOOKS + look) * PITCHES..][..PITCHES];
                (0..PITCHES).for_each(|pitch| row[pitch] = re[pitch].hypot(im[pitch]));
                let (real, imaginary) = &mut spectra[channel * LOOKS + look];
                real.copy_from_slice(&re);
                imaginary.copy_from_slice(&im);
            }
        }
        let shown = NdTensor::from_data([2, 1, LOOKS, PITCHES], strength);
        let mut said: Vec<Vec<f32>> = Vec::new();
        for net in nets {
            let answer = net.run_one(shown.view().into(), None).map_err(|e| format!("the model failed: {e}"))?;
            let answer: NdTensor<f32, 4> = answer.try_into().map_err(|_| "the model gave no numbers")?;
            if answer.shape() != [2, 1, LOOKS, PITCHES] {
                return Err("the model gave an answer of another size".into());
            }
            said.push(answer.iter().copied().collect());
            let at = (piece * nets.len() + said.len()) as f32 / (pieces * nets.len()) as f32;
            // The last tenth is the way back from the looks to the sound.
            if !progress(0.9 * at) {
                return Ok(None);
            }
        }
        for channel in 0..2 {
            for look in 0..count {
                let at = (channel * LOOKS + look) * PITCHES;
                // The share of each stem in each pitch: how strong its net says it is, against
                // all nets, as squares. And the share of a stem in the look on the whole.
                let mut whole = vec![0.0f32; made.len()];
                for pitch in 0..PITCHES {
                    let all: f32 = said.iter().map(|stem| stem[at + pitch] * stem[at + pitch]).sum::<f32>() + 1e-10;
                    for (stem, share) in shares.iter_mut().enumerate() {
                        let strong = said[stem][at + pitch];
                        share[pitch] = (strong * strong + 1e-10 / nets.len() as f32) / all;
                        whole[stem] += share[pitch] / PITCHES as f32;
                    }
                }
                let (real, imaginary) = &spectra[channel * LOOKS + look];
                let start = start_of(first + look);
                for (stem, out) in made.iter_mut().enumerate() {
                    for i in 0..SIZE {
                        let pitch = i.min(SIZE - i);
                        let share = if pitch < PITCHES { shares[stem][pitch] } else { whole[stem] };
                        // Turned round, so that the same sum takes the spectrum back to a wave.
                        (re[i], im[i]) = (real[i] * share, -imaginary[i] * share);
                    }
                    fft(&mut re, &mut im);
                    for i in 0..SIZE {
                        let at = start + i as isize;
                        if (0..length as isize).contains(&at) {
                            out[channel][at as usize] += re[i] * window[i] / (SIZE as f32 * 1.5);
                        }
                    }
                }
            }
        }
        if !progress(0.9 + 0.1 * (piece + 1) as f32 / pieces as f32) {
            return Ok(None);
        }
    }
    Ok(Some(made))
}

/// The stems of a part of a sound, each as long as the sound and silent outside the part.
/// None when `progress` stopped the work.
pub(crate) fn model_stems(
    nets: &[Model],
    sound: &Sample,
    part: Range<usize>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Option<Vec<Sample>>, String> {
    // The nets want two channels at their rate. A stem goes back to what the sound is.
    let for_nets = Sample { channels: 2, rate: RATE, bits: sound.bits, data: Vec::new(), state: Vec::new() };
    let piece = like(&part_of(sound, part.clone()), &for_nets);
    let (left, right) = piece.data.split_at(piece.frames());
    let Some(made) = separated(nets, [left, right], progress)? else { return Ok(None) };
    let stem = |[left, right]: [Vec<f32>; 2]| {
        let stem = like(&Sample { data: [left, right].concat(), ..part_of(&for_nets, 0..0) }, sound);
        // Another rate and back can give a frame more or less.
        in_place(&stem, sound, &part)
    };
    let mut stems: Vec<Sample> = made.into_iter().map(stem).collect();
    // The last stem is what the others leave of the sound. So the stems add up to the sound,
    // also when the sound went to another rate and back.
    let (frames, mut channel) = (sound.frames(), 0);
    let rest = remade(sound, |wave| {
        let others = |frame: usize| stems.iter().map(|stem| stem.data[channel * frames + frame]).sum::<f32>();
        let rest = (0..frames).map(|i| if part.contains(&i) { wave[i] - others(i) } else { 0.0 }).collect();
        channel += 1;
        rest
    });
    stems.push(rest);
    Ok(Some(stems))
}

/// A fetch of the model that runs on another thread.
pub(crate) struct FetchJob {
    /// How many bytes are here.
    done: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

/// Runs a program of the system that fetches one file over https, and waits for it. The
/// first of the programs that is on this computer is used.
fn fetch_file(
    source: &ModelSource,
    file: &ModelFile,
    to: &Path,
    before: u64,
    done: &AtomicU64,
    stop: &AtomicBool,
) -> Result<(), String> {
    let address = format!("{}/{}", source.address.trim_end_matches('/'), file.name);
    for fetcher in &source.fetchers {
        let mut command = Command::new(fetcher);
        // Each program is told to speak https only, also when the address sends it on.
        if fetcher.file_stem().is_some_and(|name| name == "wget") {
            command.args(["--quiet", "--https-only", "--output-document"]).arg(to).arg(&address);
        } else {
            command.args(["--fail", "--silent", "--show-error", "--location"]);
            command.args(["--proto", "=https", "--proto-redir", "=https", "--output"]).arg(to).arg(&address);
        }
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        // On Windows, a program of the command line is not to open a window of its own.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{} did not start: {e}", fetcher.display())),
        };
        let status = loop {
            if stop.load(Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("it was stopped".into());
            }
            done.store(before + std::fs::metadata(to).map_or(0, |file| file.len()), Relaxed);
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                Err(e) => return Err(format!("{} was lost: {e}", fetcher.display())),
            }
        };
        if !status.success() {
            let mut said = String::new();
            let _ = child.stderr.take().map(|mut errors| errors.read_to_string(&mut said));
            let said = said.lines().next().unwrap_or("it gave no reason").trim().to_string();
            return Err(format!("{} did not get {}: {said}", fetcher.display(), file.name));
        }
        let bytes = std::fs::read(to).map_err(|e| format!("{}: {e}", file.name))?;
        if noot_storage::hash(&bytes) != file.hash {
            return Err(format!("{} is not the file that this version of the program knows", file.name));
        }
        return Ok(());
    }
    Err("this computer has neither curl nor wget to fetch a file with. Get the files with a browser, and use \"Model \
         files on this computer\""
        .into())
}

/// Fetches the files of the model into a folder. A file that is not whole, or is not the
/// file that the program knows, does not stay.
fn fetch(source: &ModelSource, folder: &Path, done: &AtomicU64, stop: &AtomicBool) -> Result<(), String> {
    if !source.address.starts_with("https://") {
        return Err("the address does not start with https://".into());
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut before = 0;
    for file in &source.files {
        let part = folder.join(format!("{}.part", file.name));
        let got = fetch_file(source, file, &part, before, done, stop);
        let kept = got.and_then(|()| std::fs::rename(&part, folder.join(&file.name)).map_err(|e| e.to_string()));
        if kept.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        kept?;
        before += file.bytes;
        done.store(before, Relaxed);
    }
    Ok(())
}

impl App {
    /// The folder of the model, in the folder of the settings: the model is not part of a
    /// project.
    pub fn model_folder(&self) -> PathBuf {
        self.config.join("models").join("spleeter-4stems")
    }

    /// Each file of the model is in its folder, with the size it has.
    pub fn model_is_here(&self) -> bool {
        let folder = self.model_folder();
        let here = |file: &ModelFile| std::fs::metadata(folder.join(&file.name)).is_ok_and(|f| f.len() == file.bytes);
        self.model_source.files.iter().all(here)
    }

    /// How many bytes of the model a fetch has brought so far.
    pub fn model_fetch_at_work(&self) -> Option<u64> {
        self.model_fetch.as_ref().map(|job| job.done.load(Relaxed))
    }

    /// Fetches the model from its address. Only the action that the user gives in the dialog
    /// "Stems", after the dialog said what is fetched and from where, calls this.
    pub(crate) fn fetch_model(&mut self) {
        if self.model_fetch.is_some() {
            return;
        }
        let (done, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
        self.model_fetch = Some(FetchJob { done: done.clone(), stop: stop.clone() });
        self.status = format!("Fetching the model from {}", self.model_source.address);
        let (source, folder) = (self.model_source.clone(), self.model_folder());
        self.job(move || Done::ModelFetched(fetch(&source, &folder, &done, &stop)));
    }

    pub(crate) fn stop_model_fetch(&mut self) {
        if let Some(job) = &self.model_fetch {
            job.stop.store(true, Relaxed);
        }
    }

    pub(crate) fn model_fetched(&mut self, result: Result<(), String>) {
        self.model_fetch = None;
        self.status = match result {
            Ok(()) => format!("The model is on this computer now, in {}", self.model_folder().display()),
            Err(why) => format!("The model was not fetched: {why}"),
        };
    }

    /// Takes the files of the model from the folder of a file that the user chose.
    pub(crate) fn load_model_files(&mut self, chosen: &Path) {
        let (from, to) = (chosen.parent().unwrap_or(Path::new("")), self.model_folder());
        let copy = |file: &ModelFile| {
            let bytes = std::fs::read(from.join(&file.name)).map_err(|_| {
                let names: Vec<&str> = self.model_source.files.iter().map(|file| file.name.as_str()).collect();
                format!("{} is not in that folder. The model is these files: {}", file.name, names.join(", "))
            })?;
            if noot_storage::hash(&bytes) != file.hash {
                return Err(format!("{} is not the file that this version of the program knows", file.name));
            }
            std::fs::create_dir_all(&to)
                .and_then(|()| std::fs::write(to.join(&file.name), bytes))
                .map_err(|e| e.to_string())
        };
        self.status = match self.model_source.files.iter().try_for_each(copy) {
            Ok(()) => format!("The model is on this computer now, in {}", to.display()),
            Err(why) => format!("The model was not taken: {why}"),
        };
    }
}
