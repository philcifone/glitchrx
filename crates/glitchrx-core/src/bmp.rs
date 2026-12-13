//! Windows bitmap files, `.bmp` (0.10.0), read and written by hand: the
//! format is a small header and the pixels, uncompressed.
//!
//! Written: 24-bit, bottom-up rows of B, G, R, each padded to a multiple
//! of 4 bytes, behind the 14-byte file header and the 40-byte
//! BITMAPINFOHEADER, as image editors save it. No color profile.
//!
//! Read: 1, 4 and 8 bits through a palette (4 and 8 also run-length
//! compressed, RLE4 and RLE8, as ImageMagick saves them), and 16, 24 and
//! 32 bits (with BI_BITFIELDS masks too), bottom-up or top-down, from a
//! BITMAPINFOHEADER or a later, longer header. Alpha is dropped. OS/2's
//! old header and JPEG or PNG inside are refused with a message.

use crate::error::{Error, Result};
use crate::raster::Raster;

fn bad(what: &str) -> Error {
    Error::Malformed(format!("bmp: {what}"))
}

fn u16_at(b: &[u8], at: usize) -> Result<u16> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| bad("the file is cut short"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| bad("the file is cut short"))
}

/// Whether the bytes start as a bitmap file does.
pub fn sniff(bytes: &[u8]) -> bool {
    bytes.len() >= 26 && bytes.starts_with(b"BM")
}

/// One channel of a BI_BITFIELDS (or 16-bit) pixel: its mask's shift and
/// width, scaled to 8 bits.
#[derive(Clone, Copy)]
struct Field {
    shift: u32,
    bits: u32,
}

impl Field {
    fn of(mask: u32) -> Field {
        if mask == 0 {
            return Field { shift: 0, bits: 0 };
        }
        let shift = mask.trailing_zeros();
        Field {
            shift,
            bits: (mask >> shift).trailing_ones(),
        }
    }

    fn get(self, px: u32) -> u8 {
        if self.bits == 0 {
            return 0;
        }
        let v = (px >> self.shift) & ((1u32 << self.bits) - 1);
        // Integer scaling to 0..255, rounded.
        let max = (1u32 << self.bits) - 1;
        ((v * 255 + max / 2) / max) as u8
    }
}

