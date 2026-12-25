//! Project files (`.glrx`, SPEC 8.1, D-63): an edit that opens again
//! anywhere, as a `.psd` does.
//!
//! A recipe replays on the original photo, so a project carries both, and a
//! preview to show before anything is rendered. The container is a zip, as
//! OpenDocument, EPUB, Krita and OpenRaster files are:
//!
//! ```text
//! mimetype        first and uncompressed: what the file is, readable at a
//!                 fixed place in its first bytes (the OpenDocument trick)
//! project.toml    the manifest: format, version, where the original is
//! setlist.toml    the recipe, a setlist in the app (SPEC 8; `recipe.toml`
//!                 before 0.4.0, still read)
//! original.jpg    the original photo (or .png, .tif, or a raw: .raf, .cr2,
//!                 .dng), its location removed
//! preview.jpg     the finished picture, 1024 px on the longer side
//! sounds/         the setlist's sounds (0.10.0), each a 16-bit mono WAV
//!                 of its decoded samples (`sounds/HEX.wav`)
//! pictures/       the setlist's pictures (0.10.0), each as its file
//!                 (`pictures/HEX.jpg`, named by its fingerprint), its
//!                 location removed
//! smushed.png     the picture the setlist's smush pressed its jams into
//!                 (0.10.0, see [`crate::smush`]), at the setlist's depth
//! ```
//!
//! Reading takes only these entries, by exact name, into memory: nothing is
//! ever unpacked onto a disk, so names like `../x` cannot do any harm. Every
//! entry has a size cap, checked against what is actually read rather than
//! what the zip claims, so a small file cannot unpack into gigabytes.
//!
//! Writing is deterministic: the same project gives the same bytes (fixed
//! timestamps, entries in a fixed order).

use std::io::{Cursor, Read, Seek, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::codec::{self, EncodeSettings, Format};
use crate::error::{Error, Result};
use crate::meta;
use crate::raster::Raster;
use crate::recipe::Recipe;

/// The file extension, without the dot.
pub const EXTENSION: &str = "glrx";
/// The `mimetype` entry's content. Not registered with IANA yet; the `vnd.`
/// tree is where a registration would go.
pub const MIMETYPE: &str = "application/vnd.glitchrx.project";
/// The manifest's `format`.
const FORMAT: &str = "glitchrx-project";
/// The names projects had before 0.4.0 (the project's working name,
/// glitcharaxia). Still read; never written.
const OLD_MIMETYPE: &str = "application/vnd.glitcharaxia.project";
const OLD_FORMAT: &str = "glitcharaxia-project";
/// The newest format version this build reads. Version 2 (0.7.0, D-98)
/// may hold a raw original (`original.raf`, `.cr2` or `.dng`, as photoRx's
/// projects do); every other project is still written as version 1, so
/// glitchRx 0.6 opens it, and refuses a version 2 one with its
/// newer-project message rather than failing on the raw inside. Version 3
/// (0.10.0) holds pictures, sounds and a smushed picture; only a project
/// with one of them is written as 3.
pub const VERSION: u32 = 3;

/// The entry names an original may have.
const ORIGINALS: &[&str] = &[
    "original.jpg",
    "original.png",
    "original.tif",
    "original.raf",
    "original.cr2",
    "original.dng",
    "original.bmp",
];

/// Size caps for reading.
/// An original up to 1 GB: a 16-bit TIFF of about 170 megapixels, or a
/// film scan. The server's upload limit leaves room for a project's other
/// entries around it.
pub const MAX_ORIGINAL: u64 = 1 << 30;
pub(crate) const MAX_TEXT: u64 = 1 << 20;
pub(crate) const MAX_PREVIEW: u64 = 8 << 20;
/// A smushed picture is a PNG of the whole canvas, 16 bits deep at most:
/// for a 100 MP canvas, up to about 600 MB.
const MAX_SMUSHED: u64 = 1 << 30;
/// Its entry.
const SMUSHED: &str = "smushed.png";
/// A project has five entries and its pictures; a zip with far more is
/// not one of ours.
pub(crate) const MAX_ENTRIES: usize = 64;
/// The most pictures a project holds.
pub const MAX_PICTURES: usize = 32;
/// The most sounds a project holds.
pub const MAX_SOUNDS: usize = 8;

/// The longer side of the preview inside a project.
pub const PREVIEW_SIDE: usize = 1024;

/// The preview a project carries: `picture` (the finished render, at any
/// size) shrunk to [`PREVIEW_SIDE`] and encoded as a JPEG, with the photo's
/// color profile so it looks as the export does.
pub fn preview(picture: &Raster, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let small = picture.downscale(PREVIEW_SIDE, PREVIEW_SIDE);
    let settings = EncodeSettings {
        quality: Some(85),
        ..EncodeSettings::default()
    };
    codec::encode_with(&small, Format::Jpeg, icc, &settings)
}

/// An edit: the original photo, the recipe and a preview.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub recipe: Recipe,
    /// The original's file name, as it was opened (`IMG_1234.jpg`).
    pub name: String,
    /// The original file: its image data exactly as it was, its location
    /// removed (see [`meta`]).
    pub original: Vec<u8>,
    /// The finished picture as a JPEG, if the project has one. Not needed
    /// to replay.
    pub preview: Option<Vec<u8>>,
    /// What wrote it (`glitchrx 0.1.0`), when read from a file.
    pub writer: Option<String>,
    /// The setlist's pictures as files, by fingerprint, their location
    /// removed (see [`Project::with_pictures`]). Decoded with
    /// [`Project::load_pictures`].
    pub pictures: std::collections::BTreeMap<String, Vec<u8>>,
    /// The setlist's sounds, by fingerprint, each a WAV of its decoded
    /// samples ([`crate::sound::to_wav`]). Decoded with
    /// [`Project::load_sounds`].
    pub sounds: std::collections::BTreeMap<String, Vec<u8>>,
    /// The smushed picture as a PNG ([`crate::smush::encode`]), when the
    /// setlist has a smush. Without it, [`Project::to_bytes`] encodes the
    /// one loaded in the setlist. Reading fills the setlist's
    /// [`crate::smush::Smush::loaded`] from it.
    pub smushed: Option<Vec<u8>>,
}

