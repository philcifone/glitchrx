//! Sounds (0.10.0, a command-line prototype): an audio file a jam uses in
//! place of a second picture, such as the vocoder's.
//!
//! A sound is decoded once, when it is read, into 16-bit mono PCM, and from
//! then on only those integers are used. That is what keeps a render the
//! same everywhere: MP3, AAC and Vorbis decoders do floating-point math
//! (with platform `sin`/`cos` in their tables), so two machines might decode
//! the same file a hair apart, but the fingerprint is of the decoded
//! samples, so a sound that decoded differently is a different sound, never
//! a quietly different picture. (When sounds can be saved in a project,
//! the project will carry these samples, not the file, for the same
//! reason.)
//!
//! Where a sound is kept (the server's folder, a project), it is kept as
//! those samples, a 16-bit mono WAV ([`to_wav`]): reading that back gives
//! the same samples and so the same fingerprint on any machine. A FLAC of
//! the same samples would fingerprint the same, so the kept form can
//! change later without breaking a setlist.
//!
//! A sound is laid along the canvas as the photo's own bytes are read
//! (see [`lay`]): one sample per frame, in the jam's encoding, so an
//! effect reads the song exactly as it reads the photo. At full size a
//! sample is one frame; a preview's smaller canvas takes every so many,
//! so it shows the same stretch of the song in the same place.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as Decode;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::error::{Error, Result};
use crate::params::Units;
use crate::picture::PREFIX;
use crate::samples::Encoding;

/// The longest sound kept: 20 minutes, about 115 MB of samples at 48 kHz,
/// within a project's size cap for one entry. Far more than a photo holds
/// at one sample per frame (a 24 MP photo holds about 27 minutes in mono
/// u8; most of a song in RGB).
pub const MAX_SECONDS: usize = 20 * 60;

/// A decoded sound: mono 16-bit samples at their own rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub rate: u32,
    pub samples: Vec<i16>,
}

impl Sound {
    /// Its length in seconds, for messages.
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / self.rate.max(1) as f64
    }
}

/// The fingerprint of a sound's samples, in the form pictures use
/// (`blake3:` and 32 hex digits), so a jam's parameter reads the same.
/// "sound" goes in first, so a sound never shares a picture's.
pub fn fingerprint(s: &Sound) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"sound");
    h.update(&s.rate.to_le_bytes());
    h.update(&(s.samples.len() as u64).to_le_bytes());
    for v in &s.samples {
        h.update(&v.to_le_bytes());
    }
    format!("{PREFIX}{}", &h.finalize().to_hex()[..32])
}

/// Decode an audio file (MP3, AAC/M4A, FLAC, WAV, Ogg Vorbis): its
/// fingerprint and samples, mixed to mono.
pub fn decode(bytes: &[u8]) -> Result<(String, Sound)> {
    let bad = |e: Decode| Error::Unsupported(format!("not a sound glitchRx can read: {e}"));
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &Hint::new(),
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(bad)?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| Error::Unsupported("the file holds no sound".into()))?;
    let track_id = track.id;
    let rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(bad)?;
    let limit = MAX_SECONDS * rate as usize;
    let mut samples: Vec<i16> = Vec::new();
    let mut buffer: Option<SampleBuffer<i16>> = None;
    while samples.len() < limit {
        let packet = match format.next_packet() {
            Ok(p) => p,
            // The end of the file shows up as an I/O error.
            Err(Decode::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Decode::ResetRequired) => break,
            Err(e) => return Err(bad(e)),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged frame is skipped, as players do.
            Err(Decode::DecodeError(_)) => continue,
            Err(e) => return Err(bad(e)),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let buf = match &mut buffer {
            Some(b) if b.capacity() >= decoded.capacity() * channels => b,
            _ => buffer.insert(SampleBuffer::new(decoded.capacity() as u64, spec)),
        };
        buf.copy_interleaved_ref(decoded);
        // Mixed to mono with integers: the mean of the channels.
        samples.extend(buf.samples().chunks(channels).map(|f| {
            let sum: i32 = f.iter().map(|&v| v as i32).sum();
            (sum / channels as i32) as i16
        }));
    }
    samples.truncate(limit);
    if samples.is_empty() {
        return Err(Error::Unsupported("the sound is empty".into()));
    }
    let sound = Sound { rate, samples };
    Ok((fingerprint(&sound), sound))
}

