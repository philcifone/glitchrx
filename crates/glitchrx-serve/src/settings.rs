//! Server settings the GUI can change (SPEC 4c): the library folder (what
//! Open browses) and the export folder (where Save As starts).
//!
//! They live in `~/.config/glitchrx/config.toml`:
//!
//! ```toml
//! library = "/home/phil/Pictures"
//! export = "/home/phil/Pictures/glitched"
//! browse = ["/srv/photos"]
//! open_to_other_devices = true
//! save_format = "glrx"
//! ```
//!
//! Folders are picked in the GUI with a folder browser limited to the
//! **places** (D-101, from photoRx's D-76): the home directory, plus the
//! folders in `browse`, which only whoever runs the server, or the desktop
//! app's own window, can change. The browser sees folders under home as
//! paths relative to it (`Pictures/glitched`), and others in full. The
//! desktop app's own window chooses with the system's folder dialog,
//! which goes anywhere. `--root` overrides the library for that run.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::browse::{BrowseError, Places};
use crate::panics::Hold;

/// The values in the file. Unknown keys are kept out of the way (ignored),
/// so a newer build's file still loads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub export: Option<PathBuf>,
    /// Folders beyond home the folder browser may open, in full (D-101).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub browse: Vec<PathBuf>,
    /// The desktop app's Downloads folder (D-102); none: the system's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloads: Option<PathBuf>,
    /// The desktop app's server listens on the network, not only on this
    /// computer (D-106, photoRx's D-83): Settings' Open to other devices,
    /// set only from the app's own window. Read by the app and by
    /// `glitchrx serve --desktop`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open_to_other_devices: bool,
    /// What Export saves as, on every device. None until chosen, and the app
    /// saves nothing until it is.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "known_format"
    )]
    pub save_format: Option<SaveFormat>,
}

/// A format Export can save, by its extension-like name (`glrx`, `jpeg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveFormat {
    Glrx,
    Tiff,
    Png,
    Jpeg,
    Webp,
    Avif,
    Dng,
    Bmp,
}

/// A format this build does not know (a newer one's) reads as not chosen,
/// rather than losing the rest of the file.
fn known_format<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SaveFormat>, D::Error> {
    let v = toml::Value::deserialize(d)?;
    Ok(v.try_into().ok())
}

/// The settings file, and the home directory folders must lie in.
pub struct SettingsStore {
    file: PathBuf,
    /// Canonical home directory.
    home: PathBuf,
    values: Mutex<Settings>,
}

/// `~/.config/glitchrx/config.toml` (or under `$XDG_CONFIG_HOME`).
pub fn default_file() -> Option<PathBuf> {
    crate::presets::default_dir().and_then(|d| d.parent().map(|p| p.join("config.toml")))
}

/// The user's home directory, from `$HOME`.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

