//! `pitch`: Audacity's Change Pitch (0.5.0), the length kept.
//!
//! Audacity's default method is SoundTouch's: stretch the sound in time
//! without changing its pitch (WSOLA), then resample it back to its
//! length, which moves the pitch. Here, in a picture:
//!
//! 1. **Stretch (WSOLA).** The stream is cut into overlapping pieces
//!    (`size` long, half overlapping) and laid back down at a new spacing:
//!    pitch up spaces them wider than they were read, so detail repeats.
//!    Each piece is read from where it best continues the one before,
//!    searched for near its nominal place (waveform similarity), so the
//!    joins fall where the picture agrees with itself; where it cannot,
//!    the seams show, and they are part of the look.
//! 2. **Resample.** The stretched stream is read back at `factor` times
//!    the speed, between samples by linear interpolation, as `speed` does:
//!    detail squeezes (pitch up) or widens (pitch down), and the window
//!    keeps its length.
//!
//! With `step=pixel` (the default) the samples of a pixel move together,
//! as in `speed`, so colors hold: each byte of a pixel is its own stream,
//! but every stream is cut at the same places.
//!
//! Speed (0.4.2's rule: threads where the bytes cannot change). Each piece
//! is placed by looking at the one before, a chain that cannot be split
//! across cores as it stands. So the output is cut into fixed blocks, each
//! starting a chain of its own at its first piece's nominal place: blocks
//! run on separate cores, and as where the blocks fall depends only on the
//! window, not on the number of cores, the bytes are the same on any.

use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::dsp::pow;
use crate::error::{Error, Result};
use crate::fft::mirror;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

