//! Step masks: where a step's result shows (SPEC 9.3).
//!
//! A mask works like a layer mask in Photoshop: after a step runs, its
//! result is blended over the step's input pixel by pixel, fully where the
//! mask is 1, not at all where it is 0. Masks are stored in the recipe as a
//! short list of components, not as an image, so they are small, exact at
//! any resolution, and replay from the command line. A component's shape is
//! one of:
//!
//! - **brush**: a set of brush strokes (paths of points with a size and
//!   hardness); a stroke can also erase the brush's own paint;
//! - **linear**: a gradient, 1 at `from` fading to 0 at `to`;
//! - **radial**: a circle centred on `from` and reaching `to`, hard-edged
//!   unless given a lower `hardness` (soften it with its feather);
//! - **rect**: a rectangle, which may be turned about its centre;
//! - **path**: a closed outline drawn with the pen, of corners and smooth
//!   points (whose handles bend the sides into curves);
//! - **ellipse**: an ellipse, which may be turned (0.12.0; `radial`, a
//!   circle, stays readable);
//! - **brightness**: the pixels whose brightness lies in a range;
//! - **color** (0.12.0): the pixels near a few colors picked from the photo.
//!
//! The last two read the picture as it arrives at the step, or with
//! `original = true` the original photo, before any step.
//!
//! Rectangles and paths are filled with exact area coverage (`fill.rs`), so
//! their edges are anti-aliased and crisp; feather softens them.
//!
//! Each component's edge can be **grown** or shrunk, **refined** to follow
//! the photo's own edges, and **feathered** (blurred), in that order, and
//! each has its **opacity** (how strongly it counts). Starting from an empty mask
//! (nothing shows), the components are combined in order with their `mode`:
//! **add** paints toward 1 and **subtract** toward 0, as painting white or
//! black onto a layer mask does, and **intersect** keeps only what the shape
//! also covers. Then the whole mask may be inverted.
//!
//! Each component stays separate, so any of them can be adjusted later: a
//! brush's eraser only takes back that brush's own paint. To cut into
//! everything else, add a brush that subtracts.
//!
//! A setlist may also keep a list of **named masks** ([`Listed`]), which any
//! step uses through a component (`shape = "mask"`), and pieces of the
//! photo to copy ([`crate::collage`]), which one finds with `shape =
//! "piece"`. Both are named by number, and put in their places before
//! drawing ([`Lists::resolve`]).
//!
//! Positions are fractions of the image (x of the width, y of the height)
//! and lengths fractions of its longer side, so the same mask lands on the
//! same place in a phone preview and in the full-size export. All the math
//! is basic f64 operations (and `sqrt`, which IEEE also specifies exactly),
//! so masks are as deterministic as the effects (SPEC D-25).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::collage::{Collage, Part, Piece, Place};
use crate::dsp;
use crate::error::{Error, Result};
use crate::fill::{self, Pt};
use crate::raster::{Sample, to_8};
use crate::recipe::Cancel;
use crate::text::Text;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

mod color;
mod edge;

pub use color::bands;

/// How a component combines with the mask so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Paint toward 1: `m + v - m v`.
    #[default]
    Add,
    /// Paint toward 0: `m (1 - v)`.
    Subtract,
    /// Keep only where the shape is too: `m v`.
    Intersect,
}

fn default_hardness() -> f64 {
    0.5
}

fn hard() -> f64 {
    1.0
}

fn one() -> f64 {
    1.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// One stroke of a brush.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// Take back this brush's own paint instead of adding to it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub erase: bool,
    /// Diameter, as a share of the longer side.
    pub size: f64,
    /// 1 = crisp edge, 0 = soft all the way in.
    #[serde(default = "default_hardness")]
    pub hardness: f64,
    /// Flat list of `x, y` pairs along the stroke.
    pub points: Vec<f64>,
    /// How much paint the stroke lays down, 0..1: at 0.3, each stroke over
    /// the same place adds 0.3 of what is left. Within a stroke paint never
    /// adds up, so it does not depend on how the points are spaced.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub flow: f64,
    /// The pen's pressure at each point, 0..1; none for full pressure all
    /// along (a finger or a mouse).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<f64>,
    /// What the pressure changes.
    #[serde(default, skip_serializing_if = "Press::is_flow")]
    pub press: Press,
}

impl Default for Stroke {
    /// A stroke with no points yet, as a file's defaults have it.
    fn default() -> Self {
        Stroke {
            erase: false,
            size: 0.06,
            hardness: default_hardness(),
            points: Vec::new(),
            flow: 1.0,
            pressure: Vec::new(),
            press: Press::Flow,
        }
    }
}

/// What a pen's pressure changes along a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Press {
    /// How much paint: pressing harder lays down more.
    #[default]
    Flow,
    /// How wide the stroke is.
    Size,
    Both,
}

impl Press {
    fn is_flow(&self) -> bool {
        *self == Press::Flow
    }
}

/// A color picked from the photo, and how far around it a color part goes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorPin {
    /// The color found there.
    pub rgb: [u8; 3],
    /// Where on the photo it was picked, for the pin shown there. The mask
    /// does not depend on it.
    pub at: [f64; 2],
    /// The span of hues: its middle and half its width, in turns ([`bands`]
    /// gives a color's own). Not used for a gray, which has no hue.
    pub hue: [f64; 2],
    /// The span of lightness: middle and half width, OKLab's 0..1.
    pub light: [f64; 2],
}

/// The shape of a mask component. In a recipe file its name is the
/// component's `shape` key, beside the component's own settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Shape {
    /// Brush strokes, built up (and erased) on their own.
    Brush {
        #[serde(rename = "stroke", default, skip_serializing_if = "Vec::is_empty")]
        strokes: Vec<Stroke>,
    },
    Linear {
        from: [f64; 2],
        to: [f64; 2],
    },
    /// A circle. Hard-edged by default, so the feather decides how soft it
    /// is (Phil, 2026-11-22: "the feather should be what makes it fade"); a
    /// lower `hardness` fades it toward the centre, like a brush.
    Radial {
        /// Centre.
        from: [f64; 2],
        /// A point on the edge.
        to: [f64; 2],
        #[serde(default = "hard")]
        hardness: f64,
    },
    /// A rectangle, turned clockwise by `angle` degrees about its centre.
    Rect {
        /// Centre, as fractions of the width and height.
        center: [f64; 2],
        /// Width and height before turning, as shares of the longer side
        /// (so a square stays square on any picture).
        size: [f64; 2],
        #[serde(default, skip_serializing_if = "is_zero")]
        angle: f64,
    },
    /// A closed outline drawn with the pen; the last point joins the first.
    /// Each point is `[x, y]`, a corner, or `[x, y, hx, hy]`, a smooth point
    /// whose handle sits at `hx, hy`. The handle bends the side after the
    /// point, and its mirror image the side before, so the outline passes
    /// through smoothly.
    Path {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        points: Vec<Vec<f64>>,
        /// Drawn as a loop by hand, not with the pen: what the app calls
        /// it. Changes nothing in the mask.
        #[serde(rename = "loop", default, skip_serializing_if = "is_false")]
        looped: bool,
    },
    /// An ellipse, turned clockwise by `angle` degrees about its center;
    /// hard-edged, its center and size as a rectangle's.
    Ellipse {
        center: [f64; 2],
        size: [f64; 2],
        #[serde(default, skip_serializing_if = "is_zero")]
        angle: f64,
    },
    /// The pixels near any of a few colors (`[[step.mask.op.color]]`).
    Color {
        #[serde(rename = "color", default, skip_serializing_if = "Vec::is_empty")]
        pins: Vec<ColorPin>,
        /// Read the original photo, not the picture at the step.
        #[serde(default, skip_serializing_if = "is_false")]
        original: bool,
    },
    Brightness {
        /// Brightness range that is fully on, 0..1.
        low: f64,
        high: f64,
        /// Width of the fade on either side of the range.
        #[serde(default)]
        soft: f64,
        /// Read the original photo, not the picture at the step (which is
        /// what every setlist before version 15 means).
        #[serde(default, skip_serializing_if = "is_false")]
        original: bool,
    },
    /// Letters, solid, with their holes open (`shape = "text"`, version 18).
    Text(Text),
    /// One of the setlist's named masks, a `[[mask]]` counted from 1.
    Mask {
        mask: usize,
    },
    /// A piece of the photo ([`crate::collage`]), a `[[piece]]` counted
    /// from 1, wherever it is now.
    Piece {
        piece: usize,
        #[serde(default)]
        which: Which,
    },
    /// Either of those two, looked up: what is drawn in its place. Never in
    /// a file.
    #[serde(skip)]
    Found(Box<Found>),
}

/// Which of a piece's places a mask means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    /// Where its copies lie.
    #[default]
    Copy,
    /// Where it was copied from.
    Original,
    Both,
}

/// A named mask or a piece, looked up (see [`Lists::resolve`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    mask: Mask,
    /// Shown where the mask itself is.
    here: bool,
    /// And where these copies of it are.
    copies: Option<Piece>,
}

/// A mask of the setlist's own list (`[[mask]]`), which any step can use.
/// Its brightness and color ranges read what they say: with `original` the
/// original photo, the same on every step, else the picture as it reaches
/// each step (0.12.1; setlists before version 17 always read the original).
/// As the outline of a piece it always reads the original.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    #[serde(rename = "op", default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<MaskOp>,
}

impl Listed {
    /// Have every part read the original photo.
    pub(crate) fn read_original(&mut self) {
        read_original(&mut self.ops);
    }

    /// True if a part is made of letters (setlist version 18).
    pub(crate) fn has_text(&self) -> bool {
        has_text(&self.ops)
    }

    /// True if a part of its own reads the picture at the step.
    pub(crate) fn reads_step(&self) -> bool {
        self.ops.iter().any(MaskOp::reads_step)
    }
}

fn has_text(ops: &[MaskOp]) -> bool {
    ops.iter().any(|op| match &op.shape {
        Shape::Text(_) => true,
        Shape::Found(f) => f.mask.has_text(),
        _ => false,
    })
}

/// Have `ops`, and the masks already put in their places, read the original
/// photo.
fn read_original(ops: &mut [MaskOp]) {
    for op in ops {
        match &mut op.shape {
            Shape::Brightness { original, .. } | Shape::Color { original, .. } => *original = true,
            Shape::Found(f) => read_original(&mut f.mask.ops),
            _ => {}
        }
    }
}

/// The setlist's named masks and pieces, for looking them up.
#[derive(Clone, Copy)]
pub struct Lists<'a> {
    pub masks: &'a [Listed],
    pub pieces: &'a [Piece],
}

/// What looking up may still add, so that masks within masks cannot grow
/// without end: components and points.
struct Room {
    ops: usize,
    points: usize,
}