/// `project.toml`.
#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    /// The entry holding the original (`original.jpg`).
    original: String,
    /// The original's own file name.
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    writer: Option<String>,
    /// The entries holding the pictures (`pictures/HEX.jpg`), version 3.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<String>,
    /// The entries holding the sounds (`sounds/HEX.wav`), version 3.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sounds: Vec<String>,
    /// The entry holding the smushed picture (`smushed.png`), version 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smushed: Option<String>,
}

pub(crate) fn bad(msg: impl Into<String>) -> Error {
    Error::Project(msg.into())
}

/// The original's entry name for a format.
fn original_entry(f: Format) -> &'static str {
    match f {
        Format::Png => "original.png",
        Format::Tiff => "original.tif",
        Format::Raf => "original.raf",
        Format::Cr2 => "original.cr2",
        Format::Dng => "original.dng",
        Format::Bmp => "original.bmp",
        _ => "original.jpg",
    }
}

impl Project {
    /// A new project from the original file's bytes, its location removed
    /// (see [`Project::with_location`]). The recipe's `source` becomes the
    /// original's name.
    pub fn new(
        recipe: Recipe,
        name: &str,
        original: &[u8],
        preview: Option<Vec<u8>>,
    ) -> Result<Project> {
        Project::with_location(recipe, name, original, preview, false)
    }

    /// A new project whose original keeps its location when `location`
    /// is true (Include location, D-109). Otherwise the location is removed
    /// here, so every way of making a project removes it unless asked.
    pub fn with_location(
        mut recipe: Recipe,
        name: &str,
        original: &[u8],
        preview: Option<Vec<u8>>,
        location: bool,
    ) -> Result<Project> {
        match Format::sniff(original) {
            Some(f) if f.readable() => {}
            _ => return Err(Error::UnknownFormat),
        }
        recipe.source = Some(name.to_string());
        Ok(Project {
            recipe,
            name: name.to_string(),
            original: if location {
                original.to_vec()
            } else {
                meta::remove_location(original)?
            },
            preview,
            writer: None,
            pictures: Default::default(),
            sounds: Default::default(),
            smushed: None,
        })
    }

    /// The project with its smushed picture already encoded as a PNG
    /// (a server keeps it so; see [`Project::smushed`]).
    pub fn with_smushed(mut self, png: Vec<u8>) -> Project {
        self.smushed = Some(png);
        self
    }

