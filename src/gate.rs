// SPDX-License-Identifier: AGPL-3.0-or-later
//! Holds the microphone back until the detector has decided, then plays only the marked parts.

use crate::detector::{DECIDED_AFTER, Detector, FRAME, RATE as MODEL_RATE};
use crate::memory::Memory;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const RATE: usize = 48_000;
const DOWN: usize = RATE / MODEL_RATE;
const OUT_FRAME: u64 = (FRAME * DOWN) as u64;
/// The detector's own wait plus 100 ms for its work and for the audio buffers.
const DELAY: u64 = (DECIDED_AFTER * DOWN + RATE / 10) as u64;
/// Sound kept between the two ends, 85 ms. The microphone runs on its own clock, so its buffers
/// arrive at other moments than the call asks for them, and the two slowly drift apart.
const CUSHION: u64 = 4096;
const FADE: f32 = 1.0 / (RATE as f32 * 0.01);

enum Work {
    Samples(Vec<f32>),
    /// The microphone stopped, so what comes next does not follow what came before.
    Restart(u32),
    /// Write out what the memory holds.
    Save,
}

pub struct Gate {
    held: VecDeque<f32>,
    /// How many samples have come in, and which of them plays next.
    heard: u64,
    next: u64,
    marks: VecDeque<bool>,
    first_mark: u64,
    gain: f32,
    /// Waiting for the cushion to fill.
    filling: bool,
    run: u32,
    work: Sender<Work>,
    decided: Receiver<(u32, Vec<bool>)>,
}

