//! `crossrow`: Row Cross-Synthesis (0.5.1, an original; a vocoder's
//! cousin that needs no second picture).
//!
//! Cross-synthesis builds a sound from two: the magnitudes of one (its
//! tone color) with the phases of the other (its timing). Here the other
//! is the picture itself, `up` higher (default 12 rows): each frame of
//! the stream is rebuilt from its own magnitudes and the phases of the
//! frame exactly that far back in the stream, which for whole rows is the
//! same spot that many rows higher. (`up` is a size, so a preview, whose
//! rows are fewer, reaches as far up the picture as the export.) Phases carry where
//! edges and shapes sit, so the shapes from above come down into this
//! row's texture and colors: ghosted, re-textured copies, offset by `up`. With `take=magnitudes` the other way round: this row's shapes in
//! the texture from above.
//!
//! Each frame from above is transformed afresh from a copy of the window
//! (mirrored back into it above its first row), so frames stay
//! independent and run on every core. The average (bin 0 and its Hann
//! share of bin 1; see `freqshift`) is this frame's own, so light and
//! shade stay where they are.

use super::eq::scaled_frame;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::fft::{Complex, hann, mirror, plan};
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

const FRAMES: &[&str] = &["256", "512", "1024", "2048", "4096"];

pub static INFO: EffectInfo = EffectInfo {
    id: "crossrow",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, after the vocoder's cross-synthesis)",
    summary: "Rebuild each spot from the shapes of the rows above, in its own texture: ghosted copies.",
    details: "Cross-synthesis with the picture itself. Each frame keeps how much of each size of \
              detail it holds (its texture and color) but takes where that detail sits (its \
              phases) from the same spot `up` higher, so the shapes above come down as \
              ghosted, re-textured copies. `take=magnitudes` swaps them: this row's shapes in \
              the texture from above. Light and shade are kept. `frame` is the FFT's frame \
              length in samples: longer frames carry longer stretches of shape.",
    params: &[
        ParamSpec {
            name: "up",
            kind: Kind::Size,
            default: "12rows",
            help: "how far up the other half comes from; whole rows keep it straight above \
                   (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "take",
            kind: Kind::Choice(&["phases", "magnitudes"]),
            default: "phases",
            help: "take the shapes from above (phases) or the texture (magnitudes)",
        },
        ParamSpec {
            name: "frame",
            kind: Kind::Choice(FRAMES),
            default: "1024",
            help: "FFT frame length in samples: longer carries longer shapes",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    // Rows of a preview hold other detail; close live, exact on pause.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --crossrow up=40rows,take=magnitudes photo.jpg",
    build: |p| {
        Ok(Box::new(CrossRow {
            up: p.size("up"),
            phases: p.choice("take") == "phases",
            frame: p.choice("frame").parse().unwrap_or(1024),
        }))
    },
};

struct CrossRow {
    up: Bound,
    /// Take the phases from above (else the magnitudes).
    phases: bool,
    /// Frame length at full resolution.
    frame: usize,
}

impl Effect for CrossRow {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let n = scaled_frame(w, self.frame);
        let (hop, bins) = (n / 4, n / 2 + 1);
        let (enc, width, frame) = (w.encoding, w.encoding.width(), w.frame());
        let len = w.frames();
        // `up` in samples per channel at this raster's scale, rounded
        // where it is not a whole number of frames.
        let back =
            (w.units.to_raster(w.units.full_bytes(self.up)) as f64 / frame as f64).round() as isize;
        if len == 0 || back == 0 {
            return Ok(());
        }
        let src = w.bytes.to_vec();
        let p = plan(n);
        let window = hann(n);
        let phases = self.phases;
        let apply = |ch: usize, k: usize, x: &mut [Complex]| {
            // The frame `back` samples earlier, transformed the same way.
            let start = (k * hop) as isize - (n - hop) as isize - back;
            let xs: Vec<f64> = (0..n)
                .map(|i| {
                    let at = mirror(start + i as isize, len) * frame + ch * width;
                    enc.read(&src[at..at + width]) * window[i]
                })
                .collect();
            let mut other = vec![Complex::ZERO; bins];
            let mut work = vec![Complex::ZERO; n / 2];
            p.forward(&xs, &mut other, &mut work);
            other[1] = other[1].sub(other[0].scale(-0.5));
            let leak = x[0].scale(-0.5);
            x[1] = x[1].sub(leak);
            for (b, o) in x.iter_mut().zip(&other).skip(1) {
                // Strength from one, direction (phase) from the other; a
                // bin with no direction to give gives none.
                let (strength, from) = if phases { (b.abs(), *o) } else { (o.abs(), *b) };
                let size = from.abs();
                *b = if size > 0.0 {
                    from.scale(strength / size)
                } else {
                    Complex::ZERO
                };
            }
            x[1] = x[1].add(leak);
        };
        w.spectral(n, hop, &apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// Rows that repeat exactly: the rows above are the same, so taking
    /// their phases changes (next to) nothing.
    #[test]
    fn repeating_rows_stay() {
        let row: Vec<u8> = noise(3 * 300, 6);
        let orig: Vec<u8> = (0..60).flat_map(|_| row.clone()).collect();
        let mut b = orig.clone();
        run(
            make(&INFO, "up=2rows,frame=256").as_ref(),
            &mut b,
            300,
            Encoding::U8,
        );
        // Away from the top, where the rows above are mirrored in.
        let off = b[3 * 300 * 10..]
            .iter()
            .zip(&orig[3 * 300 * 10..])
            .filter(|(x, y)| (**x as i32 - **y as i32).abs() > 2)
            .count();
        assert!(off < b.len() / 100, "{off}");
    }

    /// A bright bar in row 10 of a quiet picture: taking the magnitudes
    /// from 5 rows up, its energy turns up in row 15, not in row 25.
    #[test]
    fn the_rows_above_come_down() {
        let (width, rows) = (200usize, 40usize);
        let mut orig: Vec<u8> = noise(3 * width * rows, 2)
            .iter()
            .map(|&v| 100 + v / 16)
            .collect();
        let bar = 3 * (width * 10 + 80);
        orig[bar..bar + 3 * 40].fill(250);
        let mut b = orig.clone();
        run(
            make(&INFO, "up=5rows,take=magnitudes,frame=256").as_ref(),
            &mut b,
            width,
            Encoding::U8,
        );
        // How far a row strays from the quiet level.
        let energy = |r: usize| {
            b[3 * width * r..3 * width * (r + 1)]
                .iter()
                .map(|&v| (v as i32 - 107).unsigned_abs())
                .sum::<u32>()
        };
        assert!(
            energy(15) > energy(25) * 2,
            "row 15 {} row 25 {}",
            energy(15),
            energy(25)
        );
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "up=1rows,frame=256",
            "up=512rows,take=magnitudes,frame=4096",
            "up=7px",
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
