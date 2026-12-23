//! The setlists' pictures (0.10.0): extra pictures jams use beside the
//! photo, such as the vocoder's.
//!
//! The server keeps every picture it is given, by fingerprint, in its own
//! folder on disk ([`default_dir`]: `~/.local/share/glitchrx/pictures`),
//! so a setlist's pictures are still there after a restart. Each is the
//! file as it came, named by its fingerprint's hex digits (`HEX.jpg`,
//! `.png` or `.tif`). In memory it holds the ones in use: the file (for
//! saving into projects), the decoded pixels (for rendering) and a small
//! thumbnail (for the Pictures card), loaded from disk when first asked
//! for. A request's setlist names its pictures by fingerprint, and renders
//! get the ones it names ([`PictureStore::for_recipe`]). A fingerprint the
//! server has nowhere is a missing picture: previews pass that jam
//! through, exports refuse.
//!
//! The same picture given twice is kept once. Past [`MAX_HELD`] in memory,
//! the picture used longest ago is let go there (it stays on disk).
//! Nothing is ever deleted from the folder: another setlist may use it.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use glitchrx_core::codec::{self, EncodeSettings, Format};
use glitchrx_core::picture::{self, Pictures};
use glitchrx_core::{Raster, Recipe};
use serde::Serialize;

use crate::api::{ApiError, ApiResult};
use crate::panics::{Hold as _, survive};

/// Pictures held in memory at once: about 70 MB each at 24 MP.
const MAX_HELD: usize = 48;
/// The longer side of a thumbnail, in pixels: sharp at 64 CSS pixels on a
/// 3x phone.
const THUMB_SIDE: usize = 192;
/// The extensions a kept picture may have, as [`ext`] names them.
const EXTS: [&str; 3] = ["jpg", "png", "tif"];

/// `$XDG_DATA_HOME/glitchrx/pictures`, or `~/.local/share/glitchrx/pictures`:
/// pictures are data, not settings, so they do not go beside the presets.
pub fn default_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("glitchrx").join("pictures"))
}

/// The extension a picture file is kept under, from its first bytes.
fn ext(bytes: &[u8]) -> &'static str {
    match Format::sniff(bytes) {
        Some(Format::Png) => "png",
        Some(Format::Tiff) => "tif",
        Some(Format::Bmp) => "bmp",
        _ => "jpg",
    }
}

/// What the GUI is told about a picture.
#[derive(Debug, Clone, Serialize)]
pub struct PictureInfo {
    pub id: String,
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// The file's size in bytes.
    pub size: usize,
}

struct Held {
    info: PictureInfo,
    file: Arc<Vec<u8>>,
    thumb: Arc<Vec<u8>>,
}

#[derive(Default)]
struct Inner {
    held: BTreeMap<String, Held>,
    decoded: Pictures,
    /// Fingerprints, used longest ago first.
    order: VecDeque<String>,
}

impl Inner {
    fn touch(&mut self, id: &str) {
        if let Some(i) = self.order.iter().position(|o| o == id) {
            let id = self.order.remove(i).unwrap_or_default();
            self.order.push_back(id);
        }
    }

    /// Hold a decoded picture, letting go of the one used longest ago when
    /// full.
    fn hold(&mut self, held: Held, raster: Raster) {
        let id = held.info.id.clone();
        if self.held.contains_key(&id) {
            return;
        }
        while self.order.len() >= MAX_HELD {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            self.held.remove(&old);
            let keep: Vec<&str> = self.held.keys().map(String::as_str).collect();
            self.decoded = self.decoded.only(keep.into_iter());
        }
        self.decoded.insert(id.clone(), Arc::new(raster));
        self.held.insert(id.clone(), held);
        self.order.push_back(id);
    }
}

#[derive(Default)]
pub struct PictureStore {
    inner: Mutex<Inner>,
    /// Where pictures are kept between runs; none keeps them in memory only
    /// (tests).
    dir: Option<PathBuf>,
}

impl PictureStore {
    /// Pictures in memory only.
    pub fn new() -> PictureStore {
        PictureStore::default()
    }

