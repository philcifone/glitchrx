//! Image files in and out: decode JPEG, PNG, TIFF, BMP or a raw photo (RAF,
//! CR2, DNG; see [`crate::raw`]) to a [`Raster`], encode a raster as TIFF,
//! PNG, JPEG, WebP, AVIF or BMP (DNG through [`crate::raw`]).
//!
//! Decoding applies the EXIF orientation (so the raster is upright) and
//! keeps the ICC color profile, which is written into the output so the
//! colors match the original in Photoshop and other color-managed apps.

use std::borrow::Cow;
use std::fmt;
use std::io::Cursor;

use crate::error::{Error, Result};
use crate::raster::{Raster, Raster16, Sample, reduce};
use crate::turbo::{self, EncodeOptions, PixelFormat, Scale, Subsampling};

/// File formats glitchrx reads or writes: TIFF, PNG and JPEG both ways,
/// WebP and AVIF out only, the raws (RAF, CR2) in only, DNG both ways
/// (0.7.0, D-98; in and out need the `raw` feature).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Tiff,
    Png,
    Jpeg,
    Webp,
    Avif,
    Raf,
    Cr2,
    Dng,
    /// Windows bitmap (0.10.0), both ways: see [`crate::bmp`].
    Bmp,
}

/// Whether this build reads and writes raws (the `raw` feature).
const RAW: bool = cfg!(feature = "raw");

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Tiff => "tiff",
            Format::Png => "png",
            Format::Jpeg => "jpeg",
            Format::Webp => "webp",
            Format::Avif => "avif",
            Format::Raf => "raf",
            Format::Cr2 => "cr2",
            Format::Dng => "dng",
            Format::Bmp => "bmp",
        }
    }

    /// Preferred file extension.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Tiff => "tif",
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Webp => "webp",
            Format::Avif => "avif",
            Format::Raf => "raf",
            Format::Cr2 => "cr2",
            Format::Dng => "dng",
            Format::Bmp => "bmp",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Format::Tiff => "image/tiff",
            Format::Png => "image/png",
            Format::Jpeg => "image/jpeg",
            Format::Webp => "image/webp",
            Format::Avif => "image/avif",
            Format::Raf => "image/x-fuji-raf",
            Format::Cr2 => "image/x-canon-cr2",
            Format::Dng => "image/x-adobe-dng",
            Format::Bmp => "image/bmp",
        }
    }

    /// `tiff`, `tif`, `png`, `jpeg`, `jpg`, `webp`, `avif`, `raf`, `cr2`,
    /// `dng`, `bmp` (any case).
    pub fn parse(s: &str) -> Option<Format> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tiff" | "tif" => Some(Format::Tiff),
            "png" => Some(Format::Png),
            "jpeg" | "jpg" | "jpe" | "jfif" => Some(Format::Jpeg),
            "webp" => Some(Format::Webp),
            "avif" => Some(Format::Avif),
            "raf" => Some(Format::Raf),
            "cr2" => Some(Format::Cr2),
            "dng" => Some(Format::Dng),
            "bmp" | "dib" => Some(Format::Bmp),
            _ => None,
        }
    }

    /// Whether glitchrx can open files of this format (WebP and AVIF are
    /// export only; the raws need the `raw` feature).
    pub fn readable(self) -> bool {
        match self {
            Format::Tiff | Format::Png | Format::Jpeg | Format::Bmp => true,
            Format::Webp | Format::Avif => false,
            Format::Raf | Format::Cr2 | Format::Dng => RAW,
        }
    }

    /// Whether glitchrx can write files of this format (RAF and CR2 are
    /// read only; DNG needs the `raw` feature).
    pub fn writable(self) -> bool {
        match self {
            Format::Raf | Format::Cr2 => false,
            Format::Dng => RAW,
            _ => true,
        }
    }

    /// A camera's raw file: RAF, CR2 or DNG.
    pub fn is_raw(self) -> bool {
        matches!(self, Format::Raf | Format::Cr2 | Format::Dng)
    }

    /// Whether some detail is thrown away when encoding with `settings`.
    pub fn lossy(self, settings: &EncodeSettings) -> bool {
        match self {
            Format::Tiff | Format::Png | Format::Bmp | Format::Raf | Format::Cr2 | Format::Dng => {
                false
            }
            Format::Webp => !settings.lossless,
            Format::Jpeg | Format::Avif => true,
        }
    }

    /// Recognise a file glitchrx can open by its first bytes. A raw comes
    /// before TIFF: CR2 and DNG are TIFF inside.
    pub fn sniff(bytes: &[u8]) -> Option<Format> {
        if let Some(raw) = crate::raw::sniff(bytes) {
            Some(raw)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            Some(Format::Jpeg)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Format::Png)
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            Some(Format::Tiff)
        } else if crate::bmp::sniff(bytes) {
            Some(Format::Bmp)
        } else {
            None
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A decoded image, upright, with what we keep from its file.
#[derive(Debug, Clone)]
pub struct Image {
    /// The picture at 8 bits: for a 16-bit file, rounded exactly as every
    /// version before 0.6.0 did, so an 8-bit setlist sees what it always
    /// saw.
    pub raster: Raster,
    /// The picture at full 16 bits, when the file has them (16-bit TIFF
    /// and PNG, and every raw); a 16-bit setlist runs on this (D-97).
    pub wide: Option<Raster16>,
    pub icc: Option<Vec<u8>>,
    /// The format it was decoded from.
    pub format: Format,
    /// The EXIF orientation that was applied (1 = none).
    pub orientation: u8,
}

impl Image {
    /// The depth a new setlist on this photo takes (D-97): 16 for a 16-bit
    /// TIFF or PNG or a raw, else 8.
    pub fn depth(&self) -> crate::raster::Depth {
        if self.wide.is_some() {
            crate::raster::Depth::Sixteen
        } else {
            crate::raster::Depth::Eight
        }
    }
}

/// The most pixels a picture may have: 200 megapixels, about 600 MB once
/// decoded. A file's header says how large it is, and a few megabytes of
/// near-blank data can claim 65,000 pixels a side (13 GB decoded): a
/// "decompression bomb". Checking the header before decoding refuses one
/// before any memory is spent on it. Medium-format cameras make about 100
/// megapixels, so real photos fit with room to spare.
///
/// The fuzzer's build stops far lower, or it would spend its time (and hit
/// its memory limit) on large pictures that are fine.
pub const MAX_PIXELS: usize = if cfg!(fuzzing) {
    2_000_000
} else {
    200_000_000
};

/// Refuse a picture larger than [`MAX_PIXELS`], from its header's size.
pub(crate) fn check_pixels(w: usize, h: usize) -> Result<()> {
    if w.saturating_mul(h) > MAX_PIXELS {
        return Err(Error::Unsupported(format!(
            "this picture is {w}x{h}, {} megapixels; the most it can open is {} megapixels",
            w.saturating_mul(h) / 1_000_000,
            MAX_PIXELS / 1_000_000
        )));
    }
    Ok(())
}

/// Decode a JPEG, PNG or TIFF file, or develop a raw as shot.
pub fn decode(bytes: &[u8]) -> Result<Image> {
    decode_scaled(bytes, None)
}

/// Decode a photo as [`decode`] does, a raw developed with `settings` (a
/// setlist's `[develop]` table; see [`crate::raw`]). Other photos ignore
/// them.
#[cfg(feature = "raw")]
pub fn decode_developed(bytes: &[u8], settings: &crate::raw::Develop) -> Result<Image> {
    match Format::sniff(bytes) {
        Some(format) if format.is_raw() => {
            let (wide, orientation) = crate::raw::develop(bytes, settings)?;
            let narrow = wide.bytes.iter().map(|&v| reduce(v)).collect();
            Ok(Image {
                raster: Raster::new(wide.width, wide.height, narrow),
                wide: Some(wide),
                icc: None,
                format,
                orientation,
            })
        }
        _ => decode(bytes),
    }
}

/// Decode, shrinking to fit `max` (width, height) after orientation. JPEGs
/// are scaled inside the decoder, which is several times faster than a full
/// decode; a raw gives the picture the camera stored inside it; other
/// formats are decoded fully and then downscaled.
pub fn decode_scaled(bytes: &[u8], max: Option<(usize, usize)>) -> Result<Image> {
    let format = Format::sniff(bytes).ok_or(Error::UnknownFormat)?;
    if format.is_raw() {
        return decode_raw(bytes, format, max);
    }
    let ((raster, wide), icc, orientation) = match format {
        Format::Jpeg => {
            let (r, icc, o) = decode_jpeg(bytes, max)?;
            ((r, None), icc, o)
        }
        Format::Png => decode_png(bytes)?,
        Format::Tiff => decode_tiff(bytes)?,
        Format::Bmp => ((crate::bmp::decode(bytes)?, None), None, 1),
        // sniff only names formats it can read; raws are handled above.
        Format::Webp | Format::Avif | Format::Raf | Format::Cr2 | Format::Dng => {
            return Err(Error::UnknownFormat);
        }
    };
    let mut raster = raster.orient(orientation);
    let mut wide = wide.map(|w| w.orient(orientation));
    if let Some((w, h)) = max {
        raster = raster.downscale(w, h);
        wide = wide.map(|r| r.downscale(w, h));
    }
    Ok(Image {
        raster,
        wide,
        icc,
        format,
        orientation,
    })
}

/// A raw: developed as shot at full size, or for a small `max` (the file
/// browser's thumbnails), the camera's own picture inside it.
#[cfg(feature = "raw")]
fn decode_raw(bytes: &[u8], format: Format, max: Option<(usize, usize)>) -> Result<Image> {
    if let Some(max) = max {
        return Ok(Image {
            raster: crate::raw::thumbnail(bytes, max)?,
            wide: None,
            icc: None,
            format,
            orientation: 1,
        });
    }
    let image = decode_developed(bytes, &crate::raw::as_shot())?;
    Ok(image)
}

#[cfg(not(feature = "raw"))]
fn decode_raw(_: &[u8], format: Format, _: Option<(usize, usize)>) -> Result<Image> {
    Err(Error::Unsupported(format!(
        "{} is a raw photo, and this build was made without raw support (the `raw` feature)",
        format.name().to_ascii_uppercase()
    )))
}

fn decode_jpeg(bytes: &[u8], max: Option<(usize, usize)>) -> Result<(Raster, Option<Vec<u8>>, u8)> {
    let orientation = jpeg_orientation(bytes);
    // A JPEG without a frame header fails in the decoder, before it could
    // allocate anything for it.
    if let Some((w, h)) = jpeg_size(bytes) {
        check_pixels(w, h)?;
    }
    // Scale inside the decoder to the smallest size that still covers the
    // box. The box is in display orientation; the decoder sees the stored
    // image, whose sides are swapped for orientations 5-8.
    let scale = match (max, jpeg_size(bytes)) {
        (Some((w, h)), Some((jw, jh))) => {
            let (bw, bh) = if orientation >= 5 { (h, w) } else { (w, h) };
            Scale::to_fit(jw as u32, jh as u32, bw as u32, bh as u32)
        }
        _ => Scale::Full,
    };
    let d = turbo::decode(bytes, scale).map_err(Error::Malformed)?;
    let raster = Raster::new(d.width as usize, d.height as usize, d.rgb);
    Ok((raster, d.icc, orientation))
}

/// A picture at 8 bits, and at 16 when the file has them.
type Both = (Raster, Option<Raster16>);

fn decode_png(bytes: &[u8]) -> Result<(Both, Option<Vec<u8>>, u8)> {
    let bad = |e: png::DecodingError| Error::Malformed(format!("png: {e}"));
    let mut dec = png::Decoder::new(Cursor::new(bytes));
    // Palette -> RGB(A), low bit depths -> 8, tRNS -> alpha.
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(bad)?;
    check_pixels(reader.info().width as usize, reader.info().height as usize)?;
    let icc = reader.info().icc_profile.as_ref().map(|c| c.to_vec());
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::Unsupported("png: image too large".into()))?;
    let mut buf = vec![0u8; size];
    let out = reader.next_frame(&mut buf).map_err(bad)?;
    buf.truncate(out.buffer_size());
    let channels = match out.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err(Error::Unsupported("png: palette was not expanded".into()));
        }
    };
    let (w, h) = (out.width as usize, out.height as usize);
    let both = match out.bit_depth {
        png::BitDepth::Sixteen => {
            // PNG stores 16-bit samples big-endian.
            let wide: Vec<u16> = buf
                .chunks_exact(2)
                .map(|b| u16::from_be_bytes([b[0], b[1]]))
                .collect();
            let narrow: Vec<u8> = wide.iter().map(|&v| reduce(v)).collect();
            (
                to_rgb(w, h, &narrow, channels, false)?,
                Some(to_rgb(w, h, &wide, channels, false)?),
            )
        }
        _ => (to_rgb(w, h, &buf, channels, false)?, None),
    };
    Ok((both, icc, 1))
}

