//! `freqshift`: Frequency Shift (0.5.1, an original; the analog studio's
//! "Bode frequency shifter", which Audacity does not have).
//!
//! Change Pitch multiplies every frequency by the same ratio, so a detail
//! and its finer echoes (its harmonics) stay in step. A frequency shifter
//! adds the same amount to every frequency instead: a pattern repeating
//! every 10 px and one every 5 px both move up by one cycle per `by`, and
//! they no longer line up. Edges and texture turn metallic, striped and
//! out of tune with themselves.
//!
//! On the STFT: each frame's bins move up (or down) by the same number of
//! bins, frequencies pushed past the top (or below the bottom) drop out,
//! and the average stays, so the picture keeps its level. The average is
//! bin 0 and, as the Hann window shapes it, minus half of it in bin 1
//! too (a windowed flat color is a slow bump); that share of bin 1 stays
//! with it, or flat areas would come out striped. Moving a
//! frame's bins multiplies it by a wave that starts fresh in each frame,
//! so each frame is turned by the phase that wave would have reached at
//! its start; with a hop of a quarter frame that is a quarter turn per
//! frame per bin moved, an exact angle, and the frames join seamlessly.

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::fft::Complex;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

const FRAMES: &[&str] = &["256", "512", "1024", "2048", "4096"];

pub static INFO: EffectInfo = EffectInfo {
    id: "freqshift",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, after the analog frequency shifter)",
    summary: "Add the same frequency to all detail, so it stops lining up with itself: metallic stripes.",
    details: "Pitch multiplies every frequency; this adds to it. Every detail moves up (or down) by \
              one cycle per `by`, so a pattern and its finer echoes fall out of step and edges \
              turn metallic and striped. Smaller `by` shifts further. Shifted down, the broadest \
              shapes drop out; shifted up, the finest. The picture keeps its average. `frame` \
              is the FFT's frame length in samples: longer frames shift more cleanly, shorter \
              ones warble.",
    params: &[
        ParamSpec {
            name: "by",
            kind: Kind::Size,
            default: "12px",
            help: "shift by one cycle per this distance; smaller shifts further (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "direction",
            kind: Kind::Choice(&["up", "down"]),
            default: "up",
            help: "toward finer detail (up) or broader (down)",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "1024",
            help: "FFT frame length in samples: longer is cleaner, shorter warbles",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // The shift is whole bins, rounded differently at a preview's frame
    // length; close live, exact on pause.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --freqshift by=6px,direction=down photo.jpg",
    build: |p| {
        Ok(Box::new(FreqShift {
            by: p.size("by"),
            up: p.choice("direction") == "up",
            frame: p.choice("frame").parse().unwrap_or(1024),
        }))
    },
};

struct FreqShift {
    by: Bound,
    up: bool,
    /// Frame length at full resolution.
    frame: usize,
}

impl Effect for FreqShift {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        let bins = n / 2 + 1;
        // One cycle per `by`: `by` in samples here, then as bins of this
        // frame (bin j is j cycles per frame), whole.
        let samples = w.units.to_raster(w.units.full_bytes(self.by)) as f64 / w.frame() as f64;
        let delta = ((n as f64 / samples.max(2.0)).round() as usize).min(bins - 1);
        if delta == 0 {
            return Ok(());
        }
        let up = self.up;
        let apply = |_: usize, k: usize, x: &mut [Complex]| {
            // Frame k starts k quarter frames along: the wave of `delta`
            // cycles per frame has turned delta * k / 4 times by then.
            let quarter = ((delta * k) % 4) as f64 / 4.0;
            let turn = Complex::turns(if up { quarter } else { -quarter });
            // The average's share of bin 1 stays put (see above).
            let leak = x[0].scale(-0.5);
            x[1] = x[1].sub(leak);
            let mut out = vec![Complex::ZERO; bins];
            out[0] = x[0];
            out[1] = leak;
            for (j, &v) in x.iter().enumerate().skip(1) {
                let to = if up { j + delta } else { j.wrapping_sub(delta) };
                if (1..bins).contains(&to) {
                    out[to] = out[to].add(v.mul(turn));
                }
            }
            x.copy_from_slice(&out);
        };
        w.spectral(n, n / 4, &apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// A flat color is all average, which stays: nothing to shift.
    #[test]
    fn flat_stays_flat() {
        let mut b = vec![90u8; 3 * 9000];
        run(make(&INFO, "").as_ref(), &mut b, 300, Encoding::U8);
        assert!(b.iter().all(|&v| (89..=91).contains(&v)));
    }

    /// A wave shifted up comes out faster: it crosses its middle more
    /// often. Down, past the bottom, it is gone. (A wave slower than a
    /// frame is part of each frame's average, which stays.)
    #[test]
    fn a_wave_moves_up_or_out() {
        let wave: Vec<u8> = (0..3 * 12_000)
            .map(|i| (128.0 + 80.0 * crate::dsp::sin_turns(i as f64 / 60.0)).round() as u8)
            .collect();
        let crossings = |b: &[u8]| {
            b.windows(2)
                .filter(|p| (p[0] < 128) != (p[1] < 128))
                .count()
        };
        let mut b = wave.clone();
        run(
            make(&INFO, "by=40,frame=1024").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        assert!(
            crossings(&b) > crossings(&wave) * 2,
            "{} vs {}",
            crossings(&b),
            crossings(&wave)
        );
        let mut b = wave.clone();
        run(
            make(&INFO, "by=40,direction=down,frame=1024").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        // Inside the window: at its very ends the mirrored edge kinks,
        // which leaves a few samples of faster detail.
        let swing = b[64..b.len() - 64]
            .iter()
            .map(|&v| (v as i32 - 128).abs())
            .max()
            .unwrap();
        assert!(swing < 20, "{swing}");
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "by=2px,frame=256",
            "by=100px,direction=down,frame=4096",
            "by=1",
        ] {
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
