//! Camera info in exports, and the location by choice (SPEC D-109, after
//! photoRx's D-87).
//!
//! An export gets a small EXIF block written fresh from the original's:
//! the camera, the lens, the capture date and the exposure. Its location
//! (the GPS block) goes in only when asked: the Export sheet's **Include
//! location**, off by default, as phones do when sharing.
//!
//! Fresh rather than copied: a camera's own EXIF holds maker notes whose
//! offsets point into the original file, and other values (the preview's
//! size, the orientation) that are wrong for the export. Writing only what
//! is read here keeps the block small and always valid.
//!
//! JPEG, PNG and TIFF get the block; a DNG made from a picture that was not
//! a raw gets it too (one made from a raw carries the raw's own metadata,
//! copied by rx-raw). WebP and AVIF carry no metadata yet.
//!
//! The layout is TIFF's, as EXIF is: an **IFD** (image file directory) is a
//! count, then 12-byte entries (tag, type, count, then the value itself
//! when it fits in 4 bytes, or else where in the file it is), then the
//! offset of the next IFD. The camera fields sit in IFD0 (make, model), the
//! **EXIF IFD** (exposure, date, lens) and the **GPS IFD**, each found from
//! IFD0 by a pointer tag.
//!
//! The writing half is photoRx's `exif_out.rs`, ported; the reading half is
//! glitchRx's own, on [`crate::meta`]'s TIFF reader, so the core needs no
//! EXIF library. Both only move bytes, so the same original gives the same
//! export everywhere (D-25).

use crate::codec::Format;
use crate::meta::Tiff;

// The tags read and written. IFD0:
const MAKE: u16 = 271;
const MODEL: u16 = 272;
const ORIENTATION: u16 = 274;
const SOFTWARE: u16 = 305;
const YCBCR_POSITIONING: u16 = 531;
const EXIF_IFD: u16 = 34665;
const GPS_IFD: u16 = 34853;
// The EXIF IFD (a DNG may keep these in IFD0 instead, as TIFF/EP allows):
const EXPOSURE_TIME: u16 = 33434;
const F_NUMBER: u16 = 33437;
const ISO: u16 = 34855;
const EXIF_VERSION: u16 = 36864;
const DATE_TIME_ORIGINAL: u16 = 36867;
const FOCAL_LENGTH: u16 = 37386;
const LENS_MODEL: u16 = 42036;
// What the EXIF standard requires of every block, so validators are content:
const COMPONENTS_CONFIGURATION: u16 = 37121;
const FLASHPIX_VERSION: u16 = 40960;
const COLOR_SPACE: u16 = 40961;
const PIXEL_X: u16 = 40962;
const PIXEL_Y: u16 = 40963;

/// The most a JPEG segment can hold, less its length and the `Exif` name.
const JPEG_MAX: usize = 65_535 - 2 - 6;

/// What an export carries about the camera, as the original's EXIF had it.
/// Fractions stay fractions (1/250 s is `(1, 250)`), so nothing is rounded
/// on the way through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Camera {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u16>,
    /// Exposure time in seconds.
    pub exposure: Option<(u32, u32)>,
    pub f_number: Option<(u32, u32)>,
    /// Focal length in millimeters.
    pub focal_length: Option<(u32, u32)>,
    /// When the shutter fired, as EXIF writes it: `2026:04:12 14:42:31`.
    pub taken: Option<String>,
}

impl Camera {
    pub fn is_empty(&self) -> bool {
        *self == Camera::default()
    }
}

/// Where a photo was taken, as its GPS block says (as photoRx's `Gps`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gps {
    /// `N` or `S`.
    pub lat_ref: u8,
    /// Degrees, minutes, seconds.
    pub lat: [(u32, u32); 3],
    /// `E` or `W`.
    pub lon_ref: u8,
    pub lon: [(u32, u32); 3],
    /// Meters, and whether below sea level (1) or above (0), if known.
    pub alt: Option<(u8, (u32, u32))>,
}

/// What [`read`] found in an original.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub camera: Camera,
    pub gps: Option<Gps>,
}

