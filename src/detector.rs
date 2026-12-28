// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finds farts in a 16 kHz mono stream with YAMNet and marks which 10 ms frames hold one.

use std::collections::VecDeque;
use std::sync::Arc;
use tract_onnx::prelude::*;

pub const RATE: usize = 16_000;
/// 10 ms, the unit the gate opens and closes in.
pub const FRAME: usize = RATE / 100;
/// YAMNet scores 0.96 s at a time.
const WINDOW: usize = 96 * FRAME;
const HOP: usize = 24 * FRAME;
/// How long a frame's mark can still change, so the sound must wait at least this long.
pub const DECIDED_AFTER: usize = WINDOW + HOP;

const FART: usize = 55;
/// Classes a chair microphone hears that YAMNet can confuse with a fart: speech, squeak, creak.
const RIVALS: [usize; 3] = [0, 355, 480];
/// Exact zeros between two sounds, 0.5 to 100 ms of them, are a radio link or a driver dropping
/// out, never a room. Talk chopped up like that scores as a fart. A longer silence is a microphone
/// that mutes itself between sounds.
const DROPOUT: std::ops::Range<usize> = RATE / 2000..RATE / 10;
/// 4 s of levels, the background a sound is told apart from.
const HISTORY: usize = 400;

#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    pub score: f32,
    /// The fart score must also be this many times the best score among `RIVALS`.
    pub over_rivals: f32,
    /// Windows quieter than this RMS are never scored.
    pub quietest: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            score: 0.3,
            over_rivals: 1.0,
            quietest: 0.0005,
        }
    }
}

pub struct Detector {
    plan: Arc<TypedRunnableModel>,
    tuning: Tuning,
    window: VecDeque<f32>,
    until_hop: usize,
    frame: Vec<f32>,
    levels: VecDeque<f32>,
    marks: VecDeque<bool>,
    zeros_in_a_row: usize,
    since_dropout: usize,
    was_fart: bool,
    notes: Vec<String>,
    pub last_scores: Vec<f32>,
}

impl Detector {
    pub fn new(tuning: Tuning) -> TractResult<Self> {
        let mut bytes: &[u8] = include_bytes!("yamnet.onnx");
        let plan = tract_onnx::onnx()
            .model_for_read(&mut bytes)?
            .with_input_fact(0, f32::fact([WINDOW]).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Detector {
            plan,
            tuning,
            window: VecDeque::from(vec![0.0; WINDOW]),
            until_hop: HOP,
            frame: Vec::with_capacity(FRAME),
            levels: VecDeque::new(),
            marks: VecDeque::new(),
            zeros_in_a_row: 0,
            since_dropout: WINDOW,
            was_fart: false,
            notes: Vec::new(),
            last_scores: Vec::new(),
        })
    }

    pub fn restart(&mut self) {
        self.window.iter_mut().for_each(|s| *s = 0.0);
        self.until_hop = HOP;
        self.frame.clear();
        self.levels.clear();
        self.marks.clear();
        self.zeros_in_a_row = 0;
        self.since_dropout = WINDOW;
        self.was_fart = false;
    }

    /// Takes the next samples. Marks come out of `take_marks` once they are final.
    pub fn push(&mut self, samples: &[f32]) -> TractResult<()> {
        for &s in samples {
            self.window.pop_front();
            self.window.push_back(s);
            self.watch_for_dropouts(s);
            self.frame.push(s);
            if self.frame.len() == FRAME {
                self.levels.push_back(rms(&self.frame));
                if self.levels.len() > HISTORY {
                    self.levels.pop_front();
                }
                self.marks.push_back(false);
                self.frame.clear();
            }
            self.until_hop -= 1;
            if self.until_hop == 0 {
                self.until_hop = HOP;
                let is_fart = self.is_fart()?;
                if is_fart && !self.was_fart {
                    self.note_scores();
                }
                self.was_fart = is_fart;
                if is_fart && self.since_dropout >= WINDOW {
                    self.mark_loudest_sound();
                }
            }
        }
        Ok(())
    }

    /// The marks no later window can change, oldest first, one per frame.
    pub fn take_marks(&mut self) -> Vec<bool> {
        let settled = self.marks.len().saturating_sub(DECIDED_AFTER / FRAME);
        self.marks.drain(..settled).collect()
    }

