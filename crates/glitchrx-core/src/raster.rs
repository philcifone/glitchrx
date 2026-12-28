//! The raster: a decoded image as raw samples, the thing every effect edits.
//!
//! Layout: R, G, B for each pixel, pixels left to right, rows top to
//! bottom, no padding. At 8 bits each sample is a byte, exactly what an
//! uncompressed RGB TIFF stores, which is what Audacity saw when Phil
//! imported TIFFs as raw audio.
//!
//! At 16 bits (0.6.0, D-97) each sample is a native `u16` in the same
//! order, one per channel, so sample `i` of a 16-bit raster is the same
//! channel of the same pixel as byte `i` of an 8-bit one. Sizes and
//! windows are measured in that shared geometry at both depths.

use std::fmt::Debug;

use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One color channel's value: `u8` (8 bits) or `u16` (16 bits).
///
/// Sealed in practice: the engine is written for exactly these two, and
/// each knows how to become the other.
pub trait Sample: Copy + Default + PartialEq + Eq + Debug + Send + Sync + 'static {
    /// Bits per sample: 8 or 16.
    const BITS: u32;
    /// The brightest value: 255 or 65,535.
    const MAX: u32;
    fn to_u32(self) -> u32;
    /// From `0..=MAX` (the caller keeps it in range).
    fn from_u32(v: u32) -> Self;
    /// This value at 8 bits, rounded as decoding a 16-bit file always has
    /// (see [`reduce`]).
    fn to_8(self) -> u8;
    /// An 8-bit value at this depth: itself, or times 257 (exact: 255
    /// becomes 65,535).
    fn from_8(v: u8) -> Self;

    /// 0..1, for the photo steps' arithmetic.
    #[inline]
    fn unit(self) -> f64 {
        self.to_u32() as f64 / Self::MAX as f64
    }

    /// From 0..1, rounding half up and clamping. At 8 bits this is the
    /// adjustments' `to_byte`, unchanged.
    #[inline]
    fn of_unit(v: f64) -> Self {
        Self::from_u32((v.clamp(0.0, 1.0) * Self::MAX as f64 + 0.5) as u32)
    }

    /// The raster as 8 bits: borrowed when it already is.
    fn narrow(r: &Raster<Self>) -> std::borrow::Cow<'_, Raster<u8>>;
    /// The raster as 16 bits, if it is.
    fn wide(r: &Raster<Self>) -> Option<&Raster<u16>>;
    /// The samples as what they are, for code that works differently at
    /// each depth.
    fn view(s: &mut [Self]) -> Samples<'_>;
}

/// Samples of one depth or the other (see [`Sample::view`]).
pub enum Samples<'a> {
    Eight(&'a mut [u8]),
    Sixteen(&'a mut [u16]),
}

impl Sample for u8 {
    const BITS: u32 = 8;
    const MAX: u32 = 255;
    #[inline]
    fn to_u32(self) -> u32 {
        self as u32
    }
    #[inline]
    fn from_u32(v: u32) -> u8 {
        v as u8
    }
    #[inline]
    fn to_8(self) -> u8 {
        self
    }
    #[inline]
    fn from_8(v: u8) -> u8 {
        v
    }
    fn narrow(r: &Raster<u8>) -> std::borrow::Cow<'_, Raster<u8>> {
        std::borrow::Cow::Borrowed(r)
    }
    fn wide(_: &Raster<u8>) -> Option<&Raster<u16>> {
        None
    }
    fn view(s: &mut [u8]) -> Samples<'_> {
        Samples::Eight(s)
    }
}

impl Sample for u16 {
    const BITS: u32 = 16;
    const MAX: u32 = 65_535;
    #[inline]
    fn to_u32(self) -> u32 {
        self as u32
    }
    #[inline]
    fn from_u32(v: u32) -> u16 {
        v as u16
    }
    #[inline]
    fn to_8(self) -> u8 {
        reduce(self)
    }
    #[inline]
    fn from_8(v: u8) -> u16 {
        v as u16 * 257
    }
    fn narrow(r: &Raster<u16>) -> std::borrow::Cow<'_, Raster<u8>> {
        std::borrow::Cow::Owned(r.to_8())
    }
    fn wide(r: &Raster<u16>) -> Option<&Raster<u16>> {
        Some(r)
    }
    fn view(s: &mut [u16]) -> Samples<'_> {
        Samples::Sixteen(s)
    }
}