    /// The project with these pictures (file bytes by fingerprint), each
    /// with its location removed unless `location` (Include location,
    /// D-109). Every one must be a photo glitchrx reads.
    pub fn with_pictures(
        mut self,
        pictures: impl IntoIterator<Item = (String, Vec<u8>)>,
        location: bool,
    ) -> Result<Project> {
        for (id, bytes) in pictures {
            if !crate::picture::is_id(&id) {
                return Err(bad(format!("`{id}` is not a picture's fingerprint")));
            }
            match Format::sniff(&bytes) {
                Some(f) if f.readable() && !f.is_raw() => {}
                _ => return Err(Error::UnknownFormat),
            }
            let bytes = if location {
                bytes
            } else {
                meta::remove_location(&bytes)?
            };
            self.pictures.insert(id, bytes);
        }
        if self.pictures.len() > MAX_PICTURES {
            return Err(bad(format!("at most {MAX_PICTURES} pictures")));
        }
        Ok(self)
    }

    /// The project with these sounds (kept WAV bytes by fingerprint).
    pub fn with_sounds(
        mut self,
        sounds: impl IntoIterator<Item = (String, Vec<u8>)>,
    ) -> Result<Project> {
        for (id, bytes) in sounds {
            if !crate::picture::is_id(&id) {
                return Err(bad(format!("`{id}` is not a sound's fingerprint")));
            }
            self.sounds.insert(id, bytes);
        }
        if self.sounds.len() > MAX_SOUNDS {
            return Err(bad(format!("at most {MAX_SOUNDS} sounds")));
        }
        Ok(self)
    }

    /// The sounds decoded, each checked against its fingerprint; one that
    /// is not what its name says is left out (and so missing).
    pub fn load_sounds(&self) -> crate::sound::Sounds {
        let mut out = crate::sound::Sounds::default();
        for (id, bytes) in &self.sounds {
            if let Ok((found, sound)) = crate::sound::decode(bytes)
                && &found == id
            {
                out.insert(found, std::sync::Arc::new(sound));
            }
        }
        out
    }

    /// The pictures decoded, each checked against its fingerprint. One
    /// that does not decode, or decodes to other pixels, is left out, so
    /// the jams that use it show it as missing.
    pub fn load_pictures(&self) -> crate::picture::Pictures {
        let mut out = crate::picture::Pictures::new();
        for (id, bytes) in &self.pictures {
            if let Ok((found, raster)) = crate::picture::decode(bytes)
                && &found == id
            {
                out.insert(found, std::sync::Arc::new(raster));
            }
        }
        out
    }

    /// The `.glrx` file's bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let format = Format::sniff(&self.original).ok_or(Error::UnknownFormat)?;
        let entry = original_entry(format);
        // Each picture's entry, from its fingerprint and format.
        let mut pictures = Vec::new();
        for (id, bytes) in &self.pictures {
            let hex = crate::picture::hex(id)
                .ok_or_else(|| bad(format!("`{id}` is not a picture's fingerprint")))?;
            let ext = match Format::sniff(bytes) {
                Some(Format::Png) => "png",
                Some(Format::Tiff) => "tif",
                _ => "jpg",
            };
            pictures.push((format!("pictures/{hex}.{ext}"), bytes));
        }
        let mut sounds = Vec::new();
        for (id, bytes) in &self.sounds {
            let hex = crate::picture::hex(id)
                .ok_or_else(|| bad(format!("`{id}` is not a sound's fingerprint")))?;
            sounds.push((format!("sounds/{hex}.wav"), bytes));
        }
        // The smushed picture: as given, or encoded from the setlist's.
        let smushed = match (&self.smushed, &self.recipe.smush) {
            (_, None) => None,
            (Some(png), Some(_)) => Some(std::borrow::Cow::Borrowed(png)),
            (None, Some(s)) => match &s.loaded.0 {
                Some(p) => Some(std::borrow::Cow::Owned(crate::smush::encode(p)?)),
                None => return Err(bad("the smushed picture is missing")),
            },
        };
        // A BMP original (0.10.0) is version 3 too: an older glitchRx then
        // says the project is newer instead of naming an odd entry.
        let version = if !pictures.is_empty()
            || !sounds.is_empty()
            || smushed.is_some()
            || format == Format::Bmp
        {
            3
        } else if format.is_raw() {
            2
        } else {
            1
        };
        let manifest = Manifest {
            format: FORMAT.into(),
            version,
            original: entry.into(),
            name: self.name.clone(),
            writer: Some(format!("glitchrx {}", env!("CARGO_PKG_VERSION"))),
            pictures: pictures.iter().map(|(e, _)| e.clone()).collect(),
            sounds: sounds.iter().map(|(e, _)| e.clone()).collect(),
            smushed: smushed.is_some().then(|| SMUSHED.into()),
        };
        let manifest = toml::to_string(&manifest).expect("manifest serialization cannot fail");

