//! Small pictures from big files, without reading them whole (Open's
//! thumbnails, 0.10.1). Each reader seeks to the few bytes it needs:
//!
//! - **RAF, CR2 and DNG:** the JPEG the camera (or the converter) stored
//!   inside. Its place is in the file's header or its TIFF directories.
//! - **Uncompressed TIFF:** no preview inside, but every row sits at a
//!   known offset, so only the rows a thumbnail needs are read: about 480
//!   of them, a few MB of a 400 MB scan.
//!
//! Anything else (a compressed or tiled TIFF, a DNG without a JPEG
//! preview, an unusual header) answers `Err`, and the caller reads the
//! file whole as before.
//!
//! Each reader comes twice: by path, and `_from` any `Read + Seek`, which
//! is how the fuzzer hands it bytes in memory (`fuzz/fuzz_targets/peek.rs`).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use glitchrx_core::{Raster, codec};

/// The most rows of a TIFF read for each row of the picture made.
const ROWS_EACH: usize = 4;

/// The largest preview or table read from a file. Previews are a few MB;
/// a larger claim is a damaged or hostile header.
const MAX_READ: u64 = 64 << 20;

/// Fail with `msg` unless `ok`.
fn ensure(ok: bool, msg: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(msg.to_string()))
    }
}

/// How long a file is, by going to its end.
fn length(f: &mut impl Seek) -> io::Result<u64> {
    let size = f.seek(SeekFrom::End(0))?;
    f.rewind()?;
    Ok(size)
}

/// Read `len` bytes at `off`, if they lie inside the file, `size` long.
fn read_at(f: &mut (impl Read + Seek), size: u64, off: u64, len: u64) -> io::Result<Vec<u8>> {
    ensure(
        len <= MAX_READ && off.saturating_add(len) <= size,
        "out of range",
    )?;
    f.seek(SeekFrom::Start(off))?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

/// A raw's embedded JPEG and the orientation its container gives (1 when
/// it gives none), chosen by the file's extension.
pub fn embedded_jpeg(path: &Path, side: usize) -> io::Result<(Vec<u8>, u8)> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "raf" => raf_preview(path).map(|j| (j, 1)),
        "cr2" => cr2_preview(path),
        "dng" => dng_preview(path, side),
        _ => Err(io::Error::other("no embedded preview for this type")),
    }
}

/// The JPEG preview Fujifilm embeds in every RAF (from photoRx's
/// `media::raf_preview`). The header is fixed: the magic
/// "FUJIFILMCCD-RAW", then at byte 84 the preview's offset and at 88 its
/// length, both big-endian u32. Its orientation is in its own EXIF.
pub fn raf_preview(path: &Path) -> io::Result<Vec<u8>> {
    raf_preview_from(File::open(path)?)
}

/// [`raf_preview`] from any reader.
pub fn raf_preview_from(mut f: impl Read + Seek) -> io::Result<Vec<u8>> {
    let len = length(&mut f)?;
    let mut head = [0u8; 92];
    f.read_exact(&mut head)?;
    ensure(head.starts_with(b"FUJIFILMCCD-RAW"), "not a RAF file")?;
    let off = u32::from_be_bytes([head[84], head[85], head[86], head[87]]) as u64;
    let size = u32::from_be_bytes([head[88], head[89], head[90], head[91]]) as u64;
    ensure(size > 0, "RAF has no preview")?;
    let jpeg = read_at(&mut f, len, off, size)?;
    ensure(jpeg.starts_with(&[0xFF, 0xD8]), "RAF preview is not a JPEG")?;
    Ok(jpeg)
}

/// The full-size JPEG Canon embeds in every CR2, and the photo's
/// orientation (after photoRx's `media::cr2_preview`). A CR2 is a TIFF
/// file with "CR" at byte 8, whose first directory describes the preview:
/// StripOffsets and StripByteCounts say where its JPEG is.
pub fn cr2_preview(path: &Path) -> io::Result<(Vec<u8>, u8)> {
    cr2_preview_from(File::open(path)?)
}

