//! Raw photos (0.7.0, SPEC D-98): Fujifilm RAF, Canon CR2 and DNG in, DNG
//! out, through photoRx's shared crate `rx-raw` (photoRx D-48, D-60).
//!
//! rx-raw does the hard part: it decodes the sensor data (through rawler,
//! the library behind dnglab), demosaics it, and develops it into a 16-bit
//! sRGB picture, upright, in exactly the layout of a [`Raster16`]. A raw is
//! therefore always a 16-bit photo here (D-97): its 8-bit picture is made
//! from the 16 bits, as a 16-bit TIFF's is.
//!
//! **The same bytes everywhere.** rx-raw's developing uses only basic float
//! operations and its own `pow`, and rawler is pinned exactly, so a raw and
//! its settings give the same picture on every machine (checked on x86-64;
//! not yet on ARM). The look belongs to rx-raw: a raw looks the same in
//! photoRx and glitchRx.
//!
//! **Settings.** How a raw is developed (white balance, exposure,
//! highlights, shadows) is rx-raw's [`Develop`], kept in a setlist as its
//! `[develop]` table. glitchRx has no controls for it (D-98 option A): a
//! raw opens as shot, and a table that comes in a setlist is honored.
//!
//! What lives here without the `raw` feature: recognizing the three kinds
//! by their bytes, so a raw is refused with a clear message (and never
//! read as the small TIFF preview some of them start with).

use crate::codec::Format;
#[cfg(feature = "raw")]
use crate::error::{Error, Result};
#[cfg(feature = "raw")]
use crate::raster::{Picture, Raster, Raster16, reduce};

#[cfg(feature = "raw")]
pub use rx_raw::Develop;

/// Which raw `bytes` hold, if any, from their first bytes: a RAF by its
/// header, a CR2 by the mark Canon puts after its TIFF header, a DNG by
/// the `DNGVersion` tag in its first directory.
pub fn sniff(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"FUJIFILMCCD-RAW") {
        return Some(Format::Raf);
    }
    let le = match bytes.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    if bytes.get(8..10) == Some(b"CR") {
        return Some(Format::Cr2);
    }
    let u16_at = |i: usize| -> Option<u16> {
        let b = bytes.get(i..i + 2)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let b = bytes.get(4..8)?;
    let ifd = if le {
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    } else {
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    } as usize;
    let n = u16_at(ifd)? as usize;
    // DNGVersion, 50706: always in the first directory of a DNG.
    (0..n.min(512))
        .any(|k| u16_at(ifd + 2 + k * 12) == Some(0xC612))
        .then_some(Format::Dng)
}

/// The settings a raw develops with when a setlist has no `[develop]`
/// table: as shot, by rx-raw's first developing (a missing table has
/// meant exactly that since photoRx 0.7.0).
#[cfg(feature = "raw")]
pub fn as_shot() -> Develop {
    Develop {
        version: 1,
        ..Develop::default()
    }
}

/// `settings` as a setlist keeps them: none when they are what a missing
/// table means, so a raw left as shot writes nothing (as photoRx does).
#[cfg(feature = "raw")]
pub fn kept(settings: Develop) -> Option<Develop> {
    (settings != as_shot()).then_some(settings)
}

/// A short description of settings for the status bar and `--info`,
/// such as "4800 K, tint +6, +0.7 EV, highlights 60"; "as shot" when
/// nothing is changed.
#[cfg(feature = "raw")]
pub fn describe(d: &Develop) -> String {
    let mut parts = Vec::new();
    if let Some(t) = d.temperature {
        parts.push(format!("{t:.0} K"));
    }
    if let Some(t) = d.tint {
        parts.push(format!("tint {t:+.0}"));
    }
    if d.exposure != 0.0 {
        parts.push(format!("{:+.1} EV", d.exposure));
    }
    if d.highlights != 0.0 {
        parts.push(format!("highlights {:.0}", d.highlights));
    }
    if d.shadows != 0.0 {
        parts.push(format!("shadows {:.0}", d.shadows));
    }
    if parts.is_empty() {
        "as shot".into()
    } else {
        parts.join(", ")
    }
}