/// 16 bits to 8, rounded (not truncated): `round(v * 255 / 65535)`. What
/// decoding a 16-bit file has always done, so a 16-bit picture's 8-bit
/// view is exactly what earlier versions worked on.
#[inline]
pub fn reduce(v: u16) -> u8 {
    ((v as u32 * 255 + 32767) / 65535) as u8
}

/// Every sample at 8 bits ([`Sample::to_8`]), over the cores.
pub fn to_8<S: Sample>(s: &[S]) -> Vec<u8> {
    s.par_iter().map(|v| v.to_8()).collect()
}

/// How many bits each channel has while a setlist runs (D-97). A setlist
/// says `depth = 16` for 16; without it, 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Depth {
    #[default]
    Eight,
    Sixteen,
}

impl Depth {
    pub fn bits(self) -> u32 {
        match self {
            Depth::Eight => 8,
            Depth::Sixteen => 16,
        }
    }

    pub fn from_bits(bits: u32) -> Option<Depth> {
        match bits {
            8 => Some(Depth::Eight),
            16 => Some(Depth::Sixteen),
            _ => None,
        }
    }

    pub fn is_eight(&self) -> bool {
        *self == Depth::Eight
    }
}

impl Serialize for Depth {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(self.bits())
    }
}

impl<'de> Deserialize<'de> for Depth {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Depth, D::Error> {
        let bits = u32::deserialize(d)?;
        Depth::from_bits(bits)
            .ok_or_else(|| serde::de::Error::custom(format!("depth must be 8 or 16, not {bits}")))
    }
}

/// A picture of either depth, as a setlist's render gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Eight(Raster),
    Sixteen(Raster16),
}

impl Picture {
    pub fn depth(&self) -> Depth {
        match self {
            Picture::Eight(_) => Depth::Eight,
            Picture::Sixteen(_) => Depth::Sixteen,
        }
    }

    pub fn size(&self) -> (usize, usize) {
        match self {
            Picture::Eight(r) => (r.width, r.height),
            Picture::Sixteen(r) => (r.width, r.height),
        }
    }

    /// At 8 bits: itself, or rounded.
    pub fn to_8(&self) -> std::borrow::Cow<'_, Raster> {
        match self {
            Picture::Eight(r) => std::borrow::Cow::Borrowed(r),
            Picture::Sixteen(r) => std::borrow::Cow::Owned(r.to_8()),
        }
    }

    /// Encoded as `format` (see `codec::encode_with`: TIFF and PNG keep 16
    /// bits).
    pub fn encode_with(
        &self,
        format: crate::codec::Format,
        icc: Option<&[u8]>,
        settings: &crate::codec::EncodeSettings,
    ) -> crate::error::Result<Vec<u8>> {
        match self {
            Picture::Eight(r) => crate::codec::encode_with(r, format, icc, settings),
            Picture::Sixteen(r) => crate::codec::encode_with(r, format, icc, settings),
        }
    }
}

/// An RGB image, 8 bits per channel unless said otherwise.
///
/// `Raster` alone is the 8-bit one, as it always was; [`Raster16`] holds
/// 16 bits. The field keeps its old name, `bytes`, so code written for
/// 8 bits still compiles; at 16 bits it holds `u16` samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster<S = u8> {
    pub width: usize,
    pub height: usize,
    /// `width * height * 3` samples.
    pub bytes: Vec<S>,
}

/// A 16-bit RGB image (see [`Raster`]).
pub type Raster16 = Raster<u16>;

impl Raster<u8> {
    /// An 8-bit raster. Only for 8 bits, so `Raster::new(w, h, vec![0;
    /// n])` still knows its type, as before 0.6.0 (`HashMap::new` does the
    /// same); [`Raster::from_samples`] takes either depth.
    pub fn new(width: usize, height: usize, bytes: Vec<u8>) -> Raster {
        Raster::from_samples(width, height, bytes)
    }

    /// This picture at 16 bits: each value times 257, exactly.
    pub fn to_16(&self) -> Raster16 {
        Raster::from_samples(
            self.width,
            self.height,
            self.bytes.par_iter().map(|&v| u16::from_8(v)).collect(),
        )
    }
}

impl Raster<u16> {
    /// This picture at 8 bits, rounded ([`reduce`]).
    pub fn to_8(&self) -> Raster {
        Raster::new(self.width, self.height, to_8(&self.bytes))
    }

