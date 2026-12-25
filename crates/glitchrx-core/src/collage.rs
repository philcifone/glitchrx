//! Collage (0.12.0, setlist version 15): copies of a piece of the photo,
//! placed again. The original stays where it is.
//!
//! A step holds any number of pieces. A **piece** is an outline, one of the setlist's named masks
//! ([`crate::mask::Listed`]), and where its copies go. Pieces are a table of
//! their own, and steps name them by number, as they name groups: so a
//! step can move, or go, without anything that uses its piece changing.
//!
//! ```toml
//! [[mask]]
//! name = "Coat"
//! [[mask.op]]
//! shape = "path"
//! points = [[0.2, 0.2], [0.5, 0.2], [0.4, 0.8]]
//!
//! [[piece]]
//! mask = 1
//! center = [0.37, 0.4]     # what its copies turn and grow about
//! [[piece.copy]]
//! offset = [-0.3, 0.02]    # shares of the photo's width and height
//! scale = 1.2              # optional
//! angle = 15.0             # optional, degrees clockwise
//! flip = true              # optional, left to right
//!
//! [[jam]]
//! effect = "collage"
//! pieces = [1]             # [[piece]] tables, counted from 1
//! order = [[1, 1]]         # optional: [piece, copy], the bottom one first
//! ```
//!
//! The copies of all a step's pieces lie in one pile. `order` says how:
//! without it they are drawn piece by piece, and a copy it does not name
//! goes on top. It is the step's, and the copies are the piece's, so masks
//! that follow a copy still find it when the step is gone.
//!
//! The step reads one place and writes another: each copy takes the picture
//! as it arrives at the step, seen through the outline, which a feather
//! makes soft. A later step finds the piece again with a mask part
//! (`shape = "piece"`), so a glitch can go with the copy, or the original.
//!
//! A copy that is only moved, flipped, or turned by quarters lands on whole
//! pixels and keeps them exactly. Any other is resampled.

use std::sync::Arc;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::dsp;
use crate::effects::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::mask::{Area, Frame, Mask, Original, Reads};
use crate::params::Params;
use crate::raster::Sample;
use crate::recipe::Cancel;
use crate::rng::Rng;

/// The effect's id.
pub const ID: &str = "collage";

pub static INFO: EffectInfo = EffectInfo {
    id: ID,
    group: Group::Pixel,
    version: 1,
    upgrades: &[],
    audacity: "none (placed by hand)",
    summary: "Copy a piece of the photo and place it again, moved, scaled, turned or flipped.",
    details: "A jam made of outlines and their copies rather than settings. An outline is one \
              of the setlist's named masks, so any mask tool can draw it, and a feather gives a \
              soft-edged piece; the original stays where it is. The piece is a `[[piece]]` \
              table in the setlist, which names its mask and lists its copies, and the jam \
              names its pieces with `pieces = [1, 2]`; `order` says which copy lies on which. \
              Added on the command line, the jam has none and changes nothing. A mask on a later jam can follow the piece (`shape = \"piece\"`), \
              its copies or its original. Placement (`region`, `hits`, `len`) does not apply. \
              Opacity and a mask do: the mask limits where the copies land.",
    params: &[],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "100%",
    },
    random_within: false,
    exact_preview: false,
    strokes: true,
    tabs: None,
    notes: &[],
    example: "glitchrx --setlist collage.toml photo.jpg",
    build,
};

/// The registry wants a constructor; the recipe runs a [`Collage`] on the
/// whole raster instead, as it does a pull.
fn build(_: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Windowless))
}

struct Windowless;

impl Effect for Windowless {
    fn run(&self, _: &mut Window<'_>, _: &mut Rng) -> Result<()> {
        Err(Error::Recipe(
            "collage runs on the whole picture, not in windows".into(),
        ))
    }
}

/// The most copies of one piece.
pub const MAX_COPIES: usize = 200;
/// How small and how large a copy may be made.
pub const SCALES: std::ops::RangeInclusive<f64> = 0.05..=20.0;

fn one() -> f64 {
    1.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn middle() -> [f64; 2] {
    [0.5, 0.5]
}

/// A piece of the photo and where its copies go (`[[piece]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    /// Its outline: a `[[mask]]`, counted from 1.
    pub mask: usize,
    /// The point its copies turn, grow and flip about, as shares of the
    /// photo. Kept here rather than found from the outline, so a change to
    /// the outline leaves the copies where they are.
    #[serde(default = "middle")]
    pub center: [f64; 2],
    #[serde(rename = "copy", default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Copy>,
}