// ---------------------------------------------------------------------------
// Reading the original.

/// The camera info and location in a photo file (JPEG, PNG, TIFF, RAF, CR2
/// or DNG). Never fails: what cannot be read is simply not there.
pub fn read(bytes: &[u8]) -> Found {
    exif_block(bytes).map(read_block).unwrap_or_default()
}

/// The TIFF-structured EXIF of a photo file.
fn exif_block(b: &[u8]) -> Option<&[u8]> {
    match Format::sniff(b)? {
        Format::Jpeg => jpeg_exif(b),
        Format::Png => png_exif(b),
        Format::Bmp => None,
        // CR2 and DNG are TIFF files, their metadata in the first directory.
        Format::Tiff | Format::Cr2 | Format::Dng => Some(b),
        // A RAF's camera JPEG holds its EXIF; offsets are big-endian at 84.
        Format::Raf => {
            let at = |i: usize| -> Option<usize> {
                Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
            };
            let (off, len) = (at(84)?, at(88)?);
            jpeg_exif(b.get(off..off.checked_add(len)?)?)
        }
        Format::Webp | Format::Avif => None,
    }
}

fn jpeg_exif(b: &[u8]) -> Option<&[u8]> {
    crate::codec::jpeg_segments(b)
        .find(|(m, p)| *m == 0xE1 && p.starts_with(b"Exif\0\0"))
        .map(|(_, p)| &p[6..])
}

/// A PNG's `eXIf` chunk, before the image data.
fn png_exif(b: &[u8]) -> Option<&[u8]> {
    let mut i = 8;
    while i + 12 <= b.len() {
        let len = u32::from_be_bytes(b[i..i + 4].try_into().ok()?) as usize;
        let kind = &b[i + 4..i + 8];
        let data = b.get(i + 8..(i + 8).checked_add(len)?)?;
        match kind {
            b"eXIf" => return Some(data),
            b"IDAT" | b"IEND" => return None,
            _ => i += 12 + len,
        }
    }
    None
}

/// The entries of the directory at `ifd`, by tag: the entry's offset.
fn entries(r: &Tiff, t: &[u8], ifd: usize) -> Vec<(u16, usize)> {
    let Some(n) = r.count(t, ifd) else {
        return Vec::new();
    };
    (0..n)
        .filter_map(|k| {
            let e = ifd + 2 + k * 12;
            Some((r.u16(t, e)?, e))
        })
        .collect()
}

