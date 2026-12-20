//! `pixelsort`: classic pixel sorting, after Kim Asendorf's ASDFPixelSort.
//!
//! Unlike every other effect, this one is not audio: it sees the window as
//! whole RGB pixels in two dimensions. Each column (or row) is cut into
//! *runs* of pixels whose brightness lies inside a band; pixels outside the
//! band stay where they are and break the runs. Every run is then sorted by
//! a key. Bright areas melt into streaks while shadows (or highlights) hold
//! the picture's structure, which is what makes the look.

use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::params::{Bound, Kind, ParamSpec, Params};
use crate::raster::Sample;
use crate::rng::Rng;
use rayon::prelude::*;

pub static INFO: EffectInfo = EffectInfo {
    id: "pixelsort",
    group: Group::Pixel,
    version: 1,
    upgrades: &[],
    audacity: "none (a pixel effect)",
    summary: "Sort runs of pixels by brightness, hue or saturation: streaks that melt down or across the picture.",
    details: "Each column (or row, with `direction=horizontal`) is cut into runs of pixels \
              whose brightness lies between `low` and `high`; pixels outside that band stay \
              put and end the runs. Every run is then sorted by `key`: `descending` puts the \
              highest value first (at the top, or on the left), `ascending` the lowest. \
              Raise `low` to let more shadows hold the picture together; lower it to melt \
              more. `max` caps the length of a run (`%` is of the column or row, so \
              `100%` is no cap), which cuts long smooth areas into repeated streaks.",
    params: &[
        ParamSpec {
            name: "direction",
            kind: Kind::Choice(&["vertical", "horizontal"]),
            default: "vertical",
            help: "sort down the columns or along the rows",
        },
        ParamSpec {
            name: "key",
            kind: Kind::Choice(&["brightness", "hue", "saturation"]),
            default: "brightness",
            help: "what the pixels in a run are sorted by",
        },
        ParamSpec {
            name: "order",
            kind: Kind::Choice(&["descending", "ascending"]),
            default: "descending",
            help: "descending puts the highest first (top or left)",
        },
        ParamSpec {
            name: "low",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0.25",
            help: "darkest brightness that is sorted; darker pixels stay and break runs",
        },
        ParamSpec {
            name: "high",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0.9",
            help: "brightest brightness that is sorted; brighter pixels stay and break runs",
        },
        ParamSpec {
            name: "max",
            kind: Kind::Size,
            default: "100%",
            help: "longest run in px or % of the column or row (100% = no limit)",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // Where runs break depends on fine texture, which a shrunken preview
    // averages away, so preview runs come out longer (measured error 22.8
    // against strength 40.7). Sorting is fast (about 0.4 s for 24 MP), so
    // the GUI simply renders it exactly once the user pauses.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --pixelsort low=0.3,region=25%:100% photo.jpg",
    build,
};

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Brightness,
    Hue,
    Saturation,
}

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    let key = match p.choice("key") {
        "hue" => Key::Hue,
        "saturation" => Key::Saturation,
        _ => Key::Brightness,
    };
    // Thresholds in the integer brightness scale used below, so the band
    // test is exact integer arithmetic.
    let scale = |v: f64| (v * LUMA_MAX as f64).round() as u32;
    Ok(Box::new(PixelSort {
        vertical: p.choice("direction") == "vertical",
        key,
        descending: p.choice("order") == "descending",
        low: scale(p.float("low")),
        high: scale(p.float("high")),
        max: p.size("max"),
    }))
}

struct PixelSort {
    vertical: bool,
    key: Key,
    descending: bool,
    low: u32,
    high: u32,
    max: Bound,
}

/// Brightness as an exact integer: Rec. 709 luma weights times 10 000, so
/// white is 2 550 000. Integers keep the band test and the sort the same on
/// every machine.
const LUMA_MAX: u32 = 255 * 10_000;

fn luma(p: &[u8]) -> u32 {
    2126 * p[0] as u32 + 7152 * p[1] as u32 + 722 * p[2] as u32
}