        // A fixed time keeps the bytes the same from one save to the next.
        let base = SimpleFileOptions::default().last_modified_time(DateTime::default());
        let stored = base.compression_method(CompressionMethod::Stored);
        let deflated = base.compression_method(CompressionMethod::Deflated);

        let zip_err = |e: zip::result::ZipError| bad(format!("cannot write: {e}"));
        let io_err = |e: std::io::Error| bad(format!("cannot write: {e}"));
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file("mimetype", stored).map_err(zip_err)?;
        z.write_all(MIMETYPE.as_bytes()).map_err(io_err)?;
        z.start_file("project.toml", deflated).map_err(zip_err)?;
        z.write_all(manifest.as_bytes()).map_err(io_err)?;
        z.start_file("setlist.toml", deflated).map_err(zip_err)?;
        z.write_all(self.recipe.to_toml().as_bytes())
            .map_err(io_err)?;
        // Photos are compressed already: stored, they read back faster.
        z.start_file(entry, stored).map_err(zip_err)?;
        z.write_all(&self.original).map_err(io_err)?;
        if let Some(p) = &self.preview {
            z.start_file("preview.jpg", stored).map_err(zip_err)?;
            z.write_all(p).map_err(io_err)?;
        }
        for (name, bytes) in &pictures {
            z.start_file(name.as_str(), stored).map_err(zip_err)?;
            z.write_all(bytes).map_err(io_err)?;
        }
        // Sounds are plain samples: deflated, as the setlist is.
        for (name, bytes) in &sounds {
            z.start_file(name.as_str(), deflated).map_err(zip_err)?;
            z.write_all(bytes).map_err(io_err)?;
        }
        // A PNG is compressed already.
        if let Some(png) = &smushed {
            z.start_file(SMUSHED, stored).map_err(zip_err)?;
            z.write_all(png).map_err(io_err)?;
        }
        Ok(z.finish().map_err(zip_err)?.into_inner())
    }

    /// Read a `.glrx` file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Project> {
        if !is_project(bytes) {
            return Err(bad("not a glitchRx project"));
        }
        let mut z =
            ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(format!("damaged: {e}")))?;
        if z.len() > MAX_ENTRIES {
            return Err(bad("damaged: too many entries"));
        }

        let text = |z: &mut ZipArchive<Cursor<&[u8]>>, name: &str| -> Result<String> {
            String::from_utf8(entry(z, name, MAX_TEXT)?)
                .map_err(|_| bad(format!("{name} is not text")))
        };
        let m: Manifest = toml::from_str(&text(&mut z, "project.toml")?)
            .map_err(|e| bad(format!("project.toml: {e}")))?;
        if m.format != FORMAT && m.format != OLD_FORMAT {
            return Err(bad("not a glitchRx project"));
        }
        if m.version > VERSION {
            return Err(bad(format!(
                "made by a newer glitchrx (project version {}; this one reads up to {VERSION})",
                m.version
            )));
        }
        if !ORIGINALS.contains(&m.original.as_str()) {
            return Err(bad(format!("unexpected original entry `{}`", m.original)));
        }
        // `recipe.toml` before 0.4.0.
        let entry_name = if z.index_for_name("setlist.toml").is_some() {
            "setlist.toml"
        } else {
            "recipe.toml"
        };
        let mut recipe = Recipe::from_toml(&text(&mut z, entry_name)?)?;
        let original = entry(&mut z, &m.original, MAX_ORIGINAL)?;
        if Format::sniff(&original).is_none_or(|f| !f.readable()) {
            return Err(Error::UnknownFormat);
        }
        let preview = if z.index_for_name("preview.jpg").is_some() {
            Some(entry(&mut z, "preview.jpg", MAX_PREVIEW)?)
        } else {
            None
        };
        // Pictures by the names the manifest gives, which must be ours
        // (`pictures/HEX.ext`): the fingerprint comes from the name and is
        // checked when the picture is decoded (`load_pictures`).
        if m.pictures.len() > MAX_PICTURES {
            return Err(bad(format!("at most {MAX_PICTURES} pictures")));
        }
        let mut pictures = std::collections::BTreeMap::new();
        for name in &m.pictures {
            let id = name
                .strip_prefix("pictures/")
                .and_then(|f| f.split_once('.'))
                .map(|(hex, _)| format!("{}{hex}", crate::picture::PREFIX))
                .filter(|id| crate::picture::is_id(id))
                .ok_or_else(|| bad(format!("unexpected picture entry `{name}`")))?;
            // A missing entry is a missing picture, not an unreadable
            // project: the jams that use it say so.
            if z.index_for_name(name).is_some() {
                pictures.insert(id, entry(&mut z, name, MAX_ORIGINAL)?);
            }
        }
        if m.sounds.len() > MAX_SOUNDS {
            return Err(bad(format!("at most {MAX_SOUNDS} sounds")));
        }
        let mut sounds = std::collections::BTreeMap::new();
        for name in &m.sounds {
            let id = name
                .strip_prefix("sounds/")
                .and_then(|f| f.split_once('.'))
                .map(|(hex, _)| format!("{}{hex}", crate::picture::PREFIX))
                .filter(|id| crate::picture::is_id(id))
                .ok_or_else(|| bad(format!("unexpected sound entry `{name}`")))?;
            if z.index_for_name(name).is_some() {
                sounds.insert(id, entry(&mut z, name, MAX_ORIGINAL)?);
            }
        }
        // The smushed picture, decoded into the setlist's smush when it is
        // the one the setlist names; otherwise left out, so a render says
        // it is missing.
        let smushed = match &m.smushed {
            Some(name) if name == SMUSHED => Some(entry(&mut z, SMUSHED, MAX_SMUSHED)?),
            Some(name) => return Err(bad(format!("unexpected smushed entry `{name}`"))),
            None => None,
        };
        if let (Some(png), Some(s)) = (&smushed, &mut recipe.smush)
            && let Ok((id, picture)) = crate::smush::decode(png)
            && id == s.picture
        {
            s.loaded = crate::smush::Loaded(Some(std::sync::Arc::new(picture)));
        }
        Ok(Project {
            recipe,
            name: m.name,
            original,
            preview,
            writer: m.writer,
            pictures,
            sounds,
            smushed,
        })
    }
}