/// A tag's value as text: up to its NUL, printable ASCII only, trimmed.
fn text(r: &Tiff, t: &[u8], e: usize) -> Option<String> {
    let (at, len) = r.value(t, e)?;
    let raw = &t[at..at + len];
    let raw = raw.split(|&c| c == 0).next().unwrap_or(raw);
    let s: String = raw
        .iter()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .map(|&c| c as char)
        .collect();
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// A SHORT or LONG value as a whole number.
fn number(r: &Tiff, t: &[u8], e: usize) -> Option<u32> {
    match r.u16(t, e + 2)? {
        3 => r.u16(t, e + 8).map(u32::from),
        4 => r.u32(t, e + 8),
        _ => None,
    }
}

/// `n` RATIONAL values (unsigned fractions), each with a nonzero
/// denominator.
fn fractions(r: &Tiff, t: &[u8], e: usize, n: usize) -> Option<Vec<(u32, u32)>> {
    if r.u16(t, e + 2)? != 5 || r.u32(t, e + 4)? as usize != n {
        return None;
    }
    let (at, _) = r.value(t, e)?;
    (0..n)
        .map(|k| {
            let (num, den) = (r.u32(t, at + 8 * k)?, r.u32(t, at + 8 * k + 4)?);
            (den > 0).then_some((num, den))
        })
        .collect()
}

fn fraction(r: &Tiff, t: &[u8], e: usize) -> Option<(u32, u32)> {
    fractions(r, t, e, 1).map(|v| v[0])
}

fn read_block(t: &[u8]) -> Found {
    let Some(r) = Tiff::of(t) else {
        return Found::default();
    };
    let Some(ifd0) = r.u32(t, 4).map(|v| v as usize) else {
        return Found::default();
    };
    let zero = entries(&r, t, ifd0);
    let pointer = |tag: u16| {
        zero.iter()
            .find(|(g, _)| *g == tag)
            .and_then(|&(_, e)| r.u32(t, e + 8))
            .map(|v| v as usize)
    };
    let exif = pointer(EXIF_IFD).map_or_else(Vec::new, |at| entries(&r, t, at));
    // The EXIF IFD first, then IFD0 (where a DNG may keep the same tags).
    let find = |tag: u16| {
        exif.iter()
            .chain(zero.iter())
            .find(|(g, _)| *g == tag)
            .map(|&(_, e)| e)
    };

    let camera = Camera {
        make: find(MAKE).and_then(|e| text(&r, t, e)),
        model: find(MODEL).and_then(|e| text(&r, t, e)),
        lens: find(LENS_MODEL).and_then(|e| text(&r, t, e)),
        iso: find(ISO)
            .and_then(|e| number(&r, t, e))
            .filter(|&v| v > 0)
            .map(|v| v.min(u16::MAX as u32) as u16),
        exposure: find(EXPOSURE_TIME).and_then(|e| fraction(&r, t, e)),
        f_number: find(F_NUMBER).and_then(|e| fraction(&r, t, e)),
        focal_length: find(FOCAL_LENGTH).and_then(|e| fraction(&r, t, e)),
        // "YYYY:MM:DD HH:MM:SS", the one form EXIF allows; anything else is
        // left out rather than passed on broken.
        taken: find(DATE_TIME_ORIGINAL)
            .and_then(|e| text(&r, t, e))
            .filter(|s| s.len() == 19 && s.as_bytes()[4] == b':' && s.as_bytes()[10] == b' '),
    };
    let gps = pointer(GPS_IFD).and_then(|at| read_gps(&r, t, at));
    Found { camera, gps }
}

fn read_gps(r: &Tiff, t: &[u8], at: usize) -> Option<Gps> {
    let gps = entries(r, t, at);
    let find = |tag: u16| gps.iter().find(|(g, _)| *g == tag).map(|&(_, e)| e);
    let side = |tag: u16, ok: &[u8]| {
        let s = text(r, t, find(tag)?)?;
        let c = *s.as_bytes().first()?;
        ok.contains(&c).then_some(c)
    };
    let dms = |tag: u16| -> Option<[(u32, u32); 3]> {
        let v = fractions(r, t, find(tag)?, 3)?;
        Some([v[0], v[1], v[2]])
    };
    let alt = find(6).and_then(|e| fraction(r, t, e)).map(|a| {
        // GPSAltitudeRef, a BYTE: 1 is below sea level.
        let below = find(5)
            .and_then(|e| r.value(t, e))
            .map_or(0, |(i, _)| u8::from(t[i] == 1));
        (below, a)
    });
    Some(Gps {
        lat_ref: side(1, b"NS")?,
        lat: dms(2)?,
        lon_ref: side(3, b"EW")?,
        lon: dms(4)?,
        alt,
    })
}

// ---------------------------------------------------------------------------
// Writing the export.

/// The byte order a block is written in.
#[derive(Clone, Copy)]
struct Order {
    le: bool,
}

impl Order {
    fn put16(self, out: &mut Vec<u8>, v: u16) {
        out.extend_from_slice(&if self.le {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        });
    }

    fn put32(self, out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&if self.le {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        });
    }
}

/// One tag's value, in the TIFF types EXIF uses.
#[derive(Clone)]
enum Val {
    Byte(Vec<u8>),
    Ascii(String),
    Short(u16),
    Long(u32),
    /// Numerator and denominator pairs.
    Rational(Vec<(u32, u32)>),
    Undefined(Vec<u8>),
}

impl Val {
    fn kind(&self) -> u16 {
        match self {
            Val::Byte(_) => 1,
            Val::Ascii(_) => 2,
            Val::Short(_) => 3,
            Val::Long(_) => 4,
            Val::Rational(_) => 5,
            Val::Undefined(_) => 7,
        }
    }