/// One copy of a piece, placed (`[[piece.copy]]`): flipped, then scaled,
/// then turned about the piece's center, then moved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    /// How far from the original, as shares of the photo's width and height.
    pub offset: [f64; 2],
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f64,
    /// Degrees clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// Left to right. (Top to bottom is this and half a turn.)
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
}

impl Piece {
    /// Check the values a file might get wrong, its mask's number aside.
    pub fn check(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Recipe(format!("[[piece]]: {msg}")));
        let near = |v: &f64| v.is_finite() && (-4.0..=5.0).contains(v);
        if !self.center.iter().all(near) {
            return bad("its center must be near the picture".into());
        }
        if self.copies.len() > MAX_COPIES {
            return bad(format!(
                "{} copies (at most {MAX_COPIES})",
                self.copies.len()
            ));
        }
        for c in &self.copies {
            if !c.offset.iter().all(near) {
                return bad("a copy must be near the picture".into());
            }
            if !SCALES.contains(&c.scale) {
                return bad(format!(
                    "scale {} must be {}..{}",
                    c.scale,
                    SCALES.start(),
                    SCALES.end()
                ));
            }
            if !(c.angle.is_finite() && c.angle.abs() <= 360.0) {
                return bad(format!("angle {} must be -360..360", c.angle));
            }
        }
        Ok(())
    }

    /// The piece moved onto a cropped canvas, as its mask is
    /// (`Mask::reframed`).
    pub(crate) fn reframed(&self, f: &Frame) -> Piece {
        let (x, y) = f.at(self.center[0], self.center[1]);
        Piece {
            center: [x, y],
            copies: self
                .copies
                .iter()
                .map(|c| Copy {
                    offset: [c.offset[0] * f.sx, c.offset[1] * f.sy],
                    ..c.clone()
                })
                .collect(),
            ..*self
        }
    }
}

/// Where a copy's pixels come from: canvas pixels of the copy to canvas
/// pixels of the original, `p = m q + t`.
#[derive(Debug, Clone, std::marker::Copy)]
pub(crate) struct Place {
    m: [[f64; 2]; 2],
    t: [f64; 2],
    /// Points to average for each pixel, each way: more than one when the
    /// copy is smaller, so no detail is skipped over.
    n: usize,
}

