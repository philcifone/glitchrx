//! `channelmixer`: red, green and blue each made anew from a mix of all three.
//!
//! The math is photoRx's (`rx-develop`'s `mixer.rs`), at the same tag as
//! Lighting's and for the same reason: a photo mixed in one app looks the same
//! in the other. It works in linear light, on basic operations only. A newer
//! tag may change the picture: the golden hashes say so, and then `version`
//! goes up.
//!
//! **Tabs:** the channel being made, each with a slider for what goes into it
//! (`blue_green`: the green that goes into the blue).

use std::collections::BTreeMap;

use rayon::prelude::*;
use rx_develop::Prepared;

use super::{BLOCK, Effect, EffectInfo, Group, PlacementDefaults, Tabs, Window};
use crate::error::{Error, Result};
use crate::params::{Kind, ParamSpec, Params};
use crate::rng::Rng;

pub static TABS: Tabs = Tabs {
    names: &["red", "green", "blue"],
    master: None,
    params: &["red", "green", "blue"],
    multi: false,
};

const fn share(name: &'static str, default: &'static str, help: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        kind: Kind::Int {
            min: -150,
            max: 150,
        },
        default,
        help,
    }
}

/// The nine shares, in the order rx-develop has them.
const SHARES: [ParamSpec; 9] = [
    share("red_red", "100", "red: how much of the photo's red goes in"),
    share(
        "red_green",
        "0",
        "red: how much of the photo's green goes in",
    ),
    share("red_blue", "0", "red: how much of the photo's blue goes in"),
    share(
        "green_red",
        "0",
        "green: how much of the photo's red goes in",
    ),
    share(
        "green_green",
        "100",
        "green: how much of the photo's green goes in",
    ),
    share(
        "green_blue",
        "0",
        "green: how much of the photo's blue goes in",
    ),
    share("blue_red", "0", "blue: how much of the photo's red goes in"),
    share(
        "blue_green",
        "0",
        "blue: how much of the photo's green goes in",
    ),
    share(
        "blue_blue",
        "100",
        "blue: how much of the photo's blue goes in",
    ),
];

pub static INFO: EffectInfo = EffectInfo {
    id: "channelmixer",
    group: Group::Adjust,
    version: 1,
    upgrades: &[],
    audacity: "none (an adjustment)",
    summary: "Make red, green and blue anew, each from a mix of all three.",
    details: "Each tab is a channel being made, and its sliders say how much of the photo's red, \
              green and blue go into it, in percent. Red made of 100 red and nothing else is the \
              photo as it is. Every color moves together, so strong changes still look of a \
              piece: in Blue, trade some of the blue for green to turn blue skies teal; in Red, \
              add green for warmer foliage. With `grays` on keep, whites, grays and blacks stay \
              as they are; on free, shares that do not add up to 100 tint the whole photo. \
              photoRx has the same step, with the same result.",
    params: &[
        SHARES[0],
        SHARES[1],
        SHARES[2],
        SHARES[3],
        SHARES[4],
        SHARES[5],
        SHARES[6],
        SHARES[7],
        SHARES[8],
        ParamSpec {
            name: "grays",
            kind: Kind::Choice(&["keep", "free"]),
            default: "keep",
            help: "keep: grays stay gray; free: shares that do not add up to 100 tint the photo",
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
    example: "glitchrx --channelmixer blue_green=40,blue_blue=60 photo.jpg",
    build,
};

fn build(p: &Params) -> Result<Box<dyn Effect>> {
    let mut given: BTreeMap<String, String> = SHARES
        .iter()
        .map(|s| (s.name.to_string(), p.int(s.name).to_string()))
        .collect();
    given.insert("grays".into(), p.choice("grays").to_string());
    let mixer = rx_develop::prepare("channelmixer", &given)
        .map_err(|e| Error::Recipe(format!("channelmixer: {}", e.0)))?;
    Ok(Box::new(ChannelMixer { mixer }))
}

struct ChannelMixer {
    mixer: Prepared,
}

impl ChannelMixer {
    /// A block of pixels at a time, on every core: each pixel is made from
    /// itself alone, so how they are cut does not matter.
    fn mix<S: rx_develop::Sample>(&self, w: &mut Window<'_, S>) -> Result<()> {
        // Nothing traded: the picture passes through untouched.
        if self.mixer.is_identity() {
            return Ok(());
        }
        let cancel = w.cancel;
        w.bytes.par_chunks_mut(BLOCK * 3).try_for_each(|block| {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let pixels = block.len() / 3;
            self.mixer.apply(block, pixels, 1, 1.0);
            Ok(())
        })
    }
}

impl Effect for ChannelMixer {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        self.mix(w)
    }

    fn sixteen(&self) -> bool {
        true
    }

    fn run16(&self, w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        self.mix(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    fn ran(settings: &str, px: &[u8]) -> Vec<u8> {
        let mut b = px.to_vec();
        run(
            make(&INFO, settings).as_ref(),
            &mut b,
            px.len() / 3,
            Encoding::U8,
        );
        b
    }

    #[test]
    fn untouched_it_changes_nothing() {
        let all: Vec<u8> = (0..=254).collect();
        assert_eq!(ran("", &all), all);
        assert_eq!(ran("grays=free", &all), all);
    }

    #[test]
    fn grays_stay_on_keep_and_take_a_tint_on_free() {
        let gray = [128, 128, 128];
        assert_eq!(ran("blue_green=40", &gray), gray);
        let tinted = ran("blue_green=40,grays=free", &gray);
        assert!(tinted[2] > 128, "{tinted:?}");
        assert_eq!(tinted[..2], [128, 128]);
    }

    /// The same bytes as photoRx's own step, which is the point of sharing.
    #[test]
    fn as_photorx_makes_it() {
        let given: BTreeMap<String, String> =
            [("blue_green", "40"), ("red_blue", "-30"), ("grays", "free")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into();
        let mut theirs: Vec<u8> = (0..=254).collect();
        let ours = ran("blue_green=40,red_blue=-30,grays=free", &theirs.clone());
        rx_develop::prepare("channelmixer", &given)
            .unwrap()
            .apply(&mut theirs, 85, 1, 1.0);
        assert_eq!(ours, theirs);
    }
}
