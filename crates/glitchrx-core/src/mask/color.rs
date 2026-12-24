//! The color part of a mask: the pixels near any of a few colors picked
//! from the photo.
//!
//! Colors are compared in OKLab (Bjorn Ottosson, 2020), where equal steps
//! look equal, by hue and by lightness apart: each picked color has a span
//! on a band of hues and one on a band of grays. A gray has no steady hue,
//! so for a picked gray only the lightness counts, and it finds only grays.

use std::sync::LazyLock;

use super::{Area, ColorPin, Pixels, each_color};
use crate::dsp;

/// How much light each 8-bit sRGB value stands for.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let v = i as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            dsp::pow((v + 0.055) / 1.055, 2.4)
        }
    })
});

/// An sRGB color as OKLab lightness (0..1), chroma, and the hue's two
/// parts, `a` and `b`.
fn oklab(rgb: &[u8]) -> (f64, f64, f64, f64) {
    let [r, g, b] = [0, 1, 2].map(|i| LINEAR[rgb[i] as usize]);
    let l = dsp::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    let m = dsp::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    let s = dsp::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    let light = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    (light, (a * a + b * b).sqrt(), a, b)
}

/// A color's place on the two bands: its hue in turns (0 to 1) and its
/// OKLab lightness. What a new pin's spans are centered on.
pub fn bands(rgb: [u8; 3]) -> (f64, f64) {
    let (light, _, a, b) = oklab(&rgb);
    (dsp::atan2_turns(b, a), light)
}

/// Widths of the fades past a span's ends: of light, and of hue in turns.
const LIGHT_FADE: f64 = 0.035;
const HUE_FADE: f64 = 0.02;

/// Set `c` to how well the picture matches any of the pins, the best one
/// counting.
pub(super) fn coverage(c: &mut [f32], area: &Area, picture: Pixels<'_>, pins: &[ColorPin]) {
    // Each pin with how gray it is, and the least chroma that has its hue.
    let pins: Vec<(&ColorPin, f64, f64)> = pins
        .iter()
        .map(|p| {
            let chroma = oklab(&p.rgb).1;
            let gray = ((0.03 - chroma) / 0.012).clamp(0.0, 1.0);
            (p, gray, (chroma * 0.3).max(0.015))
        })
        .collect();
    each_color(c, area, picture, |rgb| {
        let (light, chroma, a, b) = oklab(rgb);
        // The hue costs the most, and is wanted only where the light fits.
        let mut turn = None;
        let mut best = 0f64;
        for (p, gray, least) in &pins {
            let off = (light - p.light[0]).abs();
            let lit = ((p.light[1] + LIGHT_FADE - off) / LIGHT_FADE).clamp(0.0, 1.0);
            if lit == 0.0 {
                continue;
            }
            let mut fits = 0.0;
            if *gray < 1.0 {
                let turn = *turn.get_or_insert_with(|| dsp::atan2_turns(b, a));
                // The short way round the circle.
                let d = (turn - p.hue[0]).abs();
                let d = d.min(1.0 - d);
                let hue = ((p.hue[1] + HUE_FADE - d) / HUE_FADE).clamp(0.0, 1.0);
                let vivid = ((chroma - least) / 0.015).clamp(0.0, 1.0);
                fits += hue * vivid * (1.0 - gray);
            }
            if *gray > 0.0 {
                fits += ((0.035 - chroma) / 0.012).clamp(0.0, 1.0) * gray;
            }
            best = best.max(lit * fits);
        }
        best
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_matches_its_reference_values() {
        // White is (1, 0, 0); sRGB red is (0.628, 0.225, 0.126).
        let (l, c, _, _) = oklab(&[255, 255, 255]);
        assert!((l - 1.0).abs() < 1e-6 && c < 1e-6, "{l} {c}");
        let (l, _, a, b) = oklab(&[255, 0, 0]);
        assert!((l - 0.62796).abs() < 1e-4, "{l}");
        assert!((a - 0.22486).abs() < 1e-4 && (b - 0.12585).abs() < 1e-4);
        assert_eq!(oklab(&[0, 0, 0]).0, 0.0);
    }
}