impl Place {
    pub(crate) fn new(copy: &Copy, center: &[f64; 2], (w, h): (usize, usize)) -> Place {
        let (w, h) = (w as f64, h as f64);
        let c = [center[0] * w, center[1] * h];
        let to = [c[0] + copy.offset[0] * w, c[1] + copy.offset[1] * h];
        // Quarter turns exactly: the sine is a hair off its whole values.
        let quarters = copy.angle / 90.0;
        let whole = quarters == quarters.round();
        let (cos, sin) = match (whole, (quarters.round() as i64).rem_euclid(4)) {
            (true, 0) => (1.0, 0.0),
            (true, 1) => (0.0, 1.0),
            (true, 2) => (-1.0, 0.0),
            (true, _) => (0.0, -1.0),
            _ => (
                dsp::cos_turns(copy.angle / 360.0),
                dsp::sin_turns(copy.angle / 360.0),
            ),
        };
        // Undone in reverse: move back, turn back, shrink back, flip back.
        let f = if copy.flip { -1.0 } else { 1.0 };
        let s = 1.0 / copy.scale;
        let m = [[f * s * cos, f * s * sin], [-s * sin, s * cos]];
        let mut t = [0, 1].map(|i| c[i] - m[i][0] * to[0] - m[i][1] * to[1]);
        if whole && copy.scale == 1.0 {
            // Pixels onto pixels: the nearest move that takes the middle of
            // one (at half a pixel both ways) to the middle of another.
            for i in 0..2 {
                let half = 0.5 - (m[i][0] + m[i][1]) * 0.5;
                t[i] = (t[i] - half).round() + half;
            }
        }
        Place {
            m,
            t,
            n: s.ceil().max(1.0) as usize,
        }
    }

    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.m[0][0] * x + self.m[0][1] * y + self.t[0],
            self.m[1][0] * x + self.m[1][1] * y + self.t[1],
        )
    }

    /// The part of the canvas the copy's pixels in `area` come from, with
    /// the neighbors resampling looks at. All of it for all of it, so the
    /// outline kept from the last render serves again as a copy is dragged.
    pub(crate) fn source(&self, area: &Area) -> Area {
        if *area == Area::whole(area.full.0, area.full.1) {
            return *area;
        }
        let (x0, y0) = (area.x as f64, area.y as f64);
        let (x1, y1) = (x0 + area.w as f64, y0 + area.h as f64);
        let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| self.at(x, y));
        let ends = |v: [f64; 4], n: usize| {
            let low = v.iter().fold(f64::MAX, |a, &b| a.min(b)) - 3.0;
            let high = v.iter().fold(f64::MIN, |a, &b| a.max(b)) + 3.0;
            let clip = |v: f64| (v.max(0.0) as usize).min(n);
            (clip(low), clip(high))
        };
        let (a, b) = ends(corners.map(|c| c.0), area.full.0);
        let (c, d) = ends(corners.map(|c| c.1), area.full.1);
        Area::part(area.full, (a, c, b - a, d - c))
    }

    /// The points of the original that pixel (`x`, `y`) of the copy covers.
    fn points(&self, x: usize, y: usize) -> impl Iterator<Item = (f64, f64)> + '_ {
        let n = self.n;
        (0..n * n).map(move |i| {
            let part = |k: usize| (k as f64 + 0.5) / n as f64;
            self.at(x as f64 + part(i % n), y as f64 + part(i / n))
        })
    }

    /// How much of the copy covers pixel (`x`, `y`), from the original's
    /// coverage `c` of the part `from`.
    pub(crate) fn coverage(&self, c: &[f32], from: &Area, x: usize, y: usize) -> f64 {
        let sum: f64 = self.points(x, y).map(|p| bilinear(c, from, p)).sum();
        sum / (self.n * self.n) as f64
    }
}

/// A coverage read between pixels; nothing past the canvas's edge.
fn bilinear(c: &[f32], from: &Area, (x, y): (f64, f64)) -> f64 {
    let (x, y) = (x - 0.5 - from.x as f64, y - 0.5 - from.y as f64);
    let (w, h) = (from.w as f64, from.h as f64);
    if !(x > -1.0 && y > -1.0 && x < w && y < h) {
        return 0.0;
    }
    let (ix, iy) = (x.floor(), y.floor());
    let (u, v) = (x - ix, y - iy);
    let at = |x: f64, y: f64| {
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            0.0
        } else {
            c[y as usize * from.w + x as usize] as f64
        }
    };
    let top = at(ix, iy) * (1.0 - u) + at(ix + 1.0, iy) * u;
    let low = at(ix, iy + 1.0) * (1.0 - u) + at(ix + 1.0, iy + 1.0) * u;
    top * (1.0 - v) + low * v
}

/// The picture read between pixels with a Catmull-Rom curve through the
/// four nearest each way: sharper than a straight line between two, and
/// exact on a pixel. The edge pixels go on past the canvas's edge.
fn cubic<S: Sample>(s: &[S], from: &Area, (x, y): (f64, f64)) -> [f64; 3] {
    let (x, y) = (x - 0.5 - from.x as f64, y - 0.5 - from.y as f64);
    let (ix, iy) = (x.floor(), y.floor());
    let weights = |t: f64| {
        [
            ((2.0 - t) * t - 1.0) * t * 0.5,
            ((3.0 * t - 5.0) * t * t + 2.0) * 0.5,
            ((4.0 - 3.0 * t) * t + 1.0) * t * 0.5,
            (t - 1.0) * t * t * 0.5,
        ]
    };
    let (wx, wy) = (weights(x - ix), weights(y - iy));
    let clip = |v: f64, n: usize| v.clamp(0.0, (n - 1) as f64) as usize;
    let mut out = [0.0; 3];
    for (j, wy) in wy.iter().enumerate() {
        let row = clip(iy + j as f64 - 1.0, from.h) * from.w;
        for (i, wx) in wx.iter().enumerate() {
            let k = (row + clip(ix + i as f64 - 1.0, from.w)) * 3;
            for (o, v) in out.iter_mut().zip(&s[k..k + 3]) {
                *o += v.to_u32() as f64 * wx * wy;
            }
        }
    }
    let most = ((1u32 << S::BITS) - 1) as f64;
    out.map(|v| v.clamp(0.0, most))
}