/// The tiff crate's own limits, raised to [`MAX_PIXELS`]. Its defaults
/// refuse any picture over 256 MB decoded: a 16-bit TIFF of about 44
/// megapixels, below many cameras and film scans. The header's size is
/// checked against `MAX_PIXELS` before anything is decoded, so these
/// only have to let a picture under that through: 4 samples of 2 bytes a
/// pixel at most (16-bit with alpha), and a strip or tile as large as the
/// whole picture (an uncompressed TIFF may hold it in one strip).
fn tiff_limits() -> tiff::decoder::Limits {
    let mut l = tiff::decoder::Limits::default();
    l.decoding_buffer_size = MAX_PIXELS * 8;
    l.intermediate_buffer_size = MAX_PIXELS * 8;
    // Tag values: strip offsets for a tall picture in one-row strips, a
    // large color profile or XMP block.
    l.ifd_value_size = 64 << 20;
    l
}

fn decode_tiff(bytes: &[u8]) -> Result<(Both, Option<Vec<u8>>, u8)> {
    use tiff::ColorType as C;
    use tiff::decoder::{Decoder, DecodingResult};
    use tiff::tags::Tag;

    let bad = |e: tiff::TiffError| Error::Malformed(format!("tiff: {e}"));
    let mut dec = Decoder::new(Cursor::new(bytes))
        .map_err(bad)?
        .with_limits(tiff_limits());
    let (w, h) = dec.dimensions().map_err(bad)?;
    check_pixels(w as usize, h as usize)?;
    let color = dec.colortype().map_err(bad)?;
    let orientation = dec
        .get_tag_u32(Tag::Orientation)
        .ok()
        .filter(|o| (1..=8).contains(o))
        .unwrap_or(1) as u8;
    let icc = dec.get_tag_u8_vec(Tag::IccProfile).ok();
    let (samples, wide): (Vec<u8>, Option<Vec<u16>>) = match dec.read_image().map_err(bad)? {
        DecodingResult::U8(v) => (v, None),
        DecodingResult::U16(v) => (v.iter().map(|&s| reduce(s)).collect(), Some(v)),
        _ => {
            return Err(Error::Unsupported(
                "tiff: only 8- and 16-bit integer samples".into(),
            ));
        }
    };
    let (channels, cmyk) = match color {
        C::Gray(_) => (1, false),
        C::GrayA(_) => (2, false),
        C::RGB(_) => (3, false),
        C::RGBA(_) => (4, false),
        C::CMYK(_) => (4, true),
        other => return Err(Error::Unsupported(format!("tiff: color type {other:?}"))),
    };
    let (w, h) = (w as usize, h as usize);
    let raster = to_rgb(w, h, &samples, channels, cmyk)?;
    let wide = match wide {
        Some(v) => Some(to_rgb(w, h, &v, channels, cmyk)?),
        None => None,
    };
    Ok(((raster, wide), icc, orientation))
}