    /// A 16-bit raster (see [`Raster::from_samples`]).
    pub fn new16(width: usize, height: usize, samples: Vec<u16>) -> Raster16 {
        Raster::from_samples(width, height, samples)
    }
}

impl<S: Sample> Raster<S> {
    /// A raster of either depth, from `width * height * 3` samples.
    pub fn from_samples(width: usize, height: usize, bytes: Vec<S>) -> Raster<S> {
        assert_eq!(bytes.len(), width * height * 3, "raster size mismatch");
        Raster {
            width,
            height,
            bytes,
        }
    }

    /// Samples per row (bytes, at 8 bits).
    pub fn row_bytes(&self) -> usize {
        self.width * 3
    }

    /// Apply an EXIF orientation (1-8) so the raster is upright.
    ///
    /// Cameras store a sideways photo as-is and set a tag saying how to turn
    /// it. Effects work along rows, so the raster must be upright first or
    /// "rows" would run down the picture.
    pub fn orient(self, orientation: u8) -> Raster<S> {
        if !(2..=8).contains(&orientation) {
            return self;
        }
        let (w, h) = (self.width, self.height);
        let swap = orientation >= 5;
        let (ow, oh) = if swap { (h, w) } else { (w, h) };
        let mut out = vec![S::default(); self.bytes.len()];
        for oy in 0..oh {
            for ox in 0..ow {
                // Where display pixel (ox, oy) comes from in the stored image.
                let (sx, sy) = match orientation {
                    2 => (w - 1 - ox, oy),
                    3 => (w - 1 - ox, h - 1 - oy),
                    4 => (ox, h - 1 - oy),
                    5 => (oy, ox),
                    6 => (oy, h - 1 - ox),
                    7 => (w - 1 - oy, h - 1 - ox),
                    _ => (w - 1 - oy, ox), // 8
                };
                let s = (sy * w + sx) * 3;
                let d = (oy * ow + ox) * 3;
                out[d..d + 3].copy_from_slice(&self.bytes[s..s + 3]);
            }
        }
        Raster::from_samples(ow, oh, out)
    }

    /// A copy of the `w` x `h` rectangle whose top-left pixel is `(x, y)`.
    /// The rectangle is clipped to the raster, and is at least 1 x 1. Used
    /// for zoomed previews, which show part of a full-resolution render.
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Raster<S> {
        let x = x.min(self.width.saturating_sub(1));
        let y = y.min(self.height.saturating_sub(1));
        let w = w.clamp(1, self.width - x);
        let h = h.clamp(1, self.height - y);
        let row = self.row_bytes();
        let mut bytes = Vec::with_capacity(w * h * 3);
        for r in y..y + h {
            let start = r * row + x * 3;
            bytes.extend_from_slice(&self.bytes[start..start + w * 3]);
        }
        Raster::from_samples(w, h, bytes)
    }

    /// The raster turned `turns` quarter turns clockwise (0 to 3; more go
    /// round again). A clockwise turn takes pixel (x, y) of a `w` x `h`
    /// raster to (h - 1 - y, x): its left column becomes the top row.
    /// Pixels are only moved, never changed.
    pub fn turned(&self, turns: u8) -> Raster<S> {
        let (w, h) = (self.width, self.height);
        let turns = turns % 4;
        if turns == 0 {
            return self.clone();
        }
        let (tw, th) = if turns == 2 { (w, h) } else { (h, w) };
        let mut bytes = Vec::with_capacity(self.bytes.len());
        // Each pixel of the turned raster, row by row, read from where it
        // was in this one.
        for ty in 0..th {
            for tx in 0..tw {
                let (x, y) = match turns {
                    1 => (ty, h - 1 - tx),
                    2 => (w - 1 - tx, h - 1 - ty),
                    _ => (w - 1 - ty, tx),
                };
                let i = (y * w + x) * 3;
                bytes.extend_from_slice(&self.bytes[i..i + 3]);
            }
        }
        Raster::from_samples(tw, th, bytes)
    }

    /// The size that fits inside `max_w` x `max_h` keeping the aspect ratio
    /// (never larger than the raster itself).
    pub fn fit(&self, max_w: usize, max_h: usize) -> (usize, usize) {
        fit_size(self.width, self.height, max_w, max_h)
    }