impl Lists<'_> {
    /// `mask`, checked, with the named masks and pieces it uses put in
    /// their places, ready to draw. Refuses a number that is not there,
    /// and masks that use each other in a circle.
    pub fn resolve(&self, mask: &Mask) -> Result<Mask> {
        self.put_in(mask, &mut Vec::new(), &mut Room::new())
    }

    /// A Collage step's pieces and their order, as it runs them.
    pub(crate) fn collage(&self, pieces: &[usize], order: &[[usize; 2]]) -> Result<Collage> {
        let part = |&number: &usize| {
            let p = self.piece(number)?;
            Ok(Part {
                number,
                outline: self.outline(p.mask, &mut Vec::new(), &mut Room::new())?,
                piece: p.clone(),
            })
        };
        Collage::new(pieces.iter().map(part).collect::<Result<_>>()?, order)
    }

    /// Check every named mask and piece, used or not.
    pub fn check(&self) -> Result<()> {
        for i in 1..=self.masks.len() {
            self.named(i, &mut Vec::new(), &mut Room::new())
                .map_err(|e| Error::Recipe(format!("[[mask]] {i}: {e}")))?;
        }
        for i in 1..=self.pieces.len() {
            self.piece(i)?.check()?;
            self.collage(&[i], &[])?;
        }
        Ok(())
    }

    fn piece(&self, n: usize) -> Result<&Piece> {
        n.checked_sub(1)
            .and_then(|i| self.pieces.get(i))
            .ok_or_else(|| {
                Error::Recipe(format!(
                    "there is no piece {n} (the setlist has {})",
                    self.pieces.len()
                ))
            })
    }

    /// Named mask `n`, with what it uses in its place. `inside` holds the
    /// masks being looked up on the way here.
    fn named(&self, n: usize, inside: &mut Vec<usize>, room: &mut Room) -> Result<Mask> {
        let listed = n
            .checked_sub(1)
            .and_then(|i| self.masks.get(i))
            .ok_or_else(|| {
                Error::Recipe(format!(
                    "there is no mask {n} (the setlist has {})",
                    self.masks.len()
                ))
            })?;
        if inside.contains(&n) {
            return Err(Error::Recipe(format!(
                "mask {n} ({}) uses itself",
                listed.name
            )));
        }
        inside.push(n);
        let mask = self.put_in(
            &Mask {
                invert: listed.invert,
                off: false,
                ops: listed.ops.clone(),
            },
            inside,
            room,
        )?;
        inside.pop();
        Ok(mask)
    }

    /// Mask `n` as the outline of a piece: all of it read from the original
    /// photo, so a cut is the same on whichever step it is used.
    fn outline(&self, n: usize, inside: &mut Vec<usize>, room: &mut Room) -> Result<Mask> {
        let mut mask = self.named(n, inside, room)?;
        read_original(&mut mask.ops);
        Ok(mask)
    }

    fn put_in(&self, mask: &Mask, inside: &mut Vec<usize>, room: &mut Room) -> Result<Mask> {
        mask.validate()?;
        room.take(mask)?;
        let mut out = mask.clone();
        for op in &mut out.ops {
            let found = match &op.shape {
                Shape::Mask { mask } => Found {
                    mask: self.named(*mask, inside, room)?,
                    here: true,
                    copies: None,
                },
                Shape::Piece { piece, which } => {
                    let p = self.piece(*piece)?;
                    Found {
                        mask: self.outline(p.mask, inside, room)?,
                        here: *which != Which::Copy,
                        copies: (*which != Which::Original).then(|| p.clone()),
                    }
                }
                _ => continue,
            };
            op.shape = Shape::Found(Box::new(found));
        }
        Ok(out)
    }
}

impl Room {
    fn new() -> Room {
        Room {
            ops: MAX_OPS,
            points: MAX_POINTS,
        }
    }

    fn take(&mut self, mask: &Mask) -> Result<()> {
        let points = mask.ops.iter().map(|op| match &op.shape {
            Shape::Brush { strokes } => strokes.iter().map(|s| s.points.len() / 2).sum(),
            Shape::Path { points, .. } => points.len(),
            Shape::Text(t) => t.words.len(),
            _ => 0,
        });
        let left = (
            self.ops.checked_sub(mask.ops.len()),
            self.points.checked_sub(points.sum()),
        );
        let (Some(ops), Some(points)) = left else {
            return Err(Error::Recipe(
                "mask: with the masks it uses, it is too large".into(),
            ));
        };
        *self = Room { ops, points };
        Ok(())
    }
}

/// One component of a mask: a shape and how it joins the rest. In a recipe
/// file:
///
/// ```toml
/// [[step.mask.op]]
/// shape = "brush"
/// mode = "add"
/// opacity = 0.8        # optional, default 1
/// feather = 0.01       # optional, share of the longer side
/// grow = 0.004         # optional: edges moved out, or in below 0
/// refine = 0.02        # optional: how far around to look for the photo's edges
/// off = true           # optional: kept but not used
///
/// [[step.mask.op.stroke]]
/// size = 0.06          # brush diameter, share of the longer side
/// hardness = 0.5
/// points = [0.21, 0.40, 0.25, 0.43, 0.30, 0.47]   # x, y, x, y, ...
///
/// [[step.mask.op.stroke]]
/// erase = true
/// size = 0.02
/// points = [0.24, 0.42]
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaskOp {
    // The shape's own keys sit beside the common ones (`flatten`), so a
    // recipe reads `shape = "radial"`, `from`, `to`, `mode` at one level.
    #[serde(flatten)]
    pub shape: Shape,
    #[serde(default)]
    pub mode: Mode,
    /// How strongly the component counts, 0..1: at 0.5 it does half of
    /// what it would.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// Blur of this component's edges, as a share of the longer side.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub feather: f64,
    /// How far the edges move out (in, below 0), as a share of the longer
    /// side, keeping their softness.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub grow: f64,
    /// How far around the edges to look for the photo's own, for the mask
    /// to follow them, as a share of the longer side. It always reads the
    /// original photo.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub refine: f64,
    /// Switched off: kept, but left out of the mask as if it were not
    /// there (D-75, recipe version 9). The rest combine without it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
}

impl MaskOp {
    /// A component at full opacity with no feather.
    pub fn new(shape: Shape, mode: Mode) -> MaskOp {
        MaskOp {
            shape,
            mode,
            opacity: 1.0,
            feather: 0.0,
            grow: 0.0,
            refine: 0.0,
            off: false,
        }
    }

    /// The feather's box radius in pixels, on a canvas `long` pixels long.
    fn blur(&self, long: f64) -> usize {
        (self.feather * long).round() as usize
    }

    /// How far (pixels) the component's edge work looks around each pixel.
    fn reach(&self, long: f64) -> usize {
        (self.grow.abs() * long).ceil() as usize
            + edge::refine_reach(self.refine * long)
            + 3 * self.blur(long)
    }

    /// True if the shape reads the picture at the step.
    fn reads_step(&self) -> bool {
        match &self.shape {
            Shape::Brightness { original, .. } | Shape::Color { original, .. } => !original,
            Shape::Found(f) => f.mask.reads_step(),
            _ => false,
        }
    }

    /// True if the shape or its edge reads the original photo.
    fn reads_original(&self) -> bool {
        self.refine > 0.0
            || match &self.shape {
                Shape::Brightness { original, .. } | Shape::Color { original, .. } => *original,
                Shape::Found(f) => f.mask.reads_original(),
                _ => false,
            }
    }

    /// True if it uses anything setlist version 15 added.
    fn is_new(&self) -> bool {
        self.grow != 0.0
            || self.refine != 0.0
            || match &self.shape {
                Shape::Brush { strokes } => strokes
                    .iter()
                    .any(|s| s.flow != 1.0 || !s.pressure.is_empty()),
                Shape::Path { looped, .. } => *looped,
                Shape::Brightness { original, .. } => *original,
                Shape::Ellipse { .. }
                | Shape::Color { .. }
                | Shape::Text(_)
                | Shape::Mask { .. }
                | Shape::Piece { .. }
                | Shape::Found(_) => true,
                Shape::Linear { .. } | Shape::Radial { .. } | Shape::Rect { .. } => false,
            }
    }
}

/// A step's mask. Unknown keys are refused, so a recipe from before
/// feather moved onto each component fails loudly instead of rendering
/// without its feather.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    /// Swap shown and hidden: paint where the glitch should *not* be.
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    /// Switched off: the mask is kept but not used, so the step shows
    /// everywhere until it is switched back on (D-73, recipe version 9).
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    #[serde(rename = "op", default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<MaskOp>,
}

/// How a mask drawn on the whole photo lands on a cropped canvas (D-52).
///
/// Masks are kept as shares of the uncropped photo, so they stay on the
/// same part of it whatever the crop. Before rendering, positions move by
/// the crop's corner and scale by the crop's size, and lengths (shares of
/// the longer side) scale by how much longer the photo's longer side is
/// than the crop's. In the photo's own pixels that is just a shift, so
/// circles stay round and nothing is stretched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The crop's corner, as shares of the photo.
    pub x: f64,
    pub y: f64,
    /// Photo width over crop width, and the same for heights.
    pub sx: f64,
    pub sy: f64,
    /// The photo's longer side over the crop's longer side.
    pub sl: f64,
}

impl Frame {
    /// The frame for a crop of `(x, y, w, h)` pixels out of a `pw` x `ph`
    /// photo.
    pub fn new(crop: (usize, usize, usize, usize), pw: usize, ph: usize) -> Frame {
        let (x, y, w, h) = crop;
        let (pw, ph) = (pw.max(1) as f64, ph.max(1) as f64);
        Frame {
            x: x as f64 / pw,
            y: y as f64 / ph,
            sx: pw / w.max(1) as f64,
            sy: ph / h.max(1) as f64,
            sl: pw.max(ph) / w.max(h).max(1) as f64,
        }
    }

    pub(crate) fn at(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x) * self.sx, (y - self.y) * self.sy)
    }
}

/// A part of a canvas, in its pixels: what a mask is drawn for. A zoomed
/// view needs only what is on screen, and the mask drawn for that part has
/// the values the whole mask has there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// The whole canvas, which shares of the picture are measured by.
    pub full: (usize, usize),
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Area {
    /// All of a `w` x `h` canvas.
    pub fn whole(w: usize, h: usize) -> Area {
        Area {
            full: (w, h),
            x: 0,
            y: 0,
            w,
            h,
        }
    }

    /// The part `(x, y, w, h)` of a canvas `full` in size, cut to it.
    pub fn part(full: (usize, usize), rect: (usize, usize, usize, usize)) -> Area {
        let (x, y) = (rect.0.min(full.0), rect.1.min(full.1));
        Area {
            full,
            x,
            y,
            w: rect.2.min(full.0 - x),
            h: rect.3.min(full.1 - y),
        }
    }

    /// Pixels in it.
    pub fn len(&self) -> usize {
        self.w * self.h
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// This part with `m` pixels more on every side, as far as the canvas
    /// goes.
    pub fn grown(&self, m: usize) -> Area {
        let (x, y) = (self.x.saturating_sub(m), self.y.saturating_sub(m));
        Area {
            full: self.full,
            x,
            y,
            w: (self.x + self.w).saturating_add(m).min(self.full.0) - x,
            h: (self.y + self.h).saturating_add(m).min(self.full.1) - y,
        }
    }

    /// The smallest part that holds both this one and `other`.
    pub(crate) fn with(&self, other: &Area) -> Area {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Area {
            full: self.full,
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }

    /// True if all of `other` (of the same canvas) lies in this part.
    pub fn holds(&self, other: &Area) -> bool {
        self.full == other.full
            && self.x <= other.x
            && self.y <= other.y
            && self.x + self.w >= other.x + other.w
            && self.y + self.h >= other.y + other.h
    }

    /// The longer side of the whole canvas, which lengths are shares of.
    fn long(&self) -> f64 {
        self.full.0.max(self.full.1) as f64
    }
}

/// A picture (R, G, B bytes) covering a part of the canvas.
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub area: Area,
    pub rgb: &'a [u8],
}

impl<'a> Pixels<'a> {
    pub fn new(area: Area, rgb: &'a [u8]) -> Pixels<'a> {
        assert_eq!(rgb.len(), area.len() * 3, "a picture of {area:?}");
        Pixels { area, rgb }
    }

    /// One row of `want`, which must lie in this picture (see `reading`).
    fn row(&self, want: &Area, y: usize) -> &'a [u8] {
        let i = ((want.y + y - self.area.y) * self.area.w + want.x - self.area.x) * 3;
        &self.rgb[i..i + want.w * 3]
    }
}

/// The original photo as the masks read it: the canvas before any step, at
/// 8 bits, or a part of it. A one-way smush's picture stands in for it, as
/// the photo under it is gone.
#[derive(Debug)]
pub struct Original {
    area: Area,
    rgb: Vec<u8>,
    /// Tells one from another, for the kept masks ([`Mask::render_kept`]).
    id: u64,
}

/// The same one, not merely one that looks the same: comparing tens of
/// megapixels would cost more than what callers save by it.
impl PartialEq for Original {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Original {
    pub fn new(area: Area, rgb: Vec<u8>) -> Arc<Original> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        assert_eq!(rgb.len(), area.len() * 3, "a picture of {area:?}");
        Arc::new(Original {
            area,
            rgb,
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        })
    }

    /// The size of the canvas it is, or is a part of.
    pub fn full(&self) -> (usize, usize) {
        self.area.full
    }

    fn pixels(&self) -> Pixels<'_> {
        Pixels::new(self.area, &self.rgb)
    }
}

