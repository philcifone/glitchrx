//! `denoise`: Audacity's Noise Reduction (0.5.0), a spectral gate.
//!
//! Audacity learns a "noise profile" from a stretch of noise the user
//! selects first, then, frame by frame, turns down each frequency that is
//! not clearly louder than the noise there. A picture has no stretch of
//! pure noise to point at, so the profile is learned from the window
//! itself: for each frequency, its **noise floor**, the level it stays
//! under in half of the window's frames (its median; a cousin of the
//! "minimum statistics" way of finding noise in a recording without a
//! noise-only part, which takes a lower mark). What runs through most of
//! the window, flat areas and grain, sets the floor; edges and patches of
//! texture rise above it. The lower quarter mark was tried first: noise
//! power varies so much frame to frame that a third of it still passed
//! the default sensitivity.
//!
//! Then each frame, as Audacity does: a frequency below the floor plus
//! `sensitivity` is turned down by `reduction`; a closed frequency's gain
//! is averaged over `smoothing` neighbors each side, so the gate eases
//! open beside what passes rather than leaving single tones ringing. An
//! open one stays fully open: averaged too, a strong wave lost half its
//! level to its own closed neighbors. `output=residue` keeps what was taken
//! out instead (Audacity's Residue), the picture's grain on mid-grey.
//!
//! The floor is found with a histogram per frequency: each power counted
//! in a bucket read straight off its float bits (exponent and two top
//! mantissa bits, about 1 dB wide). Counts add up the same in any order,
//! so the frames can be split across cores and the floor still comes out
//! the same everywhere.

use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::dsp::db_to_gain;
use crate::error::{Error, Result};
use crate::fft::{Complex, hann, mirror, plan};
use crate::params::{Kind, ParamSpec};
use crate::rng::Rng;

const FRAMES: &[&str] = &["512", "1024", "2048", "4096", "8192"];