    fn count(&self) -> u32 {
        (match self {
            Val::Byte(v) | Val::Undefined(v) => v.len(),
            Val::Ascii(s) => s.len() + 1, // with its NUL
            Val::Short(_) | Val::Long(_) => 1,
            Val::Rational(v) => v.len(),
        }) as u32
    }

    fn bytes(&self, o: Order) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Val::Byte(v) | Val::Undefined(v) => out.extend_from_slice(v),
            Val::Ascii(s) => {
                out.extend_from_slice(s.as_bytes());
                out.push(0);
            }
            Val::Short(v) => o.put16(&mut out, *v),
            Val::Long(v) => o.put32(&mut out, *v),
            Val::Rational(v) => {
                for (n, d) in v {
                    o.put32(&mut out, *n);
                    o.put32(&mut out, *d);
                }
            }
        }
        out
    }
}

/// A tag and its value.
#[derive(Clone)]
struct Entry(u16, Val);

/// IFD0's camera fields and the EXIF IFD's. `size` is the exported
/// picture's, when known; `jpeg` adds what EXIF asks of a JPEG's block.
fn camera_entries(c: &Camera, jpeg: bool, size: Option<(u32, u32)>) -> (Vec<Entry>, Vec<Entry>) {
    let mut ifd0 = Vec::new();
    let mut exif = Vec::new();
    let text = |s: &Option<String>| s.clone().map(Val::Ascii);
    let ratio = |v: Option<(u32, u32)>| v.map(|r| Val::Rational(vec![r]));
    if let Some(v) = text(&c.make) {
        ifd0.push(Entry(MAKE, v));
    }
    if let Some(v) = text(&c.model) {
        ifd0.push(Entry(MODEL, v));
    }
    if let Some(v) = ratio(c.exposure) {
        exif.push(Entry(EXPOSURE_TIME, v));
    }
    if let Some(v) = ratio(c.f_number) {
        exif.push(Entry(F_NUMBER, v));
    }
    if let Some(iso) = c.iso {
        exif.push(Entry(ISO, Val::Short(iso)));
    }
    if let Some(v) = text(&c.taken) {
        exif.push(Entry(DATE_TIME_ORIGINAL, v));
    }
    if let Some(v) = ratio(c.focal_length) {
        exif.push(Entry(FOCAL_LENGTH, v));
    }
    if let Some(v) = text(&c.lens) {
        exif.push(Entry(LENS_MODEL, v));
    }
    if !exif.is_empty() {
        exif.push(Entry(EXIF_VERSION, Val::Undefined(b"0232".to_vec())));
        exif.push(Entry(FLASHPIX_VERSION, Val::Undefined(b"0100".to_vec())));
        // Uncalibrated: the ICC profile the export carries says what its
        // colors are (sRGB or another), which every reader goes by.
        exif.push(Entry(COLOR_SPACE, Val::Short(0xFFFF)));
        if let Some((w, h)) = size {
            exif.push(Entry(PIXEL_X, Val::Long(w)));
            exif.push(Entry(PIXEL_Y, Val::Long(h)));
        }
        if jpeg {
            // Y, Cb, Cr, as every JPEG glitchRx writes.
            exif.push(Entry(
                COMPONENTS_CONFIGURATION,
                Val::Undefined(vec![1, 2, 3, 0]),
            ));
            ifd0.push(Entry(YCBCR_POSITIONING, Val::Short(1)));
        }
    }
    (ifd0, exif)
}

/// The GPS IFD's entries.
fn gps_entries(g: &Gps) -> Vec<Entry> {
    let mut gps = vec![
        Entry(0, Val::Byte(vec![2, 3, 0, 0])), // GPSVersionID
        Entry(1, Val::Ascii((g.lat_ref as char).to_string())),
        Entry(2, Val::Rational(g.lat.to_vec())),
        Entry(3, Val::Ascii((g.lon_ref as char).to_string())),
        Entry(4, Val::Rational(g.lon.to_vec())),
    ];
    if let Some((below, alt)) = g.alt {
        gps.push(Entry(5, Val::Byte(vec![below])));
        gps.push(Entry(6, Val::Rational(vec![alt])));
    }
    gps
}

