//! Straighten and perspective: turning the picture by degrees, and tilting
//! it as if the camera had pointed differently.
//!
//! The warp is photoRx's (`rx-develop`'s `geometry`), taken as a crate at a
//! tag as the Lighting jam is, so a photo leveled in one app is the same
//! picture in the other. The tilts apply first, then the turn, so the
//! horizon is leveled on the corrected picture. The size stays: the picture
//! is enlarged just enough to leave no empty corners, so a crop, a mask or
//! a jam's reach fits a tilted photo as it fits a level one.
//!
//! When it applies is the recipe's business (`recipe::Frame`): to the photo
//! before the jams, or to the finished picture.

use rx_develop::geometry::{Mat, Warp, invert, mul};
use rx_develop::upright;

use crate::raster::{Raster, Sample, Samples};
use crate::recipe::Tilt;

/// A part of a picture in whole pixels: x, y, width, height.
type Rect = (usize, usize, usize, usize);

impl Tilt {
    /// The two warps, in the order they run.
    fn warps(&self) -> [Warp; 2] {
        [
            Warp {
                angle: 0.0,
                vertical: self.vertical / 100.0,
                horizontal: self.horizontal / 100.0,
            },
            Warp {
                angle: self.angle,
                vertical: 0.0,
                horizontal: 0.0,
            },
        ]
    }

    /// The picture tilted, the same size.
    pub fn apply<S: Sample>(&self, r: &Raster<S>) -> Raster<S> {
        self.part(r, (0, 0, r.width, r.height))
    }

    /// The part `out` of the picture tilted: the same pixels as tilting all
    /// of it and cutting `out` from that, but only they are worked out.
    pub fn part<S: Sample>(&self, r: &Raster<S>, out: Rect) -> Raster<S> {
        let full = (r.width, r.height);
        let [tilts, turn] = self.warps();
        // The turn reads from this part of the picture between the two.
        let mid = turn.source_rect(out, full);
        let once = warp_part(&tilts, &r.bytes, (0, 0, full.0, full.1), mid, full);
        Raster {
            width: out.2,
            height: out.3,
            bytes: warp_part(&turn, &once, mid, out, full),
        }
    }

    /// The matrix from a pixel of a `w` x `h` picture to where it lies when
    /// tilted (none if the tilt flattens the picture, which no setting in
    /// range does).
    pub fn matrix(&self, w: usize, h: usize) -> Option<Mat> {
        let [tilts, turn] = self.warps();
        // Each `sampling` goes from the result back to the picture before.
        invert(&mul(&tilts.sampling(w, h), &turn.sampling(w, h)))
    }

    /// Guided upright: the tilt that makes `lines` upright. Each line
    /// (x1, y1, x2, y2) is as drawn on the `w` x `h` picture under this
    /// tilt, in its pixels; a steep one should be vertical, the rest
    /// horizontal. What the lines leave open stays as it is: upright lines
    /// alone never need the sideways tilt, nor level ones the other. Left
    /// free, it would make up for a tilt at its limit, and skew the picture.
    pub fn upright(&self, lines: &[[f64; 4]], w: usize, h: usize) -> Option<Tilt> {
        let back = invert(&self.matrix(w, h)?)?;
        let photo = |x: f64, y: f64| {
            let d = back[2][0] * x + back[2][1] * y + back[2][2];
            (
                (back[0][0] * x + back[0][1] * y + back[0][2]) / d,
                (back[1][0] * x + back[1][1] * y + back[1][2]) / d,
            )
        };
        let lines: Vec<_> = lines
            .iter()
            .map(|&[x1, y1, x2, y2]| {
                let steep = (y2 - y1).abs() > (x2 - x1).abs();
                let (a, b) = (photo(x1, y1), photo(x2, y2));
                ((a.0, a.1, b.0, b.1), steep)
            })
            .collect();
        let (up, across) = (lines.iter().any(|l| l.1), lines.iter().any(|l| !l.1));
        let of = |f: upright::Frame| Tilt {
            angle: f.angle,
            vertical: if up { f.vertical } else { self.vertical },
            horizontal: if across {
                f.horizontal
            } else {
                self.horizontal
            },
        };
        let from = upright::Frame {
            angle: self.angle,
            vertical: self.vertical,
            horizontal: self.horizontal,
        };
        let found = upright::upright(&lines, |f| of(f).matrix(w, h), from);
        Some(of(found))
    }
}

