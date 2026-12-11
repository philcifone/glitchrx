//! Smushing (0.10.0, setlist version 13): the jams at the top of a setlist
//! pressed into one picture, so only the jams below it run.
//!
//! A jam works on what the jams above handed it, so the picture after jam
//! 4 already holds jams 1 to 3: a smush is always "everything through
//! here". The picture is the canvas as it comes out of those jams, at the
//! setlist's depth, and the jams left run on it as they ran on the canvas.
//!
//! In a setlist, a smush is a `[smush]` table naming its picture by
//! fingerprint, and saying how many jams went into it. Kept jams (to
//! unsmush later) follow as `[[smush.jam]]`; without them the smush is
//! one-way:
//!
//! ```toml
//! [smush]
//! picture = "blake3:5f0c..."
//! count = 2
//!
//! [[smush.jam]]
//! effect = "echo"
//!
//! [[smush.jam]]
//! effect = "reverb"
//! ```
//!
//! The picture itself is not in the setlist: a project (`.glrx`) carries
//! it as `smushed.png` ([`encode`]), which keeps 16 bits. Whoever loads the
//! setlist puts it in [`Smush::loaded`]. The canvas settings (crop, work
//! size, depth) must stay as they were: the picture has the canvas's size,
//! and a render refuses one that no longer fits.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::codec::{self, EncodeSettings, Format};
use crate::error::{Error, Result};
use crate::picture::{PREFIX, is_id};
use crate::raster::{Depth, Picture, Raster, Sample};
use crate::recipe::Step;

/// Hex digits after the prefix, as a picture's fingerprint has.
const DIGITS: usize = 32;

/// The smushed jams of a setlist (`[smush]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Smush {
    /// The fingerprint of the picture ([`fingerprint`]).
    pub picture: String,
    /// How many jams went into the picture, kept or not: what the app
    /// shows on the smushed card.
    pub count: usize,
    /// The jams themselves, kept to unsmush (`[[smush.jam]]`); none for a
    /// one-way smush. They never run while smushed.
    #[serde(rename = "jam", default, skip_serializing_if = "Vec::is_empty")]
    pub jams: Vec<Step>,
    /// The picture, decoded, for rendering: filled by whoever loads the
    /// setlist. Not part of the file.
    #[serde(skip)]
    pub loaded: Loaded,
}

/// A smushed picture, loaded (see [`Smush::loaded`]). Not part of the
/// file, so two setlists compare equal whatever is loaded: the fingerprint
/// says which picture it is.
#[derive(Debug, Clone, Default)]
pub struct Loaded(pub Option<Arc<Picture>>);

impl PartialEq for Loaded {
    fn eq(&self, _: &Loaded) -> bool {
        true
    }
}

impl Smush {
    /// A smush of `count` jams into `picture`, keeping `jams` (none for a
    /// one-way smush).
    pub fn new(picture: Arc<Picture>, count: usize, jams: Vec<Step>) -> Smush {
        Smush {
            picture: fingerprint(&picture),
            count,
            jams,
            loaded: Loaded(Some(picture)),
        }
    }

    /// True if the jams are kept, so it can be unsmushed.
    pub fn kept(&self) -> bool {
        !self.jams.is_empty()
    }

    /// Check what a file might get wrong.
    pub fn check(&self) -> Result<()> {
        if !is_id(&self.picture) {
            return Err(Error::Recipe(format!(
                "[smush]: `{}` is not a picture's fingerprint",
                self.picture
            )));
        }
        if self.count < self.jams.len().max(1) {
            return Err(Error::Recipe(format!(
                "[smush]: count is {}, but it keeps {} jams",
                self.count,
                self.jams.len()
            )));
        }
        Ok(())
    }

    /// The picture the jams below run on, at depth `S`, for a canvas of
    /// `size`. Fails if it is not loaded, or no longer fits the canvas (the
    /// crop or work size changed since the smush).
    pub fn start<S: Sample>(&self, size: (usize, usize)) -> Result<Raster<S>> {
        let Some(p) = &self.loaded.0 else {
            return Err(Error::Recipe(format!(
                "the smushed picture ({}) is missing: only a project (.glrx) holds it",
                self.picture
            )));
        };
        if p.size() != size {
            let (w, h) = p.size();
            return Err(Error::Recipe(format!(
                "the smushed picture is {w}x{h}, but the canvas is now {}x{}: \
                 unsmush before changing the crop or work size",
                size.0, size.1
            )));
        }
        // At the depth asked for: exact from 8 to 16 bits, rounded from 16
        // to 8 (as a 16-bit file decodes at 8).
        let bytes = match p.as_ref() {
            Picture::Eight(r) => r.bytes.iter().map(|&v| S::from_8(v)).collect(),
            Picture::Sixteen(r) if S::BITS == 16 => {
                r.bytes.iter().map(|&v| S::from_u32(v as u32)).collect()
            }
            Picture::Sixteen(r) => r.bytes.iter().map(|&v| S::from_8(v.to_8())).collect(),
        };
        Ok(Raster::from_samples(size.0, size.1, bytes))
    }
}