    /// Pictures kept in `dir` (made when the first one comes).
    pub fn in_dir(dir: PathBuf) -> PictureStore {
        PictureStore {
            dir: Some(dir),
            ..PictureStore::default()
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.hold()
    }

    /// Keep a picture file, named `name`: decoded, fingerprinted, written
    /// to the folder and thumbnailed here (slow: call off the async
    /// runtime). A picture already kept answers with the name given now.
    pub fn add(&self, name: &str, bytes: Vec<u8>) -> ApiResult<PictureInfo> {
        let (id, raster) = picture::decode(&bytes).map_err(|e| ApiError::bad(e.to_string()))?;
        if let Some(info) = self.info(&id) {
            return Ok(PictureInfo {
                name: name.to_string(),
                ..info
            });
        }
        if let Some(dir) = &self.dir
            && let Err(e) = write(dir, &id, &bytes)
        {
            // Still usable until the server stops; say why it will not last.
            tracing::warn!("could not keep picture {name} in {}: {e}", dir.display());
        }
        let info = self.hold(&id, name, bytes, raster)?;
        Ok(info)
    }

    /// Thumbnail and hold a decoded picture in memory.
    fn hold(&self, id: &str, name: &str, bytes: Vec<u8>, raster: Raster) -> ApiResult<PictureInfo> {
        let thumb = thumbnail(&raster)?;
        let info = PictureInfo {
            id: id.to_string(),
            name: name.to_string(),
            width: raster.width,
            height: raster.height,
            size: bytes.len(),
        };
        let held = Held {
            info: info.clone(),
            file: Arc::new(bytes),
            thumb: Arc::new(thumb),
        };
        self.lock().hold(held, raster);
        Ok(info)
    }

    /// Make sure a picture is in memory, from the folder if need be;
    /// whether it is now. Decoding happens outside the lock.
    fn load(&self, id: &str) -> bool {
        if self.lock().held.contains_key(id) {
            return true;
        }
        let (Some(dir), Some(hex)) = (&self.dir, picture::hex(id)) else {
            return false;
        };
        for e in EXTS {
            let path = dir.join(format!("{hex}.{e}"));
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            // A file changed by hand is not this picture, and one that
            // breaks its reader is missing.
            let read = survive(&format!("reading {}", path.display()), || {
                picture::decode(&bytes)
            });
            match read {
                Some(Ok((found, raster))) if found == id => {
                    return self
                        .hold(id, &format!("picture.{e}"), bytes, raster)
                        .is_ok();
                }
                _ => tracing::warn!("{} is not the picture its name says", path.display()),
            }
        }
        false
    }

    /// What the server knows of a picture, if it has it.
    pub fn info(&self, id: &str) -> Option<PictureInfo> {
        self.load(id)
            .then(|| self.lock().held.get(id).map(|h| h.info.clone()))
            .flatten()
    }

    pub fn thumb(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        self.load(id)
            .then(|| self.lock().held.get(id).map(|h| h.thumb.clone()))
            .flatten()
    }

    /// The pictures `recipe` names (its jams' and its `[pictures]`), for
    /// rendering it. They share the store's recent fits. One not in memory
    /// is read from the folder first (once after a restart).
    pub fn for_recipe(&self, recipe: &Recipe) -> Pictures {
        let mut ids = recipe.picture_ids();
        ids.extend(recipe.pictures.keys().cloned());
        for id in &ids {
            self.load(id);
        }
        let mut inner = self.lock();
        for id in &ids {
            inner.touch(id);
        }
        inner.decoded.only(ids.iter().map(String::as_str))
    }

    /// The files of the pictures in `recipe`'s `[pictures]`, for a project.
    pub fn files_for(&self, recipe: &Recipe) -> Vec<(String, Arc<Vec<u8>>)> {
        for id in recipe.pictures.keys() {
            self.load(id);
        }
        let inner = self.lock();
        recipe
            .pictures
            .keys()
            .filter_map(|id| inner.held.get(id).map(|h| (id.clone(), h.file.clone())))
            .collect()
    }
}

/// Write a picture into `dir` as `HEX.ext`: whole to a side file, then
/// renamed, so a crash never leaves half of one under its real name.
fn write(dir: &Path, id: &str, bytes: &[u8]) -> std::io::Result<()> {
    let hex = picture::hex(id).ok_or_else(|| std::io::Error::other("not a fingerprint"))?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{hex}.{}", ext(bytes)));
    if path.exists() {
        return Ok(());
    }
    let part = dir.join(format!("{hex}.part"));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, &path)
}

/// A small JPEG of the picture for the GUI.
fn thumbnail(r: &Raster) -> ApiResult<Vec<u8>> {
    let small = r.downscale(THUMB_SIDE, THUMB_SIDE);
    let settings = EncodeSettings {
        quality: Some(80),
        ..EncodeSettings::default()
    };
    codec::encode_with(&small, Format::Jpeg, None, &settings)
        .map_err(|e| ApiError::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(seed: u8) -> Vec<u8> {
        let bytes = (0..30 * 20 * 3)
            .map(|i| (i as u8).wrapping_mul(seed))
            .collect();
        codec::encode(&Raster::new(30, 20, bytes), Format::Png, None).unwrap()
    }

    #[test]
    fn the_same_picture_is_held_once_and_found_by_recipes() {
        let s = PictureStore::new();
        let a = s.add("a.png", png(3)).unwrap();
        let again = s.add("copy.png", png(3)).unwrap();
        assert_eq!(a.id, again.id);
        assert_eq!(again.name, "copy.png", "answered with the name given now");
        let mut r = Recipe::default();
        r.pictures.insert(a.id.clone(), "a.png".into());
        assert!(s.for_recipe(&r).contains(&a.id));
        assert_eq!(s.files_for(&r).len(), 1);
        assert!(s.thumb(&a.id).is_some());
        assert!(s.add("bad.png", vec![1, 2, 3]).is_err());
    }

    #[test]
    fn pictures_outlive_the_server_in_their_folder() {
        let dir = std::env::temp_dir().join(format!("glitchrx-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = PictureStore::in_dir(dir.clone())
            .add("a.png", png(5))
            .unwrap();
        let hex = picture::hex(&a.id).unwrap();
        assert!(dir.join(format!("{hex}.png")).is_file());
        // A new store, as after a restart: found on disk, by fingerprint.
        let again = PictureStore::in_dir(dir.clone());
        let mut r = Recipe::default();
        r.pictures.insert(a.id.clone(), "a.png".into());
        assert!(again.for_recipe(&r).contains(&a.id));
        assert_eq!(again.info(&a.id).unwrap().width, 30);
        // A file changed by hand is not that picture.
        std::fs::write(dir.join(format!("{hex}.png")), png(7)).unwrap();
        assert!(PictureStore::in_dir(dir.clone()).info(&a.id).is_none());
        // Not a fingerprint: never a path.
        assert!(again.info("blake3:../../etc").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
