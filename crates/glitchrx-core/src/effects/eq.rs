//! `eq`: Filter Curve EQ (0.5.0), after Audacity's effect of that name: a
//! gain drawn against frequency, the general form of bass, treble and the
//! pass filters.
//!
//! In a picture, frequency is the size of detail along the rows, so the
//! curve's axis is a size, as the filters' cutoff is: from detail 4096 px
//! across at the left to half a pixel at the right, on a log scale (each
//! halving of the size the same distance along). Up is gain: the middle
//! (128) changes nothing, the top boosts by about 24 dB (16 times), the
//! bottom cuts by 24 dB.
//!
//! It runs on the FFT ([`crate::fft::spectral`]): each frame's bins are
//! multiplied by the curve's gain at their size. The gains are real, so
//! nothing shifts sideways, unlike the filters, which smear to the right.

use super::curves::{eval, tangents};
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::dsp::{db_to_gain, ln};
use crate::error::Result;
use crate::fft::Complex;
use crate::params::{Kind, ParamSpec};
use crate::rng::Rng;

/// The curve's middle: no change.
pub const FLAT: f64 = 128.0;
/// Decibels per curve unit up or down from the middle: 3/16, exact in
/// binary, so 0 and 255 are -24 and about +23.8 dB.
pub const DB_PER_UNIT: f64 = 0.1875;
/// log2 of the size at the curve's left end (4096 px) and right end
/// (half a pixel).
const LEFT: f64 = 12.0;
const RIGHT: f64 = -1.0;

const FRAMES: &[&str] = &["1024", "2048", "4096", "8192", "16384"];

