//! The paper a finished picture lies on: a border round it, and shapes and
//! words over or under it (setlist version 18). The apps call it Canvas;
//! here that is the picture the jams run on.
//!
//! ```toml
//! [paper]
//! border = [0.1, 0.1, 0.1, 0.25]   # left, top, right, bottom
//! color = "#f2ead6"
//! dpi = 300.0
//!
//! [[paper.item]]                   # the bottom one first
//! kind = "shape"
//! shape = "rect"                   # as a mask's part is written
//! center = [0.5, 0.5]
//! size = [1.06, 0.74]
//! line = 0.004                     # its border, share of the longer side
//! line_color = "#161616"
//!
//! [[paper.item]]
//! kind = "photo"                   # at the bottom when it is not listed
//!
//! [[paper.item]]
//! kind = "text"
//! words = "Lake Koocanusa"
//! ...                              # see `text`
//! ```
//!
//! **It comes last,** after the jams, `scale_back` and a crop of the result,
//! so no jam touches it, and its words are drawn at the file's own size.
//!
//! **Everything is measured by the finished picture:** places are shares of
//! its width and height, lengths shares of its longer side, and what lies on
//! the border is below 0 or above 1. So a wider border moves nothing, and a
//! preview looks as the full size does. The picture's own pixels are never
//! resampled or moved: the paper is only added round them.
//!
//! **Unless a print size is locked** (`inches`, the paper's longer side):
//! then the file has exactly that many inches at `dpi`, so 6 inches at 300
//! is 1800 pixels. The picture is shrunk to fit and the paper drawn at the
//! new size, so its words and lines stay sharp. It is never enlarged: a
//! picture with too few pixels keeps them, and its dpi is lower
//! ([`Paper::dpi_of`]).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::dsp;
use crate::error::{Error, Result};
use crate::fill::Pt;
use crate::mask::{self, Area, Frame, Mask, MaskOp, Mode, Shape};
use crate::raster::{Raster, Sample};
use crate::text::{Lettering, Rgb, paint};

/// The widest a border may be, as a share of the picture's longer side.
pub const MAX_BORDER: f64 = 3.0;
/// The most shapes and texts on one paper.
pub const MAX_ITEMS: usize = 200;
/// The dots per inch a paper has until it is told.
pub const DPI: f64 = 300.0;

fn default_dpi() -> f64 {
    DPI
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(b: &bool) -> bool {
    !b
}

/// See the module documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paper {
    /// Left, top, right, bottom, as shares of the picture's longer side.
    pub border: [f64; 4],
    pub color: Rgb,
    /// Dots per inch, written into the file. It changes no pixel.
    #[serde(default = "default_dpi")]
    pub dpi: f64,
    /// Locked to a print this many inches along its longer side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inches: Option<f64>,
    /// From the bottom up.
    #[serde(rename = "item", default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    /// The picture itself.
    Photo,
    Shape(Drawn),
    Text(Words),
}

/// A shape: filled with a color or a gradient, with a border, or both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    /// A rectangle, an ellipse, a path or brush strokes.
    #[serde(flatten)]
    pub shape: Shape,
    /// None for a shape that is only a border.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Rgb>,
    /// The far end of a gradient from `fill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_to: Option<Rgb>,
    /// Which way the gradient runs: 0 is down, 90 to the left.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f64,
    /// The border's width, a share of the longer side, half of it on each
    /// side of the outline. Brush strokes have none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub line: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_color: Option<Rgb>,
    /// Kept, but not drawn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Words {
    #[serde(flatten)]
    pub text: Lettering,
    /// Kept, but not drawn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
}

/// A part of the picture, to lay on the paper: its pixels, and where its
/// corner is in the whole.
pub struct Photo<'a, S> {
    pub pixels: &'a Raster<S>,
    pub at: (usize, usize),
}

/// The photo's place on the paper, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Laid {
    pub photo: (usize, usize),
    /// Left, top, right, bottom.
    pub border: [usize; 4],
}

