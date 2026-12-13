//! Open's thumbnails (0.10.1), made the way photoRx's grid makes its own
//! (photoRx SPEC 3.4 and 3.5), so a large folder of raws fills quickly:
//!
//! - **Only the preview is read.** A RAF or CR2 carries a JPEG the camera
//!   made; its offset and length sit in the file's header, so a thumbnail
//!   reads a few MB instead of the whole 30 to 60 MB raw. Other files are
//!   read whole, as before (a DNG's preview hides in a sub-IFD that varies
//!   by camera, and a JPEG is its own preview).
//! - **Decoded at 1/8 scale.** libjpeg-turbo can stop at 1/2, 1/4 or 1/8
//!   of a JPEG's size, straight from its DCT coefficients, skipping most of
//!   the work (`codec::decode_scaled` picks the smallest scale that still
//!   covers the box).
//! - **Kept on disk** (`~/.cache/glitchrx/thumbs`), named for the file's
//!   path, size and modification time, so a folder shown once comes back at
//!   once, and a changed file gets a new thumbnail.
//! - **A few at a time.** At most [`AT_ONCE`] are made together; the rest
//!   wait their turn in the order asked. Open draws only the rows in view,
//!   and a row scrolled away drops its requests, so what is on screen comes
//!   first.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use glitchrx_core::codec;
use glitchrx_core::project::{self, Project};
use tokio::sync::Semaphore;

/// The box a thumbnail fits in, in pixels: sharp at Open's 120 to 200 px
/// cells on most screens.
pub const SIDE: usize = 240;
/// Thumbnails made at once. More only makes a spinning disk seek between
/// files; a raw's developed fallback is serialized in core anyway.
const AT_ONCE: usize = 4;
/// Raised when thumbnails are made differently, so old ones are not served.
const VERSION: u32 = 1;
/// A kept thumbnail not shown for this long is removed at startup.
const KEEP_FOR: Duration = Duration::from_secs(90 * 24 * 60 * 60);
/// A thumbnail's file is touched when shown, at most this often, so the
/// sweep above keeps what is in use.
const TOUCH_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// `$XDG_CACHE_HOME/glitchrx/thumbs`, or `~/.cache/glitchrx/thumbs`:
/// thumbnails can always be made again, so they are cache, not data.
pub fn default_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("glitchrx").join("thumbs"))
}

/// Makes and keeps Open's thumbnails.
pub struct Thumbs {
    /// Where they are kept; none keeps nothing (tests).
    dir: Option<PathBuf>,
    /// The turns for making one (see [`AT_ONCE`]). Tokio's semaphore is
    /// fair: waiters are served first come, first served.
    gate: Semaphore,
}

impl Default for Thumbs {
    fn default() -> Thumbs {
        Thumbs {
            dir: None,
            gate: Semaphore::new(AT_ONCE),
        }
    }
}

impl Thumbs {
    /// Keep thumbnails in `dir` (made on the first one), and sweep out old
    /// ones in the background.
    pub fn in_dir(dir: PathBuf) -> Thumbs {
        let swept = dir.clone();
        std::thread::spawn(move || sweep(&swept, KEEP_FOR));
        Thumbs {
            dir: Some(dir),
            ..Thumbs::default()
        }
    }