pub static INFO: EffectInfo = EffectInfo {
    id: "eq",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Filter Curve EQ",
    summary: "Boost or cut detail by its size, along a curve you draw.",
    details: "`points` lists `SIZE:GAIN` pairs from 0 to 255, joined by `/`. Across, size: 0 is \
              broad shapes about 4096 px across, 255 is detail half a pixel wide, on a log scale. \
              Up, gain: 128 changes nothing, 255 boosts by about 24 dB, 0 cuts by 24 dB. The \
              default raises detail about 4 px across by 15 dB, bringing out texture; \
              `0:128/255:128` is flat, `0:128/180:128/255:0` softens the finest detail, `0:60/120:128/255:200` drops broad shading and sharpens. Unlike the \
              filters nothing smears sideways. `frame` is the FFT's frame length in samples: \
              longer frames separate sizes more finely but blur where in the row a change lands.",
    params: &[
        ParamSpec {
            name: "points",
            kind: Kind::EqCurve,
            default: "0:128/150:128/196:208/240:128/255:128",
            help: "SIZE:GAIN pairs, 0 to 255, sizes rising, joined by /; 128 is no change",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "4096",
            help: "FFT frame length in samples: longer is finer in size, softer in place",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // In Mono, R, G and B alternate every sample, a size no smaller raster
    // can hold, as for the filters; the live preview is close and settles
    // to the exact render when the user pauses.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --eq points=0:128/170:128/255:20 photo.jpg",
    build: |p| {
        let pts: Vec<(f64, f64)> = p
            .curve("points")
            .iter()
            .map(|&(x, y)| (x as f64, y as f64))
            .collect();
        let slopes = tangents(&pts);
        Ok(Box::new(Eq {
            pts,
            slopes,
            frame: p.choice("frame").parse().unwrap_or(4096),
        }))
    },
};

struct Eq {
    /// The points in curve units (0..=255 each way) and their tangents.
    pts: Vec<(f64, f64)>,
    slopes: Vec<f64>,
    /// Frame length at full resolution.
    frame: usize,
}

impl Eq {
    /// The gain for a size of `px` pixels: the curve read at that size's
    /// place on the axis, in dB, as a factor.
    /// An infinite size (the average, bin 0) reads the left end.
    fn gain(&self, px: f64) -> f64 {
        let x = if px.is_finite() {
            (LEFT - ln(px) / std::f64::consts::LN_2) * 255.0 / (LEFT - RIGHT)
        } else {
            f64::NEG_INFINITY
        };
        db_to_gain((eval(&self.pts, &self.slopes, x) - FLAT) * DB_PER_UNIT)
    }
}

/// An FFT frame of `frame` samples at full size, shrunk with a preview
/// to the nearest power of two (at least 64), so it covers about the same
/// stretch of the picture.
pub(crate) fn scaled_frame(w: &Window<'_>, frame: usize) -> usize {
    let scale = w.units.width as f64 / w.units.full_width.max(1) as f64;
    if scale >= 1.0 {
        return frame;
    }
    let want = frame as f64 * scale;
    let mut n = 64;
    while (n * 2) as f64 <= want * std::f64::consts::SQRT_2 {
        n *= 2;
    }
    n.min(frame)
}

impl Effect for Eq {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        // A preview is narrower than the export: the same detail spans
        // fewer samples. Frames shrink with it (to a power of two), and each
        // bin is read at the size it stands for in the export.
        let scale = w.units.width as f64 / w.units.full_width.max(1) as f64;
        let n = scaled_frame(w, self.frame);
        // Pixels per sample in this raster's stream: a frame of samples
        // covers `frame` bytes, three bytes to a pixel.
        let px_per_sample = w.frame() as f64 / 3.0;
        // On a scaled preview with colors taking turns (Mono, Stereo), a
        // bin stands for the frequency the export hears there: its shapes
        // scaled, R, G and B's alternation kept (`filters::at_full_size`).
        // Scaling the whole frequency put the default's boost of 4 px
        // detail on that alternation and swung the colors (0.5.0).
        let alternation = super::filters::alternation(w);
        // A bin's gain depends only on its index: worked out once per
        // window, then every frame multiplies by the same list.
        let gains: Vec<f64> = (0..=n / 2)
            .map(|k| {
                if k == 0 {
                    // The average: broader than any size, the curve's left end.
                    return self.gain(f64::INFINITY);
                }
                // Bin k repeats every n / k samples here.
                let f = k as f64 / n as f64;
                match alternation {
                    Some(g) => self.gain(px_per_sample / super::filters::at_full_size(f, g, scale)),
                    None => self.gain(n as f64 / k as f64 * px_per_sample / scale),
                }
            })
            .collect();
        let apply = |_: usize, _: usize, bins: &mut [Complex]| {
            for (b, &g) in bins.iter_mut().zip(&gains) {
                *b = b.scale(g);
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
    fn flat_changes_nothing() {
        let e = make(&INFO, "points=0:128/255:128");
        let orig = noise(30_000, 4);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn the_axis_runs_from_broad_to_fine() {
        let e = Eq {
            pts: vec![(0.0, 0.0), (255.0, 255.0)],
            slopes: tangents(&[(0.0, 0.0), (255.0, 255.0)]),
            frame: 4096,
        };
        // Broad shapes at the left (cut), fine detail at the right (boost).
        assert!((e.gain(4096.0) - db_to_gain(-24.0)).abs() < 1e-9);
        assert!(e.gain(f64::INFINITY) < e.gain(100.0));
        assert!(e.gain(100.0) < e.gain(2.0));
        assert!((e.gain(0.5) - db_to_gain(127.0 * DB_PER_UNIT)).abs() < 1e-9);
    }

    #[test]
    fn cutting_fine_detail_smooths_and_cutting_everything_silences() {
        // Fine noise loses most of its spread when the fine end is cut.
        let spread = |b: &[u8]| {
            let m = b.iter().map(|&v| v as f64).sum::<f64>() / b.len() as f64;
            b.iter().map(|&v| (v as f64 - m).abs()).sum::<f64>() / b.len() as f64
        };
        let orig = noise(60_000, 9);
        let e = make(&INFO, "points=0:128/150:128/200:0/255:0");
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 200, Encoding::U8);
        assert!(
            spread(&b) < spread(&orig) / 3.0,
            "{} vs {}",
            spread(&b),
            spread(&orig)
        );
        // -24 dB everywhere: a sixteenth of the swing about mid-grey.
        let e = make(&INFO, "points=0:0/255:0");
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 200, Encoding::U8);
        assert!(b.iter().all(|&v| (120..=136).contains(&v)));
    }
}