impl Gate {
    pub fn new(mut detector: Detector, mut memory: Option<Memory>) -> Self {
        let (work, jobs) = channel();
        let (done, decided) = channel();
        std::thread::spawn(move || {
            let mut down = Downsampler::new();
            let mut run = 0;
            for job in jobs {
                match job {
                    Work::Restart(r) => {
                        run = r;
                        down = Downsampler::new();
                        detector.restart();
                        if let Some(memory) = &mut memory {
                            memory.forget();
                        }
                    }
                    Work::Save => match &memory {
                        Some(memory) => memory.save(),
                        None => println!("nothing to save, --keep was not given"),
                    },
                    Work::Samples(s) => {
                        let samples = down.push(&s);
                        if let Some(memory) = &mut memory {
                            memory.add(&samples);
                        }
                        detector.push(&samples).expect("YAMNet failed");
                        for note in detector.take_notes() {
                            println!("{note}");
                        }
                        let marks = detector.take_marks();
                        if !marks.is_empty() && done.send((run, marks)).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Gate {
            held: VecDeque::new(),
            heard: 0,
            next: 0,
            marks: VecDeque::new(),
            first_mark: 0,
            gain: 0.0,
            filling: true,
            run: 0,
            work,
            decided,
        }
    }

    pub fn restart(&mut self) {
        self.held.clear();
        self.marks.clear();
        (self.heard, self.next, self.first_mark, self.gain) = (0, 0, 0, 0.0);
        self.filling = true;
        self.run += 1;
        self.work
            .send(Work::Restart(self.run))
            .expect("the detector thread ended");
    }

    pub fn save(&self) {
        self.work
            .send(Work::Save)
            .expect("the detector thread ended");
    }

    pub fn hear(&mut self, samples: Vec<f32>) {
        self.heard += samples.len() as u64;
        self.held.extend(&samples);
        self.work
            .send(Work::Samples(samples))
            .expect("the detector thread ended");
        // Nothing plays while the output is paused, so old sound must not pile up.
        while self.held.len() as u64 > DELAY + RATE as u64 {
            self.held.pop_front();
            self.next += 1;
        }
    }

    pub fn play(&mut self, out: &mut [f32]) {
        for (run, marks) in self.decided.try_iter() {
            if run == self.run {
                self.marks.extend(marks);
            }
        }
        let due = (self.heard + 1).saturating_sub(DELAY);
        let ready = due.saturating_sub(self.next);
        // The drift is made up for only while nothing plays.
        if self.gain == 0.0 {
            if ready > 2 * CUSHION {
                let late = ready - CUSHION;
                self.next += late;
                self.held.drain(..late as usize);
            }
            self.filling = ready < if self.filling { CUSHION } else { CUSHION / 4 };
            if self.filling {
                out.fill(0.0);
                return;
            }
        }
        for o in out {
            if self.next >= due {
                *o = 0.0;
                continue;
            }
            let frame = self.next / OUT_FRAME;
            while self.first_mark < frame && !self.marks.is_empty() {
                self.marks.pop_front();
                self.first_mark += 1;
            }
            let open = self.first_mark == frame && self.marks.front() == Some(&true);
            self.gain = (self.gain + if open { FADE } else { -FADE }).clamp(0.0, 1.0);
            *o = self.held.pop_front().unwrap_or(0.0) * self.gain;
            self.next += 1;
        }
    }

    pub fn is_open(&self) -> bool {
        self.gain > 0.0
    }
}

/// 48 kHz to 16 kHz with a windowed sinc low-pass at 7.2 kHz.
struct Downsampler {
    taps: Vec<f32>,
    line: VecDeque<f32>,
    skip: usize,
}

impl Downsampler {
    fn new() -> Self {
        const N: usize = 95;
        const CUT: f64 = 7_200.0 / RATE as f64;
        use std::f64::consts::PI;
        let taps: Vec<f64> = (0..N)
            .map(|i| {
                let x = i as f64 - (N / 2) as f64;
                let sinc = if x == 0.0 {
                    2.0 * CUT
                } else {
                    (2.0 * PI * CUT * x).sin() / (PI * x)
                };
                let hann = 0.5 - 0.5 * (2.0 * PI * (i as f64 + 0.5) / N as f64).cos();
                sinc * hann
            })
            .collect();
        let sum: f64 = taps.iter().sum();
        Downsampler {
            taps: taps.iter().map(|t| (t / sum) as f32).collect(),
            line: VecDeque::from(vec![0.0; N]),
            skip: 0,
        }
    }

    fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(samples.len() / DOWN + 1);
        for &s in samples {
            self.line.pop_front();
            self.line.push_back(s);
            self.skip += 1;
            if self.skip == DOWN {
                self.skip = 0;
                out.push(self.line.iter().zip(&self.taps).map(|(a, b)| a * b).sum());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level_after_downsampling(hz: f32) -> f32 {
        let tone: Vec<f32> = (0..RATE)
            .map(|i| (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        let out = Downsampler::new().push(&tone);
        assert_eq!(out.len(), MODEL_RATE);
        out[1000..].iter().fold(0.0, |m, s| m.max(s.abs()))
    }

    /// Runs the two ends for five minutes on clocks `drift` apart, with a second of sound let
    /// through every ten, and counts the silent samples inside those seconds.
    fn gaps_when_the_clocks_differ_by(drift: f64) -> usize {
        // Quieter than anything the detector scores.
        const SOUND: f32 = 0.0001;
        let mut gate = Gate::new(Detector::new(Default::default()).unwrap(), None);
        // The marks set here stand, not the detector's.
        gate.run = 1;
        gate.marks = (0..30_000).map(|frame| frame % 1000 >= 900).collect();
        let (mut arrived, mut gaps, mut played, mut silent) = (0.0, 0, 0, RATE);
        let mut out = [0.0; 512];
        for _ in 0..300 * RATE / out.len() {
            arrived += out.len() as f64 * (1.0 + drift);
            if arrived >= 1024.0 {
                arrived -= 1024.0;
                gate.hear(vec![SOUND; 1024]);
            }
            gate.play(&mut out);
            for s in out {
                if s == 0.0 {
                    silent += 1;
                    continue;
                }
                // A longer silence lies between two of the seconds.
                if silent < RATE {
                    gaps += silent;
                }
                (silent, played) = (0, played + 1);
            }
        }
        assert!(played > 25 * RATE, "played only {played} samples");
        gaps
    }

    #[test]
    fn plays_without_gaps_though_the_microphone_has_its_own_clock() {
        for drift in [0.0, 0.0003, -0.0003] {
            assert_eq!(gaps_when_the_clocks_differ_by(drift), 0, "drift {drift}");
        }
    }

    #[test]
    fn keeps_what_the_model_hears_and_drops_what_would_alias() {
        assert!((level_after_downsampling(500.0) - 1.0).abs() < 0.01);
        assert!(level_after_downsampling(10_000.0) < 0.01);
    }
}