/// [`cr2_preview`] from any reader.
pub fn cr2_preview_from(f: impl Read + Seek) -> io::Result<(Vec<u8>, u8)> {
    let mut t = Tiff::open(f)?;
    ensure(&t.head[8..10] == b"CR", "not a CR2 file")?;
    let ifd = t.ifd(t.first)?;
    let off = t
        .one(&ifd, STRIP_OFFSETS)?
        .ok_or_else(|| io::Error::other("CR2 has no preview"))?;
    let len = t
        .one(&ifd, STRIP_BYTE_COUNTS)?
        .ok_or_else(|| io::Error::other("CR2 has no preview"))?;
    let jpeg = t.read_at(off, len)?;
    ensure(jpeg.starts_with(&[0xFF, 0xD8]), "CR2 preview is not a JPEG")?;
    Ok((jpeg, t.orientation(&ifd)))
}

/// A DNG's JPEG preview. A DNG is a TIFF file whose directories (the
/// first, those it lists as SubIFDs, and the next) hold the raw picture
/// and one or more previews, marked NewSubfileType 1. A JPEG one has
/// Compression 7 (or 6) in a single strip, 8 bits a sample. Of those, the
/// smallest still at least `side` on its long side is read, since less to
/// read is faster; with none that large, the largest.
pub fn dng_preview(path: &Path, side: usize) -> io::Result<(Vec<u8>, u8)> {
    dng_preview_from(File::open(path)?, side)
}

/// [`dng_preview`] from any reader.
pub fn dng_preview_from(f: impl Read + Seek, side: usize) -> io::Result<(Vec<u8>, u8)> {
    let mut t = Tiff::open(f)?;
    let first = t.ifd(t.first)?;
    ensure(first.get(DNG_VERSION).is_some(), "not a DNG file")?;
    let orientation = t.orientation(&first);

    // Every directory a preview may be in.
    let mut dirs = vec![first.clone()];
    if let Some(e) = first.get(SUB_IFDS) {
        for off in t.values(e)?.into_iter().take(16) {
            dirs.push(t.ifd(off)?);
        }
    }
    if first.next != 0 {
        dirs.push(t.ifd(first.next)?);
    }

    // (long side, offset, length) of each JPEG preview.
    let mut found = Vec::new();
    for d in &dirs {
        let is_preview = t.one(d, NEW_SUBFILE_TYPE)? == Some(1);
        let jpeg = matches!(t.one(d, COMPRESSION)?, Some(6 | 7));
        let eight = t.one(d, BITS_PER_SAMPLE)? == Some(8);
        if !(is_preview && jpeg && eight) {
            continue;
        }
        let long = t
            .one(d, WIDTH)?
            .unwrap_or(0)
            .max(t.one(d, HEIGHT)?.unwrap_or(0));
        // One strip; an old-style JPEG (Compression 6) may name its stream
        // with JPEGInterchangeFormat instead.
        let strips = match (d.get(STRIP_OFFSETS), d.get(STRIP_BYTE_COUNTS)) {
            (Some(o), Some(c)) if o.count == 1 && c.count == 1 => {
                Some((t.values(o)?[0], t.values(c)?[0]))
            }
            _ => None,
        };
        let place = match strips {
            Some(p) => Some(p),
            None => match (t.one(d, JPEG_IF)?, t.one(d, JPEG_IF_LENGTH)?) {
                (Some(o), Some(l)) => Some((o, l)),
                _ => None,
            },
        };
        if let Some((off, len)) = place {
            found.push((long, off, len));
        }
    }
    let side = side as u64;
    let pick = found
        .iter()
        .filter(|p| p.0 >= side)
        .min_by_key(|p| p.0)
        .or_else(|| found.iter().max_by_key(|p| p.0))
        .ok_or_else(|| io::Error::other("DNG has no JPEG preview"))?;
    let jpeg = t.read_at(pick.1, pick.2)?;
    ensure(jpeg.starts_with(&[0xFF, 0xD8]), "DNG preview is not a JPEG")?;
    Ok((jpeg, orientation))
}

