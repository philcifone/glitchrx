//! `hsl`: hue, saturation and lightness for the whole picture and for
//! each family of colors, as in Photoshop's Hue/Saturation.
//!
//! Each pixel goes to HSL, is turned round the color wheel, has its
//! saturation scaled and its lightness changed, and comes back to RGB. Greys have no hue, and scaling their saturation (0)
//! keeps them grey.
//!
//! **Lightness** (version 4, the setting `lighten`): `soft` moves the
//! midtones most and leaves black and white where they are, so a small
//! change no longer lifts the shadows to grey; `flat` is the way it was
//! before, every tone the same share of its way to white (or black).
//!
//! **Tabs** (version 3): All (the master, under the plain names `hue`,
//! `saturation`, `lightness`) and one per color range (`reds_hue`,
//! `blues_saturation`, ...), each keeping its own values. The ranges apply
//! first, chosen by the pixel's own color, then All on the result.
//!
//! **Color ranges** (D-54, D-57): for each range, a pixel's share is its
//! closeness on the color wheel to the range's centre (full within 15
//! degrees, fading out by 45, so neighbouring ranges overlap softly and
//! their shares add up to one), scaled by how colorful the pixel is (full
//! from a chroma of 1/8 of the range), so greys and near-greys, whose hue
//! means little, are left alone. Ranges with the same values count as one,
//! their shares added (at most 1: reds and yellows alike take orange
//! fully); a pixel between ranges with different values gets the blend of
//! their changes by share, so neighbours meet smoothly. A version 2 step
//! that targeted several ranges makes exactly the picture it made.

use super::adjust::per_pixel;
use super::{Effect, EffectInfo, Group, IntoTabs, PlacementDefaults, Tabs, Upgrade, Window};
use crate::error::Result;
use crate::params::{Kind, ParamSpec, Params};
use crate::raster::Sample;
use crate::rng::Rng;

/// The color ranges, in order round the wheel from red.
const RANGES: [&str; 6] = ["reds", "yellows", "greens", "cyans", "blues", "magentas"];

/// All, then one tab per color range.
pub static TABS: Tabs = Tabs {
    names: &[
        "all", "reds", "yellows", "greens", "cyans", "blues", "magentas",
    ],
    master: Some("all"),
    params: &["hue", "saturation", "lightness"],
    multi: true,
};

/// One tab's three settings: `NAME_hue` and so on, or the plain names for
/// All. `$label` starts the help line.
macro_rules! tab {
    ($hue:expr, $sat:expr, $light:expr, $label:literal) => {
        [
            ParamSpec {
                name: $hue,
                kind: Kind::Int {
                    min: -180,
                    max: 180,
                },
                default: "0",
                help: concat!($label, "turn the colors round the wheel, in degrees"),
            },
            ParamSpec {
                name: $sat,
                kind: Kind::Int {
                    min: -100,
                    max: 100,
                },
                default: "0",
                help: concat!($label, "-100 grey, 0 unchanged, 100 twice as vivid"),
            },
            ParamSpec {
                name: $light,
                kind: Kind::Int {
                    min: -100,
                    max: 100,
                },
                default: "0",
                help: concat!($label, "darker below 0, lighter above"),
            },
        ]
    };
    ($t:literal, $label:literal) => {
        tab!(
            concat!($t, "_hue"),
            concat!($t, "_saturation"),
            concat!($t, "_lightness"),
            $label
        )
    };
}

const ALL: [ParamSpec; 3] = tab!("hue", "saturation", "lightness", "");
const REDS: [ParamSpec; 3] = tab!("reds", "Reds: ");
const YELLOWS: [ParamSpec; 3] = tab!("yellows", "Yellows: ");
const GREENS: [ParamSpec; 3] = tab!("greens", "Greens: ");
const CYANS: [ParamSpec; 3] = tab!("cyans", "Cyans: ");
const BLUES: [ParamSpec; 3] = tab!("blues", "Blues: ");
const MAGENTAS: [ParamSpec; 3] = tab!("magentas", "Magentas: ");

/// The setting for how Lightness works.
const LIGHTEN: &str = "lighten";

/// How strong a soft Lightness of 100 is. Above 1 a tone could pass a
/// lighter one, turning part of the picture into a negative.
const SOFT: f64 = 1.0;

