//! `drag`: Brightness Drag (0.5.1, an original), a delay whose length
//! follows the picture.
//!
//! An echo reads the signal a fixed distance back. Here the distance
//! changes sample by sample with the picture's own brightness there:
//! bright areas read from further back, so they drag the picture behind
//! them, and dark ones barely move (or the reverse, `follow=dark`). As the
//! brightness flows, so does the delay, and the picture warps along its
//! own tones into smears that follow its shapes. In a studio this is a
//! delay "modulated by its own input", a cousin of the flanger, whose
//! delay follows a steady wave instead.
//!
//! The brightness is averaged over `smooth` first (a box average), so the
//! drag flows instead of jittering pixel to pixel. Reads fall between
//! samples and are blended linearly, as `speed`'s are. Each output sample
//! depends only on the input, so the window is cut into fixed blocks run
//! on every core, the same bytes on any number.

use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::fft::mirror;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

pub static INFO: EffectInfo = EffectInfo {
    id: "drag",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, a delay modulated by its input)",
    summary: "A delay that follows the picture's brightness: bright areas drag the picture behind them.",
    details: "Each sample reads the window from up to `depth` back, as far as its brightness \
              says: the brightest read the full `depth`, the darkest none (`follow=dark` the \
              reverse). The brightness is averaged over `smooth` first, so the drag flows along \
              shapes; small `smooth` tears and frays. With `step=pixel` (the default) whole \
              pixels move together, so colors hold; `step=sample` lets the samples drift across \
              R, G and B.",
    params: &[
        ParamSpec {
            name: "depth",
            kind: Kind::Size,
            default: "24px",
            help: "the furthest back a sample reads, where it is brightest (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "smooth",
            kind: Kind::Size,
            default: "4px",
            help: "the brightness is averaged over this, so the drag flows (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "follow",
            kind: Kind::Choice(&["bright", "dark"]),
            default: "bright",
            help: "bright areas drag furthest, or dark ones",
        },
        ParamSpec {
            name: "step",
            kind: Kind::Choice(&["pixel", "sample"]),
            default: "pixel",
            help: "move whole pixels (colors hold) or single samples (colors drift)",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    exact_preview: false,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --drag depth=3rows,smooth=20px photo.jpg",
    build: |p| {
        Ok(Box::new(Drag {
            depth: p.size("depth"),
            smooth: p.size("smooth"),
            bright: p.choice("follow") == "bright",
            pixels: p.choice("step") == "pixel",
        }))
    },
};

struct Drag {
    depth: Bound,
    smooth: Bound,
    bright: bool,
    pixels: bool,
}

/// Groups (see below) per block: one core's share, fixed so the bytes do
/// not depend on the number of cores.
const BLOCK: usize = 1 << 15;

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Effect for Drag {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        use rayon::prelude::*;
        let (enc, width) = (w.encoding, w.encoding.width());
        // A group moves as one: a frame, or with step=pixel whole pixels
        // too (the least common multiple of the frame and 3 bytes).
        let group = if self.pixels {
            w.frame() / gcd(w.frame(), 3) * 3
        } else {
            w.frame()
        };
        let slots = group / width;
        let len = w.bytes.len() / group;
        let in_groups = |b: Bound| w.units.to_raster(w.units.full_bytes(b)) as f64 / group as f64;
        let depth = in_groups(self.depth);
        if len < 2 || depth <= 0.0 {
            return Ok(());
        }
        // The brightness average reaches `half` groups either side.
        let half = (in_groups(self.smooth) / 2.0) as isize;
        let count = (2 * half + 1) as f64;
        let bright = self.bright;
        let src: &[u8] = w.bytes;
        // A group's brightness, 0 (black) to 1 (white): the mean of its
        // samples, mirrored back into the window past its ends.
        let level = |g: isize| {
            let at = mirror(g, len) * group;
            (0..slots)
                .map(|s| enc.read(&src[at + s * width..at + (s + 1) * width]))
                .sum::<f64>()
                / slots as f64
                * 0.5
                + 0.5
        };
        let cancel = w.cancel;
        let mut out = vec![0u8; w.bytes.len()];
        out.par_chunks_mut(BLOCK * group)
            .enumerate()
            .try_for_each(|(b, chunk)| {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let t0 = (b * BLOCK) as isize;
                // A running sum of brightness over [t - half, t + half],
                // begun afresh at each block's start.
                let mut sum: f64 = (t0 - half..=t0 + half).map(level).sum();
                for i in 0..chunk.len() / group {
                    let t = t0 + i as isize;
                    if i > 0 {
                        sum += level(t + half) - level(t - half - 1);
                    }
                    let l = (sum / count).clamp(0.0, 1.0);
                    let u = t as f64 - depth * if bright { l } else { 1.0 - l };
                    let k = u.floor();
                    let frac = u - k;
                    let (a, c) = (
                        mirror(k as isize, len) * group,
                        mirror(k as isize + 1, len) * group,
                    );
                    for s in 0..slots {
                        let o = s * width;
                        let x = enc.read(&src[a + o..a + o + width]);
                        let y = enc.read(&src[c + o..c + o + width]);
                        let at = i * group + o;
                        enc.write(x + (y - x) * frac, &mut chunk[at..at + width]);
                    }
                }
                Ok(())
            })?;
        w.bytes.copy_from_slice(&out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// A flat color drags by the same amount everywhere: still flat.
    #[test]
    fn flat_stays_flat() {
        let orig = vec![200u8; 3 * 5000];
        let mut b = orig.clone();
        run(make(&INFO, "").as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// Black never moves with follow=bright; white reads `depth` back.
    #[test]
    fn bright_reads_further_back() {
        // Black then a white stretch with a dark mark 10 px into it.
        let mut px = vec![0u8; 600];
        px[300..].fill(255);
        px[310] = 0;
        let orig: Vec<u8> = px.iter().flat_map(|&v| [v, v, v]).collect();
        let mut b = orig.clone();
        run(
            make(&INFO, "depth=4px,smooth=1px").as_ref(),
            &mut b,
            600,
            Encoding::U8,
        );
        assert_eq!(&b[..3 * 290], &orig[..3 * 290], "black stays put");
        // Deep in the white the mark shows up again, about 4 px later.
        let at = (300..600).filter(|&p| b[3 * p] < 128).collect::<Vec<_>>();
        assert!(at.iter().any(|&p| (313..=315).contains(&p)), "{at:?}");
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "depth=3rows,smooth=1",
            "follow=dark,step=sample",
            "depth=1,smooth=50px",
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
