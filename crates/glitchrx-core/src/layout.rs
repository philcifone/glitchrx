//! Pixel layout (0.10.0): the order a jam reads the photo's bytes in.
//!
//! glitchRx holds every photo as top-down RGB, 3 bytes a pixel, and jams
//! read those bytes as samples (the encoding), split into channels. Saved
//! as another file format, the same photo's bytes come in another order,
//! and databending that file in Audacity bends that order. A layout lays
//! the raster out as such a file would, lets the jam run on that stream,
//! and puts the bytes back:
//!
//! - **Normal**: as held, top-down rows of R, G, B.
//! - **BMP**: as a Windows bitmap stores pixels: rows bottom-up (so what
//!   moves forward through the file moves up the picture), each pixel
//!   B, G, R, and each row padded with zeros to a multiple of 4 bytes
//!   (padding: those few bytes shift the colors from row to row, a
//!   diagonal drift). With **8-bit** (the palette), the picture is first
//!   reduced to 256 colors and each pixel is one byte, the number of its
//!   color in the palette: bending changes which color a pixel points to.
//!   The palette is sorted dark to light (a bend moves a pixel to a color
//!   of about its brightness), or with **unsorted** left in the order the
//!   colors were found, as an image editor leaves them (a bend jumps to
//!   any color: speckle).
//! - **Planar**: as some TIFFs store pixels: all the red, then all the
//!   green, then all the blue.
//!
//! Only jams that read samples use a layout (not pixel effects or pull),
//! and only while they run: masks and opacity blend the result over the
//! input in the picture's own places. The padding bytes are thrown away
//! afterwards. An 8-bit jam returns its whole picture in the palette's 256
//! colors, as saving an 8-bit BMP would.
//!
//! Everything here is integer arithmetic, so it is the same everywhere.

use crate::error::{Error, Result};
use crate::params::Units;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The order a jam reads the photo's bytes in. See the module documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    Normal,
    Bmp {
        /// 8-bit: one byte a pixel, a color's number in a 256-color palette.
        palette: bool,
        /// Rows padded to a multiple of 4 bytes, as the format has them.
        padding: bool,
        /// With the palette: its colors in the order found, not dark to
        /// light.
        unsorted: bool,
    },
    Planar,
}