pub static INFO: EffectInfo = EffectInfo {
    id: "hsl",
    group: Group::Adjust,
    version: 4,
    upgrades: &[
        // Version 1 started with a visible change; adjustments now start
        // neutral (D-58).
        Upgrade {
            to: 2,
            fill: &[("saturation", "30")],
            into_tabs: None,
        },
        // Version 3: All and each color range keep values of their own.
        Upgrade {
            to: 3,
            fill: &[],
            into_tabs: Some(IntoTabs {
                by: "range",
                default: "all",
            }),
        },
        // Version 4: a softer Lightness. Older steps keep the one they had.
        Upgrade {
            to: 4,
            fill: &[(LIGHTEN, "flat")],
            into_tabs: None,
        },
    ],
    audacity: "none (an adjustment)",
    summary: "Turn the hues, and change saturation and lightness.",
    details: "`hue`, `saturation` and `lightness` change every color; each family of \
              colors has its own three as well (`reds_hue`, `blues_saturation`, ...), \
              fading softly into the neighboring ones, with greys left alone. The \
              families apply first, then the three for every color. `hue` turns the \
              colors round the color wheel, in degrees (120 makes red green, green blue \
              and blue red). `saturation` from -100 (grey) to 100 (twice as vivid, \
              clipping at full). `lightness` from -100 (darker) to 100 (lighter): with \
              `lighten=soft` the midtones move most, and black and white stay; with \
              `lighten=flat` every tone moves the same share of its way, reaching black \
              at -100 and white at 100. Greys stay grey under hue and saturation.",
    params: &[
        ALL[0],
        ALL[1],
        ALL[2],
        REDS[0],
        REDS[1],
        REDS[2],
        YELLOWS[0],
        YELLOWS[1],
        YELLOWS[2],
        GREENS[0],
        GREENS[1],
        GREENS[2],
        CYANS[0],
        CYANS[1],
        CYANS[2],
        BLUES[0],
        BLUES[1],
        BLUES[2],
        MAGENTAS[0],
        MAGENTAS[1],
        MAGENTAS[2],
        ParamSpec {
            name: LIGHTEN,
            kind: Kind::Choice(&["soft", "flat"]),
            default: "soft",
            help: "Lightness moves the midtones most (soft), or every tone alike (flat)",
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
    example: "glitchrx --hsl saturation=-50,reds_saturation=40,blues_hue=-20 photo.jpg",
    build,
};

/// One tab's change: hue in sixths of a turn (the unit the conversion
/// works in), the saturation's factor, and the lightness's push and
/// whether it is the soft one.
#[derive(Clone, Copy, PartialEq)]
struct Change {
    turn: f64,
    sat: f64,
    light: f64,
    soft: bool,
}

impl Change {
    fn of(p: &Params, tab: &str) -> Option<Change> {
        let int = |n| p.int(&TABS.param(tab, n));
        let (h, s, l) = (int("hue"), int("saturation"), int("lightness"));
        (h != 0 || s != 0 || l != 0).then(|| Change {
            turn: h as f64 / 60.0,
            sat: 1.0 + s as f64 / 100.0,
            light: l as f64 / 100.0,
            soft: p.choice(LIGHTEN) == "soft",
        })
    }

    /// The change applied to a color already in HSL.
    fn apply(self, h: f64, s: f64, l: f64) -> (f64, f64, f64) {
        let mut h = h + self.turn;
        if h < 0.0 {
            h += 6.0;
        } else if h >= 6.0 {
            h -= 6.0;
        }
        let s = (s * self.sat).min(1.0);
        let l = if self.soft {
            // A parabola on top of the tone: nothing at black and white,
            // the most half way. (Clamped against rounding only.)
            (l + l * (1.0 - l) * self.light * SOFT).clamp(0.0, 1.0)
        } else if self.light < 0.0 {
            l * (1.0 + self.light)
        } else {
            l + (1.0 - l) * self.light
        };
        from_hsl(h, s, l)
    }
}

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    // The ranges in use, those with the same change together; each range's
    // centre hue is its position in sixths of a turn.
    let mut ranges: Vec<(Change, Vec<f64>)> = Vec::new();
    for (i, name) in RANGES.iter().enumerate() {
        if let Some(c) = Change::of(p, name) {
            match ranges.iter_mut().find(|(d, _)| *d == c) {
                Some((_, centres)) => centres.push(i as f64),
                None => ranges.push((c, vec![i as f64])),
            }
        }
    }
    Ok(Box::new(Hsl {
        ranges,
        all: Change::of(p, "all"),
    }))
}

struct Hsl {
    /// The color ranges in use: each change with its ranges' centre hues
    /// (0..6), in the order the ranges go round the wheel.
    ranges: Vec<(Change, Vec<f64>)>,
    /// The change to every color, if any.
    all: Option<Change>,
}

/// RGB (0..1) to hue (0..6), saturation and lightness (0..1).
pub(crate) fn to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        let h = (g - b) / d;
        if h < 0.0 { h + 6.0 } else { h }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h, s.min(1.0), l)
}

