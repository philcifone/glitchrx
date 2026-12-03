//! `paulstretch`: Audacity's Paulstretch (0.5.0), after Paul Nasca's
//! extreme time stretch, fitted into the window as `speed` is: the start
//! of the window is stretched across all of it.
//!
//! Each frame of `size` samples is windowed and transformed; its
//! magnitudes are kept and its phases replaced by random ones; then it is
//! transformed back, windowed again and laid down. Frames are laid half a
//! frame apart but read only `1 / stretch` as far apart, so the input
//! moves slowly under the output. Random phases turn whatever was there
//! into a smooth wash with the same balance of broad and fine detail:
//! soft streaks and clouds that keep the window's colors.
//!
//! The phases come from the seed and the frame's index alone, so frames
//! stay independent: blocks of output are built on separate cores, each
//! summing its frames in frame order, and the bytes are the same on any
//! number of cores, as in [`crate::fft::spectral`]. With `step=pixel` (the
//! default) the bytes of a pixel share their phases, so colors hold
//! together instead of breaking into grain.
//!
//! **Ripple.** Windowed, a flat color becomes a slow wave (the window's
//! own shape), and a random phase on that wave ripples flat areas into
//! soft bands. Audio is centered on silence, so in Audacity this only
//! shows on a sound with a DC offset; a picture's colors are offsets
//! everywhere, so here it is a big part of the look. `ripple=on` is
//! Audacity's behavior; `ripple=off` (the default) keeps each frame's average
//! out of the randomizing and puts it back after, so flat areas stay flat.

use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::fft::{Complex, hann, mirror, plan};
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::{Rng, derive};

