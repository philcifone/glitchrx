//! Browsing photos on the server, confined to the `--root` directory.
//!
//! Paths from the browser are always relative to the root and use `/`. They
//! are resolved with `canonicalize`, which follows symlinks and removes `..`,
//! and the result must still lie inside the (canonical) root. That one check
//! covers `../../etc/passwd`, absolute paths and symlinks pointing outside.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// File extensions offered in the browser (case-insensitive).
const PHOTO_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "tif", "tiff", "bmp", "raf", "cr2", "dng",
];

#[derive(Debug, Serialize)]
pub struct Listing {
    /// This directory, relative to the root (`""` for the root itself).
    pub path: String,
    /// The parent directory, or `None` at the root.
    pub parent: Option<String>,
    pub dirs: Vec<Entry>,
    pub files: Vec<Entry>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    /// Relative to the root.
    pub path: String,
    pub size: u64,
    /// The modification time in milliseconds since 1970 (0 if unknown):
    /// Open adds it to the thumbnail's address, so the browser keeps a
    /// thumbnail until the file changes.
    pub v: u64,
}

/// Why a path was refused.
#[derive(Debug)]
pub enum BrowseError {
    /// Missing, unreadable, or outside the root (the browser is not told
    /// which, so it cannot probe for files outside the root).
    NotFound,
    Io(String),
}

/// Resolve a root-relative path to a canonical absolute path inside `root`.
/// `root` must itself be canonical.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, BrowseError> {
    let rel = rel.trim_start_matches('/');
    let joined = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let real = joined.canonicalize().map_err(|_| BrowseError::NotFound)?;
    if real.starts_with(root) {
        Ok(real)
    } else {
        Err(BrowseError::NotFound)
    }
}

/// The root-relative form of a canonical path inside `root`, with `/`.
pub fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// A project file (`.glrx`), by its name.
pub fn is_project(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(glitchrx_core::project::EXTENSION))
}

/// A ScanRx frame (`.snrx`), by its name: opened as a photo.
fn is_scan(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(glitchrx_core::scan::EXTENSION))
}

/// What Open offers: photos, projects and ScanRx's frames.
pub fn is_openable(path: &Path) -> bool {
    is_photo(path) || is_project(path) || is_scan(path)
}

pub fn is_photo(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| PHOTO_EXTENSIONS.contains(&e.as_str()))
}

/// List the subdirectories and photos of a root-relative directory.
/// Hidden entries (dot files) are skipped.
pub fn list(root: &Path, rel: &str) -> Result<Listing, BrowseError> {
    let dir = resolve(root, rel)?;
    if !dir.is_dir() {
        return Err(BrowseError::NotFound);
    }
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| BrowseError::Io(e.to_string()))? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        // Follow symlinks for the type, but only list targets inside root.
        let Ok(real) = entry.path().canonicalize() else {
            continue;
        };
        if !real.starts_with(root) {
            continue;
        }
        let Ok(meta) = fs::metadata(&real) else {
            continue;
        };
        let item = Entry {
            path: relative(root, &dir.join(&name)),
            name,
            size: meta.len(),
            v: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64),
        };
        if meta.is_dir() {
            dirs.push(item);
        } else if meta.is_file() && is_openable(&real) {
            files.push(item);
        }
    }
    let by_name = |a: &Entry, b: &Entry| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.name.cmp(&b.name))
    };
    dirs.sort_by(by_name);
    files.sort_by(by_name);
    let path = relative(root, &dir);
    let parent = (dir != root).then(|| relative(root, dir.parent().unwrap_or(root)));
    Ok(Listing {
        path,
        parent,
        dirs,
        files,
    })
}

/// One folder listing for the folder picker (library and export
/// folders): folders only, inside a place.
#[derive(Debug, Serialize)]
pub struct FolderListing {
    /// This folder: relative to home (`""` for home itself), or in full in
    /// another place.
    pub path: String,
    /// The folder above, or `None` at the top of a place.
    pub parent: Option<String>,
    /// The top of the place this folder is in (`""` for home).
    pub root: String,
    pub dirs: Vec<Entry>,
    /// Every place, to jump between them: home first.
    pub places: Vec<Entry>,
}

/// Where the folder picker may go (D-101, from photoRx's D-76): the server
/// user's home, plus the folders in `config.toml`'s `browse` list, which
/// only someone at the server (or the desktop app's own window) can change.
/// Paths from the browser are relative to home (`Pictures/2024`), or in
/// full when they lie in another place (`/srv/photos/2024`). Each is
/// resolved with `canonicalize` and must still lie inside a place, the
/// same one check as [`resolve`]. Copied from photoRx's `browse.rs`.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Canonical home.
    pub home: Option<PathBuf>,
    /// The `browse` folders, canonical; missing ones are left out.
    pub extra: Vec<PathBuf>,
}

impl Places {
    pub fn new(home: Option<PathBuf>, listed: &[PathBuf]) -> Places {
        let mut extra: Vec<PathBuf> = Vec::new();
        for p in listed {
            if let Ok(real) = p.canonicalize()
                && real.is_dir()
                && !extra.contains(&real)
                && home.as_ref() != Some(&real)
            {
                extra.push(real);
            }
        }
        Places { home, extra }
    }

    /// The place holding a canonical path: home when it is there (so paths
    /// under home keep their short form), else the innermost listed one.
    fn root_of(&self, real: &Path) -> Option<&Path> {
        if let Some(h) = self.home.as_deref().filter(|h| real.starts_with(h)) {
            return Some(h);
        }
        self.extra
            .iter()
            .filter(|r| real.starts_with(r))
            .max_by_key(|r| r.components().count())
            .map(|r| r.as_path())
    }