/// A Collage step ready to run: its pieces, and the pile their copies lie
/// in.
#[derive(Debug, Clone, PartialEq)]
pub struct Collage {
    parts: Vec<Part>,
    /// Every copy, the bottom one first: which part's, and which of its
    /// copies, both counted from 0.
    pile: Vec<(usize, usize)>,
}

/// One piece of a Collage step: the outline, resolved and moved onto the
/// canvas as the step's own mask is, and the copies.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part {
    /// The piece's number in the setlist.
    pub(crate) number: usize,
    pub(crate) outline: Mask,
    pub(crate) piece: Piece,
}

impl Collage {
    /// A step's pieces and its `order` (`[piece, copy]`, numbered as the
    /// setlist numbers them). Refuses a piece named twice, and an entry
    /// that names a piece the step does not hold, a copy that is not there,
    /// or a copy already named.
    pub(crate) fn new(parts: Vec<Part>, order: &[[usize; 2]]) -> Result<Collage> {
        let bad = |msg: String| Err(Error::Recipe(msg));
        for (i, p) in parts.iter().enumerate() {
            if parts[..i].iter().any(|q| q.number == p.number) {
                return bad(format!("pieces: piece {} is there twice", p.number));
            }
        }
        let mut placed: Vec<Vec<bool>> = parts
            .iter()
            .map(|p| vec![false; p.piece.copies.len()])
            .collect();
        let mut pile = Vec::new();
        for &[piece, copy] in order {
            let Some(i) = parts.iter().position(|p| p.number == piece) else {
                return bad(format!("order: the jam does not hold piece {piece}"));
            };
            let Some(c) = copy.checked_sub(1).filter(|&c| c < placed[i].len()) else {
                return bad(format!(
                    "order: piece {piece} has no copy {copy} (it has {})",
                    placed[i].len()
                ));
            };
            if std::mem::replace(&mut placed[i][c], true) {
                return bad(format!("order: piece {piece}'s copy {copy} is there twice"));
            }
            pile.push((i, c));
        }
        // What the order leaves out goes on top, piece by piece.
        for (i, copies) in placed.iter().enumerate() {
            pile.extend((0..copies.len()).filter(|&c| !copies[c]).map(|c| (i, c)));
        }
        Ok(Collage { parts, pile })
    }

    pub(crate) fn reframe(&mut self, f: &Frame) {
        for p in &mut self.parts {
            p.outline = p.outline.reframed(f);
            p.piece = p.piece.reframed(f);
        }
    }

    /// True if an outline reads the original photo.
    pub fn reads_original(&self) -> bool {
        self.parts.iter().any(|p| p.outline.reads_original())
    }

    /// The copies, the bottom one first, each with the piece it is of.
    fn copies(&self) -> impl Iterator<Item = (&Part, &Copy)> {
        self.pile.iter().map(|&(part, copy)| {
            let p = &self.parts[part];
            (p, &p.piece.copies[copy])
        })
    }

    /// The part of the picture at the step that drawing `area` needs: it,
    /// and wherever the copies in it come from.
    pub fn source(&self, area: &Area) -> Area {
        self.copies().fold(*area, |all, (p, c)| {
            let s = Place::new(c, &p.piece.center, area.full).source(area);
            if s.is_empty() { all } else { all.with(&s) }
        })
    }