/// Interleaved samples with 1-4 channels to RGB. Alpha is dropped. At 8
/// bits (the 8-bit picture of a 16-bit file included, from its rounded
/// samples) this is the arithmetic of every version before 0.6.0.
fn to_rgb<S: Sample>(
    w: usize,
    h: usize,
    s: &[S],
    channels: usize,
    cmyk: bool,
) -> Result<Raster<S>> {
    if s.len() < w * h * channels {
        return Err(Error::Malformed(
            "image data is shorter than its size".into(),
        ));
    }
    let px = &s[..w * h * channels];
    let max = S::MAX as u64;
    let rgb: Vec<S> = match (channels, cmyk) {
        (1, _) | (2, _) => px.chunks_exact(channels).flat_map(|p| [p[0]; 3]).collect(),
        (3, _) => px.to_vec(),
        (4, false) => px
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        // TIFF CMYK is not inverted: ink 0 = white.
        (4, true) => px
            .chunks_exact(4)
            .flat_map(|p| {
                let k = max - p[3].to_u32() as u64;
                [0, 1, 2].map(|i| {
                    S::from_u32((((max - p[i].to_u32() as u64) * k + max / 2) / max) as u32)
                })
            })
            .collect(),
        _ => unreachable!("channels is 1..=4"),
    };
    Ok(Raster::from_samples(w, h, rgb))
}

