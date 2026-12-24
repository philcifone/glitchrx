//! Work on a mask part's edge, on its coverage: growing or shrinking it,
//! and refining it to follow the photo. (Feather, the third, is a blur and
//! lives with the drawing in `mask.rs`.) They run in that order: grow
//! first, so refine corrects it, and feather last, so an edge is always as
//! soft as asked.
//!
//! All of it is local: a pixel depends on the pixels within a known reach,
//! so a part of the canvas drawn with that much around it matches the whole.

use rayon::prelude::*;

use super::{Area, Pixels, smooth};

/// Output rows worked on together by one core.
const STRIP: usize = 32;

/// Move every edge of `c` (covering `w` x `h`) out by `d` pixels, or in when
/// `d` is below 0, keeping its softness.
///
/// Growing gives each pixel the largest value within `d` of it (a dilation
/// by a disc), so each level of a soft edge moves by the same distance.
/// Shrinking is the same done to what is not covered. Past the picture's
/// edge there is nothing, so a mask that runs off it stays at it.
///
/// A distance between two whole pixels is a mix of the discs either side of
/// it, so the slider moves smoothly, at preview size too.
pub(super) fn grow(c: &mut [f32], w: usize, h: usize, d: f64) {
    let r = d.abs();
    if r == 0.0 || c.is_empty() {
        return;
    }
    let shrink = d < 0.0;
    let not = |c: &mut [f32]| c.par_iter_mut().for_each(|v| *v = 1.0 - *v);
    if shrink {
        not(c);
    }
    let (low, part) = (r.floor(), r - r.floor());
    let a = dilate(c, w, h, low as usize);
    if part > 0.0 {
        let b = dilate(c, w, h, low as usize + 1);
        c.par_iter_mut()
            .zip(a.par_iter().zip(&b))
            .for_each(|(v, (&a, &b))| *v = (a as f64 + (b as f64 - a as f64) * part) as f32);
    } else {
        c.copy_from_slice(&a);
    }
    if shrink {
        not(c);
    }
}

/// The largest value within a disc of radius `r` around each pixel.
///
/// The disc is a stack of rows, each a run of pixels, so the answer is the
/// largest of one run from each source row near by. The largest of any run
/// comes from two overlapping runs of a power of two in length, and those
/// double from one length to the next: once a source row's runs of a
/// length are made, every output row that wants one takes it in a single
/// pass along the row.
fn dilate(c: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 {
        return c.to_vec();
    }
    // Half the disc's width, `dy` rows off its center.
    let half: Vec<usize> = (0..=r)
        .map(|dy| (((r * r - dy * dy) as f64).sqrt() + 0.5).floor() as usize)
        .collect();
    let mut out = vec![0f32; w * h];
    out.par_chunks_mut(w * STRIP)
        .enumerate()
        .for_each(|(i, strip)| {
            let (y0, rows) = (i * STRIP, strip.len() / w);
            // A source row with `r` empty pixels on both sides, so no run
            // needs cutting at the edges.
            let mut runs = vec![0f32; w + 2 * r];
            for sy in y0.saturating_sub(r)..(y0 + rows + r).min(h) {
                let row = &c[sy * w..(sy + 1) * w];
                if row.iter().all(|&v| v == 0.0) {
                    continue;
                }
                runs.fill(0.0);
                runs[r..r + w].copy_from_slice(row);
                // The output rows this one reaches, by the power of two
                // that fits their run.
                let mut wants: Vec<(usize, usize)> = (0..rows)
                    .filter_map(|y| {
                        let dy = (y0 + y).abs_diff(sy);
                        (dy <= r).then(|| (2 * half[dy] + 1, y))
                    })
                    .collect();
                wants.sort_unstable();
                let mut span = 1;
                for (len, y) in wants {
                    while span * 2 <= len {
                        // In place, left to right: the value read ahead is
                        // still the shorter run's.
                        for x in 0..runs.len() - span {
                            runs[x] = max(runs[x], runs[x + span]);
                        }
                        span *= 2;
                    }
                    let start = r - len / 2;
                    let (a, b) = (&runs[start..][..w], &runs[start + len - span..][..w]);
                    let to = &mut strip[y * w..(y + 1) * w];
                    for ((o, &a), &b) in to.iter_mut().zip(a).zip(b) {
                        *o = max(*o, max(a, b));
                    }
                }
            }
        });
    out
}

