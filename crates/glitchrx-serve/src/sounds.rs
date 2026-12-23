//! The setlists' sounds (0.10.0): audio a jam uses in place of a second
//! picture, such as the vocoder's.
//!
//! Kept as the pictures are (see `pictures.rs`), with one difference: what
//! goes on disk is not the file as it came but a WAV of its decoded
//! samples (`sound::to_wav`), so reading it back after a restart, or on
//! another machine, gives the same samples and so the same fingerprint.
//! The folder is [`default_dir`] (`~/.local/share/glitchrx/sounds`), each
//! sound `HEX.wav`. In memory: the WAV (for projects), the samples (for
//! rendering) and a few hundred peaks (for drawing its waveform).
//!
//! The same sound given twice is kept once. Past [`MAX_HELD`] in memory,
//! the one used longest ago is let go there (it stays on disk). Nothing is
//! ever deleted from the folder.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use glitchrx_core::Recipe;
use glitchrx_core::picture;
use glitchrx_core::sound::{self, Sound, Sounds};
use serde::Serialize;

use crate::api::{ApiError, ApiResult};
use crate::panics::{Hold as _, survive};

/// Sounds held in memory at once: up to about 115 MB each.
const MAX_HELD: usize = 8;
/// Peaks sent for a waveform: one per two CSS pixels of a wide card.
const PEAKS: usize = 200;

/// `$XDG_DATA_HOME/glitchrx/sounds`, or `~/.local/share/glitchrx/sounds`.
pub fn default_dir() -> Option<PathBuf> {
    crate::pictures::default_dir().map(|p| p.with_file_name("sounds"))
}

/// What the GUI is told about a sound.
#[derive(Debug, Clone, Serialize)]
pub struct SoundInfo {
    pub id: String,
    pub name: String,
    /// Its length, in seconds.
    pub seconds: f64,
    pub rate: u32,
    /// The kept WAV's size in bytes (what it adds to a project).
    pub size: usize,
    /// The loudest sample in each of [`PEAKS`] stretches, 0 to 32767.
    pub peaks: Vec<u16>,
}

struct Held {
    info: SoundInfo,
    wav: Arc<Vec<u8>>,
}

#[derive(Default)]
struct Inner {
    held: BTreeMap<String, Held>,
    decoded: Sounds,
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

    fn hold(&mut self, held: Held, sound: Sound) {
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
        self.decoded.insert(id.clone(), Arc::new(sound));
        self.held.insert(id.clone(), held);
        self.order.push_back(id);
    }
}

#[derive(Default)]
pub struct SoundStore {
    inner: Mutex<Inner>,
    /// Where sounds are kept between runs; none keeps them in memory only
    /// (tests).
    dir: Option<PathBuf>,
}

impl SoundStore {
    /// Sounds in memory only.
    pub fn new() -> SoundStore {
        SoundStore::default()
    }

