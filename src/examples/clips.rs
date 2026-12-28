// SPDX-License-Identifier: AGPL-3.0-or-later
// For tuning: per raw f32 16 kHz mono clip, its best fart score, the seconds and the share of its
// energy let through, and its length. SCORE, RIVAL and QUIET override the tuning, GAIN the level.
use pierumikki::detector::*;
fn env(name: &str, or: f32) -> f32 {
    std::env::var(name)
        .map(|g| g.parse().unwrap())
        .unwrap_or(or)
}
fn main() {
    let gain = env("GAIN", 1.0);
    let t = Tuning {
        score: env("SCORE", 0.2),
        over_rivals: env("RIVAL", 0.0),
        quietest: env("QUIET", 0.0005),
    };
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f).unwrap();
        let clip = raw
            .as_chunks()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b) * gain);
        let mut seed = 1u32;
        let mut x = vec![0.0; 32000];
        x.extend(clip);
        x.resize(x.len() + 32000, 0.0);
        let clip = 32000..x.len() - 32000;
        for (i, s) in x.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if clip.contains(&i) && *s == 0.0 {
                continue;
            }
            *s += (seed as f32 / u32::MAX as f32 - 0.5) * 0.001;
        }
        let mut d = Detector::new(t).unwrap();
        let (mut marks, mut best) = (vec![], 0f32);
        for c in x.chunks(FRAME) {
            d.push(c).unwrap();
            best = best.max(d.last_scores.get(55).copied().unwrap_or(0.0));
            marks.extend(d.take_marks());
        }
        let (mut total, mut passed, mut frames) = (0f64, 0f64, 0);
        for (i, c) in x.as_chunks::<FRAME>().0.iter().enumerate() {
            let e: f64 = c.iter().map(|s| (*s as f64).powi(2)).sum();
            total += e;
            if marks.get(i).copied().unwrap_or(false) {
                passed += e;
                frames += 1;
            }
        }
        let name = std::path::Path::new(&f)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        println!(
            "{name},{best:.3},{:.2},{:.3},{:.1}",
            frames as f64 / 100.0,
            passed / total,
            x.len() as f32 / 16000.0 - 4.0
        );
    }
}