impl Smush {
    /// The picture for a canvas of `size` at `depth`, as [`Smush::start`]
    /// gives it, shared rather than copied when it is at that depth
    /// already (a server keeps it as its canvas).
    pub fn picture_for(&self, size: (usize, usize), depth: Depth) -> Result<Arc<Picture>> {
        if let Some(p) = &self.loaded.0
            && p.size() == size
            && p.depth() == depth
        {
            return Ok(p.clone());
        }
        Ok(Arc::new(match depth {
            Depth::Eight => Picture::Eight(self.start(size)?),
            Depth::Sixteen => Picture::Sixteen(self.start(size)?),
        }))
    }
}

/// The fingerprint of a smushed picture: its size, depth and samples,
/// hashed, written as a picture's is (`blake3:` and 32 hex digits).
pub fn fingerprint(p: &Picture) -> String {
    let mut h = blake3::Hasher::new();
    let (w, h_) = p.size();
    h.update(&(w as u64).to_le_bytes());
    h.update(&(h_ as u64).to_le_bytes());
    match p {
        Picture::Eight(r) => {
            h.update(&[8]);
            h.update(&r.bytes);
        }
        Picture::Sixteen(r) => {
            h.update(&[16]);
            for v in &r.bytes {
                h.update(&v.to_le_bytes());
            }
        }
    }
    format!("{PREFIX}{}", &h.finalize().to_hex()[..DIGITS])
}

/// The picture as a project keeps it: a PNG, which holds 16 bits.
pub fn encode(p: &Picture) -> Result<Vec<u8>> {
    let none = EncodeSettings::default();
    match p {
        Picture::Eight(r) => codec::encode_with(r, Format::Png, None, &none),
        Picture::Sixteen(r) => codec::encode_with(r, Format::Png, None, &none),
    }
}

/// A picture back from [`encode`], with its fingerprint.
pub fn decode(bytes: &[u8]) -> Result<(String, Picture)> {
    if Format::sniff(bytes) != Some(Format::Png) {
        return Err(Error::Recipe("the smushed picture is not a PNG".into()));
    }
    let img = codec::decode(bytes)?;
    let p = match img.wide {
        Some(w) => Picture::Sixteen(w),
        None => Picture::Eight(img.raster),
    };
    Ok((fingerprint(&p), p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eight() -> Picture {
        Picture::Eight(Raster::new(3, 2, (0..18).map(|v| v * 13).collect()))
    }

    #[test]
    fn a_picture_comes_back_from_its_png_at_both_depths() {
        let p8 = eight();
        let p16 = Picture::Sixteen(Raster::from_samples(
            3,
            2,
            (0..18u16).map(|v| v * 3001 + 7).collect(),
        ));
        for p in [p8, p16] {
            let (id, back) = decode(&encode(&p).unwrap()).unwrap();
            assert_eq!(back, p);
            assert_eq!(id, fingerprint(&p));
            assert!(is_id(&id));
        }
    }

    #[test]
    fn the_depth_is_part_of_the_fingerprint() {
        let p = eight();
        let Picture::Eight(r) = &p else {
            unreachable!()
        };
        assert_ne!(fingerprint(&p), fingerprint(&Picture::Sixteen(r.to_16())));
    }

    #[test]
    fn start_refuses_a_picture_that_no_longer_fits() {
        let s = Smush::new(Arc::new(eight()), 1, Vec::new());
        assert!(s.start::<u8>((3, 2)).is_ok());
        let wide = s.start::<u16>((3, 2)).unwrap();
        assert_eq!(wide.bytes[1], 13 * 257);
        assert!(s.start::<u8>((4, 2)).is_err());
        let missing = Smush {
            loaded: Loaded(None),
            ..s
        };
        assert!(missing.start::<u8>((3, 2)).is_err());
    }
}