impl SettingsStore {
    /// Load `file` (missing is fine: empty settings). Folders that no
    /// longer exist are dropped with a warning. One outside the places is
    /// kept: only the server's own user or the desktop app's window could
    /// have put it there.
    pub fn open(file: PathBuf, home: &Path) -> io::Result<SettingsStore> {
        let home = home.canonicalize()?;
        let mut values = match fs::read_to_string(&file) {
            Ok(text) => toml::from_str::<Settings>(&text).unwrap_or_else(|e| {
                tracing::warn!("{}: {e}; using defaults", file.display());
                Settings::default()
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
            Err(e) => return Err(io::Error::new(e.kind(), format!("{}: {e}", file.display()))),
        };
        for (key, slot) in [
            ("library", &mut values.library),
            ("export", &mut values.export),
            ("downloads", &mut values.downloads),
        ] {
            if let Some(p) = slot.as_ref() {
                match p.canonicalize() {
                    Ok(c) if c.is_dir() => *slot = Some(c),
                    _ => {
                        tracing::warn!(
                            "{}: {key} folder {} is gone; ignoring it",
                            file.display(),
                            p.display()
                        );
                        *slot = None;
                    }
                }
            }
        }
        Ok(SettingsStore {
            file,
            home,
            values: Mutex::new(values),
        })
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn get(&self) -> Settings {
        self.values.hold().clone()
    }

    /// Where the desktop app saves downloads (D-102): the setting, or the
    /// system's Downloads folder (`XDG_DOWNLOAD_DIR` in `user-dirs.dirs`,
    /// else `~/Downloads`). From photoRx's D-74.
    pub fn downloads(&self) -> PathBuf {
        if let Some(d) = self.get().downloads {
            return d;
        }
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| self.home.join(".config"));
        fs::read_to_string(config.join("user-dirs.dirs"))
            .ok()
            .and_then(|t| parse_download_dir(&t, &self.home))
            .unwrap_or_else(|| self.home.join("Downloads"))
    }

    /// Where the folder browser may go: home and the `browse` list, as
    /// they are now.
    pub fn places(&self) -> Places {
        Places::new(Some(self.home.clone()), &self.get().browse)
    }

    /// A folder from the browser as a canonical path: inside a place, or,
    /// from the desktop app's own window (`anywhere`), any folder given in
    /// full. Missing, outside or not a folder: `NotFound`.
    pub fn folder(&self, path: &str, anywhere: bool) -> Result<PathBuf, BrowseError> {
        let p = if anywhere && path.starts_with('/') {
            Path::new(path)
                .canonicalize()
                .map_err(|_| BrowseError::NotFound)?
        } else {
            self.places().resolve(path)?
        };
        if p.is_dir() {
            Ok(p)
        } else {
            Err(BrowseError::NotFound)
        }
    }

    /// A canonical folder as the browser sees it: relative to home, or in
    /// full (also outside every place, where only the desktop app put it).
    pub fn wire(&self, path: &Path) -> String {
        self.places()
            .wire(path)
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    }

    /// Replace the settings and write the file (atomically: a temporary
    /// file renamed over the old one).
    pub fn set(&self, values: Settings) -> io::Result<()> {
        let text = toml::to_string(&values).map_err(io::Error::other)?;
        let dir = self.file.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(b"# glitchrx settings, written by the GUI's Settings sheet.\n")?;
        tmp.write_all(text.as_bytes())?;
        tmp.persist(&self.file).map_err(|e| e.error)?;
        *self.values.hold() = values;
        Ok(())
    }
}

/// `XDG_DOWNLOAD_DIR` from a `user-dirs.dirs` file's text, as
/// `xdg-user-dir` reads it (photoRx's, copied).
fn parse_download_dir(text: &str, home: &Path) -> Option<PathBuf> {
    let line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let value = line.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    // `$HOME/` alone means "no Downloads folder": use the fallback.
    (path != home && path.is_absolute()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_downloads_folder() {
        let home = Path::new("/home/a");
        let read = |t: &str| parse_download_dir(t, home);
        assert_eq!(
            read("XDG_DOWNLOAD_DIR=\"$HOME/Dl\"\n"),
            Some(home.join("Dl"))
        );
        assert_eq!(
            read("# x\nXDG_DOWNLOAD_DIR=\"/data/dl\""),
            Some(PathBuf::from("/data/dl"))
        );
        assert_eq!(read("XDG_DOWNLOAD_DIR=\"$HOME/\""), None);
        assert_eq!(read("XDG_MUSIC_DIR=\"$HOME/M\""), None);
    }

    #[test]
    fn the_save_format_is_blank_until_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("config.toml");
        let open = || SettingsStore::open(file.clone(), tmp.path()).unwrap();
        assert_eq!(open().get().save_format, None);
        let s = open();
        s.set(Settings {
            save_format: Some(SaveFormat::Glrx),
            ..s.get()
        })
        .unwrap();
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains("save_format = \"glrx\"")
        );
        assert_eq!(open().get().save_format, Some(SaveFormat::Glrx));
        // One this build does not know loses nothing else.
        fs::write(
            &file,
            "open_to_other_devices = true\nsave_format = \"jxl\"\n",
        )
        .unwrap();
        let v = open().get();
        assert_eq!((v.save_format, v.open_to_other_devices), (None, true));
    }

    #[test]
    fn loads_saves_and_drops_what_is_gone_or_outside() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(home.join("Pictures/out")).unwrap();
        fs::create_dir_all(tmp.path().join("elsewhere")).unwrap();
        let file = home.join(".config/glitchrx/config.toml");

        // No file yet: empty settings.
        let s = SettingsStore::open(file.clone(), &home).unwrap();
        assert_eq!(s.get(), Settings::default());

        let pics = s.folder("Pictures", false).unwrap();
        s.set(Settings {
            library: Some(pics.clone()),
            export: Some(s.folder("Pictures/out", false).unwrap()),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(s.wire(&pics), "Pictures");
        let again = SettingsStore::open(file.clone(), &home).unwrap();
        assert_eq!(again.get().library, Some(pics));

        // Not there any more: dropped on load. Outside home: kept, since
        // only the server's user or the desktop app could put it there.
        let elsewhere = tmp.path().join("elsewhere").canonicalize().unwrap();
        fs::write(
            &file,
            format!(
                "library = {:?}\nexport = {:?}\nfuture = 1\n",
                elsewhere,
                home.join("gone")
            ),
        )
        .unwrap();
        let loaded = SettingsStore::open(file.clone(), &home).unwrap().get();
        assert_eq!(
            (loaded.library, loaded.export),
            (Some(elsewhere.clone()), None)
        );

        // The folder picker never leaves home, unless the folder is listed
        // in `browse` or chosen in the desktop app.
        let full = elsewhere.display().to_string();
        assert!(s.folder("..", false).is_err());
        assert!(s.folder("../elsewhere", false).is_err());
        assert!(s.folder(&full, false).is_err());
        assert!(s.folder("missing", false).is_err());
        assert!(s.folder("", false).is_ok());
        assert_eq!(s.folder(&full, true).unwrap(), elsewhere);
        s.set(Settings {
            browse: vec![elsewhere.clone()],
            ..s.get()
        })
        .unwrap();
        assert_eq!(s.folder(&full, false).unwrap(), elsewhere);
        assert_eq!(s.wire(&elsewhere), full);
    }
}