/// HSV hue in 0..6 (red, yellow, green, cyan, blue, magenta), from basic
/// operations only. Greys have no hue and sort as red (0).
fn hue(p: &[u8]) -> f64 {
    let (r, g, b) = (p[0] as f64, p[1] as f64, p[2] as f64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let c = max - min;
    if c == 0.0 {
        return 0.0;
    }
    let h = if max == r {
        (g - b) / c
    } else if max == g {
        (b - r) / c + 2.0
    } else {
        (r - g) / c + 4.0
    };
    if h < 0.0 { h + 6.0 } else { h }
}

/// HSV saturation in 0..1.
fn saturation(p: &[u8]) -> f64 {
    let max = p[0].max(p[1]).max(p[2]) as f64;
    let min = p[0].min(p[1]).min(p[2]) as f64;
    if max == 0.0 { 0.0 } else { (max - min) / max }
}

impl PixelSort {
    /// The sort key, from the pixel at 8 bits: at 16 bits too, so the same
    /// pixels move at both depths (D-97). The pixels moved keep their bits.
    fn key_of<S: Sample>(&self, p: &[S; 3]) -> f64 {
        let p = &p.map(|v| v.to_8());
        match self.key {
            Key::Brightness => luma(p) as f64,
            Key::Hue => hue(p),
            Key::Saturation => saturation(p),
        }
    }

    /// Sort one line of pixels, in order along the line, in place. `cap`
    /// is the longest run.
    fn sort_line<S: Sample>(&self, line: &mut [[S; 3]], cap: usize, buf: &mut Vec<(f64, [S; 3])>) {
        // Which pixels are in the band, decided before anything moves.
        // (Sorting only permutes pixels inside one run, all in the band, so
        // the answer would not change anyway; this just keeps the borrows
        // simple.)
        let in_band: Vec<bool> = line
            .iter()
            .map(|p| {
                let l = luma(&p.map(|v| v.to_8()));
                self.low <= l && l <= self.high
            })
            .collect();
        let mut s = 0;
        while s < line.len() {
            if !in_band[s] {
                s += 1;
                continue;
            }
            let mut e = s + 1;
            while e < line.len() && in_band[e] {
                e += 1;
            }
            // The run is line[s..e]; sort it in pieces of at most `cap`.
            let mut a = s;
            while a < e {
                let b = (a + cap.max(1)).min(e);
                self.sort_run(&mut line[a..b], buf);
                a = b;
            }
            s = e;
        }
    }

    fn sort_run<S: Sample>(&self, run: &mut [[S; 3]], buf: &mut Vec<(f64, [S; 3])>) {
        if run.len() < 2 {
            return;
        }
        buf.clear();
        buf.extend(run.iter().map(|p| (self.key_of(p), *p)));
        // A stable sort, so equal keys keep their order: same result on
        // every platform and every run.
        if self.descending {
            buf.sort_by(|x, y| y.0.total_cmp(&x.0));
        } else {
            buf.sort_by(|x, y| x.0.total_cmp(&y.0));
        }
        for (out, (_, p)) in run.iter_mut().zip(buf.iter()) {
            *out = *p;
        }
    }
}

/// The pixels of a run of samples, as RGB triples.
fn pixels<S: Sample>(bytes: &[S]) -> Vec<[S; 3]> {
    bytes.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect()
}

impl Effect for PixelSort {
    // Every line (column, or row) is sorted alone, from its own pixels, so
    // the lines go to different cores (0.4.2 phase 3c) and come out the
    // same as on one.
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        self.sort(w)
    }

    fn sixteen(&self) -> bool {
        true
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        self.sort(w)
    }
}