    /// A browser path to a canonical path inside a place; `NotFound` when
    /// it is missing or outside every place (the browser is not told which).
    pub fn resolve(&self, path: &str) -> Result<PathBuf, BrowseError> {
        if path.starts_with('/') {
            let real = Path::new(path)
                .canonicalize()
                .map_err(|_| BrowseError::NotFound)?;
            return match self.root_of(&real) {
                Some(_) => Ok(real),
                None => Err(BrowseError::NotFound),
            };
        }
        resolve(self.home.as_deref().ok_or(BrowseError::NotFound)?, path)
    }

    /// The browser's form of a canonical path inside a place: relative to
    /// home, or in full; `None` outside every place.
    pub fn wire(&self, real: &Path) -> Option<String> {
        let root = self.root_of(real)?;
        Some(if Some(root) == self.home.as_deref() {
            relative(root, real)
        } else {
            real.to_string_lossy().into_owned()
        })
    }

    /// How a folder reads to a person: `~/Pictures` under home, in full
    /// anywhere else (the desktop app's dialog goes anywhere).
    pub fn shown(&self, real: &Path) -> String {
        match self.home.as_deref() {
            Some(h) if real.starts_with(h) => format!("~/{}", relative(h, real)),
            _ => real.display().to_string(),
        }
    }

    /// List the folders inside a folder in a place. Hidden ones (dot
    /// names) are skipped, and so are links leading outside its place.
    pub fn list(&self, path: &str) -> Result<FolderListing, BrowseError> {
        let dir = self.resolve(path)?;
        if !dir.is_dir() {
            return Err(BrowseError::NotFound);
        }
        let root = self
            .root_of(&dir)
            .ok_or(BrowseError::NotFound)?
            .to_path_buf();
        let mut dirs = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| BrowseError::Io(e.to_string()))? {
            let Ok(entry) = entry else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(real) = entry.path().canonicalize() else {
                continue;
            };
            if real.starts_with(&root)
                && real.is_dir()
                && let Some(path) = self.wire(&dir.join(&name))
            {
                dirs.push(Entry {
                    name,
                    path,
                    size: 0,
                    v: 0,
                });
            }
        }
        dirs.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.name.cmp(&b.name))
        });
        let parent = (dir != root)
            .then(|| dir.parent().and_then(|p| self.wire(p)))
            .flatten();
        let mut places = Vec::new();
        if self.home.is_some() {
            places.push(Entry {
                name: "Home".into(),
                path: String::new(),
                size: 0,
                v: 0,
            });
        }
        for r in &self.extra {
            places.push(Entry {
                name: r.to_string_lossy().into_owned(),
                path: r.to_string_lossy().into_owned(),
                size: 0,
                v: 0,
            });
        }
        Ok(FolderListing {
            path: self.wire(&dir).ok_or(BrowseError::NotFound)?,
            parent,
            root: self.wire(&root).ok_or(BrowseError::NotFound)?,
            dirs,
            places,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confined_to_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/a.JPG"), b"x").unwrap();
        fs::write(root.join("notes.txt"), b"x").unwrap();
        fs::write(root.join(".hidden.jpg"), b"x").unwrap();
        fs::write(tmp.path().join("outside.jpg"), b"x").unwrap();
        let root = root.canonicalize().unwrap();

        let top = list(&root, "").unwrap();
        assert_eq!(top.parent, None);
        assert_eq!(top.dirs.len(), 1);
        assert!(top.files.is_empty(), "only photos, no dot files");

        let sub = list(&root, "sub").unwrap();
        assert_eq!(sub.parent.as_deref(), Some(""));
        assert_eq!(sub.files[0].path, "sub/a.JPG");

        assert!(resolve(&root, "../outside.jpg").is_err());
        assert!(resolve(&root, "sub/../../outside.jpg").is_err());
        assert!(
            resolve(&root, "/sub/a.JPG").is_ok(),
            "leading slash is relative"
        );
        assert!(resolve(&root, "missing.jpg").is_err());

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(tmp.path().join("outside.jpg"), root.join("link.jpg"))
                .unwrap();
            assert!(resolve(&root, "link.jpg").is_err());
            assert!(list(&root, "").unwrap().files.is_empty());
        }
    }

    #[test]
    fn places_reach_home_and_the_listed_folders_only() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let home = base.join("home");
        let photos = base.join("srv/photos");
        fs::create_dir_all(home.join("Pictures")).unwrap();
        fs::create_dir_all(photos.join("2024")).unwrap();
        fs::create_dir_all(base.join("secret")).unwrap();
        let places = Places::new(Some(home.clone()), &[photos.clone(), base.join("gone")]);
        assert_eq!(places.extra, vec![photos.clone()]);

        // Home's folders stay relative; another place's travel in full.
        assert_eq!(places.resolve("Pictures").unwrap(), home.join("Pictures"));
        let full = photos.join("2024").display().to_string();
        assert_eq!(places.resolve(&full).unwrap(), photos.join("2024"));
        assert_eq!(places.wire(&photos.join("2024")).unwrap(), full);
        assert_eq!(places.shown(&home.join("Pictures")), "~/Pictures");

        // Nothing outside, by any route.
        assert!(
            places
                .resolve(&base.join("secret").display().to_string())
                .is_err()
        );
        assert!(places.resolve(&format!("{}/..", photos.display())).is_err());
        assert!(places.resolve("../secret").is_err());

        let l = places.list(&photos.display().to_string()).unwrap();
        assert_eq!(l.root, photos.display().to_string());
        assert_eq!(l.parent, None);
        assert_eq!(l.dirs.len(), 1);
        assert_eq!(l.places.len(), 2);
        assert_eq!(l.places[0].path, "");
        let l = places.list("").unwrap();
        assert_eq!((l.root.as_str(), l.dirs[0].name.as_str()), ("", "Pictures"));
    }
}
