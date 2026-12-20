//! `levels`: black point, white point and gamma, as in Photoshop's Levels.
//!
//! **Tabs** (version 3): the RGB levels (`black`, `white`, `gamma`,
//! `out_black`, `out_white`) and a set of their own for each of red, green
//! and blue (`red_black`, ...), applied in that order.

use super::adjust::{CHANNEL_TABS, ToneCurves, ToneFn};
use super::{Effect, EffectInfo, Group, IntoTabs, PlacementDefaults, Tabs, Upgrade, Window};
use crate::dsp::pow;
use crate::error::{Error, Result};
use crate::params::{Kind, ParamSpec, Params};
use crate::rng::Rng;

/// RGB, then a tab for each color.
pub static TABS: Tabs = Tabs {
    names: CHANNEL_TABS,
    master: Some("rgb"),
    params: &["black", "white", "gamma", "out_black", "out_white"],
    multi: false,
};

/// One tab's five settings, under the names given; `$label` starts the
/// help line.
macro_rules! tab {
    ($black:expr, $white:expr, $gamma:expr, $ob:expr, $ow:expr, $label:literal) => {
        [
            ParamSpec {
                name: $black,
                kind: Kind::Int { min: 0, max: 254 },
                default: "0",
                help: concat!(
                    $label,
                    "input black point: this value and below become out_black"
                ),
            },
            ParamSpec {
                name: $white,
                kind: Kind::Int { min: 1, max: 255 },
                default: "255",
                help: concat!(
                    $label,
                    "input white point: this value and above become out_white"
                ),
            },
            ParamSpec {
                name: $gamma,
                kind: Kind::Float {
                    min: 0.1,
                    max: 10.0,
                },
                default: "1",
                help: concat!($label, "midtones: above 1 lighter, below 1 darker"),
            },
            ParamSpec {
                name: $ob,
                kind: Kind::Int { min: 0, max: 255 },
                default: "0",
                help: concat!($label, "darkest output value"),
            },
            ParamSpec {
                name: $ow,
                kind: Kind::Int { min: 0, max: 255 },
                default: "255",
                help: concat!($label, "lightest output value (below out_black inverts)"),
            },
        ]
    };
    ($t:literal, $label:literal) => {
        tab!(
            concat!($t, "_black"),
            concat!($t, "_white"),
            concat!($t, "_gamma"),
            concat!($t, "_out_black"),
            concat!($t, "_out_white"),
            $label
        )
    };
}

const RGB: [ParamSpec; 5] = tab!("black", "white", "gamma", "out_black", "out_white", "");
const RED: [ParamSpec; 5] = tab!("red", "Red: ");
const GREEN: [ParamSpec; 5] = tab!("green", "Green: ");
const BLUE: [ParamSpec; 5] = tab!("blue", "Blue: ");