/// The larger of two, as a plain comparison: the compiler turns a row of
/// these into vector instructions, which `f32::max`'s care for NaN hinders.
#[inline(always)]
fn max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// How firmly each pass of [`refine`] pushes the result toward fully in or
/// fully out: gently to find the edge, then harder to firm it up.
const PASSES: [(f64, f64); 2] = [(1.0, 1.25), (0.7, 1.9)];
/// Color differences below this (squared, colors 0..1) count as noise, not
/// as an edge.
const NOISE: f64 = 0.0025;
/// The search radius in cells of the coarse grid the fit is made on.
const CELLS: usize = 8;

/// The size of a coarse cell, and the two box radii in cells, for a pass
/// that searches `k` pixels.
fn pass_grid(k: usize) -> (usize, usize, usize) {
    let s = (k / CELLS).max(1);
    let r = (k as f64 / s as f64).round().max(1.0) as usize;
    (s, r, ((r as f64 * 0.8).round() as usize).max(1))
}

/// The search radius of each pass, for a refine of `reach` pixels.
fn pass_radius(reach: f64, share: f64) -> usize {
    ((reach * share).round() as usize).max(2)
}

/// How far around a pixel [`refine`] looks, in pixels.
pub(super) fn refine_reach(reach: f64) -> usize {
    if reach <= 0.0 {
        return 0;
    }
    PASSES
        .iter()
        .map(|&(share, _)| {
            let (s, a, b) = pass_grid(pass_radius(reach, share));
            // Both boxes, and the cells at either end.
            (a + b + 3) * s
        })
        .sum()
}

/// Pull the edge of `c` (covering `area`) onto the edges of the photo, looking
/// `reach` pixels around: a rough outline finds the hair or the skyline.
///
/// A guided filter (He, Sun and Tang, 2010), with the photo's color as the
/// guide. In a window around each pixel it finds the mix of red, green and
/// blue that best tells the covered pixels from the rest, and the mask
/// becomes that mix of the photo's own colors, so its edge falls where the
/// photo's does. The fit is made on a coarse grid (their "fast" version),
/// which changes little and makes the time not depend on the reach.
pub(super) fn refine(c: &mut [f32], area: &Area, guide: Pixels<'_>, reach: f64) {
    for (share, crisp) in PASSES {
        pass(c, area, guide, pass_radius(reach, share), crisp);
    }
}

/// A grid of cells `s` pixels square, lying on the whole canvas (not on the
/// part), so a part's cells are the whole's.
struct Grid {
    /// The first cell, and how many.
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
}