pub static INFO: EffectInfo = EffectInfo {
    id: "paulstretch",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Paulstretch",
    summary: "Stretch the start of the window across all of it, into soft washes and streaks.",
    details: "The first `1 / stretch` of the window is stretched to fill it: each frame keeps \
              how much of every size of detail it holds and gets random phases, which turns \
              edges and texture into smooth washes in the window's colors. Larger `stretch` \
              reads less of the window, slower; `size` is the frame length (rounded to a power \
              of two in samples, at least 8): larger frames keep broader shapes and stripe more along the \
              rows, smaller ones blur into finer grain. A new seed gives new phases. With \
              `step=pixel` (the default) the bytes of a pixel share their phases, so colors \
              hold; `step=sample` breaks them into colored grain. `ripple=on` (as Audacity \
              does it) ripples flat areas into soft bands; `off` keeps them flat. The defaults \
              are subtle on purpose, a fine grain with nothing stretched, to push from.",
    params: &[
        ParamSpec {
            name: "stretch",
            kind: Kind::Float {
                min: 1.0,
                max: 50.0,
            },
            default: "1",
            help: "how many times longer: the start of the window, slowed to fill it",
        },
        ParamSpec {
            name: "size",
            kind: Kind::Size,
            default: "1px",
            help: "frame length (rows, px, % or bytes): larger keeps broader shapes",
        },
        ParamSpec {
            name: "step",
            kind: Kind::Choice(&["pixel", "sample"]),
            default: "pixel",
            help: "share phases across a pixel (colors hold) or not (colored grain)",
        },
        ParamSpec {
            name: "ripple",
            kind: Kind::Choice(&["on", "off"]),
            default: "off",
            help: "ripple flat areas into soft bands (as Audacity) or keep them flat",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: true,
    // The ripple's bands come from random phases on whole frames, which a
    // smaller raster lays at other places: the live preview is close in
    // color, and settles to the exact render when the user pauses.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --paulstretch stretch=20,size=1024px,ripple=on photo.jpg",
    build: |p| {
        Ok(Box::new(Paulstretch {
            stretch: p.float("stretch"),
            size: p.size("size"),
            pixels: p.choice("step") == "pixel",
            ripple: p.choice("ripple") == "on",
        }))
    },
};

struct Paulstretch {
    stretch: f64,
    size: Bound,
    pixels: bool,
    ripple: bool,
}

/// Output samples (per stream) per block, one core's work.
const BLOCK: usize = 1 << 15;

/// Random phases are drawn from this many evenly spaced angles: finer
/// than the eye or the 8-bit output can tell, and a table lookup instead
/// of a sine and cosine for every bin.
const ANGLES: usize = 4096;

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Effect for Paulstretch {
    fn run(&self, w: &mut Window<'_>, rng: &mut Rng) -> Result<()> {
        use rayon::prelude::*;
        let base = rng.next_u64();
        let (enc, width) = (w.encoding, w.encoding.width());
        let group = if self.pixels {
            w.frame() / gcd(w.frame(), 3) * 3
        } else {
            w.frame()
        };
        let slots = group / width;
        let len = w.bytes.len() / group;
        if len < 2 {
            return Ok(());
        }
        // The frame: `size` at this raster's scale, in groups, rounded to
        // the nearest power of two, 8 to 65536.
        let want = (w.units.to_raster(w.units.full_bytes(self.size)) / group).max(1) as f64;
        let mut n = 8;
        while n < 65536 && (n * 2) as f64 <= want * std::f64::consts::SQRT_2 {
            n *= 2;
        }
        let hs = n / 2;
        let p = plan(n);
        let window = hann(n);
        // Twice windowed at half-frame spacing, the sum of squares repeats
        // every half frame; dividing by it keeps the level steady.
        let norm: Vec<f64> = (0..hs)
            .map(|j| 1.0 / (window[j] * window[j] + window[j + hs] * window[j + hs]))
            .collect();
        let angles: Vec<Complex> = (0..ANGLES)
            .map(|i| Complex::turns(i as f64 / ANGLES as f64))
            .collect();
        let (stretch, ripple) = (self.stretch, self.ripple);
        // Frame k is laid at k * hs - hs and read at k * hs / stretch - hs.
        let read_at = |k: usize| (k as f64 * hs as f64 / stretch).round() as isize - hs as isize;
        let cancel = w.cancel;
        let src: &[u8] = w.bytes;
        let mut out = vec![0u8; w.bytes.len()];

        struct Scratch {
            input: Vec<Vec<f64>>,
            acc: Vec<Vec<f64>>,
            x: Vec<f64>,
            bins: Vec<Complex>,
            work: Vec<Complex>,
            phases: Vec<Complex>,
        }
        out.par_chunks_mut(BLOCK * group)
            .enumerate()
            .try_for_each_init(
                || Scratch {
                    input: vec![Vec::new(); slots],
                    acc: vec![Vec::new(); slots],
                    x: vec![0.0; n],
                    bins: vec![Complex::ZERO; n / 2 + 1],
                    work: vec![Complex::ZERO; n / 2],
                    phases: vec![Complex::ZERO; n / 2 + 1],
                },
                |s, (b, chunk)| {
                    if cancel() {
                        return Err(Error::Cancelled);
                    }
                    let t0 = b * BLOCK;
                    let t1 = t0 + chunk.len() / group;
                    // Frames reaching into [t0, t1), as in fft::spectral.
                    let (k0, k1) = (t0 / hs, (t1 + n - 1) / hs);
                    // The input they read, decoded once per slot.
                    let first = read_at(k0);
                    let span = (read_at(k1 - 1) + n as isize - first) as usize;
                    for (slot, inp) in s.input.iter_mut().enumerate() {
                        inp.clear();
                        inp.extend((0..span).map(|i| {
                            let at = mirror(first + i as isize, len) * group + slot * width;
                            enc.read(&src[at..at + width])
                        }));
                    }
                    for acc in s.acc.iter_mut() {
                        acc.clear();
                        acc.resize(t1 - t0, 0.0);
                    }
                    for k in k0..k1 {
                        // This frame's phases, from the seed and its index
                        // alone; four 12-bit angles from each draw. Bins 0
                        // and n/2 keep theirs (real), so the average holds.
                        let mut r = Rng::new(derive(base, k as u64));
                        let mut bits = 0u64;
                        for (i, ph) in s.phases[1..n / 2].iter_mut().enumerate() {
                            if i % 4 == 0 {
                                bits = r.next_u64();
                            }
                            *ph = angles[(bits & (ANGLES as u64 - 1)) as usize];
                            bits >>= 16;
                        }
                        let lay = (k * hs) as isize - hs as isize;
                        let from = (read_at(k) - first) as usize;
                        let lo = lay.max(t0 as isize);
                        let hi = (lay + n as isize).min(t1 as isize);
                        for (inp, acc) in s.input.iter().zip(s.acc.iter_mut()) {
                            // Without ripple the frame's average stays out of
                            // the randomizing (see the module's notes).
                            let frame = &inp[from..from + n];
                            let mean = if ripple {
                                0.0
                            } else {
                                frame.iter().sum::<f64>() / n as f64
                            };
                            for ((v, &x), &wv) in s.x.iter_mut().zip(frame).zip(&window) {
                                *v = (x - mean) * wv;
                            }
                            p.forward(&s.x, &mut s.bins, &mut s.work);
                            for (bin, ph) in s.bins[1..n / 2].iter_mut().zip(&s.phases[1..n / 2]) {
                                *bin = ph.scale(bin.abs());
                            }
                            p.inverse(&s.bins, &mut s.x, &mut s.work);
                            for t in lo..hi {
                                let i = (t - lay) as usize;
                                acc[t as usize - t0] += (s.x[i] + mean * window[i]) * window[i];
                            }
                        }
                    }
                    for (slot, acc) in s.acc.iter().enumerate() {
                        for (i, &v) in acc.iter().enumerate() {
                            let at = i * group + slot * width;
                            enc.write(v * norm[(t0 + i) % hs], &mut chunk[at..at + width]);
                        }
                    }
                    Ok(())
                },
            )?;
        w.bytes.copy_from_slice(&out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// The window's start, stretched: a picture that is one flat color in
    /// its first eighth and noise after comes out nearly flat throughout.
    #[test]
    fn reads_only_the_start() {
        let e = make(&INFO, "stretch=8,size=64px,ripple=off");
        let px = 16_384;
        let mut b: Vec<u8> = (0..px)
            .flat_map(|i| {
                if i < px / 8 {
                    [200u8, 60, 90]
                } else {
                    [(i * 37 % 251) as u8, 9, 240]
                }
            })
            .collect();
        run(e.as_ref(), &mut b, 512, Encoding::U8);
        let off = b
            .chunks(3)
            .skip(px / 4)
            .take(px / 2)
            .filter(|p| (p[0] as i32 - 200).abs() > 12 || (p[1] as i32 - 60).abs() > 12)
            .count();
        assert!(off < px / 50, "{off} pixels far from the start's color");
    }

    /// Fine detail becomes a smooth wash: neighbors end up much closer
    /// than in noise, and colors hold with step=pixel (all three bytes of
    /// a gray pixel move together).
    #[test]
    fn noise_becomes_a_wash_and_grey_stays_grey() {
        let e = make(&INFO, "stretch=4,size=256px");
        let mut b: Vec<u8> = noise(30_000, 8).iter().flat_map(|&v| [v; 3]).collect();
        let before: f64 = b
            .chunks(3)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[0][0] as f64 - w[1][0] as f64).abs())
            .sum();
        run(e.as_ref(), &mut b, 600, Encoding::U8);
        let after: f64 = b
            .chunks(3)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[0][0] as f64 - w[1][0] as f64).abs())
            .sum();
        assert!(b.chunks(3).all(|p| p[0] == p[1] && p[1] == p[2]));
        assert!(after < before, "{after} vs {before}");
    }

    /// With ripple on (Audacity's way) a flat color ripples; off, it stays.
    #[test]
    fn ripple_bands_flat_areas_unless_off() {
        let flat = vec![200u8; 3 * 8192];
        let spread = |list: &str| {
            let mut b = flat.clone();
            run(make(&INFO, list).as_ref(), &mut b, 512, Encoding::U8);
            b.iter()
                .map(|&v| (v as i32 - 200).unsigned_abs())
                .max()
                .unwrap()
        };
        assert!(spread("size=128px,ripple=on") > 20);
        assert!(spread("size=128px,ripple=off") <= 1);
    }

    #[test]
    fn short_windows_and_every_setting_stay_in_range() {
        for list in [
            "stretch=1",
            "stretch=50,size=10px",
            "step=sample,size=4096px",
        ] {
            let e = make(&INFO, list);
            let mut b = noise(300, 3);
            run(e.as_ref(), &mut b, 100, Encoding::S16Be);
            assert_eq!(b.len(), 300);
        }
    }
}