    /// Sounds kept in `dir` (made when the first one comes).
    pub fn in_dir(dir: PathBuf) -> SoundStore {
        SoundStore {
            dir: Some(dir),
            ..SoundStore::default()
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.hold()
    }

    /// Keep a sound file (MP3, M4A, FLAC, WAV, Ogg), named `name`:
    /// decoded, fingerprinted and written to the folder as a WAV (slow:
    /// call off the async runtime). A sound already kept answers with the
    /// name given now.
    pub fn add(&self, name: &str, bytes: &[u8]) -> ApiResult<SoundInfo> {
        let (id, decoded) = sound::decode(bytes).map_err(|e| ApiError::bad(e.to_string()))?;
        if let Some(info) = self.info(&id) {
            return Ok(SoundInfo {
                name: name.to_string(),
                ..info
            });
        }
        let wav = sound::to_wav(&decoded);
        if let Some(dir) = &self.dir
            && let Err(e) = write(dir, &id, &wav)
        {
            tracing::warn!("could not keep sound {name} in {}: {e}", dir.display());
        }
        Ok(self.hold(&id, name, wav, decoded))
    }

    /// Keep a sound from a project: already a WAV of its samples, checked
    /// against its fingerprint. Whether it was.
    pub fn add_kept(&self, id: &str, name: &str, wav: Vec<u8>) -> bool {
        match sound::decode(&wav) {
            Ok((found, decoded)) if found == id => {
                if !self.lock().held.contains_key(id) {
                    if let Some(dir) = &self.dir {
                        let _ = write(dir, id, &wav);
                    }
                    self.hold(id, name, wav, decoded);
                }
                true
            }
            _ => false,
        }
    }

    fn hold(&self, id: &str, name: &str, wav: Vec<u8>, decoded: Sound) -> SoundInfo {
        let info = SoundInfo {
            id: id.to_string(),
            name: name.to_string(),
            seconds: decoded.seconds(),
            rate: decoded.rate,
            size: wav.len(),
            peaks: sound::peaks(&decoded, PEAKS),
        };
        let held = Held {
            info: info.clone(),
            wav: Arc::new(wav),
        };
        self.lock().hold(held, decoded);
        info
    }

    /// Make sure a sound is in memory, from the folder if need be; whether
    /// it is now.
    fn load(&self, id: &str) -> bool {
        if self.lock().held.contains_key(id) {
            return true;
        }
        let (Some(dir), Some(hex)) = (&self.dir, picture::hex(id)) else {
            return false;
        };
        let path = dir.join(format!("{hex}.wav"));
        let Ok(bytes) = std::fs::read(&path) else {
            return false;
        };
        // One that breaks its reader is missing, as a damaged one is.
        let read = survive(&format!("reading {}", path.display()), || {
            sound::decode(&bytes)
        });
        match read {
            Some(Ok((found, decoded))) if found == id => {
                self.hold(id, "sound.wav", bytes, decoded);
                true
            }
            _ => {
                tracing::warn!("{} is not the sound its name says", path.display());
                false
            }
        }
    }

    /// What the server knows of a sound, if it has it.
    pub fn info(&self, id: &str) -> Option<SoundInfo> {
        self.load(id)
            .then(|| self.lock().held.get(id).map(|h| h.info.clone()))
            .flatten()
    }

    /// The sounds `recipe` names (its jams' and its `[sounds]`), for
    /// rendering it.
    pub fn for_recipe(&self, recipe: &Recipe) -> Sounds {
        let mut ids = recipe.sound_ids();
        ids.extend(recipe.sounds.keys().cloned());
        for id in &ids {
            self.load(id);
        }
        let mut inner = self.lock();
        for id in &ids {
            inner.touch(id);
        }
        inner.decoded.only(ids.iter().map(String::as_str))
    }

    /// The kept WAVs of the sounds in `recipe`'s `[sounds]`, for a project.
    pub fn files_for(&self, recipe: &Recipe) -> Vec<(String, Arc<Vec<u8>>)> {
        for id in recipe.sounds.keys() {
            self.load(id);
        }
        let inner = self.lock();
        recipe
            .sounds
            .keys()
            .filter_map(|id| inner.held.get(id).map(|h| (id.clone(), h.wav.clone())))
            .collect()
    }
}

/// Write a sound into `dir` as `HEX.wav`: whole to a side file, then
/// renamed, so a crash never leaves half of one under its real name.
fn write(dir: &Path, id: &str, wav: &[u8]) -> std::io::Result<()> {
    let hex = picture::hex(id).ok_or_else(|| std::io::Error::other("not a fingerprint"))?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{hex}.wav"));
    if path.exists() {
        return Ok(());
    }
    let part = dir.join(format!("{hex}.part"));
    std::fs::write(&part, wav)?;
    std::fs::rename(&part, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(seed: i32) -> Vec<u8> {
        sound::to_wav(&Sound {
            rate: 8000,
            samples: (0..3000)
                .map(|i| ((i * seed) % 4000 - 2000) as i16)
                .collect(),
        })
    }

    #[test]
    fn the_same_sound_is_held_once_and_found_by_recipes() {
        let s = SoundStore::new();
        let a = s.add("a.wav", &wav(3)).unwrap();
        let again = s.add("song.wav", &wav(3)).unwrap();
        assert_eq!(a.id, again.id);
        assert_eq!(again.name, "song.wav");
        assert_eq!(a.peaks.len(), PEAKS);
        let mut r = Recipe::default();
        r.sounds.insert(a.id.clone(), "a.wav".into());
        assert!(s.for_recipe(&r).contains(&a.id));
        assert_eq!(s.files_for(&r).len(), 1);
        assert!(s.add("bad.mp3", &[1, 2, 3]).is_err());
        assert!(
            !s.add_kept(&a.id, "x.wav", wav(5)),
            "not the sound its id says"
        );
    }

    #[test]
    fn sounds_outlive_the_server_in_their_folder() {
        let dir = std::env::temp_dir().join(format!("glitchrx-sounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = SoundStore::in_dir(dir.clone())
            .add("a.wav", &wav(7))
            .unwrap();
        let hex = picture::hex(&a.id).unwrap();
        assert!(dir.join(format!("{hex}.wav")).is_file());
        let again = SoundStore::in_dir(dir.clone());
        assert_eq!(again.info(&a.id).unwrap().rate, 8000);
        assert!(again.info("blake3:../../etc").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