impl Laid {
    /// The whole paper's size.
    pub fn size(&self) -> (usize, usize) {
        let ([l, t, r, b], (w, h)) = (self.border, self.photo);
        (l + w + r, t + h + b)
    }
}

impl Paper {
    pub fn validate(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Recipe(format!("paper: {msg}")));
        if !self
            .border
            .iter()
            .all(|b| b.is_finite() && (0.0..=MAX_BORDER).contains(b))
        {
            return bad(format!("borders must be 0..{MAX_BORDER}"));
        }
        if !(self.dpi.is_finite() && (1.0..=10_000.0).contains(&self.dpi)) {
            return bad(format!("dpi {} must be 1..10000", self.dpi));
        }
        if let Some(i) = self.inches
            && !(i.is_finite() && (0.1..=1000.0).contains(&i))
        {
            return bad(format!("inches {i} must be 0.1..1000"));
        }
        if self.items.len() > MAX_ITEMS {
            return bad(format!("more than {MAX_ITEMS} items"));
        }
        if self.items.iter().filter(|i| **i == Item::Photo).count() > 1 {
            return bad("the photo is on it once".into());
        }
        for item in &self.items {
            match item {
                Item::Photo => {}
                Item::Text(w) => w.text.text.validate()?,
                Item::Shape(d) => {
                    if !matches!(
                        d.shape,
                        Shape::Rect { .. }
                            | Shape::Ellipse { .. }
                            | Shape::Path { .. }
                            | Shape::Brush { .. }
                    ) {
                        return bad(
                            "a shape is a rectangle, an ellipse, a path or brush strokes".into(),
                        );
                    }
                    d.mask().validate()?;
                    if !(d.line.is_finite() && (0.0..=1.0).contains(&d.line)) {
                        return bad(format!("line {} must be 0..1", d.line));
                    }
                    if !(d.turn.is_finite() && d.turn.abs() <= 360.0) {
                        return bad(format!("turn {} must be -360..360", d.turn));
                    }
                }
            }
        }
        Ok(())
    }

    /// Where everything is for a `w` x `h` picture kept at its size.
    pub fn laid(&self, w: usize, h: usize) -> Laid {
        self.laid_with((w, h), 1.0)
    }

    /// Where everything is in the file: shrunk to a locked print size, if
    /// that has fewer pixels.
    pub fn printed(&self, w: usize, h: usize) -> Laid {
        let whole = self.laid(w, h);
        let Some(inches) = self.inches else {
            return whole;
        };
        let want = (inches * self.dpi + 0.5).floor();
        let (pw, ph) = whole.size();
        if want >= pw.max(ph) as f64 {
            return whole;
        }
        // The paper's own size is what was asked for, so it is worked out
        // first, from its size before any rounding, and the photo takes what
        // the borders leave: rounding each part on its own could make 1801
        // of 1800.
        let long = w.max(h) as f64;
        let [l, t, r, b] = self.border;
        let (full_w, full_h) = (w as f64 + (l + r) * long, h as f64 + (t + b) * long);
        let scale = want / full_w.max(full_h);
        let laid = self.laid_with((w, h), scale);
        let side = |full: f64, a: usize, b: usize| {
            ((full * scale + 0.5) as usize).saturating_sub(a + b).max(1)
        };
        let [l, t, r, b] = laid.border;
        Laid {
            photo: (side(full_w, l, r).min(w), side(full_h, t, b).min(h)),
            ..laid
        }
    }

    fn laid_with(&self, (w, h): (usize, usize), scale: f64) -> Laid {
        let long = w.max(h) as f64 * scale;
        Laid {
            photo: (w, h),
            border: self.border.map(|b| (b * long + 0.5) as usize),
        }
    }

    /// The file's size for a `w` x `h` picture.
    pub fn size(&self, w: usize, h: usize) -> (usize, usize) {
        self.printed(w, h).size()
    }

    /// The dots per inch the file has: `dpi`, or fewer when a locked print
    /// size asks for more pixels than there are.
    pub fn dpi_of(&self, w: usize, h: usize) -> f64 {
        let (w, h) = self.size(w, h);
        match self.inches {
            Some(i) => self.dpi.min(w.max(h) as f64 / i),
            None => self.dpi,
        }
    }

    /// The whole paper as the file has it, with `photo` on it.
    pub fn draw<S: Sample>(&self, photo: &Raster<S>) -> Raster<S> {
        let laid = self.printed(photo.width, photo.height);
        let small;
        let pixels = if laid.photo == (photo.width, photo.height) {
            photo
        } else {
            small = photo.shrink(laid.photo.0, laid.photo.1);
            &small
        };
        let (w, h) = laid.size();
        let photo = Photo { pixels, at: (0, 0) };
        self.draw_part(&laid, (0, 0, w, h), Some(photo))
    }

    /// The part `(x, y, w, h)` of the paper, in its pixels, laid out as
    /// `laid`: the same pixels the whole has there. `photo` needs only what
    /// of the picture the part shows; without it the paper is drawn as if
    /// the photo were lifted off, to see what is under it.
    pub fn draw_part<S: Sample>(
        &self,
        laid: &Laid,
        part: (usize, usize, usize, usize),
        photo: Option<Photo<'_, S>>,
    ) -> Raster<S> {
        let ([left, top, _, _], size) = (laid.border, laid.photo);
        let full = laid.size();
        let area = Area::part(full, part);
        // From shares of the picture to shares of the paper: a crop's move,
        // the other way.
        let (pw, ph) = (size.0.max(1) as f64, size.1.max(1) as f64);
        let frame = Frame {
            x: -(left as f64) / pw,
            y: -(top as f64) / ph,
            sx: pw / full.0.max(1) as f64,
            sy: ph / full.1.max(1) as f64,
            sl: pw.max(ph) / full.0.max(full.1).max(1) as f64,
        };
        let back = self.color.0.map(S::from_8);
        let mut out = Raster {
            width: area.w,
            height: area.h,
            bytes: back.repeat(area.len()),
        };
        let listed = self.items.contains(&Item::Photo);
        if !listed {
            lay(&mut out, &area, (left, top), photo.as_ref());
        }
        for item in &self.items {
            match item {
                Item::Photo => lay(&mut out, &area, (left, top), photo.as_ref()),
                Item::Shape(d) if !d.off => d.draw(&mut out.bytes, &area, &frame),
                Item::Text(w) if !w.off => {
                    let t = Lettering {
                        text: w.text.text.reframed(&frame),
                        ..w.text.clone()
                    };
                    t.draw(&mut out.bytes, &area);
                }
                Item::Shape(_) | Item::Text(_) => {}
            }
        }
        out
    }
}