/// An uncompressed TIFF read a row at a time: up to [`ROWS_EACH`] rows
/// spread through each band of the picture, averaged together and across
/// to fit `2 * side` pixels, so the thumbnail's last shrink still smooths
/// a little. Only
/// plain files: one image of 8- or 16-bit RGB or gray, in strips, unsigned,
/// red-green-blue together (PlanarConfiguration 1). Returns the picture
/// and the orientation.
pub fn sampled_tiff(path: &Path, side: usize) -> io::Result<(Raster, u8)> {
    sampled_tiff_from(File::open(path)?, side)
}

/// [`sampled_tiff`] from any reader.
pub fn sampled_tiff_from(f: impl Read + Seek, side: usize) -> io::Result<(Raster, u8)> {
    let mut t = Tiff::open(f)?;
    let d = t.ifd(t.first)?;
    ensure(t.one(&d, COMPRESSION)?.unwrap_or(1) == 1, "compressed")?;
    ensure(d.get(TILE_WIDTH).is_none(), "tiled")?;
    ensure(t.one(&d, PLANAR)?.unwrap_or(1) == 1, "planar")?;
    ensure(
        t.one(&d, SAMPLE_FORMAT)?.unwrap_or(1) == 1,
        "not unsigned integers",
    )?;
    let w = t.one(&d, WIDTH)?.unwrap_or(0) as usize;
    let h = t.one(&d, HEIGHT)?.unwrap_or(0) as usize;
    ensure(w > 0 && h > 0, "no size")?;
    // A picture too large to open gets no thumbnail, as when read whole;
    // `InvalidData` tells the caller not to read it whole only to learn so.
    if w.saturating_mul(h) > codec::MAX_PIXELS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("this picture is {w}x{h}, too large to open"),
        ));
    }
    let spp = t.one(&d, SAMPLES_PER_PIXEL)?.unwrap_or(1) as usize;
    let photometric = t.one(&d, PHOTOMETRIC)?.unwrap_or(u64::MAX);
    ensure(
        (photometric == 2 && spp >= 3) || (photometric == 1 && spp >= 1),
        "not RGB or gray",
    )?;
    let bits = match d.get(BITS_PER_SAMPLE) {
        Some(e) => t.values(e)?,
        None => vec![1],
    };
    ensure(
        bits.iter().all(|&b| b == bits[0]) && matches!(bits[0], 8 | 16),
        "not 8 or 16 bits",
    )?;
    let bytes = (bits[0] / 8) as usize;
    let rows_per_strip = t
        .one(&d, ROWS_PER_STRIP)?
        .unwrap_or(h as u64)
        .clamp(1, h as u64) as usize;
    let offsets = match d.get(STRIP_OFFSETS) {
        Some(e) => t.values(e)?,
        None => Vec::new(),
    };
    ensure(
        offsets.len() == h.div_ceil(rows_per_strip),
        "strips do not cover the picture",
    )?;
    let row_bytes = w * spp * bytes;
    // Before a row's memory is asked for: many samples a pixel would make
    // one far larger than the file claiming them.
    ensure(row_bytes as u64 <= t.len, "rows longer than the file")?;
    let orientation = t.orientation(&d);

    // The size read: within twice the thumbnail's box, never larger.
    let most = 2 * side;
    let (ow, oh) = if w <= most && h <= most {
        (w, h)
    } else if w >= h {
        (most, (h * most / w).max(1))
    } else {
        ((w * most / h).max(1), most)
    };
    // Which byte of a sample is its top 8 bits.
    let top = if bytes == 2 && t.le { 1 } else { 0 };
    // Rows read for each row made, spread through the band it covers: one
    // row alone aliases on glitched pictures, whose rows often differ.
    let k = (h / oh).clamp(1, ROWS_EACH);
    let mut row = vec![0u8; row_bytes];
    let mut sums = vec![0u32; ow * 3];
    let mut counts = vec![0u32; ow];
    let mut rgb = Vec::with_capacity(ow * oh * 3);
    for oy in 0..oh {
        sums.fill(0);
        counts.fill(0);
        for j in 0..k {
            let r = ((oy * 2 * k + 2 * j + 1) * h / (2 * k * oh)).min(h - 1);
            let off = offsets[r / rows_per_strip] + ((r % rows_per_strip) * row_bytes) as u64;
            ensure(
                off.saturating_add(row_bytes as u64) <= t.len,
                "row out of range",
            )?;
            t.f.seek(SeekFrom::Start(off))?;
            t.f.read_exact(&mut row)?;
            for ox in 0..ow {
                // Add up the pixels this column covers.
                let x0 = ox * w / ow;
                let x1 = ((ox + 1) * w / ow).max(x0 + 1);
                for x in x0..x1 {
                    let px = &row[x * spp * bytes..];
                    for c in 0..3 {
                        // Gray has one sample: it stands for all three.
                        let sample = if photometric == 1 { 0 } else { c };
                        sums[ox * 3 + c] += px[sample * bytes + top] as u32;
                    }
                }
                counts[ox] += (x1 - x0) as u32;
            }
        }
        for ox in 0..ow {
            let n = counts[ox];
            rgb.extend((0..3).map(|c| ((sums[ox * 3 + c] + n / 2) / n) as u8));
        }
    }
    Ok((Raster::new(ow, oh, rgb), orientation))
}