    /// What each sound that scored as a fart looked like to the model, for the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn watch_for_dropouts(&mut self, sample: f32) {
        self.since_dropout = self.since_dropout.saturating_add(1);
        if sample == 0.0 {
            self.zeros_in_a_row += 1;
            return;
        }
        if DROPOUT.contains(&self.zeros_in_a_row) {
            self.since_dropout = 0;
        }
        self.zeros_in_a_row = 0;
    }

    fn note_scores(&mut self) {
        let level = 20.0 * rms(self.window.make_contiguous()).log10();
        let score = |i: usize| self.last_scores[i];
        let next = (0..self.last_scores.len())
            .filter(|&i| i != FART)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or_default();
        let verdict = if self.since_dropout < WINDOW {
            "skipped, the sound drops out"
        } else {
            "sounds like a fart"
        };
        let [speech, squeak, creak] = RIVALS.map(score);
        self.notes.push(format!(
            "{verdict}: fart {:.2}, speech {speech:.2}, squeak {squeak:.2}, creak {creak:.2}, \
             best other class {next} at {:.2}, {level:.0} dBFS",
            score(FART),
            score(next),
        ));
    }

    fn is_fart(&mut self) -> TractResult<bool> {
        let input = self.window.make_contiguous();
        self.last_scores.clear();
        if rms(input) < self.tuning.quietest {
            return Ok(false);
        }
        let peak = input.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let scaled: Vec<f32> = input.iter().map(|s| s * 0.5 / peak).collect();
        let out = self
            .plan
            .run(tvec!(Tensor::from_shape(&[WINDOW], &scaled)?.into()))?;
        self.last_scores
            .extend(out[0].to_plain_array_view::<f32>()?.iter());
        let fart = self.last_scores[FART];
        let rival = RIVALS
            .iter()
            .map(|&i| self.last_scores[i])
            .fold(0.0, f32::max);
        Ok(fart >= self.tuning.score && fart >= rival * self.tuning.over_rivals)
    }

    /// Marks the sound around the window's loudest frame, to where it sinks into the background.
    fn mark_loudest_sound(&mut self) {
        const GAP: usize = 12;
        const LEAD: usize = 3;
        let levels = self.levels.make_contiguous();
        let mut sorted = levels.to_vec();
        sorted.sort_by(f32::total_cmp);
        let floor = sorted[sorted.len() / 10];
        let first = levels.len().saturating_sub(WINDOW / FRAME);
        let loudest = (first..levels.len())
            .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
            .unwrap();
        let peak = levels[loudest];
        let limit = (floor * 2.0).max(peak * 0.04).min(peak * 0.5);

        let mut start = loudest;
        for i in (0..loudest).rev() {
            if levels[i] >= limit {
                start = i;
            } else if start - i > GAP {
                break;
            }
        }
        let mut end = loudest;
        for (i, &level) in levels.iter().enumerate().skip(loudest) {
            if level >= limit {
                end = i;
            } else if i - end > GAP {
                break;
            }
        }
        let start = start.saturating_sub(LEAD);
        let end = (end + LEAD).min(levels.len() - 1);
        // Both lists end at the newest frame, and the marks already handed out are past changing.
        let mark_of = |i: usize| (self.marks.len() + i).saturating_sub(levels.len());
        let (from, to) = (mark_of(start), mark_of(end));
        self.marks.range_mut(from..=to).for_each(|m| *m = true);
    }
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_runs_of_zeros_are_dropouts_and_silence_is_not() {
        let after_a_gap_of = |zeros: usize| {
            let mut detector = Detector::new(Tuning::default()).unwrap();
            for s in [vec![0.1; 100], vec![0.0; zeros], vec![0.1; 100]].concat() {
                detector.watch_for_dropouts(s);
            }
            detector.since_dropout < WINDOW
        };
        assert!(!after_a_gap_of(1));
        assert!(after_a_gap_of(RATE / 200));
        assert!(!after_a_gap_of(RATE / 2));
    }

    #[test]
    fn noise_opens_nothing() {
        let mut detector = Detector::new(Tuning::default()).unwrap();
        let mut seed = 1u32;
        let noise: Vec<f32> = (0..RATE * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed as f32 / u32::MAX as f32 - 0.5) * 0.1
            })
            .collect();
        detector.push(&noise).unwrap();
        let marks = detector.take_marks();
        assert_eq!(marks.len(), (noise.len() - DECIDED_AFTER) / FRAME);
        assert!(marks.iter().all(|open| !open));
    }
}
