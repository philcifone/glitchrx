//! `balance`: color balance for the shadows, midtones and highlights, as
//! in Photoshop's Color Balance.
//!
//! Each slider pushes one channel against its opposite (cyan against red,
//! magenta against green, yellow against blue), weighted by how far the
//! pixel's brightness lies in the slider's tones. The weights are the three
//! quadratic Bernstein polynomials of the brightness L, which sum to one
//! across the range: shadows (1 - L)^2, midtones 2L(1 - L), highlights
//! L^2 (midtones doubled here so all three peak at 1). Keeping luminosity
//! then shifts all three channels equally to restore the brightness, so
//! only the color changes.
//!
//! **Tabs** (version 3): each of the tones keeps its own three sliders
//! (`shadows_red`, `midtones_blue`, ...), so warm highlights and cool
//! shadows are one step. All three weigh the pixel's original brightness
//! and add up before the clamp; a step that tints one range only makes
//! exactly the picture a version 2 step targeting that range made.

use super::adjust::{luma, per_pixel};
use super::{Effect, EffectInfo, Group, IntoTabs, PlacementDefaults, Tabs, Upgrade, Window};
use crate::error::Result;
use crate::params::{Kind, ParamSpec, Params};
use crate::raster::Sample;
use crate::rng::Rng;

/// The tones, each a tab with its own red, green and blue.
pub static TABS: Tabs = Tabs {
    names: &["shadows", "midtones", "highlights"],
    master: None,
    params: &["red", "green", "blue"],
    multi: false,
};

/// One tone's three sliders, named `TONE_red` and so on.
macro_rules! tone {
    ($t:literal, $label:literal) => {
        [
            ParamSpec {
                name: concat!($t, "_red"),
                kind: Kind::Int {
                    min: -100,
                    max: 100,
                },
                default: "0",
                help: concat!($label, ": towards red; below 0 towards cyan"),
            },
            ParamSpec {
                name: concat!($t, "_green"),
                kind: Kind::Int {
                    min: -100,
                    max: 100,
                },
                default: "0",
                help: concat!($label, ": towards green; below 0 towards magenta"),
            },
            ParamSpec {
                name: concat!($t, "_blue"),
                kind: Kind::Int {
                    min: -100,
                    max: 100,
                },
                default: "0",
                help: concat!($label, ": towards blue; below 0 towards yellow"),
            },
        ]
    };
}

const SHADOWS: [ParamSpec; 3] = tone!("shadows", "Shadows");
const MIDTONES: [ParamSpec; 3] = tone!("midtones", "Midtones");
const HIGHLIGHTS: [ParamSpec; 3] = tone!("highlights", "Highlights");

pub static INFO: EffectInfo = EffectInfo {
    id: "balance",
    group: Group::Adjust,
    version: 3,
    upgrades: &[
        // Version 1 started with a visible change; adjustments now start
        // neutral (D-58).
        Upgrade {
            to: 2,
            fill: &[("red", "12"), ("blue", "-12")],
            into_tabs: None,
        },
        // Version 3: a tab per tone, each keeping its values.
        Upgrade {
            to: 3,
            fill: &[],
            into_tabs: Some(IntoTabs {
                by: "tones",
                default: "midtones",
            }),
        },
    ],
    audacity: "none (an adjustment)",
    summary: "Tint the shadows, midtones and highlights.",
    details: "Each range of tones has its own three sliders: push it towards red or cyan \
              (`shadows_red`), green or magenta, blue or yellow (-100 to 100; at 100 a \
              full-weight pixel moves by about 100 of 255). Warm highlights and cool \
              shadows are one jam. `luminosity=keep` restores each pixel's brightness so \
              only the color changes.",
    params: &[
        SHADOWS[0],
        SHADOWS[1],
        SHADOWS[2],
        MIDTONES[0],
        MIDTONES[1],
        MIDTONES[2],
        HIGHLIGHTS[0],
        HIGHLIGHTS[1],
        HIGHLIGHTS[2],
        ParamSpec {
            name: "luminosity",
            kind: Kind::Choice(&["keep", "change"]),
            default: "keep",
            help: "keep each pixel's brightness, so only the color changes",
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
    tabs: Some(&TABS),
    notes: &[],
    example: "glitchrx --balance shadows_blue=30,highlights_red=20,highlights_blue=-20 photo.jpg",
    build,
};

/// The most a full-weight pixel moves at 100, as a share of the range.
const REACH: f64 = 0.4;

#[derive(Clone, Copy)]
enum Tones {
    Shadows,
    Midtones,
    Highlights,
}

impl Tones {
    fn weight(self, l: f64) -> f64 {
        match self {
            Tones::Shadows => (1.0 - l) * (1.0 - l),
            Tones::Midtones => 4.0 * l * (1.0 - l),
            Tones::Highlights => l * l,
        }
    }
}

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    let all = [Tones::Shadows, Tones::Midtones, Tones::Highlights];
    // Only the tones that move anything, so an untouched tab costs nothing
    // and adds no rounding.
    let tones = TABS
        .names
        .iter()
        .zip(all)
        .filter_map(|(name, tones)| {
            let push = |c| p.int(&TABS.param(name, c)) as f64 / 100.0 * REACH;
            let push = [push("red"), push("green"), push("blue")];
            push.iter().any(|&v| v != 0.0).then_some((tones, push))
        })
        .collect();
    Ok(Box::new(Balance {
        tones,
        keep: p.choice("luminosity") == "keep",
    }))
}

struct Balance {
    /// The tones in use, with their pushes as R, G, B.
    tones: Vec<(Tones, [f64; 3])>,
    keep: bool,
}

impl Effect for Balance {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.tones.is_empty() {
            return Ok(());
        }
        per_pixel(w, |px| self.pixel(px))
    }

    fn sixteen(&self) -> bool {
        true
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        if self.tones.is_empty() {
            return Ok(());
        }
        per_pixel(w, |px| self.pixel(px))
    }
}