/// How to encode the lossy formats. Each format reads only what applies to
/// it, and fills in its own default for anything left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EncodeSettings {
    /// 1..=100, for JPEG, lossy WebP and AVIF. Defaults: JPEG 95, WebP 90,
    /// AVIF 80.
    pub quality: Option<u8>,
    /// WebP: lossless instead of lossy.
    pub lossless: bool,
    /// AVIF: 1 (slowest, smallest) to 10 (fastest). Default 6.
    pub speed: Option<u8>,
}

impl EncodeSettings {
    pub const JPEG_QUALITY: u8 = 95;
    pub const WEBP_QUALITY: u8 = 90;
    pub const AVIF_QUALITY: u8 = 80;
    pub const AVIF_SPEED: u8 = 6;
}

/// Encode a raster with each format's default settings. `icc` is embedded
/// when given (AVIF: see [`crate::avif`]).
pub fn encode<S: Sample>(
    raster: &Raster<S>,
    format: Format,
    icc: Option<&[u8]>,
) -> Result<Vec<u8>> {
    encode_with(raster, format, icc, &EncodeSettings::default())
}

/// Encode a raster. The same raster and settings always give the same bytes.
///
/// A 16-bit raster is written at 16 bits as TIFF or PNG; JPEG, WebP and
/// AVIF get it rounded to 8 (D-97).
pub fn encode_with<S: Sample>(
    raster: &Raster<S>,
    format: Format,
    icc: Option<&[u8]>,
    settings: &EncodeSettings,
) -> Result<Vec<u8>> {
    if let Some(wide) = S::wide(raster) {
        match format {
            Format::Tiff => return encode_tiff16(wide, icc),
            Format::Png => return encode_png16(wide, icc),
            _ => {}
        }
    }
    match format {
        // A linear DNG of the picture alone, with no camera metadata (see
        // `raw::linear_dng`, which can copy it from the raw it came from).
        #[cfg(feature = "raw")]
        Format::Dng => {
            let picture = match S::wide(raster) {
                Some(wide) => crate::raster::Picture::Sixteen(wide.clone()),
                None => crate::raster::Picture::Eight(S::narrow(raster).into_owned()),
            };
            return crate::raw::linear_dng(&picture, icc, None, false);
        }
        #[cfg(not(feature = "raw"))]
        Format::Dng => {
            return Err(Error::Unsupported(
                "this build was made without DNG support (the `raw` feature)".into(),
            ));
        }
        Format::Raf | Format::Cr2 => {
            return Err(Error::Unsupported(format!(
                "glitchrx cannot write {}",
                format.name().to_ascii_uppercase()
            )));
        }
        _ => {}
    }
    let narrow = S::narrow(raster);
    let raster: &Raster = &narrow;
    let quality = |default| settings.quality.unwrap_or(default).clamp(1, 100);
    match format {
        Format::Tiff => encode_tiff(raster, icc),
        Format::Png => encode_png(raster, icc),
        // No profile: a bitmap of the picture alone.
        Format::Bmp => crate::bmp::encode(raster),
        Format::Webp => crate::webp::encode(
            raster,
            quality(EncodeSettings::WEBP_QUALITY),
            settings.lossless,
            icc,
        ),
        Format::Avif => crate::avif::encode(
            raster,
            quality(EncodeSettings::AVIF_QUALITY),
            settings.speed.unwrap_or(EncodeSettings::AVIF_SPEED),
            icc,
        ),
        Format::Raf | Format::Cr2 | Format::Dng => unreachable!("handled above"),
        Format::Jpeg => turbo::encode(
            raster.width as u32,
            raster.height as u32,
            &raster.bytes,
            PixelFormat::Rgb,
            EncodeOptions {
                quality: quality(EncodeSettings::JPEG_QUALITY),
                // Full chroma: glitch color fringes are the point.
                subsampling: Subsampling::S444,
                progressive: false,
                restart_rows: 0,
            },
            icc,
        )
        .ok_or_else(|| Error::Malformed("jpeg encoding failed".into())),
    }
}