/// Hue (0..6), saturation and lightness back to RGB (0..1).
pub(crate) fn from_hsl(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}

/// How much a pixel of hue `h` (0..6) and chroma `c` (0..1) belongs to
/// the range centred on `centre`.
fn share(centre: f64, h: f64, c: f64) -> f64 {
    let mut d = (h - centre).abs();
    if d > 3.0 {
        d = 6.0 - d;
    }
    // 15 degrees is a quarter of a sixth; 45 three quarters.
    let near = ((0.75 - d) / 0.5).clamp(0.0, 1.0);
    near * (c * 8.0).min(1.0)
}

impl Effect for Hsl {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        if self.ranges.is_empty() && self.all.is_none() {
            return Ok(());
        }
        per_pixel(w, |px| self.pixel(px))
    }

    fn sixteen(&self) -> bool {
        true
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        if self.ranges.is_empty() && self.all.is_none() {
            return Ok(());
        }
        per_pixel(w, |px| self.pixel(px))
    }
}

impl Hsl {
    /// One pixel, at either depth: the same arithmetic on 0..1.
    fn pixel<S: Sample>(&self, px: &mut [S]) {
        let (r0, g0, b0) = (px[0].unit(), px[1].unit(), px[2].unit());
        let (mut r, mut g, mut b) = (r0, g0, b0);
        if !self.ranges.is_empty() {
            let (h, s, l) = to_hsl(r0, g0, b0);
            let colorful = ((r0.max(g0).max(b0) - r0.min(g0).min(b0)) * 8.0).min(1.0);
            // Each change's part in this pixel, and the color it makes.
            let mut first = true;
            for (change, centres) in &self.ranges {
                let near: f64 = centres.iter().map(|&c| share(c, h, 1.0)).sum();
                let k = near.min(1.0) * colorful;
                if k == 0.0 {
                    continue;
                }
                let (cr, cg, cb) = change.apply(h, s, l);
                if first && k == 1.0 {
                    // Exactly the full change, with no rounding detour.
                    (r, g, b) = (cr, cg, cb);
                } else {
                    // Only part of the way at a range's soft edge; a second
                    // change adds its own part of the way from the original.
                    r += (cr - r0) * k;
                    g += (cg - g0) * k;
                    b += (cb - b0) * k;
                }
                first = false;
            }
        }
        if let Some(all) = self.all {
            let (h, s, l) = to_hsl(r, g, b);
            (r, g, b) = all.apply(h, s, l);
        }
        if (r, g, b) == (r0, g0, b0) {
            return;
        }
        px[0] = S::of_unit(r);
        px[1] = S::of_unit(g);
        px[2] = S::of_unit(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::adjust::to_byte;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn hsl_round_trips_every_byte_color_closely() {
        let mut r = crate::rng::Rng::new(3);
        for _ in 0..20_000 {
            let c = [r.next_u64() as u8, r.next_u64() as u8, r.next_u64() as u8];
            let f = |v: u8| v as f64 / 255.0;
            let (h, s, l) = to_hsl(f(c[0]), f(c[1]), f(c[2]));
            let (a, b, d) = from_hsl(h, s, l);
            assert_eq!([to_byte(a), to_byte(b), to_byte(d)], c);
        }
    }

    #[test]
    fn identity_at_zero_and_greys_stay_grey() {
        let e = make(&INFO, "hue=0,saturation=0,lightness=0");
        let orig = noise(300, 9);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 10, Encoding::U8);
        assert_eq!(b, orig);
        let e = make(&INFO, "hue=90,saturation=100");
        let mut b = vec![77, 77, 77, 200, 200, 200];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, vec![77, 77, 77, 200, 200, 200]);
    }