    /// Downscale to fit `max_w` x `max_h` (see [`Raster::fit`]).
    pub fn downscale(&self, max_w: usize, max_h: usize) -> Raster<S> {
        let (w, h) = self.fit(max_w, max_h);
        self.resize(w, h)
    }

    /// Shrink to exactly `ow` x `oh` (each no larger than the raster) by
    /// averaging the source pixels that cover each output pixel (a box
    /// filter). Good enough for previews and thumbnails, and fast.
    ///
    /// Callers that already chose a size must use this rather than
    /// [`Raster::downscale`]: `fit` is not idempotent (fitting 480x320 into
    /// 200x200 gives 200x133, but fitting it into 200x133 gives 199x133,
    /// since the rounding flips which side limits).
    ///
    /// At 16 bits every value rounds to exactly what shrinking the 8-bit
    /// picture gives (D-97): where the finer average would round to the
    /// next level, it takes that 8-bit level instead. Otherwise a work size
    /// would shift a few values by one level, which a glitch downstream can
    /// turn into a visible difference.
    pub fn resize(&self, ow: usize, oh: usize) -> Raster<S> {
        let (ow, oh) = (
            ow.clamp(1, self.width.max(1)),
            oh.clamp(1, self.height.max(1)),
        );
        if (ow, oh) == (self.width, self.height) {
            return self.clone();
        }
        let mut out = vec![S::default(); ow * oh * 3];
        // 64-bit sums: a big shrink of 16-bit samples overflows 32 bits.
        // (The same integer arithmetic either way, so 8-bit results are
        // what they always were.)
        let mut acc = vec![0u64; ow * 3];
        // The same sums of the values at 8 bits (16 bits only).
        let wide = S::BITS > 8;
        let mut acc8 = vec![0u64; if wide { ow * 3 } else { 0 }];
        let mut counts = vec![0u64; ow];
        // Source column range for each output column, computed once.
        let cols: Vec<(usize, usize)> = (0..ow)
            .map(|ox| {
                let a = ox * self.width / ow;
                let b = ((ox + 1) * self.width / ow).max(a + 1);
                (a, b)
            })
            .collect();
        for oy in 0..oh {
            let y0 = oy * self.height / oh;
            let y1 = ((oy + 1) * self.height / oh).max(y0 + 1);
            acc.iter_mut().for_each(|v| *v = 0);
            acc8.iter_mut().for_each(|v| *v = 0);
            counts.iter_mut().for_each(|v| *v = 0);
            for sy in y0..y1 {
                let row = &self.bytes[sy * self.width * 3..(sy + 1) * self.width * 3];
                for (ox, &(a, b)) in cols.iter().enumerate() {
                    for px in row[a * 3..b * 3].chunks_exact(3) {
                        acc[ox * 3] += px[0].to_u32() as u64;
                        acc[ox * 3 + 1] += px[1].to_u32() as u64;
                        acc[ox * 3 + 2] += px[2].to_u32() as u64;
                        if wide {
                            acc8[ox * 3] += px[0].to_8() as u64;
                            acc8[ox * 3 + 1] += px[1].to_8() as u64;
                            acc8[ox * 3 + 2] += px[2].to_8() as u64;
                        }
                    }
                    counts[ox] += (b - a) as u64;
                }
            }
            let dst = &mut out[oy * ow * 3..(oy + 1) * ow * 3];
            for ox in 0..ow {
                let n = counts[ox];
                for c in 0..3 {
                    let mut v = S::from_u32(((acc[ox * 3 + c] + n / 2) / n) as u32);
                    if wide {
                        let level = ((acc8[ox * 3 + c] + n / 2) / n) as u8;
                        if v.to_8() != level {
                            v = S::from_8(level);
                        }
                    }
                    dst[ox * 3 + c] = v;
                }
            }
        }
        Raster::from_samples(ow, oh, out)
    }

