//! Smushed pictures (0.10.0): the pictures the open setlists' smushes
//! pressed their jams into, by fingerprint (see `glitchrx_core::smush`).
//!
//! Held in memory only, a few at a time: a smush is made on this server
//! (`POST /api/docs/{id}/smush`) or comes out of a project, and goes back
//! into a project when it is saved. A 16-bit canvas of 24 MP is about
//! 144 MB, so only the latest [`KEEP`] are kept; undo far enough past
//! those and the render says the smushed picture is missing.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use glitchrx_core::raster::Picture;
use glitchrx_core::recipe::Recipe;
use glitchrx_core::smush;

/// How many smushed pictures are kept: the one in use, the one before it
/// (for undo), and one more.
const KEEP: usize = 3;

struct Held {
    id: String,
    picture: Arc<Picture>,
    /// Its PNG, once encoded (on making it, or when a project is saved).
    png: Option<Arc<Vec<u8>>>,
}

#[derive(Default)]
pub struct Smushes {
    held: Mutex<VecDeque<Held>>,
}

impl Smushes {
    fn lock(&self) -> MutexGuard<'_, VecDeque<Held>> {
        self.held.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Hold a picture (and its PNG, if encoded already) under its
    /// fingerprint, most recent first.
    pub fn insert(&self, id: String, picture: Arc<Picture>, png: Option<Arc<Vec<u8>>>) {
        let mut held = self.lock();
        let png = match held.iter().position(|h| h.id == id) {
            Some(i) => held.remove(i).and_then(|h| h.png).or(png),
            None => png,
        };
        held.push_front(Held { id, picture, png });
        held.truncate(KEEP);
    }

    /// The picture `id`, if held; it becomes the most recent.
    pub fn get(&self, id: &str) -> Option<Arc<Picture>> {
        let mut held = self.lock();
        let i = held.iter().position(|h| h.id == id)?;
        let h = held.remove(i)?;
        let picture = h.picture.clone();
        held.push_front(h);
        Some(picture)
    }

    /// Fill `recipe`'s smush with its picture, when held.
    pub fn load(&self, recipe: &mut Recipe) {
        if let Some(s) = &mut recipe.smush {
            s.loaded = smush::Loaded(self.get(&s.picture));
        }
    }

    /// The PNG of picture `id` for a project, encoded once and kept.
    pub fn png(&self, id: &str) -> Option<glitchrx_core::Result<Arc<Vec<u8>>>> {
        let picture = {
            let held = self.lock();
            let h = held.iter().find(|h| h.id == id)?;
            if let Some(png) = &h.png {
                return Some(Ok(png.clone()));
            }
            h.picture.clone()
        };
        // Encoded outside the lock: a large canvas takes a while.
        Some(smush::encode(&picture).map(|png| {
            let png = Arc::new(png);
            if let Some(h) = self.lock().iter_mut().find(|h| h.id == id) {
                h.png = Some(png.clone());
            }
            png
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glitchrx_core::raster::Raster;

    fn picture(v: u8) -> Arc<Picture> {
        Arc::new(Picture::Eight(Raster::new(2, 1, vec![v; 6])))
    }

    #[test]
    fn keeps_the_latest_and_encodes_once() {
        let s = Smushes::default();
        for v in 0..4 {
            let p = picture(v);
            s.insert(smush::fingerprint(&p), p, None);
        }
        let first = smush::fingerprint(&picture(0));
        assert!(s.get(&first).is_none(), "the oldest went");
        let last = smush::fingerprint(&picture(3));
        let png = s.png(&last).unwrap().unwrap();
        assert!(Arc::ptr_eq(&png, &s.png(&last).unwrap().unwrap()));
        let (id, back) = smush::decode(&png).unwrap();
        assert_eq!((id, &back), (last, picture(3).as_ref()));
    }
}
