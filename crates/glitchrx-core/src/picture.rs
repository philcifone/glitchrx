//! Pictures (0.10.0): extra pictures a setlist's jams use beside the photo,
//! such as the vocoder's second picture.
//!
//! A jam names its picture by a *fingerprint* of the picture's pixels
//! (`blake3:` and 32 hex digits), never by a path, so a setlist replays to
//! the same bytes wherever the picture comes from: a file beside the
//! setlist, an upload, or the `pictures/` folder of a `.glrx`. The
//! fingerprint is of the decoded pixels rather than the file, so removing a
//! picture's location (which rewrites its metadata, not its pixels) keeps
//! it.
//!
//! [`Pictures`] holds the decoded pictures a render can use, by
//! fingerprint, and fits each to the canvas the jams run on, keeping the
//! last few fits so a live preview does not redo them on every change.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::codec::{self, Format};
use crate::error::{Error, Result};
use crate::raster::Raster;

/// What every fingerprint starts with: the hash it was made with.
pub const PREFIX: &str = "blake3:";
/// Hex digits after the prefix: 128 bits, far beyond any chance of two
/// pictures sharing one.
const DIGITS: usize = 32;
/// Fits kept for reuse (see [`Pictures::fitted`]): a preview and an export
/// of two pictures, with room to spare.
const KEEP: usize = 6;

/// The fingerprint of a picture's pixels: its size and bytes, hashed.
pub fn fingerprint(r: &Raster) -> String {
    let mut h = blake3::Hasher::new();
    h.update(&(r.width as u64).to_le_bytes());
    h.update(&(r.height as u64).to_le_bytes());
    h.update(&r.bytes);
    format!("{PREFIX}{}", &h.finalize().to_hex()[..DIGITS])
}

