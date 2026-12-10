//! The setlists' pictures (0.10.0): extra pictures jams use beside the
//! photo, such as the vocoder's.
//!
//! The server holds every picture it is given, by fingerprint, for as long
//! as it runs, as it holds open photos: the file as it came (for saving
//! into projects), the decoded pixels (for rendering) and a small
//! thumbnail (for the Pictures card). A request's setlist names its
//! pictures by fingerprint, and renders get the ones it names
//! ([`PictureStore::for_recipe`]). A fingerprint the server does not hold
//! is a missing picture: previews pass that jam through, exports refuse.
//!
//! The same picture given twice is held once. Past [`MAX_HELD`], the
//! picture used longest ago is let go.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use glitchrx_core::codec::{self, EncodeSettings, Format};
use glitchrx_core::picture::{self, Pictures};
use glitchrx_core::{Raster, Recipe};
use serde::Serialize;

use crate::api::{ApiError, ApiResult};

/// Pictures held at once: about 70 MB each at 24 MP.
const MAX_HELD: usize = 48;
/// The longer side of a thumbnail, in pixels: sharp at 64 CSS pixels on a
/// 3x phone.
const THUMB_SIDE: usize = 192;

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
}

#[derive(Default)]
pub struct PictureStore {
    inner: Mutex<Inner>,
}

impl PictureStore {
    pub fn new() -> PictureStore {
        PictureStore::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hold a picture file, named `name`: decoded, fingerprinted and
    /// thumbnailed here (slow: call off the async runtime).
    pub fn add(&self, name: &str, bytes: Vec<u8>) -> ApiResult<PictureInfo> {
        let (id, raster) = picture::decode(&bytes).map_err(|e| ApiError::bad(e.to_string()))?;
        if let Some(h) = self.lock().held.get(&id) {
            return Ok(h.info.clone());
        }
        let thumb = thumbnail(&raster)?;
        let info = PictureInfo {
            id: id.clone(),
            name: name.to_string(),
            width: raster.width,
            height: raster.height,
            size: bytes.len(),
        };
        let mut inner = self.lock();
        // Another request may have added it meanwhile.
        if let Some(h) = inner.held.get(&id) {
            return Ok(h.info.clone());
        }
        while inner.order.len() >= MAX_HELD {
            if let Some(old) = inner.order.pop_front() {
                inner.held.remove(&old);
                inner.decoded = inner.decoded.only(
                    inner
                        .held
                        .keys()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .into_iter(),
                );
            }
        }
        inner.decoded.insert(id.clone(), Arc::new(raster));
        inner.held.insert(
            id.clone(),
            Held {
                info: info.clone(),
                file: Arc::new(bytes),
                thumb: Arc::new(thumb),
            },
        );
        inner.order.push_back(id);
        Ok(info)
    }

    /// What the server knows of a picture, if it holds it.
    pub fn info(&self, id: &str) -> Option<PictureInfo> {
        self.lock().held.get(id).map(|h| h.info.clone())
    }

    pub fn thumb(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        self.lock().held.get(id).map(|h| h.thumb.clone())
    }

    /// The pictures `recipe` names (its jams' and its `[pictures]`), for
    /// rendering it. They share the store's recent fits.
    pub fn for_recipe(&self, recipe: &Recipe) -> Pictures {
        let mut ids = recipe.picture_ids();
        ids.extend(recipe.pictures.keys().cloned());
        let mut inner = self.lock();
        for id in &ids {
            inner.touch(id);
        }
        inner.decoded.only(ids.iter().map(String::as_str))
    }

    /// The files of the pictures in `recipe`'s `[pictures]`, for a project.
    pub fn files_for(&self, recipe: &Recipe) -> Vec<(String, Arc<Vec<u8>>)> {
        let inner = self.lock();
        recipe
            .pictures
            .keys()
            .filter_map(|id| inner.held.get(id).map(|h| (id.clone(), h.file.clone())))
            .collect()
    }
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
        assert_eq!(again.name, "a.png", "the first name stays");
        let mut r = Recipe::default();
        r.pictures.insert(a.id.clone(), "a.png".into());
        assert!(s.for_recipe(&r).contains(&a.id));
        assert_eq!(s.files_for(&r).len(), 1);
        assert!(s.thumb(&a.id).is_some());
        assert!(s.add("bad.png", vec![1, 2, 3]).is_err());
    }
}