    /// Draw the copies onto `out`, the part `area` of the picture, from the
    /// bottom of the pile up. `before` is the picture as it arrived at
    /// the step, over the part `from` ([`Collage::source`]): every copy is
    /// taken from it, never from another copy.
    pub fn draw<S: Sample>(
        &self,
        out: &mut [S],
        area: &Area,
        before: &[S],
        from: &Area,
        original: Option<&Original>,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        assert_eq!(out.len(), area.len() * 3);
        assert_eq!(before.len(), from.len() * 3);
        for (part, copy) in self.copies() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let place = Place::new(copy, &part.piece.center, area.full);
            let source = place.source(area);
            if source.is_empty() {
                continue;
            }
            if !from.holds(&source) {
                return Err(Error::Recipe(
                    "collage: the picture where the piece comes from was not given".into(),
                ));
            }
            let cover = part.cover(&source, original, cancel)?;
            out.par_chunks_mut(area.w * 3)
                .enumerate()
                .for_each(|(y, row)| {
                    for (x, px) in row.chunks_exact_mut(3).enumerate() {
                        let (cx, cy) = (area.x + x, area.y + y);
                        let a = place.coverage(&cover, &source, cx, cy);
                        if a <= 0.0 {
                            continue;
                        }
                        let mut color = [0.0; 3];
                        for p in place.points(cx, cy) {
                            for (sum, v) in color.iter_mut().zip(cubic(before, from, p)) {
                                *sum += v;
                            }
                        }
                        let n = (place.n * place.n) as f64;
                        for (o, c) in px.iter_mut().zip(color) {
                            let old = o.to_u32() as f64;
                            *o = S::from_u32((old + (c / n - old) * a + 0.5).floor() as u32);
                        }
                    }
                });
        }
        Ok(())
    }

    /// One of the step's pieces, by its number in the setlist, cut out of
    /// `before` (the whole canvas, `w` x `h`), for the app to drag about:
    /// the part of the canvas it lies in, and that part as R, G, B, A
    /// bytes. None while its outline covers nothing.
    pub fn cutout<S: Sample>(
        &self,
        piece: usize,
        before: &[S],
        (w, h): (usize, usize),
        original: Option<&Original>,
        cancel: Cancel<'_>,
    ) -> Result<Option<(Area, Vec<u8>)>> {
        let part = self
            .parts
            .iter()
            .find(|p| p.number == piece)
            .ok_or_else(|| Error::Recipe(format!("the jam does not hold piece {piece}")))?;
        let cover = part.cover(&Area::whole(w, h), original, cancel)?;
        let alpha = |v: f32| (v as f64 * 255.0 + 0.5).floor() as u8;
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (y, row) in cover.chunks_exact(w.max(1)).enumerate() {
            let shows = |v: &f32| alpha(*v) > 0;
            if let (Some(a), Some(b)) = (row.iter().position(shows), row.iter().rposition(shows)) {
                (x0, x1) = (x0.min(a), x1.max(b + 1));
                (y0, y1) = (y0.min(y), y + 1);
            }
        }
        if x0 >= x1 {
            return Ok(None);
        }
        let area = Area::part((w, h), (x0, y0, x1 - x0, y1 - y0));
        let mut rgba = Vec::with_capacity(area.len() * 4);
        for y in y0..y1 {
            for i in y * w + x0..y * w + x1 {
                rgba.extend(before[i * 3..i * 3 + 3].iter().map(|v| v.to_8()));
                rgba.push(alpha(cover[i]));
            }
        }
        Ok(Some((area, rgba)))
    }
}