/// The pictures a mask may read. Only what it asks for need be there
/// ([`Mask::reads_step`], [`Mask::reads_original`]).
#[derive(Clone, Copy, Default)]
pub struct Reads<'a> {
    /// The picture as it arrives at the step.
    pub step: Option<Pixels<'a>>,
    pub original: Option<&'a Original>,
}

impl<'a> Reads<'a> {
    fn step(&self, want: &Area) -> Result<Pixels<'a>> {
        reading(self.step, want, "the picture at the step")
    }

    fn original(&self, want: &Area) -> Result<Pixels<'a>> {
        reading(
            self.original.map(|o| o.pixels()),
            want,
            "the original photo",
        )
    }

    fn either(&self, original: bool, want: &Area) -> Result<Pixels<'a>> {
        if original {
            self.original(want)
        } else {
            self.step(want)
        }
    }
}

/// `p` if it covers `want`, else an error naming `what` is missing: a mask
/// drawn from the wrong pixels would be wrong without a word.
fn reading<'a>(p: Option<Pixels<'a>>, want: &Area, what: &str) -> Result<Pixels<'a>> {
    p.filter(|p| p.area.holds(want))
        .ok_or_else(|| Error::Recipe(format!("mask: it needs {what} there, which was not given")))
}

/// Limits that keep a hostile or broken recipe from eating the machine.
const MAX_OPS: usize = 2000;
const MAX_POINTS: usize = 400_000;
/// Largest feather, as a share of the longer side.
pub const MAX_FEATHER: f64 = 0.25;
/// The most an edge moves, and the farthest refine looks, as shares of the
/// longer side.
pub const MAX_GROW: f64 = 0.05;
pub const MAX_REFINE: f64 = 0.06;
/// The most colors in one color part.
pub const MAX_COLORS: usize = 6;
/// Largest rectangle side, as a share of the longer side: room to reach
/// past every corner even when turned.
const MAX_SIDE: f64 = 4.0;

impl Mask {
    /// Check every value; a bad mask fails before any work.
    pub fn validate(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Recipe(format!("mask: {msg}")));
        let unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        // Positions may sit a little outside the picture (a stroke that
        // runs off the edge), but not absurdly far.
        let pos = |v: f64| v.is_finite() && (-4.0..=5.0).contains(&v);
        if self.ops.len() > MAX_OPS {
            return bad(format!("{} operations (at most {MAX_OPS})", self.ops.len()));
        }
        let mut points = 0;
        for op in &self.ops {
            if !unit(op.opacity) {
                return bad(format!("opacity {} must be 0..1", op.opacity));
            }
            if !(op.feather.is_finite() && (0.0..=MAX_FEATHER).contains(&op.feather)) {
                return bad(format!("feather {} must be 0..{MAX_FEATHER}", op.feather));
            }
            if !(op.grow.is_finite() && op.grow.abs() <= MAX_GROW) {
                return bad(format!("grow {} must be -{MAX_GROW}..{MAX_GROW}", op.grow));
            }
            if !(op.refine.is_finite() && (0.0..=MAX_REFINE).contains(&op.refine)) {
                return bad(format!("refine {} must be 0..{MAX_REFINE}", op.refine));
            }
            match &op.shape {
                Shape::Brush { strokes } => {
                    for Stroke {
                        size,
                        hardness,
                        points: p,
                        flow,
                        pressure,
                        ..
                    } in strokes
                    {
                        if !unit(*flow) {
                            return bad(format!("stroke flow {flow} must be 0..1"));
                        }
                        if !pressure.is_empty()
                            && (pressure.len() * 2 != p.len() || !pressure.iter().all(|&v| unit(v)))
                        {
                            return bad("stroke pressure must be 0..1 for each point".into());
                        }
                        if !(size.is_finite() && *size > 0.0 && *size <= 1.0) {
                            return bad(format!("stroke size {size} must be above 0, at most 1"));
                        }
                        if !unit(*hardness) {
                            return bad(format!("stroke hardness {hardness} must be 0..1"));
                        }
                        if p.is_empty() || p.len() % 2 != 0 || !p.iter().all(|&v| pos(v)) {
                            return bad("stroke points must be x, y pairs near the picture".into());
                        }
                        points += p.len() / 2;
                    }
                }
                Shape::Linear { from, to } => {
                    if !from.iter().chain(to).all(|&v| pos(v)) {
                        return bad("gradient ends must be near the picture".into());
                    }
                }
                Shape::Radial { from, to, hardness } => {
                    if !from.iter().chain(to).all(|&v| pos(v)) {
                        return bad("circle center and edge must be near the picture".into());
                    }
                    if !unit(*hardness) {
                        return bad(format!("circle hardness {hardness} must be 0..1"));
                    }
                }
                Shape::Rect {
                    center,
                    size,
                    angle,
                }
                | Shape::Ellipse {
                    center,
                    size,
                    angle,
                } => {
                    let what = match &op.shape {
                        Shape::Ellipse { .. } => "ellipse",
                        _ => "rectangle",
                    };
                    if !center.iter().all(|&v| pos(v)) {
                        return bad(format!("{what} center must be near the picture"));
                    }
                    if !size
                        .iter()
                        .all(|&v| v.is_finite() && (0.0..=MAX_SIDE).contains(&v))
                    {
                        return bad(format!("{what} size must be 0..{MAX_SIDE}"));
                    }
                    if !(angle.is_finite() && angle.abs() <= 360.0) {
                        return bad(format!("{what} angle {angle} must be -360..360"));
                    }
                }
                Shape::Path { points: p, .. } => {
                    for q in p {
                        if !(q.len() == 2 || q.len() == 4) || !q.iter().all(|&v| pos(v)) {
                            return bad(
                                "path points must be [x, y] or [x, y, hx, hy] near the picture"
                                    .into(),
                            );
                        }
                    }
                    points += p.len();
                }
                Shape::Color { pins, .. } => {
                    if pins.len() > MAX_COLORS {
                        return bad(format!("{} colors (at most {MAX_COLORS})", pins.len()));
                    }
                    for p in pins {
                        if !p.at.iter().all(|&v| pos(v)) {
                            return bad("a color's pin must be near the picture".into());
                        }
                        if !p.hue.iter().chain(&p.light).all(|&v| unit(v)) {
                            return bad("a color's hue and light must be 0..1".into());
                        }
                    }
                }
                Shape::Text(t) => {
                    t.validate()?;
                    points += t.words.len();
                }
                // Looked up, so checked, by `Lists`.
                Shape::Mask { .. } | Shape::Piece { .. } | Shape::Found(_) => {}
                Shape::Brightness {
                    low, high, soft, ..
                } => {
                    if !(unit(*low) && unit(*high) && unit(*soft) && low <= high) {
                        return bad(format!(
                            "brightness range {low}..{high} (soft {soft}) must be 0..1, low first"
                        ));
                    }
                }
            }
        }
        if points > MAX_POINTS {
            return bad(format!("{points} stroke points (at most {MAX_POINTS})"));
        }
        Ok(())
    }

    /// The mask as drawn, with every switch on: the whole mask and each
    /// component. The GUI's overlay shows this, so a component switched off
    /// can still be seen while it is edited (D-74); the switches change
    /// the render only.
    pub fn as_drawn(&self) -> Mask {
        Mask {
            off: false,
            ops: self
                .ops
                .iter()
                .map(|op| MaskOp {
                    off: false,
                    ..op.clone()
                })
                .collect(),
            ..self.clone()
        }
    }

    /// This mask moved onto a cropped canvas (see [`Frame`]). The result is
    /// only for rendering: its values may lie beyond the limits `validate`
    /// checks, which apply to the mask as stored.
    pub fn reframed(&self, f: &Frame) -> Mask {
        let pt = |p: &[f64; 2]| {
            let (x, y) = f.at(p[0], p[1]);
            [x, y]
        };
        let ops = self
            .ops
            .iter()
            .map(|op| {
                let shape = match &op.shape {
                    Shape::Brush { strokes } => Shape::Brush {
                        strokes: strokes
                            .iter()
                            .map(|s| Stroke {
                                size: s.size * f.sl,
                                points: s
                                    .points
                                    .chunks_exact(2)
                                    .flat_map(|q| {
                                        let (x, y) = f.at(q[0], q[1]);
                                        [x, y]
                                    })
                                    .collect(),
                                ..s.clone()
                            })
                            .collect(),
                    },
                    Shape::Linear { from, to } => Shape::Linear {
                        from: pt(from),
                        to: pt(to),
                    },
                    Shape::Radial { from, to, hardness } => Shape::Radial {
                        from: pt(from),
                        to: pt(to),
                        hardness: *hardness,
                    },
                    Shape::Rect {
                        center,
                        size,
                        angle,
                    } => Shape::Rect {
                        center: pt(center),
                        size: [size[0] * f.sl, size[1] * f.sl],
                        angle: *angle,
                    },
                    Shape::Ellipse {
                        center,
                        size,
                        angle,
                    } => Shape::Ellipse {
                        center: pt(center),
                        size: [size[0] * f.sl, size[1] * f.sl],
                        angle: *angle,
                    },
                    Shape::Path { points, looped } => Shape::Path {
                        looped: *looped,
                        points: points
                            .iter()
                            .map(|q| {
                                q.chunks_exact(2)
                                    .flat_map(|p| {
                                        let (x, y) = f.at(p[0], p[1]);
                                        [x, y]
                                    })
                                    .collect()
                            })
                            .collect(),
                    },
                    Shape::Text(t) => Shape::Text(t.reframed(f)),
                    Shape::Found(found) => Shape::Found(Box::new(Found {
                        mask: found.mask.reframed(f),
                        here: found.here,
                        copies: found.copies.as_ref().map(|p| p.reframed(f)),
                    })),
                    Shape::Brightness { .. }
                    | Shape::Color { .. }
                    | Shape::Mask { .. }
                    | Shape::Piece { .. } => op.shape.clone(),
                };
                MaskOp {
                    shape,
                    feather: op.feather * f.sl,
                    grow: op.grow * f.sl,
                    refine: op.refine * f.sl,
                    ..op.clone()
                }
            })
            .collect();
        Mask {
            invert: self.invert,
            off: self.off,
            ops,
        }
    }

    /// True if a component reads the picture as it arrives at the step (a
    /// brightness or color range), so the mask can differ between two
    /// renders of the same size.
    pub fn reads_step(&self) -> bool {
        self.ops.iter().any(|op| !op.off && op.reads_step())
    }

    /// True if a component reads the original photo (refine, or a range
    /// told to), so [`Reads::original`] must be given.
    pub fn reads_original(&self) -> bool {
        self.ops.iter().any(|op| !op.off && op.reads_original())
    }

    /// How many pixels past a part the original must reach for the mask to
    /// be drawn there, as [`Mask::margin`] is for the picture at the step.
    pub fn original_margin(&self, full: (usize, usize)) -> usize {
        self.margin_of(full, MaskOp::reads_original)
    }

    fn margin_of(&self, full: (usize, usize), reads: fn(&MaskOp) -> bool) -> usize {
        let long = full.0.max(full.1) as f64;
        self.ops
            .iter()
            .filter(|op| !op.off && reads(op))
            .map(|op| {
                op.reach(long)
                    + match &op.shape {
                        // A copy may come from anywhere on the canvas.
                        Shape::Found(f) if f.copies.is_some() => full.0.max(full.1),
                        Shape::Found(f) => f.mask.margin(full).max(f.mask.original_margin(full)),
                        _ => 0,
                    }
            })
            .max()
            .unwrap_or(0)
    }

    /// True if a part is made of letters (setlist version 18).
    pub fn has_text(&self) -> bool {
        has_text(&self.ops)
    }

    /// True if it uses anything setlist version 15 added.
    pub fn is_new(&self) -> bool {
        self.ops.iter().any(MaskOp::is_new)
    }

    /// How many pixels past a part the picture at the step must reach for
    /// the mask to be drawn there ([`Mask::render_area`]), on a canvas
    /// `full` in size: none unless a component reads it.
    pub fn margin(&self, full: (usize, usize)) -> usize {
        self.margin_of(full, MaskOp::reads_step)
    }

    /// [`Mask::render`], kept for the next render that asks for the same
    /// mask at the same size (0.4.2 phase 3d): every masked jam after the
    /// one being changed draws the same mask again on every render, and a
    /// brush takes far longer to draw than most jams take to run. A mask
    /// that reads the picture is drawn every time.
    pub fn render_kept(
        &self,
        w: usize,
        h: usize,
        input: &[u8],
        cancel: Cancel<'_>,
    ) -> Result<Arc<Vec<f32>>> {
        let area = Area::whole(w, h);
        self.render_area_kept(area, self.reads_from(area, input), cancel)
    }

    /// [`Mask::render_area`], kept as [`Mask::render_kept`] keeps.
    pub fn render_area_kept(
        &self,
        area: Area,
        reads: Reads<'_>,
        cancel: Cancel<'_>,
    ) -> Result<Arc<Vec<f32>>> {
        if self.reads_step() {
            return self.render_area(area, reads, cancel).map(Arc::new);
        }
        // Drawn from the same original, if it reads it.
        let original = reads
            .original
            .filter(|_| self.reads_original())
            .map_or(0, |o| o.id);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept
            .iter()
            .position(|k| k.area == area && k.original == original && k.mask == *self)
        {
            // The most recently used first; the oldest go when space runs out.
            let k = kept.remove(i).expect("found");
            let m = k.m.clone();
            kept.push_front(k);
            return Ok(m);
        }
        // Not held while drawing: another render may want another mask.
        drop(kept);
        let m = Arc::new(self.render_area(area, reads, cancel)?);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        kept.push_front(Kept {
            mask: self.clone(),
            area,
            original,
            m: m.clone(),
        });
        let mut total = 0;
        kept.retain(|k| {
            total += k.m.len() * 4;
            total <= KEPT_BYTES || Arc::ptr_eq(&k.m, &m)
        });
        Ok(m)
    }

    /// The mask for a step on a whole `w` x `h` canvas, at either depth:
    /// `before` is the picture as it arrives there. Masks read pictures at 8
    /// bits, so a mask is the same at both depths.
    pub fn for_step<S: Sample>(
        &self,
        w: usize,
        h: usize,
        before: &[S],
        original: Option<&Original>,
        cancel: Cancel<'_>,
    ) -> Result<Arc<Vec<f32>>> {
        let area = Area::whole(w, h);
        // Rounded only for a mask that looks at it.
        let bytes = self.reads_step().then(|| to_8(before));
        let reads = Reads {
            step: bytes.as_deref().map(|b| Pixels::new(area, b)),
            original,
        };
        self.render_area_kept(area, reads, cancel)
    }

    /// The mask for a `w` x `h` raster whose bytes (R, G, B per pixel) are
    /// `input`, the picture as it arrives at the step. One value per pixel,
    /// 0..1, in raster order.
    pub fn render(&self, w: usize, h: usize, input: &[u8], cancel: Cancel<'_>) -> Result<Vec<f32>> {
        let area = Area::whole(w, h);
        self.render_area(area, self.reads_from(area, input), cancel)
    }

    /// `input` as the picture at the step, looked at only by a mask that
    /// reads it.
    fn reads_from<'a>(&self, area: Area, input: &'a [u8]) -> Reads<'a> {
        Reads {
            step: self.reads_step().then(|| Pixels::new(area, input)),
            original: None,
        }
    }

    /// The mask for a part of the canvas, with the values the whole mask
    /// has there (to within the last bit of a feather's sums). What it
    /// reads must reach past the part by [`Mask::margin`] and
    /// [`Mask::original_margin`].
    pub fn render_area(
        &self,
        area: Area,
        reads: Reads<'_>,
        cancel: Cancel<'_>,
    ) -> Result<Vec<f32>> {
        let mut m = vec![0f32; area.len()];
        // Lengths are shares of the longer side, in this raster's pixels.
        let long = area.long();
        // Each component's coverage is drawn on its own (so its feather
        // blurs only its edges), then blended into the mask. One buffer,
        // reused.
        let mut c: Vec<f32> = Vec::new();
        // A component switched off counts as absent.
        for op in self.ops.iter().filter(|op| !op.off) {
            if cancel() {
                return Err(Error::Cancelled);
            }
            // Edge work looks at the pixels around each one, so a part is
            // drawn with that much more on each side, cut off after.
            let around = area.grown(op.reach(long));
            c.clear();
            c.resize(around.len(), 0.0);
            coverage(&op.shape, &mut c, &around, reads, cancel)?;
            // Grow, refine, feather, in that order (see `edge`).
            if op.grow != 0.0 {
                edge::grow(&mut c, around.w, around.h, op.grow * long);
            }
            if op.refine > 0.0 {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                edge::refine(&mut c, &around, reads.original(&around)?, op.refine * long);
            }
            // Three box blurs in a row approximate a Gaussian; a box of
            // radius k three times has a standard deviation of about k.
            let k = op.blur(long);
            if k > 0 {
                for _ in 0..3 {
                    if cancel() {
                        return Err(Error::Cancelled);
                    }
                    blur_rows(&mut c, around.w, around.h, k);
                    blur_columns(&mut c, around.w, around.h, k);
                }
            }
            blend(&mut m, &area, &c, &around, op.mode, op.opacity);
        }
        if self.invert {
            for v in &mut m {
                *v = 1.0 - *v;
            }
        }
        Ok(m)
    }
}

