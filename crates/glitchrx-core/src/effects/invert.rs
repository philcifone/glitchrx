//! `invert`: Audacity's Invert, `y = -x` on the samples, and eight color
//! modes that invert whole pixels in other ways (D-84).
//!
//! `mode=samples` (the default) is the original effect, byte for byte, so
//! the effect's version did not change. The color modes ignore the
//! encoding and channels, like the pixel effects: the step says so
//! through [`Effect::on_pixels`], which makes its bands start on whole
//! pixels.
//!
//! Like everything else they use basic `f64` operations only (D-25). The
//! modes that map each color value on its own (negative, linear,
//! solarize) build a 256-entry table once; the others work on the pixel.

use super::adjust::{apply_table, channels, per_pixel, to_byte};
use super::hsl::{from_hsl, to_hsl};
use super::{ChoiceNote, Effect, EffectInfo, Group, PlacementDefaults, Upgrade, Window};
use crate::dsp;
use crate::error::Result;
use crate::params::{Kind, ParamSpec, Params};
use crate::raster::Sample;
use crate::rng::Rng;

/// The modes, the default first.
const MODES: [&str; 8] = [
    "samples",
    "negative",
    "linear",
    "value",
    "hue",
    "saturation",
    "lightness",
    "solarize",
];

pub static INFO: EffectInfo = EffectInfo {
    id: "invert",
    group: Group::Data,
    version: 2,
    // Version 1 started with bands; now every effect starts on the whole
    // picture (D-56).
    upgrades: &[Upgrade {
        to: 2,
        fill: &[("hits", "4"), ("len", "4%")],
        into_tabs: None,
    }],
    audacity: "Invert",
    summary: "Flip every sample upside down, or invert the colors in one of seven ways.",
    details: "`mode` picks how. `samples`, the default, flips the audio. The others invert \
              colors and work on whole pixels, so the encoding and channels do not apply.",
    params: &[
        ParamSpec {
            name: "mode",
            kind: Kind::Choice(&MODES),
            default: "samples",
            help: "the audio (samples) or the colors",
        },
        ParamSpec {
            name: "channel",
            kind: Kind::Choice(&["rgb", "red", "green", "blue"]),
            default: "rgb",
            help: "all three colors, or one (negative, linear, solarize)",
        },
        ParamSpec {
            name: "threshold",
            kind: Kind::Int { min: 0, max: 255 },
            default: "128",
            help: "values at or above it invert (solarize)",
        },
    ],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "4%",
    },
    random_within: false,
    exact_preview: false,
    strokes: false,
    tabs: None,
    notes: &NOTES,
    example: "glitchrx --invert encoding=s16le,hits=8 photo.jpg",
    build,
};

/// What each mode does, shown in More info for the mode picked.
const NOTES: [ChoiceNote; 8] = [
    note(
        "samples",
        "Audacity's Invert: every sample flips around the encoding's silence point. With \
         `u8` this is close to a photographic negative; with `s8` and the multi-byte \
         encodings the flip happens around a different point in each byte, so only some \
         channels or some brightness ranges invert.",
    ),
    note(
        "negative",
        "GIMP's Invert: each value becomes 255 minus itself. `channel` limits it to one color.",
    ),
    note(
        "linear",
        "Inverts the light itself rather than its sRGB encoding, so midtones come out light \
         and shadows bloom. `channel` limits it to one color.",
    ),
    note(
        "value",
        "Inverts HSV value (a pixel's brightest channel) and keeps hue and saturation: black \
         turns white, and bright pure colors turn black.",
    ),
    note(
        "hue",
        "Turns every color halfway round the wheel and keeps its lightness: red becomes cyan, \
         blue becomes yellow. Greys stay grey.",
    ),
    note(
        "saturation",
        "Vivid colors turn grey and greys turn vivid red (a grey has no hue of its own, so it \
         takes red's). Black and white stay.",
    ),
    note(
        "lightness",
        "Inverts CIELAB lightness, which follows how bright we see a color: light and dark \
         swap while the colors stay.",
    ),
    note(
        "solarize",
        "Inverts only the values at or above `threshold`, as in the darkroom: low thresholds \
         invert nearly everything, high ones only the highlights. `channel` limits it to one \
         color.",
    ),
];

