//! `lighting`: highlights, shadows, and the white and black point, as in a
//! raw developer.
//!
//! The math is photoRx's (`rx-develop`'s `tone.rs`), taken as a crate at a
//! tag, so a photo lit in one app looks the same in the other and the two
//! cannot drift apart. It uses basic `f64` operations only, as every effect
//! here must (D-25). A newer tag may change the picture: the golden hashes
//! say so, and then `version` goes up.

use rx_develop::tone::Lighting as Tone;

use super::adjust::ToneCurves;
use super::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::Result;
use crate::params::{Kind, ParamSpec, Params};
use crate::rng::Rng;

const fn slider(name: &'static str, help: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        kind: Kind::Int {
            min: -100,
            max: 100,
        },
        default: "0",
        help,
    }
}

pub static INFO: EffectInfo = EffectInfo {
    id: "lighting",
    group: Group::Adjust,
    version: 1,
    upgrades: &[],
    audacity: "none (an adjustment)",
    summary: "Bring back or lift the highlights and shadows, and set the white and black point.",
    details: "`highlights` and `shadows` bend the tones above and below the middle, and leave \
              black, white and the middle alone. `whites` and `blacks` move the ends \
              themselves. Each works on red, green and blue alike, as a curve does. photoRx \
              has the same step, with the same result.",
    params: &[
        slider(
            "highlights",
            "the bright tones: down brings detail back, up brightens them",
        ),
        slider(
            "shadows",
            "the dark tones: up opens them, down deepens them",
        ),
        slider(
            "whites",
            "the white point: up clips the brightest tones sooner, down holds white back",
        ),
        slider(
            "blacks",
            "the black point: down deepens the darkest tones, up fades black to gray",
        ),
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
    example: "glitchrx --lighting highlights=-40,shadows=30 photo.jpg",
    build,
};

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    let share = |name| p.int(name) as f64 / 100.0;
    let tone = Tone {
        highlights: share("highlights"),
        shadows: share("shadows"),
        whites: share("whites"),
        blacks: share("blacks"),
    };
    // Nothing set: no curve at all, so the picture passes through untouched.
    let curve: Option<super::adjust::ToneFn> = if tone.is_identity() {
        None
    } else {
        Some(Box::new(move |v| tone.at(v / 255.0)))
    };
    Ok(Box::new(Lighting {
        curve: ToneCurves::new(curve, [None, None, None]),
    }))
}

struct Lighting {
    curve: ToneCurves,
}

impl Effect for Lighting {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        self.curve.run(w)
    }

    fn sixteen(&self) -> bool {
        true
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        self.curve.run16(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    fn ran(settings: &str) -> Vec<u8> {
        let mut b: Vec<u8> = (0..=254).collect(); // 85 pixels
        run(make(&INFO, settings).as_ref(), &mut b, 85, Encoding::U8);
        b
    }

    #[test]
    fn nothing_set_changes_nothing() {
        assert_eq!(ran(""), (0..=254).collect::<Vec<u8>>());
    }

    #[test]
    fn each_slider_moves_its_own_tones() {
        let shadows = ran("shadows=50");
        assert_eq!(shadows[0], 0, "black stays");
        assert!(shadows[40] > 40);
        assert_eq!(shadows[200], 200);
        let highlights = ran("highlights=-50");
        assert!(highlights[200] < 200);
        assert_eq!(highlights[40], 40);
        assert!(ran("whites=-50")[254] < 254);
        assert!(ran("blacks=50")[0] > 0);
    }

    /// The same bytes as photoRx's own step, which is the point of sharing.
    #[test]
    fn as_photorx_makes_it() {
        let given: std::collections::BTreeMap<String, String> = [
            ("highlights", "-40"),
            ("shadows", "30"),
            ("whites", "12"),
            ("blacks", "-8"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let mut theirs: Vec<u8> = (0..=254).collect();
        rx_develop::prepare("lighting", &given)
            .unwrap()
            .apply(&mut theirs, 85, 1, 1.0);
        assert_eq!(ran("highlights=-40,shadows=30,whites=12,blacks=-8"), theirs);
    }
}