/// Copy the picture onto `out`, the part `area` of the paper, where the
/// picture's corner is at `corner`.
fn lay<S: Sample>(
    out: &mut Raster<S>,
    area: &Area,
    corner: (usize, usize),
    photo: Option<&Photo<'_, S>>,
) {
    let Some(p) = photo else { return };
    let (x, y) = (corner.0 + p.at.0, corner.1 + p.at.1);
    let (x0, x1) = (x.max(area.x), (x + p.pixels.width).min(area.x + area.w));
    let (y0, y1) = (y.max(area.y), (y + p.pixels.height).min(area.y + area.h));
    if x0 >= x1 {
        return;
    }
    for row in y0..y1 {
        let to = ((row - area.y) * area.w + x0 - area.x) * 3;
        let from = ((row - y) * p.pixels.width + x0 - x) * 3;
        let n = (x1 - x0) * 3;
        out.bytes[to..to + n].copy_from_slice(&p.pixels.bytes[from..from + n]);
    }
}

impl Drawn {
    fn mask(&self) -> Mask {
        Mask {
            ops: vec![MaskOp::new(self.shape.clone(), Mode::Add)],
            ..Mask::default()
        }
    }

    fn draw<S: Sample>(&self, pixels: &mut [S], area: &Area, frame: &Frame) {
        // The shape on the paper.
        let op = self.mask().reframed(frame).ops.remove(0);
        let long = area.full.0.max(area.full.1) as f64;
        if let Some(color) = self.fill {
            let cover = mask::drawn(&op.shape, area);
            let from = color.units();
            match self.fill_to {
                None => paint(pixels, &cover, |_| from),
                Some(to) => {
                    let along = Along::new(mask::bounds(&op.shape, area.full), self.turn);
                    let to = to.units();
                    paint(pixels, &cover, |i| {
                        let t = along.at(area.x + i % area.w, area.y + i / area.w);
                        [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t)
                    });
                }
            }
        }
        if let Some(color) = self.line_color
            && self.line > 0.0
        {
            let width = self.line * frame.sl * long;
            let color = color.units();
            paint(pixels, &edge(&op.shape, area, width), |_| color);
        }
    }
}