const fn note(value: &'static str, text: &'static str) -> ChoiceNote {
    ChoiceNote {
        param: "mode",
        value,
        text,
    }
}

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    let which = channels(p);
    // `wide`: the same mode on 16-bit samples, where it has one (D-97);
    // the others run on the picture rounded to 8 bits.
    let table = |f: &dyn Fn(u8) -> u8, wide: Option<Wide>| {
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = f(i as u8);
        }
        Box::new(Table {
            table: t,
            which,
            wide,
        })
    };
    Ok(match p.choice("mode") {
        "negative" => table(&|v| 255 - v, Some(Box::new(|v| u16::MAX - v))),
        "linear" => {
            let srgb = Srgb::new();
            table(&|v| srgb.to_byte(1.0 - srgb.lin[v as usize]), None)
        }
        "solarize" => {
            let t = p.int("threshold") as u8;
            // The threshold is judged on the value at 8 bits, so the same
            // pixels flip at both depths.
            table(
                &|v| if v >= t { 255 - v } else { v },
                Some(Box::new(
                    move |v| if v.to_8() >= t { u16::MAX - v } else { v },
                )),
            )
        }
        "value" => Box::new(PerPixel(value)),
        "hue" => Box::new(PerPixel(hue)),
        "saturation" => Box::new(PerPixel(saturation)),
        "lightness" => Box::new(Lightness::new()),
        _ => Box::new(Invert),
    })
}

/// `mode=samples`: Audacity's Invert.
struct Invert;

impl Effect for Invert {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        w.map(|v| -v)
    }
}

/// A 16-bit color mode's function of one value.
type Wide = Box<dyn Fn(u16) -> u16 + Send + Sync>;

/// A color mode where each value maps on its own, through a table.
struct Table {
    table: [u8; 256],
    which: [bool; 3],
    wide: Option<Wide>,
}

impl Effect for Table {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        apply_table(w, &self.table, self.which)
    }

    fn sixteen(&self) -> bool {
        self.wide.is_some()
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        let (f, which) = (
            self.wide.as_ref().expect("asked only if sixteen"),
            self.which,
        );
        per_pixel(w, |px| {
            for c in 0..3 {
                if which[c] {
                    px[c] = f(px[c]);
                }
            }
        })
    }

    fn on_pixels(&self) -> bool {
        true
    }
}

/// A color mode that needs the whole pixel.
struct PerPixel(fn(&mut [u8]));

impl Effect for PerPixel {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        per_pixel(w, self.0)
    }

    fn on_pixels(&self) -> bool {
        true
    }
}

/// HSV value inverted, hue and saturation kept: every channel scales by
/// the same factor, `(255 - max) / max`, which leaves their ratios (hue and
/// saturation) alone. Black has no ratios to keep and turns white. All in
/// integers, rounding half up.
fn value(px: &mut [u8]) {
    let max = *px.iter().max().unwrap() as u32;
    if max == 0 {
        px.fill(255);
        return;
    }
    let v = 255 - max;
    for c in px.iter_mut() {
        *c = ((*c as u32 * v * 2 + max) / (2 * max)) as u8;
    }
}

/// Hue turned 180 degrees, saturation and lightness kept. In HSL that is
/// simply `max + min - c` for each channel: the largest and smallest swap,
/// and the middle one mirrors between them. No conversion needed.
fn hue(px: &mut [u8]) {
    let max = *px.iter().max().unwrap() as u16;
    let min = *px.iter().min().unwrap() as u16;
    for c in px.iter_mut() {
        *c = (max + min - *c as u16) as u8;
    }
}

/// HSL saturation inverted. Greys (saturation 0, hue 0) turn fully
/// saturated red at their lightness; black and white stay.
fn saturation(px: &mut [u8]) {
    let f = |v: u8| v as f64 / 255.0;
    let (h, s, l) = to_hsl(f(px[0]), f(px[1]), f(px[2]));
    let (r, g, b) = from_hsl(h, 1.0 - s, l);
    px[0] = to_byte(r);
    px[1] = to_byte(g);
    px[2] = to_byte(b);
}

/// sRGB bytes to linear light and back.
struct Srgb {
    /// Each byte's linear light, 0..1.
    lin: [f64; 256],
    /// The linear light half way between neighboring bytes: byte `i` and
    /// above start at `half[i - 1]`. Going back to a byte is a search here
    /// instead of a power per pixel, and gives exactly the rounded sRGB
    /// value, since the curve only rises.
    half: [f64; 255],
}

impl Srgb {
    fn new() -> Srgb {
        // The sRGB transfer curve (IEC 61966-2-1).
        let decode = |c: f64| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                dsp::pow((c + 0.055) / 1.055, 2.4)
            }
        };
        let mut lin = [0.0; 256];
        for (i, v) in lin.iter_mut().enumerate() {
            *v = decode(i as f64 / 255.0);
        }
        let mut half = [0.0; 255];
        for (i, v) in half.iter_mut().enumerate() {
            *v = decode((i as f64 + 0.5) / 255.0);
        }
        Srgb { lin, half }
    }

    /// Linear light (clamped to 0..1) to the nearest sRGB byte.
    fn to_byte(&self, l: f64) -> u8 {
        self.half.partition_point(|&h| h <= l) as u8
    }
}