    /// Shrink to exactly `ow` x `oh`, **for showing on screen only**: as
    /// [`Raster::resize`], but a source pixel lying across two output
    /// pixels is shared between them by how much of it each covers.
    ///
    /// `resize` cuts at whole pixels, which puts each output pixel up to
    /// one source pixel off its place, differently at each size: a picture
    /// not much larger than the screen moved by up to two thirds of a
    /// screen pixel when its sharp render replaced the quick one. Here
    /// every size agrees on where things are. Exports, work sizes and
    /// anything else fixed to the byte stay with `resize`.
    ///
    /// At 16 bits it keeps `resize`'s promise too: every value rounds to
    /// what shrinking the 8-bit picture gives.
    pub fn shrink_exact(&self, ow: usize, oh: usize) -> Raster<S> {
        let (w, h) = (self.width, self.height);
        let (ow, oh) = (ow.clamp(1, w.max(1)), oh.clamp(1, h.max(1)));
        if (ow, oh) == (w, h) {
            return self.clone();
        }
        // For each output pixel, the first source one it covers, and the
        // share of the output pixel each covered one fills (adding to 1).
        let spans = |from: usize, to: usize| -> Vec<(usize, Vec<f32>)> {
            let step = from as f64 / to as f64;
            (0..to)
                .map(|i| {
                    let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
                    let first = a as usize;
                    let last = (b.ceil() as usize).min(from);
                    let share = |k: usize| (b.min((k + 1) as f64) - a.max(k as f64)) / step;
                    (first, (first..last).map(|k| share(k) as f32).collect())
                })
                .collect()
        };
        let (xs, ys) = (spans(w, ow), spans(h, oh));
        let mut out = vec![S::default(); ow * oh * 3];
        // A summed source row per thread, used again for each output row.
        out.par_chunks_exact_mut(ow * 3).zip(&ys).for_each_init(
            || vec![0f32; w * 3],
            |line, (row, (y0, wy))| {
                // The rows it covers, added up, then along the sum.
                line.fill(0.0);
                for (k, wt) in wy.iter().enumerate() {
                    let from = &self.bytes[(y0 + k) * w * 3..][..w * 3];
                    for (l, &v) in line.iter_mut().zip(from) {
                        *l += wt * v.to_u32() as f32;
                    }
                }
                for (px, (x0, wx)) in row.chunks_exact_mut(3).zip(&xs) {
                    let mut sum = [0f32; 3];
                    for (p, wt) in line[x0 * 3..].chunks_exact(3).zip(wx) {
                        for c in 0..3 {
                            sum[c] += wt * p[c];
                        }
                    }
                    for c in 0..3 {
                        px[c] = S::from_u32(((sum[c] + 0.5) as u32).min(S::MAX));
                    }
                }
            },
        );
        if S::BITS > 8 {
            // Where the finer average would round to the next 8-bit level,
            // the 8-bit picture's level instead (D-97, see `resize`).
            let eight = S::narrow(self).shrink_exact(ow, oh);
            for (v, &level) in out.iter_mut().zip(&eight.bytes) {
                if v.to_8() != level {
                    *v = S::from_8(level);
                }
            }
        }
        Raster::from_samples(ow, oh, out)
    }

    /// Shrink to exactly `ow` x `oh` (each no larger than the raster) for a
    /// print: slower than [`Raster::resize`], and clean at any ratio.
    ///
    /// `resize` averages whole pixels, so at 1.5 to 1 one new pixel takes in
    /// two old ones and the next only one, and slanted lines come out
    /// ragged. Here each new pixel weighs every old one near it by a
    /// Catmull-Rom curve as wide as the shrink asks, which also keeps edges
    /// crisp. Rows first, then columns.
    pub fn shrink(&self, ow: usize, oh: usize) -> Raster<S> {
        let (ow, oh) = (ow.clamp(1, self.width), oh.clamp(1, self.height));
        if (ow, oh) == (self.width, self.height) {
            return self.clone();
        }
        let columns = shrink_weights(self.width, ow);
        let mut narrow = vec![0f32; ow * self.height * 3];
        narrow
            .par_chunks_mut(ow * 3)
            .zip(self.bytes.par_chunks(self.width * 3))
            .for_each(|(out, row)| {
                for (px, (first, weights)) in out.chunks_exact_mut(3).zip(&columns) {
                    for (c, v) in px.iter_mut().enumerate() {
                        let from = row[first * 3 + c..].iter().step_by(3);
                        let sum: f64 = from.zip(weights).map(|(s, w)| s.unit() * w).sum();
                        *v = sum as f32;
                    }
                }
            });
        let rows = shrink_weights(self.height, oh);
        let mut out = vec![S::default(); ow * oh * 3];
        out.par_chunks_mut(ow * 3)
            .zip(&rows)
            .for_each(|(out, (first, weights))| {
                let mut sums = vec![0f64; ow * 3];
                for (k, w) in weights.iter().enumerate() {
                    let row = &narrow[(first + k) * ow * 3..][..ow * 3];
                    sums.iter_mut()
                        .zip(row)
                        .for_each(|(s, v)| *s += f64::from(*v) * w);
                }
                out.iter_mut()
                    .zip(sums)
                    .for_each(|(v, s)| *v = S::of_unit(s));
            });
        Raster::from_samples(ow, oh, out)
    }