fn pass(c: &mut [f32], area: &Area, guide: Pixels<'_>, k: usize, crisp: f64) {
    if area.is_empty() {
        return;
    }
    let (s, r1, r2) = pass_grid(k);
    let (x0, y0) = (area.x / s, area.y / s);
    let g = Grid {
        x0,
        y0,
        w: (area.x + area.w - 1) / s + 1 - x0,
        h: (area.y + area.h - 1) / s + 1 - y0,
    };
    let n = g.w * g.h;

    // Each cell's mean color and coverage.
    let mut cells = vec![[0f64; 4]; n];
    cells.par_chunks_mut(g.w).enumerate().for_each(|(cy, row)| {
        let from = ((g.y0 + cy) * s).max(area.y);
        let to = ((g.y0 + cy + 1) * s).min(area.y + area.h);
        let mut counts = vec![0u32; g.w];
        for y in from..to {
            let cov = &c[(y - area.y) * area.w..][..area.w];
            for (i, (rgb, &v)) in guide
                .row(area, y - area.y)
                .chunks_exact(3)
                .zip(cov)
                .enumerate()
            {
                let q = (area.x + i) / s - g.x0;
                let cell = &mut row[q];
                for (sum, &b) in cell.iter_mut().zip(rgb) {
                    *sum += b as f64;
                }
                cell[3] += v as f64;
                counts[q] += 1;
            }
        }
        for (cell, n) in row.iter_mut().zip(counts) {
            let n = n.max(1) as f64;
            *cell = [
                cell[0] / (n * 255.0),
                cell[1] / (n * 255.0),
                cell[2] / (n * 255.0),
                cell[3] / n,
            ];
        }
    });

    // Window means of the colors, the coverage and their products.
    let mean = |f: &(dyn Fn(&[f64; 4]) -> f64 + Sync), r: usize| {
        let mut v: Vec<f64> = cells.iter().map(f).collect();
        box_mean(&mut v, g.w, g.h, r);
        v
    };
    const PAIRS: [(usize, usize); 13] = [
        (0, 9),
        (1, 9),
        (2, 9),
        (3, 9),
        (0, 0),
        (0, 1),
        (0, 2),
        (1, 1),
        (1, 2),
        (2, 2),
        (0, 3),
        (1, 3),
        (2, 3),
    ];
    let m: Vec<Vec<f64>> = PAIRS
        .par_iter()
        .map(|&(a, b)| mean(&|p| p[a] * p.get(b).copied().unwrap_or(1.0), r1))
        .collect();

    // The fit in each window: coverage = a . color + b.
    let fits: Vec<[f64; 4]> = (0..n)
        .into_par_iter()
        .map(|i| {
            let (r, g, b, p) = (m[0][i], m[1][i], m[2][i], m[3][i]);
            let s = [
                m[4][i] - r * r + NOISE,
                m[5][i] - r * g,
                m[6][i] - r * b,
                m[7][i] - g * g + NOISE,
                m[8][i] - g * b,
                m[9][i] - b * b + NOISE,
            ];
            let v = [m[10][i] - r * p, m[11][i] - g * p, m[12][i] - b * p];
            let a = solve(s, v);
            [a[0], a[1], a[2], p - a[0] * r - a[1] * g - a[2] * b]
        })
        .collect();
    let fits: Vec<Vec<f64>> = (0..4)
        .into_par_iter()
        .map(|q| {
            let mut v: Vec<f64> = fits.iter().map(|f| f[q]).collect();
            box_mean(&mut v, g.w, g.h, r2);
            v
        })
        .collect();

    // Back at every pixel, the fit read between the cells' centers.
    let between = |v: usize, first: usize, count: usize| {
        let t = (v as f64 + 0.5) / s as f64 - 0.5 - first as f64;
        let t = t.clamp(0.0, (count - 1) as f64);
        let i = (t as usize).min(count.saturating_sub(2));
        (i, (i + 1).min(count - 1), t - i as f64)
    };
    let columns: Vec<(usize, usize, f64)> = (0..area.w)
        .map(|x| between(area.x + x, g.x0, g.w))
        .collect();
    c.par_chunks_mut(area.w).enumerate().for_each(|(y, row)| {
        let (ya, yb, v) = between(area.y + y, g.y0, g.h);
        let at = |m: &[f64], (xa, xb, u): (usize, usize, f64)| {
            let (a, b) = (ya * g.w, yb * g.w);
            let top = m[a + xa] + (m[a + xb] - m[a + xa]) * u;
            let low = m[b + xa] + (m[b + xb] - m[b + xa]) * u;
            top + (low - top) * v
        };
        for ((c, rgb), &x) in row
            .iter_mut()
            .zip(guide.row(area, y).chunks_exact(3))
            .zip(&columns)
        {
            // Trusted only where the window sees enough of both sides;
            // deep inside, or far outside, the mask is left as it is.
            let near = at(&m[3], x);
            let trust = smooth((near.min(1.0 - near) * 11.0).clamp(0.0, 1.0));
            if trust == 0.0 {
                continue;
            }
            let fit = at(&fits[0], x) * rgb[0] as f64 / 255.0
                + at(&fits[1], x) * rgb[1] as f64 / 255.0
                + at(&fits[2], x) * rgb[2] as f64 / 255.0
                + at(&fits[3], x);
            let firm = ((fit - 0.5) * crisp + 0.5).clamp(0.0, 1.0);
            let old = *c as f64;
            *c = (old + (firm - old) * trust) as f32;
        }
    });
}