/// [`Warp::apply_part`] at either depth: rx-develop has a sample trait of
/// its own, over the same two types.
fn warp_part<S: Sample>(
    warp: &Warp,
    src: &[S],
    from: Rect,
    out: Rect,
    full: (usize, usize),
) -> Vec<S> {
    // A copy, as a view is only had of samples that may be changed.
    let mut src = src.to_vec();
    let mut res = vec![S::default(); out.2 * out.3 * 3];
    match (S::view(&mut src), S::view(&mut res)) {
        (Samples::Eight(s), Samples::Eight(r)) => {
            r.copy_from_slice(&warp.apply_part(s, from, out, full));
        }
        (Samples::Sixteen(s), Samples::Sixteen(r)) => {
            r.copy_from_slice(&warp.apply_part(s, from, out, full));
        }
        _ => unreachable!("one type, one depth"),
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(w: usize, h: usize) -> Raster {
        let bytes = (0..w * h * 3).map(|i| ((i * 7 + i / 97) % 253) as u8);
        Raster::new(w, h, bytes.collect())
    }

    const TILT: Tilt = Tilt {
        angle: 3.5,
        vertical: -20.0,
        horizontal: 12.0,
    };

    /// The same bytes as photoRx's two steps, which is the point of sharing.
    #[test]
    fn as_photorx_makes_it() {
        let p = photo(90, 60);
        let mut want = p.bytes.clone();
        for (step, set) in [
            (
                "perspective",
                vec![("vertical", "-20"), ("horizontal", "12")],
            ),
            ("straighten", vec![("angle", "3.5")]),
        ] {
            let set = set.iter().map(|(k, v)| (k.to_string(), v.to_string()));
            rx_develop::prepare(step, &set.collect())
                .unwrap()
                .apply(&mut want, 90, 60, 1.0);
        }
        assert_eq!(TILT.apply(&p).bytes, want);
        assert_ne!(want, p.bytes);
    }

    #[test]
    fn a_part_is_the_whole_cut_at_both_depths() {
        let p = photo(90, 60);
        let whole = TILT.apply(&p);
        assert_eq!(TILT.part(&p, (31, 8, 40, 25)), whole.crop(31, 8, 40, 25));
        let wide = p.to_16();
        let whole = TILT.apply(&wide);
        assert_eq!(TILT.part(&wide, (0, 40, 9, 20)), whole.crop(0, 40, 9, 20));
    }

    #[test]
    fn the_matrix_says_where_a_pixel_goes() {
        // A black photo with one bright block: where the matrix puts its
        // middle, the tilted picture is bright.
        let (w, h) = (200, 140);
        let mut p = Raster::new(w, h, vec![0; w * h * 3]);
        for y in 30..41 {
            for x in 140..151 {
                p.bytes[(y * w + x) * 3] = 255;
            }
        }
        let m = TILT.matrix(w, h).unwrap();
        let at = |row: usize| m[row][0] * 145.5 + m[row][1] * 35.5 + m[row][2];
        let (x, y) = ((at(0) / at(2)) as usize, (at(1) / at(2)) as usize);
        assert_eq!(TILT.apply(&p).bytes[(y * w + x) * 3], 255);
        assert!((x, y) != (145, 35));
    }

    /// The web side works the matrix out itself (rx-ui's tilt.ts): its test
    /// has these same numbers.
    #[test]
    fn the_page_is_held_to_these_numbers() {
        let m = TILT.matrix(3000, 2000).unwrap();
        let at = |x: f64, y: f64, row: usize| m[row][0] * x + m[row][1] * y + m[row][2];
        let got = [(0.0, 0.0), (3000.0, 0.0), (700.0, 1500.0)].map(|(x, y)| {
            let d = at(x, y, 2);
            (at(x, y, 0) / d, at(x, y, 1) / d)
        });
        let want = [
            (-63.4074, -201.5349),
            (3303.8495, -42.3410),
            (536.4205, 1519.3519),
        ];
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g.0 - w.0).abs() < 1e-3 && (g.1 - w.1).abs() < 1e-3,
                "{got:?}"
            );
        }
    }

    #[test]
    fn a_leaning_line_is_made_upright() {
        // One line leaning by about 3 degrees: a turn alone puts it right.
        let level = Tilt::default();
        let found = level.upright(&[[100.0, 20.0, 110.0, 180.0]], 300, 200);
        let m = found.unwrap().matrix(300, 200).unwrap();
        let x = |x: f64, y: f64| {
            (m[0][0] * x + m[0][1] * y + m[0][2]) / (m[2][0] * x + m[2][1] * y + m[2][2])
        };
        let lean = x(100.0, 20.0) - x(110.0, 180.0);
        assert!(lean.abs() < 1.0, "{lean} {found:?}");
    }

    #[test]
    fn walls_that_lean_in_too_far_are_not_skewed_sideways() {
        // About as much as the vertical tilt can stand up: it does nearly all
        // of it, and the sideways one stays where it was.
        let walls = [[190.0, 850.0, 310.0, 190.0], [990.0, 850.0, 914.0, 220.0]];
        let from = Tilt {
            horizontal: 5.0,
            ..Tilt::default()
        };
        let f = from.upright(&walls, 1200, 800).unwrap();
        assert!(f.vertical > 90.0, "{f:?}");
        assert_eq!(f.horizontal, 5.0, "{f:?}");
        assert!(f.angle.abs() < 10.0, "{f:?}");
    }
}
