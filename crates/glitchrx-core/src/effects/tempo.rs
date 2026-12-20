//! `tempo`: Audacity's Change Tempo (0.5.0), the pitch kept.
//!
//! In a picture, pitch is the size of detail and tempo is how fast the
//! window runs through the picture. Faster reads more of the stream into
//! the same length with detail kept its size, so stretches drop out between
//! pieces; slower repeats pieces. The window keeps its length: faster wraps
//! around to the window's start for the extra (as `speed` does), slower
//! spreads only the start of the window across it.
//!
//! It is the first half of Change Pitch alone: WSOLA (see `pitch`), pieces
//! read `1 + percent / 100` times further apart than they are laid down,
//! with no resampling after. So unlike `speed`, which squeezes detail and
//! shears it, this keeps the picture's grain and cuts or repeats it.

use super::pitch::{Course, stretch};
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec};
use crate::rng::Rng;

pub static INFO: EffectInfo = EffectInfo {
    id: "tempo",
    group: Group::Filter,
    version: 1,
    upgrades: &[],
    audacity: "Change Tempo",
    summary: "Run through the window faster or slower, keeping detail its size: pieces skip or repeat.",
    details: "`percent` faster (positive) or slower (negative): 100 reads twice as much of the \
              stream into the window, wrapping to its start for the rest; -50 spreads its first \
              half across it. Unlike `speed`, detail keeps its size: the window is cut into \
              overlapping pieces `size` long, each laid where it best continues the last \
              (Audacity's default, SoundTouch's WSOLA), so stretches drop out (faster) or repeat \
              (slower) at the seams. With `step=pixel` (the default) whole pixels move \
              together, so colors hold; `step=sample` lets the samples drift across R, G and B.",
    params: &[
        ParamSpec {
            name: "percent",
            kind: Kind::Float {
                min: -90.0,
                max: 400.0,
            },
            default: "50",
            help: "faster (skips pieces, wraps) or slower (repeats pieces), in percent",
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
    example: "glitchrx --tempo percent=-50,size=120px photo.jpg",
    build: |p| {
        Ok(Box::new(Tempo {
            rate: 1.0 + p.float("percent") / 100.0,
            size: p.size("size"),
            pixels: p.choice("step") == "pixel",
        }))
    },
};

struct Tempo {
    /// Input per output sample: 1 + percent / 100.
    rate: f64,
    size: Bound,
    pixels: bool,
}

impl Effect for Tempo {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.rate == 1.0 {
            return Ok(());
        }
        let r = self.rate;
        // Pieces read every half piece * rate, laid every half piece, and
        // the stretch read straight back: the pitch (detail size) is kept.
        stretch(w, self.pixels, self.size, true, |hs, _| {
            let ha = hs as f64 * r;
            Course {
                read: Box::new(|t| t as f64),
                nominal: Box::new(move |m| (m as f64 * ha).round() as isize),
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
        let e = make(&INFO, "percent=0");
        let orig = noise(9000, 5);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 300, Encoding::U8);
        assert_eq!(b, orig);
    }

    /// Slower spreads only the window's start: a stream that is dark in
    /// its first half and light in its second comes out mostly dark.
    #[test]
    fn slower_spreads_the_start() {
        let mut b: Vec<u8> = (0..3 * 4000)
            .map(|i| if i < 3 * 2000 { 20 } else { 230 })
            .collect();
        run(
            make(&INFO, "percent=-50,size=40px").as_ref(),
            &mut b,
            400,
            Encoding::U8,
        );
        let dark = b.iter().filter(|&&v| v < 128).count();
        assert!(dark > b.len() * 9 / 10, "{dark} of {}", b.len());
    }

    /// Detail keeps its size: a repeating pattern of 16 pixels comes out
    /// with the same period, faster or slower (where `speed` would change it).
    #[test]
    fn keeps_detail_its_size() {
        let period = 16;
        let orig: Vec<u8> = (0..3 * 6000)
            .map(|i| {
                if (i / 3) % period < period / 2 {
                    40
                } else {
                    210
                }
            })
            .collect();
        for list in ["percent=60,size=64px", "percent=-40,size=64px"] {
            let mut b = orig.clone();
            run(make(&INFO, list).as_ref(), &mut b, 600, Encoding::U8);
            // Compare each pixel with the one a period on: mostly alike.
            let px: Vec<u8> = b.iter().step_by(3).copied().collect();
            let same = px
                .windows(period + 1)
                .filter(|w| (w[0] as i32 - w[period] as i32).abs() < 40)
                .count();
            assert!(same > px.len() * 8 / 10, "{list}: {same} of {}", px.len());
        }
    }

    #[test]
    fn every_setting_runs_and_is_repeatable() {
        for list in [
            "percent=400",
            "percent=-90",
            "step=sample,percent=25",
            "size=8",
        ] {
            let a = {
                let mut b = noise(20_000, 3);
                run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
                b
            };
            let mut b = noise(20_000, 3);
            run(make(&INFO, list).as_ref(), &mut b, 7, Encoding::S16Le);
            assert_eq!(a, b, "{list}");
        }
    }
}
