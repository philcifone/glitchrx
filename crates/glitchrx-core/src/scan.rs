//! ScanRx's projects (`.snrx`): one frame of film, read and never written.
//!
//! The same kind of container as a `.glrx` ([`crate::project`]), told apart
//! by its `mimetype`. Beside the negative and how it was converted, it holds
//! `positive.tif`, the finished 16-bit sRGB picture: that is the photo
//! glitchRx opens, as photoRx does. The negative and the conversion are
//! ScanRx's, and are not read. What is made from a scan is saved as any
//! photo's work is: a picture, or a `.glrx` with the positive inside.

use std::io::{Read, Seek};

use serde::Deserialize;
use zip::ZipArchive;

use crate::error::Result;
use crate::project::{MAX_ENTRIES, MAX_PREVIEW, MAX_TEXT, bad, entry, starts_as};

/// The file extension, without the dot.
pub const EXTENSION: &str = "snrx";
/// The `mimetype` entry's content.
pub const MIMETYPE: &str = "application/vnd.scanrx.project";
const FORMAT: &str = "scanrx-project";
/// The newest version this build reads.
const VERSION: u32 = 1;
/// ScanRx's own cap on its TIFFs: large format at a high resolution is over
/// a gigabyte.
const MAX_POSITIVE: u64 = 4 << 30;

#[derive(Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    /// The frame's name, without an extension.
    #[serde(default)]
    name: Option<String>,
}

/// A frame's finished picture.
#[derive(Debug)]
pub struct Scan {
    /// The frame's name as a TIFF (`roll-3-12.tif`), or none if the file
    /// gives none.
    pub name: Option<String>,
    /// `positive.tif`, as it is.
    pub positive: Vec<u8>,
}

/// Whether `bytes` start like a ScanRx project.
pub fn is_scan(bytes: &[u8]) -> bool {
    starts_as(bytes, &[MIMETYPE])
}

fn open<R: Read + Seek>(mut r: R) -> Result<ZipArchive<R>> {
    let mut head = Vec::with_capacity(128);
    r.by_ref()
        .take(128)
        .read_to_end(&mut head)
        .map_err(|e| bad(e.to_string()))?;
    if !is_scan(&head) {
        return Err(bad("not a ScanRx project"));
    }
    let z = ZipArchive::new(r).map_err(|e| bad(format!("damaged: {e}")))?;
    if z.len() > MAX_ENTRIES {
        return Err(bad("damaged: too many entries"));
    }
    Ok(z)
}

/// The finished picture inside. From an open file, only it is read, not the
/// negative beside it.
pub fn read<R: Read + Seek>(r: R) -> Result<Scan> {
    let mut z = open(r)?;
    let text = String::from_utf8(entry(&mut z, "project.toml", MAX_TEXT)?)
        .map_err(|_| bad("project.toml is not text"))?;
    let m: Manifest = toml::from_str(&text).map_err(|e| bad(format!("project.toml: {e}")))?;
    if m.format != FORMAT {
        return Err(bad("not a ScanRx project"));
    }
    if m.version > VERSION {
        return Err(bad(format!(
            "made by a newer ScanRx (project version {}; this one reads up to {VERSION})",
            m.version
        )));
    }
    Ok(Scan {
        // A name, never a path: it names what is exported.
        name: m
            .name
            .filter(|n| !n.is_empty() && !n.contains(['/', '\\', '\0']) && !n.starts_with('.'))
            .map(|n| format!("{n}.tif")),
        positive: entry(&mut z, "positive.tif", MAX_POSITIVE)?,
    })
}

/// Its small finished picture (a JPEG), for Open's thumbnails; `None` when
/// it has none.
pub fn preview_of<R: Read + Seek>(r: R) -> Result<Option<Vec<u8>>> {
    let mut z = open(r)?;
    if z.index_for_name("preview.jpg").is_none() {
        return Ok(None);
    }
    entry(&mut z, "preview.jpg", MAX_PREVIEW).map(Some)
}

/// A `.snrx` as ScanRx writes one, for tests in this crate and the server's.
#[doc(hidden)]
pub fn sample(name: &str, version: u32, positive: &[u8], preview: Option<&[u8]>) -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let manifest = format!("format = \"{FORMAT}\"\nversion = {version}\nname = \"{name}\"\n");
    let entries = [
        ("mimetype", Some(MIMETYPE.as_bytes())),
        ("project.toml", Some(manifest.as_bytes())),
        ("negative.tif", Some(b"never read".as_slice())),
        ("positive.tif", Some(positive)),
        ("preview.jpg", preview),
    ];
    for (entry, bytes) in entries {
        if let Some(bytes) = bytes {
            z.start_file(entry, stored).expect("in memory");
            z.write_all(bytes).expect("in memory");
        }
    }
    z.finish().expect("in memory").into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn gives_the_positive_under_the_frames_name() {
        let b = sample("roll-3-12", 1, b"POSITIVE", Some(b"PREVIEW"));
        assert!(is_scan(&b));
        assert!(!crate::project::is_project(&b), "not a .glrx");
        let s = read(Cursor::new(&b)).unwrap();
        assert_eq!(s.name.as_deref(), Some("roll-3-12.tif"));
        assert_eq!(s.positive, b"POSITIVE");
        assert_eq!(
            preview_of(Cursor::new(&b)).unwrap().as_deref(),
            Some(&b"PREVIEW"[..])
        );
        let bare = sample("x", 1, b"P", None);
        assert_eq!(preview_of(Cursor::new(&bare)).unwrap(), None);
    }

    #[test]
    fn a_name_is_never_a_path() {
        for name in ["../up", "a/b", ".hidden", ""] {
            let b = sample(name, 1, b"P", None);
            assert_eq!(read(Cursor::new(&b)).unwrap().name, None, "{name}");
        }
    }

    #[test]
    fn a_newer_or_damaged_one_says_so() {
        let e = read(Cursor::new(sample("x", 2, b"P", None))).unwrap_err();
        assert!(e.to_string().contains("newer ScanRx"), "{e}");
        let b = sample("x", 1, b"P", None);
        assert!(read(Cursor::new(&b[..b.len() / 2])).is_err());
        assert!(read(Cursor::new(b"PK\x03\x04")).is_err());
    }
}