    /// A JPEG thumbnail of the photo or project at `path` (canonical).
    pub async fn get(&self, path: PathBuf) -> Result<Vec<u8>, String> {
        // Kept already: no turn needed.
        let kept = self.dir.as_ref().map(|d| d.join(name_for(&path)));
        if let Some(file) = kept.clone() {
            let hit = tokio::task::spawn_blocking(move || read_kept(&file))
                .await
                .map_err(|e| e.to_string())?;
            if let Some(bytes) = hit {
                return Ok(bytes);
            }
        }
        // A request dropped while it waits (Open scrolled on) gives up its
        // place here, before any work is done.
        let _turn = self.gate.acquire().await.map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || {
            let jpeg = make(&path)?;
            if let Some(file) = kept {
                // A cache that cannot be written only costs speed.
                let _ = keep(&file, &jpeg);
            }
            Ok(jpeg)
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

/// The kept file's name: a hash of the path, size, modification time and
/// [`VERSION`], under a folder of its first two hex digits (256 folders,
/// so none grows huge). A file that cannot be read gets a name that
/// matches nothing, and is made (and fails) as usual.
fn name_for(path: &Path) -> PathBuf {
    let mut h = blake3::Hasher::new();
    h.update(&VERSION.to_le_bytes());
    h.update(path.as_os_str().as_encoded_bytes());
    if let Ok(meta) = fs::metadata(path) {
        h.update(&meta.len().to_le_bytes());
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        h.update(&mtime.to_le_bytes());
    }
    let hex = h.finalize().to_hex();
    PathBuf::from(&hex[..2]).join(format!("{}.jpg", &hex[..32]))
}

/// A kept thumbnail, touched if it has not been for a day.
fn read_kept(file: &Path) -> Option<Vec<u8>> {
    let bytes = fs::read(file).ok()?;
    let now = SystemTime::now();
    let stale = fs::metadata(file)
        .and_then(|m| m.modified())
        .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > TOUCH_AFTER));
    if stale && let Ok(f) = File::options().write(true).open(file) {
        let _ = f.set_modified(now);
    }
    Some(bytes)
}

/// Write a thumbnail beside its final name, then rename it into place, so
/// a reader never sees half a file.
fn keep(file: &Path, jpeg: &[u8]) -> io::Result<()> {
    let folder = file.parent().ok_or_else(|| io::Error::other("no folder"))?;
    fs::create_dir_all(folder)?;
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    io::Write::write_all(&mut tmp, jpeg)?;
    tmp.persist(file).map_err(|e| e.error)?;
    Ok(())
}

/// Remove kept thumbnails older than `age`, and the temporary files a
/// crash may have left.
fn sweep(dir: &Path, age: Duration) {
    let Ok(folders) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for folder in folders.flatten() {
        let Ok(files) = fs::read_dir(folder.path()) else {
            continue;
        };
        for f in files.flatten() {
            let old = f
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).is_ok_and(|a| a > age));
            if old {
                let _ = fs::remove_file(f.path());
            }
        }
    }
}

/// Make a thumbnail: from a raw's own preview when it has one this can
/// find, else from the whole file, as before 0.10.1.
pub fn make(path: &Path) -> Result<Vec<u8>, String> {
    let raster = match embedded_preview(path) {
        Some((jpeg, orientation)) => {
            let img = codec::decode_scaled(&jpeg, Some((SIDE, SIDE))).map_err(|e| e.to_string())?;
            // The container's orientation, unless the JPEG had its own.
            if img.orientation == 1 {
                img.raster.orient(orientation)
            } else {
                img.raster
            }
        }
        None => {
            let mut bytes = fs::read(path).map_err(|e| e.to_string())?;
            if project::is_project(&bytes) {
                let p = Project::from_bytes(&bytes).map_err(|e| e.to_string())?;
                bytes = p.preview.unwrap_or(p.original);
            }
            codec::decode_scaled(&bytes, Some((SIDE, SIDE)))
                .map_err(|e| e.to_string())?
                .raster
        }
    };
    crate::render::preview_jpeg(&raster, 75)
}

/// A raw's embedded JPEG and the orientation its container gives (1 when
/// it gives none), by its extension: RAF and CR2. `None` for anything
/// else, or a file whose header does not read as expected.
fn embedded_preview(path: &Path) -> Option<(Vec<u8>, u8)> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "raf" => raf_preview(path).ok().map(|j| (j, 1)),
        "cr2" => cr2_preview(path).ok(),
        _ => None,
    }
}

/// Fail with `msg` unless `ok`.
fn ensure(ok: bool, msg: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(msg.to_string()))
    }
}

