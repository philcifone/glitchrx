//! `compressor` and `limiter` (0.10.0), after Audacity's Compressor and
//! Limiter: dynamics processors that turn loud passages down.
//!
//! In a picture, "loud" is far from mid-grey: deep shadows and bright
//! highlights (in the step's encoding, a sample's distance from zero). Both
//! effects follow the loudness with an *envelope*: a level that rises
//! towards each loud sample over the `attack` and falls back over the
//! `release`. Where the envelope is above the threshold the gain comes
//! down; `makeup` then raises everything again.
//!
//! What makes this more than levels or curves is the envelope's memory: the
//! gain at a pixel depends on what came before it along the row. After a
//! bright or dark area the gain stays down for the length of the release,
//! so the flat areas that follow lose their contrast in a trail to the
//! right; going into one, the first `attack` of it passes before the gain
//! catches up, a bright fringe at its leading edge.
//!
//! The limiter is the same machine with an endless ratio (nothing passes
//! above the limit), an instant attack, and a `hold` before the release.
//!
//! Both can look ahead, as Audacity's do: the envelope hears each sample
//! `lookahead` before it is let through, so the gain is already coming
//! down when a loud area arrives. In the picture, the flattening starts
//! before a bright or dark area as well as trailing after it. In audio a
//! lookahead delays the sound; here that delay is made up for
//! ([`Filter::latency`]), so nothing moves.
//!
//! The gain for a level is a log-domain curve with a soft knee (Giannoulis,
//! Massberg and Reiss, 2012). Working it out per sample would cost a `ln`
//! and an `exp` each, so it is worked out once per step for 65,537 evenly
//! spaced levels from 0 to full scale and read with linear interpolation:
//! the samples never exceed full scale, so the table covers them all.

use super::{Effect, EffectInfo, Filter, Group, PlacementDefaults, Window};
use crate::dsp::{exp, ln};
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec, Params};
use crate::rng::Rng;