/// Linear sRGB to CIE XYZ (D65), rows X, Y, Z.
const RGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.4124564, 0.3575761, 0.1804375],
    [0.2126729, 0.7151522, 0.0721750],
    [0.0193339, 0.1191920, 0.9503041],
];

/// CIELAB's breakpoint, 6/29: below its cube the curve is a straight line.
const D: f64 = 6.0 / 29.0;

/// CIELAB lightness inverted, a and b (the color) kept.
struct Lightness {
    srgb: Srgb,
    /// The inverse of [`RGB_TO_XYZ`], worked out from it, so a grey goes
    /// there and back to the same grey.
    back: [[f64; 3]; 3],
    /// The white point: each row's sum, so white is exactly 1, 1, 1.
    white: [f64; 3],
}

impl Lightness {
    fn new() -> Lightness {
        let m = RGB_TO_XYZ;
        let white = m.map(|row| row[0] + row[1] + row[2]);
        Lightness {
            srgb: Srgb::new(),
            back: invert3(m),
            white,
        }
    }
}

/// The inverse of a 3x3 matrix, by cofactors.
fn invert3(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |r: usize, k: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
        m[r1][k1] * m[r2][k2] - m[r1][k2] * m[r2][k1]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    // The inverse is the transposed cofactors over the determinant.
    let mut inv = [[0.0; 3]; 3];
    for (r, row) in inv.iter_mut().enumerate() {
        for (k, v) in row.iter_mut().enumerate() {
            *v = c(k, r) / det;
        }
    }
    inv
}

/// The cube root of `t` (0 to about 1), by Newton's method. Starting at 1,
/// above the root, every step falls towards it; 12 steps reach full
/// precision down to CIELAB's breakpoint (D^3), below which it is not used.
fn cbrt(t: f64) -> f64 {
    let mut y = 1.0;
    for _ in 0..12 {
        y = (2.0 * y + t / (y * y)) / 3.0;
    }
    y
}

/// CIELAB's companding curve and its inverse.
fn lab_f(t: f64) -> f64 {
    if t > D * D * D {
        cbrt(t)
    } else {
        t / (3.0 * D * D) + 4.0 / 29.0
    }
}

fn lab_f_inv(t: f64) -> f64 {
    if t > D {
        t * t * t
    } else {
        3.0 * D * D * (t - 4.0 / 29.0)
    }
}