pub static INFO: EffectInfo = EffectInfo {
    id: "levels",
    group: Group::Adjust,
    version: 3,
    upgrades: &[
        // Version 1 started with a visible change; adjustments now start
        // neutral (D-58).
        Upgrade {
            to: 2,
            fill: &[("black", "12"), ("white", "240")],
            into_tabs: None,
        },
        // Version 3: levels of its own for each channel tab.
        Upgrade {
            to: 3,
            fill: &[],
            into_tabs: Some(IntoTabs {
                by: "channel",
                default: "rgb",
            }),
        },
    ],
    audacity: "none (an adjustment)",
    summary: "Set the black point, white point and midtone gamma.",
    details: "Input values at or below `black` become `out_black`, at or above `white` \
              become `out_white`, and the range between is stretched to fit. `gamma` \
              bends the middle: above 1 lightens the midtones, below 1 darkens them. \
              Each color has levels of its own as well (`red_black`, `blue_gamma`, ...), \
              applied after them, which shifts the color balance.",
    params: &[
        RGB[0], RGB[1], RGB[2], RGB[3], RGB[4], RED[0], RED[1], RED[2], RED[3], RED[4], GREEN[0],
        GREEN[1], GREEN[2], GREEN[3], GREEN[4], BLUE[0], BLUE[1], BLUE[2], BLUE[3], BLUE[4],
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
    example: "glitchrx --levels black=20,white=230,gamma=1.2,blue_out_black=16 photo.jpg",
    build,
};

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    // A tab's levels as a function, or none when they change nothing.
    let tab = |tab: &str| -> Result<Option<ToneFn>> {
        let int = |n| p.int(&TABS.param(tab, n));
        let (black, white) = (int("black") as f64, int("white") as f64);
        let (ob, ow) = (int("out_black"), int("out_white"));
        let gamma = p.float(&TABS.param(tab, "gamma"));
        if white <= black {
            let name = |n| TABS.param(tab, n);
            return Err(Error::param(
                "levels",
                format!(
                    "{} ({white}) must be above {} ({black})",
                    name("white"),
                    name("black")
                ),
            ));
        }
        if black == 0.0 && white == 255.0 && gamma == 1.0 && ob == 0 && ow == 255 {
            return Ok(None);
        }
        let (out_black, out_white) = (ob as f64 / 255.0, ow as f64 / 255.0);
        let inv_gamma = 1.0 / gamma;
        // Measured in whole input steps, so a value half way between the
        // points divides exactly to 0.5 (rather than via 1/255 rounding).
        Ok(Some(Box::new(move |v| {
            let t = ((v - black) / (white - black)).clamp(0.0, 1.0);
            out_black + pow(t, inv_gamma) * (out_white - out_black)
        })))
    };
    Ok(Box::new(Levels {
        curve: ToneCurves::new(tab("rgb")?, [tab("red")?, tab("green")?, tab("blue")?]),
    }))
}

struct Levels {
    curve: ToneCurves,
}

impl Effect for Levels {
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

    #[test]
    fn stretches_between_the_points() {
        let e = make(&INFO, "black=50,white=150");
        let mut b = vec![0, 50, 100, 150, 200, 255];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, vec![0, 0, 128, 255, 255, 255]);
    }

    #[test]
    fn gamma_lightens_the_middle_and_keeps_the_ends() {
        let e = make(&INFO, "black=0,white=255,gamma=2");
        let mut b = vec![0, 64, 128, 192, 255, 255];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        // (128/255)^(1/2) * 255 = 180.7
        assert_eq!(b, vec![0, 128, 181, 221, 255, 255]);
    }

    #[test]
    fn one_channel_and_the_output_range() {
        let e = make(&INFO, "green_out_black=100,green_out_white=200");
        let mut b = vec![0, 0, 0, 255, 255, 255];
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, vec![0, 100, 0, 255, 200, 255]);
    }

    #[test]
    fn white_must_be_above_black() {
        let given = crate::params::parse_list("levels", "black=100,white=100").unwrap();
        let p = Params::new("levels", &INFO.all_params(), &given).unwrap();
        assert!((INFO.build)(&p).is_err());
    }

    #[test]
    fn each_colors_levels_after_the_rgb_ones() {
        let e = make(&INFO, "black=50,white=150,blue_out_white=100");
        let mut b = vec![0, 100, 200];
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, vec![0, 128, 100]);
        let given = crate::params::parse_list("levels", "red_black=100,red_white=90").unwrap();
        let p = Params::new("levels", &INFO.all_params(), &given).unwrap();
        let err = (INFO.build)(&p).err().unwrap().to_string();
        assert!(
            err.contains("red_white (90) must be above red_black (100)"),
            "{err}"
        );
    }

    #[test]
    fn an_old_step_moves_into_its_channels_tab() {
        assert_eq!(
            upgraded(&INFO, "channel=green,black=5,gamma=1.3", 2),
            ["green_black=5", "green_gamma=1.3"]
        );
        assert_eq!(upgraded(&INFO, "", 1), ["black=12", "white=240"]);
        assert_eq!(
            upgraded(&INFO, "channel=red", 1),
            ["red_black=12", "red_white=240"]
        );
    }
}