    #[test]
    fn a_color_range_changes_only_its_colors() {
        // Reds to grey: red goes, blue and grey stay.
        let e = make(&INFO, "reds_saturation=-100");
        let mut b = vec![220, 30, 30, 30, 30, 220, 128, 128, 128];
        run(e.as_ref(), &mut b, 3, Encoding::U8);
        assert_eq!(&b[3..], &[30, 30, 220, 128, 128, 128]);
        assert!(b[0].abs_diff(b[1]) < 2, "{b:?}");
        // Orange (30 degrees) sits between reds and yellows: half way.
        assert!((share(0.0, 0.5, 1.0) - 0.5).abs() < 1e-12);
        assert!((share(1.0, 0.5, 1.0) - 0.5).abs() < 1e-12);
        // Magenta-ish reds across 0 count too; a nearly grey red barely.
        assert_eq!(share(0.0, 5.9, 1.0), 1.0);
        assert!(share(0.0, 0.0, 0.05) < 0.5);
    }

    #[test]
    fn neighbouring_ranges_together_take_the_color_between_fully() {
        // Orange (255, 128, 0) is half red, half yellow.
        let orange = || vec![255u8, 128, 0];
        let grey = |list: &str| {
            let e = make(&INFO, list);
            let mut b = orange();
            run(e.as_ref(), &mut b, 1, Encoding::U8);
            b
        };
        let both = grey("yellows_saturation=-100,reds_saturation=-100");
        assert!(both[0].abs_diff(both[2]) <= 1, "fully grey: {both:?}");
        let half = grey("reds_saturation=-100");
        assert!(half[0] > half[2] + 60, "only half way: {half:?}");
    }

    #[test]
    fn neighbouring_ranges_with_their_own_values_blend_between() {
        // Orange is half red, half yellow: reds to grey and yellows twice
        // as vivid meet half way, and each alone moves it its own way.
        let orange = [255u8, 128, 0];
        let paint = |list: &str| {
            let e = make(&INFO, list);
            let mut b = orange.to_vec();
            run(e.as_ref(), &mut b, 1, Encoding::U8);
            b
        };
        let both = paint("reds_saturation=-100,yellows_hue=40");
        let reds = paint("reds_saturation=-100");
        let yellows = paint("yellows_hue=40");
        for c in 0..3 {
            let sum = reds[c] as i32 + yellows[c] as i32 - orange[c] as i32;
            assert!(
                (both[c] as i32 - sum).abs() <= 1,
                "{both:?} {reds:?} {yellows:?}"
            );
        }
    }

