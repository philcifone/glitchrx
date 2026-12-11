//! `vocoder` (0.10.0), after Audacity's Vocoder: one signal's spectral
//! envelope pressed onto another's, here the photo and a second picture.
//!
//! In a studio, a vocoder makes a synth "talk": the voice (the
//! *modulator*) is split into frequency bands, and the strength of each
//! band, moment by moment, sets the strength of the same band of the synth
//! (the *carrier*). Here the two signals are the photo and one of the
//! setlist's pictures, fitted to the canvas, read as samples along the rows
//! in the jam's encoding. `shapes` picks the modulator, whose broad
//! brightness and band strengths the result follows; the other one
//! supplies the texture, the fine detail inside each band.
//!
//! It runs on the FFT ([`crate::fft::spectral`]), as Row Cross-Synthesis
//! does. Each frame of the carrier is split into `bands` bands spaced
//! evenly on a log scale (as an ear, and Audacity's band filters, space
//! them). Each band is scaled by the modulator's strength in it over the
//! carrier's own (the root of the mean power of its bins), so the band
//! keeps the carrier's detail at the modulator's level, and the frame's
//! average (bin 0, broad brightness) is the modulator's. Few bands give
//! blocky, posterized shapes over the texture; many follow the shapes more
//! closely.

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::dsp::pow;
use crate::error::Result;
use crate::fft::{Complex, hann, mirror, plan};
use crate::params::{Kind, ParamSpec};
use crate::picture::Fit;
use crate::rng::Rng;
use crate::sound::Reach;

const FRAMES: &[&str] = &["256", "512", "1024", "2048", "4096"];

/// The most a band is raised: where the texture is all but silent in a
/// band, raising it to the shapes' level would raise mostly rounding
/// noise, so it is held at 30 dB.
const MAX_GAIN: f64 = 31.6;