    /// Enlarge to exactly `ow` x `oh` (each no smaller than the raster) by
    /// repeating pixels (nearest neighbour): hard edges, no new colors.
    /// Integer arithmetic only, so it is the same everywhere.
    pub fn enlarge(&self, ow: usize, oh: usize) -> Raster<S> {
        let (ow, oh) = (ow.max(self.width), oh.max(self.height));
        if (ow, oh) == (self.width, self.height) {
            return self.clone();
        }
        let cols: Vec<usize> = (0..ow).map(|ox| ox * self.width / ow).collect();
        let mut out = Vec::with_capacity(ow * oh * 3);
        let mut row = Vec::with_capacity(ow * 3);
        let mut last = usize::MAX;
        for oy in 0..oh {
            let sy = oy * self.height / oh;
            if sy != last {
                let src = &self.bytes[sy * self.width * 3..(sy + 1) * self.width * 3];
                row.clear();
                for &sx in &cols {
                    row.extend_from_slice(&src[sx * 3..sx * 3 + 3]);
                }
                last = sy;
            }
            out.extend_from_slice(&row);
        }
        Raster::from_samples(ow, oh, out)
    }
}

/// For each of `to` new pixels along a side of `from`: the first old pixel
/// it takes from, and the share it takes of that and the ones after.
fn shrink_weights(from: usize, to: usize) -> Vec<(usize, Vec<f64>)> {
    let ratio = from as f64 / to as f64;
    // Catmull-Rom: 1 at the middle, a little below 0 past one pixel away
    // (which is what keeps edges crisp), and nothing from two on.
    let curve = |x: f64| {
        let x = x.abs();
        if x < 1.0 {
            (1.5 * x - 2.5) * x * x + 1.0
        } else if x < 2.0 {
            ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0
        } else {
            0.0
        }
    };
    (0..to)
        .map(|i| {
            let middle = (i as f64 + 0.5) * ratio;
            let first = (middle - 2.0 * ratio).floor().max(0.0) as usize;
            let last = ((middle + 2.0 * ratio).ceil() as usize).min(from);
            let mut w: Vec<f64> = (first..last)
                .map(|p| curve((p as f64 + 0.5 - middle) / ratio))
                .collect();
            let sum: f64 = w.iter().sum();
            w.iter_mut().for_each(|w| *w /= sum);
            (first, w)
        })
        .collect()
}

