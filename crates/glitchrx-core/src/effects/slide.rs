//! `slide`: Audacity's Sliding Stretch (0.5.0): tempo and pitch that
//! change along the window, from their `_from` values at its start to
//! their `_to` values at its end.
//!
//! Change Tempo and Change Pitch together, on the shared WSOLA (see
//! `pitch`): the pieces are read at a rate set by the tempo, laid down
//! into a stretch, and the stretch is read back at a rate set by the
//! pitch. Both rates glide, so where along the window a sample sits
//! decides how far it reads.
//!
//! The rates are linear between a few hundred knots along the window
//! (each knot at its exact tempo and pitch), so where they lead is a sum
//! of trapezoids at the knots and, between them, a quadratic: plain
//! arithmetic in a fixed order, the same on every machine. Piece `m`'s
//! place in the input needs the reverse, the output sample whose stretch
//! position is `m * half`; that is a search over the knots, then the
//! quadratic solved.

use super::pitch::{Course, stretch};
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::dsp::pow;
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

pub static INFO: EffectInfo = EffectInfo {
    id: "slide",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Sliding Stretch",
    summary: "Tempo and pitch that glide along the window: detail squeezes or widens as it goes.",
    details: "Change Tempo and Change Pitch at once, each gliding from its `_from` value at the \
              window's start to its `_to` value at its end. `tempo_*` in percent, faster \
              (positive) or slower; `pitch_*` in semitones, up (detail squeezes and repeats) or \
              down (widens). The default glides the pitch up an octave, so detail grows finer \
              along the window. Pieces `size` long are laid where each best continues the last \
              (WSOLA, as Change Pitch); faster tempos wrap to the window's start for the extra. \
              With `step=pixel` (the default) whole pixels move together, so colors hold.",
    params: &[
        ParamSpec {
            name: "tempo_from",
            kind: TEMPO,
            default: "0",
            help: "tempo change at the window's start, in percent",
        },
        ParamSpec {
            name: "tempo_to",
            kind: TEMPO,
            default: "0",
            help: "tempo change at the window's end, in percent",
        },
        ParamSpec {
            name: "pitch_from",
            kind: PITCH,
            default: "0",
            help: "pitch shift at the window's start, in semitones",
        },
        ParamSpec {
            name: "pitch_to",
            kind: PITCH,
            default: "12",
            help: "pitch shift at the window's end, in semitones",
        },
        ParamSpec {
            name: "size",
            kind: Kind::Size,
            default: "64px",
            help: "the length of each piece (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "step",
            kind: Kind::Choice(&["pixel", "sample"]),
            default: "pixel",
            help: "move whole pixels (colors hold) or single samples (colors drift)",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "10%",
    },
    random_within: false,
    exact_preview: false,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --slide tempo_from=-50,tempo_to=100,pitch_to=-12 photo.jpg",
    build: |p| {
        Ok(Box::new(Slide {
            tempo: (p.float("tempo_from"), p.float("tempo_to")),
            pitch: (p.float("pitch_from"), p.float("pitch_to")),
            size: p.size("size"),
            pixels: p.choice("step") == "pixel",
        }))
    },
};

const TEMPO: Kind = Kind::Float {
    min: -90.0,
    max: 400.0,
};
const PITCH: Kind = Kind::Float {
    min: -24.0,
    max: 24.0,
};

/// Knots along the window where the rates are worked out exactly.
const KNOTS: usize = 512;

struct Slide {
    /// Percent at the start and the end.
    tempo: (f64, f64),
    /// Semitones at the start and the end.
    pitch: (f64, f64),
    size: Bound,
    pixels: bool,
}

/// A rate that glides along `len` output samples, linear between knots:
/// where it has led by any point (`at`), and back (`when`).
struct Glide {
    /// Output samples between knots.
    seg: f64,
    /// The rate at each knot, and how far it has led by each.
    rate: Vec<f64>,
    sum: Vec<f64>,
}

impl Glide {
    fn new(len: usize, rate_at: impl Fn(f64) -> f64) -> Glide {
        let seg = len as f64 / KNOTS as f64;
        let rate: Vec<f64> = (0..=KNOTS)
            .map(|k| rate_at(k as f64 / KNOTS as f64))
            .collect();
        let mut sum = vec![0.0; KNOTS + 1];
        for k in 0..KNOTS {
            sum[k + 1] = sum[k] + (rate[k] + rate[k + 1]) * 0.5 * seg;
        }
        Glide { seg, rate, sum }
    }

    /// How far the rate has led by output sample `t` (any real `t`; before
    /// the start and past the end it carries on at the end's rate).
    fn at(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return t * self.rate[0];
        }
        let k = ((t / self.seg) as usize).min(KNOTS);
        if k == KNOTS {
            return self.sum[KNOTS] + (t - KNOTS as f64 * self.seg) * self.rate[KNOTS];
        }
        let d = t - k as f64 * self.seg;
        let slope = (self.rate[k + 1] - self.rate[k]) / self.seg;
        self.sum[k] + self.rate[k] * d + slope * d * d * 0.5
    }

    /// The output sample by which the rate has led to `u`: the reverse of
    /// [`Glide::at`].
    fn when(&self, u: f64) -> f64 {
        if u <= 0.0 {
            return u / self.rate[0];
        }
        if u >= self.sum[KNOTS] {
            return KNOTS as f64 * self.seg + (u - self.sum[KNOTS]) / self.rate[KNOTS];
        }
        // The last knot not past u (sums rise), then within its segment
        // solve r d + slope d^2 / 2 = e for d, in the form that stays
        // accurate when the slope is near 0.
        let k = self.sum.partition_point(|&s| s <= u) - 1;
        let e = u - self.sum[k];
        let r = self.rate[k];
        let slope = (self.rate[k + 1] - r) / self.seg;
        let d = 2.0 * e / (r + (r * r + 2.0 * slope * e).sqrt());
        k as f64 * self.seg + d
    }
}