impl Part {
    /// How much of the piece covers each pixel of `area`.
    fn cover(
        &self,
        area: &Area,
        original: Option<&Original>,
        cancel: Cancel<'_>,
    ) -> Result<Arc<Vec<f32>>> {
        let reads = Reads {
            step: None,
            original,
        };
        self.outline.render_area_kept(*area, reads, cancel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mask::{MaskOp, Mode, Shape};
    use crate::recipe::NEVER;

    fn texture(w: usize, h: usize) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [(x * 7) as u8, (y * 11) as u8, (x * y) as u8]
            })
            .collect()
    }

    fn copy(offset: [f64; 2]) -> Copy {
        Copy {
            offset,
            scale: 1.0,
            angle: 0.0,
            flip: false,
        }
    }

    /// A box as piece `number`, and its copies.
    fn part(number: usize, center: [f64; 2], size: [f64; 2], copies: Vec<Copy>) -> Part {
        Part {
            number,
            outline: Mask {
                ops: vec![MaskOp::new(
                    Shape::Rect {
                        center,
                        size,
                        angle: 0.0,
                    },
                    Mode::Add,
                )],
                ..Mask::default()
            },
            piece: Piece {
                mask: number,
                center,
                copies,
            },
        }
    }

    /// A 20 x 10 box at (10, 10) of a 100 x 60 canvas, and its copies.
    fn boxed(copies: Vec<Copy>) -> Collage {
        Collage::new(vec![part(1, [0.2, 0.25], [0.2, 0.1], copies)], &[]).unwrap()
    }

    const FULL: (usize, usize) = (100, 60);

    fn draw(c: &Collage, before: &[u8]) -> Vec<u8> {
        let area = Area::whole(FULL.0, FULL.1);
        let mut out = before.to_vec();
        c.draw(&mut out, &area, before, &area, None, NEVER).unwrap();
        out
    }

    fn px(b: &[u8], x: usize, y: usize) -> &[u8] {
        &b[(y * FULL.0 + x) * 3..][..3]
    }

    #[test]
    fn a_moved_copy_keeps_its_pixels_and_the_original_stays() {
        let before = texture(FULL.0, FULL.1);
        // Not a whole number of pixels: it lands on the nearest.
        let out = draw(&boxed(vec![copy([0.404, 0.5])]), &before);
        for y in 0..FULL.1 {
            for x in 0..FULL.0 {
                let inside = (50..70).contains(&x) && (40..50).contains(&y);
                let want = if inside {
                    px(&before, x - 40, y - 30)
                } else {
                    px(&before, x, y)
                };
                assert_eq!(px(&out, x, y), want, "{x},{y}");
            }
        }
    }

    #[test]
    fn flips_and_quarter_turns_keep_pixels_too() {
        let before = texture(FULL.0, FULL.1);
        let flipped = Copy {
            flip: true,
            ..copy([0.4, 0.5])
        };
        let out = draw(&boxed(vec![flipped]), &before);
        assert_eq!(px(&out, 50, 40), px(&before, 29, 10));
        assert_eq!(px(&out, 69, 49), px(&before, 10, 19));
        // Clockwise about (20, 15), then 40 right and 20 down: 10 wide and
        // 20 tall about (60, 35). Its top left corner was the bottom left.
        let turned = Copy {
            angle: 90.0,
            ..copy([0.4, 1.0 / 3.0])
        };
        let out = draw(&boxed(vec![turned]), &before);
        assert_eq!(px(&out, 55, 25), px(&before, 10, 19));
        assert_eq!(px(&out, 64, 44), px(&before, 29, 10));
        assert_eq!(px(&out, 54, 35), px(&before, 54, 35));
    }

    #[test]
    fn scaled_and_turned_copies_cover_what_they_should() {
        // A white box on black, copied twice the size, half, and turned.
        let mut before = vec![0u8; FULL.0 * FULL.1 * 3];
        for y in 10..20 {
            for x in 10..30 {
                before[(y * FULL.0 + x) * 3..][..3].fill(255);
            }
        }
        for (scale, angle) in [(2.0, 0.0), (0.5, 0.0), (1.0, 30.0), (0.3, 45.0)] {
            let c = boxed(vec![Copy {
                scale,
                angle,
                ..copy([0.45, 0.4])
            }]);
            let out = draw(&c, &before);
            let light: f64 = out.iter().map(|&v| v as f64 / 765.0).sum();
            let want = 200.0 + 200.0 * scale * scale;
            assert!(
                // A resampled edge is soft, and mixes in the black around it.
                (light / want - 1.0).abs() < 0.05,
                "{scale} {angle}: {light} {want}"
            );
        }
    }

    #[test]
    fn a_part_drawn_alone_matches_the_whole() {
        let before = texture(FULL.0, FULL.1);
        let c = boxed(vec![
            Copy {
                scale: 1.7,
                angle: 33.0,
                ..copy([0.3, 0.3])
            },
            Copy {
                scale: 0.6,
                flip: true,
                ..copy([0.5, 0.1])
            },
        ]);
        let whole = draw(&c, &before);
        let cut = |b: &[u8], a: &Area| -> Vec<u8> {
            (a.y..a.y + a.h)
                .flat_map(|y| b[(y * FULL.0 + a.x) * 3..][..a.w * 3].to_vec())
                .collect()
        };
        for rect in [(40, 20, 30, 25), (60, 5, 25, 30), (0, 50, 10, 10)] {
            let area = Area::part(FULL, rect);
            let from = c.source(&area);
            let mut out = cut(&before, &area);
            c.draw(&mut out, &area, &cut(&before, &from), &from, None, NEVER)
                .unwrap();
            assert!(out == cut(&whole, &area), "{rect:?}");
        }
    }

    #[test]
    fn the_cutout_is_the_piece_alone() {
        let before = texture(FULL.0, FULL.1);
        let (area, rgba) = boxed(vec![])
            .cutout(1, &before, FULL, None, NEVER)
            .unwrap()
            .unwrap();
        assert_eq!((area.x, area.y, area.w, area.h), (10, 10, 20, 10));
        assert_eq!(rgba[..3], *px(&before, 10, 10));
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
        let mut nothing = part(4, [0.5, 0.5], [0.1, 0.1], vec![]);
        nothing.outline = Mask::default();
        let two = Collage::new(vec![nothing, boxed(vec![]).parts.remove(0)], &[]).unwrap();
        let cut = |n| two.cutout(n, &before, FULL, None, NEVER);
        assert!(cut(4).unwrap().is_none());
        assert_eq!(cut(1).unwrap().unwrap(), (area, rgba));
        assert!(cut(2).is_err());
    }

    /// Pieces 3 and 7, two copies each, all four landing on (60, 40).
    fn pile(order: &[[usize; 2]]) -> Result<Collage> {
        let on = |c: [f64; 2]| copy([0.6 - c[0], 2.0 / 3.0 - c[1]]);
        let (a, b) = ([0.2, 0.25], [0.8, 0.25]);
        let flipped = |c| Copy {
            flip: true,
            ..on(c)
        };
        let parts = vec![
            part(3, a, [0.2, 0.1], vec![on(a), flipped(a)]),
            part(7, b, [0.2, 0.1], vec![on(b), flipped(b)]),
        ];
        Collage::new(parts, order)
    }

    #[test]
    fn the_copies_of_every_piece_lie_in_one_pile() {
        let before = texture(FULL.0, FULL.1);
        // The box's top left corner at its new place, from each copy.
        let corner = |piece, copy| match (piece, copy) {
            (3, 1) => px(&before, 10, 10),
            (3, 2) => px(&before, 29, 10),
            (7, 1) => px(&before, 70, 10),
            _ => px(&before, 89, 10),
        };
        for (order, top) in [
            (vec![], (7, 2)),
            (vec![[7, 1], [3, 2], [7, 2], [3, 1]], (3, 1)),
            (vec![[7, 2], [7, 1], [3, 1], [3, 2]], (3, 2)),
            // What is left out goes on top.
            (vec![[7, 2], [3, 2], [3, 1]], (7, 1)),
            (vec![[7, 1], [7, 2]], (3, 2)),
        ] {
            let out = draw(&pile(&order).unwrap(), &before);
            assert_eq!(px(&out, 50, 35), corner(top.0, top.1), "{order:?}");
        }
    }

    #[test]
    fn a_broken_order_is_refused() {
        for (order, why) in [
            (vec![[1, 1]], "does not hold piece 1"),
            (vec![[3, 3]], "no copy 3"),
            (vec![[3, 0]], "no copy 0"),
            (vec![[7, 1], [7, 1]], "twice"),
        ] {
            let err = pile(&order).unwrap_err().to_string();
            assert!(err.contains(why), "{err}");
        }
        let twice = vec![pile(&[]).unwrap().parts.remove(0); 2];
        assert!(Collage::new(twice, &[]).is_err());
    }

    /// A fresh cut lies in place: nothing shows, however soft its edge, but
    /// what it covers of the copies under it.
    #[test]
    fn a_copy_in_place_looks_like_the_original() {
        let before = texture(FULL.0, FULL.1);
        let mut soft = part(1, [0.23, 0.31], [0.2, 0.17], vec![copy([0.0, 0.0])]);
        soft.outline.ops[0].feather = 0.03;
        assert!(draw(&Collage::new(vec![soft.clone()], &[]).unwrap(), &before) == before);
        soft.outline.ops[0].feather = 0.0;
        let under = part(2, [0.7, 0.7], [0.4, 0.4], vec![copy([-0.45, -0.4])]);
        let out = draw(&Collage::new(vec![under, soft], &[]).unwrap(), &before);
        assert_eq!(px(&out, 23, 18), px(&before, 23, 18));
        assert_ne!(px(&out, 8, 18), px(&before, 8, 18));
    }
}