/// Uncompressed 8-bit RGB TIFF, the format Phil masks in Photoshop.
fn encode_tiff(raster: &Raster, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    use tiff::encoder::{TiffEncoder, colortype};
    use tiff::tags::Tag;

    let bad = |e: tiff::TiffError| Error::Malformed(format!("tiff encoding: {e}"));
    let mut out = Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut out).map_err(bad)?;
        let mut img = enc
            .new_image::<colortype::RGB8>(raster.width as u32, raster.height as u32)
            .map_err(bad)?;
        if let Some(icc) = icc {
            img.encoder().write_tag(Tag::IccProfile, icc).map_err(bad)?;
        }
        img.write_data(&raster.bytes).map_err(bad)?;
    }
    Ok(out.into_inner())
}

/// Uncompressed 16-bit RGB TIFF, in the machine's byte order with the
/// header saying which (the tiff crate's way; every reader follows it).
fn encode_tiff16(raster: &Raster16, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    use tiff::encoder::{TiffEncoder, colortype};
    use tiff::tags::Tag;

    let bad = |e: tiff::TiffError| Error::Malformed(format!("tiff encoding: {e}"));
    let mut out = Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut out).map_err(bad)?;
        let mut img = enc
            .new_image::<colortype::RGB16>(raster.width as u32, raster.height as u32)
            .map_err(bad)?;
        if let Some(icc) = icc {
            img.encoder().write_tag(Tag::IccProfile, icc).map_err(bad)?;
        }
        img.write_data(&raster.bytes).map_err(bad)?;
    }
    Ok(out.into_inner())
}

/// 16-bit RGB PNG: samples big-endian, as the format requires.
fn encode_png16(raster: &Raster16, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let bad = |e: png::EncodingError| Error::Malformed(format!("png encoding: {e}"));
    let mut info = png::Info::with_size(raster.width as u32, raster.height as u32);
    info.color_type = png::ColorType::Rgb;
    info.bit_depth = png::BitDepth::Sixteen;
    info.icc_profile = icc.map(Cow::Borrowed);
    let data: Vec<u8> = raster.bytes.iter().flat_map(|v| v.to_be_bytes()).collect();
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::with_info(&mut out, info).map_err(bad)?;
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(bad)?;
        w.write_image_data(&data).map_err(bad)?;
    }
    Ok(out)
}

