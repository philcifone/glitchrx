//! Open's thumbnails (0.10.1), made the way photoRx's grid makes its own
//! (photoRx SPEC 3.4 and 3.5), so a large folder of raws fills quickly:
//!
//! - **Only the preview is read.** A RAF, CR2 or DNG carries a JPEG the
//!   camera made, and a project its own preview; a thumbnail reads that,
//!   a few hundred KB, instead of the whole 30 to 100 MB file. An
//!   uncompressed TIFF has none, so only the rows it needs are read
//!   ([`crate::peek`]). Other files are read whole, as before (a JPEG is
//!   its own preview).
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
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use glitchrx_core::{Raster, codec};

use crate::panics::survive;
use crate::peek;
use glitchrx_core::project::{self, Project};
use glitchrx_core::scan;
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
                tracing::debug!("kept thumbnail of {}", path.display());
                return Ok(bytes);
            }
        }
        // A request dropped while it waits (Open scrolled on) gives up its
        // place here, before any work is done.
        let _turn = self.gate.acquire().await.map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || {
            // A file that breaks its reader has no thumbnail; Open goes on.
            let jpeg = survive(&format!("a thumbnail of {}", path.display()), || {
                make(&path)
            })
            .unwrap_or_else(|| Err("this file could not be read".into()))
            .inspect_err(|e| tracing::warn!("no thumbnail of {}: {e}", path.display()))?;
            tracing::debug!("made a thumbnail of {}", path.display());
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

/// Make a thumbnail, reading as little of the file as it can
/// ([`crate::peek`]): a raw's own JPEG, a project's stored preview, or the
/// rows of an uncompressed TIFF it needs. Anything else, or a file whose
/// insides are not as expected, is read whole, as before 0.10.1.
pub fn make(path: &Path) -> Result<Vec<u8>, String> {
    let raster = match peeked(path)? {
        Some(r) => r,
        None => {
            let mut bytes = fs::read(path).map_err(|e| e.to_string())?;
            if project::is_project(&bytes) {
                let p = Project::from_bytes(&bytes).map_err(|e| e.to_string())?;
                bytes = p.preview.unwrap_or(p.original);
            } else if scan::is_scan(&bytes) {
                let s = scan::read(io::Cursor::new(&bytes)).map_err(|e| e.to_string())?;
                bytes = s.positive;
            }
            codec::decode_scaled(&bytes, Some((SIDE, SIDE)))
                .map_err(|e| e.to_string())?
                .raster
        }
    };
    crate::render::preview_jpeg(&raster, 75)
}

/// The small picture from a partial read, `None` to read it whole, or an
/// error when the partial read already shows it cannot be opened.
fn peeked(path: &Path) -> Result<Option<Raster>, String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // A JPEG somewhere inside, and the orientation its container gives.
    let (jpeg, orientation) = match ext.as_str() {
        "raf" | "cr2" | "dng" => match peek::embedded_jpeg(path, SIDE) {
            Ok(found) => found,
            Err(_) => return Ok(None),
        },
        "glrx" => {
            let preview = File::open(path)
                .ok()
                .and_then(|f| project::preview_of(io::BufReader::new(f)).ok().flatten());
            match preview {
                Some(jpeg) => (jpeg, 1),
                None => return Ok(None),
            }
        }
        "snrx" => {
            let preview = File::open(path)
                .ok()
                .and_then(|f| scan::preview_of(io::BufReader::new(f)).ok().flatten());
            match preview {
                Some(jpeg) => (jpeg, 1),
                None => return Ok(None),
            }
        }
        "tif" | "tiff" => {
            return match peek::sampled_tiff(path, SIDE) {
                Ok((r, orientation)) => Ok(Some(r.downscale(SIDE, SIDE).orient(orientation))),
                Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(e.to_string()),
                Err(_) => Ok(None),
            };
        }
        _ => return Ok(None),
    };
    // A preview that will not decode: the whole file may still.
    let Ok(img) = codec::decode_scaled(&jpeg, Some((SIDE, SIDE))) else {
        return Ok(None);
    };
    // The container's orientation, unless the JPEG had its own.
    Ok(Some(if img.orientation == 1 {
        img.raster.orient(orientation)
    } else {
        img.raster
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::peek::tests::{cr2, jpeg, raf};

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
    fn a_broken_raw_is_read_whole_and_fails_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let mut bad = raf(&jpeg(8, 8));
        bad[88..92].copy_from_slice(&u32::MAX.to_be_bytes());
        let a = dir.path().join("a.raf");
        fs::write(&a, &bad).unwrap();
        // No preview found, so the whole file is tried: no photo either.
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