impl Effect for Slide {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.tempo == (0.0, 0.0) && self.pitch == (0.0, 0.0) {
            return Ok(());
        }
        let (tempo, pitch) = (self.tempo, self.pitch);
        stretch(w, self.pixels, self.size, true, move |hs, len| {
            let lerp = |(a, b): (f64, f64), x: f64| a + (b - a) * x;
            // Per output sample: the stretch is read `pitch` samples on,
            // and the input is read `tempo` samples on, so the stretch
            // holds input at tempo / pitch per sample.
            let stretch = Glide::new(len, move |x| pow(2.0, lerp(pitch, x) / 12.0));
            let input = Glide::new(len, move |x| 1.0 + lerp(tempo, x) / 100.0);
            let stretch = std::sync::Arc::new(stretch);
            let s2 = stretch.clone();
            Course {
                read: Box::new(move |t| s2.at(t as f64)),
                // Piece m is laid at m * half in the stretch: the output
                // sample that reads there, then the input it stands for.
                nominal: Box::new(move |m| {
                    input.at(stretch.when((m * hs as isize) as f64)).round() as isize
                }),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn no_change_changes_nothing() {
        let e = make(&INFO, "pitch_to=0");
        let orig = noise(9000, 5);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 300, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// `at` and `when` undo each other, and a steady rate is a straight line.
    #[test]
    fn the_glide_runs_both_ways() {
        let g = Glide::new(10_000, |x| 0.5 + 3.0 * x);
        for t in [-40.0, 0.0, 1.0, 333.3, 5000.0, 9999.0, 10_000.0, 10_500.0] {
            let back = g.when(g.at(t));
            assert!((back - t).abs() < 1e-6, "{t} -> {back}");
        }
        // The average rate is 2: by the end it has led 20000.
        assert!((g.at(10_000.0) - 20_000.0).abs() < 1e-6);
        let flat = Glide::new(1000, |_| 1.5);
        assert!((flat.at(400.0) - 600.0).abs() < 1e-9);
    }

    /// With the tempo and pitch the same at both ends it is Change Pitch
    /// with the tempo of Change Tempo: steady settings match `pitch`.
    #[test]
    fn steady_settings_match_change_pitch() {
        let orig = noise(3 * 20_000, 8);
        let mut a = orig.clone();
        run(
            make(&INFO, "pitch_from=7,pitch_to=7,size=32px").as_ref(),
            &mut a,
            500,
            Encoding::U8,
        );
        let mut b = orig.clone();
        run(
            make(&super::super::pitch::INFO, "semitones=7,size=32px").as_ref(),
            &mut b,
            500,
            Encoding::U8,
        );
        let differ = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        assert!(differ < a.len() / 100, "{differ} of {}", a.len());
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "tempo_from=-90,tempo_to=400",
            "pitch_from=24,pitch_to=-24,step=sample",
            "tempo_from=100,pitch_to=0,size=8",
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