/// A drawn mask kept by [`Mask::render_kept`].
struct Kept {
    mask: Mask,
    area: Area,
    /// Which original it was drawn from; 0 for a mask that reads none.
    original: u64,
    m: Arc<Vec<f32>>,
}

/// Drawn masks, the most recently used first.
static KEPT: Mutex<VecDeque<Kept>> = Mutex::new(VecDeque::new());

/// Memory for drawn masks: four at 24 MP (4 bytes a pixel), or many at a
/// preview's size.
const KEPT_BYTES: usize = 384 << 20;

/// Draw one shape's coverage (0..1 per pixel) of `area` into `c`, which
/// starts at 0. Positions are worked out on the whole canvas, so a part
/// gets the values the whole has there.
fn coverage(
    shape: &Shape,
    c: &mut [f32],
    area: &Area,
    reads: Reads<'_>,
    cancel: Cancel<'_>,
) -> Result<()> {
    let (w, h) = area.full;
    let long = area.long();
    match shape {
        Shape::Brush { strokes } => brush(c, area, long, strokes),
        Shape::Linear { from, to } => {
            let (a, d) = ends(from, to, w, h);
            let len2 = d.0 * d.0 + d.1 * d.1;
            each_pixel(c, area, |px, py| {
                if len2 < 1e-9 {
                    return 1.0;
                }
                let t = ((px - a.0) * d.0 + (py - a.1) * d.1) / len2;
                1.0 - t.clamp(0.0, 1.0)
            });
        }
        Shape::Radial { from, to, hardness } => {
            let (a, d) = ends(from, to, w, h);
            let r = (d.0 * d.0 + d.1 * d.1).sqrt();
            let edge = edge_width(r, *hardness);
            each_pixel(c, area, |px, py| {
                let (dx, dy) = (px - a.0, py - a.1);
                soft_edge(r, (dx * dx + dy * dy).sqrt(), edge)
            });
        }
        Shape::Rect {
            center,
            size,
            angle,
        } => fill_part(c, area, rect_corners(center, size, *angle, w, h, long)),
        Shape::Ellipse {
            center,
            size,
            angle,
        } => fill_part(c, area, ellipse_outline(center, size, *angle, w, h, long)),
        Shape::Found(f) => {
            if f.here {
                c.copy_from_slice(&f.mask.render_area_kept(*area, reads, cancel)?);
            }
            let Some(piece) = &f.copies else {
                return Ok(());
            };
            for copy in &piece.copies {
                let place = Place::new(copy, &piece.center, area.full);
                let from = place.source(area);
                if from.is_empty() {
                    continue;
                }
                let m = f.mask.render_area_kept(from, reads, cancel)?;
                c.par_chunks_mut(area.w).enumerate().for_each(|(y, row)| {
                    for (x, v) in row.iter_mut().enumerate() {
                        let there = place.coverage(&m, &from, area.x + x, area.y + y);
                        *v = combine(*v as f64, there, Mode::Add) as f32;
                    }
                });
            }
        }
        // Drawn as it is, it would show nothing, or everything.
        Shape::Mask { .. } | Shape::Piece { .. } => {
            return Err(Error::Recipe(
                "mask: a named mask or a piece must be looked up first (Lists::resolve)".into(),
            ));
        }
        Shape::Color { pins, original } => {
            color::coverage(c, area, reads.either(*original, area)?, pins)
        }
        Shape::Path { points, .. } => fill_part(c, area, path_outline(points, w, h)),
        Shape::Text(t) => fill_parts(c, area, t.outlines(w, h)),
        Shape::Brightness {
            low,
            high,
            soft,
            original,
        } => {
            let (low, high, soft) = (*low, *high, *soft);
            let input = reads.either(*original, area)?;
            each_color(c, area, input, |p| {
                let l =
                    (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64) / 255.0;
                if soft > 0.0 {
                    let up = ((l - (low - soft)) / soft).clamp(0.0, 1.0);
                    let down = (((high + soft) - l) / soft).clamp(0.0, 1.0);
                    up.min(down)
                } else if low <= l && l <= high {
                    1.0
                } else {
                    0.0
                }
            });
        }
    }
    Ok(())
}

/// A drawn shape's coverage of `area` on its own, for the paper
/// ([`crate::paper`]): one that reads no picture.
pub(crate) fn drawn(shape: &Shape, area: &Area) -> Vec<f32> {
    let mut c = vec![0f32; area.len()];
    let reads = Reads {
        step: None,
        original: None,
    };
    coverage(shape, &mut c, area, reads, &|| false).expect("a shape that reads no picture");
    c
}

/// The outline of a shape that has one, on a picture of `full` pixels.
pub(crate) fn outline(shape: &Shape, full: (usize, usize)) -> Option<Vec<Pt>> {
    let (w, h) = full;
    let long = w.max(h) as f64;
    match shape {
        Shape::Rect {
            center,
            size,
            angle,
        } => Some(rect_corners(center, size, *angle, w, h, long)),
        Shape::Ellipse {
            center,
            size,
            angle,
        } => Some(ellipse_outline(center, size, *angle, w, h, long)),
        Shape::Path { points, .. } => Some(path_outline(points, w, h)),
        _ => None,
    }
}

/// The box round a drawn shape, in pixels: left, top, right, bottom.
pub(crate) fn bounds(shape: &Shape, full: (usize, usize)) -> (f64, f64, f64, f64) {
    let (w, h) = (full.0 as f64, full.1 as f64);
    let points: Vec<(Pt, f64)> = match shape {
        Shape::Brush { strokes } => strokes
            .iter()
            .filter(|s| !s.erase)
            .flat_map(|s| {
                let r = s.size * w.max(h) / 2.0;
                s.points
                    .chunks_exact(2)
                    .map(move |p| ((p[0] * w, p[1] * h), r))
            })
            .collect(),
        _ => outline(shape, full)
            .unwrap_or_default()
            .into_iter()
            .map(|p| (p, 0.0))
            .collect(),
    };
    let none = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let all = points.iter().fold(none, |b, ((x, y), r)| {
        (
            b.0.min(x - r),
            b.1.min(y - r),
            b.2.max(x + r),
            b.3.max(y + r),
        )
    });
    if points.is_empty() {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        all
    }
}

/// Fill an outline (canvas pixels) into the part `area`.
fn fill_part(c: &mut [f32], area: &Area, outline: Vec<Pt>) {
    fill_parts(c, area, vec![outline]);
}

/// Fill several outlines at once: one inside another, drawn the other way
/// round, is a hole.
pub(crate) fn fill_parts(c: &mut [f32], area: &Area, mut outlines: Vec<Vec<Pt>>) {
    for p in outlines.iter_mut().flatten() {
        *p = (p.0 - area.x as f64, p.1 - area.y as f64);
    }
    fill::fill(c, area.w, area.h, &outlines);
}

/// Set every pixel of `area` to `f(R, G, B)` of the picture there.
fn each_color(c: &mut [f32], area: &Area, p: Pixels<'_>, f: impl Fn(&[u8]) -> f64 + Sync) {
    c.par_chunks_mut(area.w.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            for (v, rgb) in row.iter_mut().zip(p.row(area, y).chunks_exact(3)) {
                *v = f(rgb) as f32;
            }
        });
}

