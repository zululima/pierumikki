// SPDX-License-Identifier: AGPL-3.0-or-later
//! Holds the microphone's last two minutes and writes them to a file only when asked.

use crate::detector::{COUGHS, Detector, FART, HOP, RATE, RIVALS, Tuning, WINDOW, rms};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tract_onnx::prelude::TractResult;

const KEPT: usize = 120 * RATE;

pub struct Memory {
    folder: PathBuf,
    sound: VecDeque<f32>,
}

impl Memory {
    pub fn new(folder: PathBuf) -> Self {
        Memory {
            folder,
            sound: VecDeque::new(),
        }
    }

    pub fn add(&mut self, samples: &[f32]) {
        self.sound.extend(samples);
        // Whole hops go, so the detector's windows fall in the same places when it runs again.
        while self.sound.len() >= KEPT + HOP {
            self.sound.drain(..HOP);
        }
    }

    pub fn forget(&mut self) {
        self.sound.clear();
    }

    /// Writes the sound and its scores beside it, named by the time in Unix seconds, on a thread of
    /// its own, since scoring two minutes takes seconds.
    pub fn save(&self) {
        if self.sound.is_empty() {
            println!("nothing to save, the microphone is off");
            return;
        }
        let sound: Vec<f32> = self.sound.iter().copied().collect();
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let name = now.unwrap_or_default().as_secs().to_string();
        let path = self.folder.join(name).with_extension("wav");
        let seconds = sound.len() / RATE;
        std::thread::spawn(move || {
            if let Err(e) = write_private(&path, &wav(&sound)) {
                eprintln!("could not save {}: {e}", path.display());
                return;
            }
            println!("saved the last {seconds} s: {}", path.display());
            let table = scores(&sound).map_err(io::Error::other);
            match table.and_then(|t| write_private(&path.with_extension("tsv"), t.as_bytes())) {
                Ok(()) => println!("scored: {}", path.with_extension("tsv").display()),
                Err(e) => eprintln!("could not score {}: {e}", path.display()),
            }
        });
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(bytes)
}

/// 32-bit float, so the samples after the 44 bytes of header are the ones the detector heard.
fn wav(sound: &[f32]) -> Vec<u8> {
    const FLOAT: u16 = 3;
    let size = sound.len() as u32 * 4;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(FLOAT.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(sound.iter().flat_map(|s| s.to_le_bytes()));
    out
}

/// What the model makes of each window, the ones too quiet for the detector included.
fn scores(sound: &[f32]) -> TractResult<String> {
    let mut detector = Detector::new(Tuning {
        quietest: 0.0,
        ..Tuning::default()
    })?;
    let mut table = String::from("seconds before the end\tdBFS\tfart\tspeech\tcough\tbest class\n");
    for (i, hop) in sound.as_chunks::<HOP>().0.iter().enumerate() {
        detector.push(hop)?;
        let end = (i + 1) * HOP;
        let level = 20.0 * rms(&sound[end.saturating_sub(WINDOW)..end]).log10();
        let score = |i: usize| detector.last_scores[i];
        let best = (0..detector.last_scores.len())
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or_default();
        writeln!(
            table,
            "{:.2}\t{level:.0}\t{:.2}\t{:.2}\t{:.2}\t{best} {:.2}",
            (sound.len() - end) as f32 / RATE as f32,
            score(FART),
            score(RIVALS[0]),
            score(COUGHS[0]),
            score(best),
        )?;
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_two_minutes_in_whole_hops() {
        let mut memory = Memory::new(PathBuf::new());
        for i in 0..130 * RATE / 1000 {
            memory.add(&[i as f32; 1000]);
        }
        let len = memory.sound.len();
        assert!((KEPT..KEPT + HOP).contains(&len), "{len} samples");
        assert_eq!((130 * RATE - len) % HOP, 0);
        assert_eq!(
            memory.sound.back(),
            Some(&(130.0 * RATE as f32 / 1000.0 - 1.0))
        );
        memory.forget();
        assert!(memory.sound.is_empty());
    }

    #[test]
    fn the_file_holds_the_samples_after_44_bytes() {
        let file = wav(&[0.5, -0.25]);
        assert_eq!(file.len(), 52);
        assert_eq!(file[4..8], 44u32.to_le_bytes());
        assert_eq!(file[44..48], 0.5f32.to_le_bytes());
    }

    #[test]
    fn scores_every_window_of_a_quiet_sound() {
        let quiet: Vec<f32> = (0..RATE * 2)
            .map(|i| (i as f32 * 0.05).sin() * 0.001)
            .collect();
        let table = scores(&quiet).unwrap();
        assert_eq!(table.lines().count(), 1 + quiet.len() / HOP);
        assert!(table.lines().last().unwrap().contains("\t-63\t"), "{table}");
    }
}