    #[test]
    fn all_applies_after_the_ranges() {
        // Reds turned to green, then every color turned a further 120
        // degrees: blue. Blue itself, untouched by the reds, goes red.
        let e = make(&INFO, "reds_hue=120,hue=120");
        let mut b = vec![255, 0, 0, 0, 0, 255];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, vec![0, 0, 255, 255, 0, 0]);
    }

    #[test]
    fn an_old_step_moves_into_its_colors() {
        assert_eq!(
            upgraded(&INFO, "range=reds+blues,saturation=30,hue=-10", 2),
            [
                "blues_hue=-10",
                "blues_saturation=30",
                "lighten=flat",
                "reds_hue=-10",
                "reds_saturation=30"
            ]
        );
        // All colors: the plain names, as they were.
        assert_eq!(
            upgraded(&INFO, "range=all,lightness=5", 2),
            ["lighten=flat", "lightness=5"]
        );
        assert_eq!(upgraded(&INFO, "", 1), ["lighten=flat", "saturation=30"]);
        assert_eq!(
            upgraded(&INFO, "range=yellows", 1),
            ["lighten=flat", "yellows_saturation=30"]
        );
    }

    #[test]
    fn an_old_step_on_several_colors_makes_the_same_picture() {
        // Version 2's arithmetic for a step on reds and yellows, kept here
        // to compare: the share of the chosen ranges added up, at most 1,
        // and the one change mixed in by it.
        let old = |px: &mut [u8]| {
            let f = |v: u8| v as f64 / 255.0;
            let (r0, g0, b0) = (f(px[0]), f(px[1]), f(px[2]));
            let (h, s, l) = to_hsl(r0, g0, b0);
            let chroma = r0.max(g0).max(b0) - r0.min(g0).min(b0);
            let near: f64 = [0.0, 1.0].iter().map(|&c| share(c, h, 1.0)).sum();
            let k = near.min(1.0) * (chroma * 8.0).min(1.0);
            if k == 0.0 {
                return;
            }
            let (r, g, b) = Change {
                turn: 25.0 / 60.0,
                sat: 1.0 - 0.4,
                light: 0.1,
                soft: false,
            }
            .apply(h, s, l);
            let mix = |a: f64, b: f64| if k == 1.0 { b } else { a + (b - a) * k };
            px[0] = to_byte(mix(r0, r));
            px[1] = to_byte(mix(g0, g));
            px[2] = to_byte(mix(b0, b));
        };
        let list = upgraded(
            &INFO,
            "range=reds+yellows,hue=25,saturation=-40,lightness=10",
            2,
        )
        .join(",");
        let e = make(&INFO, &list);
        let orig = noise(30_000, 5);
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 100, Encoding::U8);
        let mut want = orig;
        want.chunks_exact_mut(3).for_each(old);
        assert_eq!(b, want);
    }

    /// A soft Lightness: black and white stay, the midtones move most, and
    /// a lighter tone never ends up darker than a darker one.
    #[test]
    fn soft_lightness_moves_the_midtones_most() {
        let greys: Vec<u8> = (0..=255u8).flat_map(|v| [v; 3]).collect();
        for light in [-100i32, -60, -30, 30, 60, 100] {
            let e = make(&INFO, &format!("lightness={light}"));
            let mut b = greys.clone();
            run(e.as_ref(), &mut b, 256, Encoding::U8);
            let v: Vec<i32> = b.chunks_exact(3).map(|p| p[0] as i32).collect();
            assert_eq!((v[0], v[255]), (0, 255), "{light}");
            assert!(v.windows(2).all(|w| w[0] <= w[1]), "{light}: {v:?}");
            let moved = |i: usize| (v[i] - i as i32) * light.signum();
            assert!(moved(128) > moved(40) && moved(128) > moved(220), "{light}");
            assert!(moved(40) > 0 && moved(220) > 0, "{light}");
        }
    }

    /// A version 3 step opens as `flat`, and makes the bytes it made:
    /// version 3's arithmetic, kept here to compare.
    #[test]
    fn an_older_lightness_keeps_its_picture() {
        for light in [-45i32, 30, 80] {
            let list = upgraded(&INFO, &format!("lightness={light}"), 3).join(",");
            let e = make(&INFO, &list);
            let orig = noise(30_000, 8);
            let mut b = orig.clone();
            run(e.as_ref(), &mut b, 100, Encoding::U8);
            let k = light as f64 / 100.0;
            let mut want = orig;
            for px in want.chunks_exact_mut(3) {
                let f = |v: u8| v as f64 / 255.0;
                let (h, s, l) = to_hsl(f(px[0]), f(px[1]), f(px[2]));
                let l = if k < 0.0 {
                    l * (1.0 + k)
                } else {
                    l + (1.0 - l) * k
                };
                let (r, g, b) = from_hsl(h, s, l);
                px.copy_from_slice(&[to_byte(r), to_byte(g), to_byte(b)]);
            }
            assert_eq!(b, want, "{light}");
        }
    }

    #[test]
    fn hue_turns_and_the_extremes() {
        let e = make(&INFO, "hue=120,saturation=0");
        let mut b = vec![255, 0, 0, 0, 255, 0];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, vec![0, 255, 0, 0, 0, 255]);
        let e = make(&INFO, "saturation=-100");
        let mut b = vec![255, 0, 0];
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, vec![128, 128, 128]);
        let e = make(&INFO, "lightness=100,lighten=flat");
        let mut b = vec![10, 90, 200];
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, vec![255, 255, 255]);
    }
}