/// A rectangle's corners in pixels, in order around it.
fn rect_corners(
    center: &[f64; 2],
    size: &[f64; 2],
    angle: f64,
    w: usize,
    h: usize,
    long: f64,
) -> Vec<Pt> {
    let (cx, cy) = (center[0] * w as f64, center[1] * h as f64);
    let (hu, hv) = (size[0] * long * 0.5, size[1] * long * 0.5);
    // Unturned is the common case; keep it exact (cos_turns(0) is 1 only
    // to within the last bit).
    let (cos, sin) = if angle == 0.0 {
        (1.0, 0.0)
    } else {
        let t = angle / 360.0;
        (dsp::cos_turns(t), dsp::sin_turns(t))
    };
    // Clockwise on screen, since y points down: the width runs along
    // (cos, sin) and the height along (-sin, cos).
    let corner = |su: f64, sv: f64| {
        (
            cx + su * hu * cos - sv * hv * sin,
            cy + su * hu * sin + sv * hv * cos,
        )
    };
    vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

/// An ellipse's outline in pixels: a polygon with enough sides that none
/// strays more than a twentieth of a pixel from the curve.
fn ellipse_outline(
    center: &[f64; 2],
    size: &[f64; 2],
    angle: f64,
    w: usize,
    h: usize,
    long: f64,
) -> Vec<Pt> {
    let (cx, cy) = (center[0] * w as f64, center[1] * h as f64);
    let (ru, rv) = (size[0] * long * 0.5, size[1] * long * 0.5);
    // A side spanning the angle t of a circle of radius r bows r t^2 / 8.
    let sides = (std::f64::consts::TAU * (ru.max(rv) / (8.0 * 0.05)).sqrt()).ceil();
    let n = (sides as usize).clamp(16, 8192);
    let t = angle / 360.0;
    let (cos, sin) = if angle == 0.0 {
        (1.0, 0.0)
    } else {
        (dsp::cos_turns(t), dsp::sin_turns(t))
    };
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64;
            let (u, v) = (ru * dsp::cos_turns(a), rv * dsp::sin_turns(a));
            (cx + u * cos - v * sin, cy + u * sin + v * cos)
        })
        .collect()
}

/// A pen path's outline in pixels: straight sides between corners, and
/// cubic curves where a side starts or ends at a smooth point.
fn path_outline(points: &[Vec<f64>], w: usize, h: usize) -> Vec<Pt> {
    let (wf, hf) = (w as f64, h as f64);
    let anchor = |p: &[f64]| (p[0] * wf, p[1] * hf);
    let handle = |p: &[f64]| (p.len() == 4).then(|| (p[2] * wf, p[3] * hf));
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let mut out = vec![anchor(&points[0])];
    for i in 0..n {
        let (p, q) = (&points[i], &points[(i + 1) % n]);
        let (a, d) = (anchor(p), anchor(q));
        match (handle(p), handle(q)) {
            (None, None) => out.push(d),
            (hp, hq) => {
                // The side leaves p along p's handle and arrives at q along
                // the mirror of q's.
                let b = hp.unwrap_or(a);
                let c = hq.map_or(d, |hq| (2.0 * d.0 - hq.0, 2.0 * d.1 - hq.1));
                fill::flatten_cubic(a, b, c, d, &mut out);
            }
        }
    }
    // The last side ended back on the first point.
    out.pop();
    out
}

/// Combine the mask so far with a component's value at one pixel.
fn combine(m: f64, v: f64, mode: Mode) -> f64 {
    match mode {
        Mode::Add => m + v - m * v,
        Mode::Subtract => m * (1.0 - v),
        Mode::Intersect => m * v,
    }
}

/// Blend a component's coverage `c` into the mask `m` with its mode, scaled
/// by its opacity: the mask moves `opacity` of the way from where it was to
/// where the full combination would take it. For add and subtract that is
/// the same as scaling the coverage; for intersect it lets an opacity below
/// 1 limit only partly, instead of darkening everything.
///
/// `m` covers `area`; `c` covers `around`, which holds it.
fn blend(m: &mut [f32], area: &Area, c: &[f32], around: &Area, mode: Mode, opacity: f64) {
    let (dx, dy) = (area.x - around.x, area.y - around.y);
    m.par_chunks_mut(area.w.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            let from = &c[(dy + y) * around.w + dx..][..area.w];
            for (mv, &cv) in row.iter_mut().zip(from) {
                let (a, v) = (*mv as f64, cv as f64);
                let full = combine(a, v, mode);
                // At full opacity, exactly the combination (no rounding detour).
                let out = if opacity == 1.0 {
                    full
                } else {
                    a + (full - a) * opacity
                };
                *mv = out as f32;
            }
        });
}

/// Width of the soft edge of a round shape of radius `r` (pixels). Even the
/// hardest edge keeps a pixel of softness, which is anti-aliasing.
fn edge_width(r: f64, hardness: f64) -> f64 {
    (r * (1.0 - hardness)).max(1.0)
}

/// Coverage at distance `d` from the centre of a round shape of radius
/// `r`: 1 inside, 0 outside, and a smoothstep across the `edge`, a fade
/// that starts and ends flat, so no ring shows.
fn soft_edge(r: f64, d: f64, edge: f64) -> f64 {
    smooth(((r - d) / edge).clamp(0.0, 1.0))
}

/// Smoothstep: 0 to 1, leaving and arriving flat.
fn smooth(s: f64) -> f64 {
    s * s * (3.0 - 2.0 * s)
}

/// Gradient ends in pixels: the start, and the vector to the end.
fn ends(from: &[f64; 2], to: &[f64; 2], w: usize, h: usize) -> ((f64, f64), (f64, f64)) {
    let (w, h) = (w as f64, h as f64);
    let a = (from[0] * w, from[1] * h);
    (a, (to[0] * w - a.0, to[1] * h - a.1))
}

/// Set every pixel of `area` to `f(x, y)` (pixel centres on the canvas).
fn each_pixel(c: &mut [f32], area: &Area, f: impl Fn(f64, f64) -> f64 + Sync) {
    let w = area.w.max(1);
    c.par_iter_mut().enumerate().for_each(|(i, v)| {
        let (x, y) = ((area.x + i % w) as f64 + 0.5, (area.y + i / w) as f64 + 0.5);
        *v = f(x, y) as f32;
    });
}