/// Where along a gradient a pixel is, 0..1.
struct Along {
    from: Pt,
    /// One step of the way for each pixel across and down.
    step: Pt,
}

impl Along {
    /// Across the box `(x0, y0, x1, y1)`, `turn` degrees from straight down.
    fn new((x0, y0, x1, y1): (f64, f64, f64, f64), turn: f64) -> Along {
        let t = turn / 360.0;
        let (dx, dy) = (-dsp::sin_turns(t), dsp::cos_turns(t));
        // How far the box reaches that way, so its corners get the ends.
        let reach = ((x1 - x0) * dx.abs() + (y1 - y0) * dy.abs()).max(1e-9);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        Along {
            from: (cx - dx * reach / 2.0, cy - dy * reach / 2.0),
            step: (dx / reach, dy / reach),
        }
    }

    fn at(&self, x: usize, y: usize) -> f64 {
        let (x, y) = (x as f64 + 0.5 - self.from.0, y as f64 + 0.5 - self.from.1);
        (x * self.step.0 + y * self.step.1).clamp(0.0, 1.0)
    }
}

/// How much of each pixel a shape's border covers, `width` pixels wide.
fn edge(shape: &Shape, area: &Area, width: f64) -> Vec<f32> {
    if let Shape::Rect {
        center,
        size,
        angle,
    } = shape
    {
        // Square corners: a rectangle less a smaller one.
        let long = area.full.0.max(area.full.1) as f64;
        let sized = |by: f64| Shape::Rect {
            center: *center,
            size: size.map(|s| (s + by / long).max(0.0)),
            angle: *angle,
        };
        let mut cover = mask::drawn(&sized(width), area);
        if size.iter().all(|s| s * long > width) {
            let inner = mask::drawn(&sized(-width), area);
            cover.iter_mut().zip(inner).for_each(|(c, i)| *c -= i);
        }
        return cover;
    }
    match mask::outline(shape, area.full) {
        Some(points) => stroke(&points, area, width / 2.0),
        None => vec![0.0; area.len()],
    }
}