pub static INFO: EffectInfo = EffectInfo {
    id: "vocoder",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Vocoder",
    summary: "One picture's texture carried by another's shapes: the photo and one of the setlist's pictures.",
    details: "`picture` is one of the setlist's pictures (on the command line, its file), \
              fitted to the canvas by `fit`: `fill` covers it and crops the rest evenly, `fit` \
              shows all of it on mid-grey, `stretch` ignores its proportions. `shapes` says which \
              of the two gives the shapes; the other gives the texture. Along the rows, each \
              frame of the texture is split into `bands` bands, and each band is set to the \
              shapes' strength in it, with the shapes' broad brightness. Few bands give blocky, \
              posterized shapes; many follow them closely. `frame` is the FFT's frame length in \
              samples: longer frames hold longer shapes. Until a picture is chosen, the jam \
              changes nothing.",
    params: &[
        ParamSpec {
            name: "picture",
            kind: Kind::Picture,
            default: "",
            help: "the second picture, one of the setlist's pictures (on the command line, its file)",
        },
        ParamSpec {
            name: "shapes",
            kind: Kind::Choice(&["photo", "picture"]),
            default: "photo",
            help: "which one gives the shapes; the other gives the texture",
        },
        ParamSpec {
            name: "bands",
            kind: Kind::Int { min: 2, max: 48 },
            default: "16",
            help: "frequency bands: few are blocky, many follow the shapes closely",
        },
        ParamSpec {
            name: "fit",
            kind: Kind::Choice(&Fit::NAMES),
            default: "fill",
            help: "how a picture of another shape fits: cover and crop, fit on grey, or stretch",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "1024",
            help: "FFT frame length in samples: longer holds longer shapes",
        },
        // The sound prototype (0.10.0, command line only): a song in the
        // picture's place.
        ParamSpec {
            name: "sound",
            kind: Kind::Sound,
            default: "",
            help: "a sound file (MP3, M4A, FLAC, WAV, Ogg) in place of the picture: `shapes=picture` means the sound's",
        },
        ParamSpec {
            name: "reach",
            kind: Kind::Choice(&Reach::NAMES),
            default: "loop",
            help: "how the sound covers the photo: at its own pace, starting over (loop), or slowed to cover it once (stretch)",
        },
        ParamSpec {
            name: "start",
            kind: Kind::Float {
                min: 0.0,
                max: 3600.0,
            },
            default: "0",
            help: "where in the sound to begin, in seconds",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // Bands of a preview hold other detail, as for the other FFT effects:
    // close live, exact on pause.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --vocoder picture=texture.jpg,shapes=photo,bands=12 photo.jpg",
    build: |p| {
        Ok(Box::new(Vocoder {
            picture: p.picture("picture").map(str::to_string),
            shapes_from_photo: p.choice("shapes") == "photo",
            bands: p.int("bands") as usize,
            fit: Fit::from_name(p.choice("fit")),
            frame: p.choice("frame").parse().unwrap_or(1024),
            sound: p.sound("sound").map(str::to_string),
            reach: Reach::from_name(p.choice("reach")),
            start: p.float("start"),
        }))
    },
};

struct Vocoder {
    picture: Option<String>,
    shapes_from_photo: bool,
    bands: usize,
    fit: Fit,
    /// Frame length at full resolution.
    frame: usize,
    sound: Option<String>,
    reach: Reach,
    start: f64,
}

/// Band edges for `n`-sample frames: bins `edges[j]..edges[j + 1]`, from
/// bin 1 to the last, spaced evenly on a log scale, each at least one bin
/// wide (so short frames may have fewer bands than asked).
fn band_edges(n: usize, bands: usize) -> Vec<usize> {
    let end = n / 2 + 1;
    let mut edges = vec![1usize];
    for j in 1..=bands {
        let at = pow(end as f64, j as f64 / bands as f64).round() as usize;
        let last = *edges.last().unwrap_or(&1);
        let at = at.clamp(last + 1, end);
        if at > last {
            edges.push(at);
        }
        if at == end {
            break;
        }
    }
    if *edges.last().unwrap_or(&1) < end {
        edges.push(end);
    }
    edges
}

/// Root of the mean power of some bins: a band's strength.
fn strength(bins: &[Complex]) -> f64 {
    let power: f64 = bins.iter().map(|b| b.re * b.re + b.im * b.im).sum();
    (power / bins.len() as f64).sqrt()
}

impl Effect for Vocoder {
    fn run(&self, _w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        // No picture chosen, or not loaded: nothing to carry.
        Ok(())
    }

    fn picture(&self) -> Option<(&str, Fit)> {
        self.picture.as_deref().map(|id| (id, self.fit))
    }

    fn sound(&self) -> Option<(&str, Reach, f64)> {
        self.sound.as_deref().map(|id| (id, self.reach, self.start))
    }

    fn run_with(&self, w: &mut Window<'_>, picture: &[u8], _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        let hop = n / 4;
        let (enc, width, frame) = (w.encoding, w.encoding.width(), w.frame());
        let len = w.frames();
        if len == 0 {
            return Ok(());
        }
        // The carrier is transformed in place, the modulator read beside
        // it: with the shapes from the photo, the picture's bytes take the
        // window's place first.
        let modulator: Vec<u8> = if self.shapes_from_photo {
            let photo = w.bytes.to_vec();
            w.bytes.copy_from_slice(picture);
            photo
        } else {
            picture.to_vec()
        };
        let edges = band_edges(n, self.bands);
        let p = plan(n);
        let window = hann(n);
        let bins = n / 2 + 1;
        let apply = |ch: usize, k: usize, x: &mut [Complex]| {
            // The modulator's frame at the same place, transformed the
            // same way (see `fft::spectral`).
            let start = (k * hop) as isize - (n - hop) as isize;
            let xs: Vec<f64> = (0..n)
                .map(|i| {
                    let at = mirror(start + i as isize, len) * frame + ch * width;
                    enc.read(&modulator[at..at + width]) * window[i]
                })
                .collect();
            let mut m = vec![Complex::ZERO; bins];
            let mut work = vec![Complex::ZERO; n / 2];
            p.forward(&xs, &mut m, &mut work);
            // The Hann window leaks half of the average into bin 1, with
            // the sign flipped: taken out of both before the bands are
            // measured, and the new average's put back after.
            m[1] = m[1].sub(m[0].scale(-0.5));
            x[1] = x[1].sub(x[0].scale(-0.5));
            for b in edges.windows(2) {
                let (lo, hi) = (b[0], b[1]);
                let own = strength(&x[lo..hi]);
                let gain = if own > 0.0 {
                    (strength(&m[lo..hi]) / own).min(MAX_GAIN)
                } else {
                    0.0
                };
                for v in &mut x[lo..hi] {
                    *v = v.scale(gain);
                }
            }
            // Broad brightness from the shapes.
            x[0] = m[0];
            x[1] = x[1].add(x[0].scale(-0.5));
        };
        w.spectral(n, hop, &apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::params::Units;
    use crate::samples::Encoding;

    /// Run with a picture, mono u8, as one window of a `width`-wide raster.
    fn with(list: &str, bytes: &mut [u8], picture: &[u8], width: usize) {
        let id = format!("picture={}{}", crate::picture::PREFIX, "0".repeat(32));
        let e = make(&INFO, &format!("{id},{list}"));
        let units = Units::full(width, bytes.len() / (width * 3));
        let mut w = Window {
            bytes,
            start: 0,
            encoding: Encoding::U8,
            channels: 1,
            units: &units,
            cancel: &|| false,
        };
        e.run_with(&mut w, picture, &mut Rng::new(1)).unwrap();
    }

    #[test]
    fn bands_cover_every_bin_once() {
        for (n, bands) in [(256, 16), (1024, 2), (64, 48), (4096, 48)] {
            let e = band_edges(n, bands);
            assert_eq!((e[0], *e.last().unwrap()), (1, n / 2 + 1), "{n} {bands}");
            assert!(e.windows(2).all(|w| w[1] > w[0]));
            assert!(e.len() - 1 <= bands);
        }
    }

    #[test]
    fn without_a_picture_nothing_changes() {
        let e = make(&INFO, "");
        assert!(e.picture().is_none());
        let orig = noise(30_000, 2);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn a_picture_against_itself_comes_back() {
        // Shapes and texture the same: every band's gain is 1.
        let orig = noise(60_000, 3);
        let mut b = orig.clone();
        with("frame=256", &mut b, &orig, 200);
        let off = b
            .iter()
            .zip(&orig)
            .filter(|(x, y)| (**x as i32 - **y as i32).abs() > 1)
            .count();
        assert!(off < b.len() / 200, "{off}");
    }

    #[test]
    fn the_shapes_set_the_brightness() {
        // Shapes: dark left half of every row, bright right half. Texture:
        // noise about mid-grey. The result follows the shapes on average.
        let (width, rows) = (256usize, 40usize);
        let shapes: Vec<u8> = (0..width * rows)
            .flat_map(|i| {
                let v = if i % width < width / 2 { 40 } else { 215 };
                [v, v, v]
            })
            .collect();
        let texture = noise(shapes.len(), 8);
        let mut b = texture.clone();
        with("shapes=picture,frame=256,bands=8", &mut b, &shapes, width);
        let half = |left: bool| {
            let mut sum = 0u64;
            let mut count = 0u64;
            for r in 5..rows - 5 {
                let row = &b[3 * width * r..3 * width * (r + 1)];
                let part = if left {
                    &row[3 * 20..3 * 100]
                } else {
                    &row[3 * 156..3 * 236]
                };
                sum += part.iter().map(|&v| v as u64).sum::<u64>();
                count += part.len() as u64;
            }
            sum / count
        };
        assert!(
            half(false) > half(true) + 60,
            "{} vs {}",
            half(true),
            half(false)
        );
    }

    #[test]
    fn repeatable() {
        let photo = noise(30_000, 4);
        let pic = noise(30_000, 5);
        let a = {
            let mut b = photo.clone();
            with("bands=5", &mut b, &pic, 100);
            b
        };
        let mut b = photo.clone();
        with("bands=5", &mut b, &pic, 100);
        assert_eq!(a, b);
    }
}
