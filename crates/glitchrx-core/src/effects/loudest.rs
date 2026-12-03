//! `loudest`: Keep the Loudest (0.5.1, an original).
//!
//! Each frame of the STFT is rebuilt from only its `keep` strongest
//! frequencies; everything else is dropped. A handful of waves is all a
//! stretch of picture gets, so detail becomes stripes, and edges a few
//! tones ringing out either side. (Audio codecs such as MP3 work in this
//! spirit, keeping what is loud and dropping what is masked; pushed this
//! far it is the codec's artifact made the point.)
//!
//! The strongest are picked by power, ties going to the lower frequency,
//! so the choice is the same on every machine. The average is always
//! kept, so the picture keeps its level: bin 0, and the share of bin 1
//! the Hann window gives it (minus half of bin 0; see `freqshift`).

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::fft::Complex;
use crate::params::{Kind, ParamSpec};
use crate::rng::Rng;

const FRAMES: &[&str] = &["256", "512", "1024", "2048", "4096"];

pub static INFO: EffectInfo = EffectInfo {
    id: "loudest",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original)",
    summary: "Rebuild each stretch from only its few strongest frequencies: detail becomes stripes.",
    details: "Each frame (`frame` samples) keeps its `keep` strongest frequencies and drops the \
              rest, so a stretch of picture is redrawn from a handful of waves: texture turns to \
              stripes and edges ring. Fewer kept is starker; longer frames give longer, cleaner \
              stripes, shorter ones a blockier patchwork. The picture keeps its average.",
    params: &[
        ParamSpec {
            name: "keep",
            kind: Kind::Int { min: 1, max: 128 },
            default: "12",
            help: "how many frequencies each frame keeps",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "1024",
            help: "FFT frame length in samples: longer stripes, or a blockier patchwork",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // A preview's frames hold other detail; close live, exact on pause.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --loudest keep=4,frame=2048 photo.jpg",
    build: |p| {
        Ok(Box::new(Loudest {
            keep: p.int("keep") as usize,
            frame: p.choice("frame").parse().unwrap_or(1024),
        }))
    },
};

struct Loudest {
    keep: usize,
    /// Frame length at full resolution.
    frame: usize,
}

impl Effect for Loudest {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        // A preview's shorter frame has fewer bins: keep the same share.
        let keep = ((self.keep * n) as f64 / self.frame as f64)
            .round()
            .max(1.0) as usize;
        if keep >= n / 2 {
            return Ok(()); // keeps every bin: the identity
        }
        let apply = |_: usize, _: usize, x: &mut [Complex]| {
            let leak = x[0].scale(-0.5);
            x[1] = x[1].sub(leak);
            let power = |j: usize| x[j].re * x[j].re + x[j].im * x[j].im;
            // Bins 1 up, strongest first (ties to the lower bin); only the
            // split at `keep` matters, so a selection, not a full sort.
            let mut order: Vec<usize> = (1..x.len()).collect();
            order.select_nth_unstable_by(keep, |&a, &b| {
                power(b).total_cmp(&power(a)).then(a.cmp(&b))
            });
            for &j in &order[keep..] {
                x[j] = Complex::ZERO;
            }
            x[1] = x[1].add(leak);
        };
        w.spectral(n, n / 4, &apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn keeping_every_frequency_changes_nothing() {
        let orig = noise(20_000, 4);
        let mut b = orig.clone();
        run(
            make(&INFO, "keep=128,frame=256").as_ref(),
            &mut b,
            100,
            Encoding::U8,
        );
        assert_eq!(b, orig);
    }

    /// A strong wave under faint noise: keeping a few frequencies keeps the
    /// wave and loses most of the noise.
    #[test]
    fn keeps_the_strong_and_drops_the_faint() {
        let len = 3 * 20_000;
        let hiss = noise(len, 7);
        let wave = |i: usize| 90.0 * crate::dsp::sin_turns(i as f64 / 128.0);
        let orig: Vec<u8> = (0..len)
            .map(|i| (128.0 + wave(i) + (hiss[i] as f64 - 128.0) * 0.1).round() as u8)
            .collect();
        let off = |b: &[u8]| {
            b.iter()
                .enumerate()
                .map(|(i, &v)| (v as f64 - 128.0 - wave(i)).abs())
                .sum::<f64>()
                / b.len() as f64
        };
        let mut b = orig.clone();
        run(
            make(&INFO, "keep=4,frame=1024").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        assert!(off(&b) < off(&orig) * 0.5, "{} vs {}", off(&b), off(&orig));
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in ["keep=1,frame=256", "keep=100,frame=4096", "keep=3"] {
            let a = {
                let mut b = noise(30_000, 3);
                run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
                b
            };
            let mut b = noise(30_000, 3);
            run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
            assert_eq!(a, b, "{list}");
        }
    }
}