/// Solve `S a = v` for a symmetric 3x3 `S`, given as its upper triangle
/// `[rr, rg, rb, gg, gb, bb]`. `NOISE` on the diagonal keeps it solvable.
fn solve(s: [f64; 6], v: [f64; 3]) -> [f64; 3] {
    let [a, b, c, d, e, f] = s;
    // The adjugate, which is symmetric too.
    let (i00, i01, i02) = (d * f - e * e, c * e - b * f, b * e - c * d);
    let (i11, i12, i22) = (a * f - c * c, b * c - a * e, a * d - b * b);
    let det = a * i00 + b * i01 + c * i02;
    [
        (i00 * v[0] + i01 * v[1] + i02 * v[2]) / det,
        (i01 * v[0] + i11 * v[1] + i12 * v[2]) / det,
        (i02 * v[0] + i12 * v[1] + i22 * v[2]) / det,
    ]
}

/// The mean over a square of radius `r` around each cell, of the cells that
/// exist: at the picture's edge, fewer.
fn box_mean(v: &mut [f64], w: usize, h: usize, r: usize) {
    let mut sums = vec![0f64; w.max(h) + 1];
    let mut line = |v: &mut [f64], start: usize, step: usize, n: usize| {
        for i in 0..n {
            sums[i + 1] = sums[i] + v[start + i * step];
        }
        for i in 0..n {
            let (a, b) = (i.saturating_sub(r), (i + r + 1).min(n));
            v[start + i * step] = (sums[b] - sums[a]) / (b - a) as f64;
        }
    };
    for y in 0..h {
        line(v, y * w, 1, w);
    }
    for x in 0..w {
        line(v, x, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Growing against the plain definition, soft values and all.
    #[test]
    fn growing_takes_the_largest_value_in_a_disc() {
        let (w, h) = (61, 47);
        let c: Vec<f32> = (0..w * h)
            .map(|i| {
                if i % 97 == 0 {
                    (i % 11) as f32 / 10.0
                } else {
                    0.0
                }
            })
            .collect();
        for r in [1usize, 2, 5, 13, 70] {
            let got = dilate(&c, w, h, r);
            for y in 0..h {
                for x in 0..w {
                    let mut want = 0f32;
                    for sy in 0..h {
                        let dy = sy.abs_diff(y);
                        if dy > r {
                            continue;
                        }
                        let half = (((r * r - dy * dy) as f64).sqrt() + 0.5).floor() as usize;
                        for sx in x.saturating_sub(half)..(x + half + 1).min(w) {
                            want = want.max(c[sy * w + sx]);
                        }
                    }
                    assert_eq!(got[y * w + x], want, "r {r} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn solving_gives_back_what_went_in() {
        let s = [2.0, 0.3, -0.4, 1.5, 0.2, 1.1];
        let a = [0.7, -1.2, 0.4];
        let v = [
            s[0] * a[0] + s[1] * a[1] + s[2] * a[2],
            s[1] * a[0] + s[3] * a[1] + s[4] * a[2],
            s[2] * a[0] + s[4] * a[1] + s[5] * a[2],
        ];
        for (got, want) in solve(s, v).iter().zip(a) {
            assert!((got - want).abs() < 1e-12);
        }
    }
}