impl Balance {
    /// One pixel, at either depth: the same arithmetic on 0..1.
    fn pixel<S: Sample>(&self, px: &mut [S]) {
        let (r, g, b) = (px[0].unit(), px[1].unit(), px[2].unit());
        let l = luma(r, g, b);
        // Each tone's push, weighted by the original brightness, summed.
        let mut shift = [0.0; 3];
        for (i, (tones, push)) in self.tones.iter().enumerate() {
            let k = tones.weight(l);
            for c in 0..3 {
                // The first tone's term alone, as version 2 computed it.
                shift[c] = if i == 0 {
                    k * push[c]
                } else {
                    shift[c] + k * push[c]
                };
            }
        }
        let mut c = [
            (r + shift[0]).clamp(0.0, 1.0),
            (g + shift[1]).clamp(0.0, 1.0),
            (b + shift[2]).clamp(0.0, 1.0),
        ];
        if self.keep {
            let shift = l - luma(c[0], c[1], c[2]);
            c.iter_mut().for_each(|v| *v += shift);
        }
        for i in 0..3 {
            px[i] = S::of_unit(c[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn zero_changes_nothing() {
        let e = make(&INFO, "midtones_red=0,midtones_green=0,midtones_blue=0");
        let orig = noise(300, 4);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 10, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn tints_its_own_tones_most() {
        // Blue into the shadows: a dark grey turns blue, a light one barely.
        let e = make(&INFO, "shadows_red=0,shadows_blue=100,luminosity=change");
        let mut b = vec![30, 30, 30, 230, 230, 230];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert!(b[2] > 100, "{b:?}");
        assert!(b[5] - 230 < 3, "{b:?}");
        assert_eq!((b[0], b[1], b[3], b[4]), (30, 30, 230, 230));
    }

    #[test]
    fn keeping_luminosity_keeps_brightness() {
        let e = make(&INFO, "midtones_red=60,midtones_blue=-40");
        let mut b = vec![120, 110, 100];
        let before = luma(120.0, 110.0, 100.0);
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert!(b[0] > 120 && b[2] < 100, "{b:?}");
        let after = luma(b[0] as f64, b[1] as f64, b[2] as f64);
        assert!((after - before).abs() < 1.0, "{before} vs {after}");
    }

    #[test]
    fn each_tone_keeps_its_own_tint_in_one_step() {
        // Cool shadows and warm highlights together: the dark grey turns
        // blue, the light one red, and each as its own step would.
        let both = make(&INFO, "shadows_blue=60,highlights_red=60,luminosity=change");
        let mut b = vec![30, 30, 30, 230, 230, 230];
        run(both.as_ref(), &mut b, 2, Encoding::U8);
        assert!(b[2] > 60 && b[0] < 40, "{b:?}");
        assert!(b[3] > 240 && b[5] < 240, "{b:?}");
    }

    #[test]
    fn an_old_step_moves_into_its_tones_tab() {
        assert_eq!(
            upgraded(&INFO, "tones=shadows,red=10,blue=-5", 2),
            ["shadows_blue=-5", "shadows_red=10"]
        );
        // No tones given meant midtones; version 1's defaults come first.
        assert_eq!(
            upgraded(&INFO, "", 1),
            ["midtones_blue=-12", "midtones_red=12"]
        );
        assert_eq!(
            upgraded(&INFO, "luminosity=change", 2),
            ["luminosity=change"]
        );
    }
}