#[cfg(feature = "raw")]
fn err(e: rx_raw::Error) -> Error {
    Error::Malformed(e.0)
}

/// Only one raw is decoded at a time: decoding peaks near 0.9 GB for a 26
/// MP RAF, so two at once on a small server (prod runs under 3 GB) could
/// run it out of memory. A second caller waits its turn.
#[cfg(feature = "raw")]
static DECODING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Size, camera and orientation, from the file's header (tens of
/// milliseconds), with the size checked against `MAX_PIXELS`.
#[cfg(feature = "raw")]
pub fn probe(bytes: &[u8]) -> Result<rx_raw::Info> {
    let info = rx_raw::probe(bytes).map_err(err)?;
    crate::codec::check_pixels(info.width, info.height)?;
    Ok(info)
}

/// Develop a raw at full size with `settings`: its 16 bits, upright, and
/// the EXIF orientation rx-raw applied.
#[cfg(feature = "raw")]
pub fn develop(bytes: &[u8], settings: &Develop) -> Result<(Raster16, u8)> {
    settings.check().map_err(err)?;
    let info = probe(bytes)?;
    let picture = {
        let _one = DECODING.lock().unwrap_or_else(|e| e.into_inner());
        rx_raw::develop(bytes, settings).map_err(err)?
    };
    let wide = Raster::from_samples(picture.width, picture.height, picture.samples);
    Ok((wide, info.orientation.min(8) as u8))
}

/// A small picture for the file browser: the JPEG the camera stored
/// inside (no developing, tens of milliseconds), or, when there is none
/// or it is too small for `max`, the raw developed small.
#[cfg(feature = "raw")]
pub fn thumbnail(bytes: &[u8], max: (usize, usize)) -> Result<Raster> {
    if let Some(p) = rx_raw::preview(bytes).map_err(err)?
        && (p.width >= max.0 || p.height >= max.1)
    {
        return Ok(Raster::new(p.width, p.height, p.rgb).downscale(max.0, max.1));
    }
    probe(bytes)?;
    let picture = {
        let _one = DECODING.lock().unwrap_or_else(|e| e.into_inner());
        let sensor = rx_raw::Sensor::decode(bytes).map_err(err)?;
        sensor
            .render(&as_shot(), Some(max.0.max(max.1)))
            .map_err(err)?
    };
    let narrow = picture.samples.iter().map(|&v| reduce(v)).collect();
    Ok(Raster::new(picture.width, picture.height, narrow).downscale(max.0, max.1))
}

/// Whether a DNG export of a raw is a straight conversion (a raw DNG of
/// the sensor's data) rather than a render (D-98 (3), photoRx's D-63): the
/// setlist changes nothing in the picture. No jams, no crop, no work size,
/// and the raw as shot.
#[cfg(feature = "raw")]
pub fn leaves_as_is(recipe: &crate::Recipe) -> bool {
    recipe.steps.is_empty()
        && recipe.crop.is_none()
        && recipe.work_size.is_none()
        && recipe.develop.is_none_or(|d| d.is_as_shot())
}

/// The `software` a DNG names (`glitchRx 0.7.0`).
#[cfg(feature = "raw")]
fn software() -> String {
    format!("glitchRx {}", env!("CARGO_PKG_VERSION"))
}

/// A raw rewritten as a raw DNG (D-98 (3)): a RAF's or CR2's sensor data,
/// lossless, with the camera's metadata; a DNG as its own bytes. The
/// location is removed either way (D-98 (4)).
#[cfg(feature = "raw")]
pub fn raw_dng(bytes: &[u8], file_name: &str) -> Result<Vec<u8>> {
    let dng = match crate::codec::Format::sniff(bytes) {
        Some(Format::Dng) => bytes.to_vec(),
        Some(Format::Raf | Format::Cr2) => {
            let mut dng = rx_raw::dng::from_raw(bytes, file_name, &software()).map_err(err)?;
            // rawler stamps the time of conversion: blank it, so the same
            // raw gives the same DNG (D-25).
            crate::meta::blank_write_time(&mut dng)?;
            dng
        }
        _ => {
            return Err(Error::Unsupported(
                "a raw DNG is made from a raw photo".into(),
            ));
        }
    };
    crate::meta::remove_location(&dng)
}

