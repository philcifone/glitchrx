//! `pluck`: Plucked String (0.5.1, an original; the Karplus-Strong
//! algorithm, 1983, the first synthesized plucked string).
//!
//! A string is a delay line `size` long fed back into itself through a
//! gentle average of neighboring samples: each trip round, what rings
//! loses a little of its finest detail, so a pluck starts bright and
//! mellows as it dies away. Here the picture plucks the string as it
//! passes: every edge sets it ringing, and the ring repeats every `size`,
//! fainter and softer each time, streaking after the edge in the
//! string's own "note".
//!
//! As a filter: y[t] = (1 - ring) x[t] + ring (a y[t - L] + (1 - a)
//! y[t - L - g]), where L is `size` in samples and g one pixel's worth of
//! samples with `step=pixel` (so a pixel's colors each ring with
//! themselves), one sample with `step=sample`. The `1 - ring` keeps flat
//! areas at their level (the gain for an unchanging signal is 1). `tone`
//! sets `a`: 0 is bright (no averaging, the ring stays sharp), 1 is dark
//! (half and half, the classic string). `mix` blends the string into the
//! picture.
//!
//! With `size` of exactly one row (`1rows`) the string is tuned to the
//! picture: a mark rings straight down the rows below it, a resonance no
//! sound has (the roadmap's "row resonance").

use super::{Effect, EffectInfo, Filter, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

pub static INFO: EffectInfo = EffectInfo {
    id: "pluck",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "none (an original, the Karplus-Strong string)",
    summary: "Each edge plucks a string that rings after it in fading, softening repeats.",
    details: "A Karplus-Strong string, `size` long, plucked by the picture as it passes: every \
              edge rings on in repeats `size` apart, each fainter (`ring`) and softer (`tone`) \
              than the last. `ring` near 1 rings long and turns the picture into the string's \
              streaks; lower is a short echo. `tone` 0 keeps the repeats sharp, 1 mellows them \
              fast. With `size=1rows` the string is tuned to the picture's rows and marks ring \
              straight down. `mix` blends the string into the picture. With `step=pixel` (the \
              default) each color rings with itself, so colors hold; `step=sample` lets the \
              ring drift across R, G and B.",
    params: &[
        ParamSpec {
            name: "size",
            kind: Kind::Size,
            default: "10px",
            help: "the string's length: how far apart the repeats are (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "ring",
            kind: Kind::Float {
                min: 0.0,
                max: 0.99,
            },
            default: "0.85",
            help: "how much survives each trip round the string; higher rings longer",
        },
        ParamSpec {
            name: "tone",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0.5",
            help: "how fast the ring mellows: 0 stays sharp, 1 softens fastest",
        },
        ParamSpec {
            name: "mix",
            kind: Kind::Float {
                min: 0.0,
                max: 100.0,
            },
            default: "100",
            help: "percent of the string, against the picture",
        },
        ParamSpec {
            name: "step",
            kind: Kind::Choice(&["pixel", "sample"]),
            default: "pixel",
            help: "each color rings with itself (colors hold) or the ring drifts across them",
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
    notes: &[],
    example: "glitchrx --pluck size=1rows,ring=0.95,tone=0.2 photo.jpg",
    build: |p| {
        Ok(Box::new(Pluck {
            size: p.size("size"),
            ring: p.float("ring"),
            tone: p.float("tone"),
            mix: p.float("mix") / 100.0,
            pixels: p.choice("step") == "pixel",
        }))
    },
};

struct Pluck {
    size: Bound,
    ring: f64,
    tone: f64,
    mix: f64,
    pixels: bool,
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// One channel's string: the last `L + g + 1` outputs in a ring buffer.
struct String_ {
    buf: Vec<f64>,
    /// Whether the string has been filled with the first sample yet.
    primed: bool,
    at: usize,
    /// The delay `L` and the neighbor `g`, in samples.
    delay: usize,
    near: usize,
    ring: f64,
    /// The share of `y[t - L]` in the average; the rest is `y[t - L - g]`.
    a: f64,
    mix: f64,
}

impl Filter for String_ {
    fn process(&mut self, x: &mut [f64]) {
        let cap = self.buf.len();
        for v in x {
            // The string starts already ringing at the window's first
            // level, so the window's start does not fade in from grey.
            if !self.primed {
                self.buf.fill(*v);
                self.primed = true;
            }
            let back = self.buf[(self.at + cap - self.delay) % cap];
            let further = self.buf[(self.at + cap - self.delay - self.near) % cap];
            let y = (1.0 - self.ring) * *v + self.ring * (self.a * back + (1.0 - self.a) * further);
            self.buf[self.at] = y;
            self.at = (self.at + 1) % cap;
            *v += (y - *v) * self.mix;
        }
    }
}

impl Effect for Pluck {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.mix == 0.0 || self.ring == 0.0 {
            return Ok(());
        }
        // Samples per channel to a pixel's worth: a group of whole pixels
        // and whole frames (their least common multiple), in frames.
        let frame = w.frame();
        let near = if self.pixels {
            frame / gcd(frame, 3) * 3 / frame
        } else {
            1
        };
        let bytes = w.units.to_raster(w.units.full_bytes(self.size));
        // The string, whole groups, at least two.
        let delay = ((bytes / frame + near / 2) / near).max(2) * near;
        let (ring, a, mix) = (self.ring, 1.0 - 0.5 * self.tone, self.mix);
        w.filter(|_| String_ {
            buf: vec![0.0; delay + near + 1],
            primed: false,
            at: 0,
            delay,
            near,
            ring,
            a,
            mix,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn no_mix_changes_nothing() {
        let orig = noise(20_000, 4);
        let mut b = orig.clone();
        run(make(&INFO, "mix=0").as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// One bright pixel on grey rings on every `size` after it, fading.
    #[test]
    fn a_mark_rings_on_in_fading_repeats() {
        let mut px = vec![128u8; 2000];
        px[1000] = 255;
        let orig: Vec<u8> = px.iter().flat_map(|&v| [v, v, v]).collect();
        let mut b = orig.clone();
        run(
            make(&INFO, "size=50px,ring=0.9,tone=0").as_ref(),
            &mut b,
            2000,
            Encoding::U8,
        );
        let at = |p: usize| b[3 * p] as i32 - 128;
        assert!(
            at(1050) > at(1100) && at(1100) > at(1150) && at(1150) > 0,
            "{} {} {}",
            at(1050),
            at(1100),
            at(1150)
        );
        assert!(at(1025).abs() <= 1, "between repeats {}", at(1025));
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "size=1rows,ring=0.99,tone=0",
            "size=1,step=sample",
            "mix=30,tone=1",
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
