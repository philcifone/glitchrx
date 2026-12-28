//! A drawn shape: a rectangle, an ellipse, a path or brush strokes, filled
//! with a color or a gradient, with a border, or both (setlist version 18).
//!
//! In two places: on the paper round the finished picture ([`crate::paper`]),
//! and as the `shape` jam, on the picture itself, where the jams after it
//! work on it as on the rest:
//!
//! ```toml
//! [[jam]]
//! effect = "shape"
//!
//! [jam.shape]
//! shape = "rect"                   # as a mask's part is written
//! center = [0.5, 0.5]
//! size = [0.6, 0.2]
//! fill = "#d79921"
//! ```

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::dsp;
use crate::effects::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::fill::Pt;
use crate::mask::{self, Area, Frame, Mask, MaskOp, Mode, Shape};
use crate::params::Params;
use crate::raster::Sample;
use crate::rng::Rng;
use crate::text::{Rgb, paint};

/// The `shape` jam's id.
pub const ID: &str = "shape";

pub static INFO: EffectInfo = EffectInfo {
    id: ID,
    group: Group::Pixel,
    version: 1,
    upgrades: &[],
    audacity: "none (drawn by hand)",
    summary: "Put a rectangle, an ellipse or a drawn shape on the picture.",
    details: "The shape, its place, its fill and its border are the jam's `[jam.shape]` table \
              rather than settings. It is filled with a color or a gradient, or is only a \
              border. The jams after it work on it as on the rest of the picture. Added on the \
              command line, the jam has none and changes nothing. Placement (`region`, `hits`, \
              `len`) does not apply. Opacity and a mask do. To have a jam work inside a shape \
              instead, give its mask that shape.",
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
    example: "glitchrx --setlist shapes.toml photo.jpg",
    build: |_: &Params| Ok(Box::new(Nothing)),
};

/// Its place in the registry; [`crate::recipe::Prepared`] draws the shape.
struct Nothing;

impl Effect for Nothing {
    fn run(&self, _: &mut Window<'_>, _: &mut Rng) -> Result<()> {
        Ok(())
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(b: &bool) -> bool {
    !b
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
    /// Kept, but not drawn (on the paper; a jam is switched off itself).
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
}

impl Drawn {
    /// Whether it can be drawn as written.
    pub fn validate(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Recipe(format!("shape: {msg}")));
        if !matches!(
            self.shape,
            Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Path { .. } | Shape::Brush { .. }
        ) {
            return bad("it is a rectangle, an ellipse, a path or brush strokes".into());
        }
        self.mask().validate()?;
        if !(self.line.is_finite() && (0.0..=1.0).contains(&self.line)) {
            return bad(format!("line {} must be 0..1", self.line));
        }
        if !(self.turn.is_finite() && self.turn.abs() <= 360.0) {
            return bad(format!("turn {} must be -360..360", self.turn));
        }
        Ok(())
    }

    /// Moved onto a canvas cut from the picture, or onto the paper round it
    /// (see [`Frame`]). Only for drawing, as a mask's is.
    pub fn reframed(&self, frame: &Frame) -> Drawn {
        Drawn {
            shape: self.mask().reframed(frame).ops.remove(0).shape,
            line: self.line * frame.sl,
            ..self.clone()
        }
    }

    fn mask(&self) -> Mask {
        Mask {
            ops: vec![MaskOp::new(self.shape.clone(), Mode::Add)],
            ..Mask::default()
        }
    }

    /// Draw it on the part `area` of a picture, RGB at either depth.
    pub fn draw<S: Sample>(&self, pixels: &mut [S], area: &Area) {
        let long = area.full.0.max(area.full.1) as f64;
        if let Some(color) = self.fill {
            let cover = mask::drawn(&self.shape, area);
            let from = color.units();
            match self.fill_to {
                None => paint(pixels, &cover, |_| from),
                Some(to) => {
                    let along = Along::new(mask::bounds(&self.shape, area.full), self.turn);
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
            let width = self.line * long;
            let color = color.units();
            paint(pixels, &edge(&self.shape, area, width), |_| color);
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
}