/// A finished picture as a linear DNG (D-98 (3)): 16 bits (an 8-bit one
/// widened), its sRGB curve undone, in sRGB, so Lightroom or darktable
/// can take it further. A picture in another color space (`icc`) is
/// converted to sRGB first. With `source`, the raw it came from, the
/// camera, lens and date are copied from it; the location never is (D-98
/// (4)).
#[cfg(feature = "raw")]
pub fn linear_dng(picture: &Picture, icc: Option<&[u8]>, source: Option<&[u8]>) -> Result<Vec<u8>> {
    let (width, height) = picture.size();
    let mut samples: Vec<u16> = match picture {
        Picture::Eight(r) => r.bytes.iter().map(|&v| v as u16 * 257).collect(),
        Picture::Sixteen(r) => r.bytes.clone(),
    };
    if let Some(icc) = icc {
        to_srgb16(&mut samples, icc)?;
    }
    let p = rx_raw::Picture {
        width,
        height,
        samples,
    };
    // Only a raw lends its metadata: rx-raw reads it as a raw.
    let source = source.filter(|s| sniff(s).is_some());
    let dng = rx_raw::dng::linear(&p, source, &software()).map_err(err)?;
    crate::meta::remove_location(&dng)
}

/// 16-bit RGB in the color space of an ICC profile, converted to sRGB in
/// place (colors outside sRGB are clipped to its edge), as photoRx does.
#[cfg(feature = "raw")]
fn to_srgb16(samples: &mut [u16], icc: &[u8]) -> Result<()> {
    let bad =
        |e: &dyn std::fmt::Display| Error::Unsupported(format!("the photo's color profile: {e}"));
    let from = moxcms::ColorProfile::new_from_slice(icc).map_err(|e| bad(&e))?;
    let to = moxcms::ColorProfile::new_srgb();
    let t = from
        .create_transform_16bit(
            moxcms::Layout::Rgb,
            &to,
            moxcms::Layout::Rgb,
            moxcms::TransformOptions::default(),
        )
        .map_err(|e| bad(&e))?;
    let input = samples.to_vec();
    t.transform(&input, samples).map_err(|e| bad(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raws_are_known_by_their_bytes() {
        assert_eq!(sniff(b"FUJIFILMCCD-RAW 0201FF159504"), Some(Format::Raf));
        let mut cr2 = b"II*\0\x10\0\0\0CR\x02\0".to_vec();
        cr2.resize(64, 0);
        assert_eq!(sniff(&cr2), Some(Format::Cr2));
        // A little-endian TIFF whose first directory holds DNGVersion.
        let mut dng = b"II*\0\x08\0\0\0".to_vec();
        dng.extend_from_slice(&1u16.to_le_bytes());
        dng.extend_from_slice(&0xC612u16.to_le_bytes());
        dng.extend_from_slice(&[1, 0, 4, 0, 0, 0, 1, 4, 0, 0, 0, 0, 0, 0]);
        assert_eq!(sniff(&dng), Some(Format::Dng));
        // An ordinary TIFF is not a raw.
        let tiff = crate::codec::encode(&crate::Raster::new(2, 2, vec![0; 12]), Format::Tiff, None)
            .unwrap();
        assert_eq!(sniff(&tiff), None);
        assert_eq!(sniff(b"\xFF\xD8\xFF"), None);
        assert_eq!(sniff(b"II"), None);
    }

    #[cfg(feature = "raw")]
    #[test]
    fn settings_as_shot_are_not_kept() {
        assert_eq!(kept(as_shot()), None);
        let d = Develop {
            exposure: 0.7,
            ..as_shot()
        };
        assert_eq!(kept(d), Some(d));
        assert_eq!(describe(&as_shot()), "as shot");
        let d = Develop {
            temperature: Some(4800.0),
            tint: Some(6.0),
            exposure: 0.7,
            highlights: 60.0,
            ..as_shot()
        };
        assert_eq!(describe(&d), "4800 K, tint +6, +0.7 EV, highlights 60");
    }
}