pub static INFO: EffectInfo = EffectInfo {
    id: "denoise",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Noise Reduction",
    summary: "Turn down whatever is not louder than the picture's own grain: smears, or the grain alone.",
    details: "A spectral gate. The noise profile is learned from the window itself: for each \
              size of detail, the level it stays under in half of the window (its median). \
              Each frame, detail not at least `sensitivity` dB above that is turned down by \
              `reduction` dB, eased open beside what passes over `smoothing` neighbors each side. Strong \
              reductions leave edges standing in soft smears, with the gate's warble along \
              them. `output=residue` keeps only what was taken out: the grain, on mid-grey. \
              `frame` is the FFT's frame length in samples: longer frames gate finer sizes \
              apart but smear further along the row.",
    params: &[
        ParamSpec {
            name: "reduction",
            kind: Kind::Float {
                min: 0.0,
                max: 48.0,
            },
            default: "12",
            help: "dB to turn down what the gate closes on",
        },
        ParamSpec {
            name: "sensitivity",
            kind: Kind::Float {
                min: 0.0,
                max: 24.0,
            },
            default: "6",
            help: "dB above the noise floor detail must reach to pass",
        },
        ParamSpec {
            name: "smoothing",
            kind: Kind::Int { min: 0, max: 12 },
            default: "3",
            help: "neighboring frequencies each side the gains are averaged over",
        },
        ParamSpec {
            name: "output",
            kind: Kind::Choice(&["reduce", "residue"]),
            default: "reduce",
            help: "the picture with the noise turned down, or only what was taken out",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "2048",
            help: "FFT frame length in samples: longer is finer in size, softer in place",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // The floor is learned from what is rendered, and a preview's frames
    // hold other detail than the export's; close live, exact on pause.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --denoise reduction=30,sensitivity=3,output=residue photo.jpg",
    build: |p| {
        Ok(Box::new(Denoise {
            reduction: db_to_gain(-p.float("reduction")),
            // Sensitivity in dB of level is the square in power.
            sensitivity: {
                let g = db_to_gain(p.float("sensitivity"));
                g * g
            },
            smoothing: p.int("smoothing") as usize,
            residue: p.choice("output") == "residue",
            frame: p.choice("frame").parse().unwrap_or(2048),
        }))
    },
};

struct Denoise {
    /// The gain for a closed gate, from `reduction`.
    reduction: f64,
    /// How many times the floor's power a frequency needs to pass.
    sensitivity: f64,
    smoothing: usize,
    residue: bool,
    /// Frame length at full resolution.
    frame: usize,
}

/// A power's histogram bucket: its float bits less the low 50, that is
/// the exponent and the two top mantissa bits (buckets a quarter of an
/// octave of power apart, about 1 dB), offset so the range below is 0 up.
/// Powers are never negative, so their bits rise with them.
const LOW: u64 = (1023 - 80) << 2; // 2^-80, far below 8-bit grain
const BUCKETS: usize = 120 << 2; // up to 2^40, far above any frame's power

fn bucket(p: f64) -> usize {
    ((p.to_bits() >> 50).saturating_sub(LOW) as usize).min(BUCKETS - 1)
}

/// The smallest power in a bucket.
fn bucket_floor(b: usize) -> f64 {
    f64::from_bits((b as u64 + LOW) << 50)
}

impl Denoise {
    /// Each channel's noise floor per bin: the power that half of the
    /// window's frames (laid end to end) stay under at that bin.
    fn floors(&self, w: &Window<'_>, n: usize) -> Result<Vec<Vec<f64>>> {
        use rayon::prelude::*;
        let (enc, width, frame) = (w.encoding, w.encoding.width(), w.frame());
        let len = w.bytes.len() / frame;
        let frames = (len / n).max(1);
        let p = plan(n);
        let window = hann(n);
        let bins = n / 2 + 1;
        let src: &[u8] = w.bytes;
        let cancel = w.cancel;
        (0..w.channels)
            .map(|ch| {
                // Counts per (bin, bucket); integers, so any order sums alike.
                let counts = (0..frames)
                    .into_par_iter()
                    // Each split keeps its own counts (2 MB at 2048), so a
                    // few dozen splits, not one per handful of frames.
                    .with_min_len(frames.div_ceil(64))
                    .try_fold(
                        || {
                            (
                                vec![0u32; bins * BUCKETS],
                                vec![0.0; n],
                                vec![Complex::ZERO; bins],
                                vec![Complex::ZERO; n / 2],
                            )
                        },
                        |(mut c, mut x, mut out, mut work), k| {
                            if cancel() {
                                return Err(Error::Cancelled);
                            }
                            for (i, (v, &wv)) in x.iter_mut().zip(&window).enumerate() {
                                let at = mirror((k * n + i) as isize, len) * frame + ch * width;
                                *v = enc.read(&src[at..at + width]) * wv;
                            }
                            p.forward(&x, &mut out, &mut work);
                            for (j, b) in out.iter().enumerate() {
                                c[j * BUCKETS + bucket(b.re * b.re + b.im * b.im)] += 1;
                            }
                            Ok((c, x, out, work))
                        },
                    )
                    .map(|r| r.map(|t| t.0))
                    .try_reduce(
                        || vec![0u32; bins * BUCKETS],
                        |mut a, b| {
                            for (x, y) in a.iter_mut().zip(&b) {
                                *x += y;
                            }
                            Ok(a)
                        },
                    )?;
                // The half mark: the first bucket the running count reaches it in.
                let mark = frames.div_ceil(2) as u32;
                Ok((0..bins)
                    .map(|j| {
                        let mut seen = 0;
                        let row = &counts[j * BUCKETS..(j + 1) * BUCKETS];
                        let b = row
                            .iter()
                            .position(|&c| {
                                seen += c;
                                seen >= mark
                            })
                            .unwrap_or(BUCKETS - 1);
                        bucket_floor(b + 1) // the bucket's top: under it
                    })
                    .collect())
            })
            .collect()
    }
}

impl Effect for Denoise {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        // Frames shrink with a preview, as the EQ's do.
        let n = super::eq::scaled_frame(w, self.frame);
        let thresholds: Vec<Vec<f64>> = self
            .floors(w, n)?
            .into_iter()
            .map(|f| f.into_iter().map(|p| p * self.sensitivity).collect())
            .collect();
        let (reduction, smoothing, residue) = (self.reduction, self.smoothing, self.residue);
        let bins = n / 2 + 1;
        let apply = |ch: usize, _: usize, x: &mut [Complex]| {
            let thr = &thresholds[ch];
            // Open (1) or closed (the reduction) per bin; the average is
            // always open, so the picture keeps its level.
            let gate: Vec<f64> = x
                .iter()
                .zip(thr)
                .enumerate()
                .map(|(j, (b, &t))| {
                    if j == 0 || b.re * b.re + b.im * b.im >= t {
                        1.0
                    } else {
                        reduction
                    }
                })
                .collect();
            for (j, b) in x.iter_mut().enumerate() {
                let (lo, hi) = (j.saturating_sub(smoothing), (j + smoothing).min(bins - 1));
                // Closed bins ease open beside open ones; open ones stay open.
                let g = (gate[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64).max(gate[j]);
                *b = b.scale(if residue { 1.0 - g } else { g });
            }
        };
        w.spectral(n, n / 4, &apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn buckets_rise_with_power_and_floors_sit_under() {
        let mut last = 0;
        for p in [1e-20, 1e-6, 0.01, 0.0125, 0.5, 1.0, 3.0, 1e6] {
            let b = bucket(p);
            assert!(b >= last, "{p}");
            assert!(bucket_floor(b) <= p && p < bucket_floor(b + 1), "{p}");
            last = b;
        }
        assert_eq!(bucket(0.0), 0);
    }

    #[test]
    fn no_reduction_changes_nothing() {
        let orig = noise(30_000, 4);
        let mut b = orig.clone();
        run(
            make(&INFO, "reduction=0").as_ref(),
            &mut b,
            100,
            Encoding::U8,
        );
        assert_eq!(b, orig);
    }

    /// Faint noise, with a strong slow wave through the last third: the
    /// gate keeps the wave and quiets the noise; the residue is mostly the
    /// noise. (A wave through all of it would set its own floor, and the
    /// gate would take it for noise: the profile is learned from the window.)
    #[test]
    fn keeps_what_stands_out_and_the_residue_is_the_rest() {
        let len = 3 * 40_000;
        let hiss = noise(len, 7);
        let wave = |i: usize| {
            if i < len * 2 / 3 {
                0.0
            } else {
                100.0 * crate::dsp::sin_turns(i as f64 / 300.0)
            }
        };
        let orig: Vec<u8> = (0..len)
            .map(|i| (128.0 + wave(i) + (hiss[i] as f64 - 128.0) * 0.08).round() as u8)
            .collect();
        // How far a result is from the clean wave.
        let off = |b: &[u8]| {
            b.iter()
                .enumerate()
                .map(|(i, &v)| (v as f64 - 128.0 - wave(i)).abs())
                .sum::<f64>()
                / b.len() as f64
        };
        let mut b = orig.clone();
        run(
            make(&INFO, "reduction=30,sensitivity=6").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        assert!(off(&b) < off(&orig) * 0.6, "{} vs {}", off(&b), off(&orig));
        let mut r = orig.clone();
        run(
            make(&INFO, "reduction=30,output=residue").as_ref(),
            &mut r,
            400,
            Encoding::U8,
        );
        let swing = r.iter().map(|&v| (v as f64 - 128.0).abs()).sum::<f64>() / r.len() as f64;
        assert!(swing < 20.0, "residue swings {swing}");
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "frame=512,smoothing=0",
            "reduction=48,sensitivity=24",
            "frame=8192",
        ] {
            let a = {
                let mut b = noise(40_000, 3);
                run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
                b
            };
            let mut b = noise(40_000, 3);
            run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
            assert_eq!(a, b, "{list}");
        }
    }
}