/// Decode a bitmap file to top-down RGB.
pub fn decode(bytes: &[u8]) -> Result<Raster> {
    if !sniff(bytes) {
        return Err(bad("not a bitmap file"));
    }
    let data_at = u32_at(bytes, 10)? as usize;
    let header = u32_at(bytes, 14)? as usize;
    if header < 40 {
        return Err(Error::Unsupported(
            "bmp: OS/2 bitmaps (the 12-byte header) are not supported".into(),
        ));
    }
    let width = u32_at(bytes, 18)? as i32;
    let height = u32_at(bytes, 22)? as i32;
    let bpp = u16_at(bytes, 28)?;
    let compression = u32_at(bytes, 30)?;
    let colors_used = u32_at(bytes, 46)? as usize;
    if width <= 0 || height == 0 || height == i32::MIN {
        return Err(bad("the size is not a picture's"));
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    let top_down = height < 0;
    crate::codec::check_pixels(w, h)?;

    // The color masks: after a 40-byte header for BI_BITFIELDS, inside a
    // longer one.
    let masks = match compression {
        0 => None,
        1 | 2 => None, // run-length, below
        3 | 6 => Some([u32_at(bytes, 54)?, u32_at(bytes, 58)?, u32_at(bytes, 62)?]),
        other => {
            return Err(Error::Unsupported(format!(
                "bmp: compression {other} (JPEG or PNG inside) is not supported"
            )));
        }
    };
    let fields = match (masks, bpp) {
        (Some(m), _) => Some(m.map(Field::of)),
        (None, 16) => Some([0x7C00, 0x03E0, 0x001F].map(Field::of)),
        _ => None,
    };

    // The palette, for 1, 4 and 8 bits: B, G, R and a spare byte each.
    let palette: Vec<[u8; 3]> = if bpp <= 8 {
        let n = if colors_used == 0 {
            1usize << bpp
        } else {
            colors_used.min(256)
        };
        let at = 14 + header;
        (0..n)
            .map(|i| {
                let p = bytes
                    .get(at + i * 4..at + i * 4 + 3)
                    .ok_or_else(|| bad("the palette is cut short"))?;
                Ok([p[2], p[1], p[0]])
            })
            .collect::<Result<_>>()?
    } else {
        Vec::new()
    };

    if compression == 1 || compression == 2 {
        let want = if compression == 1 { 8 } else { 4 };
        if bpp != want || top_down {
            return Err(bad("a run-length bitmap that is not as its kind says"));
        }
        let data = bytes
            .get(data_at..)
            .ok_or_else(|| bad("the pixels are cut short"))?;
        let indices = unrun(data, w, h, bpp == 4)?;
        let mut out = vec![0u8; w * h * 3];
        for (px, &i) in out.chunks_exact_mut(3).zip(&indices) {
            px.copy_from_slice(&palette.get(i as usize).copied().unwrap_or([0, 0, 0]));
        }
        return Ok(Raster::new(w, h, out));
    }

    let stride = (w * bpp as usize).div_ceil(32) * 4;
    let need = stride.checked_mul(h).ok_or_else(|| bad("too large"))?;
    let pixels = bytes
        .get(data_at..)
        .filter(|p| p.len() >= need)
        .ok_or_else(|| bad("the pixels are cut short"))?;
    let mut out = vec![0u8; w * h * 3];
    for y in 0..h {
        // Rows are stored bottom-up unless the height is negative.
        let src = &pixels[(if top_down { y } else { h - 1 - y }) * stride..][..stride];
        let dst = &mut out[y * w * 3..(y + 1) * w * 3];
        for (x, px) in dst.chunks_exact_mut(3).enumerate() {
            let rgb = match bpp {
                1 | 4 | 8 => {
                    let bit = x * bpp as usize;
                    let byte = src[bit / 8];
                    let i = (byte >> (8 - bpp as usize - bit % 8)) & ((1u16 << bpp) - 1) as u8;
                    palette.get(i as usize).copied().unwrap_or([0, 0, 0])
                }
                24 => [src[x * 3 + 2], src[x * 3 + 1], src[x * 3]],
                16 | 32 => {
                    let v = if bpp == 16 {
                        u16::from_le_bytes([src[x * 2], src[x * 2 + 1]]) as u32
                    } else {
                        u32::from_le_bytes([
                            src[x * 4],
                            src[x * 4 + 1],
                            src[x * 4 + 2],
                            src[x * 4 + 3],
                        ])
                    };
                    match fields {
                        Some([r, g, b]) => [r.get(v), g.get(v), b.get(v)],
                        // 32-bit BI_RGB: B, G, R and a spare byte.
                        None => [(v >> 16) as u8, (v >> 8) as u8, v as u8],
                    }
                }
                other => {
                    return Err(Error::Unsupported(format!("bmp: {other} bits a pixel")));
                }
            };
            px.copy_from_slice(&rgb);
        }
    }
    Ok(Raster::new(w, h, out))
}

/// Undo RLE8 (or, with `four`, RLE4): palette numbers, top-down. A run
/// is a count and a value (RLE4: two numbers taking turns); a count of 0
/// starts an escape: 0 ends the row, 1 the picture, 2 skips ahead (right,
/// up), and more is that many numbers as they are, padded to 2 bytes.
/// Pixels never drawn take number 0.
fn unrun(data: &[u8], w: usize, h: usize, four: bool) -> Result<Vec<u8>> {
    let mut out = vec![0u8; w * h];
    // (x, y) with y counted from the bottom row, as the file does.
    let (mut x, mut y) = (0usize, 0usize);
    let mut put = |x: usize, y: usize, v: u8| {
        if x < w && y < h {
            out[(h - 1 - y) * w + x] = v;
        }
    };
    let mut i = 0;
    let byte = |i: usize| {
        data.get(i)
            .copied()
            .ok_or_else(|| bad("the pixels are cut short"))
    };
    while y < h {
        let (n, v) = (byte(i)? as usize, byte(i + 1)?);
        i += 2;
        if n > 0 {
            for k in 0..n {
                let v = if four {
                    if k % 2 == 0 { v >> 4 } else { v & 15 }
                } else {
                    v
                };
                put(x, y, v);
                x += 1;
            }
            continue;
        }
        match v {
            0 => {
                x = 0;
                y += 1;
            }
            1 => break,
            2 => {
                x += byte(i)? as usize;
                y += byte(i + 1)? as usize;
                i += 2;
            }
            n => {
                let n = n as usize;
                let len = if four { n.div_ceil(2) } else { n };
                for k in 0..n {
                    let b = byte(i + if four { k / 2 } else { k })?;
                    let v = if four {
                        if k % 2 == 0 { b >> 4 } else { b & 15 }
                    } else {
                        b
                    };
                    put(x, y, v);
                    x += 1;
                }
                i += len.div_ceil(2) * 2;
            }
        }
    }
    Ok(out)
}

/// Encode a raster as a 24-bit bitmap file.
pub fn encode(raster: &Raster) -> Result<Vec<u8>> {
    let (w, h) = (raster.width, raster.height);
    let stride = (w * 3).div_ceil(4) * 4;
    let size = stride
        .checked_mul(h)
        .filter(|&n| n + 54 <= u32::MAX as usize)
        .ok_or_else(|| Error::Unsupported("bmp: too large for a bitmap file".into()))?;
    let mut out = Vec::with_capacity(54 + size);
    // The file header.
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + size) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER.
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes()); // 72 dpi, in pixels a meter
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&[0; 8]); // colors used, important
    for y in (0..h).rev() {
        let row = &raster.bytes[y * w * 3..(y + 1) * w * 3];
        for px in row.chunks_exact(3) {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        out.resize(out.len() + stride - w * 3, 0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic() -> Raster {
        Raster::new(5, 3, (0..45).map(|i| (i * 5 + 1) as u8).collect())
    }

    #[test]
    fn a_written_bitmap_reads_back() {
        let p = pic();
        let file = encode(&p).unwrap();
        assert_eq!(file.len(), 54 + 16 * 3);
        assert!(sniff(&file));
        assert_eq!(decode(&file).unwrap(), p);
    }

    #[test]
    fn palette_and_top_down_bitmaps_read() {
        // An 8-bit, top-down 2 x 2 bitmap of palette entries 0, 1, 2, 1.
        let mut f = encode(&Raster::new(1, 1, vec![0, 0, 0])).unwrap();
        f.truncate(54);
        f[10..14].copy_from_slice(&(54u32 + 12).to_le_bytes());
        f[18..22].copy_from_slice(&2i32.to_le_bytes());
        f[22..26].copy_from_slice(&(-2i32).to_le_bytes());
        f[28..30].copy_from_slice(&8u16.to_le_bytes());
        f[46..50].copy_from_slice(&3u32.to_le_bytes());
        // The palette (B, G, R, 0): red, green, blue.
        f.extend_from_slice(&[0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0]);
        f.extend_from_slice(&[0, 1, 0, 0, 2, 1, 0, 0]);
        let r = decode(&f).unwrap();
        assert_eq!(r.bytes, [255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 0]);
    }

    #[test]
    fn run_length_bitmaps_read() {
        // RLE8, 3 x 2 of palette entries: bottom row 1 1 2, top row 0 2 1.
        let mut f = encode(&Raster::new(1, 1, vec![0, 0, 0])).unwrap();
        f.truncate(54);
        f[10..14].copy_from_slice(&(54u32 + 12).to_le_bytes());
        f[18..22].copy_from_slice(&3i32.to_le_bytes());
        f[22..26].copy_from_slice(&2i32.to_le_bytes());
        f[28..30].copy_from_slice(&8u16.to_le_bytes());
        f[30..34].copy_from_slice(&1u32.to_le_bytes());
        f[46..50].copy_from_slice(&3u32.to_le_bytes());
        f.extend_from_slice(&[0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0]);
        // A run of two 1s, a 2, end of row; then 0, 2, 1 as they are
        // (padded), end of picture.
        f.extend_from_slice(&[2, 1, 1, 2, 0, 0, 0, 3, 0, 2, 1, 0, 0, 1]);
        let r = decode(&f).unwrap();
        let (red, green, blue) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
        let want: Vec<u8> = [red, blue, green, green, green, blue].concat();
        assert_eq!(r.bytes, want);
    }

    #[test]
    fn odd_and_cut_files_are_refused() {
        let mut f = encode(&pic()).unwrap();
        f[30] = 4;
        assert!(decode(&f).is_err());
        let f = encode(&pic()).unwrap();
        assert!(decode(&f[..60]).is_err());
        assert!(decode(b"BM").is_err());
    }
}
