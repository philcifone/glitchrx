//! `freeze`: Spectral Freeze (0.5.1, an original; a "freeze" pedal or
//! plugin's trick, which Audacity does not have).
//!
//! One frame of the window, at `at`, is captured: how much of each
//! frequency it holds (its magnitudes). Every frame of the window is then
//! rebuilt with those magnitudes, so that spot's texture is spread across
//! the whole window. With `phases=own` each frame keeps its own phases,
//! which carry where things are: the picture's shapes stay in place,
//! re-textured in the captured spot's grain. With `phases=random` they are
//! thrown away too, and the spot's texture washes over everything, as
//! Paulstretch's frames do. `texture` blends from each frame's own
//! magnitudes to the captured ones: one picture with more or less of the
//! captured grain, not a fade between two pictures (that is opacity).
//!
//! The average (bin 0, and its Hann share of bin 1; see `freqshift`) is
//! each frame's own, so the picture keeps its light and shade. Where a
//! frame has no phase to keep (a flat area, every bin near zero) it takes
//! random ones, or the captured texture would line up into a pulse at
//! every frame. The random phases come from the frame's place in the
//! window, not the seed, so the dice change nothing, as for the filters.

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::fft::{Complex, hann, mirror, plan};
use crate::params::{Kind, ParamSpec};
use crate::rng::{Rng, derive};

const FRAMES: &[&str] = &["512", "1024", "2048", "4096", "8192"];

/// Random phases come from this many evenly spaced angles (as Paulstretch).
const ANGLES: usize = 4096;
/// The fixed seed for those phases (see the module notes).
const PHASE_SEED: u64 = 0x5eed_f7ee_2e00_0001;

pub static INFO: EffectInfo = EffectInfo {
    id: "freeze",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, after the freeze pedal)",
    summary: "Capture one spot's texture and spread it across the window.",
    details: "The frame at `at` (percent into the window) is captured, and every frame is rebuilt \
              with its texture: how much of each size of detail it holds. With `phases=own` \
              (the default) shapes stay in place, re-textured in the captured grain; with \
              `random` the texture washes over them. `texture` sets how much of the captured \
              grain each spot takes, against its own. Light and shade are kept. `frame` is the FFT's frame \
              length in samples: longer captures broader texture.",
    params: &[
        ParamSpec {
            name: "at",
            kind: Kind::Float {
                min: 0.0,
                max: 100.0,
            },
            default: "50",
            help: "where the texture is captured, in percent of the window",
        },
        ParamSpec {
            name: "texture",
            kind: Kind::Float {
                min: 0.0,
                max: 100.0,
            },
            default: "100",
            help: "percent of the captured grain each spot takes, against its own",
        },
        ParamSpec {
            name: "phases",
            kind: Kind::Choice(&["own", "random"]),
            default: "own",
            help: "keep each spot's shapes (own) or wash them out (random)",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "2048",
            help: "FFT frame length in samples: longer captures broader texture",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // A preview captures a frame of other detail; close live, exact on pause.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --freeze at=20,phases=random,frame=4096 photo.jpg",
    build: |p| {
        Ok(Box::new(Freeze {
            at: p.float("at") / 100.0,
            texture: p.float("texture") / 100.0,
            random: p.choice("phases") == "random",
            frame: p.choice("frame").parse().unwrap_or(2048),
        }))
    },
};

struct Freeze {
    /// Where the frame is captured, 0 to 1 of the window.
    at: f64,
    /// How much of the captured magnitudes, 0 to 1.
    texture: f64,
    random: bool,
    /// Frame length at full resolution.
    frame: usize,
}

impl Effect for Freeze {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        let bins = n / 2 + 1;
        let (enc, width, frame) = (w.encoding, w.encoding.width(), w.frame());
        let len = w.frames();
        if len == 0 {
            return Ok(());
        }
        // The captured magnitudes, per channel: the frame centered at `at`.
        let p = plan(n);
        let window = hann(n);
        let start = (self.at * len as f64).round() as isize - (n / 2) as isize;
        let captured: Vec<Vec<f64>> = (0..w.channels)
            .map(|ch| {
                let x: Vec<f64> = (0..n)
                    .map(|i| {
                        let at = mirror(start + i as isize, len) * frame + ch * width;
                        enc.read(&w.bytes[at..at + width]) * window[i]
                    })
                    .collect();
                let mut out = vec![Complex::ZERO; bins];
                let mut work = vec![Complex::ZERO; n / 2];
                p.forward(&x, &mut out, &mut work);
                out[1] = out[1].sub(out[0].scale(-0.5));
                out.iter().map(|b| b.abs()).collect()
            })
            .collect();
        let angles: Vec<Complex> = (0..ANGLES)
            .map(|i| Complex::turns(i as f64 / ANGLES as f64))
            .collect();
        let (texture, random) = (self.texture, self.random);
        let apply = |ch: usize, k: usize, x: &mut [Complex]| {
            let mut r = Rng::new(derive(PHASE_SEED, k as u64));
            let leak = x[0].scale(-0.5);
            x[1] = x[1].sub(leak);
            // "Near zero" against the frame's own level, so it holds in
            // any encoding.
            let tiny = 1e-9 * (x[0].abs() + 1.0);
            for (b, &f) in x.iter_mut().zip(&captured[ch]).skip(1) {
                let own = b.abs();
                let unit = if random || own <= tiny {
                    angles[r.below(ANGLES as u64) as usize]
                } else {
                    b.scale(1.0 / own)
                };
                *b = unit.scale(own + (f - own) * texture);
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
    fn no_texture_changes_nothing() {
        let orig = noise(20_000, 4);
        let mut b = orig.clone();
        run(make(&INFO, "texture=0").as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// Flat on one side, noisy on the other: capturing the noise spreads
    /// grain into the flat side; capturing the flat side calms the noise.
    #[test]
    fn spreads_the_captured_texture() {
        let len = 3 * 20_000;
        let hiss = noise(len, 9);
        let orig: Vec<u8> = (0..len)
            .map(|i| if i < len / 2 { 128 } else { hiss[i] })
            .collect();
        let spread = |b: &[u8]| {
            b.iter()
                .map(|&v| (v as i32 - 128).unsigned_abs() as f64)
                .sum::<f64>()
                / b.len() as f64
        };
        let mut b = orig.clone();
        run(
            make(&INFO, "at=75,frame=512").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        assert!(
            spread(&b[..len / 3]) > 20.0,
            "flat side got {}",
            spread(&b[..len / 3])
        );
        let mut b = orig.clone();
        run(
            make(&INFO, "at=25,frame=512").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        let noisy = &b[len * 2 / 3..];
        assert!(
            spread(noisy) < spread(&orig[len * 2 / 3..]) / 4.0,
            "noisy side kept {}",
            spread(noisy)
        );
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "at=0,phases=random,frame=512",
            "at=100,texture=40,frame=8192",
            "at=33",
        ] {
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