// The TIFF tags read here.
const NEW_SUBFILE_TYPE: u16 = 0x00FE;
const WIDTH: u16 = 0x0100;
const HEIGHT: u16 = 0x0101;
const BITS_PER_SAMPLE: u16 = 0x0102;
const COMPRESSION: u16 = 0x0103;
const PHOTOMETRIC: u16 = 0x0106;
const STRIP_OFFSETS: u16 = 0x0111;
const ORIENTATION: u16 = 0x0112;
const SAMPLES_PER_PIXEL: u16 = 0x0115;
const ROWS_PER_STRIP: u16 = 0x0116;
const STRIP_BYTE_COUNTS: u16 = 0x0117;
const PLANAR: u16 = 0x011C;
const TILE_WIDTH: u16 = 0x0142;
const SUB_IFDS: u16 = 0x014A;
const SAMPLE_FORMAT: u16 = 0x0153;
const JPEG_IF: u16 = 0x0201;
const JPEG_IF_LENGTH: u16 = 0x0202;
const DNG_VERSION: u16 = 0xC612;

/// One directory entry: its type, count, and the four bytes that hold the
/// value itself or, when it is larger, where it is.
#[derive(Clone, Copy)]
struct Entry {
    kind: u16,
    count: u32,
    raw: [u8; 4],
}

/// One image file directory: its entries, and the next directory's
/// offset (0 for none).
#[derive(Clone)]
struct Ifd {
    entries: Vec<(u16, Entry)>,
    next: u64,
}

impl Ifd {
    fn get(&self, tag: u16) -> Option<Entry> {
        self.entries
            .iter()
            .find(|(t, _)| *t == tag)
            .map(|&(_, e)| e)
    }
}

/// A classic (not Big) TIFF file, read by seeking: never whole.
struct Tiff<F> {
    f: F,
    /// Little-endian ("II") or big ("MM").
    le: bool,
    len: u64,
    /// The first 16 bytes (a CR2 marks itself at byte 8).
    head: [u8; 16],
    /// The first directory's offset.
    first: u64,
}