impl Effect for Lightness {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        per_pixel(w, |px| {
            let rgb = [0, 1, 2].map(|c| self.srgb.lin[px[c] as usize]);
            let xyz = RGB_TO_XYZ.map(|row| row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]);
            let f = [0, 1, 2].map(|c| lab_f(xyz[c] / self.white[c]));
            // L = 116 fy - 16. Keeping a = 500 (fx - fy) and b = 200 (fy - fz)
            // while L becomes 100 - L moves all three f by the same amount:
            // the new fy is 132/116 - fy, so each f gains 132/116 - 2 fy.
            let shift = 132.0 / 116.0 - 2.0 * f[1];
            let xyz = [0, 1, 2].map(|c| lab_f_inv(f[c] + shift) * self.white[c]);
            for (c, row) in self.back.iter().enumerate() {
                let l = row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2];
                px[c] = self.srgb.to_byte(l.clamp(0.0, 1.0));
            }
        })
    }

    fn on_pixels(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    /// Run a mode over a list of pixels.
    fn invert(list: &str, px: &[[u8; 3]]) -> Vec<[u8; 3]> {
        let e = make(&INFO, list);
        let mut b: Vec<u8> = px.iter().flatten().copied().collect();
        run(e.as_ref(), &mut b, px.len(), Encoding::U8);
        b.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
    }

    #[test]
    fn u8_inverts_around_128_and_clips_the_bottom() {
        let e = make(&INFO, "");
        let mut b = [128, 129, 200, 0];
        run(e.as_ref(), &mut b[..3], 1, Encoding::U8);
        assert_eq!(&b[..3], &[128, 127, 56]);
        // 0 is -1.0; +1.0 does not fit in u8 and clips to 255.
        run(e.as_ref(), &mut b[1..4], 1, Encoding::U8);
        assert_eq!(b[3], 255);
    }

    #[test]
    fn twice_is_identity_away_from_the_edge() {
        let e = make(&INFO, "");
        let orig: Vec<u8> = (1..=255).collect();
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 85, Encoding::U8);
        run(e.as_ref(), &mut b, 85, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn every_mode_has_a_note() {
        assert_eq!(NOTES.map(|n| n.value), MODES);
    }

    #[test]
    fn only_the_color_modes_work_on_pixels() {
        assert!(!make(&INFO, "").on_pixels());
        for m in &MODES[1..] {
            assert!(make(&INFO, &format!("mode={m}")).on_pixels(), "{m}");
        }
    }

    #[test]
    fn negative_and_solarize_by_channel() {
        let px = [[0, 100, 255]];
        assert_eq!(invert("mode=negative", &px), [[255, 155, 0]]);
        assert_eq!(invert("mode=negative,channel=green", &px), [[0, 155, 255]]);
        // At or above the threshold only.
        assert_eq!(
            invert("mode=solarize", &[[127, 128, 200]]),
            [[127, 127, 55]]
        );
        assert_eq!(invert("mode=solarize,threshold=0", &px), [[255, 155, 0]]);
        assert_eq!(
            invert(
                "mode=solarize,threshold=200,channel=blue",
                &[[250, 250, 250]]
            ),
            [[250, 250, 5]]
        );
    }

    #[test]
    fn linear_swaps_the_ends_and_lightens_the_middle() {
        assert_eq!(invert("mode=linear", &[[0, 255, 128]]), [[255, 0, 229]]);
        // Every byte comes back from linear light to itself.
        let s = Srgb::new();
        for v in 0..=255u8 {
            assert_eq!(s.to_byte(s.lin[v as usize]), v);
        }
    }

    #[test]
    fn value_keeps_hue_and_saturation() {
        assert_eq!(
            invert(
                "mode=value",
                &[[0, 0, 0], [255, 255, 255], [255, 0, 0], [100, 50, 0]]
            ),
            [[255, 255, 255], [0, 0, 0], [0, 0, 0], [155, 78, 0]]
        );
    }

    #[test]
    fn hue_turns_halfway_round() {
        assert_eq!(
            invert("mode=hue", &[[255, 0, 0], [200, 100, 50], [90, 90, 90]]),
            [[0, 255, 255], [50, 150, 200], [90, 90, 90]]
        );
        // Twice is the picture again, exactly.
        let orig = noise(3 * 500, 4);
        let e = make(&INFO, "mode=hue");
        let mut b = orig.clone();
        run(e.as_ref(), &mut b, 500, Encoding::U8);
        run(e.as_ref(), &mut b, 500, Encoding::U8);
        assert_eq!(b, orig);
    }

    #[test]
    fn saturation_greys_vivid_colors_and_reddens_greys() {
        let out = invert(
            "mode=saturation",
            &[[255, 0, 0], [128, 128, 128], [0, 0, 0], [255, 255, 255]],
        );
        assert_eq!(out[0], [128, 128, 128]);
        // 128 is a hair above the middle lightness, so not quite pure red.
        assert_eq!(out[1], [255, 1, 1]);
        assert_eq!(&out[2..], &[[0, 0, 0], [255, 255, 255]]);
    }

    #[test]
    fn lightness_swaps_light_and_dark_and_keeps_greys_grey() {
        assert_eq!(
            invert("mode=lightness", &[[0, 0, 0], [255, 255, 255]]),
            [[255, 255, 255], [0, 0, 0]]
        );
        // Every grey stays grey, and darker greys come out lighter.
        let greys: Vec<[u8; 3]> = (0..=255u8).map(|v| [v, v, v]).collect();
        let out = invert("mode=lightness", &greys);
        for (i, px) in out.iter().enumerate() {
            assert!(px[0] == px[1] && px[1] == px[2], "grey {i} became {px:?}");
            if i > 0 {
                assert!(px[0] <= out[i - 1][0], "not falling at {i}");
            }
        }
        // CIELAB's middle grey (L = 50, sRGB 119) stays about where it is.
        assert!(out[119][0].abs_diff(119) <= 1, "{:?}", out[119]);
    }

    #[test]
    fn cube_root_is_exact_enough_over_its_range() {
        let mut t = D * D * D;
        while t <= 1.0 {
            assert!((cbrt(t) - t.cbrt()).abs() < 1e-14, "{t}");
            t *= 1.01;
        }
        let m = invert3(RGB_TO_XYZ);
        let id = [0, 1, 2]
            .map(|r| [0, 1, 2].map(|k| (0..3).map(|i| m[r][i] * RGB_TO_XYZ[i][k]).sum::<f64>()));
        // The matrix times its inverse is the identity.
        for (r, row) in id.iter().enumerate() {
            for (k, v) in row.iter().enumerate() {
                let want = if r == k { 1.0 } else { 0.0 };
                assert!((v - want).abs() < 1e-12);
            }
        }
    }
}