pub static INFO: EffectInfo = EffectInfo {
    id: "pitch",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Change Pitch",
    summary: "Shift the pitch, keeping the length: detail squeezes and repeats in pieces, with seams.",
    details: "Up by `semitones` (12 is an octave, twice the frequency) squeezes detail and repeats \
              it; down widens it. The window is cut into overlapping pieces `size` long, each \
              laid where it best continues the last (Audacity's default, SoundTouch's WSOLA), \
              then read back faster or slower to keep the length; the seams between pieces \
              are part of the look, and larger pieces repeat larger stretches. With \
              `step=pixel` (the default) whole pixels move together, so colors hold; \
              `step=sample` lets the samples drift across R, G and B.",
    params: &[
        ParamSpec {
            name: "semitones",
            kind: Kind::Float {
                min: -24.0,
                max: 24.0,
            },
            default: "7",
            help: "up (squeezes, repeats) or down (widens); 12 is an octave",
        },
        ParamSpec {
            name: "size",
            kind: Kind::Size,
            default: "64px",
            help: "the length of each piece (rows, px, % or bytes)",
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
    example: "glitchrx --pitch semitones=12,size=40px photo.jpg",
    build: |p| {
        Ok(Box::new(Pitch {
            factor: pow(2.0, p.float("semitones") / 12.0),
            size: p.size("size"),
            pixels: p.choice("step") == "pixel",
        }))
    },
};

struct Pitch {
    /// The frequency ratio, 2^(semitones / 12).
    factor: f64,
    size: Bound,
    pixels: bool,
}

/// Output samples (per stream) per block: each block is one core's work and
/// starts its own chain of pieces.
const BLOCK: usize = 1 << 15;

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Effect for Pitch {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.factor == 1.0 {
            return Ok(());
        }
        let r = self.factor;
        // Pieces are read every half piece / r and laid every half piece;
        // output t reads the stretch at t * r.
        stretch(w, self.pixels, self.size, false, |hs, _| {
            let ha = hs as f64 / r;
            Course {
                read: Box::new(move |t| t as f64 * r),
                nominal: Box::new(move |m| (m as f64 * ha).round() as isize),
            }
        })
    }
}

/// How a stretch runs, for [`stretch`]: given the half piece and the
/// stream's length, where output sample `t` reads the stretched stream
/// (rising), and where piece `m` (laid at `m * half`) nominally starts in
/// the input (rising).
pub(crate) struct Course {
    pub read: Box<dyn Fn(usize) -> f64 + Sync>,
    pub nominal: Box<dyn Fn(isize) -> isize + Sync>,
}

/// WSOLA, shared by `pitch`, `tempo` and `slide` (0.5.0): lay pieces of
/// `size`, half overlapping, each where it best continues the last near
/// where `course` says it should start, then read the stretch back where
/// `course` says. Input past the window's end wraps to its start (`wrap`,
/// as `speed` does) or mirrors back into it.
pub(crate) fn stretch(
    w: &mut Window<'_>,
    pixels: bool,
    size: Bound,
    wrap: bool,
    course: impl FnOnce(usize, usize) -> Course,
) -> Result<()> {
    use rayon::prelude::*;
    let (enc, width) = (w.encoding, w.encoding.width());
    // A group is what moves as one: a frame, or with step=pixel whole
    // pixels too (the least common multiple of the frame and 3 bytes).
    // Each sample slot of a group is a stream.
    let group = if pixels {
        w.frame() / gcd(w.frame(), 3) * 3
    } else {
        w.frame()
    };
    let slots = group / width;
    let len = w.bytes.len() / group;
    if len < 2 {
        return Ok(());
    }
    // The piece: `size` at this raster's scale, in groups, even, at
    // least 8.
    let bytes = w.units.to_raster(w.units.full_bytes(size));
    let piece = ((bytes / group).max(8) + 1) & !1;
    let hs = piece / 2; // laid down every half piece
    let seek = (piece / 4).max(2) as isize; // searched either side
    let Course { read, nominal } = course(hs, len);
    // Periodic Hann: two halves overlapping by half sum to exactly 1.
    let window = crate::fft::hann(piece);
    // Before the window's start input mirrors back into it; past its end
    // it wraps to the start (`wrap`, for a stretch that reads further than
    // the window, as `speed` does) or mirrors.
    let edge = |t: isize| {
        if wrap && t >= len as isize {
            t.rem_euclid(len as isize) as usize
        } else {
            mirror(t, len)
        }
    };
    let cancel = w.cancel;
    let src: &[u8] = w.bytes;
    let mut out = vec![0u8; w.bytes.len()];

    struct Scratch {
        /// The block's input, per slot, decoded once: `span` samples
        /// from `first`.
        input: Vec<Vec<f64>>,
        /// The stretched stream, per slot, over what the block reads.
        acc: Vec<Vec<f64>>,
    }
    out.par_chunks_mut(BLOCK * group)
        .enumerate()
        .try_for_each_init(
            || Scratch {
                input: vec![Vec::new(); slots],
                acc: vec![Vec::new(); slots],
            },
            |s, (b, chunk)| {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let t0 = b * BLOCK;
                let t1 = t0 + chunk.len() / group;
                // Output reads the stretched stream between u0 and u1
                // (one past, for the interpolation).
                let u0 = read(t0) as isize;
                let u1 = read(t1 - 1) as isize + 2;
                // Pieces laid at m * hs that reach into [u0, u1).
                let m0 = (u0 - piece as isize).div_euclid(hs as isize) + 1;
                let m1 = u1.div_euclid(hs as isize) + 1;
                // Input those pieces may read, with the search either side.
                let first = nominal(m0) - seek;
                let span = (nominal(m1) + seek + piece as isize - first) as usize;
                for (slot, inp) in s.input.iter_mut().enumerate() {
                    inp.clear();
                    inp.extend((0..span).map(|i| {
                        let at = edge(first + i as isize) * group + slot * width;
                        enc.read(&src[at..at + width])
                    }));
                }
                for acc in s.acc.iter_mut() {
                    acc.clear();
                    acc.resize((u1 - u0) as usize, 0.0);
                }
                // Lay the pieces down, each where it best continues the last.
                let mut prev: Option<isize> = None;
                for m in m0..m1 {
                    let at = match prev {
                        None => nominal(m),
                        Some(p) => best(&s.input, first, p + hs as isize, nominal(m), seek, hs),
                    };
                    prev = Some(at);
                    let lay = m * hs as isize; // where it goes in the stretch
                    let lo = lay.max(u0);
                    let hi = (lay + piece as isize).min(u1);
                    for (inp, acc) in s.input.iter().zip(s.acc.iter_mut()) {
                        let from = (at - first) as usize;
                        for u in lo..hi {
                            let i = (u - lay) as usize;
                            acc[(u - u0) as usize] += inp[from + i] * window[i];
                        }
                    }
                }
                // Read the stretch back.
                for (slot, acc) in s.acc.iter().enumerate() {
                    for t in t0..t1 {
                        let u = read(t);
                        let k = u as isize;
                        let frac = u - k as f64;
                        let a = acc[(k - u0) as usize];
                        let b2 = acc[(k + 1 - u0) as usize];
                        let at = (t - t0) * group + slot * width;
                        enc.write(a + (b2 - a) * frac, &mut chunk[at..at + width]);
                    }
                }
                Ok(())
            },
        )?;
    w.bytes.copy_from_slice(&out);
    Ok(())
}

/// Where to read the next piece: within `seek` of `nominal`, the start
/// whose first half looks most like `target`'s (the input that would have
/// followed the last piece). Similarity is the correlation over every slot,
/// divided by the candidate's own size so loud stretches do not win for
/// being loud. A coarse pass every few samples on every fourth sample, then
/// a fine pass around the best: the same answer on every machine, as all
/// of it is plain arithmetic in a fixed order.
fn best(
    input: &[Vec<f64>],
    first: isize,
    target: isize,
    nominal: isize,
    seek: isize,
    hs: usize,
) -> isize {
    let score = |cand: isize, stride: usize| {
        let (c, t) = ((cand - first) as usize, (target - first) as usize);
        let (mut dot, mut energy) = (0.0, 0.0);
        for inp in input {
            for i in (0..hs).step_by(stride) {
                let (x, y) = (inp[c + i], inp[t + i]);
                dot += x * y;
                energy += x * x;
            }
        }
        dot / (energy + 1e-9).sqrt()
    };
    let coarse = (seek / 8).max(1);
    let (mut at, mut top) = (nominal, f64::NEG_INFINITY);
    let mut cand = nominal - seek;
    while cand <= nominal + seek {
        let v = score(cand, 4);
        if v > top {
            (at, top) = (cand, v);
        }
        cand += coarse;
    }
    let centre = at;
    top = f64::NEG_INFINITY;
    for cand in (centre - coarse).max(nominal - seek)..=(centre + coarse).min(nominal + seek) {
        let v = score(cand, 1);
        if v > top {
            (at, top) = (cand, v);
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn no_shift_changes_nothing() {
        let e = make(&INFO, "semitones=0");
        let orig = noise(9000, 5);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 300, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// An octave up doubles a steady wave's frequency: a ramp repeating
    /// every 64 pixels comes out repeating every 32.
    #[test]
    fn an_octave_up_halves_the_period() {
        let e = make(&INFO, "semitones=12,size=256px");
        let px = 20_000;
        let wave: Vec<u8> = (0..px).flat_map(|i| [((i % 64) * 4) as u8; 3]).collect();
        let mut b = wave.clone();
        run(e.as_ref(), &mut b, 600, Encoding::U8);
        // Compare a stretch away from the edges with itself 32 px on.
        let red: Vec<f64> = b.chunks(3).map(|p| p[0] as f64).collect();
        let near = |shift: usize| {
            (4000..8000)
                .map(|i| (red[i] - red[i + shift]).abs())
                .sum::<f64>()
                / 4000.0
        };
        assert!(
            near(32) < near(16) / 4.0,
            "32: {}, 16: {}",
            near(32),
            near(16)
        );
        // Colors hold: the three bytes of a pixel stay equal.
        assert!(b.chunks(3).all(|p| p[0] == p[1] && p[1] == p[2]));
    }

    #[test]
    fn stays_in_range_for_short_windows_and_every_shift() {
        for st in ["-24", "-5", "3", "24"] {
            let e = make(&INFO, &format!("semitones={st},size=40px"));
            let mut b = noise(150, 2);
            run(e.as_ref(), &mut b, 50, Encoding::S16Le);
            assert_eq!(b.len(), 150);
        }
    }
}