/// A project's preview alone, read from the file without its original
/// (Open's thumbnails, 0.10.1): the zip's directory at its end, then the
/// stored `preview.jpg`, a few hundred KB of what may be a 100 MB file.
/// `None` when it has no preview.
pub fn preview_of<R: Read + Seek>(mut r: R) -> Result<Option<Vec<u8>>> {
    let mut head = [0u8; 128];
    let n = r.read(&mut head).map_err(|e| bad(e.to_string()))?;
    if !is_project(&head[..n]) {
        return Err(bad("not a glitchRx project"));
    }
    let mut z = ZipArchive::new(r).map_err(|e| bad(format!("damaged: {e}")))?;
    if z.len() > MAX_ENTRIES {
        return Err(bad("damaged: too many entries"));
    }
    if z.index_for_name("preview.jpg").is_none() {
        return Ok(None);
    }
    entry(&mut z, "preview.jpg", MAX_PREVIEW).map(Some)
}

/// One entry, at most `cap` bytes, however large the zip says it is.
pub(crate) fn entry<R: Read + Seek>(
    z: &mut ZipArchive<R>,
    name: &str,
    cap: u64,
) -> Result<Vec<u8>> {
    let f = z
        .by_name(name)
        .map_err(|_| bad(format!("{name} is missing")))?;
    let too_big = || bad(format!("{name} is too large"));
    if f.size() > cap {
        return Err(too_big());
    }
    let mut out = Vec::with_capacity(f.size() as usize);
    f.take(cap + 1)
        .read_to_end(&mut out)
        .map_err(|e| bad(format!("{name}: {e}")))?;
    if out.len() as u64 > cap {
        return Err(too_big());
    }
    Ok(out)
}

/// Whether `bytes` start like a project: a zip whose first entry is the
/// uncompressed `mimetype`. Ours has it at a fixed place (after the 30-byte
/// local header and the 8-byte name), which is what file managers look
/// for; the lengths are read anyway, in case another zip tool rewrote it.
pub fn is_project(bytes: &[u8]) -> bool {
    starts_as(bytes, &[MIMETYPE, OLD_MIMETYPE])
}