impl<F: Read + Seek> Tiff<F> {
    fn open(mut f: F) -> io::Result<Tiff<F>> {
        let len = length(&mut f)?;
        let mut head = [0u8; 16];
        f.read_exact(&mut head)?;
        let le = match &head[..4] {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return Err(io::Error::other("not a classic TIFF file")),
        };
        let mut t = Tiff {
            f,
            le,
            len,
            head,
            first: 0,
        };
        t.first = t.u32(&head[4..8]) as u64;
        Ok(t)
    }

    fn read_at(&mut self, off: u64, len: u64) -> io::Result<Vec<u8>> {
        read_at(&mut self.f, self.len, off, len)
    }

    fn u16(&self, b: &[u8]) -> u16 {
        let b = [b[0], b[1]];
        if self.le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    }

    fn u32(&self, b: &[u8]) -> u32 {
        let b = [b[0], b[1], b[2], b[3]];
        if self.le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    }

    /// The directory at `off`: a count, that many 12-byte entries, then
    /// the next directory's offset.
    fn ifd(&mut self, off: u64) -> io::Result<Ifd> {
        let count = self.read_at(off, 2)?;
        let n = self.u16(&count) as u64;
        ensure(n > 0 && n < 1024, "implausible directory")?;
        let body = self.read_at(off + 2, n * 12 + 4)?;
        let entries = body[..(n * 12) as usize]
            .chunks_exact(12)
            .map(|e| {
                let entry = Entry {
                    kind: self.u16(&e[2..4]),
                    count: self.u32(&e[4..8]),
                    raw: [e[8], e[9], e[10], e[11]],
                };
                (self.u16(&e[0..2]), entry)
            })
            .collect();
        let next = self.u32(&body[(n * 12) as usize..]) as u64;
        Ok(Ifd { entries, next })
    }

    /// An entry's values, for the integer types (BYTE, SHORT, LONG, IFD):
    /// from the entry itself when they fit in four bytes, else from where
    /// it points.
    fn values(&mut self, e: Entry) -> io::Result<Vec<u64>> {
        let size: usize = match e.kind {
            1 => 1,
            3 => 2,
            4 | 13 => 4,
            _ => return Err(io::Error::other("not an integer tag")),
        };
        let n = e.count as usize;
        ensure(
            n > 0 && (n as u64) * (size as u64) <= MAX_READ,
            "implausible count",
        )?;
        let bytes = if n * size <= 4 {
            e.raw[..n * size].to_vec()
        } else {
            let at = self.u32(&e.raw) as u64;
            self.read_at(at, (n * size) as u64)?
        };
        Ok(bytes
            .chunks_exact(size)
            .map(|b| match size {
                1 => b[0] as u64,
                2 => self.u16(b) as u64,
                _ => self.u32(b) as u64,
            })
            .collect())
    }

    /// A tag's first value, if the directory has it.
    fn one(&mut self, d: &Ifd, tag: u16) -> io::Result<Option<u64>> {
        match d.get(tag) {
            Some(e) => Ok(self.values(e)?.first().copied()),
            None => Ok(None),
        }
    }

