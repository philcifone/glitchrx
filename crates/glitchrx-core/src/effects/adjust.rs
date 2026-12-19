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
use crate::params::Params;
use crate::raster::Sample;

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

/// A function of a value on the 0 to 255 scale, giving 0..1.
pub(crate) type ToneFn = Box<dyn Fn(f64) -> f64 + Send + Sync>;

/// The channel tabs of Curves and Levels: RGB, then red, green and blue,
/// applied in that order (as Photoshop's composite and channel curves).
pub(crate) const CHANNEL_TABS: &[&str] = &["rgb", "red", "green", "blue"];

/// Curves or Levels with a curve per channel tab (version 3): an RGB one
/// for all three, then one each for red, green and blue, any of them
/// left out when it changes nothing. Each channel's two are composed into
/// one table, rounding to a sample between them exactly as two steps in a
/// row would, so a step with one curve makes the picture a version 2 step
/// with that `channel` made.
pub(crate) struct ToneCurves {
    master: Option<ToneFn>,
    channel: [Option<ToneFn>; 3],
    eight: [[u8; 256]; 3],
    wide: OnceLock<[Vec<u16>; 3]>,
}

impl ToneCurves {
    pub(crate) fn new(master: Option<ToneFn>, channel: [Option<ToneFn>; 3]) -> ToneCurves {
        let mut eight = [[0u8; 256]; 3];
        for (c, t) in eight.iter_mut().enumerate() {
            for (i, v) in t.iter_mut().enumerate() {
                let m = match &master {
                    Some(f) => to_byte(f(i as f64)),
                    None => i as u8,
                };
                *v = match &channel[c] {
                    Some(f) => to_byte(f(m as f64)),
                    None => m,
                };
            }
        }
        ToneCurves {
            master,
            channel,
            eight,
            wide: OnceLock::new(),
        }
    }

    /// Which channels change at all.
    fn which(&self) -> [bool; 3] {
        let m = self.master.is_some();
        [
            m || self.channel[0].is_some(),
            m || self.channel[1].is_some(),
            m || self.channel[2].is_some(),
        ]
    }

    pub(crate) fn run(&self, w: &mut Window<'_>) -> Result<()> {
        let which = self.which();
        if which == [false; 3] {
            return Ok(());
        }
        let t = &self.eight;
        per_pixel(w, |px| {
            for c in 0..3 {
                if which[c] {
                    px[c] = t[c][px[c] as usize];
                }
            }
        })
    }

    pub(crate) fn run16(&self, w: &mut Window<'_, u16>) -> Result<()> {
        let which = self.which();
        if which == [false; 3] {
            return Ok(());
        }
        let t = self.wide.get_or_init(|| {
            std::array::from_fn(|c| {
                (0..=u16::MAX)
                    .map(|v| {
                        let m = match &self.master {
                            Some(f) => u16::of_unit(f(v as f64 / 257.0)),
                            None => v,
                        };
                        match &self.channel[c] {
                            Some(f) => u16::of_unit(f(m as f64 / 257.0)),
                            None => m,
                        }
                    })
                    .collect()
            })
        });
        per_pixel(w, |px| {
            for c in 0..3 {
                if which[c] {
                    px[c] = t[c][px[c] as usize];
                }
            }
        })
    }
}

/// 0..1 to a byte, rounding half up and clamping.
pub(crate) fn to_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Brightness 0..1 with the Rec. 709 weights (as pixel sorting uses).
pub(crate) fn luma(r: f64, g: f64, b: f64) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