/// An IFD that starts `at` bytes into the file: its entries in tag order,
/// `next`, then the values too long to sit in an entry.
fn ifd(o: Order, entries: &mut [Entry], at: u32, next: u32) -> Vec<u8> {
    entries.sort_by_key(|e| e.0);
    let head = 2 + 12 * entries.len() + 4;
    let mut out = Vec::new();
    let mut data = Vec::new();
    o.put16(&mut out, entries.len() as u16);
    for Entry(tag, val) in entries.iter() {
        let b = val.bytes(o);
        o.put16(&mut out, *tag);
        o.put16(&mut out, val.kind());
        o.put32(&mut out, val.count());
        if b.len() <= 4 {
            out.extend_from_slice(&b);
            out.resize(out.len() + 4 - b.len(), 0);
        } else {
            // Word-aligned, as TIFF asks of offsets.
            if (at as usize + head + data.len()) % 2 == 1 {
                data.push(0);
            }
            o.put32(&mut out, at + (head + data.len()) as u32);
            data.extend_from_slice(&b);
        }
    }
    o.put32(&mut out, next);
    out.extend_from_slice(&data);
    if out.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// The sub-IFDs (EXIF, and GPS if given) laid out from `at`, and the
/// pointer entries IFD0 needs to find them.
fn sub_ifds(
    o: Order,
    mut exif: Vec<Entry>,
    gps: Option<Vec<Entry>>,
    at: u32,
) -> (Vec<u8>, Vec<Entry>) {
    let mut out = Vec::new();
    let mut pointers = Vec::new();
    if !exif.is_empty() {
        pointers.push(Entry(EXIF_IFD, Val::Long(at)));
        out = ifd(o, &mut exif, at, 0);
    }
    if let Some(mut gps) = gps {
        let gps_at = at + out.len() as u32;
        pointers.push(Entry(GPS_IFD, Val::Long(gps_at)));
        out.extend(ifd(o, &mut gps, gps_at, 0));
    }
    (out, pointers)
}

fn software() -> String {
    format!("glitchRx {}", env!("CARGO_PKG_VERSION"))
}

/// A whole EXIF block (a little-endian TIFF stream with no image), or None
/// when there is nothing to say. An export's pixels are already upright, so
/// its orientation is 1.
fn block(c: &Camera, gps: Option<&Gps>, jpeg: bool, size: Option<(u32, u32)>) -> Option<Vec<u8>> {
    let o = Order { le: true };
    let (mut ifd0, exif) = camera_entries(c, jpeg, size);
    if ifd0.is_empty() && exif.is_empty() && gps.is_none() {
        return None;
    }
    ifd0.push(Entry(ORIENTATION, Val::Short(1)));
    ifd0.push(Entry(SOFTWARE, Val::Ascii(software())));
    // IFD0's length does not depend on the pointers' values, so lay it out
    // once with stand-ins to learn where the sub-IFDs start, then for real.
    let pointers = usize::from(!exif.is_empty()) + usize::from(gps.is_some());
    let mut sizing = ifd0.clone();
    sizing.extend((0..pointers).map(|i| Entry(EXIF_IFD + i as u16, Val::Long(0))));
    let ifd0_len = ifd(o, &mut sizing, 8, 0).len() as u32;
    let (subs, pointers) = sub_ifds(o, exif, gps.map(gps_entries), 8 + ifd0_len);
    ifd0.extend(pointers);
    let mut out = b"II*\0".to_vec();
    o.put32(&mut out, 8);
    out.extend(ifd(o, &mut ifd0, 8, 0));
    debug_assert_eq!(out.len() as u32, 8 + ifd0_len);
    out.extend(subs);
    Some(out)
}

/// An exported file with the camera's fields in it, and the location when
/// `gps` is given. A format that cannot carry them, a file not laid out as
/// expected, or nothing to say, and it comes back as it was: the export
/// matters more than its metadata.
pub fn embed(bytes: Vec<u8>, format: Format, camera: &Camera, gps: Option<&Gps>) -> Vec<u8> {
    let out = match format {
        Format::Jpeg => {
            let size = crate::codec::jpeg_size(&bytes).map(|(w, h)| (w as u32, h as u32));
            block(camera, gps, true, size).and_then(|b| into_jpeg(&bytes, &b))
        }
        Format::Png => {
            // The header chunk's width and height, right after its type.
            let be = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
            let size = be(16).zip(be(20));
            block(camera, gps, false, size).and_then(|b| into_png(&bytes, &b))
        }
        Format::Tiff => into_tiff(&bytes, camera, gps, false),
        // A DNG from a raw carries the raw's own EXIF (rx-raw); one made
        // from anything else gets ours, as a TIFF does.
        Format::Dng => into_tiff(&bytes, camera, gps, true),
        // A bitmap has no place for metadata.
        Format::Webp | Format::Avif | Format::Raf | Format::Cr2 | Format::Bmp => None,
    };
    out.unwrap_or(bytes)
}

/// An exported picture with the camera info of `original` (the photo it
/// was made from), and its location when `location` is true.
pub fn carry(bytes: Vec<u8>, format: Format, original: &[u8], location: bool) -> Vec<u8> {
    let found = read(original);
    let gps = found.gps.as_ref().filter(|_| location);
    embed(bytes, format, &found.camera, gps)
}

/// An APP1 segment named `Exif`, after the start marker and a JFIF APP0 if
/// there is one.
fn into_jpeg(b: &[u8], block: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(&[0xFF, 0xD8]) || block.len() > JPEG_MAX {
        return None;
    }
    let mut at = 2;
    if b.get(2..4) == Some(&[0xFF, 0xE0]) {
        let len = u16::from_be_bytes([*b.get(4)?, *b.get(5)?]) as usize;
        at = 4 + len;
        if at > b.len() {
            return None;
        }
    }
    let len = (2 + 6 + block.len()) as u16;
    let mut out = Vec::with_capacity(b.len() + len as usize + 2);
    out.extend_from_slice(&b[..at]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(block);
    out.extend_from_slice(&b[at..]);
    Some(out)
}

/// An `eXIf` chunk (PNG 1.5's place for EXIF), right after the header.
fn into_png(b: &[u8], block: &[u8]) -> Option<Vec<u8>> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !b.starts_with(SIG) || b.get(12..16) != Some(b"IHDR") {
        return None;
    }
    let at = SIG.len() + 25; // the header chunk: length, type, 13 bytes, CRC
    if at > b.len() {
        return None;
    }
    let mut chunk = b"eXIf".to_vec();
    chunk.extend_from_slice(block);
    let crc = crc32fast::hash(&chunk);
    let mut out = Vec::with_capacity(b.len() + chunk.len() + 8);
    out.extend_from_slice(&b[..at]);
    out.extend_from_slice(&((chunk.len() - 4) as u32).to_be_bytes());
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&b[at..]);
    Some(out)
}