impl Layout {
    /// The three layouts, as the app lists them.
    pub const NAMES: [&'static str; 3] = ["normal", "bmp", "planar"];

    /// Read `normal`, `planar`, or `bmp` with options after `+`: `8bit`
    /// (the palette), `unsorted` (with `8bit`: the palette's colors in the
    /// order found) and `nopad` (rows not padded), as `bmp+8bit+nopad`.
    pub fn parse(s: &str) -> Result<Layout> {
        let s = s.trim();
        let mut parts = s.split('+').map(str::trim);
        let bad = || {
            Error::Recipe(format!(
                "layout must be normal, planar, or bmp with +8bit, +unsorted and +nopad, not `{s}`"
            ))
        };
        match parts.next() {
            Some("normal") if s == "normal" => Ok(Layout::Normal),
            Some("planar") if s == "planar" => Ok(Layout::Planar),
            Some("bmp") => {
                let (mut palette, mut padding, mut unsorted) = (false, true, false);
                for p in parts {
                    match p {
                        "8bit" if !palette => palette = true,
                        "nopad" if padding => padding = false,
                        "unsorted" if !unsorted => unsorted = true,
                        _ => return Err(bad()),
                    }
                }
                // Unsorted is the palette's order: no palette, no order.
                if unsorted && !palette {
                    return Err(bad());
                }
                Ok(Layout::Bmp {
                    palette,
                    padding,
                    unsorted,
                })
            }
            _ => Err(bad()),
        }
    }

    /// The written form, which [`Layout::parse`] reads back.
    pub fn name(self) -> String {
        match self {
            Layout::Normal => "normal".into(),
            Layout::Planar => "planar".into(),
            Layout::Bmp {
                palette,
                padding,
                unsorted,
            } => {
                let mut s = String::from("bmp");
                if palette {
                    s.push_str("+8bit");
                }
                if unsorted {
                    s.push_str("+unsorted");
                }
                if !padding {
                    s.push_str("+nopad");
                }
                s
            }
        }
    }

    pub fn is_normal(&self) -> bool {
        *self == Layout::Normal
    }

    /// Whether the picture goes through a 256-color palette.
    pub fn palette(self) -> bool {
        matches!(self, Layout::Bmp { palette: true, .. })
    }

    /// Whether the palette's colors are left in the order found.
    pub fn unsorted(self) -> bool {
        matches!(
            self,
            Layout::Bmp {
                palette: true,
                unsorted: true,
                ..
            }
        )
    }

    /// Bytes a pixel takes in the stream.
    fn per_pixel(self) -> usize {
        if self.palette() { 1 } else { 3 }
    }

    /// Bytes a row takes in a BMP stream, padding included.
    fn stride(self, width: usize) -> usize {
        let row = width * self.per_pixel();
        match self {
            Layout::Bmp { padding: true, .. } => row.div_ceil(4) * 4,
            _ => row,
        }
    }

    /// The stream's length for a `width` x `height` raster.
    pub fn stream_len(self, width: usize, height: usize) -> usize {
        match self {
            Layout::Bmp { .. } => self.stride(width) * height,
            _ => width * height * 3,
        }
    }

    /// Sizes for the jam in the stream. A row of rows-based sizes is the
    /// photo's 3 bytes a pixel; in 8-bit, a pixel is one byte, so the
    /// stream is measured as a picture a third as wide (rounded), which
    /// keeps "1 row" about one row of the stream.
    pub fn units(self, units: &Units) -> Units {
        if !self.palette() {
            return *units;
        }
        Units {
            full_width: (units.full_width / 3).max(1),
            full_height: units.full_height,
            width: (units.width / 3).max(1),
            height: units.height,
        }
    }

    /// Lay `raster` (top-down RGB, `width` x `height`) out as a stream. An
    /// 8-bit layout needs the palette.
    pub fn forward(
        self,
        raster: &[u8],
        width: usize,
        height: usize,
        palette: Option<&Palette>,
    ) -> Vec<u8> {
        let mut out = vec![0u8; self.stream_len(width, height)];
        match self {
            Layout::Normal => out.copy_from_slice(raster),
            Layout::Planar => {
                let n = width * height;
                for (i, px) in raster.chunks_exact(3).enumerate() {
                    out[i] = px[0];
                    out[n + i] = px[1];
                    out[2 * n + i] = px[2];
                }
            }
            Layout::Bmp { .. } => {
                let stride = self.stride(width);
                for y in 0..height {
                    let src = &raster[y * width * 3..(y + 1) * width * 3];
                    // Bottom-up: the picture's last row is the file's first.
                    let dst = &mut out[(height - 1 - y) * stride..][..stride];
                    match palette {
                        Some(p) if self.palette() => {
                            for (d, px) in dst.iter_mut().zip(src.chunks_exact(3)) {
                                *d = p.index(px[0], px[1], px[2]);
                            }
                        }
                        _ => {
                            for (d, px) in dst.chunks_exact_mut(3).zip(src.chunks_exact(3)) {
                                d.copy_from_slice(&[px[2], px[1], px[0]]);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Put a stream back into `raster`, the inverse of [`Layout::forward`]
    /// (the padding bytes are dropped; 8-bit pixels take their colors).
    pub fn back(
        self,
        stream: &[u8],
        raster: &mut [u8],
        width: usize,
        height: usize,
        palette: Option<&Palette>,
    ) {
        match self {
            Layout::Normal => raster.copy_from_slice(stream),
            Layout::Planar => {
                let n = width * height;
                for (i, px) in raster.chunks_exact_mut(3).enumerate() {
                    px.copy_from_slice(&[stream[i], stream[n + i], stream[2 * n + i]]);
                }
            }
            Layout::Bmp { .. } => {
                let stride = self.stride(width);
                for y in 0..height {
                    let dst = &mut raster[y * width * 3..(y + 1) * width * 3];
                    let src = &stream[(height - 1 - y) * stride..][..stride];
                    match palette {
                        Some(p) if self.palette() => {
                            for (px, &i) in dst.chunks_exact_mut(3).zip(src) {
                                px.copy_from_slice(&p.colors[i as usize]);
                            }
                        }
                        _ => {
                            for (px, s) in dst.chunks_exact_mut(3).zip(src.chunks_exact(3)) {
                                px.copy_from_slice(&[s[2], s[1], s[0]]);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Layout, D::Error> {
        let s = String::deserialize(d)?;
        Layout::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// Colors are matched on 5 bits a channel: 32768 bins.
const BINS: usize = 1 << 15;

fn bin(r: u8, g: u8, b: u8) -> usize {
    ((r as usize >> 3) << 10) | ((g as usize >> 3) << 5) | (b as usize >> 3)
}

/// A bin's middle, as 8-bit color.
fn bin_color(i: usize) -> [u32; 3] {
    let c = |v: usize| ((v << 3) | 4) as u32;
    [c(i >> 10), c((i >> 5) & 31), c(i & 31)]
}

/// A picture's 256 colors (fewer when it has fewer), found by median cut,
/// and sorted dark to light, so a small bend of a pixel's number moves it
/// to a color of about the same brightness and a large one jumps; or,
/// unsorted, in the order median cut leaves its boxes, where neighbors
/// have little to do with each other.
/// Unused places hold black, as in an 8-bit BMP's table.
pub struct Palette {
    /// Always 256 entries.
    pub colors: Vec<[u8; 3]>,
    /// Each bin's nearest color.
    lookup: Vec<u8>,
}

impl Palette {
    /// The palette of a top-down RGB raster, sorted dark to light.
    pub fn of(raster: &[u8]) -> Palette {
        Palette::ordered(raster, true)
    }

    /// The palette of a top-down RGB raster, sorted or in the order found.
    pub fn ordered(raster: &[u8], sorted: bool) -> Palette {
        let mut counts = vec![0u32; BINS];
        for px in raster.chunks_exact(3) {
            let c = &mut counts[bin(px[0], px[1], px[2])];
            *c = c.saturating_add(1);
        }
        let used: Vec<usize> = (0..BINS).filter(|&i| counts[i] > 0).collect();
        let mut colors = median_cut(used, &counts);
        // Dark to light by integer luma; ties by the color itself.
        if sorted {
            colors.sort_by_key(|c| {
                (
                    299 * c[0] as u32 + 587 * c[1] as u32 + 114 * c[2] as u32,
                    *c,
                )
            });
        }
        let found = colors.len().max(1);
        colors.resize(256, [0, 0, 0]);
        // Each bin's nearest color among those found (ties: the first).
        let lookup = (0..BINS)
            .map(|i| {
                let m = bin_color(i);
                let mut best = (u32::MAX, 0u8);
                for (k, c) in colors[..found].iter().enumerate() {
                    let d = (0..3)
                        .map(|j| {
                            let e = m[j].abs_diff(c[j] as u32);
                            e * e
                        })
                        .sum::<u32>();
                    if d < best.0 {
                        best = (d, k as u8);
                    }
                }
                best.1
            })
            .collect();
        Palette { colors, lookup }
    }

    /// The number of the color nearest (r, g, b).
    pub fn index(&self, r: u8, g: u8, b: u8) -> u8 {
        self.lookup[bin(r, g, b)]
    }
}

/// Split the used bins into up to 256 boxes, each time the box holding the
/// most pixels (that can still be split) along its longest side, at the
/// pixel median; each box gives the mean color of its pixels.
fn median_cut(used: Vec<usize>, counts: &[u32]) -> Vec<[u8; 3]> {
    if used.is_empty() {
        return Vec::new();
    }
    let weight = |b: &[usize]| b.iter().map(|&i| counts[i] as u64).sum::<u64>();
    let mut boxes: Vec<(u64, Vec<usize>)> = vec![(weight(&used), used)];
    while boxes.len() < 256 {
        // The heaviest box with more than one bin; ties: the first.
        let Some(k) = boxes
            .iter()
            .enumerate()
            .filter(|(_, (_, b))| b.len() > 1)
            .max_by(|(i, a), (j, b)| a.0.cmp(&b.0).then(j.cmp(i)))
            .map(|(k, _)| k)
        else {
            break;
        };
        let (total, mut b) = boxes.swap_remove(k);
        // The longest side, in 5-bit steps; ties: red, then green.
        let side = |sh: u32| {
            let v = b.iter().map(|&i| (i >> sh) & 31);
            v.clone().max().unwrap_or(0) - v.min().unwrap_or(0)
        };
        let (r, g, bl) = (side(10), side(5), side(0));
        let sh = if r >= g && r >= bl {
            10
        } else if g >= bl {
            5
        } else {
            0
        };
        b.sort_by_key(|&i| ((i >> sh) & 31, i));
        // Cut where half the pixels lie before; both halves keep a bin.
        let mut seen = 0u64;
        let mut cut = 1;
        for (n, &i) in b.iter().enumerate() {
            seen += counts[i] as u64;
            if seen * 2 >= total {
                cut = n + 1;
                break;
            }
        }
        let cut = cut.clamp(1, b.len() - 1);
        let rest = b.split_off(cut);
        boxes.push((weight(&b), b));
        boxes.push((weight(&rest), rest));
    }
    boxes
        .iter()
        .map(|(w, b)| {
            let w = (*w).max(1);
            let mut sum = [0u64; 3];
            for &i in b {
                let c = bin_color(i);
                for j in 0..3 {
                    sum[j] += c[j] as u64 * counts[i] as u64;
                }
            }
            [(sum[0] / w) as u8, (sum[1] / w) as u8, (sum[2] / w) as u8]
        })
        .collect()
}

/// Map a window of the raster (`a..b` of `len` bytes) into a stream of
/// `n` bytes, by proportion, on whole frames: a region of the photo is the
/// same share of the file.
pub fn map_window(
    a: usize,
    b: usize,
    len: usize,
    n: usize,
    frame: usize,
) -> Option<(usize, usize)> {
    let down = |v: usize| v / frame * frame;
    let scale = |v: usize| (v as u128 * n as u128 / len.max(1) as u128) as usize;
    let end = down(n);
    let a = down(scale(a)).min(end);
    let b = down(scale(b)).min(end).max(a + frame);
    (b <= end).then_some((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 5 x 3 picture (5 pixels a row: 15 bytes, padded to 16).
    fn pic() -> Vec<u8> {
        (0..45).map(|i| (i * 5 + 1) as u8).collect()
    }

    #[test]
    fn names_read_back() {
        for s in [
            "normal",
            "planar",
            "bmp",
            "bmp+8bit",
            "bmp+nopad",
            "bmp+8bit+nopad",
            "bmp+8bit+unsorted",
            "bmp+8bit+unsorted+nopad",
        ] {
            assert_eq!(Layout::parse(s).unwrap().name(), s);
        }
        assert_eq!(
            Layout::parse("bmp+nopad+8bit").unwrap().name(),
            "bmp+8bit+nopad"
        );
        assert_eq!(
            Layout::parse("bmp+unsorted+8bit").unwrap().name(),
            "bmp+8bit+unsorted"
        );
        for bad in [
            "",
            "bmp+8bit+8bit",
            "planar+8bit",
            "normal+nopad",
            "tiff",
            "bmp+unsorted",
            "bmp+8bit+unsorted+unsorted",
        ] {
            assert!(Layout::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_layout_puts_the_bytes_back() {
        let p = pic();
        for s in ["normal", "planar", "bmp", "bmp+nopad"] {
            let l = Layout::parse(s).unwrap();
            let stream = l.forward(&p, 5, 3, None);
            assert_eq!(stream.len(), l.stream_len(5, 3), "{s}");
            let mut back = vec![0; p.len()];
            l.back(&stream, &mut back, 5, 3, None);
            assert_eq!(back, p, "{s}");
        }
    }

    #[test]
    fn bmp_is_bottom_up_bgr_and_padded() {
        let p = pic();
        let s = Layout::parse("bmp").unwrap().forward(&p, 5, 3, None);
        assert_eq!(s.len(), 48);
        // The file's first pixel is the picture's bottom-left, as B, G, R.
        assert_eq!(&s[..3], &[p[32], p[31], p[30]]);
        // A padding byte, then the middle row.
        assert_eq!(s[15], 0);
        assert_eq!(&s[16..19], &[p[17], p[16], p[15]]);
        let planar = Layout::Planar.forward(&p, 5, 3, None);
        assert_eq!((planar[0], planar[15], planar[30]), (p[0], p[1], p[2]));
    }

    #[test]
    fn the_palette_keeps_few_colors_exactly_and_sorts_them() {
        // Three colors, on bin middles so they come back exactly.
        let colors = [[204u8, 12, 44], [20, 28, 36], [252, 252, 252]];
        let p: Vec<u8> = (0..30).flat_map(|i| colors[i % 3]).collect();
        let pal = Palette::of(&p);
        assert_eq!(&pal.colors[..3], &[colors[1], colors[0], colors[2]]);
        assert_eq!(pal.colors[3], [0, 0, 0]);
        let l = Layout::parse("bmp+8bit").unwrap();
        let s = l.forward(&p, 5, 6, Some(&pal));
        assert_eq!(s.len(), 8 * 6);
        let mut back = vec![0; p.len()];
        l.back(&s, &mut back, 5, 6, Some(&pal));
        assert_eq!(back, p);
    }

    #[test]
    fn unsorted_keeps_the_colors_in_the_order_found() {
        let p: Vec<u8> = (0..60_000u32)
            .flat_map(|i| [(i % 251) as u8, (i / 7 % 241) as u8, (i / 61 % 239) as u8])
            .collect();
        let (sorted, found) = (Palette::of(&p), Palette::ordered(&p, false));
        assert_ne!(sorted.colors, found.colors);
        let (mut a, mut b) = (sorted.colors.clone(), found.colors.clone());
        a.sort();
        b.sort();
        assert_eq!(a, b, "the same colors, in another order");
        assert!(Layout::parse("bmp+8bit+unsorted").unwrap().unsorted());
        assert!(!Layout::parse("bmp+8bit").unwrap().unsorted());
    }

    #[test]
    fn a_photo_gets_256_colors() {
        let p: Vec<u8> = (0..300_000u32)
            .flat_map(|i| [(i % 251) as u8, (i / 7 % 241) as u8, (i / 61 % 239) as u8])
            .collect();
        let pal = Palette::of(&p);
        assert!(pal.colors.iter().filter(|c| **c != [0, 0, 0]).count() > 250);
        assert_eq!(Palette::of(&p).colors, pal.colors, "the same every time");
    }

    #[test]
    fn windows_map_by_share() {
        assert_eq!(map_window(0, 45, 45, 48, 1), Some((0, 48)));
        assert_eq!(map_window(15, 30, 45, 48, 2), Some((16, 32)));
        assert_eq!(map_window(0, 45, 45, 45, 3), Some((0, 45)));
    }
}