pub static COMPRESSOR: EffectInfo = EffectInfo {
    id: "compressor",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "Compressor",
    summary: "Turn the shadows and highlights down where they run long, leaving smeared contrast along the rows.",
    details: "A sample's loudness is its distance from mid-grey, followed by an envelope that \
              rises over `attack` and falls over `release`. Above `threshold` (dB) the level is \
              reduced by `ratio` (4 turns every 4 dB over into 1), eased in over `knee` dB; \
              `makeup` (dB) then raises the whole result. A long release trails flattened \
              contrast to the right of bright and dark areas; a long attack lets the leading \
              edge of each one through before the gain comes down, a fringe. With makeup, the \
              quiet midtones rise and their texture with them, a gritty local-contrast look. \
              A `lookahead` brings the gain down that much before each loud area, so the \
              flattening reaches ahead of it too.",
    params: &[
        ParamSpec {
            name: "threshold",
            kind: Kind::Float {
                min: -60.0,
                max: 0.0,
            },
            default: "-18",
            help: "level above which the gain comes down, in dB (0 is full scale)",
        },
        ParamSpec {
            name: "ratio",
            kind: Kind::Float {
                min: 1.0,
                max: 50.0,
            },
            default: "6",
            help: "how hard: every RATIO dB over the threshold comes out as 1",
        },
        ParamSpec {
            name: "knee",
            kind: Kind::Float {
                min: 0.0,
                max: 24.0,
            },
            default: "6",
            help: "width in dB over which the compression eases in around the threshold",
        },
        ParamSpec {
            name: "attack",
            kind: Kind::Size,
            default: "2px",
            help: "how quickly the gain comes down at a loud area (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "release",
            kind: Kind::Size,
            default: "60px",
            help: "how slowly the gain recovers after it: the length of the trail (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "lookahead",
            kind: Kind::Size,
            default: "1px",
            help: "how far ahead the gain looks: it comes down this early before a loud area (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "makeup",
            kind: Kind::Float {
                min: 0.0,
                max: 36.0,
            },
            default: "12",
            help: "gain added after compressing, in dB",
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
    example: "glitchrx --compressor threshold=-24,ratio=10,release=2rows photo.jpg",
    build: build_compressor,
};

pub static LIMITER: EffectInfo = EffectInfo {
    id: "limiter",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "Limiter",
    summary: "Hold the shadows and highlights under a limit, and lift everything below it.",
    details: "A compressor with no way past the limit: the gain drops at once to keep every \
              sample within `limit` (dB) of mid-grey, eased in over `knee` dB around it, stays down for \
              `hold`, then recovers over `release`. With `makeup=on` the result is raised by the \
              limit, so the limited extremes reach full scale again and everything quieter gains \
              contrast. Where the hold and release run on past a bright or dark area, the \
              midtones after it stay flat, a trail to the right. A `lookahead` starts the \
              limiting that much early, flattening a band before each area as well.",
    params: &[
        ParamSpec {
            name: "limit",
            kind: Kind::Float {
                min: -30.0,
                max: 0.0,
            },
            default: "-9",
            help: "the most any sample may reach, in dB (0 is full scale)",
        },
        ParamSpec {
            name: "knee",
            kind: Kind::Float {
                min: 0.0,
                max: 12.0,
            },
            default: "2",
            help: "width in dB over which the limiting eases in around the limit",
        },
        ParamSpec {
            name: "hold",
            kind: Kind::Size,
            default: "1px",
            help: "how long the gain stays down after a peak before it recovers (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "release",
            kind: Kind::Size,
            default: "20px",
            help: "how slowly the gain recovers: the length of the trail (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "lookahead",
            kind: Kind::Size,
            default: "1px",
            help: "how far ahead the gain looks: it comes down this early before a loud area (rows, px, % or bytes)",
        },
        ParamSpec {
            name: "makeup",
            kind: Kind::Choice(&["on", "off"]),
            default: "on",
            help: "raise the result by the limit, so the loudest samples reach full scale",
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
    example: "glitchrx --limiter limit=-15,hold=10px,release=1row photo.jpg",
    build: build_limiter,
};

/// Entries in the gain table, less one: levels `0, 1/N, ..., 1`.
const TABLE: usize = 1 << 16;

fn build_compressor(p: &Params) -> Result<Box<dyn Effect>> {
    let curve = Curve {
        threshold: p.float("threshold"),
        slope: 1.0 / p.float("ratio"),
        knee: p.float("knee"),
        makeup: p.float("makeup"),
    };
    Ok(Box::new(Dynamics {
        table: curve.table(),
        attack: Some(p.size("attack")),
        hold: None,
        release: p.size("release"),
        lookahead: p.size("lookahead"),
    }))
}

fn build_limiter(p: &Params) -> Result<Box<dyn Effect>> {
    let limit = p.float("limit");
    let knee = p.float("knee");
    // With an endless ratio the output only ever rises towards the
    // threshold, through the knee too, so the threshold is the limit.
    let curve = Curve {
        threshold: limit,
        slope: 0.0,
        knee,
        makeup: if p.choice("makeup") == "on" {
            -limit
        } else {
            0.0
        },
    };
    Ok(Box::new(Dynamics {
        table: curve.table(),
        attack: None,
        hold: Some(p.size("hold")),
        release: p.size("release"),
        lookahead: p.size("lookahead"),
    }))
}

/// The static gain curve: output level for an input level, in dB.
struct Curve {
    threshold: f64,
    /// 1 / ratio: 0 for the limiter (an endless ratio), 1 for no change.
    slope: f64,
    knee: f64,
    makeup: f64,
}

impl Curve {
    /// The gain in dB for a level of `db`: below the knee only the makeup;
    /// above it the excess shrinks to `slope` of itself; inside the knee a
    /// parabola joins the two smoothly.
    fn gain_db(&self, db: f64) -> f64 {
        let over = db - self.threshold;
        let reduce = if 2.0 * over <= -self.knee {
            0.0
        } else if 2.0 * over < self.knee {
            let k = over + self.knee / 2.0;
            (self.slope - 1.0) * k * k / (2.0 * self.knee)
        } else {
            (self.slope - 1.0) * over
        };
        reduce + self.makeup
    }

    /// Linear gains for levels `k / TABLE`, `k` from 0 to `TABLE`.
    fn table(&self) -> Vec<f64> {
        // dB = 20 log10(level) = ln(level) * 20 / ln 10, and back.
        let to_db = 20.0 / std::f64::consts::LN_10;
        (0..=TABLE)
            .map(|k| {
                let db = if k == 0 {
                    f64::NEG_INFINITY
                } else {
                    ln(k as f64 / TABLE as f64) * to_db
                };
                exp(self.gain_db(db) / to_db)
            })
            .collect()
    }
}

struct Dynamics {
    table: Vec<f64>,
    /// None for the limiter: the envelope jumps to each peak at once.
    attack: Option<Bound>,
    /// Only the limiter's.
    hold: Option<Bound>,
    release: Bound,
    lookahead: Bound,
}

/// The longest lookahead, in samples per channel: 4 Mi, 32 MB of delay
/// line. A 24 MP photo's row is about 18,000 samples in mono.
const MAX_AHEAD: usize = 1 << 22;

/// A size as samples per channel in this window (fractional, at least 0).
fn samples(w: &Window<'_>, size: Bound) -> f64 {
    w.units.to_raster(w.units.full_bytes(size)) as f64 / w.frame() as f64
}

/// A one-pole smoothing coefficient for a time constant of `n` samples:
/// each step closes `1 - c` of the gap to the target. Under a sample, the
/// target is reached at once.
fn coefficient(n: f64) -> f64 {
    if n < 1.0 { 0.0 } else { exp(-1.0 / n) }
}

impl Effect for Dynamics {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        // Times scale with a preview, so the trails cover the same share of
        // the picture as in the export.
        let attack = self.attack.map_or(0.0, |a| coefficient(samples(w, a)));
        let release = coefficient(samples(w, self.release));
        // Never longer than the window (the delay line is flushed at its
        // end), nor than the cap.
        let ahead = (samples(w, self.lookahead).round() as usize)
            .min(w.frames())
            .min(MAX_AHEAD);
        let hold = self.hold.map_or(0, |h| samples(w, h).round() as usize);
        let table = &self.table;
        w.filter(|_| Follower {
            table,
            attack,
            release,
            hold,
            env: 0.0,
            held: 0,
            ahead,
            delay: std::collections::VecDeque::with_capacity(ahead + 1),
            peaks: std::collections::VecDeque::new(),
            n: 0,
        })
    }
}

/// The envelope follower and gain for one channel.
struct Follower<'a> {
    table: &'a [f64],
    attack: f64,
    release: f64,
    hold: usize,
    /// The followed level, 0 to 1.
    env: f64,
    /// Samples left before the release starts.
    held: usize,
    /// The lookahead, in samples: how long a sample waits in `delay`
    /// while the envelope already follows it.
    ahead: usize,
    delay: std::collections::VecDeque<f64>,
    /// The loudest level among the samples in the delay line, kept as a
    /// monotonic queue (sample number, level), each level lower than the
    /// one before: the front is the loudest. Pushing pops the quieter ones
    /// off the back, so it costs one push and pop per sample on average.
    peaks: std::collections::VecDeque<(usize, f64)>,
    /// Samples seen so far.
    n: usize,
}

impl Follower<'_> {
    /// The table read at `level` (0 to 1), between its two nearest entries.
    fn gain(&self, level: f64) -> f64 {
        let at = level.clamp(0.0, 1.0) * TABLE as f64;
        let i = (at as usize).min(TABLE - 1);
        let frac = at - i as f64;
        self.table[i] + (self.table[i + 1] - self.table[i]) * frac
    }
}

impl Follower<'_> {
    /// Take in one more sample's level. With a lookahead the envelope
    /// follows the loudest of the samples still waiting to be let through,
    /// so it stays up until each loud one has passed: following only the
    /// newest, it could recover (a quieter peak under a louder one never
    /// restarts the hold) while a peak was still in the line, and a limiter
    /// would let that peak through.
    fn take(&mut self, level: f64) {
        if self.ahead == 0 {
            return self.follow(level);
        }
        while self.peaks.back().is_some_and(|&(_, l)| l <= level) {
            self.peaks.pop_back();
        }
        self.peaks.push_back((self.n, level));
        // The line holds samples n - ahead to n.
        while self
            .peaks
            .front()
            .is_some_and(|&(i, _)| i + self.ahead < self.n)
        {
            self.peaks.pop_front();
        }
        self.n += 1;
        let loudest = self.peaks.front().map_or(level, |&(_, l)| l);
        self.follow(loudest);
    }

    /// Move the envelope one sample towards `level`.
    fn follow(&mut self, level: f64) {
        if level >= self.env {
            // Rising: towards the new level over the attack, and the hold
            // starts again from here.
            self.env = self.attack * self.env + (1.0 - self.attack) * level;
            self.held = self.hold;
        } else if self.held > 0 {
            self.held -= 1;
        } else {
            self.env = self.release * self.env + (1.0 - self.release) * level;
        }
    }
}