/// A TIFF keeps EXIF in its own first IFD. The sub-IFDs and a new copy of
/// IFD0 (its entries plus ours) are appended and the header pointed at it,
/// so no offset in the file moves. The file's own make, model, software and
/// orientation stay if it has them; the EXIF and GPS pointers are always
/// ours. With `only_if_bare`, a file that already names its camera (a DNG
/// from a raw) is left alone.
fn into_tiff(b: &[u8], c: &Camera, gps: Option<&Gps>, only_if_bare: bool) -> Option<Vec<u8>> {
    let o = match b.get(..4)? {
        b"II*\0" => Order { le: true },
        b"MM\0*" => Order { le: false },
        _ => return None, // not TIFF, or BigTIFF
    };
    let r = Tiff::of(b)?;
    let first = r.u32(b, 4)? as usize;
    let n = r.count(b, first)?;
    let old: Vec<&[u8]> = (0..n)
        .map(|i| b.get(first + 2 + i * 12..first + 14 + i * 12))
        .collect::<Option<_>>()?;
    let next = r.u32(b, first + 2 + n * 12)?;
    let tag_of = |e: &[u8]| r.u16(e, 0);
    let has = |tag: u16| old.iter().any(|e| tag_of(e) == Some(tag));
    if only_if_bare && has(MAKE) {
        return None;
    }

    let (camera0, exif) = camera_entries(c, false, None);
    if camera0.is_empty() && exif.is_empty() && gps.is_none() {
        return None;
    }
    let mut out = b.to_vec();
    if out.len() % 2 == 1 {
        out.push(0);
    }
    let (subs, pointers) = sub_ifds(
        o,
        exif,
        gps.map(gps_entries),
        u32::try_from(out.len()).ok()?,
    );
    out.extend(subs);

    // Ours that the file lacks, their long values placed before the IFD.
    let mut ours: Vec<Entry> = camera0.into_iter().filter(|e| !has(e.0)).collect();
    if !has(ORIENTATION) {
        ours.push(Entry(ORIENTATION, Val::Short(1)));
    }
    if !has(SOFTWARE) {
        ours.push(Entry(SOFTWARE, Val::Ascii(software())));
    }
    ours.extend(pointers);
    let mut raw: Vec<Vec<u8>> = old
        .iter()
        .filter(|e| !matches!(tag_of(e), Some(EXIF_IFD | GPS_IFD)))
        .map(|e| e.to_vec())
        .collect();
    for Entry(tag, val) in &ours {
        let bytes = val.bytes(o);
        let mut e = Vec::with_capacity(12);
        o.put16(&mut e, *tag);
        o.put16(&mut e, val.kind());
        o.put32(&mut e, val.count());
        if bytes.len() <= 4 {
            e.extend_from_slice(&bytes);
            e.resize(12, 0);
        } else {
            if out.len() % 2 == 1 {
                out.push(0);
            }
            o.put32(&mut e, u32::try_from(out.len()).ok()?);
            out.extend_from_slice(&bytes);
        }
        raw.push(e);
    }
    raw.sort_by_key(|e| tag_of(e).unwrap_or(0));
    if out.len() % 2 == 1 {
        out.push(0);
    }
    let new_first = u32::try_from(out.len()).ok()?;
    o.put16(&mut out, raw.len() as u16);
    for e in &raw {
        out.extend_from_slice(e);
    }
    o.put32(&mut out, next);
    let at = if o.le {
        new_first.to_le_bytes()
    } else {
        new_first.to_be_bytes()
    };
    out[4..8].copy_from_slice(&at);
    u32::try_from(out.len()).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{self, EncodeSettings};
    use crate::raster::Raster;

    fn x100v() -> Camera {
        Camera {
            make: Some("FUJIFILM".into()),
            model: Some("X100V".into()),
            lens: Some("XF23mmF2".into()),
            iso: Some(320),
            exposure: Some((1, 250)),
            f_number: Some((28, 10)),
            focal_length: Some((23, 1)),
            taken: Some("2026:04:12 14:42:31".into()),
        }
    }

    fn where_() -> Gps {
        Gps {
            lat_ref: b'N',
            lat: [(38, 1), (53, 1), (2340, 100)],
            lon_ref: b'W',
            lon: [(77, 1), (2, 1), (1230, 100)],
            alt: Some((0, (125, 10))),
        }
    }

    fn sample() -> Raster {
        let bytes = (0..16 * 12)
            .flat_map(|i| [(i * 3) as u8, (i * 5) as u8, (i * 7) as u8])
            .collect();
        Raster::new(16, 12, bytes)
    }

    fn encoded(format: Format) -> Vec<u8> {
        codec::encode_with(&sample(), format, None, &EncodeSettings::default()).unwrap()
    }

    /// An original with the camera and location in it, as a camera's JPEG.
    fn camera_jpeg() -> Vec<u8> {
        embed(
            encoded(Format::Jpeg),
            Format::Jpeg,
            &x100v(),
            Some(&where_()),
        )
    }

    #[test]
    fn what_is_written_reads_back() {
        for format in [Format::Jpeg, Format::Png, Format::Tiff] {
            for gps in [None, Some(where_())] {
                let out = embed(encoded(format), format, &x100v(), gps.as_ref());
                let found = read(&out);
                assert_eq!(found.camera, x100v(), "{format}");
                assert_eq!(found.gps, gps, "{format}");
            }
        }
    }

    #[test]
    fn the_picture_is_untouched() {
        for format in [Format::Jpeg, Format::Png, Format::Tiff] {
            let plain = encoded(format);
            let out = embed(plain.clone(), format, &x100v(), Some(&where_()));
            assert_ne!(out, plain);
            let (a, b) = (codec::decode(&plain).unwrap(), codec::decode(&out).unwrap());
            assert_eq!(a.raster, b.raster, "{format}");
            assert_eq!(b.orientation, 1, "{format}");
        }
    }

    #[test]
    fn location_only_when_asked() {
        let original = camera_jpeg();
        for format in [Format::Jpeg, Format::Png, Format::Tiff] {
            let off = read(&carry(encoded(format), format, &original, false));
            assert_eq!(off.camera, x100v());
            assert_eq!(off.gps, None, "{format}");
            let on = read(&carry(encoded(format), format, &original, true));
            assert_eq!(on.gps, Some(where_()), "{format}");
        }
    }

    #[test]
    fn nothing_known_changes_nothing() {
        let plain = encoded(Format::Jpeg);
        // An original with no camera info (the test fixtures' kind).
        assert_eq!(carry(plain.clone(), Format::Jpeg, &plain, true), plain);
        assert_eq!(
            embed(plain.clone(), Format::Jpeg, &Camera::default(), None),
            plain
        );
        // Formats that carry nothing yet, and a file not what it says.
        for f in [Format::Webp, Format::Avif, Format::Png, Format::Tiff] {
            assert_eq!(
                embed(plain.clone(), f, &x100v(), Some(&where_())),
                plain,
                "{f}"
            );
        }
    }

    #[test]
    fn a_big_endian_original_reads() {
        // meta's test block: big-endian, orientation 6, a latitude but no
        // longitude, so no location (both are needed).
        let found = read_block(&crate::meta::tests::exif(false));
        assert_eq!(found, Found::default());
        let mut t = Vec::new();
        t.extend_from_slice(b"MM\0*");
        t.extend_from_slice(&8u32.to_be_bytes());
        t.extend_from_slice(&1u16.to_be_bytes());
        t.extend_from_slice(&MAKE.to_be_bytes());
        t.extend_from_slice(&2u16.to_be_bytes());
        t.extend_from_slice(&4u32.to_be_bytes());
        t.extend_from_slice(b"Abc\0");
        t.extend_from_slice(&0u32.to_be_bytes());
        assert_eq!(read_block(&t).camera.make.as_deref(), Some("Abc"));
    }

    #[test]
    fn broken_files_read_as_nothing() {
        for junk in [
            &b""[..],
            b"\xFF\xD8",
            b"II*\0\xFF\xFF\xFF\xFF",
            b"\x89PNG\r\n\x1a\n",
        ] {
            assert_eq!(read(junk), Found::default());
        }
        // A truncated block: every prefix reads without a panic.
        let full = camera_jpeg();
        for n in 0..full.len().min(400) {
            let _ = read(&full[..n]);
        }
    }

    #[test]
    fn a_dng_that_names_its_camera_keeps_its_own() {
        // A TIFF with a make stands in for a DNG made from a raw.
        let named = embed(encoded(Format::Tiff), Format::Tiff, &x100v(), None);
        assert_eq!(
            embed(
                named.clone(),
                Format::Dng,
                &Camera::default(),
                Some(&where_())
            ),
            named
        );
        // A bare one (a DNG from a JPEG) gets ours.
        let bare = encoded(Format::Tiff);
        assert_eq!(
            read(&embed(bare, Format::Dng, &x100v(), None)).camera,
            x100v()
        );
    }
}