/// Whether `bytes` start like one of the family's projects, of these types.
pub(crate) fn starts_as(bytes: &[u8], types: &[&str]) -> bool {
    let u16_at = |i: usize| {
        bytes
            .get(i..i + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    };
    let (Some(method), Some(name), Some(extra)) = (u16_at(8), u16_at(26), u16_at(28)) else {
        return false;
    };
    let data = 30 + name + extra;
    bytes.starts_with(b"PK\x03\x04")
        && method == 0
        && bytes.get(30..30 + name) == Some(b"mimetype")
        && types
            .iter()
            .any(|m| bytes.get(data..data + m.len()) == Some(m.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(f: Format) -> Vec<u8> {
        let bytes = (0..20 * 10)
            .flat_map(|i| [(i * 3) as u8, (i * 5) as u8, (i * 7) as u8])
            .collect();
        codec::encode(&Raster::new(20, 10, bytes), f, None).unwrap()
    }

    fn recipe() -> Recipe {
        Recipe::from_toml(
            "format = \"glitcharaxia-recipe\"\nversion = 4\n[[step]]\neffect = \"echo\"\neffect_version = 1\nseed = 7\n",
        )
        .unwrap()
    }

    #[test]
    fn sounds_go_inside_and_come_back() {
        let sound = crate::sound::Sound {
            rate: 8000,
            samples: (0..4000).map(|i| ((i * 13) % 2000) as i16 - 1000).collect(),
        };
        let wav = crate::sound::to_wav(&sound);
        let id = crate::sound::fingerprint(&sound);
        let mut r = recipe();
        r.sounds.insert(id.clone(), "song.mp3".into());
        let p = Project::new(r, "IMG_1.jpg", &photo(Format::Jpeg), None)
            .unwrap()
            .with_sounds([(id.clone(), wav.clone())])
            .unwrap();
        let back = Project::from_bytes(&p.to_bytes().unwrap()).unwrap();
        assert_eq!(back.sounds.get(&id), Some(&wav));
        assert_eq!(
            back.load_sounds().get(&id).map(|s| s.as_ref()),
            Some(&sound)
        );
        assert_eq!(
            back.recipe.sounds.get(&id).map(String::as_str),
            Some("song.mp3")
        );
    }

    #[test]
    fn the_preview_is_read_alone() {
        let jpeg = photo(Format::Jpeg);
        let with = Project::new(
            recipe(),
            "IMG_1.jpg",
            &photo(Format::Png),
            Some(jpeg.clone()),
        )
        .unwrap()
        .to_bytes()
        .unwrap();
        assert_eq!(preview_of(Cursor::new(&with)).unwrap(), Some(jpeg));
        let without = Project::new(recipe(), "IMG_1.jpg", &photo(Format::Png), None)
            .unwrap()
            .to_bytes()
            .unwrap();
        assert_eq!(preview_of(Cursor::new(&without)).unwrap(), None);
        assert!(preview_of(Cursor::new(b"PK\x03\x04 not ours")).is_err());
    }

    #[test]
    fn pictures_go_inside_and_come_back() {
        let pic = photo(Format::Png);
        let (id, _) = crate::picture::decode(&pic).unwrap();
        let mut r = recipe();
        r.pictures.insert(id.clone(), "texture.png".into());
        let p = Project::new(r, "IMG_1.jpg", &photo(Format::Jpeg), None)
            .unwrap()
            .with_pictures([(id.clone(), pic.clone())], false)
            .unwrap();
        let bytes = p.to_bytes().unwrap();
        let back = Project::from_bytes(&bytes).unwrap();
        assert_eq!(back.pictures.get(&id), Some(&pic));
        assert!(back.load_pictures().contains(&id));
        // A project without pictures is still written as version 1.
        let plain = Project::new(recipe(), "IMG_1.jpg", &photo(Format::Jpeg), None).unwrap();
        let text = |b: &[u8]| {
            let mut z = ZipArchive::new(Cursor::new(b)).unwrap();
            let mut m = String::new();
            z.by_name("project.toml")
                .unwrap()
                .read_to_string(&mut m)
                .unwrap();
            m
        };
        assert!(text(&bytes).contains("version = 3"));
        assert!(text(&plain.to_bytes().unwrap()).contains("version = 1"));
        // A picture under the wrong fingerprint is left out when loaded.
        let wrong = format!("{}{}", crate::picture::PREFIX, "a".repeat(32));
        let mut p = back.clone();
        p.pictures = [(wrong.clone(), pic)].into();
        assert!(!p.load_pictures().contains(&wrong));
    }

    #[test]
    fn round_trip_for_each_format() {
        for f in [Format::Jpeg, Format::Png, Format::Tiff, Format::Bmp] {
            let original = photo(f);
            let p =
                Project::new(recipe(), "IMG_1.x", &original, Some(photo(Format::Jpeg))).unwrap();
            let bytes = p.to_bytes().unwrap();
            assert!(is_project(&bytes), "{f}");
            let back = Project::from_bytes(&bytes).unwrap();
            assert_eq!(
                back.original, original,
                "{f}: no metadata here, so byte for byte"
            );
            assert_eq!(back.recipe, p.recipe);
            assert_eq!(back.recipe.source.as_deref(), Some("IMG_1.x"));
            assert_eq!(back.name, "IMG_1.x");
            assert_eq!(back.preview, p.preview);
            assert_eq!(
                back.writer.as_deref(),
                Some(concat!("glitchrx ", env!("CARGO_PKG_VERSION")))
            );
            // The same project writes the same bytes.
            assert_eq!(p.to_bytes().unwrap(), bytes);
        }
    }

    #[test]
    fn a_smushed_picture_goes_inside_and_comes_back() {
        use crate::raster::Picture;
        use crate::smush::Smush;
        let original = photo(Format::Png);
        let img = codec::decode(&original).unwrap();
        let mut r = recipe();
        r.depth = crate::raster::Depth::Sixteen;
        let canvas = Picture::Sixteen(r.render(&img.raster.to_16()).unwrap());
        r.smush = Some(Smush::new(
            std::sync::Arc::new(canvas.clone()),
            1,
            r.steps.clone(),
        ));
        r.steps.clear();
        let p = Project::new(r, "a.png", &original, None).unwrap();
        let bytes = p.to_bytes().unwrap();
        let back = Project::from_bytes(&bytes).unwrap();
        assert_eq!(back.recipe, p.recipe);
        let s = back.recipe.smush.as_ref().unwrap();
        assert_eq!(s.loaded.0.as_deref(), Some(&canvas), "16 bits, kept");
        assert_eq!(
            back.smushed.as_deref(),
            Some(crate::smush::encode(&canvas).unwrap().as_slice())
        );
        // Saved again from what it read: the same bytes.
        assert_eq!(back.to_bytes().unwrap(), bytes);

        // Without the picture, a smushed setlist cannot be saved.
        let mut lost = p.clone();
        lost.recipe.smush.as_mut().unwrap().loaded = Default::default();
        assert!(lost.to_bytes().is_err());
    }

    #[test]
    fn the_original_loses_its_location_on_the_way_in() {
        let src = crate::meta::tests::located_jpeg(true);
        let p = Project::new(recipe(), "a.jpg", &src, None).unwrap();
        let back = Project::from_bytes(&p.to_bytes().unwrap()).unwrap();
        assert_ne!(back.original, src);
        assert_eq!(back.original.len(), src.len());
        assert_eq!(
            codec::decode(&back.original).unwrap().raster,
            codec::decode(&src).unwrap().raster
        );
        assert!(back.preview.is_none());
    }

    /// A zip in our layout with any entries, for the refusals below.
    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let o = SimpleFileOptions::default()
            .last_modified_time(DateTime::default())
            .compression_method(CompressionMethod::Stored);
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            z.start_file(*name, o).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn manifest(version: u32, original: &str) -> String {
        format!(
            "format = \"{FORMAT}\"\nversion = {version}\noriginal = \"{original}\"\nname = \"a.jpg\"\n"
        )
    }

    #[test]
    fn refuses_what_is_not_a_project() {
        assert!(Project::from_bytes(b"not a zip").is_err());
        assert!(Project::from_bytes(&photo(Format::Jpeg)).is_err());
        // A zip, but no mimetype first.
        let r = recipe().to_toml();
        let z = zip_of(&[
            ("project.toml", manifest(1, "original.jpg").as_bytes()),
            ("recipe.toml", r.as_bytes()),
        ]);
        assert!(!is_project(&z));
        assert!(Project::from_bytes(&z).is_err());
    }

    /// A project of a raw is version 2 (D-98), every other one still 1.
    #[test]
    fn only_a_raw_original_makes_version_2() {
        let jpg = Project::new(recipe(), "a.jpg", &photo(Format::Jpeg), None).unwrap();
        let text = |p: &Project| {
            let bytes = p.to_bytes().unwrap();
            let mut z = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
            String::from_utf8(entry(&mut z, "project.toml", MAX_TEXT).unwrap()).unwrap()
        };
        assert!(text(&jpg).contains("version = 1"));
        // A tiny DNG stands in for a raw.
        #[cfg(feature = "raw")]
        {
            let small = crate::raster::Picture::Eight(Raster::new(8, 6, vec![90; 8 * 6 * 3]));
            let dng = crate::raw::linear_dng(&small, None, None, false).unwrap();
            let p = Project::new(recipe(), "a.dng", &dng, None).unwrap();
            let m = text(&p);
            assert!(
                m.contains("version = 2") && m.contains("original.dng"),
                "{m}"
            );
            let back = Project::from_bytes(&p.to_bytes().unwrap()).unwrap();
            assert_eq!(back.original, p.original);
        }
    }

    #[test]
    fn refuses_a_newer_version_with_a_message() {
        let r = recipe().to_toml();
        let jpg = photo(Format::Jpeg);
        let z = zip_of(&[
            ("mimetype", MIMETYPE.as_bytes()),
            ("project.toml", manifest(4, "original.jpg").as_bytes()),
            ("recipe.toml", r.as_bytes()),
            ("original.jpg", &jpg),
        ]);
        let e = Project::from_bytes(&z).unwrap_err().to_string();
        assert!(e.contains("newer glitchrx"), "{e}");
    }

    #[test]
    fn refuses_odd_entry_names_and_missing_entries() {
        let r = recipe().to_toml();
        let jpg = photo(Format::Jpeg);
        let z = zip_of(&[
            ("mimetype", MIMETYPE.as_bytes()),
            ("project.toml", manifest(1, "../../etc/passwd").as_bytes()),
            ("recipe.toml", r.as_bytes()),
            ("../../etc/passwd", &jpg),
        ]);
        assert!(Project::from_bytes(&z).is_err());
        let z = zip_of(&[
            ("mimetype", MIMETYPE.as_bytes()),
            ("project.toml", manifest(1, "original.jpg").as_bytes()),
            ("recipe.toml", r.as_bytes()),
        ]);
        let e = Project::from_bytes(&z).unwrap_err().to_string();
        assert!(e.contains("original.jpg is missing"), "{e}");
    }

    #[test]
    fn caps_what_an_entry_may_unpack_to() {
        // 2 MB of one byte deflates to a few kilobytes: a small zip bomb
        // for the 1 MB text cap.
        let big = vec![b'#'; 2 << 20];
        let jpg = photo(Format::Jpeg);
        let o = SimpleFileOptions::default().last_modified_time(DateTime::default());
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file("mimetype", o.compression_method(CompressionMethod::Stored))
            .unwrap();
        z.write_all(MIMETYPE.as_bytes()).unwrap();
        z.start_file(
            "project.toml",
            o.compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(manifest(1, "original.jpg").as_bytes()).unwrap();
        z.start_file(
            "recipe.toml",
            o.compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(&big).unwrap();
        z.start_file("original.jpg", o).unwrap();
        z.write_all(&jpg).unwrap();
        let bytes = z.finish().unwrap().into_inner();
        assert!(bytes.len() < 64 << 10);
        let e = Project::from_bytes(&bytes).unwrap_err().to_string();
        assert!(e.contains("too large"), "{e}");
    }

    #[test]
    fn projects_from_before_the_rename_still_open() {
        // 0.3.0 and earlier wrote the working name, glitcharaxia, in both
        // the mimetype entry and the manifest.
        let r = recipe().to_toml();
        let jpg = photo(Format::Jpeg);
        let old_manifest = manifest(1, "original.jpg").replace(FORMAT, OLD_FORMAT);
        let z = zip_of(&[
            ("mimetype", OLD_MIMETYPE.as_bytes()),
            ("project.toml", old_manifest.as_bytes()),
            ("recipe.toml", r.as_bytes()),
            ("original.jpg", &jpg),
        ]);
        assert!(is_project(&z));
        assert_eq!(Project::from_bytes(&z).unwrap().original, jpg);
    }

    #[test]
    fn new_projects_carry_the_glitchrx_names() {
        let p = Project::new(recipe(), "a.jpg", &photo(Format::Jpeg), None).unwrap();
        let b = p.to_bytes().unwrap();
        let text = String::from_utf8_lossy(&b);
        assert!(text.contains("application/vnd.glitchrx.project"));
        assert!(!text.contains("glitcharaxia"));
    }

    #[test]
    fn the_mimetype_sits_where_file_managers_look() {
        let p = Project::new(recipe(), "a.jpg", &photo(Format::Jpeg), None).unwrap();
        let b = p.to_bytes().unwrap();
        assert_eq!(&b[30..38], b"mimetype");
        assert_eq!(&b[38..38 + MIMETYPE.len()], MIMETYPE.as_bytes());
    }
}
