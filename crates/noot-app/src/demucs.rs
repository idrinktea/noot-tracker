//! Stems from Demucs, a program that the user has installed. This program runs it on a file
//! and reads back the files that it writes. It has no part of Demucs in it, and it fetches
//! no model: Demucs fetches its own.

use crate::files::wav_bytes;
use crate::sample::part_of;
use crate::stems::{fitted, in_place};
use noot_core::Sample;
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The stems come in this order. Others that a model of Demucs makes come after them.
const ORDER: [&str; 4] = crate::MODEL_STEMS;

/// Where a program is: the path itself, or the first folder of PATH that has it.
pub(crate) fn find_program(name: &Path) -> Option<PathBuf> {
    if name.components().count() > 1 {
        return name.is_file().then(|| name.to_owned());
    }
    let folders = std::env::var_os("PATH")?;
    let names = [name.to_owned(), name.with_extension("exe")];
    let mut places = std::env::split_paths(&folders).flat_map(|folder| names.clone().map(|name| folder.join(name)));
    places.find(|place| place.is_file())
}

/// Every wav file in a folder and in the folders inside it.
fn wav_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            wav_files(&path, found);
        } else if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("wav")) {
            found.push(path);
        }
    }
}

/// Runs Demucs on a part of a sound, in a folder that is made for it and deleted after.
/// Returns each stem with its name, as long as the sound and silent outside the part.
/// `progress` hears how far Demucs says it is, from 0 to 1. When it answers false Demucs is
/// stopped, and nothing is returned.
pub(crate) fn demucs_stems(
    program: &Path,
    sound: &Sample,
    part: Range<usize>,
    folder: &Path,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Option<Vec<(String, Sample)>>, String> {
    let result = run(program, sound, part, folder, progress);
    let _ = std::fs::remove_dir_all(folder);
    result
}

fn run(
    program: &Path,
    sound: &Sample,
    part: Range<usize>,
    folder: &Path,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Option<Vec<(String, Sample)>>, String> {
    let piece = part_of(sound, part.clone());
    let (given, out) = (folder.join("in.wav"), folder.join("out"));
    let written = std::fs::create_dir_all(&out).and_then(|()| std::fs::write(&given, noot_storage::encode(&piece)));
    written.map_err(|e| format!("{}: {e}", folder.display()))?;

    // The stems come as they are, in numbers that cannot clip: so they add up to the sound.
    let mut command = Command::new(program);
    command.arg("-o").arg(&out).args(["--float32", "--clip-mode", "none"]).arg(&given);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut child = command.spawn().map_err(|e| format!("{} did not start: {e}", program.display()))?;

    // Demucs writes how far it is as a line that it writes again and again: " 45%|####".
    // Another thread reads that, so that this one can stop Demucs at any time.
    let (percent, said) = (Arc::new(AtomicU32::new(0)), Arc::new(Mutex::new(String::new())));
    let mut errors = child.stderr.take().expect("it was asked for");
    let reader = std::thread::spawn({
        let (percent, said) = (percent.clone(), said.clone());
        move || {
            let mut bytes = [0u8; 1024];
            while let Ok(count @ 1..) = errors.read(&mut bytes) {
                let mut said = said.lock().unwrap();
                said.push_str(&String::from_utf8_lossy(&bytes[..count]));
                if let Some(end) = said.rfind("%|") {
                    let digits = said[..end].chars().rev().take_while(char::is_ascii_digit).collect::<String>();
                    let number: String = digits.chars().rev().collect();
                    percent.store(number.parse().unwrap_or(0), Relaxed);
                }
                // The end of what it said is enough to say why it failed.
                let from = said.len().saturating_sub(4000);
                let from = (from..=said.len()).find(|at| said.is_char_boundary(*at)).unwrap_or(0);
                said.drain(..from);
            }
        }
    });
    let status = loop {
        // The last tenth is the reading of the files.
        if !progress(0.9 * percent.load(Relaxed).min(100) as f32 / 100.0) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(format!("Demucs was lost: {e}")),
        }
    };
    let _ = reader.join();
    let said = said.lock().unwrap().clone();
    // The last line that is no line of progress.
    let last = said.split(['\n', '\r']).rev().map(str::trim).find(|line| !line.is_empty() && !line.contains("%|"));
    let last = last.unwrap_or("it gave no reason");
    if !status.success() {
        return Err(format!("Demucs failed: {last}"));
    }

    let mut files = Vec::new();
    wav_files(&out, &mut files);
    let name_of = |file: &PathBuf| file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let place = |name: &str| ORDER.iter().position(|known| *known == name).unwrap_or(ORDER.len());
    files.sort_by_key(|file| (place(&name_of(file)), name_of(file)));
    if files.is_empty() {
        return Err(format!("Demucs wrote no files: {last}"));
    }
    let stem = |file: &PathBuf| {
        let read = wav_bytes(file).and_then(|bytes| noot_storage::decode(&bytes));
        let stem = read.and_then(|read| fitted(read, &piece)).map_err(|why| format!("{}: {why}", name_of(file)))?;
        Ok((name_of(file), in_place(&stem, sound, &part)))
    };
    let stems = files.iter().map(stem).collect::<Result<Vec<_>, String>>()?;
    progress(1.0);
    Ok(Some(stems))
}