/// Whether `s` is a fingerprint, as [`fingerprint`] writes them.
pub fn is_id(s: &str) -> bool {
    s.strip_prefix(PREFIX).is_some_and(|hex| {
        hex.len() == DIGITS && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The hex digits of a fingerprint (for file names), or `None` if it is
/// not one.
pub fn hex(id: &str) -> Option<&str> {
    is_id(id).then(|| &id[PREFIX.len()..])
}

/// Decode a picture file: its fingerprint and pixels, upright, at 8 bits.
/// Raw photos are refused: how one develops is a setting of its own, which
/// a picture does not have.
pub fn decode(bytes: &[u8]) -> Result<(String, Raster)> {
    match Format::sniff(bytes) {
        Some(f) if f.is_raw() => {
            return Err(Error::Unsupported(
                "a raw photo cannot be a picture; export it as a JPEG, PNG or TIFF first".into(),
            ));
        }
        Some(f) if f.readable() => {}
        _ => return Err(Error::UnknownFormat),
    }
    let raster = codec::decode(bytes)?.raster;
    Ok((fingerprint(&raster), raster))
}

/// How a picture of another shape is fitted to the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Scaled to cover the canvas, the overflow cut off evenly.
    Fill,
    /// Scaled to fit inside, the rest mid-grey (silence in u8).
    Fit,
    /// Scaled to the canvas's size exactly, shapes stretched.
    Stretch,
}

impl Fit {
    pub const NAMES: [&'static str; 3] = ["fill", "fit", "stretch"];

    pub fn from_name(name: &str) -> Fit {
        match name {
            "fit" => Fit::Fit,
            "stretch" => Fit::Stretch,
            _ => Fit::Fill,
        }
    }
}

/// Scale to exactly `w` x `h`, larger or smaller on each side: pixels
/// repeated where it grows (nearest neighbour), averaged where it shrinks.
/// Integer arithmetic only (see [`Raster::resize`]), so the same
/// everywhere.
fn scale(r: &Raster, w: usize, h: usize) -> Raster {
    let grown = if w > r.width || h > r.height {
        r.enlarge(w.max(r.width), h.max(r.height))
    } else {
        r.clone()
    };
    grown.resize(w, h)
}

/// `r` fitted to a `w` x `h` canvas.
pub fn fit(r: &Raster, w: usize, h: usize, how: Fit) -> Raster {
    let (w, h) = (w.max(1), h.max(1));
    let (sw, sh) = (r.width.max(1), r.height.max(1));
    match how {
        Fit::Stretch => scale(r, w, h),
        Fit::Fill => {
            // The largest part of the picture with the canvas's shape,
            // centred. Compare sw/sh with w/h without floats.
            let (cw, ch) = if sw * h > sh * w {
                ((sh * w).div_ceil(h).min(sw), sh)
            } else {
                (sw, (sw * h).div_ceil(w).min(sh))
            };
            let part = r.crop((sw - cw) / 2, (sh - ch) / 2, cw, ch);
            scale(&part, w, h)
        }
        Fit::Fit => {
            let (fw, fh) = if sw * h > sh * w {
                (w, (sh * w / sw).clamp(1, h))
            } else {
                ((sw * h / sh).clamp(1, w), h)
            };
            let small = scale(r, fw, fh);
            let mut out = vec![128u8; w * h * 3];
            let (x0, y0) = ((w - fw) / 2, (h - fh) / 2);
            for y in 0..fh {
                let to = ((y0 + y) * w + x0) * 3;
                out[to..to + fw * 3].copy_from_slice(&small.bytes[y * fw * 3..(y + 1) * fw * 3]);
            }
            Raster::new(w, h, out)
        }
    }
}

/// A fit kept for reuse.
struct Fitted {
    key: (String, usize, usize, Fit),
    bytes: Arc<Vec<u8>>,
}

/// The pictures a render can use, by fingerprint. Cheap to clone: the
/// pictures are shared, and so is the store of recent fits, so a server
/// that hands a clone to every render keeps reusing them.
#[derive(Clone, Default)]
pub struct Pictures {
    map: BTreeMap<String, Arc<Raster>>,
    fits: Arc<Mutex<Vec<Fitted>>>,
}

impl Pictures {
    pub fn new() -> Pictures {
        Pictures::default()
    }

    /// Add a decoded picture under its fingerprint (worked out here).
    pub fn add(&mut self, raster: Raster) -> String {
        let id = fingerprint(&raster);
        self.map.insert(id.clone(), Arc::new(raster));
        id
    }

    /// Add a picture already decoded and fingerprinted elsewhere.
    pub fn insert(&mut self, id: String, raster: Arc<Raster>) {
        self.map.insert(id, raster);
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Raster>> {
        self.map.get(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.map.contains_key(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.map.keys().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Only the pictures in `ids`, sharing this store's fits.
    pub fn only<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Pictures {
        let mut map = BTreeMap::new();
        for id in ids {
            if let Some(r) = self.map.get(id) {
                map.insert(id.to_string(), r.clone());
            }
        }
        Pictures {
            map,
            fits: self.fits.clone(),
        }
    }

    /// The picture `id` fitted to a `w` x `h` canvas, as RGB bytes laid out
    /// as the canvas is; `None` if it is not here.
    pub fn fitted(&self, id: &str, w: usize, h: usize, how: Fit) -> Option<Arc<Vec<u8>>> {
        let source = self.map.get(id)?;
        let key = (id.to_string(), w, h, how);
        let mut fits = self.fits.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = fits.iter().position(|f| f.key == key) {
            // Most recent last.
            let f = fits.remove(i);
            let bytes = f.bytes.clone();
            fits.push(f);
            return Some(bytes);
        }
        // Fitting a large picture takes a moment: not under the lock, so
        // other renders can read their fits meanwhile. Two renders asking
        // for the same new fit at once both make it, the same bytes.
        drop(fits);
        let bytes = Arc::new(fit(source, w, h, how).bytes);
        let mut fits = self.fits.lock().unwrap_or_else(|e| e.into_inner());
        if fits.len() >= KEEP {
            fits.remove(0);
        }
        fits.push(Fitted {
            key,
            bytes: bytes.clone(),
        });
        Some(bytes)
    }
}

impl std::fmt::Debug for Pictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.map.keys()).finish()
    }
}

/// Two sets of pictures are the same when they hold the same fingerprints:
/// a fingerprint stands for its pixels.
impl PartialEq for Pictures {
    fn eq(&self, other: &Pictures) -> bool {
        self.map.keys().eq(other.map.keys())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize) -> Raster {
        Raster::new(w, h, (0..w * h * 3).map(|i| (i * 7) as u8).collect())
    }

    #[test]
    fn fingerprints_follow_the_pixels() {
        let a = picture(8, 4);
        let id = fingerprint(&a);
        assert!(is_id(&id), "{id}");
        assert_eq!(id, fingerprint(&a.clone()));
        // The same bytes in another shape are another picture.
        assert_ne!(id, fingerprint(&Raster::new(4, 8, a.bytes.clone())));
        assert!(!is_id("blake3:XYZ"));
        assert!(!is_id("concrete.jpg"));
    }

    #[test]
    fn every_fit_is_the_canvas_size() {
        let wide = picture(40, 10);
        for how in [Fit::Fill, Fit::Fit, Fit::Stretch] {
            for (w, h) in [(20, 20), (80, 30), (7, 3), (1, 1)] {
                let f = fit(&wide, w, h, how);
                assert_eq!(
                    (f.width, f.height, f.bytes.len()),
                    (w, h, w * h * 3),
                    "{how:?}"
                );
            }
        }
        // Fit pads a wide picture top and bottom with mid-grey.
        let f = fit(&wide, 20, 20, Fit::Fit);
        assert!(f.bytes[..20 * 3].iter().all(|&v| v == 128));
    }

    #[test]
    fn fits_are_kept_and_shared_by_clones() {
        let mut p = Pictures::new();
        let id = p.add(picture(30, 20));
        let a = p.fitted(&id, 12, 8, Fit::Fill).unwrap();
        let b = p.clone().fitted(&id, 12, 8, Fit::Fill).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert!(
            p.fitted("blake3:00000000000000000000000000000000", 1, 1, Fit::Fill)
                .is_none()
        );
    }
}