/// A rectangle of pixels, `x0..x1` by `y0..y1`.
#[derive(Clone, Copy)]
struct Rect {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Rect {
    fn width(self) -> usize {
        self.x1 - self.x0
    }
}

/// A stroke's point in pixels, with its radius and how much paint it lays
/// down there: the same all along, unless the pen's pressure changes them.
#[derive(Clone, Copy)]
struct Dab {
    x: f64,
    y: f64,
    r: f64,
    flow: f64,
}

/// The lightest touch still draws a line this much of the brush wide.
const THINNEST: f64 = 0.12;

/// A stroke's points in pixels.
fn stroke_dabs(s: &Stroke, w: usize, h: usize, long: f64) -> Vec<Dab> {
    let (wf, hf) = (w as f64, h as f64);
    let r = s.size * long * 0.5;
    s.points
        .chunks_exact(2)
        .enumerate()
        .map(|(i, p)| {
            let (mut width, mut flow) = (1.0, s.flow);
            if let Some(&force) = s.pressure.get(i) {
                if s.press != Press::Flow {
                    width = THINNEST + (1.0 - THINNEST) * force;
                }
                if s.press != Press::Size {
                    flow *= force;
                }
            }
            Dab {
                x: p[0] * wf,
                y: p[1] * hf,
                r: (r * width).max(0.5),
                flow,
            }
        })
        .collect()
}

/// The pixels of `area` a stroke can touch; none if it lies entirely
/// outside.
fn stroke_rect(dabs: &[Dab], area: &Area) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &Dab { x, y, r, .. } in dabs {
        x0 = x0.min(x - r);
        y0 = y0.min(y - r);
        x1 = x1.max(x + r);
        y1 = y1.max(y + r);
    }
    let clip = |v: f64, lo: usize, n: usize| (v.floor().max(0.0) as usize).clamp(lo, lo + n);
    let r = Rect {
        x0: clip(x0, area.x, area.w),
        y0: clip(y0, area.y, area.h),
        x1: clip(x1 + 1.0, area.x, area.w),
        y1: clip(y1 + 1.0, area.y, area.h),
    };
    (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
}

/// One stroke's coverage inside `rect`: the union of round-capped segments
/// between its points, with a soft edge. Each pixel takes the maximum over
/// segments, so joints are not painted twice.
fn stroke_coverage(dabs: &[Dab], hardness: f64, rect: Rect) -> Vec<f32> {
    let bw = rect.width();
    let mut cov = vec![0f32; bw * (rect.y1 - rect.y0)];
    let segments: Vec<(Dab, Dab)> = if dabs.len() == 1 {
        vec![(dabs[0], dabs[0])]
    } else {
        dabs.windows(2).map(|s| (s[0], s[1])).collect()
    };
    let clip = |v: f64, lo: usize, hi: usize| (v.floor().max(0.0) as usize).clamp(lo, hi);
    // Each segment with the box of pixels it can reach.
    let boxes: Vec<_> = segments
        .into_iter()
        .map(|(a, b)| {
            let radius = a.r.max(b.r);
            let sx0 = clip(a.x.min(b.x) - radius, rect.x0, rect.x1);
            let sy0 = clip(a.y.min(b.y) - radius, rect.y0, rect.y1);
            let sx1 = clip(a.x.max(b.x) + radius + 1.0, rect.x0, rect.x1);
            let sy1 = clip(a.y.max(b.y) + radius + 1.0, rect.y0, rect.y1);
            (a, b, sx0..sx1, sy0..sy1)
        })
        .collect();
    // Row by row, over the cores (0.4.2 phase 3c). A pixel keeps the
    // largest value any segment gives it, and the largest of the same
    // values is the same in any order, so the rows are independent.
    cov.par_chunks_mut(bw).enumerate().for_each(|(ry, row)| {
        let y = rect.y0 + ry;
        let py = y as f64 + 0.5;
        for (a, b, xs, ys) in &boxes {
            if !ys.contains(&y) {
                continue;
            }
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let (dr, df) = (b.r - a.r, b.flow - a.flow);
            let len2 = dx * dx + dy * dy;
            for x in xs.clone() {
                let px = x as f64 + 0.5;
                // Distance from the pixel centre to the segment.
                let t = if len2 > 0.0 {
                    (((px - a.x) * dx + (py - a.y) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (ex, ey) = (px - (a.x + t * dx), py - (a.y + t * dy));
                let d = (ex * ex + ey * ey).sqrt();
                // Size and flow go evenly from one point to the next.
                let r = a.r + t * dr;
                let v = soft_edge(r, d, edge_width(r, hardness)) * (a.flow + t * df);
                let v = v as f32;
                let c = &mut row[x - rect.x0];
                if v > *c {
                    *c = v;
                }
            }
        }
    });
    cov
}

/// A brush's coverage: its strokes in order, each painted (or erased) on
/// the brush's own layer, touching only the pixels it can reach.
fn brush(c: &mut [f32], area: &Area, long: f64, strokes: &[Stroke]) {
    let (w, h) = area.full;
    for s in strokes {
        let dabs = stroke_dabs(s, w, h, long);
        let Some(r) = stroke_rect(&dabs, area) else {
            continue;
        };
        let one = stroke_coverage(&dabs, s.hardness, r);
        let how = if s.erase { Mode::Subtract } else { Mode::Add };
        c[(r.y0 - area.y) * area.w..(r.y1 - area.y) * area.w]
            .par_chunks_mut(area.w)
            .zip(one.par_chunks(r.width()))
            .for_each(|(row, ones)| {
                for (cv, &v) in row[r.x0 - area.x..r.x1 - area.x].iter_mut().zip(ones) {
                    *cv = combine(*cv as f64, v as f64, how) as f32;
                }
            });
    }
}

/// Box blur of radius `k` along each row, edges extended.
fn blur_rows(m: &mut [f32], w: usize, h: usize, k: usize) {
    let n = (2 * k + 1) as f64;
    // Each row alone, over the cores, each with its own copy of the row.
    m[..w * h].par_chunks_mut(w).for_each_init(
        || vec![0f32; w],
        |line, row| {
            line.copy_from_slice(row);
            let at = |i: isize| line[i.clamp(0, w as isize - 1) as usize] as f64;
            // Running sum of the window centred on x.
            let mut s: f64 = (-(k as isize)..=k as isize).map(at).sum();
            for (x, out) in row.iter_mut().enumerate() {
                *out = (s / n) as f32;
                let x = x as isize;
                s += at(x + k as isize + 1) - at(x - k as isize);
            }
        },
    );
}

/// Box blur of radius `k` down each column, edges extended. Works a row at
/// a time with one running sum per column, so memory is read in order.
/// Strips of columns go to different cores (0.4.2 phase 3c): each column's
/// sum is added up in the same order as on one core.
fn blur_columns(m: &mut [f32], w: usize, h: usize, k: usize) {
    const STRIP: usize = 256;
    let src = m.to_vec();
    let n = (2 * k + 1) as f64;
    let strips: Vec<(usize, Vec<f32>)> = (0..w)
        .step_by(STRIP)
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|x0| {
            let x1 = (x0 + STRIP).min(w);
            let sw = x1 - x0;
            let row = |y: isize| {
                let y = y.clamp(0, h as isize - 1) as usize;
                &src[y * w + x0..y * w + x1]
            };
            let mut out = vec![0f32; sw * h];
            let mut s = vec![0f64; sw];
            for y in -(k as isize)..=k as isize {
                for (acc, &v) in s.iter_mut().zip(row(y)) {
                    *acc += v as f64;
                }
            }
            for y in 0..h {
                for (o, acc) in out[y * sw..(y + 1) * sw].iter_mut().zip(&s) {
                    *o = (acc / n) as f32;
                }
                let (add, sub) = (
                    row(y as isize + k as isize + 1),
                    row(y as isize - k as isize),
                );
                for ((acc, &a), &b) in s.iter_mut().zip(add).zip(sub) {
                    *acc += a as f64 - b as f64;
                }
            }
            (x0, out)
        })
        .collect();
    for (x0, out) in strips {
        let sw = out.len() / h.max(1);
        for y in 0..h {
            m[y * w + x0..y * w + x0 + sw].copy_from_slice(&out[y * sw..(y + 1) * sw]);
        }
    }
}

/// Blend a step's result over its input: `after = before + (after -
/// before) * coverage * opacity`, per pixel, rounded to the nearest value
/// (byte, or 16-bit sample). Without a mask, coverage is 1 everywhere.
///
/// Pixel by pixel, so over the cores (0.4.2 phase 3c).
///
/// Bytes only, as before 0.6.0; [`composite_at`] takes either depth.
pub fn composite(before: &[u8], after: &mut [u8], mask: Option<&[f32]>, opacity: f64) {
    composite_at(before, after, mask, opacity)
}

/// [`composite`] at either depth: bytes, or 16-bit samples.
pub fn composite_at<S: Sample>(before: &[S], after: &mut [S], mask: Option<&[f32]>, opacity: f64) {
    before
        .par_chunks_exact(3)
        .zip(after.par_chunks_exact_mut(3))
        .enumerate()
        .for_each(|(i, (b, a))| {
            let m = mask.map_or(1.0, |c| c[i] as f64) * opacity;
            if m >= 1.0 {
                return;
            }
            if m <= 0.0 {
                a.copy_from_slice(b);
                return;
            }
            for (av, &bv) in a.iter_mut().zip(b) {
                let (av0, bv) = (av.to_u32() as f64, bv.to_u32() as f64);
                let v = bv + (av0 - bv) * m;
                *av = S::from_u32((v + 0.5).floor() as u32);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::NEVER;

    fn grey(w: usize, h: usize, v: u8) -> Vec<u8> {
        vec![v; w * h * 3]
    }

    fn at(m: &[f32], w: usize, x: usize, y: usize) -> f32 {
        m[y * w + x]
    }

    fn render(mask: &Mask, w: usize, h: usize) -> Vec<f32> {
        mask.render(w, h, &grey(w, h, 0), NEVER).unwrap()
    }

    fn masked(ops: Vec<MaskOp>) -> Mask {
        Mask {
            ops,
            ..Mask::default()
        }
    }

    /// A hard-edged single-point stroke.
    fn dab(erase: bool, x: f64, y: f64, size: f64) -> Stroke {
        Stroke {
            erase,
            size,
            hardness: 1.0,
            points: vec![x, y],
            ..Stroke::default()
        }
    }

    /// A brush component with one dab.
    fn dot(mode: Mode, x: f64, y: f64, size: f64) -> MaskOp {
        MaskOp::new(
            Shape::Brush {
                strokes: vec![dab(false, x, y, size)],
            },
            mode,
        )
    }

    fn circle(mode: Mode, from: [f64; 2], to: [f64; 2]) -> MaskOp {
        MaskOp::new(
            Shape::Radial {
                from,
                to,
                hardness: 1.0,
            },
            mode,
        )
    }

    /// On (1) left of x = 0.5, off right of it: a linear gradient squeezed
    /// to a step.
    fn left_half() -> MaskOp {
        MaskOp::new(
            Shape::Linear {
                from: [0.5, 0.0],
                to: [0.5001, 0.0],
            },
            Mode::Add,
        )
    }

    #[test]
    fn empty_mask_hides_everything_and_invert_shows_it() {
        assert!(render(&Mask::default(), 4, 4).iter().all(|&v| v == 0.0));
        let inv = Mask {
            invert: true,
            ..Mask::default()
        };
        assert!(render(&inv, 4, 4).iter().all(|&v| v == 1.0));
    }

    #[test]
    fn a_stroke_covers_its_path_and_nothing_else() {
        // A horizontal stroke across the middle of a 40 x 20 raster.
        let mask = masked(vec![MaskOp::new(
            Shape::Brush {
                strokes: vec![Stroke {
                    erase: false,
                    size: 0.1, // 4 px wide
                    hardness: 1.0,
                    points: vec![0.1, 0.5, 0.9, 0.5],
                    ..Stroke::default()
                }],
            },
            Mode::Add,
        )]);
        let m = render(&mask, 40, 20);
        assert_eq!(at(&m, 40, 20, 10), 1.0);
        assert_eq!(at(&m, 40, 20, 2), 0.0);
        assert_eq!(at(&m, 40, 1, 10), 0.0);
    }

    #[test]
    fn the_eraser_takes_back_its_own_brush_only() {
        // A radial underneath, then a brush whose eraser crosses both.
        let mask = masked(vec![
            circle(Mode::Add, [0.25, 0.5], [0.4, 0.5]),
            MaskOp::new(
                Shape::Brush {
                    strokes: vec![
                        dab(false, 0.75, 0.5, 0.5),
                        // An erase line through both shapes.
                        Stroke {
                            erase: true,
                            size: 0.1,
                            hardness: 1.0,
                            points: vec![0.05, 0.5, 0.95, 0.5],
                            ..Stroke::default()
                        },
                    ],
                },
                Mode::Add,
            ),
        ]);
        let m = render(&mask, 40, 20);
        assert_eq!(at(&m, 40, 30, 10), 0.0, "the brush's own paint is erased");
        assert_eq!(at(&m, 40, 30, 5), 1.0, "the rest of the brush stays");
        assert_eq!(at(&m, 40, 10, 10), 1.0, "the radial is untouched");
    }

    #[test]
    fn a_subtracting_brush_cuts_into_everything() {
        let mask = masked(vec![
            circle(Mode::Add, [0.5, 0.5], [1.0, 0.5]),
            dot(Mode::Subtract, 0.5, 0.5, 0.2),
        ]);
        let m = render(&mask, 20, 20);
        assert_eq!(at(&m, 20, 10, 10), 0.0, "cut out");
        assert_eq!(at(&m, 20, 10, 6), 1.0, "radial around it");
    }

    #[test]
    fn an_empty_brush_changes_nothing_unless_it_intersects() {
        let base = circle(Mode::Add, [0.5, 0.5], [1.0, 0.5]);
        let with = |mode| {
            masked(vec![
                base.clone(),
                MaskOp::new(Shape::Brush { strokes: vec![] }, mode),
            ])
        };
        let plain = render(&masked(vec![base.clone()]), 10, 10);
        assert_eq!(render(&with(Mode::Add), 10, 10), plain);
        assert_eq!(render(&with(Mode::Subtract), 10, 10), plain);
        assert!(
            render(&with(Mode::Intersect), 10, 10)
                .iter()
                .all(|&v| v == 0.0)
        );
    }

    #[test]
    fn linear_gradient_fades_from_start_to_end() {
        let mask = masked(vec![MaskOp::new(
            Shape::Linear {
                from: [0.0, 0.5],
                to: [1.0, 0.5],
            },
            Mode::Add,
        )]);
        let m = render(&mask, 10, 2);
        let row: Vec<f32> = (0..10).map(|x| at(&m, 10, x, 0)).collect();
        assert!(row.windows(2).all(|p| p[0] > p[1]), "{row:?}");
        assert!((row[0] - 0.95).abs() < 1e-6 && (row[9] - 0.05).abs() < 1e-6);
    }

    #[test]
    fn radial_is_a_hard_circle_unless_softened() {
        let ring = |hardness: f64| {
            masked(vec![MaskOp::new(
                Shape::Radial {
                    from: [0.5, 0.5],
                    to: [0.75, 0.5], // radius 10 px on a 40 px square
                    hardness,
                },
                Mode::Add,
            )])
        };
        let hard = render(&ring(1.0), 40, 40);
        // Full right up to the edge, nothing past it: no fade of its own.
        assert_eq!(at(&hard, 40, 20, 20), 1.0);
        assert_eq!(at(&hard, 40, 28, 20), 1.0);
        assert_eq!(at(&hard, 40, 31, 20), 0.0);
        assert_eq!(at(&hard, 40, 0, 0), 0.0);
        // A lower hardness fades toward the centre, like a soft brush.
        let soft = render(&ring(0.0), 40, 40);
        let v = at(&soft, 40, 26, 20);
        assert!(v > 0.05 && v < 0.6, "{v}");
        // A recipe that leaves hardness (and mode, opacity, feather) out
        // gets the hard circle, added at full strength.
        let op: MaskOp =
            toml::from_str("shape = \"radial\"\nfrom = [0.5, 0.5]\nto = [0.6, 0.5]").unwrap();
        assert_eq!(op, circle(Mode::Add, [0.5, 0.5], [0.6, 0.5]));
    }

    fn rect(center: [f64; 2], size: [f64; 2], angle: f64) -> Mask {
        masked(vec![MaskOp::new(
            Shape::Rect {
                center,
                size,
                angle,
            },
            Mode::Add,
        )])
    }

    fn sum(m: &[f32]) -> f64 {
        m.iter().map(|&v| v as f64).sum()
    }

    #[test]
    fn a_rectangle_is_crisp_and_turns_about_its_centre() {
        // 40 x 20 raster: sizes are shares of the longer side (40 px), so
        // [0.5, 0.25] is 20 x 10 px, centred: x 10..30, y 5..15.
        let m = render(&rect([0.5, 0.5], [0.5, 0.25], 0.0), 40, 20);
        assert_eq!(at(&m, 40, 10, 5), 1.0);
        assert_eq!(at(&m, 40, 29, 14), 1.0);
        assert_eq!(at(&m, 40, 9, 10), 0.0);
        assert_eq!(at(&m, 40, 20, 15), 0.0);
        assert_eq!(sum(&m), 200.0);
        // Turned a quarter: 10 wide, 20 tall, still centred.
        let m = render(&rect([0.5, 0.5], [0.5, 0.25], 90.0), 40, 40);
        assert!(at(&m, 40, 20, 11) > 0.999 && at(&m, 40, 20, 28) > 0.999);
        assert!(at(&m, 40, 12, 20) < 0.001, "the old width is gone");
        // Any turn keeps the area, anti-aliased rather than jagged.
        let m = render(&rect([0.5, 0.5], [0.5, 0.25], 30.0), 40, 40);
        assert!((sum(&m) - 200.0).abs() < 1e-3, "{}", sum(&m));
        assert!(
            m.iter().any(|&v| v > 0.1 && v < 0.9),
            "edges are anti-aliased"
        );
        // Turning by 180 changes nothing visible (to within rounding).
        let a = render(&rect([0.4, 0.6], [0.3, 0.2], 0.0), 40, 40);
        let b = render(&rect([0.4, 0.6], [0.3, 0.2], 180.0), 40, 40);
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6));
    }

    #[test]
    fn a_path_fills_its_outline_and_curves_at_smooth_points() {
        let path = |points: Vec<Vec<f64>>| {
            masked(vec![MaskOp::new(
                Shape::Path {
                    points,
                    looped: false,
                },
                Mode::Add,
            )])
        };
        // A right triangle with corners: half the square under it.
        let tri = path(vec![vec![0.0, 0.0], vec![1.0, 0.0], vec![0.0, 1.0]]);
        let m = render(&tri, 20, 20);
        assert!((sum(&m) - 200.0).abs() < 1e-3);
        assert_eq!(at(&m, 20, 2, 2), 1.0);
        assert_eq!(at(&m, 20, 17, 17), 0.0);
        // A diamond of corners, then the same points made smooth with
        // handles along the square's sides: the curves bulge out toward
        // the square, so more is covered, but never past it.
        let corners = vec![
            vec![0.5, 0.1],
            vec![0.9, 0.5],
            vec![0.5, 0.9],
            vec![0.1, 0.5],
        ];
        let smooth = vec![
            vec![0.5, 0.1, 0.7, 0.1],
            vec![0.9, 0.5, 0.9, 0.7],
            vec![0.5, 0.9, 0.3, 0.9],
            vec![0.1, 0.5, 0.1, 0.3],
        ];
        let (d, r) = (
            render(&path(corners), 40, 40),
            render(&path(smooth), 40, 40),
        );
        assert!((sum(&d) - 0.5 * 32.0 * 32.0).abs() < 1e-3);
        assert!(sum(&r) > sum(&d) + 100.0 && sum(&r) < 32.0 * 32.0);
        assert_eq!(at(&r, 40, 0, 0), 0.0);
        // Too few points to enclose anything: nothing, but no error.
        assert!(
            render(&path(vec![vec![0.2, 0.2], vec![0.8, 0.8]]), 10, 10)
                .iter()
                .all(|&v| v == 0.0)
        );
        assert!(render(&path(vec![]), 10, 10).iter().all(|&v| v == 0.0));
    }

    #[test]
    fn rectangles_and_paths_read_from_a_recipe() {
        let op: MaskOp = toml::from_str(
            "shape = \"rect\"\ncenter = [0.5, 0.5]\nsize = [0.2, 0.1]\nmode = \"subtract\"",
        )
        .unwrap();
        assert_eq!(
            op,
            MaskOp::new(
                Shape::Rect {
                    center: [0.5, 0.5],
                    size: [0.2, 0.1],
                    angle: 0.0
                },
                Mode::Subtract
            )
        );
        let op: MaskOp = toml::from_str(
            "shape = \"path\"\npoints = [[0.1, 0.1], [0.9, 0.2, 0.95, 0.4], [0.3, 0.8]]",
        )
        .unwrap();
        let Shape::Path { points, .. } = &op.shape else {
            panic!("{op:?}")
        };
        assert_eq!(points[1], vec![0.9, 0.2, 0.95, 0.4]);
        // And back out: an unturned rectangle leaves its angle out.
        let text = toml::to_string(&rect([0.5, 0.5], [0.2, 0.1], 0.0).ops[0]).unwrap();
        assert!(!text.contains("angle"), "{text}");
    }

    /// A kept mask is the mask drawn afresh, and one that reads the
    /// picture follows the picture rather than coming back from before.
    #[test]
    fn kept_masks_match_and_brightness_is_never_stale() {
        let strokes = vec![dab(false, 0.3, 0.4, 0.2), dab(true, 0.35, 0.4, 0.05)];
        let mask = masked(vec![MaskOp::new(Shape::Brush { strokes }, Mode::Add)]);
        let input = grey(37, 23, 0);
        let fresh = mask.render(37, 23, &input, NEVER).unwrap();
        for _ in 0..2 {
            assert_eq!(*mask.render_kept(37, 23, &input, NEVER).unwrap(), fresh);
        }
        let bright = masked(vec![MaskOp::new(
            Shape::Brightness {
                low: 0.5,
                high: 1.0,
                soft: 0.0,
                original: false,
            },
            Mode::Add,
        )]);
        let dark = bright.render_kept(3, 1, &grey(3, 1, 30), NEVER).unwrap();
        let light = bright.render_kept(3, 1, &grey(3, 1, 230), NEVER).unwrap();
        assert_eq!((*dark).clone(), vec![0.0; 3]);
        assert_eq!((*light).clone(), vec![1.0; 3]);
    }

    #[test]
    fn brightness_selects_by_level() {
        let mut input = grey(2, 1, 30);
        input[3..6].copy_from_slice(&[230, 230, 230]);
        let mask = masked(vec![MaskOp::new(
            Shape::Brightness {
                low: 0.5,
                high: 1.0,
                soft: 0.0,
                original: false,
            },
            Mode::Add,
        )]);
        assert_eq!(mask.render(2, 1, &input, NEVER).unwrap(), vec![0.0, 1.0]);
    }

    #[test]
    fn intersect_keeps_only_the_overlap() {
        let mask = masked(vec![
            MaskOp::new(
                Shape::Linear {
                    from: [0.0, 0.0],
                    to: [0.0, 0.0],
                },
                Mode::Add,
            ),
            dot(Mode::Intersect, 0.25, 0.5, 0.3),
        ]);
        let m = render(&mask, 20, 10);
        assert_eq!(at(&m, 20, 5, 5), 1.0);
        assert_eq!(at(&m, 20, 15, 5), 0.0);
    }

    #[test]
    fn feather_softens_its_own_component_only() {
        let (w, h) = (100, 40);
        let hard = render(&masked(vec![left_half()]), w, h);
        assert_eq!((at(&hard, w, 48, 20), at(&hard, w, 52, 20)), (1.0, 0.0));

        // The same edge feathered, next to a hard circle on the right.
        let soft_half = MaskOp {
            feather: 0.05,
            ..left_half()
        };
        let m = render(
            &masked(vec![soft_half, circle(Mode::Add, [0.85, 0.5], [0.95, 0.5])]),
            w,
            h,
        );
        // The feathered edge ramps; its middle stays on.
        let (l, r) = (at(&m, w, 48, 20), at(&m, w, 52, 20));
        assert!(l < 1.0 && l > 0.5 && r > 0.0 && r < 0.5, "{l} {r}");
        assert!(at(&m, w, 5, 20) > 0.999);
        // The circle (radius 10 px around x = 85) keeps its hard edge.
        assert_eq!(at(&m, w, 85, 20), 1.0);
        assert_eq!(at(&m, w, 93, 20), 1.0);
        assert!(at(&m, w, 96, 20) < 0.01);
    }

    #[test]
    fn opacity_scales_what_a_component_does() {
        let half = |op: MaskOp| MaskOp { opacity: 0.5, ..op };
        // Added at half strength.
        let m = render(&masked(vec![half(left_half())]), 10, 2);
        assert_eq!((at(&m, 10, 2, 0), at(&m, 10, 8, 0)), (0.5, 0.0));
        // Subtracted at half strength: halves what was there. (A dot of
        // radius 3 px, so the pixel tested is fully inside it.)
        let m = render(
            &masked(vec![left_half(), half(dot(Mode::Subtract, 0.2, 0.5, 0.3))]),
            20,
            20,
        );
        assert_eq!(at(&m, 20, 4, 10), 0.5);
        // Intersected at half strength: outside the limit keeps half, and
        // nothing darkens inside it.
        let all_on = MaskOp::new(
            Shape::Linear {
                from: [0.0, 0.0],
                to: [0.0, 0.0],
            },
            Mode::Add,
        );
        let mut limit = half(left_half());
        limit.mode = Mode::Intersect;
        let m = render(&masked(vec![all_on, limit]), 10, 2);
        assert_eq!((at(&m, 10, 2, 0), at(&m, 10, 8, 0)), (1.0, 0.5));
        // At zero a component does nothing at all.
        let m = render(
            &masked(vec![MaskOp {
                opacity: 0.0,
                ..left_half()
            }]),
            10,
            2,
        );
        assert!(m.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn a_component_switched_off_counts_as_absent() {
        // A circle cut out of the left half; with the cut switched off the
        // half is whole again, and with the half off nothing is left.
        let cut = circle(Mode::Subtract, [0.25, 0.5], [0.35, 0.5]);
        let whole = render(&masked(vec![left_half()]), 40, 20);
        let off = MaskOp {
            off: true,
            ..cut.clone()
        };
        assert_eq!(render(&masked(vec![left_half(), off]), 40, 20), whole);
        assert!(
            at(
                &render(&masked(vec![left_half(), cut.clone()]), 40, 20),
                40,
                10,
                10
            ) < 1.0
        );
        let half_off = MaskOp {
            off: true,
            ..left_half()
        };
        assert!(
            render(&masked(vec![half_off, cut]), 40, 20)
                .iter()
                .all(|&v| v == 0.0)
        );
    }

    #[test]
    fn a_preview_sized_mask_matches_the_full_one() {
        let mask = masked(vec![
            MaskOp {
                feather: 0.02,
                ..MaskOp::new(
                    Shape::Brush {
                        strokes: vec![
                            Stroke {
                                erase: false,
                                size: 0.08,
                                hardness: 0.3,
                                points: vec![0.1, 0.2, 0.5, 0.6, 0.8, 0.3],
                                ..Stroke::default()
                            },
                            Stroke {
                                erase: true,
                                size: 0.03,
                                hardness: 0.6,
                                points: vec![0.45, 0.5, 0.55, 0.65],
                                ..Stroke::default()
                            },
                        ],
                    },
                    Mode::Add,
                )
            },
            MaskOp {
                opacity: 0.7,
                feather: 0.01,
                ..circle(Mode::Subtract, [0.5, 0.6], [0.6, 0.6])
            },
        ]);
        let full = render(&mask, 400, 300);
        let small = render(&mask, 100, 75);
        // Average the full mask over each 4x4 block and compare.
        let mut err = 0.0;
        for y in 0..75 {
            for x in 0..100 {
                let mut s = 0.0;
                for dy in 0..4 {
                    for dx in 0..4 {
                        s += at(&full, 400, x * 4 + dx, y * 4 + dy) as f64;
                    }
                }
                err += (s / 16.0 - at(&small, 100, x, y) as f64).abs();
            }
        }
        let mean = err / (100.0 * 75.0);
        assert!(mean < 0.02, "mean difference {mean}");
    }

    /// Every `rect` of `mask` drawn alone has the whole mask's values.
    fn parts_match(mask: &Mask, w: usize, h: usize, input: &[u8]) {
        let original = Original::new(Area::whole(w, h), input.to_vec());
        let whole = mask
            .render_area(
                Area::whole(w, h),
                Reads {
                    step: Some(Pixels::new(Area::whole(w, h), input)),
                    original: Some(&original),
                },
                NEVER,
            )
            .unwrap();
        for rect in [
            (0, 0, w, h),
            (0, 0, 40, 30),
            (37, 21, 50, 41),
            (w - 9, h - 5, 9, 5),
        ] {
            let area = Area::part((w, h), rect);
            // Only as much of the picture as the mask asks for.
            let near = area.grown(mask.margin((w, h)));
            let bytes: Vec<u8> = (near.y..near.y + near.h)
                .flat_map(|y| &input[(y * w + near.x) * 3..][..near.w * 3])
                .copied()
                .collect();
            let part = mask
                .render_area(
                    area,
                    Reads {
                        step: Some(Pixels::new(near, &bytes)),
                        original: Some(&original),
                    },
                    NEVER,
                )
                .unwrap();
            for y in 0..area.h {
                for x in 0..area.w {
                    let (a, b) = (
                        at(&whole, w, area.x + x, area.y + y),
                        at(&part, area.w, x, y),
                    );
                    assert!((a - b).abs() < 1e-5, "{rect:?} at {x},{y}: {a} {b}");
                }
            }
        }
    }

    /// A picture with a different color at every pixel.
    fn texture(w: usize, h: usize) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [(x * 3) as u8, (y * 5) as u8, (x * y / 7) as u8]
            })
            .collect()
    }

    #[test]
    fn a_part_drawn_alone_matches_the_whole() {
        let (w, h) = (160, 120);
        let feathered = |op: MaskOp| MaskOp {
            feather: 0.03,
            ..op
        };
        let mask = Mask {
            invert: true,
            ..masked(vec![
                feathered(MaskOp::new(
                    Shape::Brush {
                        strokes: vec![
                            Stroke {
                                erase: false,
                                size: 0.2,
                                hardness: 0.3,
                                points: vec![0.1, 0.2, 0.5, 0.6, 0.8, 0.3],
                                ..Stroke::default()
                            },
                            dab(true, 0.45, 0.5, 0.1),
                        ],
                    },
                    Mode::Add,
                )),
                rect([0.4, 0.4], [0.3, 0.2], 20.0).ops.remove(0),
                circle(Mode::Subtract, [0.5, 0.5], [0.6, 0.5]),
                feathered(MaskOp::new(
                    Shape::Brightness {
                        low: 0.2,
                        high: 0.7,
                        soft: 0.1,
                        original: false,
                    },
                    Mode::Intersect,
                )),
            ])
        };
        parts_match(&mask, w, h, &texture(w, h));
    }

    fn op(shape: Shape) -> MaskOp {
        MaskOp::new(shape, Mode::Add)
    }

    /// A mask over a picture that is both the step's and the original.
    fn over(mask: &Mask, w: usize, h: usize, rgb: &[u8]) -> Vec<f32> {
        let area = Area::whole(w, h);
        let original = Original::new(area, rgb.to_vec());
        let reads = Reads {
            step: Some(Pixels::new(area, rgb)),
            original: Some(&original),
        };
        mask.render_area(area, reads, NEVER).unwrap()
    }

    #[test]
    fn a_part_with_worked_edges_matches_the_whole() {
        let (w, h) = (320, 240);
        let photo = texture(w, h);
        let ellipse = |center, angle| {
            op(Shape::Ellipse {
                center,
                size: [0.5, 0.3],
                angle,
            })
        };
        let pin = ColorPin {
            rgb: [120, 90, 60],
            at: [0.2, 0.2],
            hue: [bands([120, 90, 60]).0, 0.1],
            light: [bands([120, 90, 60]).1, 0.2],
        };
        let mask = masked(vec![
            MaskOp {
                grow: 0.021,
                refine: 0.02,
                feather: 0.005,
                ..ellipse([0.4, 0.5], 30.0)
            },
            MaskOp {
                grow: -0.01,
                mode: Mode::Subtract,
                ..ellipse([0.6, 0.4], -10.0)
            },
            MaskOp {
                refine: 0.008,
                ..op(Shape::Color {
                    pins: vec![pin],
                    original: true,
                })
            },
        ]);
        parts_match(&mask, w, h, &photo);
    }

    #[test]
    fn an_ellipse_covers_its_area_and_turns() {
        let e = |size: [f64; 2], angle| {
            masked(vec![op(Shape::Ellipse {
                center: [0.5, 0.5],
                size,
                angle,
            })])
        };
        let m = render(&e([0.8, 0.4], 0.0), 200, 200);
        let want = std::f64::consts::PI * 80.0 * 40.0;
        assert!((sum(&m) / want - 1.0).abs() < 0.002, "{}", sum(&m));
        assert_eq!((at(&m, 200, 25, 100), at(&m, 200, 100, 25)), (1.0, 0.0));
        let m = render(&e([0.8, 0.4], 90.0), 200, 200);
        assert_eq!((at(&m, 200, 25, 100), at(&m, 200, 100, 25)), (0.0, 1.0));
    }

    #[test]
    fn growing_moves_an_edge_and_keeps_its_softness() {
        // A soft-edged circle of radius 40 px on 200, grown by 10 px.
        let ring = |grow| {
            render(
                &masked(vec![MaskOp {
                    grow,
                    ..op(Shape::Radial {
                        from: [0.5, 0.5],
                        to: [0.7, 0.5],
                        hardness: 0.6,
                    })
                }]),
                200,
                200,
            )
        };
        let (plain, grown, shrunk) = (ring(0.0), ring(0.05), ring(-0.05));
        for x in 125..145 {
            let v = at(&plain, 200, x, 100);
            // To within the disc's own rounding to whole pixels.
            assert!((at(&grown, 200, x + 10, 100) - v).abs() < 0.02, "{x}");
            assert!((at(&shrunk, 200, x - 10, 100) - v).abs() < 0.02, "{x}");
        }
        // The same distance along the diagonal: it stays round.
        let half = |m: &[f32]| (100..200).take_while(|&i| at(m, 200, i, i) > 0.5).count() as f64;
        assert!(((half(&grown) - half(&plain)) * 2f64.sqrt() - 10.0).abs() < 1.5);
    }

    #[test]
    fn refining_moves_a_rough_edge_onto_the_photos() {
        // A dark half and a light one, meeting at x = 100; the mask was
        // painted 4 pixels too wide, and refine looks 10 around.
        let (w, h) = (200, 80);
        let photo: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                if i % w < 100 {
                    [60, 40, 30]
                } else {
                    [180, 190, 210]
                }
            })
            .collect();
        let rough = |refine| {
            masked(vec![MaskOp {
                refine,
                ..op(Shape::Linear {
                    from: [0.52, 0.0],
                    to: [0.5201, 0.0],
                })
            }])
        };
        let before = over(&rough(0.0), w, h, &photo);
        assert_eq!(at(&before, w, 102, 40), 1.0);
        let m = over(&rough(0.05), w, h, &photo);
        assert!(at(&m, w, 98, 40) > 0.95, "{}", at(&m, w, 98, 40));
        assert!(at(&m, w, 101, 40) < 0.15, "{}", at(&m, w, 101, 40));
        assert!(at(&m, w, 104, 40) < 0.01, "{}", at(&m, w, 104, 40));
        // Far from the edge nothing changes.
        assert_eq!((at(&m, w, 10, 40), at(&m, w, 190, 40)), (1.0, 0.0));
    }

    #[test]
    fn a_color_part_finds_its_color_and_grays_only_grays() {
        // Red, dark red, green, mid gray, near-white.
        let photo = [
            [200u8, 40, 30],
            [120, 22, 16],
            [40, 160, 60],
            [128, 128, 128],
            [240, 240, 240],
        ]
        .concat();
        let find = |rgb: [u8; 3], light: f64| {
            let (hue, l) = bands(rgb);
            let pin = ColorPin {
                rgb,
                at: [0.0, 0.0],
                hue: [hue, 0.05],
                light: [l, light],
            };
            over(
                &masked(vec![op(Shape::Color {
                    pins: vec![pin],
                    original: false,
                })]),
                5,
                1,
                &photo,
            )
        };
        assert_eq!(find([200, 40, 30], 0.05), vec![1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(find([200, 40, 30], 0.3), vec![1.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(find([128, 128, 128], 0.1), vec![0.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(find([128, 128, 128], 0.5), vec![0.0, 0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn flow_builds_up_by_stroke_and_pressure_follows_the_pen() {
        let line = |flow, pressure: Vec<f64>, press| Stroke {
            size: 0.2,
            hardness: 1.0,
            points: vec![0.1, 0.5, 0.9, 0.5],
            flow,
            pressure,
            press,
            ..Stroke::default()
        };
        let draw = |strokes| render(&masked(vec![op(Shape::Brush { strokes })]), 100, 50);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.02, "{a} {b}");
        let one = line(0.5, vec![], Press::Flow);
        near(at(&draw(vec![one.clone()]), 100, 50, 25), 0.5);
        near(at(&draw(vec![one.clone(), one]), 100, 50, 25), 0.75);
        // Pressing harder along the way: stronger, then wider.
        let m = draw(vec![line(1.0, vec![0.0, 1.0], Press::Flow)]);
        near(at(&m, 100, 30, 25), 0.25);
        near(at(&m, 100, 70, 25), 0.75);
        near(at(&m, 100, 30, 33), at(&m, 100, 30, 25));
        let m = draw(vec![line(1.0, vec![0.0, 1.0], Press::Size)]);
        assert_eq!((at(&m, 100, 50, 25), at(&m, 100, 85, 33)), (1.0, 1.0));
        assert_eq!(at(&m, 100, 20, 33), 0.0);
    }

    #[test]
    fn a_kept_mask_follows_the_original_it_reads() {
        let mask = masked(vec![op(Shape::Brightness {
            low: 0.5,
            high: 1.0,
            soft: 0.0,
            original: true,
        })]);
        let area = Area::whole(3, 1);
        let mut seen = Vec::new();
        for v in [30, 230, 30] {
            let original = Original::new(area, grey(3, 1, v));
            let reads = Reads {
                step: None,
                original: Some(&original),
            };
            seen.push(mask.render_area_kept(area, reads, NEVER).unwrap()[0]);
        }
        assert_eq!(seen, vec![0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_mask_without_the_pixels_it_reads_is_an_error() {
        let mask = masked(vec![MaskOp::new(
            Shape::Brightness {
                low: 0.0,
                high: 1.0,
                soft: 0.0,
                original: false,
            },
            Mode::Add,
        )]);
        assert!(
            mask.render_area(Area::whole(4, 4), Reads::default(), NEVER)
                .is_err()
        );
    }

    #[test]
    fn composite_blends_by_coverage_and_opacity() {
        let before = vec![0, 0, 0, 100, 100, 100];
        let mut after = vec![200, 200, 200, 200, 200, 200];
        composite(&before, &mut after, Some(&[1.0, 0.5]), 1.0);
        assert_eq!(after, vec![200, 200, 200, 150, 150, 150]);
        let mut after = vec![200, 200, 200, 200, 200, 200];
        composite(&before, &mut after, None, 0.25);
        assert_eq!(after, vec![50, 50, 50, 125, 125, 125]);
    }

    #[test]
    fn validation_catches_bad_values() {
        let bad = |op: MaskOp| masked(vec![op]).validate().is_err();
        assert!(bad(dot(Mode::Add, 0.5, 0.5, 0.0)));
        assert!(bad(MaskOp::new(
            Shape::Brush {
                strokes: vec![Stroke {
                    erase: false,
                    size: 0.1,
                    hardness: 0.5,
                    points: vec![0.5],
                    ..Stroke::default()
                }],
            },
            Mode::Add,
        )));
        assert!(bad(MaskOp::new(
            Shape::Brightness {
                low: 0.8,
                high: 0.2,
                soft: 0.0,
                original: false,
            },
            Mode::Add,
        )));
        assert!(bad(dot(Mode::Add, f64::NAN, 0.5, 0.1)));
        assert!(bad(MaskOp {
            feather: 0.9,
            ..dot(Mode::Add, 0.5, 0.5, 0.1)
        }));
        assert!(bad(MaskOp {
            opacity: 1.5,
            ..dot(Mode::Add, 0.5, 0.5, 0.1)
        }));
        assert!(!bad(dot(Mode::Add, 0.5, 0.5, 0.1)));
        let shape = |shape| MaskOp::new(shape, Mode::Add);
        let rect = |size: [f64; 2], angle| {
            shape(Shape::Rect {
                center: [0.5, 0.5],
                size,
                angle,
            })
        };
        assert!(bad(rect([-0.1, 0.2], 0.0)));
        assert!(bad(rect([0.1, 0.2], f64::INFINITY)));
        assert!(bad(rect([0.1, 0.2], 400.0)));
        assert!(!bad(rect([0.1, 0.2], -45.0)));
        let path = |points: Vec<Vec<f64>>| {
            shape(Shape::Path {
                points,
                looped: false,
            })
        };
        assert!(bad(path(vec![vec![0.1, 0.1, 0.2]])));
        assert!(bad(path(vec![vec![0.1, f64::NAN]])));
        assert!(!bad(path(vec![vec![0.1, 0.1], vec![0.5, 0.5, 0.6, 0.5]])));
    }

    #[test]
    fn a_mask_wide_feather_is_refused() {
        // Feather moved onto each component; an old recipe must not
        // quietly lose it.
        let err = toml::from_str::<Mask>("feather = 0.01\n").unwrap_err();
        assert!(err.to_string().contains("feather"), "{err}");
    }
}
