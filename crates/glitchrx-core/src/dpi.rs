//! A print size in an exported file: its **dpi**, dots per inch, which with
//! the size in pixels tells a printer or a layout program how large to
//! print it. It changes no pixel.
//!
//! Each format has its own place for it, and it is put into the finished
//! file, so the encoders need not know:
//!
//! - JPEG: the JFIF header every JPEG starts with (a whole number);
//! - PNG: a `pHYs` chunk, in dots per meter;
//! - TIFF: the resolution tags of the first picture.
//!
//! WebP, AVIF, DNG and BMP exports carry none: people print from the others.

use crate::codec::Format;
use crate::meta::Tiff;

/// An exported file with its dpi set. A format without a place for it, or
/// a file not laid out as expected, comes back as it was, as in
/// [`crate::exif`]: the export matters more than its label.
pub fn set(mut bytes: Vec<u8>, format: Format, dpi: f64) -> Vec<u8> {
    match format {
        Format::Jpeg => {
            set_jpeg(&mut bytes, dpi);
        }
        Format::Png => return with_png(&bytes, dpi).unwrap_or(bytes),
        Format::Tiff => {
            set_tiff(&mut bytes, dpi);
        }
        _ => {}
    }
    bytes
}

/// The start marker, then an APP0 segment: length, `JFIF\0`, version, unit
/// (1 for inches), dots across, dots down.
fn set_jpeg(b: &mut Vec<u8>, dpi: f64) -> Option<()> {
    let n = (dpi.round().clamp(1.0, 65_535.0) as u16).to_be_bytes();
    let density = [1, n[0], n[1], n[0], n[1]];
    if b.get(..4)? == [0xFF, 0xD8, 0xFF, 0xE0] && b.get(6..11)? == b"JFIF\0" {
        b.get_mut(13..18)?.copy_from_slice(&density);
    } else if b.starts_with(&[0xFF, 0xD8]) {
        let mut head = vec![0xFF, 0xE0, 0, 16];
        head.extend_from_slice(b"JFIF\0\x01\x02");
        head.extend_from_slice(&density);
        head.extend_from_slice(&[0, 0]); // no thumbnail
        b.splice(2..2, head);
    }
    Some(())
}

/// A `pHYs` chunk right after the header chunk.
fn with_png(b: &[u8], dpi: f64) -> Option<Vec<u8>> {
    const HEADER_END: usize = 8 + 25; // signature; length, type, 13 bytes, CRC
    if b.get(12..16)? != b"IHDR" || b.len() < HEADER_END {
        return None;
    }
    let per_meter = ((dpi / 0.0254).round() as u32).to_be_bytes();
    let mut chunk = b"pHYs".to_vec();
    chunk.extend_from_slice(&per_meter);
    chunk.extend_from_slice(&per_meter);
    chunk.push(1); // the unit is the meter
    let mut out = Vec::with_capacity(b.len() + 21);
    out.extend_from_slice(&b[..HEADER_END]);
    out.extend_from_slice(&9u32.to_be_bytes());
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&crc32fast::hash(&chunk).to_be_bytes());
    out.extend_from_slice(&b[HEADER_END..]);
    Some(out)
}

/// The three tags are always there (the encoders write "1 to 1, no unit"),
/// so their values are changed where they are.
fn set_tiff(b: &mut [u8], dpi: f64) -> Option<()> {
    const X: u16 = 282;
    const Y: u16 = 283;
    const UNIT: u16 = 296;
    let little = b.starts_with(b"II");
    let r = Tiff::of(b)?;
    let first = r.u32(b, 4)? as usize;
    let entry = |tag: u16| {
        let mut entries = (0..r.count(b, first)?).map(|i| first + 2 + i * 12);
        entries.find(|&at| r.u16(b, at) == Some(tag))
    };
    let (x, y, unit) = (entry(X)?, entry(Y)?, entry(UNIT)?);
    let (x, y) = (r.u32(b, x + 8)? as usize, r.u32(b, y + 8)? as usize);
    let put = |b: &mut [u8], at: usize, v: u32| {
        let v = if little {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        };
        b.get_mut(at..at + 4).map(|to| to.copy_from_slice(&v))
    };
    for at in [x, y] {
        put(b, at, (dpi * 100.0).round() as u32)?;
        put(b, at + 4, 100)?;
    }
    let inch = if little { [2, 0] } else { [0, 2] };
    b.get_mut(unit + 8..unit + 10)?.copy_from_slice(&inch);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{decode, encode};
    use crate::raster::Raster;

    #[test]
    fn it_is_in_the_file_and_the_picture_is_the_same() {
        let pic = Raster::new(9, 7, (0..9 * 7 * 3).map(|i| i as u8).collect());
        for format in [Format::Jpeg, Format::Png, Format::Tiff] {
            let plain = encode(&pic, format, None).unwrap();
            let out = set(plain.clone(), format, 300.0);
            assert_ne!(out, plain, "{format}");
            let same = decode(&out).unwrap().raster == decode(&plain).unwrap().raster;
            assert!(same, "{format}");
        }
        let jpeg = set(
            encode(&pic, Format::Jpeg, None).unwrap(),
            Format::Jpeg,
            300.0,
        );
        assert_eq!(&jpeg[13..18], &[1, 1, 44, 1, 44]);
        let png = set(encode(&pic, Format::Png, None).unwrap(), Format::Png, 300.0);
        assert_eq!(&png[37..41], b"pHYs");
        assert_eq!(png[41..45], 11_811u32.to_be_bytes());
        // Files that are not what they say are left alone.
        for format in [Format::Jpeg, Format::Png, Format::Tiff, Format::Webp] {
            assert_eq!(set(b"II*\0what".to_vec(), format, 300.0), b"II*\0what");
        }
    }
}
