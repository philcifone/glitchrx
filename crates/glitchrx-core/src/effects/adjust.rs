//! Shared parts of the adjustments (the `adjust` group, SPEC D-49): the
//! photo tools that are not glitches at all. Levels, curves, hue and
//! saturation, and color balance work on whole RGB pixels like pixel
//! sorting, and are ordinary steps, so masks, opacity and placement apply
//! to them as to any other step.
//!
//! Like everything else they use basic `f64` operations only (D-25), and
//! where an output depends on one channel value alone they compute a
//! 256-entry table once and look every pixel up in it.
//!
//! At 16 bits (D-97) they work on the full samples: the same functions of
//! a value on the 0 to 255 scale, read at v / 257, so their settings mean
//! the same at both depths. A table then has 65,536 entries, made the first
//! time a 16-bit picture needs it.

use std::sync::OnceLock;

use super::Window;
use crate::error::{Error, Result};
use crate::params::{Kind, ParamSpec, Params};
use crate::raster::Sample;

/// Which colors an adjustment changes.
pub(crate) const CHANNEL: ParamSpec = ParamSpec {
    name: "channel",
    kind: Kind::Choice(&["rgb", "red", "green", "blue"]),
    default: "rgb",
    help: "which colors it changes: all three, or one",
};

/// The channels `channel` selects, as R, G, B.
pub(crate) fn channels(p: &Params) -> [bool; 3] {
    match p.choice("channel") {
        "red" => [true, false, false],
        "green" => [false, true, false],
        "blue" => [false, false, true],
        _ => [true, true, true],
    }
}

/// Pixels in a block: the work one core takes at a time, and how often
/// the cancel flag is checked.
const BLOCK: usize = 1 << 16;

/// Run `f` on every pixel of the window, blocks of pixels shared out over
/// the cores (0.4.2 phase 3c). Each pixel is worked out from itself alone,
/// so the bytes are the same whichever core does it, and in any order.
pub(crate) fn per_pixel<S: Sample>(
    w: &mut Window<'_, S>,
    f: impl Fn(&mut [S]) + Sync,
) -> Result<()> {
    use rayon::prelude::*;
    let cancel = w.cancel;
    w.bytes.par_chunks_mut(BLOCK * 3).try_for_each(|block| {
        if cancel() {
            return Err(Error::Cancelled);
        }
        block.chunks_exact_mut(3).for_each(&f);
        Ok(())
    })
}

/// Map the selected channels of every pixel through `table`, one entry
/// for every value the samples can take (256, or 65,536).
pub(crate) fn apply_table<S: Sample>(
    w: &mut Window<'_, S>,
    table: &[S],
    which: [bool; 3],
) -> Result<()> {
    per_pixel(w, |px| {
        for c in 0..3 {
            if which[c] {
                px[c] = table[px[c].to_u32() as usize];
            }
        }
    })
}

/// An adjustment that maps each channel value on its own (levels,
/// curves): its function, its 8-bit table, and its 16-bit table once
/// needed.
pub(crate) struct Curve {
    which: [bool; 3],
    f: Box<dyn Fn(f64) -> f64 + Send + Sync>,
    eight: [u8; 256],
    wide: OnceLock<Vec<u16>>,
}

impl Curve {
    /// `f` takes a value on the 0 to 255 scale (fractional at 16 bits) and
    /// gives 0..1.
    pub(crate) fn new(which: [bool; 3], f: impl Fn(f64) -> f64 + Send + Sync + 'static) -> Curve {
        let eight = table(&f);
        Curve {
            which,
            f: Box::new(f),
            eight,
            wide: OnceLock::new(),
        }
    }

    pub(crate) fn run(&self, w: &mut Window<'_>) -> Result<()> {
        apply_table(w, &self.eight, self.which)
    }

    pub(crate) fn run16(&self, w: &mut Window<'_, u16>) -> Result<()> {
        let t = self.wide.get_or_init(|| {
            (0..=u16::MAX)
                .map(|v| u16::of_unit((self.f)(v as f64 / 257.0)))
                .collect()
        });
        apply_table(w, t, self.which)
    }
}

/// A table from a function of the input value (0 to 255, as a float) to
/// an output in 0..1.
pub(crate) fn table(f: impl Fn(f64) -> f64) -> [u8; 256] {
    let mut t = [0u8; 256];
    for (i, v) in t.iter_mut().enumerate() {
        *v = to_byte(f(i as f64));
    }
    t
}

/// 0..1 to a byte, rounding half up and clamping.
pub(crate) fn to_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Brightness 0..1 with the Rec. 709 weights (as pixel sorting uses).
pub(crate) fn luma(r: f64, g: f64, b: f64) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