fn encode_png(raster: &Raster, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let bad = |e: png::EncodingError| Error::Malformed(format!("png encoding: {e}"));
    let mut info = png::Info::with_size(raster.width as u32, raster.height as u32);
    info.color_type = png::ColorType::Rgb;
    info.bit_depth = png::BitDepth::Eight;
    info.icc_profile = icc.map(Cow::Borrowed);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::with_info(&mut out, info).map_err(bad)?;
        // Full-resolution exports are large; fast compression is about 3x
        // quicker for files only slightly bigger.
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(bad)?;
        w.write_image_data(&raster.bytes).map_err(bad)?;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Small JPEG header readers: frame size and EXIF orientation. They walk the
// marker segments up to the first scan and never fail; anything unexpected
// means "unknown".

/// Marker segments before the first scan: (marker, payload).
pub(crate) fn jpeg_segments(b: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut i = 2; // after SOI
    std::iter::from_fn(move || {
        loop {
            if i + 4 > b.len() || b[i] != 0xFF {
                return None;
            }
            let marker = b[i + 1];
            if marker == 0xFF {
                i += 1; // fill byte
                continue;
            }
            if marker == 0xDA || marker == 0xD9 {
                return None; // start of scan / end of image
            }
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            if len < 2 || i + 2 + len > b.len() {
                return None;
            }
            let payload = &b[i + 4..i + 2 + len];
            i += 2 + len;
            return Some((marker, payload));
        }
    })
}

/// Width and height from the SOF segment.
pub(crate) fn jpeg_size(b: &[u8]) -> Option<(usize, usize)> {
    jpeg_segments(b)
        .find(|(m, p)| matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC) && p.len() >= 5)
        .map(|(_, p)| {
            (
                u16::from_be_bytes([p[3], p[4]]) as usize,
                u16::from_be_bytes([p[1], p[2]]) as usize,
            )
        })
}

/// The EXIF orientation tag (0x0112) from APP1, or 1.
pub fn jpeg_orientation(b: &[u8]) -> u8 {
    jpeg_segments(b)
        .filter(|(m, p)| *m == 0xE1 && p.starts_with(b"Exif\0\0"))
        .find_map(|(_, p)| exif_orientation(&p[6..]))
        .unwrap_or(1)
}