impl Filter for Follower<'_> {
    fn process(&mut self, x: &mut [f64]) {
        for v in x {
            self.take(v.abs());
            // The sample let through now is the one `ahead` samples back
            // (before the first `ahead`, nothing: Window::filter drops
            // those outputs).
            let out = if self.ahead == 0 {
                *v
            } else {
                self.delay.push_back(*v);
                if self.delay.len() > self.ahead {
                    self.delay.pop_front().unwrap_or(0.0)
                } else {
                    0.0
                }
            };
            *v = out * self.gain(self.env);
        }
    }

    fn latency(&self) -> usize {
        self.ahead
    }

    /// The samples still in the delay line, as the envelope falls back
    /// over silence past the end.
    fn flush(&mut self, out: &mut [f64]) {
        for o in out {
            self.take(0.0);
            *o = self.delay.pop_front().unwrap_or(0.0) * self.gain(self.env);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// Mean distance from mid-grey of u8 samples.
    fn swing(b: &[u8]) -> f64 {
        b.iter().map(|&v| (v as f64 - 128.0).abs()).sum::<f64>() / b.len() as f64
    }

    #[test]
    fn the_curve_has_a_soft_knee() {
        let c = Curve {
            threshold: -20.0,
            slope: 0.25,
            knee: 10.0,
            makeup: 0.0,
        };
        // Below the knee: untouched. Above it: 4 dB over becomes 1.
        assert_eq!(c.gain_db(-30.0), 0.0);
        assert!((c.gain_db(-8.0) - -9.0).abs() < 1e-12);
        // Inside it, between the two, and continuous at both ends.
        let mid = c.gain_db(-20.0);
        assert!(mid < 0.0 && mid > -0.25 * 20.0);
        assert!(c.gain_db(-25.0).abs() < 1e-12);
        assert!((c.gain_db(-15.0) - -3.75).abs() < 1e-12);
    }

    #[test]
    fn ratio_one_and_no_makeup_change_nothing() {
        let e = make(&COMPRESSOR, "ratio=1,makeup=0");
        let orig = noise(30_000, 3);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn compressing_narrows_the_swing() {
        let e = make(&COMPRESSOR, "threshold=-20,ratio=10,makeup=0");
        let orig = noise(30_000, 5);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert!(
            swing(&b) < swing(&orig) * 0.5,
            "{} vs {}",
            swing(&b),
            swing(&orig)
        );
    }

    #[test]
    fn the_release_trails_after_a_loud_area() {
        // A loud stretch, then a quiet one: with a long release the quiet
        // samples just after it are turned down more than those far after.
        let mut levels = vec![0.9; 300];
        levels.extend(vec![0.2; 3000]);
        let e = make(
            &COMPRESSOR,
            "threshold=-30,ratio=20,makeup=0,attack=1,release=100px",
        );
        let mut b = u8_of(&levels);
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        let (near, far) = (b[310] as i32 - 128, b[3200] as i32 - 128);
        assert!(near < far, "near {near}, far {far}");
    }

    #[test]
    fn the_limiter_never_passes_the_limit() {
        // -6 dB is half scale: no sample leaves 128 +/- 64 (one step of
        // rounding allowed).
        let e = make(&LIMITER, "limit=-6.0206,knee=0,makeup=off");
        let mut b = noise(30_000, 7);
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert!(
            b.iter().all(|&v| (63..=193).contains(&v)),
            "{:?}",
            (b.iter().min(), b.iter().max())
        );
        // With makeup the loudest reach full scale again.
        let e = make(&LIMITER, "limit=-6.0206,knee=0,makeup=on");
        let mut b = noise(30_000, 7);
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert!(b.iter().any(|&v| v <= 2) && b.iter().any(|&v| v >= 253));
        // A long lookahead keeps the limit too.
        let e = make(&LIMITER, "limit=-6.0206,knee=0,makeup=off,lookahead=40");
        let mut b = noise(30_000, 7);
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        assert!(b.iter().all(|&v| (63..=193).contains(&v)));
    }

    #[test]
    fn lookahead_brings_the_gain_down_before_a_loud_area() {
        // Mid-grey texture, then a loud block from sample 600: with a
        // lookahead of 200 the texture just before the block is flattened,
        // without it untouched; nothing is moved (the block starts where
        // it did).
        let mut src: Vec<u8> = (0..1200)
            .map(|i| if i % 2 == 0 { 120 } else { 136 })
            .collect();
        for v in &mut src[600..800] {
            *v = 250;
        }
        let limit = |ahead: &str| {
            let e = make(
                &LIMITER,
                &format!("limit=-12,hold=1,release=1,lookahead={ahead},makeup=off"),
            );
            let mut b = src.clone();
            run(e.as_ref(), &mut b, 100, Encoding::U8);
            b
        };
        let without = limit("1");
        let with = limit("200");
        assert!(swing(&with[450..590]) < swing(&without[450..590]) * 0.7);
        assert_eq!(&with[100..300], &without[100..300]);
        // Nothing moved: the block starts where it did, and the end of
        // the picture came through the delay line.
        assert!(with[600] >= 150 && with[599] < 140, "{:?}", &with[596..604]);
        assert!(
            with[600..800].iter().all(|&v| v <= 161),
            "held under the limit"
        );
        assert!(with[1199] != 0 && with[1198] != 0);
    }

    #[test]
    fn hold_keeps_the_gain_down() {
        // One loud sample, then quiet: with a hold the quiet samples stay
        // turned down for longer.
        let mut levels = vec![0.99];
        levels.extend(vec![0.3; 999]);
        let quiet = |hold: &str| {
            let e = make(
                &LIMITER,
                &format!("limit=-20,knee=0,makeup=off,release=10,hold={hold}"),
            );
            let mut b = u8_of(&levels);
            run(e.as_ref(), &mut b, 10, Encoding::U8);
            b[40]
        };
        assert!(quiet("100") < quiet("1"));
    }
}