/// The coverage of a line along a closed outline, `half` its width each way,
/// with round corners. Each pixel takes its distance to the nearest side:
/// filling a shape for every side instead would count the pixels where two
/// meet twice, and roughen the edge of every curve.
fn stroke(points: &[Pt], area: &Area, half: f64) -> Vec<f32> {
    if points.len() < 2 {
        return vec![0.0; area.len()];
    }
    let reach = half + 1.0;
    let mut near = vec![f64::INFINITY; area.len()];
    near.par_chunks_mut(area.w.max(1))
        .enumerate()
        .for_each(|(row, near)| {
            let py = (area.y + row) as f64 + 0.5;
            for (i, a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];
                if py < a.1.min(b.1) - reach || py > a.1.max(b.1) + reach {
                    continue;
                }
                let first = a.0.min(b.0) - reach - area.x as f64;
                let last = a.0.max(b.0) + reach - area.x as f64;
                let (first, last) = (first.max(0.0) as usize, last.max(0.0) as usize);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len2 = dx * dx + dy * dy;
                for (x, near) in near.iter_mut().enumerate().take(last).skip(first) {
                    let (ex, ey) = ((area.x + x) as f64 + 0.5 - a.0, py - a.1);
                    let t = if len2 > 0.0 {
                        ((ex * dx + ey * dy) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (ox, oy) = (ex - t * dx, ey - t * dy);
                    *near = near.min(ox * ox + oy * oy);
                }
            }
        });
    near.into_par_iter()
        .map(|d2| {
            // How much of the pixel, a unit wide, lies within the line.
            let d = d2.sqrt();
            let cover = (d + 0.5).min(half) - (d - 0.5).max(-half);
            cover.clamp(0.0, 1.0) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREAM: [u8; 3] = [0xf2, 0xea, 0xd6];

    fn paper(items: &str) -> Paper {
        let head = "border = [0.1, 0.1, 0.1, 0.25]\ncolor = \"#f2ead6\"\n";
        let p: Paper = toml::from_str(&format!("{head}{items}")).unwrap();
        p.validate().unwrap();
        p
    }

    fn photo(w: usize, h: usize) -> Raster<u8> {
        Raster::new(w, h, (0..w * h * 3).map(|i| (i % 200) as u8).collect())
    }

    fn at(r: &Raster<u8>, x: usize, y: usize) -> [u8; 3] {
        let i = (y * r.width + x) * 3;
        [r.bytes[i], r.bytes[i + 1], r.bytes[i + 2]]
    }

    /// Under the photo, over it and on the border: everything at once.
    const BUSY: &str = "[[item]]\nkind = \"shape\"\nshape = \"rect\"\ncenter = [0.5, 0.5]\n\
        size = [1.06, 0.72]\nline = 0.01\nline_color = \"#161616\"\n\
        [[item]]\nkind = \"photo\"\n\
        [[item]]\nkind = \"shape\"\nshape = \"ellipse\"\ncenter = [0.0, 0.5]\nsize = [0.3, 0.2]\n\
        angle = 20.0\nfill = \"#d79921\"\nfill_to = \"#b23a2e\"\nturn = 30.0\nline = 0.02\n\
        line_color = \"#3f6f8f\"\n\
        [[item]]\nkind = \"shape\"\nshape = \"path\"\npoints = [[0.6, 0.6], [1.05, 0.7, 1.05, 0.9], \
        [0.7, 1.1]]\nfill = \"#4f6b4a\"\nline = 0.006\nline_color = \"#ffffff\"\n\
        [[item]]\nkind = \"text\"\nwords = \"Lake\"\nfont = \"anton\"\nsize = 0.12\n\
        at = [0.1, 1.05]\nwidth = 0.8\ncolor = \"#161616\"\n";

    #[test]
    fn the_photo_lies_on_it_untouched() {
        let (p, pic) = (paper(""), photo(200, 100));
        assert_eq!(p.size(200, 100), (240, 170));
        let out = p.draw(&pic);
        assert_eq!((out.width, out.height), (240, 170));
        assert_eq!(out.crop(20, 20, 200, 100), pic);
        for (x, y) in [(0, 0), (239, 169), (19, 60), (100, 19), (100, 120)] {
            assert_eq!(at(&out, x, y), CREAM, "{x},{y}");
        }
        // The same at 16 bits.
        assert_eq!(p.draw(&pic.to_16()).to_8(), out);
    }

    #[test]
    fn items_lie_over_and_under_the_photo() {
        let square = |place: &str| {
            let s = "[[item]]\nkind = \"shape\"\nshape = \"rect\"\ncenter = [0.0, 0.5]\n\
                     size = [0.1, 0.1]\nfill = \"#ff0000\"\n";
            let photo = "[[item]]\nkind = \"photo\"\n";
            match place {
                "under" => paper(&format!("{s}{photo}")),
                "over" => paper(&format!("{photo}{s}")),
                // Not listed, the photo is at the bottom.
                _ => paper(s),
            }
            .draw(&self::photo(200, 100))
        };
        let red = [255, 0, 0];
        // Half on the border, half on the photo.
        for place in ["under", "over", "alone"] {
            assert_eq!(at(&square(place), 15, 70), red, "{place}");
            assert_eq!(
                at(&square(place), 25, 70) == red,
                place != "under",
                "{place}"
            );
        }
        // Lifted off, the photo shows what is under it.
        let p = paper(BUSY);
        let bare: Raster<u8> = p.draw_part(&p.laid(200, 100), (0, 0, 240, 170), None);
        assert_eq!(at(&bare, 120, 40), CREAM);
    }

    #[test]
    fn a_part_is_the_same_as_the_whole() {
        let (p, pic) = (paper(BUSY), photo(400, 260));
        let whole = p.draw(&pic);
        for (x, y, w, h) in [(0, 0, 90, 70), (30, 100, 200, 160), (300, 250, 180, 100)] {
            // Given only what the part shows of the photo, and a little more.
            let (fx, fy) = (x.max(45) - 45, y.max(45) - 45);
            let (fw, fh) = ((400 - fx).min(w + 10), (260 - fy).min(h + 10));
            let some = pic.crop(fx, fy, fw, fh);
            let given = Photo {
                pixels: &some,
                at: (fx, fy),
            };
            let part = p.draw_part(&p.laid(400, 260), (x, y, w, h), Some(given));
            let off = part.bytes.iter().zip(whole.crop(x, y, w, h).bytes);
            let worst = off.map(|(a, b)| a.abs_diff(b)).max().unwrap();
            assert!(worst <= 1, "{x},{y}: {worst}");
        }
    }

    #[test]
    fn a_preview_looks_as_the_full_size_does() {
        let p = paper(BUSY);
        let flat = |w, h| Raster::new(w, h, vec![120u8; w * h * 3]);
        let (big, small) = (p.draw(&flat(1200, 800)), p.draw(&flat(300, 200)));
        let big = big.downscale(small.width, small.height);
        let sum: u64 = big
            .bytes
            .iter()
            .zip(&small.bytes)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        let mean = sum as f64 / small.bytes.len() as f64;
        assert!(mean < 0.8, "{mean}");
    }

    #[test]
    fn a_border_line_is_as_wide_as_it_says() {
        // The area of a line is its length times its width.
        let area = Area::whole(200, 200);
        let ink =
            |shape: &Shape, w: f64| edge(shape, &area, w).iter().map(|&c| c as f64).sum::<f64>();
        let rect = Shape::Rect {
            center: [0.5, 0.5],
            size: [0.5, 0.3],
            angle: 0.0,
        };
        for w in [0.5, 1.0, 3.0, 8.0] {
            let want = 2.0 * (100.0 + 60.0) * w;
            assert!((ink(&rect, w) - want).abs() < 0.5, "{w}: {}", ink(&rect, w));
        }
        let circle = Shape::Ellipse {
            center: [0.5, 0.5],
            size: [0.6, 0.6],
            angle: 0.0,
        };
        for w in [0.5, 1.0, 3.0, 8.0] {
            let want = std::f64::consts::PI * 120.0 * w;
            let got = ink(&circle, w);
            assert!((got - want).abs() < want * 0.02, "{w}: {got} for {want}");
        }
        // Thicker than the shape: solid, not turned inside out.
        assert!(
            edge(&rect, &area, 90.0)
                .iter()
                .all(|c| (0.0..=1.0).contains(c))
        );
    }

    #[test]
    fn a_gradient_runs_from_end_to_end() {
        let ends = |turn: f64| {
            let p = paper(&format!(
                "[[item]]\nkind = \"shape\"\nshape = \"rect\"\ncenter = [0.5, 0.5]\n\
                 size = [1.0, 0.5]\nfill = \"#000000\"\nfill_to = \"#ffffff\"\nturn = {turn:?}\n"
            ));
            let out = p.draw(&photo(200, 100));
            [(120, 21), (120, 118), (21, 70), (218, 70)].map(|(x, y)| at(&out, x, y)[0])
        };
        let [top, bottom, left, right] = ends(0.0);
        assert!(top < 5 && bottom > 250 && left == right);
        let [top, bottom, left, right] = ends(90.0);
        assert!(right < 5 && left > 250 && top == bottom);
    }

    #[test]
    fn what_is_switched_off_is_not_drawn() {
        let off = BUSY.replace("[[item]]\nkind = \"photo\"\n", "");
        let off = off.replace("line = ", "off = true\nline = ");
        let off = off.replace("words = ", "off = true\nwords = ");
        let pic = photo(200, 100);
        assert_eq!(paper(&off).draw(&pic), paper("").draw(&pic));
    }

    #[test]
    fn a_locked_print_size_is_exact_and_never_enlarges() {
        // A 4 x 6 with a border, from pictures of many sizes.
        let sizes = (2900..3100).map(|w| (w, 2001));
        for (w, h) in sizes.chain([(6001, 4003), (1700, 1131)]) {
            let mut p = paper("");
            // What makes the paper 3 to 2 round this picture.
            let (long, b) = (w as f64, 0.05 * w as f64);
            let side = ((h as f64 + 2.0 * b) * 1.5 - w as f64) / 2.0;
            p.border = [side / long, b / long, side / long, b / long];
            (p.inches, p.dpi) = (Some(6.0), 300.0);
            assert_eq!(p.size(w, h), (1800, 1200), "{w}x{h}");
            assert_eq!(p.dpi_of(w, h), 300.0);
            // Unlocked, every pixel is kept.
            p.inches = None;
            assert!(p.size(w, h).0 > w);
        }
        // Too few pixels: left as they are, at fewer dots per inch.
        let mut p = paper("");
        (p.inches, p.dpi) = (Some(6.0), 300.0);
        assert_eq!(p.size(200, 100), (240, 170));
        assert_eq!(p.dpi_of(200, 100), 40.0);
        // Drawn, it is the size it said, the photo whole inside it.
        (p.inches, p.dpi) = (Some(1.0), 120.0);
        let out = p.draw(&Raster::new(400, 200, vec![9; 400 * 200 * 3]));
        assert_eq!((out.width, out.height), (120, 85));
        assert_eq!((at(&out, 9, 9), at(&out, 10, 10)), (CREAM, [9, 9, 9]));
    }

    #[test]
    fn bad_papers_are_refused() {
        let good = "border = [0.1, 0.1, 0.1, 0.1]\ncolor = \"#ffffff\"\n";
        let item = "[[item]]\nkind = \"shape\"\n";
        let refused = |text: String| match toml::from_str::<Paper>(&text) {
            Ok(p) => p.validate().unwrap_err().to_string(),
            Err(e) => e.to_string(),
        };
        assert!(refused(good.replacen("0.1", "-0.1", 1)).contains("borders"));
        assert!(refused(good.replacen("0.1", "9.0", 1)).contains("borders"));
        assert!(refused(format!("{good}dpi = 0.0")).contains("dpi"));
        assert!(refused(format!("{good}inches = 0.0")).contains("inches"));
        assert!(refused(format!("{good}glue = 1")).contains("glue"));
        let twice = "[[item]]\nkind = \"photo\"\n".repeat(2);
        assert!(refused(format!("{good}{twice}")).contains("once"));
        let part = "shape = \"brightness\"\nlow = 0.1\nhigh = 0.2\n";
        assert!(refused(format!("{good}{item}{part}")).contains("a shape is"));
        let far = "shape = \"rect\"\ncenter = [40.0, 0.5]\nsize = [0.1, 0.1]\n";
        assert!(refused(format!("{good}{item}{far}")).contains("near"));
    }
}
