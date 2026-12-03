//! `phasecrush`: Phase Crush (0.5.1, an original).
//!
//! Bitcrush rounds each sample's level to a few steps. This rounds each
//! frequency's phase instead, to `steps` evenly spaced angles, and leaves
//! how much of it there is alone. Phase is where in the frame a wave's
//! peaks fall, so detail snaps to a coarse grid of positions: edges turn
//! faceted and crystalline, smooth gradients break into ridges, and with
//! 2 steps every wave can only point one way or its opposite.
//!
//! The nearest angle is found without an arctangent (the platform's would
//! break determinism, D-25): of the `steps` unit vectors, the one with the
//! largest dot product with the bin, the first on a tie. The average (bin
//! 0 and its Hann share of bin 1; see `freqshift`) is left alone.

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::fft::Complex;
use crate::params::{Kind, ParamSpec};
use crate::rng::Rng;

const FRAMES: &[&str] = &["256", "512", "1024", "2048", "4096"];

pub static INFO: EffectInfo = EffectInfo {
    id: "phasecrush",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, bitcrush for phases)",
    summary: "Round where each wave's peaks fall to a few positions: faceted, crystalline edges.",
    details: "Bitcrush for phases. Each frame's frequencies keep their strength but their phase, \
              where their peaks fall, is rounded to one of `steps` angles, so detail snaps to a \
              coarse grid: edges facet, gradients break into ridges. Fewer steps is harsher; 2 \
              lets each wave point only one way or the opposite. `frame` is the FFT's frame \
              length in samples: longer frames give longer facets.",
    params: &[
        ParamSpec {
            name: "steps",
            kind: Kind::Int { min: 2, max: 32 },
            default: "6",
            help: "how many angles each phase is rounded to; fewer is harsher",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "512",
            help: "FFT frame length in samples: longer facets",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // A preview's frames are shorter and round at other places; close
    // live, exact on pause.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --phasecrush steps=2,frame=1024 photo.jpg",
    build: |p| {
        Ok(Box::new(PhaseCrush {
            steps: p.int("steps") as usize,
            frame: p.choice("frame").parse().unwrap_or(512),
        }))
    },
};

struct PhaseCrush {
    steps: usize,
    /// Frame length at full resolution.
    frame: usize,
}

impl Effect for PhaseCrush {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        let angles: Vec<Complex> = (0..self.steps)
            .map(|i| Complex::turns(i as f64 / self.steps as f64))
            .collect();
        let apply = |_: usize, _: usize, x: &mut [Complex]| {
            let leak = x[0].scale(-0.5);
            x[1] = x[1].sub(leak);
            for b in x.iter_mut().skip(1) {
                let (mut best, mut top) = (angles[0], f64::NEG_INFINITY);
                for &a in &angles {
                    let dot = b.re * a.re + b.im * a.im;
                    if dot > top {
                        (best, top) = (a, dot);
                    }
                }
                *b = best.scale(b.abs());
            }
            x[1] = x[1].add(leak);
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
    fn flat_stays_flat() {
        let mut b = vec![170u8; 3 * 8000];
        run(make(&INFO, "steps=2").as_ref(), &mut b, 300, Encoding::U8);
        assert!(b.iter().all(|&v| (169..=171).contains(&v)));
    }

    /// More steps change the picture less.
    #[test]
    fn fewer_steps_are_harsher() {
        let orig = noise(3 * 10_000, 5);
        let change = |steps: usize| {
            let mut b = orig.clone();
            run(
                make(&INFO, &format!("steps={steps}")).as_ref(),
                &mut b,
                300,
                Encoding::U8,
            );
            b.iter()
                .zip(&orig)
                .map(|(&x, &y)| (x as i32 - y as i32).unsigned_abs() as u64)
                .sum::<u64>()
        };
        let (two, six, thirty) = (change(2), change(6), change(32));
        assert!(two > six && six > thirty, "{two} {six} {thirty}");
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in ["steps=2,frame=256", "steps=32,frame=4096", "steps=3"] {
            let a = {
                let mut b = noise(30_000, 3);
                run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
                b
            };
            let mut b = noise(30_000, 3);
            run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
            assert_eq!(a, b, "{list}");
        }
    }
}