/// The samples as a 16-bit mono PCM WAV file: how a sound is kept.
pub fn to_wav(s: &Sound) -> Vec<u8> {
    let data = (s.samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&s.rate.to_le_bytes());
    out.extend_from_slice(&(s.rate * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for v in &s.samples {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// A few hundred peaks of the sound (the loudest sample in each stretch,
/// 0 to 32767), for drawing its waveform.
pub fn peaks(s: &Sound, n: usize) -> Vec<u16> {
    let n = n.max(1);
    let len = s.samples.len();
    (0..n)
        .map(|i| {
            let (a, b) = (
                i * len / n,
                ((i + 1) * len / n).max(i * len / n + 1).min(len),
            );
            s.samples
                .get(a..b)
                .map_or(0, |part| {
                    part.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0)
                })
                .min(32767)
        })
        .collect()
}

/// How a sound of another length covers the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// At its own pace, one sample per frame of the full-size photo,
    /// starting over when it ends.
    Loop,
    /// Slowed or sped up to cover the canvas exactly once.
    Stretch,
}

impl Reach {
    pub const NAMES: [&'static str; 2] = ["loop", "stretch"];

    pub fn from_name(name: &str) -> Reach {
        match name {
            "stretch" => Reach::Stretch,
            _ => Reach::Loop,
        }
    }
}

/// The sounds a render can use, by fingerprint. Cheap to clone.
#[derive(Clone, Default, PartialEq)]
pub struct Sounds {
    map: BTreeMap<String, Arc<Sound>>,
}

impl Sounds {
    pub fn insert(&mut self, id: String, sound: Arc<Sound>) {
        self.map.insert(id, sound);
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Sound>> {
        self.map.get(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.map.contains_key(id)
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Only the sounds in `ids`.
    pub fn only<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Sounds {
        let mut map = BTreeMap::new();
        for id in ids {
            if let Some(s) = self.map.get(id) {
                map.insert(id.to_string(), s.clone());
            }
        }
        Sounds { map }
    }
}

impl std::fmt::Debug for Sounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.map.keys()).finish()
    }
}

/// The sound laid along a canvas of `units`, as bytes the canvas's size:
/// each frame (`channels` samples of `encoding`) holds one sample of the
/// sound in every channel, starting `start` samples in. Integer positions
/// throughout, so the same everywhere.
pub fn lay(
    sound: &Sound,
    units: &Units,
    encoding: Encoding,
    channels: usize,
    reach: Reach,
    start: usize,
) -> Vec<u8> {
    lay_stream(
        sound,
        units.len(),
        units.full_len(),
        encoding,
        channels,
        reach,
        start,
    )
}

/// As [`lay`], along a stream of `len` bytes that is `full_len` at full
/// size: a jam in another pixel layout (see `crate::layout`).
pub fn lay_stream(
    sound: &Sound,
    len: usize,
    full_len: usize,
    encoding: Encoding,
    channels: usize,
    reach: Reach,
    start: usize,
) -> Vec<u8> {
    let width = encoding.width();
    let frame = width * channels.max(1);
    let mut out = vec![0u8; len];
    // Silence first, so the bytes past the last whole frame are silent too.
    for s in out.chunks_exact_mut(width) {
        encoding.write(0.0, s);
    }
    let frames = (len / frame) as u64;
    let full = (full_len / frame).max(1) as u64;
    let len = sound.samples.len();
    if len == 0 {
        return out;
    }
    let start = start.min(len - 1);
    for (j, f) in out.chunks_exact_mut(frame).enumerate() {
        // This frame's place on the full-size photo.
        let i = j as u64 * full / frames.max(1);
        let at = match reach {
            Reach::Loop => (start as u64 + i) % len as u64,
            Reach::Stretch => start as u64 + i * (len - start) as u64 / full,
        } as usize;
        let x = sound.samples[at.min(len - 1)] as f64 / 32768.0;
        for s in f.chunks_exact_mut(width) {
            encoding.write(x, s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(n: usize) -> Sound {
        Sound {
            rate: 8000,
            samples: (0..n).map(|i| (i as i16).wrapping_mul(200)).collect(),
        }
    }

    #[test]
    fn fingerprints_follow_the_samples() {
        let a = ramp(100);
        assert!(crate::picture::is_id(&fingerprint(&a)));
        let mut b = a.clone();
        b.samples[5] += 1;
        assert_ne!(fingerprint(&a), fingerprint(&b));
    }

    #[test]
    fn a_kept_wav_reads_back_as_the_same_sound() {
        let s = Sound {
            rate: 22_050,
            samples: (0..5000).map(|i| ((i * 37) % 6000) as i16 - 3000).collect(),
        };
        let (id, back) = decode(&to_wav(&s)).unwrap();
        assert_eq!(back, s);
        assert_eq!(id, fingerprint(&s));
        assert_eq!(peaks(&s, 10).len(), 10);
    }

    #[test]
    fn a_loop_repeats_and_a_stretch_covers_once() {
        let s = ramp(10);
        let units = Units::full(10, 2); // 60 bytes: 60 mono u8 frames.
        let looped = lay(&s, &units, Encoding::U8, 1, Reach::Loop, 0);
        assert_eq!(looped.len(), 60);
        assert_eq!(looped[..10], looped[10..20]);
        let stretched = lay(&s, &units, Encoding::U8, 1, Reach::Stretch, 0);
        // Six frames per sample, in order.
        assert_eq!(stretched[0], stretched[5]);
        assert_ne!(stretched[5], stretched[6]);
        assert_eq!(stretched[59], looped[9]);
    }

    #[test]
    fn every_channel_of_a_frame_holds_the_same_sample() {
        let s = ramp(7);
        let units = Units::full(4, 4);
        let b = lay(&s, &units, Encoding::S16Le, 3, Reach::Loop, 2);
        assert_eq!(b.len(), units.len());
        assert_eq!(b[0..2], b[2..4]);
        assert_eq!(b[2..4], b[4..6]);
        // Two samples in.
        assert_eq!(i16::from_le_bytes([b[0], b[1]]), s.samples[2]);
    }

    #[test]
    fn a_preview_shows_the_same_place_in_the_song() {
        let s = ramp(1000);
        let full = Units::full(100, 10);
        let preview = Units {
            full_width: 100,
            full_height: 10,
            width: 50,
            height: 5,
        };
        let big = lay(&s, &full, Encoding::U8, 1, Reach::Loop, 0);
        let small = lay(&s, &preview, Encoding::U8, 1, Reach::Loop, 0);
        // Frame j of the preview is frame 4j of the full size.
        for j in [0, 7, 100, 749] {
            assert_eq!(small[j], big[4 * j], "{j}");
        }
    }
}