/// The size that fits a `w` x `h` picture inside `max_w` x `max_h`,
/// keeping the aspect ratio and never enlarging. Integer arithmetic only.
pub fn fit_size(w: usize, h: usize, max_w: usize, max_h: usize) -> (usize, usize) {
    let (w, h) = (w.max(1), h.max(1));
    if w <= max_w && h <= max_h {
        return (w, h);
    }
    // Compare w/max_w with h/max_h without floats.
    if w * max_h >= h * max_w {
        (max_w.max(1), (h * max_w / w).max(1))
    } else {
        ((w * max_h / h).max(1), max_h.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print_shrink_is_smooth_at_any_ratio() {
        // One color stays that color, black and white included.
        for v in [0u8, 77, 255] {
            let flat = Raster::new(97, 61, vec![v; 97 * 61 * 3]);
            assert!(flat.shrink(41, 23).bytes.iter().all(|&b| b == v));
        }
        // A smooth ramp stays one: every step alike, at an awkward ratio,
        // where `resize` takes uneven bites.
        let ramp: Vec<u8> = (0..240 * 4).flat_map(|i| [(i % 240) as u8; 3]).collect();
        let ramp = Raster::new(240, 4, ramp);
        let uneven = |r: &Raster| {
            let row: Vec<i32> = r.bytes[..r.width * 3]
                .iter()
                .step_by(3)
                .map(|&v| v as i32)
                .collect();
            let steps: Vec<i32> = row[3..r.width - 3]
                .windows(2)
                .map(|w| w[1] - w[0])
                .collect();
            steps.iter().max().unwrap() - steps.iter().min().unwrap()
        };
        assert!(uneven(&ramp.shrink(170, 4)) <= 1);
        // Detail too fine for the new size goes gray, with no pattern left.
        let fine: Vec<u8> = (0..240 * 4)
            .flat_map(|i| [(i % 2 * 255) as u8; 3])
            .collect();
        let small = Raster::new(240, 4, fine).shrink(80, 4);
        let inner = &small.bytes[9..80 * 3 - 9];
        assert!(inner.iter().all(|v| (108..=148).contains(v)), "{inner:?}");
        // The same at 16 bits.
        let (a, b) = (ramp.shrink(170, 3), ramp.to_16().shrink(170, 3).to_8());
        assert!(
            a.bytes
                .iter()
                .zip(&b.bytes)
                .all(|(a, b)| a.abs_diff(*b) <= 1)
        );
    }

    #[test]
    fn enlarge_repeats_pixels() {
        // 2 x 1: red, blue. Three wide: red, red, blue (0*2/3, 1*2/3, 2*2/3).
        let r = Raster::new(2, 1, vec![255, 0, 0, 0, 0, 255]);
        let e = r.enlarge(3, 2);
        assert_eq!((e.width, e.height), (3, 2));
        assert_eq!(&e.bytes[..9], &[255, 0, 0, 255, 0, 0, 0, 0, 255]);
        assert_eq!(e.bytes[..9], e.bytes[9..]);
        assert_eq!(r.enlarge(2, 1), r);
    }

    /// 3x2 raster whose pixels are numbered 0..6 (in the red channel).
    fn numbered() -> Raster {
        let bytes = (0..6u8).flat_map(|i| [i, 0, 0]).collect();
        Raster::new(3, 2, bytes)
    }

    fn reds(r: &Raster) -> Vec<u8> {
        r.bytes.chunks_exact(3).map(|p| p[0]).collect()
    }

    #[test]
    fn crop_takes_a_rectangle_and_clips_it() {
        let r = numbered();
        assert_eq!(reds(&r.crop(1, 0, 2, 2)), [1, 2, 4, 5]);
        assert_eq!(reds(&r.crop(0, 1, 3, 1)), [3, 4, 5]);
        // Past the edges: clipped, never empty.
        let c = r.crop(2, 1, 9, 9);
        assert_eq!((c.width, c.height, reds(&c)), (1, 1, vec![5]));
        let c = r.crop(7, 7, 0, 0);
        assert_eq!((c.width, c.height, reds(&c)), (1, 1, vec![5]));
        assert_eq!(r.crop(0, 0, 3, 2), r);
    }

    /// Stored:   0 1 2
    ///           3 4 5
    #[test]
    fn orientations() {
        let cases: [(u8, (usize, usize), [u8; 6]); 8] = [
            (1, (3, 2), [0, 1, 2, 3, 4, 5]),
            (2, (3, 2), [2, 1, 0, 5, 4, 3]),
            (3, (3, 2), [5, 4, 3, 2, 1, 0]),
            (4, (3, 2), [3, 4, 5, 0, 1, 2]),
            (5, (2, 3), [0, 3, 1, 4, 2, 5]),
            (6, (2, 3), [3, 0, 4, 1, 5, 2]),
            (7, (2, 3), [5, 2, 4, 1, 3, 0]),
            (8, (2, 3), [2, 5, 1, 4, 0, 3]),
        ];
        for (o, dims, want) in cases {
            let r = numbered().orient(o);
            assert_eq!((r.width, r.height), dims, "orientation {o}");
            assert_eq!(reds(&r), want, "orientation {o}");
        }
    }

    /// Promoting is exact and reducing undoes it; reducing rounds to the
    /// nearest 8-bit value, as decoding 16-bit files always has.
    #[test]
    fn eight_and_sixteen_bits() {
        let r = Raster::new(2, 1, vec![0, 1, 127, 128, 254, 255]);
        let w = r.to_16();
        assert_eq!(w.bytes, vec![0, 257, 32639, 32896, 65278, 65535]);
        assert_eq!(w.to_8(), r);
        assert_eq!(reduce(128), 0);
        assert_eq!(reduce(129), 1);
        assert_eq!(reduce(65535), 255);
        // Every 16-bit value lands within half a step of its 8-bit value.
        for v in 0..=65535u16 {
            let back = u16::from_8(reduce(v)) as i32;
            assert!((back - v as i32).abs() <= 129, "{v}");
        }
    }

    /// A 16-bit picture shrinks to the 16-bit average of what an 8-bit one
    /// would: promoted 8-bit input gives the promoted 8-bit result.
    #[test]
    fn sixteen_bits_resize_like_eight() {
        let r = Raster::new(
            4,
            1,
            vec![10, 20, 30, 50, 60, 70, 90, 100, 110, 130, 140, 150],
        );
        let small = r.resize(2, 1);
        assert_eq!(r.to_16().resize(2, 1).to_8(), small);
        assert_eq!(Raster::new16(1, 1, vec![1, 2, 3]).bytes, vec![1u16, 2, 3]);
    }

    /// A ramp whose value is its position: shrunk to any size, each pixel
    /// must hold the position of its own middle, so a quick render and a
    /// sharp one lie exactly over each other. `resize` is up to a source
    /// pixel off, which is why the screen does not use it.
    #[test]
    fn the_exact_shrink_keeps_everything_in_place() {
        let w = 250usize;
        let r = Raster::new(w, 1, (0..w).flat_map(|x| [x as u8; 3]).collect());
        // How far the worst pixel is from its place, in source pixels
        // (half of one is only the rounding of the ramp's values).
        let off = |s: &Raster| {
            let step = w as f64 / s.width as f64;
            (0..s.width)
                .map(|i| (s.bytes[i * 3] as f64 - ((i as f64 + 0.5) * step - 0.5)).abs())
                .fold(0.0, f64::max)
        };
        for to in [249, 200, 163, 90, 41] {
            let (exact, cut) = (off(&r.shrink_exact(to, 1)), off(&r.resize(to, 1)));
            assert!(exact <= 0.51, "{to}: {exact}");
            assert!(cut >= exact, "{to}: {cut} against {exact}");
        }
        assert!(off(&r.resize(163, 1)) > 0.6);
    }

    /// Where the sizes divide evenly nothing is shared, and both shrinks
    /// give the same picture; and 16 bits round to what 8 bits give.
    #[test]
    fn the_exact_shrink_agrees_with_resize_and_across_depths() {
        let bytes = (0..60 * 40 * 3).map(|i| (i * 37 + i / 91) as u8).collect();
        let r = Raster::new(60, 40, bytes);
        assert_eq!(r.shrink_exact(60, 40), r);
        assert_eq!(r.shrink_exact(20, 10), r.resize(20, 10));
        for (w, h) in [(47, 31), (59, 39), (13, 9), (1, 1)] {
            assert_eq!(r.to_16().shrink_exact(w, h).to_8(), r.shrink_exact(w, h));
        }
    }

    #[test]
    fn downscale_averages_and_keeps_aspect() {
        let r = Raster::new(
            4,
            2,
            [10u8, 20, 30, 50]
                .iter()
                .flat_map(|&v| [v; 3])
                .cycle()
                .take(24)
                .collect(),
        );
        let d = r.downscale(2, 2);
        assert_eq!((d.width, d.height), (2, 1));
        assert_eq!(reds(&d), vec![15, 40]);
        assert_eq!(r.fit(100, 100), (4, 2), "never upscales");
        assert_eq!(
            Raster::new(1000, 10, vec![0; 30_000]).fit(100, 100),
            (100, 1)
        );
    }

    #[test]
    fn quarter_turns_move_pixels_round() {
        // 2 x 1: a then b. Clockwise, a is on top; twice, b comes first.
        let r = Raster::new(2, 1, vec![1, 1, 1, 2, 2, 2]);
        let one = r.turned(1);
        assert_eq!((one.width, one.height), (1, 2));
        assert_eq!(one.bytes, vec![1, 1, 1, 2, 2, 2]);
        assert_eq!(r.turned(2).bytes, vec![2, 2, 2, 1, 1, 1]);
        let three = r.turned(3);
        assert_eq!((three.width, three.height), (1, 2));
        assert_eq!(three.bytes, vec![2, 2, 2, 1, 1, 1]);
        // A 3 x 2 turned four times is itself; each turn undoes the last's opposite.
        let r = Raster::new(3, 2, (0..18).collect());
        assert_eq!(r.turned(1).turned(1).turned(1).turned(1), r);
        assert_eq!(r.turned(1).turned(3), r);
        assert_eq!(r.turned(4), r);
    }
}