    /// The directory's orientation (1 to 8), 1 when it has none.
    fn orientation(&mut self, d: &Ifd) -> u8 {
        match self.one(d, ORIENTATION) {
            Ok(Some(o @ 1..=8)) => o as u8,
            _ => 1,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    /// A small JPEG, as a camera's preview would be.
    pub(crate) fn jpeg(w: usize, h: usize) -> Vec<u8> {
        let r = Raster::new(w, h, vec![128; w * h * 3]);
        crate::render::preview_jpeg(&r, 90).unwrap()
    }

    /// A RAF's fixed header pointing at `preview`, then the preview.
    pub(crate) fn raf(preview: &[u8]) -> Vec<u8> {
        let mut f = vec![0u8; 100];
        f[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
        f[84..88].copy_from_slice(&100u32.to_be_bytes());
        f[88..92].copy_from_slice(&(preview.len() as u32).to_be_bytes());
        f.extend_from_slice(preview);
        f
    }

    /// A little-endian TIFF with one directory of `(tag, type, values)`,
    /// then `data` (the entries' offsets count from where it starts).
    fn tiff(head8: &[u8; 8], entries: &[(u16, u16, Vec<u32>)], data: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(b"II*\0");
        f.extend_from_slice(&16u32.to_le_bytes());
        f.extend_from_slice(head8);
        let n = entries.len();
        // Arrays too long for an entry go after the directory.
        let mut extra = Vec::new();
        let extra_at = 16 + 2 + n * 12 + 4;
        f.extend_from_slice(&(n as u16).to_le_bytes());
        for (tag, kind, vals) in entries {
            f.extend_from_slice(&tag.to_le_bytes());
            f.extend_from_slice(&kind.to_le_bytes());
            f.extend_from_slice(&(vals.len() as u32).to_le_bytes());
            let size = if *kind == 3 { 2 } else { 4 };
            if vals.len() * size <= 4 {
                let mut raw = [0u8; 4];
                for (i, v) in vals.iter().enumerate() {
                    if size == 2 {
                        raw[i * 2..i * 2 + 2].copy_from_slice(&(*v as u16).to_le_bytes());
                    } else {
                        raw.copy_from_slice(&v.to_le_bytes());
                    }
                }
                f.extend_from_slice(&raw);
            } else {
                f.extend_from_slice(&((extra_at + extra.len()) as u32).to_le_bytes());
                for v in vals {
                    if size == 2 {
                        extra.extend_from_slice(&(*v as u16).to_le_bytes());
                    } else {
                        extra.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
        }
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&extra);
        f.extend_from_slice(data);
        f
    }

    /// Where `data` starts in a [`tiff`] with `n` entries and `extra`
    /// bytes of arrays.
    fn data_at(n: usize, extra: usize) -> u32 {
        (16 + 2 + n * 12 + 4 + extra) as u32
    }

    /// A CR2 whose first directory names `preview` and orientation 6.
    pub(crate) fn cr2(preview: &[u8]) -> Vec<u8> {
        let at = data_at(3, 0);
        tiff(
            b"CR\x02\0\0\0\0\0",
            &[
                (0x111, 4, vec![at]),
                (0x112, 3, vec![6]),
                (0x117, 4, vec![preview.len() as u32]),
            ],
            preview,
        )
    }

    #[test]
    fn raf_and_cr2_previews_are_found_in_their_headers() {
        let dir = tempfile::tempdir().unwrap();
        let preview = jpeg(64, 48);
        let a = dir.path().join("a.RAF");
        fs::write(&a, raf(&preview)).unwrap();
        assert_eq!(raf_preview(&a).unwrap(), preview);
        let b = dir.path().join("b.cr2");
        fs::write(&b, cr2(&preview)).unwrap();
        assert_eq!(cr2_preview(&b).unwrap(), (preview, 6));
    }

    #[test]
    fn a_broken_header_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let mut bad = raf(&jpeg(8, 8));
        bad[88..92].copy_from_slice(&u32::MAX.to_be_bytes());
        let a = dir.path().join("a.raf");
        fs::write(&a, &bad).unwrap();
        assert!(raf_preview(&a).is_err());
        let t = dir.path().join("t.tif");
        fs::write(&t, b"II*\0\xff\xff\xff\xff").unwrap();
        assert!(sampled_tiff(&t, 240).is_err());
    }

    /// The phone DNG among the raw fixtures (`just raw-fixtures`): its
    /// preview is a JPEG in the first directory, 672 x 504. The fixtures
    /// are not in git or the release's source, so without it that half is
    /// skipped, as the other raw tests are.
    #[test]
    fn a_dng_preview_is_found_in_its_directories() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/raw/IMG_20190918_164153.dng");
        if path.exists() {
            let (jpeg, _) = dng_preview(&path, 240).unwrap();
            let img = glitchrx_core::codec::decode_scaled(&jpeg, None).unwrap();
            assert_eq!(img.raster.width.max(img.raster.height), 672);
        } else {
            eprintln!("skipped: IMG_20190918_164153.dng is missing (run `just raw-fixtures`)");
        }
        // Not a DNG: refused, so the caller reads it whole.
        let dir = tempfile::tempdir().unwrap();
        let b = dir.path().join("b.dng");
        fs::write(&b, cr2(&jpeg(64, 48))).unwrap();
        assert!(dng_preview(&b, 240).is_err());
    }

    /// An uncompressed RGB TIFF, 8 or 16 bits, `rows_per_strip` rows a strip:
    /// red rising down the rows, green across the columns.
    fn plain_tiff(w: usize, h: usize, sixteen: bool, rows_per_strip: usize) -> Vec<u8> {
        let bytes = if sixteen { 2 } else { 1 };
        let mut pixels = Vec::new();
        for y in 0..h {
            for x in 0..w {
                for v in [y * 255 / (h - 1), x * 255 / (w - 1), 7] {
                    if sixteen {
                        pixels.extend_from_slice(&((v as u16) * 257).to_le_bytes());
                    } else {
                        pixels.push(v as u8);
                    }
                }
            }
        }
        let strips = h.div_ceil(rows_per_strip);
        let n = 9;
        let extra = if strips > 1 { strips * 4 } else { 0 } + 6; // offsets, and bits (3 SHORTs)
        let at = data_at(n, extra);
        let offsets: Vec<u32> = (0..strips)
            .map(|s| at + (s * rows_per_strip * w * 3 * bytes) as u32)
            .collect();
        let bits = (8 * bytes) as u32;
        tiff(
            &[0; 8],
            &[
                (0x100, 4, vec![w as u32]),
                (0x101, 4, vec![h as u32]),
                (0x102, 3, vec![bits, bits, bits]),
                (0x103, 3, vec![1]),
                (0x106, 3, vec![2]),
                (0x111, 4, offsets),
                (0x112, 3, vec![1]),
                (0x115, 3, vec![3]),
                (0x116, 4, vec![rows_per_strip as u32]),
            ],
            &pixels,
        )
    }

    #[test]
    fn an_uncompressed_tiff_is_read_a_row_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        for (sixteen, rps) in [(false, 1), (false, 7), (true, 3), (true, 100)] {
            let p = dir.path().join("p.tif");
            fs::write(&p, plain_tiff(100, 60, sixteen, rps)).unwrap();
            // A box of 20: 40 x 24 read.
            let (r, o) = sampled_tiff(&p, 20).unwrap();
            assert_eq!((r.width, r.height, o), (40, 24, 1));
            let px = |x: usize, y: usize| &r.bytes[(y * r.width + x) * 3..][..3];
            // Red follows the row, green the column, blue stays.
            assert!(px(0, 0)[0] < 10 && px(0, 23)[0] > 245, "{sixteen} {rps}");
            assert!(px(0, 0)[1] < 10 && px(39, 0)[1] > 245);
            assert_eq!(px(20, 12)[2], 7);
        }
    }

    #[test]
    fn a_tiff_too_large_to_open_is_refused_without_reading_it() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("big.tif");
        // 20000 x 20000 claimed, no pixels: refused from the header alone.
        fs::write(
            &p,
            tiff(
                &[0; 8],
                &[(0x100, 4, vec![20000]), (0x101, 4, vec![20000])],
                &[],
            ),
        )
        .unwrap();
        let e = sampled_tiff(&p, 240).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_compressed_tiff_is_left_to_the_full_decoder() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = plain_tiff(10, 10, false, 10);
        // Compression is the fourth entry: make it LZW (5).
        let at = 16 + 2 + 3 * 12 + 8;
        f[at..at + 2].copy_from_slice(&5u16.to_le_bytes());
        let p = dir.path().join("p.tif");
        fs::write(&p, f).unwrap();
        assert!(sampled_tiff(&p, 240).is_err());
    }
}