/// The JPEG preview Fujifilm embeds in every RAF (from photoRx's
/// `media::raf_preview`). The header is fixed: the magic
/// "FUJIFILMCCD-RAW", then at byte 84 the preview's offset and at 88 its
/// length, both big-endian u32. Its orientation is in its own EXIF.
fn raf_preview(path: &Path) -> io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut head = [0u8; 92];
    f.read_exact(&mut head)?;
    ensure(head.starts_with(b"FUJIFILMCCD-RAW"), "not a RAF file")?;
    let off = u32::from_be_bytes([head[84], head[85], head[86], head[87]]) as u64;
    let size = u32::from_be_bytes([head[88], head[89], head[90], head[91]]) as u64;
    ensure(
        size > 0 && size < 64 << 20 && off.saturating_add(size) <= len,
        "RAF preview out of range",
    )?;
    f.seek(SeekFrom::Start(off))?;
    let mut jpeg = vec![0u8; size as usize];
    f.read_exact(&mut jpeg)?;
    ensure(jpeg.starts_with(&[0xFF, 0xD8]), "RAF preview is not a JPEG")?;
    Ok(jpeg)
}

/// The full-size JPEG Canon embeds in every CR2, and the photo's
/// orientation (from photoRx's `media::cr2_preview`). A CR2 is a TIFF
/// file: an 8-byte header ("II*\0", then the offset of the first IFD),
/// "CR" at byte 8, and a chain of IFDs (image file directories: lists of
/// 12-byte tag entries). The first IFD describes the preview:
/// StripOffsets (0x111) and StripByteCounts (0x117) say where its JPEG is,
/// and Orientation (0x112) which way up the photo is. Only the header,
/// that IFD and the JPEG are read.
fn cr2_preview(path: &Path) -> io::Result<(Vec<u8>, u8)> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut head = [0u8; 16];
    f.read_exact(&mut head)?;
    let le = match &head[..4] {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return Err(io::Error::other("not a TIFF-based file")),
    };
    ensure(&head[8..10] == b"CR", "not a CR2 file")?;
    let u16_at = |b: &[u8]| {
        let b = [b[0], b[1]];
        if le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    };
    let u32_at = |b: &[u8]| {
        let b = [b[0], b[1], b[2], b[3]];
        if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };

    // The first IFD: a count, then that many 12-byte entries.
    f.seek(SeekFrom::Start(u32_at(&head[4..8]) as u64))?;
    let mut count = [0u8; 2];
    f.read_exact(&mut count)?;
    let count = u16_at(&count) as usize;
    ensure(count > 0 && count < 512, "implausible IFD entry count")?;
    let mut entries = vec![0u8; count * 12];
    f.read_exact(&mut entries)?;

    let (mut off, mut size, mut orient) = (None, None, 1u32);
    for e in entries.chunks_exact(12) {
        let (tag, kind) = (u16_at(&e[0..2]), u16_at(&e[2..4]));
        // A single value sits in the entry itself: a SHORT (type 3) in its
        // first two bytes, a LONG (type 4) in all four.
        let value = match kind {
            3 => u16_at(&e[8..10]) as u32,
            4 => u32_at(&e[8..12]),
            _ => continue,
        };
        match tag {
            0x0111 => off = Some(value as u64),
            0x0117 => size = Some(value as u64),
            0x0112 => orient = value,
            _ => {}
        }
    }
    let (Some(off), Some(size)) = (off, size) else {
        return Err(io::Error::other("CR2 has no preview in its first IFD"));
    };
    ensure(
        size > 0 && size < 64 << 20 && off.saturating_add(size) <= len,
        "CR2 preview out of range",
    )?;
    f.seek(SeekFrom::Start(off))?;
    let mut jpeg = vec![0u8; size as usize];
    f.read_exact(&mut jpeg)?;
    ensure(jpeg.starts_with(&[0xFF, 0xD8]), "CR2 preview is not a JPEG")?;
    let orientation = if (1..=8).contains(&orient) {
        orient as u8
    } else {
        1
    };
    Ok((jpeg, orientation))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small JPEG, as a camera's preview would be.
    fn jpeg(w: usize, h: usize) -> Vec<u8> {
        let r = glitchrx_core::Raster::new(w, h, vec![128; w * h * 3]);
        crate::render::preview_jpeg(&r, 90).unwrap()
    }

    /// A RAF's fixed header pointing at `preview`, then the preview.
    fn raf(preview: &[u8]) -> Vec<u8> {
        let mut f = vec![0u8; 100];
        f[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
        f[84..88].copy_from_slice(&100u32.to_be_bytes());
        f[88..92].copy_from_slice(&(preview.len() as u32).to_be_bytes());
        f.extend_from_slice(preview);
        f
    }

    /// A little-endian CR2 whose first IFD names `preview` and orientation 6.
    fn cr2(preview: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(b"II*\0");
        f.extend_from_slice(&16u32.to_le_bytes()); // the first IFD's offset
        f.extend_from_slice(b"CR\x02\0\0\0\0\0");
        let data = 16 + 2 + 3 * 12 + 4;
        f.extend_from_slice(&3u16.to_le_bytes());
        let entry = |f: &mut Vec<u8>, tag: u16, kind: u16, value: u32| {
            f.extend_from_slice(&tag.to_le_bytes());
            f.extend_from_slice(&kind.to_le_bytes());
            f.extend_from_slice(&1u32.to_le_bytes());
            f.extend_from_slice(&value.to_le_bytes());
        };
        entry(&mut f, 0x0111, 4, data as u32);
        entry(&mut f, 0x0112, 3, 6);
        entry(&mut f, 0x0117, 4, preview.len() as u32);
        f.extend_from_slice(&0u32.to_le_bytes()); // no next IFD
        f.extend_from_slice(preview);
        f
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
    fn a_cr2_preview_is_turned_by_its_orientation() {
        let dir = tempfile::tempdir().unwrap();
        let b = dir.path().join("b.cr2");
        fs::write(&b, cr2(&jpeg(64, 48))).unwrap();
        let thumb = make(&b).unwrap();
        let img = codec::decode_scaled(&thumb, None).unwrap();
        // Orientation 6 turns it a quarter: portrait.
        assert_eq!((img.raster.width, img.raster.height), (48, 64));
    }

    #[test]
    fn a_broken_header_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let mut bad = raf(&jpeg(8, 8));
        bad[88..92].copy_from_slice(&u32::MAX.to_be_bytes());
        let a = dir.path().join("a.raf");
        fs::write(&a, &bad).unwrap();
        assert!(raf_preview(&a).is_err());
        // And no preview found means the whole file is tried, which here
        // is no photo either.
        assert!(make(&a).is_err());
    }

    #[tokio::test]
    async fn a_thumbnail_is_kept_and_a_changed_file_gets_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("p.jpg");
        fs::write(&photo, jpeg(64, 48)).unwrap();
        let cache = dir.path().join("cache");
        let thumbs = Thumbs {
            dir: Some(cache.clone()),
            ..Thumbs::default()
        };
        let first = thumbs.get(photo.clone()).await.unwrap();
        let kept = cache.join(name_for(&photo));
        assert_eq!(fs::read(&kept).unwrap(), first);
        // A different file at the same path is a different name.
        fs::write(&photo, jpeg(32, 32)).unwrap();
        assert_ne!(name_for(&photo), kept.strip_prefix(&cache).unwrap());
    }

    #[test]
    fn the_sweep_removes_only_old_thumbnails() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("ab");
        fs::create_dir_all(&folder).unwrap();
        let old = folder.join("old.jpg");
        let new = folder.join("new.jpg");
        fs::write(&old, b"x").unwrap();
        fs::write(&new, b"x").unwrap();
        let long_ago = SystemTime::now() - Duration::from_secs(100 * 24 * 60 * 60);
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        sweep(dir.path(), KEEP_FOR);
        assert!(!old.exists());
        assert!(new.exists());
    }
}