impl PixelSort {
    /// One window, at either depth.
    fn sort<S: Sample>(&self, w: &mut Window<'_, S>) -> Result<()> {
        let width = w.units.width.max(1);
        // The window as pixel indices into the raster: p0..p1. Windows of
        // pixel effects start and end on whole pixels.
        let p0 = w.start / 3;
        let p1 = p0 + w.bytes.len() / 3;
        if p1 <= p0 {
            return Ok(());
        }
        // Each line is a run of raster pixels; `cap` follows its length.
        let units = w.units;
        let cap = |len: usize| self.max.of_window(len * 3, units) / 3;
        let cancel = w.cancel;
        let check = |n: usize| {
            if n.is_multiple_of(256) && cancel() {
                Err(Error::Cancelled)
            } else {
                Ok(())
            }
        };

        if self.vertical {
            // Column `x`: the rows whose pixel in that column lies in the
            // window. The window is contiguous in raster order, so those
            // rows are contiguous too. Each column is gathered and sorted
            // on its own; its first row comes with it.
            let src: &[S] = w.bytes;
            let columns = (0..width)
                .into_par_iter()
                .map(|x| {
                    check(x)?;
                    if p1 - 1 < x {
                        return Ok((0, Vec::new()));
                    }
                    let first = if p0 > x { (p0 - x).div_ceil(width) } else { 0 };
                    let last = (p1 - 1 - x) / width;
                    let mut line: Vec<[S; 3]> = (first..=last)
                        .map(|y| {
                            let i = (y * width + x - p0) * 3;
                            [src[i], src[i + 1], src[i + 2]]
                        })
                        .collect();
                    let c = cap(line.len());
                    self.sort_line(&mut line, c, &mut Vec::new());
                    Ok((first, line))
                })
                .collect::<Result<Vec<_>>>()?;
            // Written back pixel by pixel, each from its column.
            w.bytes
                .par_chunks_exact_mut(3)
                .enumerate()
                .for_each(|(j, out)| {
                    let i = p0 + j;
                    let (first, line) = &columns[i % width];
                    out.copy_from_slice(&line[i / width - first]);
                });
        } else {
            // Rows, clipped to the window: contiguous, so the window splits
            // into one slice per row.
            let mut rows = Vec::new();
            let mut rest: &mut [S] = w.bytes;
            let mut at = p0;
            while at < p1 {
                let end = ((at / width + 1) * width).min(p1);
                let (row, tail) = rest.split_at_mut((end - at) * 3);
                rows.push(row);
                rest = tail;
                at = end;
            }
            rows.into_par_iter()
                .enumerate()
                .try_for_each_init(Vec::new, |buf, (n, row)| {
                    check(n)?;
                    let mut line = pixels(row);
                    let c = cap(line.len());
                    self.sort_line(&mut line, c, buf);
                    for (out, p) in row.chunks_exact_mut(3).zip(&line) {
                        out.copy_from_slice(p);
                    }
                    Ok(())
                })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// A raster from greys, one byte value per pixel.
    fn greys(v: &[u8]) -> Vec<u8> {
        v.iter().flat_map(|&g| [g, g, g]).collect()
    }

    #[test]
    fn sorts_a_column_brightest_first() {
        // One pixel wide: the column is the whole raster. 10 is below the
        // band and stays, splitting the column into two runs.
        let e = make(&INFO, "");
        let mut b = greys(&[100, 200, 150, 10, 120, 180]);
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, greys(&[200, 150, 100, 10, 180, 120]));
    }

    #[test]
    fn horizontal_ascending_sorts_each_row_alone() {
        let e = make(&INFO, "direction=horizontal,order=ascending");
        let mut b = greys(&[200, 100, 150, 90, 220, 120]);
        run(e.as_ref(), &mut b, 3, Encoding::U8);
        assert_eq!(b, greys(&[100, 150, 200, 90, 120, 220]));
    }

    #[test]
    fn vertical_sorts_columns_not_rows() {
        // 2 wide, 3 high: column 0 is 100,200,150; column 1 is 120,140,130.
        let e = make(&INFO, "");
        let mut b = greys(&[100, 120, 200, 140, 150, 130]);
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, greys(&[200, 140, 150, 130, 100, 120]));
    }

    #[test]
    fn max_cuts_runs_into_pieces() {
        let e = make(&INFO, "direction=horizontal,max=2px");
        let mut b = greys(&[100, 200, 110, 210]);
        run(e.as_ref(), &mut b, 4, Encoding::U8);
        assert_eq!(b, greys(&[200, 100, 210, 110]));
    }

    #[test]
    fn hue_key_orders_by_color() {
        // Blue (hue 4), red (0), green (2), all bright enough to sort.
        let e = make(&INFO, "key=hue,order=ascending,low=0");
        let mut b = vec![0, 0, 255, 255, 0, 0, 0, 255, 0];
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, vec![255, 0, 0, 0, 255, 0, 0, 0, 255]);
    }

    #[test]
    fn a_window_inside_the_raster_finds_its_columns() {
        // 2 wide, 4 high; the window covers pixels 3..7 (rows 1.5 to 3).
        let units = crate::params::Units::full(2, 4);
        let e = make(&INFO, "");
        let mut raster = greys(&[0, 0, 0, 100, 200, 110, 150, 210]);
        let mut win = Window {
            bytes: &mut raster[9..24],
            start: 9,
            encoding: Encoding::U8,
            channels: 1,
            units: &units,
            cancel: &|| false,
        };
        e.run(&mut win, &mut Rng::new(1)).unwrap();
        // Column 0 in the window: pixels 4, 6 (200, 150); column 1: 3, 5, 7
        // (100, 110, 210). Pixels 0..3 are outside and untouched.
        assert_eq!(raster, greys(&[0, 0, 0, 210, 200, 110, 150, 100]));
    }
}