/// Read tag 0x0112 from IFD0 of a TIFF-structured EXIF block.
fn exif_orientation(t: &[u8]) -> Option<u8> {
    let le = match t.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u16> {
        let b = t.get(i..i + 2)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |i: usize| -> Option<u32> {
        let b = t.get(i..i + 4)?;
        let a = [b[0], b[1], b[2], b[3]];
        Some(if le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    };
    let ifd = u32_at(4)? as usize;
    let count = u16_at(ifd)? as usize;
    (0..count).find_map(|n| {
        let e = ifd + 2 + n * 12;
        (u16_at(e)? == 0x0112)
            .then(|| u16_at(e + 8))
            .flatten()
            .filter(|o| (1..=8).contains(o))
            .map(|o| o as u8)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Raster {
        let bytes = (0..12 * 8)
            .flat_map(|i| [(i * 3) as u8, (i * 5) as u8, (i * 7) as u8])
            .collect();
        Raster::new(12, 8, bytes)
    }

    #[test]
    fn lossless_formats_round_trip_with_icc() {
        let icc = b"not really a profile".to_vec();
        for f in [Format::Tiff, Format::Png] {
            let bytes = encode(&sample(), f, Some(&icc)).unwrap();
            assert_eq!(Format::sniff(&bytes), Some(f));
            let img = decode(&bytes).unwrap();
            assert_eq!(img.raster, sample(), "{f}");
            assert_eq!(img.icc.as_deref(), Some(&icc[..]), "{f}");
        }
    }

    /// 16 bits in and out (D-97): TIFF and PNG keep every sample, with the
    /// 8-bit picture beside it rounded as before; the other formats get 8
    /// bits, and an 8-bit file has no 16-bit picture.
    #[test]
    fn sixteen_bits_round_trip_through_tiff_and_png() {
        let wide = Raster::new16(
            12,
            8,
            (0..12 * 8 * 3u32)
                .map(|i| (i * 2731 % 65536) as u16)
                .collect(),
        );
        let icc = b"a profile".to_vec();
        for f in [Format::Tiff, Format::Png] {
            let bytes = encode(&wide, f, Some(&icc)).unwrap();
            let img = decode(&bytes).unwrap();
            assert_eq!(img.wide.as_ref(), Some(&wide), "{f}");
            assert_eq!(img.raster, wide.to_8(), "{f}");
            assert_eq!(img.icc.as_deref(), Some(&icc[..]), "{f}");
            // Scaled decodes keep both, the same size.
            let small = decode_scaled(&bytes, Some((6, 6))).unwrap();
            let w = small.wide.unwrap();
            assert_eq!(
                (w.width, w.height),
                (small.raster.width, small.raster.height)
            );
        }
        let jpeg = encode(&wide, Format::Jpeg, None).unwrap();
        assert!(decode(&jpeg).unwrap().wide.is_none());
        let png8 = encode(&wide.to_8(), Format::Png, None).unwrap();
        assert!(decode(&png8).unwrap().wide.is_none());
    }

    /// A minimal ICC profile with only a description, v2 (`desc`) or v4
    /// (`mluc`) style.
    fn profile(name: &str, v4: bool) -> Vec<u8> {
        let mut tag = Vec::new();
        if v4 {
            let text: Vec<u8> = name.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
            tag.extend_from_slice(b"mluc\0\0\0\0");
            tag.extend_from_slice(&1u32.to_be_bytes());
            tag.extend_from_slice(&12u32.to_be_bytes());
            tag.extend_from_slice(b"enUS");
            tag.extend_from_slice(&(text.len() as u32).to_be_bytes());
            tag.extend_from_slice(&28u32.to_be_bytes());
            tag.extend_from_slice(&text);
        } else {
            tag.extend_from_slice(b"desc\0\0\0\0");
            tag.extend_from_slice(&(name.len() as u32 + 1).to_be_bytes());
            tag.extend_from_slice(name.as_bytes());
            tag.push(0);
        }
        let mut p = vec![0u8; 128];
        p.extend_from_slice(&1u32.to_be_bytes());
        p.extend_from_slice(b"desc");
        p.extend_from_slice(&144u32.to_be_bytes());
        p.extend_from_slice(&(tag.len() as u32).to_be_bytes());
        p.extend_from_slice(&tag);
        p
    }

    /// A larger, busier picture than `sample`, for the lossy encoders.
    fn picture() -> Raster {
        let (w, h) = (64, 48);
        let bytes = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [(x * 4) as u8, (y * 5) as u8, ((x ^ y) * 8) as u8]
            })
            .collect();
        Raster::new(w, h, bytes)
    }

    fn decode_webp(bytes: &[u8]) -> Raster {
        let (mut w, mut h) = (0, 0);
        // SAFETY: libwebp allocates the pixels, copied then freed here.
        unsafe {
            let p = libwebp_sys::WebPDecodeRGB(bytes.as_ptr(), bytes.len(), &mut w, &mut h);
            assert!(!p.is_null(), "not a webp");
            let v = std::slice::from_raw_parts(p, (w * h * 3) as usize).to_vec();
            libwebp_sys::WebPFree(p.cast());
            Raster::new(w as usize, h as usize, v)
        }
    }

    #[test]
    fn webp_is_exact_when_lossless_and_close_when_lossy() {
        let img = picture();
        let lossless = EncodeSettings {
            lossless: true,
            ..EncodeSettings::default()
        };
        let bytes = encode_with(&img, Format::Webp, None, &lossless).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");
        assert_eq!(decode_webp(&bytes), img);
        let lossy = encode_with(&img, Format::Webp, None, &EncodeSettings::default()).unwrap();
        let back = decode_webp(&lossy);
        let err: f64 = img
            .bytes
            .iter()
            .zip(&back.bytes)
            .map(|(a, b)| (*a as f64 - *b as f64).abs())
            .sum::<f64>()
            / img.bytes.len() as f64;
        assert!(err < 8.0, "mean error {err}");
        // Lower quality, smaller file; and the same bytes every time.
        let low = EncodeSettings {
            quality: Some(20),
            ..EncodeSettings::default()
        };
        let small = encode_with(&img, Format::Webp, None, &low).unwrap();
        assert!(small.len() < lossy.len());
        assert_eq!(small, encode_with(&img, Format::Webp, None, &low).unwrap());
    }

    #[test]
    fn webp_carries_the_color_profile() {
        let icc = profile("Display P3", true);
        let bytes = encode(&picture(), Format::Webp, Some(&icc)).unwrap();
        let at = bytes
            .windows(4)
            .position(|w| w == b"ICCP")
            .expect("an ICCP chunk");
        assert_eq!(&bytes[at + 8..at + 8 + icc.len()], &icc[..]);
        assert_eq!(decode_webp(&bytes).width, 64);
    }

    #[test]
    fn webp_refuses_what_it_cannot_hold() {
        let wide = Raster::new(
            crate::webp::MAX_SIDE + 1,
            1,
            vec![0; (crate::webp::MAX_SIDE + 1) * 3],
        );
        assert!(matches!(
            encode(&wide, Format::Webp, None),
            Err(Error::Unsupported(_))
        ));
    }

    #[test]
    fn avif_is_deterministic_and_marks_display_p3() {
        let img = picture();
        let fast = EncodeSettings {
            speed: Some(10),
            ..EncodeSettings::default()
        };
        let a = encode_with(&img, Format::Avif, None, &fast).unwrap();
        assert_eq!(&a[4..12], b"ftypavif");
        assert_eq!(a, encode_with(&img, Format::Avif, None, &fast).unwrap());
        // sRGB is what readers assume, so it has no color box; Display P3
        // gets one naming its primaries (code point 12), around the same AV1 data.
        let primaries = |f: &[u8]| {
            f.windows(8)
                .position(|w| w == b"colrnclx")
                .map(|at| u16::from_be_bytes([f[at + 8], f[at + 9]]))
        };
        assert_eq!(primaries(&a), None);
        let p3 = encode_with(
            &img,
            Format::Avif,
            Some(&profile("Display P3", false)),
            &fast,
        )
        .unwrap();
        assert_eq!(primaries(&p3), Some(12));
        let mdat = |f: &[u8]| f[f.windows(4).rposition(|w| w == b"mdat").unwrap()..].to_vec();
        assert_eq!(mdat(&p3), mdat(&a), "the picture data is the same");
        // Lower quality, smaller file.
        let low = EncodeSettings {
            quality: Some(20),
            ..fast
        };
        assert!(encode_with(&img, Format::Avif, None, &low).unwrap().len() < a.len());
    }

    #[test]
    fn profile_names_and_what_avif_keeps() {
        assert_eq!(
            crate::avif::profile_name(&profile("sRGB IEC61966-2.1", false)).as_deref(),
            Some("sRGB IEC61966-2.1")
        );
        assert_eq!(
            crate::avif::profile_name(&profile("Display P3", true)).as_deref(),
            Some("Display P3")
        );
        assert_eq!(crate::avif::profile_name(b"junk"), None);
        assert!(crate::avif::keeps_profile(None));
        assert!(crate::avif::keeps_profile(Some(&profile(
            "sRGB built-in",
            true
        ))));
        assert!(crate::avif::keeps_profile(Some(&profile(
            "Display P3",
            true
        ))));
        assert!(!crate::avif::keeps_profile(Some(&profile(
            "Adobe RGB (1998)",
            false
        ))));
        assert!(!crate::avif::keeps_profile(Some(b"junk")));
    }

    #[test]
    fn formats_know_what_they_read_and_lose() {
        assert_eq!(Format::parse("WEBP"), Some(Format::Webp));
        assert_eq!(Format::parse("avif"), Some(Format::Avif));
        assert!(!Format::Webp.readable() && !Format::Avif.readable() && Format::Jpeg.readable());
        let lossless = EncodeSettings {
            lossless: true,
            ..EncodeSettings::default()
        };
        assert!(!Format::Webp.lossy(&lossless) && Format::Webp.lossy(&EncodeSettings::default()));
        assert!(Format::Avif.lossy(&lossless) && !Format::Png.lossy(&EncodeSettings::default()));
    }

    #[test]
    fn jpeg_round_trip_is_close() {
        let bytes = encode(&sample(), Format::Jpeg, None).unwrap();
        let img = decode(&bytes).unwrap();
        assert_eq!((img.raster.width, img.raster.height), (12, 8));
        assert_eq!(img.format, Format::Jpeg);
    }

    /// A minimal APP1 EXIF block with orientation `o`, spliced after SOI.
    fn with_orientation(jpeg: &[u8], o: u16, le: bool) -> Vec<u8> {
        let mut tiff = Vec::new();
        let w16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
        let w32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
        tiff.extend_from_slice(if le { b"II*\0" } else { b"MM\0*" });
        tiff.extend_from_slice(&w32(8));
        tiff.extend_from_slice(&w16(1)); // one entry
        tiff.extend_from_slice(&w16(0x0112));
        tiff.extend_from_slice(&w16(3)); // SHORT
        tiff.extend_from_slice(&w32(1));
        tiff.extend_from_slice(&w16(o));
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&w32(0)); // no next IFD
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&app1);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    #[test]
    fn exif_orientation_is_applied() {
        let base = encode(&sample(), Format::Jpeg, None).unwrap();
        assert_eq!(jpeg_size(&base), Some((12, 8)));
        for (o, le) in [(6, true), (8, false), (3, true)] {
            let j = with_orientation(&base, o, le);
            assert_eq!(jpeg_orientation(&j), o as u8);
            let img = decode(&j).unwrap();
            assert_eq!(img.orientation, o as u8);
            let dims = (img.raster.width, img.raster.height);
            assert_eq!(
                dims,
                if o >= 5 { (8, 12) } else { (12, 8) },
                "orientation {o}"
            );
        }
        assert_eq!(jpeg_orientation(&base), 1);
    }

    #[test]
    fn scaled_decode_fits_the_box() {
        let big = Raster::new(400, 300, vec![77; 400 * 300 * 3]);
        for f in [Format::Jpeg, Format::Png] {
            let bytes = encode(&big, f, None).unwrap();
            let img = decode_scaled(&bytes, Some((100, 100))).unwrap();
            assert_eq!((img.raster.width, img.raster.height), (100, 75), "{f}");
        }
    }

    #[test]
    fn unknown_and_broken_files_are_errors() {
        assert!(matches!(decode(b"GIF89a....."), Err(Error::UnknownFormat)));
        assert!(decode(b"\x89PNG\r\n\x1a\nbroken").is_err());
        assert!(decode(b"II*\0broken").is_err());
        assert_eq!(Format::parse("TIF"), Some(Format::Tiff));
    }
}
