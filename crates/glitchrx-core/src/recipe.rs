//! Recipes: an ordered list of effect steps with parameters and seeds.
//!
//! A recipe is the whole description of a glitch. Applying the same recipe to
//! the same image always produces the same bytes, which is what gives the
//! GUI free undo and lets a glitch be saved, shared and replayed.
//!
//! In the app a recipe is a **setlist** and a step a **jam** (Phil's words,
//! 2026-11-27); the code keeps its own names. On disk a recipe is TOML, each
//! step a `[[jam]]` (`[[step]]` before 0.4.0, still read):
//!
//! ```toml
//! format = "glitchrx-setlist"
//! version = 8
//! encoding = "u8"     # how steps read bytes as samples; a step may override
//! channels = 1
//! layout = "bmp"      # the order the bytes are read in (0.10.0); a step may override
//! work_size = 2048    # optional: steps run on a copy this long (see below)
//! scale_back = true   # optional: and the result is enlarged to full size
//!
//! source = "IMG_1234.jpg"   # optional: the photo it was made on (a name only)
//!
//! crop_result = true # optional: the crop frames the result (see below)
//!
//! [crop]              # optional: the part of the photo kept (see below)
//! x = 0.1             # left edge, share of the width
//! y = 0.0
//! w = 0.8             # share of the width
//! h = 1.0
//!
//! [[jam]]
//! effect = "echo"
//! effect_version = 1
//! seed = 81723
//! encoding = "ulaw"   # this step only
//! opacity = 0.8       # blend the result over the step's input
//! delay = "0.33rows"
//! decay = 0.5
//!
//! [jam.mask]         # optional: where the result shows (see `mask`)
//! invert = true
//!
//! [[jam.mask.op]]
//! shape = "radial"
//! from = [0.5, 0.5]
//! to = [0.7, 0.5]
//! feather = 0.01
//! ```
//!
//! A `pull` step also holds what was drawn on it by hand, strokes and pins
//! in the order made (see `pull`):
//!
//! ```toml
//! [[jam]]
//! effect = "pull"
//! effect_version = 1
//! seed = 0
//!
//! [[jam.pull]]       # a stroke, of brush 1
//! size = 0.12
//! strength = 0.6
//! points = [0.40, 0.52, 0.43, 0.53]
//! brush = 1
//!
//! [[jam.pull]]       # a pin
//! size = 0.2
//! from = [0.5, 0.5]
//! to = [0.56, 0.47]
//! ```
//!
//! Version 3 added `opacity` and `mask`; version 4 added the canvas the
//! steps run on (`work_size`, `scale_back`); version 5 added pull strokes;
//! version 6 added pull pins, in a list of their own (`[[step.pin]]`, run
//! after the strokes); version 7 put them among the strokes, in order, and
//! added brushes; version 8 added `crop_result`; version 9 a mask's `off`;
//! version 10 a jam's own `name`; version 11 `depth = 16`; version 12 a raw's
//! `[develop]` table; version 13 pictures, sounds, layouts, groups and a
//! smush; version 14 a turned photo and tabs of their own settings; version
//! 15 named masks (`[[mask]]`), pieces to copy (`[[piece]]`) and new mask
//! parts (0.12.0); version 16 the frame's angle and tilts; version 17 named masks that
//! read the picture at the step (0.12.1); version 18 words (`[jam.text]`, and mask parts
//! made of letters: [`crate::text`]), drawn shapes (`[jam.shape]`: [`crate::shape`]) and a border (`[paper]`: [`crate::paper`]). A version 6 recipe loads
//! with its pins after its strokes, the picture it made.
//! Older recipes load unchanged (they have none of it) and are written
//! back as the oldest version that holds them, 7 or newer (`needed_version`). A build that only knows an older version
//! refuses a newer one, rather than ignore what it does not know and
//! quietly give a different picture.
//!
//! **Depth** (`depth = 16`, D-97): the steps run on 16 bits per channel
//! rather than 8. Photo steps with a 16-bit form use them; every other
//! step runs exactly as at 8 bits, on the picture rounded to 8 (see
//! `Prepared::apply`), so a setlist looks the same at either depth and
//! only gains precision. Without it a setlist is 8-bit, as every setlist
//! before version 11 is. A 16-bit photo run at 8 bits is rounded first,
//! as always; an 8-bit photo run at 16 is promoted (times 257).
//!
//! **Develop** (`[develop]`, 0.7.0, D-98): how a raw photo (RAF, CR2,
//! DNG) is developed before anything else, as photoRx's rx-raw defines
//! it: white balance, exposure, highlights and shadows, and since photoRx
//! 0.10.0 white and black points, a curve, rebuilt highlights, noise
//! reduction, sharpen, dehaze, vibrance and saturation, with the version
//! of the developing. Left out while the raw is as shot; ignored for other
//! photos. photoRx writes the same table, so a setlist moves between the
//! two apps unchanged. A version 1 table (photoRx 0.7.0 to 0.9.0, glitchRx
//! 0.7.0) is read as version 2, its Highlights' sign changed, the picture
//! the same; glitchRx 0.7.0 refuses a version 2 table with rx-raw's
//! message.
//!
//! ```toml
//! [develop]
//! version = 2
//! temperature = 4800.0   # kelvin; left out for the camera's own
//! exposure = 0.7         # stops
//! highlights = -60.0     # -100 (recovery) to 100
//! ```
//!
//! **The canvas.** Before the steps run, the picture can be shrunk so its
//! longer side is `work_size` pixels (never enlarged). Steps then run on
//! that copy: faster, and coarser glitch texture, since a pixel-level
//! effect covers more of the picture. The file is written at that size,
//! or with `scale_back`, enlarged to the original size with hard pixel
//! edges (nearest neighbour), so the coarse texture stays crisp.
//!
//! **Crop** comes first: the canvas is made from the cropped photo, so
//! the work size, the steps, their masks and positions, and `scale_back`
//! all measure against the crop, and the file is the crop's size. The
//! crop is kept as shares of the photo, which turn into whole pixels by
//! rounding (`crop_rect`).
//!
//! **Crop the result** (`crop_result = true`, D-69) instead frames the
//! finished picture: the steps run on the whole photo (shrunk to the work
//! size), exactly as without a crop, and the crop is cut from what they
//! give (after `scale_back`). The glitch then stays as it is while the
//! frame moves, and the file is the crop's size. Masks and pulls need no
//! moving: the steps see the whole photo.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::codec::Image;
use crate::collage::Piece;
use crate::effects::{self, Effect, EffectInfo, Window};
use crate::error::{Error, Result};
use crate::group::{Group, Span};
use crate::layout::Layout;
use crate::mask::{self, Area, Listed, Lists, Mask, Original};
use crate::paper::{Paper, Print};
use crate::params::{Params, Units, parse_list};
use crate::placement::{Placement, hit_rng};
use crate::raster::{Depth, Picture, Raster, Sample, Samples, to_8};
use crate::rng::derive;
use crate::samples::Encoding;
use crate::shape::Drawn;
use crate::smush::Smush;
use crate::text::Lettering;
use rayon::prelude::*;

/// Magic string identifying a recipe (setlist) file.
pub const FORMAT: &str = "glitchrx-setlist";
/// The name recipes had before 0.4.0 (the project's working name,
/// glitcharaxia). Still read; never written.
const OLD_FORMAT: &str = "glitcharaxia-recipe";
/// Written only by unreleased builds between the two; still read.
const INTERIM_FORMAT: &str = "glitchrx-recipe";
/// Recipe file format version.
pub const VERSION: u32 = 18;

/// Step keys that are not effect parameters: per-step overrides of the
/// recipe's sample format, and how strongly the result is blended in.
const ENCODING_KEY: &str = "encoding";
const CHANNELS_KEY: &str = "channels";
const LAYOUT_KEY: &str = "layout";
const OPACITY_KEY: &str = "opacity";

/// A render that can be abandoned: called between hits and between blocks
/// of samples; returning true stops the render with [`Error::Cancelled`].
pub type Cancel<'a> = &'a (dyn Fn() -> bool + Sync);

/// Never cancel.
pub const NEVER: Cancel<'static> = &|| false;

fn parse_channels(s: &str) -> Result<usize> {
    match s.trim() {
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        other => Err(Error::Recipe(format!(
            "channels must be 1 (mono), 2 (stereo) or 3 (one per color), not `{other}`"
        ))),
    }
}

/// The longest name a jam may have, in characters.
pub const MAX_NAME: usize = 60;

/// A jam's own name: some text, not too long, no control characters (it is
/// shown in one line and written into TOML).
fn check_name(n: &str) -> Result<()> {
    if n.trim().is_empty() {
        return Err(Error::Recipe("a jam's name cannot be empty".into()));
    }
    if n.chars().count() > MAX_NAME {
        return Err(Error::Recipe(format!(
            "a jam's name is at most {MAX_NAME} characters"
        )));
    }
    if n.chars().any(char::is_control) {
        return Err(Error::Recipe(
            "a jam's name cannot hold line breaks or control characters".into(),
        ));
    }
    Ok(())
}

/// A picture's file name in `[pictures]`: a plain name, found beside the
/// setlist, never a path that could reach elsewhere.
fn check_picture_name(n: &str) -> Result<()> {
    let bad = n.trim().is_empty()
        || n.len() > 255
        || n.contains(['/', '\\'])
        || n == "."
        || n == ".."
        || n.chars().any(char::is_control);
    if bad {
        return Err(Error::Recipe(format!(
            "[pictures]: `{n}` is not a plain file name"
        )));
    }
    Ok(())
}

fn parse_opacity(s: &str) -> Result<f64> {
    match s.trim().parse::<f64>() {
        Ok(v) if (0.0..=1.0).contains(&v) => Ok(v),
        _ => Err(Error::Recipe(format!(
            "opacity must be a number from 0 to 1, not `{s}`"
        ))),
    }
}

/// One effect application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StepRead")]
pub struct Step {
    pub effect: String,
    pub effect_version: u32,
    pub seed: u64,
    /// A name of the user's own for the jam (D-82; version 10). Shown in
    /// place of the effect's; changes nothing in the picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Parameters as given by the user (defaults are not written out, so a
    /// recipe stays short and readable), plus the optional `encoding` and
    /// `channels` overrides.
    #[serde(flatten, with = "param_values")]
    pub params: BTreeMap<String, String>,
    /// Where the result shows; none means everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Mask>,
    /// A `pull` step's strokes and pins, in the order made (`[[step.pull]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pull: Vec<crate::pull::Mark>,
    /// A `collage` step's pieces (0.12.0, version 15): their `[[piece]]`
    /// tables, counted from 1; none while nothing is outlined yet. See
    /// [`crate::collage`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<usize>,
    /// How the pieces' copies lie on each other: `[piece, copy]`, both
    /// counted from 1, the bottom one first. Without it, piece by piece;
    /// a copy it does not name goes on top.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<[usize; 2]>,
    /// A `text` step's words (`[step.text]`, version 18); none while
    /// nothing is typed. See [`crate::text`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Lettering>,
    /// A `shape` step's shape (`[step.shape]`, version 18); none until one
    /// is drawn. See [`crate::shape`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Drawn>,
    /// The group the jam is in (0.10.0, version 13): its `[[group]]`,
    /// counted from 1. See [`crate::group`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<usize>,
}

/// A [`Step`] as a file has it. The same fields, but `order` is two things
/// there, as a step's settings sit beside its own fields: pixelsort's
/// setting, a word (`order = "ascending"`, since 0.1), and a collage's list.
/// The value says which.
#[derive(Deserialize)]
struct StepRead {
    effect: String,
    effect_version: u32,
    seed: u64,
    #[serde(default)]
    name: Option<String>,
    #[serde(flatten, with = "param_values")]
    params: BTreeMap<String, String>,
    #[serde(default)]
    mask: Option<Mask>,
    #[serde(default)]
    pull: Vec<crate::pull::Mark>,
    #[serde(default)]
    pieces: Vec<usize>,
    #[serde(default, deserialize_with = "word_or_list")]
    order: WordOrList,
    #[serde(default)]
    text: Option<Lettering>,
    #[serde(default)]
    shape: Option<Drawn>,
    #[serde(default)]
    group: Option<usize>,
}

enum WordOrList {
    Word(String),
    List(Vec<[usize; 2]>),
}

impl Default for WordOrList {
    fn default() -> Self {
        WordOrList::List(Vec::new())
    }
}

fn word_or_list<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<WordOrList, D::Error> {
    match toml::Value::deserialize(d)? {
        toml::Value::String(word) => Ok(WordOrList::Word(word)),
        list => list
            .try_into()
            .map(WordOrList::List)
            .map_err(serde::de::Error::custom),
    }
}

impl From<StepRead> for Step {
    fn from(r: StepRead) -> Step {
        let mut params = r.params;
        let order = match r.order {
            WordOrList::List(list) => list,
            WordOrList::Word(word) => {
                params.insert("order".into(), word);
                Vec::new()
            }
        };
        Step {
            effect: r.effect,
            effect_version: r.effect_version,
            seed: r.seed,
            name: r.name,
            params,
            mask: r.mask,
            pull: r.pull,
            pieces: r.pieces,
            order,
            text: r.text,
            shape: r.shape,
            group: r.group,
        }
    }
}

/// Move an old step's values into the tab it targeted (see
/// [`effects::IntoTabs`]): `tones=shadows,red=10` becomes `shadows_red=10`,
/// and `range=reds+blues,hue=20` gives both `reds_hue` and `blues_hue` 20.
/// A target that is not one of the tabs (`all` in a set) means the master.
fn move_into_tabs(
    params: &mut BTreeMap<String, String>,
    into: effects::IntoTabs,
    tabs: &effects::Tabs,
) {
    let chosen = params
        .remove(into.by)
        .unwrap_or_else(|| into.default.to_string());
    let targets: Vec<&str> = chosen
        .split('+')
        .map(str::trim)
        .filter(|t| tabs.names.contains(t))
        .collect();
    // No tab named: the master's plain names already hold the values.
    let Some(master) = tabs.master.or(tabs.names.first().copied()) else {
        return;
    };
    let targets = if targets.is_empty() {
        vec![master]
    } else {
        targets
    };
    for p in tabs.params {
        let Some(v) = params.remove(*p) else { continue };
        for t in &targets {
            params.insert(tabs.param(t, p), v.clone());
        }
    }
}

impl Step {
    /// Build a step from an effect id and a `k=v,...` parameter list.
    pub fn new(effect: &str, params: &str, seed: u64) -> Result<Step> {
        let info = effects::lookup(effect)?;
        let step = Step {
            effect: effect.to_string(),
            effect_version: info.version,
            seed,
            name: None,
            pieces: Vec::new(),
            order: Vec::new(),
            text: None,
            shape: None,
            params: parse_list(effect, params)?,
            mask: None,
            pull: Vec::new(),
            group: None,
        };
        // Validate now, not halfway through a batch.
        step.prepare(Encoding::default(), 1)?;
        Ok(step)
    }

    /// The parameters as a `k=v,...` list (as typed on the command line).
    pub fn params_list(&self) -> String {
        self.params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// This step's encoding override, if any. A bad value is a parameter
    /// error naming the effect, like any other parameter.
    pub fn encoding(&self) -> Result<Option<Encoding>> {
        self.params
            .get(ENCODING_KEY)
            .map(|e| Encoding::parse(e).map_err(|err| self.param_error(err)))
            .transpose()
    }

    /// This step's channel-count override, if any.
    pub fn channels(&self) -> Result<Option<usize>> {
        self.params
            .get(CHANNELS_KEY)
            .map(|c| parse_channels(c).map_err(|err| self.param_error(err)))
            .transpose()
    }

    /// This step's pixel layout override, if any (see [`crate::layout`]).
    pub fn layout(&self) -> Result<Option<Layout>> {
        self.params
            .get(LAYOUT_KEY)
            .map(|l| Layout::parse(l).map_err(|err| self.param_error(err)))
            .transpose()
    }

    /// How strongly the result is blended over the step's input, 0..1.
    pub fn opacity(&self) -> Result<f64> {
        self.params
            .get(OPACITY_KEY)
            .map(|o| parse_opacity(o).map_err(|err| self.param_error(err)))
            .transpose()
            .map(|o| o.unwrap_or(1.0))
    }

    fn param_error(&self, err: Error) -> Error {
        let msg = match err {
            Error::Recipe(m) => m,
            other => other.to_string(),
        };
        Error::Param {
            effect: self.effect.clone(),
            msg,
        }
    }

    /// Bring a step saved with an older effect version up to date, where
    /// the effect knows how (D-56): parameters whose default moved are
    /// written in with their old value, so the step makes the same
    /// picture. Unknown effects and unreachable versions are left for
    /// `prepare` to refuse.
    pub fn upgrade(&mut self) {
        let Ok(info) = effects::lookup(&self.effect) else {
            return;
        };
        for up in info.upgrades {
            if self.effect_version < up.to {
                for (k, v) in up.fill {
                    self.params
                        .entry(k.to_string())
                        .or_insert_with(|| v.to_string());
                }
                if let (Some(into), Some(tabs)) = (up.into_tabs, info.tabs) {
                    move_into_tabs(&mut self.params, into, tabs);
                }
                self.effect_version = up.to;
            }
        }
    }

    /// Validate and construct the effect and its placement, with the
    /// recipe's `encoding` and `channels` unless the step overrides them.
    pub fn prepare(&self, encoding: Encoding, channels: usize) -> Result<Prepared> {
        let info = effects::lookup(&self.effect)?;
        if self.effect_version != info.version {
            return Err(Error::Recipe(format!(
                "jam `{}` was made with effect version {}, this build has version {}",
                self.effect, self.effect_version, info.version
            )));
        }
        let encoding = self.encoding()?.unwrap_or(encoding);
        let channels = self.channels()?.unwrap_or(channels);
        let opacity = self.opacity()?;
        // The recipe's layout is set by `Recipe::prepare_all`.
        let layout = self.layout()?.unwrap_or_default();
        if let Some(m) = &self.mask {
            m.validate().map_err(|err| self.param_error(err))?;
        }
        let mut given = self.params.clone();
        given.remove(ENCODING_KEY);
        given.remove(CHANNELS_KEY);
        given.remove(LAYOUT_KEY);
        given.remove(OPACITY_KEY);
        let is_pull = info.id == crate::pull::INFO.id;
        let has_pieces = !self.pieces.is_empty() || !self.order.is_empty();
        if has_pieces && info.id != crate::collage::ID {
            return Err(self.param_error(Error::Recipe("only a collage jam has pieces".into())));
        }
        if let Some(t) = &self.text {
            if info.id != crate::text::ID {
                return Err(self.param_error(Error::Recipe("only a text jam has words".into())));
            }
            t.text.validate().map_err(|err| self.param_error(err))?;
        }
        if let Some(d) = &self.shape {
            if info.id != crate::shape::ID {
                return Err(self.param_error(Error::Recipe("only a shape jam has a shape".into())));
            }
            d.validate().map_err(|err| self.param_error(err))?;
        }
        if is_pull {
            // Placement is not among its parameters, so `hits=` and the
            // like are refused as unknown below.
            crate::pull::validate_marks(&self.pull).map_err(|err| self.param_error(err))?;
        } else if !self.pull.is_empty() {
            return Err(
                self.param_error(Error::Recipe("only a pull jam has strokes and pins".into()))
            );
        }
        let params = Params::new(info.id, &info.all_params(), &given)?;
        let effect = (info.build)(&params)?;
        let pull = is_pull.then(|| crate::pull::Pull::new(&params, &self.pull));
        // A pull covers the whole raster; its placement is never used for
        // windows, but every step has one.
        let placement = if info.strokes {
            Placement::from_params(&Params::new(
                info.id,
                &info.placement_params(),
                &BTreeMap::new(),
            )?)
        } else {
            Placement::from_params(&params)
        };
        Ok(Prepared {
            info,
            effect,
            placement,
            seed: self.seed,
            encoding,
            channels,
            layout,
            opacity,
            // A mask switched off is kept in the recipe but not used.
            mask: self.mask.clone().filter(|m| !m.off),
            pull,
            collage: None,
            text: self.text.clone(),
            shape: self.shape.clone(),
            original: None,
            pictures: crate::picture::Pictures::default(),
            sounds: crate::sound::Sounds::default(),
        })
    }
}

/// A step that has been validated and is ready to run.
pub struct Prepared {
    pub info: &'static EffectInfo,
    pub effect: Box<dyn Effect>,
    pub placement: Placement,
    pub seed: u64,
    pub encoding: Encoding,
    pub channels: usize,
    /// The order the jam reads the bytes in (0.10.0); used only by jams
    /// that read samples.
    pub layout: Layout,
    /// Blend of the result over the step's input (1 = all of it).
    pub opacity: f64,
    pub mask: Option<Mask>,
    /// A pull step's strokes, ready to run on the whole raster.
    pub pull: Option<crate::pull::Pull>,
    /// A collage step's pieces, looked up by [`Recipe::prepare_all`]; none
    /// for one with nothing outlined yet, which changes nothing.
    pub collage: Option<crate::collage::Collage>,
    /// A text step's words; none for one with nothing typed yet.
    pub text: Option<Lettering>,
    /// The shape a `shape` jam draws.
    pub shape: Option<Drawn>,
    /// The original photo, for a mask or a piece that reads it: given by
    /// whoever has the canvas ([`give_original`]).
    pub original: Option<Arc<Original>>,
    /// The pictures this step may use (the setlist's, see
    /// [`Recipe::loaded`]); empty for a step prepared on its own.
    pub pictures: crate::picture::Pictures,
    /// The sounds this step may use (see [`Recipe::loaded_sounds`]).
    pub sounds: crate::sound::Sounds,
}

impl Prepared {
    /// True if the result is blended over the input rather than kept whole.
    pub fn blends(&self) -> bool {
        self.mask.is_some() || self.opacity < 1.0
    }

    /// Bytes per frame (one sample for each channel). Pixel effects work on
    /// whole pixels, so for them a frame is one pixel, and windows (which
    /// are whole frames from the start of the raster) cover whole pixels.
    pub fn frame(&self) -> usize {
        if self.info.group.on_pixels() || self.effect.on_pixels() {
            3
        } else {
            self.encoding.width() * self.channels
        }
    }

    /// Apply this step to raster samples measured by `units`, then blend
    /// the result over the input through the mask and opacity, if any.
    ///
    /// Bytes as always, or 16-bit samples (D-97): a photo step with a
    /// 16-bit form works on them; any other step works, exactly as at 8
    /// bits, on the picture rounded to 8 bits, and a channel it changed
    /// takes its new value (times 257) while one it left alone keeps its
    /// 16 bits. So a run of glitches gives, rounded, what it gives at 8.
    pub fn apply<S: Sample>(
        &self,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        self.apply_heard(bytes, units, cancel, &mut None)
    }

    /// [`Prepared::apply`], keeping in `heard` a short stretch of the stream
    /// as the effect read it and as it wrote it (two small copies). `None`
    /// is left for a jam that reads no stream of bytes: a pull, or a photo
    /// step at 16 bits.
    pub fn apply_heard<S: Sample>(
        &self,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
        heard: &mut Option<Heard>,
    ) -> Result<()> {
        if self.info.id == crate::collage::ID {
            return self.apply_collage(bytes, units, cancel);
        }
        if self.info.id == crate::text::ID {
            let Some(t) = &self.text else { return Ok(()) };
            return self.lay_on(bytes, units, cancel, |bytes, area| t.draw(bytes, area));
        }
        if self.info.id == crate::shape::ID {
            let Some(d) = &self.shape else { return Ok(()) };
            return self.lay_on(bytes, units, cancel, |bytes, area| d.draw(bytes, area));
        }
        match S::view(bytes) {
            Samples::Eight(b) => self.apply8(b, units, cancel, heard),
            Samples::Sixteen(w) => self.apply16(w, units, cancel, heard),
        }
    }

    /// A collage: copies pixels, so it keeps either depth as it is.
    fn apply_collage<S: Sample>(
        &self,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        let Some(c) = &self.collage else {
            return Ok(());
        };
        let before = bytes.to_vec();
        let all = mask::Area::whole(units.width, units.height);
        c.draw(bytes, &all, &before, &all, self.original.as_deref(), cancel)?;
        if self.blends() {
            self.blend(&before, bytes, units, cancel)?;
        }
        Ok(())
    }

    /// Words or a shape: color laid over the picture, at either depth.
    fn lay_on<S: Sample>(
        &self,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
        draw: impl FnOnce(&mut [S], &Area),
    ) -> Result<()> {
        let before = self.blends().then(|| bytes.to_vec());
        draw(bytes, &Area::whole(units.width, units.height));
        match before {
            Some(before) => self.blend(&before, bytes, units, cancel),
            None => Ok(()),
        }
    }

    /// Blend the result over the step's input through the mask and opacity.
    fn blend<S: Sample>(
        &self,
        before: &[S],
        after: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        let coverage = match &self.mask {
            Some(m) => Some(m.for_step(
                units.width,
                units.height,
                before,
                self.original.as_deref(),
                cancel,
            )?),
            None => None,
        };
        mask::composite_at(
            before,
            after,
            coverage.as_deref().map(|m| m.as_slice()),
            self.opacity,
        );
        Ok(())
    }

    /// True if the mask or the piece reads the original photo, so
    /// [`Prepared::original`] must be given.
    pub fn reads_original(&self) -> bool {
        self.mask.as_ref().is_some_and(Mask::reads_original)
            || self.collage.as_ref().is_some_and(|c| c.reads_original())
    }

    /// True if this step runs on 16-bit samples itself (see `apply`).
    pub fn sixteen(&self) -> bool {
        self.pull.is_none()
            && (self.info.group.on_pixels() || self.effect.on_pixels())
            && self.effect.sixteen()
    }

    fn apply16(
        &self,
        wide: &mut [u16],
        units: &Units,
        cancel: Cancel<'_>,
        heard: &mut Option<Heard>,
    ) -> Result<()> {
        if !self.sixteen() {
            let before = to_8(wide);
            let mut view = before.clone();
            self.apply8(&mut view, units, cancel, heard)?;
            wide.par_iter_mut()
                .zip(view.par_iter().zip(&before))
                .for_each(|(w, (&v, &b))| {
                    if v != b {
                        *w = u16::from_8(v);
                    }
                });
            return Ok(());
        }
        if !self.blends() {
            return self.run16(wide, units, cancel);
        }
        let before = wide.to_vec();
        self.run16(wide, units, cancel)?;
        self.blend(&before, wide, units, cancel)
    }

    /// The effect alone on 16-bit samples, window by window; the windows
    /// are those of the 8-bit picture (the same places).
    fn run16(&self, wide: &mut [u16], units: &Units, cancel: Cancel<'_>) -> Result<()> {
        assert_eq!(
            wide.len(),
            units.len(),
            "raster measured as {}x{}",
            units.width,
            units.height
        );
        let windows = self.placement.windows(units, self.frame(), self.seed);
        for (h, w) in windows.into_iter().enumerate() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let start = w.start;
            let mut win = Window {
                bytes: &mut wide[w],
                start,
                encoding: self.encoding,
                channels: self.channels,
                units,
                cancel,
            };
            self.effect.run16(&mut win, &mut hit_rng(self.seed, h))?;
        }
        Ok(())
    }

    fn apply8(
        &self,
        bytes: &mut [u8],
        units: &Units,
        cancel: Cancel<'_>,
        heard: &mut Option<Heard>,
    ) -> Result<()> {
        if !self.blends() {
            return self.run(bytes, units, cancel, heard);
        }
        let before = bytes.to_vec();
        self.run(bytes, units, cancel, heard)?;
        self.blend(&before, bytes, units, cancel)
    }

    /// The effect alone, window by window (a pull: the whole raster).
    fn run(
        &self,
        bytes: &mut [u8],
        units: &Units,
        cancel: Cancel<'_>,
        heard: &mut Option<Heard>,
    ) -> Result<()> {
        if let Some(p) = &self.pull {
            return p.apply(bytes, units, cancel);
        }
        assert_eq!(
            bytes.len(),
            units.len(),
            "raster of {} bytes measured as {}x{}",
            bytes.len(),
            units.width,
            units.height
        );
        // A second picture (0.10.0), fitted to this canvas: each window
        // sees the same stretch of it as of the canvas. A jam whose picture
        // is not loaded runs without it, which leaves its windows as they
        // are (see `Recipe::missing_pictures`).
        let picture = self
            .effect
            .picture()
            .and_then(|(id, how)| self.pictures.fitted(id, units.width, units.height, how));
        let windows = self.placement.windows(units, self.frame(), self.seed);
        let layout = self.sample_layout();
        if layout.is_normal() {
            let picture = self.sound_stream(units.len(), units.full_len()).or(picture);
            return self.run_windows(
                bytes,
                picture.as_deref().map(|p| &p[..]),
                windows,
                units,
                cancel,
                heard,
            );
        }
        // Another pixel layout (0.10.0): the jam runs on the raster laid
        // out as that file would hold it, its windows the same share of
        // the stream as of the raster, and the bytes go back after.
        let (w, h) = (units.width, units.height);
        let palette = layout
            .palette()
            .then(|| crate::layout::Palette::ordered(bytes, !layout.unsorted()));
        let mut stream = layout.forward(bytes, w, h, palette.as_ref());
        let full = layout.stream_len(units.full_width, units.full_height);
        let other = match self.sound_stream(stream.len(), full) {
            Some(s) => Some(s),
            None => {
                picture.map(|p| std::sync::Arc::new(layout.forward(&p, w, h, palette.as_ref())))
            }
        };
        let frame = self.frame();
        let windows = windows
            .into_iter()
            .filter_map(|r| {
                crate::layout::map_window(r.start, r.end, units.len(), stream.len(), frame)
                    .map(|(a, b)| a..b)
            })
            .collect();
        let laid = layout.units(units);
        self.run_windows(
            &mut stream,
            other.as_deref().map(|p| &p[..]),
            windows,
            &laid,
            cancel,
            heard,
        )?;
        layout.back(&stream, bytes, w, h, palette.as_ref());
        Ok(())
    }

    /// The layout this jam reads in: none for pixel effects, which work on
    /// whole pixels in their places.
    fn sample_layout(&self) -> Layout {
        if self.info.group.on_pixels() || self.effect.on_pixels() {
            Layout::Normal
        } else {
            self.layout
        }
    }

    /// A sound (0.10.0) in the picture's place, laid along a stream of
    /// `len` bytes (`full` at full size) in this jam's encoding (see
    /// `sound::lay`); none when the jam has none, or it is not loaded.
    fn sound_stream(&self, len: usize, full: usize) -> Option<std::sync::Arc<Vec<u8>>> {
        let (id, reach, start) = self.effect.sound()?;
        let s = self.sounds.get(id)?;
        // Seconds to a sample: basic operations only.
        let at = (start.max(0.0) * s.rate as f64) as usize;
        Some(std::sync::Arc::new(crate::sound::lay_stream(
            s,
            len,
            full,
            self.encoding,
            self.channels,
            reach,
            at,
        )))
    }

    /// Run the effect on each window of `bytes`, with the same stretch of
    /// the second input, if any.
    fn run_windows(
        &self,
        bytes: &mut [u8],
        picture: Option<&[u8]>,
        windows: Vec<std::ops::Range<usize>>,
        units: &Units,
        cancel: Cancel<'_>,
        heard: &mut Option<Heard>,
    ) -> Result<()> {
        let (count, len) = (windows.len(), bytes.len());
        for (h, w) in windows.into_iter().enumerate() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let start = w.start;
            // Listen in at the middle of the middle window.
            let tap = (h == count / 2 && !w.is_empty()).then(|| {
                let frame = self.frame();
                let from = w.start + w.len() / 2 / frame * frame;
                let to = (from + HEARD_LOOK / frame * frame).min(w.end);
                let (at, step) = self.trace_at(&w, units);
                let was = self.traced(bytes, at, w.end, step);
                (from..to, bytes[from..to].to_vec(), at, step, was)
            });
            let end = w.end;
            let other = picture.map(|p| &p[w.clone()]);
            let mut win = Window {
                bytes: &mut bytes[w],
                start,
                encoding: self.encoding,
                channels: self.channels,
                units,
                cancel,
            };
            let rng = &mut hit_rng(self.seed, h);
            match other {
                Some(p) => self.effect.run_with(&mut win, p, rng)?,
                None => self.effect.run(&mut win, rng)?,
            }
            if let Some((at, before, from, step, was)) = tap {
                let now = self.traced(bytes, from, end, step);
                let trace = Trace {
                    at: from,
                    step,
                    before: was,
                    after: now,
                };
                *heard =
                    Some(self.heard(before, &bytes[at.clone()], at.start, len, (h, count), trace));
            }
        }
        Ok(())
    }

    /// Where a [`Trace`] of window `w` starts, and how many frames apart its
    /// samples are: the middle half of the row in the window's middle, so a
    /// small preview and the full picture show the same part of the photo.
    fn trace_at(&self, w: &std::ops::Range<usize>, units: &Units) -> (usize, usize) {
        let frame = self.frame();
        let row = (units.width * 3).max(1);
        let middle = (w.start + w.len() / 2) / row * row + row / 4;
        // Near the window's end, step back to keep the full length.
        let last = w.end.saturating_sub(row / 2).max(w.start);
        let from = w.start + (middle.clamp(w.start, last) - w.start) / frame * frame;
        // One more than a multiple of three, so a mono stream's samples still
        // take turns between red, green and blue, as neighbors do.
        let apart = row / 2 / frame / TRACE_FRAMES;
        (from, apart / 3 * 3 + 1)
    }

    /// Every `step`th frame of the stream from `from`, up to `end`.
    fn traced(&self, bytes: &[u8], from: usize, end: usize, step: usize) -> Vec<u8> {
        let frame = self.frame();
        bytes[from..end]
            .chunks_exact(frame)
            .step_by(step)
            .take(TRACE_FRAMES)
            .flatten()
            .copied()
            .collect()
    }

    /// The part of the stretch listened to that is worth keeping: from its
    /// first frame that changed, or its start if none did.
    fn heard(
        &self,
        before: Vec<u8>,
        after: &[u8],
        at: usize,
        stream: usize,
        window: (usize, usize),
        trace: Trace,
    ) -> Heard {
        let frame = self.frame();
        let first = before.iter().zip(after).position(|(a, b)| a != b);
        let changed = first.is_some();
        let skip = first.unwrap_or(0) / frame * frame;
        let keep = HEARD_KEEP / frame * frame;
        let end = (skip + keep).min(before.len());
        // Near the end of the stretch, step back to keep a full length.
        let skip = end.saturating_sub(keep) / frame * frame;
        Heard {
            pixels: self.info.group.on_pixels() || self.effect.on_pixels(),
            encoding: self.encoding,
            channels: self.channels,
            layout: self.sample_layout(),
            window,
            stream,
            at: at + skip,
            changed,
            before: before[skip..end].to_vec(),
            after: after[skip..end].to_vec(),
            trace,
        }
    }
}

/// How many bytes of the stream are looked at for a change, and how many of
/// them are kept. Few enough to cost nothing beside a jam.
const HEARD_LOOK: usize = 4096;
const HEARD_KEEP: usize = 192;
/// How many frames a [`Trace`] has.
const TRACE_FRAMES: usize = 192;

/// The stream's shape across half a row of the picture, before and after a
/// jam: whole frames, `step` apart. Every one of them in a small preview; at
/// full size a run of neighbors would be a sliver of the photo, and flat.
#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    /// Where in the stream it starts, in bytes.
    pub at: usize,
    pub step: usize,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

/// A short stretch of the stream one jam ran on: what its effect read, and
/// what it wrote there, before any opacity or mask ([`Prepared::apply_heard`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// The effect works on whole pixels: the bytes are R, G, B, not samples.
    pub pixels: bool,
    pub encoding: Encoding,
    pub channels: usize,
    /// The order the bytes were read in.
    pub layout: Layout,
    /// Which window (hit) this is in, from 0, and how many there were.
    pub window: (usize, usize),
    /// The whole stream's length, in bytes.
    pub stream: usize,
    /// Where in the stream this starts, in bytes.
    pub at: usize,
    /// Whether the jam changed anything where it was listened to.
    pub changed: bool,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub trace: Trace,
}

fn default_channels() -> usize {
    1
}

/// A complete glitch description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub format: String,
    pub version: u32,
    /// How steps read the raster as samples, unless a step overrides it.
    #[serde(default)]
    pub encoding: Encoding,
    /// 1 (mono) or 2 (stereo), unless a step overrides it.
    #[serde(default = "default_channels")]
    pub channels: usize,
    /// The order steps read the bytes in (0.10.0, version 13), unless a
    /// step overrides it. See [`crate::layout`].
    #[serde(default, skip_serializing_if = "Layout::is_normal")]
    pub layout: Layout,
    /// Bits per channel while the steps run (D-97); 8 unless it says 16.
    #[serde(default, skip_serializing_if = "Depth::is_eight")]
    pub depth: Depth,
    /// The longest side of the canvas the steps run on, in pixels; none
    /// for the full size. See the module documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_size: Option<u32>,
    /// Enlarge the result back to the full size (nearest neighbour).
    #[serde(default, skip_serializing_if = "is_false")]
    pub scale_back: bool,
    /// The file name (no folders) of the photo the recipe was made on, so
    /// the GUI can offer to continue from it when that photo is opened
    /// again. Information only: it changes nothing in the output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The part of the photo kept, before anything else. See the module
    /// documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    /// The crop frames the finished picture rather than the photo the
    /// steps run on (D-69). Nothing without a crop.
    #[serde(default, skip_serializing_if = "is_false")]
    pub crop_result: bool,
    /// The paper the finished picture lies on (`[paper]`, version 18): a
    /// border, and shapes and words on it. None for the picture alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    /// Which way up the photo is (`[frame]`, 0.11.0, version 14): its
    /// quarter turns, applied as the photo is read, before the crop and
    /// every jam. See [`Frame`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    /// How a raw photo is developed (0.7.0, D-98); none for as shot. See
    /// the module documentation. Without the `raw` feature the table is
    /// not read (photoRx, which builds the core without it, reads it
    /// itself).
    #[cfg(feature = "raw")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub develop: Option<crate::raw::Develop>,
    /// The setlist's pictures (0.10.0, version 13): fingerprint to file
    /// name, `[pictures]`. Jams name a picture by its fingerprint; the name
    /// is where the command line looks for it, beside the setlist, and
    /// what the app shows. A picture may be here with no jam using it yet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<String, String>,
    /// The pictures themselves, decoded, for rendering: filled by whoever
    /// loads the setlist (the command line from files, the server from
    /// uploads and projects). Not part of the file.
    #[serde(skip)]
    pub loaded: crate::picture::Pictures,
    /// The setlist's sounds (0.10.0, version 13): fingerprint to file
    /// name, `[sounds]`, as `[pictures]` is for pictures. A sound is kept
    /// as a WAV of its decoded samples (see [`crate::sound`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sounds: BTreeMap<String, String>,
    /// The sounds themselves, decoded, for rendering. Not part of the file.
    #[serde(skip)]
    pub loaded_sounds: crate::sound::Sounds,
    /// The jams at the top pressed into one picture (0.10.0, version 13),
    /// `[smush]`: the jams in `steps` run on that picture instead of the
    /// canvas. See [`crate::smush`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smush: Option<Smush>,
    /// Groups of jams (0.10.0, version 13), `[[group]]`; a jam names its
    /// own with `group = N`. See [`crate::group`].
    #[serde(rename = "group", default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Masks with a name, which any jam can use (0.12.0, version 15),
    /// `[[mask]]`; a mask part names one with `shape = "mask"`, `mask = N`.
    #[serde(rename = "mask", default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<Listed>,
    /// Pieces of the photo to copy (0.12.0, version 15), `[[piece]]`. See
    /// [`crate::collage`].
    #[serde(rename = "piece", default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
    /// Written `[[jam]]`; `[[step]]` (before 0.4.0) still reads.
    #[serde(rename = "jam", alias = "step", default)]
    pub steps: Vec<Step>,
}

/// The frame (`[frame]`, 0.11.0): which way up the photo is, as a
/// camera's orientation tag says, in quarter turns clockwise. It applies
/// first, as the photo is read: the crop, the work size, every jam and
/// every mask then work on the photo the right way up, as it is shown, and
/// their positions are shares of the turned photo.
///
/// The tilts (straighten and perspective, see `tilt`) turn the photo by
/// degrees, and lean it as if the camera had pointed differently. They keep
/// its size. Left as they are they work on the finished picture, before a
/// crop of the result is cut from it, so the jams never notice; with
/// `on = "photo"` they work on the photo as soon as it is upright, and the
/// crop, the work size, the jams and the masks see the photo tilted.
///
/// The table is photoRx's, which means the finished picture always and
/// takes the table out before this crate reads a setlist. A key this
/// version does not know is refused rather than ignored.
///
/// ```toml
/// [frame]
/// turns = 1          # 0 to 3
/// angle = 3.5        # degrees, clockwise, -45 to 45
/// vertical = -20     # -100 to 100; above 0 the top widens
/// horizontal = 10    # -100 to 100; above 0 the right side widens
/// on = "photo"       # tilt the photo before the jams, not the result
/// ```
///
/// Zeros are left out, and a level frame is not written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Quarter turns, clockwise, 0 to 3.
    #[serde(default, skip_serializing_if = "is_zero_turns")]
    pub turns: u8,
    /// Straighten: degrees, clockwise, -45 to 45.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// Perspective, up and down, -100 to 100.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vertical: f64,
    /// Perspective, side to side, -100 to 100.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub horizontal: f64,
    /// What the angle and the tilts work on.
    #[serde(default, skip_serializing_if = "TiltOn::is_result")]
    pub on: TiltOn,
}

impl Frame {
    /// Nothing turned or tilted: as if there were no frame.
    pub fn is_level(&self) -> bool {
        self.turns == 0 && self.tilt().is_none()
    }

    /// The angle and the tilts, if any is set.
    pub fn tilt(&self) -> Option<Tilt> {
        let t = Tilt {
            angle: self.angle,
            vertical: self.vertical,
            horizontal: self.horizontal,
        };
        (t != Tilt::default()).then_some(t)
    }
}

/// What a tilt works on (see [`Frame`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TiltOn {
    /// The finished picture, after the jams.
    #[default]
    Result,
    /// The photo, before them.
    Photo,
}

impl TiltOn {
    fn is_result(&self) -> bool {
        *self == TiltOn::Result
    }
}

/// Straighten and perspective, as [`Frame`] has them: degrees, and tilts of
/// -100 to 100. What they do to a picture is in `tilt`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tilt {
    pub angle: f64,
    pub vertical: f64,
    pub horizontal: f64,
}

/// [`Tilt::part`], in a build that has it: `validate` refuses a recipe with
/// tilts in one that does not.
fn tilt_part<S: Sample>(t: &Tilt, r: &Raster<S>, part: (usize, usize, usize, usize)) -> Raster<S> {
    #[cfg(feature = "photo")]
    return t.part(r, part);
    #[cfg(not(feature = "photo"))]
    {
        let _ = t;
        r.crop(part.0, part.1, part.2, part.3)
    }
}

impl Tilt {
    fn check(&self) -> std::result::Result<(), String> {
        for (name, v, most) in [
            ("angle", self.angle, 45.0),
            ("vertical", self.vertical, 100.0),
            ("horizontal", self.horizontal, 100.0),
        ] {
            if !v.is_finite() || v.abs() > most {
                return Err(format!("{name} must be -{most} to {most}, not {v}"));
            }
        }
        Ok(())
    }
}

/// Everything that decides the canvas ([`Recipe::framing`]): the work size,
/// the photo's crop, its quarter turns and its tilt.
pub type Framing = (Option<u32>, Option<Crop>, u8, Option<Tilt>);

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero_turns(t: &u8) -> bool {
    *t == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A crop rectangle, as shares (0 to 1) of the photo's width and height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Crop {
    /// Whole pixels `(x, y, w, h)` in a `width` x `height` photo: each edge
    /// rounded to the nearest pixel (basic operations only, D-25), at least
    /// one pixel each way, inside the photo.
    pub fn rect(&self, width: usize, height: usize) -> (usize, usize, usize, usize) {
        let edge =
            |share: f64, n: usize| ((share * n as f64 + 0.5).floor().max(0.0) as usize).min(n);
        let span = |a: f64, len: f64, n: usize| {
            let lo = edge(a, n).min(n - 1);
            let hi = edge(a + len, n).clamp(lo + 1, n);
            (lo, hi - lo)
        };
        let (x, w) = span(self.x, self.w, width);
        let (y, h) = span(self.y, self.h, height);
        (x, y, w, h)
    }

    fn check(&self) -> std::result::Result<(), String> {
        let ok = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        // A hair of slack for shares that add up to 1 with rounding.
        let fits = |a: f64, l: f64| ok(a) && ok(l) && l > 0.0 && a + l <= 1.0 + 1e-9;
        if fits(self.x, self.w) && fits(self.y, self.h) {
            Ok(())
        } else {
            Err(format!(
                "crop must lie inside the photo (shares 0 to 1, width and height above 0): {self:?}"
            ))
        }
    }
}

/// Version 6 kept a pull step's pins in `[[step.pin]]`, run after all its
/// strokes; version 7 has one list in the order made (D-68). Moving each
/// step's pins to the end of its list gives the picture version 6 made.
fn pins_among_strokes(raw: &mut toml::Table) {
    let Some(toml::Value::Array(steps)) = raw.get_mut("step") else {
        return;
    };
    for step in steps.iter_mut().filter_map(|s| s.as_table_mut()) {
        if !matches!(step.get("pin"), Some(toml::Value::Array(_))) {
            continue; // nothing to move (anything else fails in the parse)
        }
        let Some(toml::Value::Array(pins)) = step.remove("pin") else {
            continue;
        };
        if let toml::Value::Array(marks) = step
            .entry("pull")
            .or_insert_with(|| toml::Value::Array(Vec::new()))
        {
            marks.extend(pins);
        }
    }
}

/// The smallest work size accepted: below it there is too little picture.
pub const MIN_WORK_SIZE: u32 = 64;

impl Default for Recipe {
    fn default() -> Self {
        Recipe {
            format: FORMAT.into(),
            version: VERSION,
            encoding: Encoding::default(),
            channels: 1,
            layout: Layout::Normal,
            depth: Depth::Eight,
            work_size: None,
            scale_back: false,
            source: None,
            crop: None,
            crop_result: false,
            #[cfg(feature = "raw")]
            develop: None,
            pictures: BTreeMap::new(),
            loaded: crate::picture::Pictures::default(),
            sounds: BTreeMap::new(),
            loaded_sounds: crate::sound::Sounds::default(),
            smush: None,
            paper: None,
            frame: None,
            groups: Vec::new(),
            masks: Vec::new(),
            pieces: Vec::new(),
            steps: Vec::new(),
        }
    }
}

impl Recipe {
    /// Seed for step `index` of a chain built from a master seed. Each step
    /// gets an independent seed, so adding a step never changes the others.
    pub fn step_seed(master: u64, index: usize) -> u64 {
        derive(master, index as u64)
    }

    /// Replace every step's seed with one derived from `master`.
    pub fn reseed(&mut self, master: u64) {
        for (i, s) in self.steps.iter_mut().enumerate() {
            s.seed = Self::step_seed(master, i);
        }
    }

    pub fn from_toml(text: &str) -> Result<Recipe> {
        // Check identity and version before the full parse, so an old recipe
        // gets a useful message rather than a field error.
        let mut raw: toml::Table =
            toml::from_str(text).map_err(|e| Error::Recipe(e.to_string()))?;
        if !matches!(
            raw.get("format").and_then(|v| v.as_str()),
            Some(FORMAT | OLD_FORMAT | INTERIM_FORMAT)
        ) {
            return Err(Error::Recipe(format!(
                "not a glitchRx setlist (no `format = \"{FORMAT}\"`)"
            )));
        }
        let version = raw.get("version").and_then(|v| v.as_integer());
        match version {
            Some(2..=18) => {}
            Some(1) => {
                return Err(Error::Recipe(
                    "version 1 setlists (recipes) are for the JPEG byte engine, which was retired; \
                     replay them with a build of the git tag `archive/jpeg-bytes`"
                        .into(),
                ));
            }
            Some(v) => return Err(Error::Recipe(format!("unsupported setlist version {v}"))),
            None => return Err(Error::Recipe("missing `version`".into())),
        }
        let mut r: Recipe = if version == Some(6) {
            pins_among_strokes(&mut raw);
            raw.try_into()
        } else {
            // From the text, so a mistake is reported with its line.
            toml::from_str(text)
        }
        .map_err(|e| Error::Recipe(e.to_string()))?;
        // Named masks read the original photo until 0.12.1, whatever they said.
        if version < Some(17) {
            r.masks.iter_mut().for_each(Listed::read_original);
        }
        // Older versions are subsets of this one; from here on it is current.
        r.version = VERSION;
        // Version 2's "as shot" is the same as no table, and a version 1
        // table reads as version 2. Checked first, so a table from a newer
        // developing is refused rather than dropped as "as shot".
        #[cfg(feature = "raw")]
        {
            r.develop = crate::raw::read(r.develop)?;
        }
        r.upgrade();
        r.validate()?;
        Ok(r)
    }

    /// The recipe as TOML, marked with the oldest version that holds it
    /// ([`Recipe::needed_version`]).
    pub fn to_toml(&self) -> String {
        let written = Recipe {
            version: self.needed_version(),
            ..self.clone()
        };
        toml::to_string(&written).expect("recipe serialization cannot fail")
    }

    /// The oldest version that holds everything this recipe uses, so a file
    /// that uses nothing new still opens in builds that know only the
    /// version before (a project saved on a newer build, opened on an
    /// older server). Never below 7, the version every build since Phase 8
    /// writes; version 8's `crop_result`, version 9's mask `off` (whole or one component), version 10's `name`, version 11's `depth = 16`, version 12's `[develop]`, version 13's pictures, sounds, pixel layouts, groups and smush, version 14's tabbed adjustments, version 15's named masks, pieces and new mask parts, version 16's tilts, version 17's named masks that read the picture at the step, and version 18's words, shapes and paper raise it.
    pub fn needed_version(&self) -> u32 {
        // Words, drawn shapes, or letters in a mask (0.13.0), in a smush's
        // kept jams too.
        let kept = self.smush.iter().flat_map(|s| &s.jams);
        let texts = kept.chain(&self.steps).any(|s| {
            s.effect == crate::text::ID
                || s.effect == crate::shape::ID
                || s.mask.as_ref().is_some_and(Mask::has_text)
        }) || self
            .groups
            .iter()
            .any(|g| g.mask.as_ref().is_some_and(Mask::has_text))
            || self.masks.iter().any(Listed::has_text);
        if texts || self.paper.is_some() {
            return 18;
        }
        // A named mask that reads the picture at the step (0.12.1).
        if self.masks.iter().any(Listed::reads_step) {
            return 17;
        }
        // Straighten and perspective (0.12.0).
        if self.frame.is_some_and(|f| f.tilt().is_some()) {
            return 16;
        }
        // Anything of 0.12.0's masks, in a smush's kept jams too.
        let kept = self.smush.iter().flat_map(|s| &s.jams);
        let new_masks = kept
            .chain(&self.steps)
            .any(|s| !s.pieces.is_empty() || s.mask.as_ref().is_some_and(Mask::is_new))
            || self
                .groups
                .iter()
                .any(|g| g.mask.as_ref().is_some_and(Mask::is_new))
            || !self.masks.is_empty()
            || !self.pieces.is_empty();
        if new_masks {
            return 15;
        }
        // An adjustment whose tabs keep their own values (0.11.0).
        let tabbed = self
            .steps
            .iter()
            .any(|s| effects::lookup(&s.effect).is_ok_and(|info| info.tabs.is_some()));
        // Or a turned photo (0.11.0).
        if tabbed || self.turns() != 0 {
            14
        } else if !self.pictures.is_empty()
            || !self.layout.is_normal()
            || self.steps.iter().any(|s| s.params.contains_key(LAYOUT_KEY))
            || !self.picture_ids().is_empty()
            || !self.sounds.is_empty()
            || !self.sound_ids().is_empty()
            || !self.groups.is_empty()
            || self.steps.iter().any(|s| s.group.is_some())
            || self.smush.is_some()
        {
            13
        } else if self.has_develop() {
            12
        } else if !self.depth.is_eight() {
            11
        } else if self.steps.iter().any(|s| s.name.is_some()) {
            10
        } else if self.steps.iter().any(|s| {
            s.mask
                .as_ref()
                .is_some_and(|m| m.off || m.ops.iter().any(|op| op.off))
        }) {
            9
        } else if self.result_crop().is_some() {
            8
        } else {
            7
        }
    }

    /// Whether a raw's `[develop]` table is set (always false without the
    /// `raw` feature).
    pub fn has_develop(&self) -> bool {
        #[cfg(feature = "raw")]
        {
            self.develop.is_some()
        }
        #[cfg(not(feature = "raw"))]
        {
            false
        }
    }

    /// The settings a raw develops with: the table's, or as shot by the
    /// developing of a setlist that does not say (`raw::UNRECORDED`).
    #[cfg(feature = "raw")]
    pub fn develop_settings(&self) -> crate::raw::Develop {
        self.develop.unwrap_or_else(crate::raw::unrecorded)
    }

    /// Bring every step up to its effect's current version (D-56).
    pub fn upgrade(&mut self) {
        for s in &mut self.steps {
            s.upgrade();
        }
    }

    /// Check every step (and the recipe-wide settings).
    pub fn validate(&self) -> Result<()> {
        if let Some(w) = self.work_size
            && w < MIN_WORK_SIZE
        {
            return Err(Error::Recipe(format!(
                "work_size must be at least {MIN_WORK_SIZE} pixels, not {w}"
            )));
        }
        if let Some(p) = &self.paper {
            p.validate()?;
        }
        if let Some(c) = &self.crop {
            c.check().map_err(Error::Recipe)?;
        }
        if let Some(f) = &self.frame
            && f.turns > 3
        {
            return Err(Error::Recipe(format!(
                "[frame] turns must be 0 to 3, not {}",
                f.turns
            )));
        }
        if let Some(t) = self.frame.and_then(|f| f.tilt()) {
            t.check()
                .map_err(|e| Error::Recipe(format!("[frame] {e}")))?;
            // Never a setlist half run: a build without the warp says so.
            if cfg!(not(feature = "photo")) {
                return Err(Error::Recipe(
                    "[frame]: this build cannot straighten or tilt".into(),
                ));
            }
        }
        #[cfg(feature = "raw")]
        if let Some(d) = &self.develop {
            d.check()
                .map_err(|e| Error::Recipe(format!("[develop]: {e}")))?;
        }
        for (id, name) in &self.sounds {
            if !crate::picture::is_id(id) {
                return Err(Error::Recipe(format!(
                    "[sounds]: `{id}` is not a sound's fingerprint"
                )));
            }
            check_picture_name(name)?;
        }
        for (id, name) in &self.pictures {
            if !crate::picture::is_id(id) {
                return Err(Error::Recipe(format!(
                    "[pictures]: `{id}` is not a picture's fingerprint"
                )));
            }
            check_picture_name(name)?;
        }
        for m in &self.masks {
            check_name(&m.name)?;
        }
        self.lists().check()?;
        self.check_groups()?;
        if let Some(smush) = &self.smush {
            smush.check()?;
            // The kept jams never run while smushed, but must be sound to
            // unsmush.
            self.unsmushed().prepare_all()?;
        }
        self.prepare_all().map(|_| ())
    }

    /// The setlist with a smush's kept jams back on top (see
    /// [`crate::smush`]): what Unsmush gives, and what a setlist file
    /// saves, since it cannot hold the picture. A one-way smush loses its
    /// picture and leaves only the jams below it.
    pub fn unsmushed(&self) -> Recipe {
        let mut r = self.clone();
        if let Some(s) = r.smush.take() {
            let mut steps = s.jams;
            steps.append(&mut r.steps);
            r.steps = steps;
        }
        r
    }

    /// Each jam's group must exist, and a group's jams must be next to each
    /// other. A group with no jams is allowed (it does nothing).
    fn check_groups(&self) -> Result<()> {
        for g in &self.groups {
            g.check()?;
            if let Some(m) = &g.mask {
                self.lists()
                    .resolve(m)
                    .map_err(|e| Error::Recipe(format!("[[group]]: {e}")))?;
            }
            if let Some(n) = &g.name {
                check_name(n)?;
            }
        }
        let mut done = Vec::new();
        let mut prev = None;
        // A smush's kept jams come first, as they will after an unsmush.
        let kept = self.smush.iter().flat_map(|s| &s.jams);
        for (i, s) in kept.chain(&self.steps).enumerate() {
            if let Some(g) = s.group {
                if g == 0 || g > self.groups.len() {
                    return Err(Error::Recipe(format!(
                        "jam {}: there is no group {g} (the setlist has {})",
                        i + 1,
                        self.groups.len()
                    )));
                }
                if prev != Some(g) && done.contains(&g) {
                    return Err(Error::Recipe(format!(
                        "jam {}: group {g}'s jams must be next to each other",
                        i + 1
                    )));
                }
            }
            if let Some(p) = prev
                && prev != s.group
            {
                done.push(p);
            }
            prev = s.group;
        }
        Ok(())
    }

    /// The groups that blend, as runs of jams (see [`crate::group`]), their
    /// masks moved onto the canvas cut from a photo of `photo` pixels as
    /// jams' masks are.
    pub fn spans_for(&self, photo: (usize, usize)) -> Vec<Span> {
        self.spans_with(self.mask_frame(photo))
    }

    /// The blending groups, their masks moved by `frame` if any.
    fn spans_with(&self, frame: Option<crate::mask::Frame>) -> Vec<Span> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.steps.len() {
            let Some(g) = self.steps[i].group else {
                i += 1;
                continue;
            };
            let end = i + self.steps[i..]
                .iter()
                .take_while(|s| s.group == Some(g))
                .count();
            if let Some(group) = self.groups.get(g - 1)
                && group.blends()
            {
                out.push(Span {
                    start: i,
                    end,
                    opacity: group.opacity,
                    // One that cannot be looked up (`validate` refuses it)
                    // stays as it is, and fails when drawn.
                    mask: group.mask.as_ref().map(|m| {
                        let m = self.lists().resolve(m).unwrap_or_else(|_| m.clone());
                        match &frame {
                            Some(f) => m.reframed(f),
                            None => m,
                        }
                    }),
                    original: None,
                });
            }
            i = end;
        }
        out
    }

    /// The setlist up to (not including) jam `index`: what the picture is
    /// as it arrives at that jam. A group cut in two loses its mark on the
    /// jams left, so it does not blend: inside a group, the picture is the
    /// jams' own until the group's last jam. The paper comes after every jam,
    /// so it is left off.
    pub fn upto(&self, index: usize) -> Recipe {
        let mut steps = self.steps[..index.min(self.steps.len())].to_vec();
        if let Some(g) = self.steps.get(index).and_then(|s| s.group) {
            for s in steps.iter_mut().rev().take_while(|s| s.group == Some(g)) {
                s.group = None;
            }
        }
        Recipe {
            steps,
            paper: None,
            ..self.clone()
        }
    }

    /// Everything that decides the canvas, for telling when it changes. A
    /// crop or a tilt of the result is not part of it: moving those re-runs
    /// nothing.
    pub fn framing(&self) -> Framing {
        (
            self.work_size,
            self.photo_crop(),
            self.turns(),
            self.photo_tilt(),
        )
    }

    /// The tilt the photo gets before the crop and the jams.
    pub fn photo_tilt(&self) -> Option<Tilt> {
        self.frame
            .filter(|f| f.on == TiltOn::Photo)
            .and_then(|f| f.tilt())
    }

    /// The tilt the finished picture gets, before a crop of it is cut.
    pub fn result_tilt(&self) -> Option<Tilt> {
        self.frame
            .filter(|f| f.on == TiltOn::Result)
            .and_then(|f| f.tilt())
    }

    /// The photo's quarter turns, clockwise, 0 to 3 (see [`Frame`]).
    pub fn turns(&self) -> u8 {
        self.frame.map_or(0, |f| f.turns % 4)
    }

    /// A photo of `w` x `h` as the jams see it: turned upright by the
    /// frame. Every function here that takes the photo's size (as read)
    /// measures the turned photo through this.
    pub fn upright(&self, w: usize, h: usize) -> (usize, usize) {
        if self.turns() % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// The crop taken from the photo before the steps (none when the crop
    /// frames the result).
    pub fn photo_crop(&self) -> Option<Crop> {
        self.crop.filter(|_| !self.crop_result)
    }

    /// The crop cut from the finished picture, when it frames the result.
    pub fn result_crop(&self) -> Option<Crop> {
        self.crop.filter(|_| self.crop_result)
    }

    /// The crop of the result in whole pixels of a finished `w` x `h`
    /// picture (none unless the crop frames the result).
    pub fn result_rect(&self, w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
        self.result_crop().map(|c| c.rect(w, h))
    }

    /// The photo crop in whole pixels of a `w` x `h` photo, turned upright
    /// (all of it without one, or when the crop frames the result).
    pub fn crop_rect(&self, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let (w, h) = self.upright(w, h);
        match &self.photo_crop() {
            Some(c) => c.rect(w, h),
            None => (0, 0, w, h),
        }
    }

    /// The size of the photo crop of a `w` x `h` photo: what `scale_back`
    /// enlarges to.
    pub fn cropped_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (_, _, cw, ch) = self.crop_rect(w, h);
        (cw, ch)
    }

    /// The canvas size for a photo of `w` x `h`: cropped, then shrunk to
    /// the work size if there is one and the crop is larger.
    pub fn canvas_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (w, h) = self.cropped_size(w, h);
        match self.work_size {
            Some(n) => crate::raster::fit_size(w, h, n as usize, n as usize),
            None => (w, h),
        }
    }

    /// The raster the steps run on (see the module documentation), at the
    /// depth it is given.
    pub fn canvas<S: Sample>(&self, original: &Raster<S>) -> Raster<S> {
        let (x, y, cw, ch) = self.crop_rect(original.width, original.height);
        let (w, h) = self.canvas_size(original.width, original.height);
        // Turned first: the crop is measured on the photo the right way up.
        let turned;
        let photo = if self.turns() == 0 {
            original
        } else {
            turned = original.turned(self.turns());
            &turned
        };
        // Then tilted, which keeps its size.
        let tilted;
        let photo = match self.photo_tilt() {
            Some(t) => {
                tilted = tilt_part(&t, photo, (0, 0, photo.width, photo.height));
                &tilted
            }
            None => photo,
        };
        if (cw, ch) == (photo.width, photo.height) {
            photo.resize(w, h)
        } else {
            photo.crop(x, y, cw, ch).resize(w, h)
        }
    }

    /// The picture the jams start from: the canvas, or a smush's picture
    /// (which must still fit the canvas; see [`crate::smush`]).
    pub fn start<S: Sample>(&self, original: &Raster<S>) -> Result<Raster<S>> {
        match &self.smush {
            Some(s) => s.start(self.canvas_size(original.width, original.height)),
            None => Ok(self.canvas(original)),
        }
    }

    /// What the bent canvas becomes in the file: itself, or with
    /// `scale_back`, enlarged to the crop's size (the size before the
    /// work size); then a tilt of the result; then, when the crop frames
    /// the result, that crop of it; and last the paper it lies on.
    /// `original` is the photo's size.
    pub fn finish<S: Sample>(&self, bent: Raster<S>, original: (usize, usize)) -> Raster<S> {
        let done = self.finish_bare(bent, original);
        match &self.paper {
            Some(p) => p.draw(&done),
            None => done,
        }
    }

    /// The same setlist for a file that prints at another size: on a plain paper
    /// when it has none.
    pub fn printed(&self, as_: Print) -> Result<Recipe> {
        let paper = Paper {
            inches: Some(as_.inches),
            dpi: as_.dpi,
            ..self.paper.clone().unwrap_or(Paper {
                border: [0.0; 4],
                color: crate::text::Rgb([255; 3]),
                dpi: as_.dpi,
                inches: None,
                items: Vec::new(),
            })
        };
        paper.validate()?;
        Ok(Recipe {
            paper: Some(paper),
            ..self.clone()
        })
    }

    /// [`Recipe::finish`] without the paper: the picture alone.
    pub fn finish_bare<S: Sample>(&self, bent: Raster<S>, original: (usize, usize)) -> Raster<S> {
        let full = self.cropped_size(original.0, original.1);
        let done = if self.scale_back && (bent.width, bent.height) != full {
            bent.enlarge(full.0, full.1)
        } else {
            bent
        };
        let whole = (0, 0, done.width, done.height);
        let part = self.result_rect(done.width, done.height).unwrap_or(whole);
        match self.result_tilt() {
            None if part == whole => done,
            _ => self.shown_part(&done, part),
        }
    }

    /// The part `(x, y, w, h)` of a picture the jams made (at any size), a
    /// tilt of the result applied: the same pixels as tilting all of it and
    /// cutting the part from that.
    pub fn shown_part<S: Sample>(
        &self,
        done: &Raster<S>,
        part: (usize, usize, usize, usize),
    ) -> Raster<S> {
        match self.result_tilt() {
            Some(t) => tilt_part(&t, done, part),
            None => done.crop(part.0, part.1, part.2, part.3),
        }
    }

    /// The size of the file for a `w` x `h` photo: the picture's
    /// ([`Recipe::bare_size`]), and the paper's border round it.
    pub fn output_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (w, h) = self.bare_size(w, h);
        self.paper.as_ref().map_or((w, h), |p| p.size(w, h))
    }

    /// The dots per inch to write into the file ([`crate::dpi`]) for a
    /// `w` x `h` photo. None without a paper: the setlist says nothing of it.
    pub fn dpi(&self, w: usize, h: usize) -> Option<f64> {
        let (w, h) = self.bare_size(w, h);
        self.paper.as_ref().map(|p| p.dpi_of(w, h))
    }

    /// The size of the picture alone, without its paper, for a `w` x `h`
    /// photo: the canvas, enlarged with `scale_back`, cut to a crop of the
    /// result.
    pub fn bare_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (cw, ch) = if self.scale_back {
            self.cropped_size(w, h)
        } else {
            self.canvas_size(w, h)
        };
        match self.result_rect(cw, ch) {
            Some((_, _, rw, rh)) => (rw, rh),
            None => (cw, ch),
        }
    }

    /// The whole run, as the CLI and the exports do it: canvas, steps,
    /// finish. At the depth of the raster given; see [`Recipe::render_image`]
    /// for the setlist's own.
    pub fn render<S: Sample>(&self, original: &Raster<S>) -> Result<Raster<S>> {
        self.run_on(original)
    }

    /// The whole run on a decoded photo at this setlist's depth: its 8-bit
    /// picture, or its 16 bits (an 8-bit photo promoted).
    pub fn render_image(&self, img: &Image) -> Result<Picture> {
        Ok(match self.depth {
            Depth::Eight => Picture::Eight(self.render(&img.raster)?),
            Depth::Sixteen => Picture::Sixteen(match &img.wide {
                Some(w) => self.render(w)?,
                None => self.render(&img.raster.to_16())?,
            }),
        })
    }

    /// The named masks and pieces, for looking them up.
    pub fn lists(&self) -> Lists<'_> {
        Lists {
            masks: &self.masks,
            pieces: &self.pieces,
        }
    }

    /// The picture the masks read as the original photo: the canvas before
    /// any jam, kept or not in a smush, or a one-way smush's picture, whose
    /// photo is no longer what the jams below it work on.
    pub fn untouched<S: Sample>(&self, original: &Raster<S>) -> Result<Raster<S>> {
        match &self.smush {
            Some(s) if !s.kept() => self.start(original),
            _ => Ok(self.canvas(original)),
        }
    }

    /// Validate and build every step.
    pub fn prepare_all(&self) -> Result<Vec<Prepared>> {
        parse_channels(&self.channels.to_string())?;
        for s in &self.steps {
            if let Some(n) = &s.name {
                check_name(n)?;
            }
        }
        self.steps
            .iter()
            .map(|s| {
                let mut p = s.prepare(self.encoding, self.channels)?;
                if s.layout()?.is_none() {
                    p.layout = self.layout;
                }
                // The named masks and pieces, put in their places.
                if let Some(m) = &mut p.mask {
                    *m = self.lists().resolve(m).map_err(|e| s.param_error(e))?;
                }
                if !s.pieces.is_empty() || !s.order.is_empty() {
                    let c = self.lists().collage(&s.pieces, &s.order);
                    p.collage = Some(c.map_err(|e| s.param_error(e))?);
                }
                p.pictures = self.loaded.clone();
                p.sounds = self.loaded_sounds.clone();
                Ok(p)
            })
            .collect()
    }

    /// The fingerprints of the pictures the jams use, in jam order without
    /// repeats.
    pub fn picture_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for s in &self.steps {
            let Ok(info) = effects::lookup(&s.effect) else {
                continue;
            };
            for p in info.params {
                if matches!(p.kind, crate::params::Kind::Picture)
                    && let Some(id) = s.params.get(p.name)
                    && !id.is_empty()
                    && !ids.contains(id)
                {
                    ids.push(id.clone());
                }
            }
        }
        ids
    }

    /// The pictures the jams use that are not loaded: a render passes
    /// those jams' pictures through unchanged, so the command line and
    /// exports refuse to render while any is missing.
    /// The fingerprints of the sounds the jams use, in jam order without
    /// repeats.
    pub fn sound_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for s in &self.steps {
            let Ok(info) = effects::lookup(&s.effect) else {
                continue;
            };
            for p in info.params {
                if matches!(p.kind, crate::params::Kind::Sound)
                    && let Some(id) = s.params.get(p.name)
                    && !id.is_empty()
                    && !ids.contains(id)
                {
                    ids.push(id.clone());
                }
            }
        }
        ids
    }

    /// The sounds the jams use that are not loaded.
    pub fn missing_sounds(&self) -> Vec<String> {
        self.sound_ids()
            .into_iter()
            .filter(|id| !self.loaded_sounds.contains(id))
            .collect()
    }

    pub fn missing_pictures(&self) -> Vec<String> {
        self.picture_ids()
            .into_iter()
            .filter(|id| !self.loaded.contains(id))
            .collect()
    }

    /// A message naming the missing pictures, for refusing a render.
    pub fn missing_message(&self) -> Option<String> {
        let sounds = self.missing_sounds();
        if !sounds.is_empty() {
            let named: Vec<String> = sounds
                .iter()
                .map(|id| match self.sounds.get(id) {
                    Some(name) => format!("{name} ({id})"),
                    None => id.clone(),
                })
                .collect();
            return Some(format!("sound missing: {}", named.join(", ")));
        }
        let missing = self.missing_pictures();
        if missing.is_empty() {
            return None;
        }
        let named: Vec<String> = missing
            .iter()
            .map(|id| match self.pictures.get(id) {
                Some(name) => format!("{name} ({id})"),
                None => id.clone(),
            })
            .collect();
        Some(format!("picture missing: {}", named.join(", ")))
    }

    /// How masks drawn on a `w` x `h` photo land on this recipe's canvas
    /// (none without a crop: they already fit).
    pub fn mask_frame(&self, photo: (usize, usize)) -> Option<crate::mask::Frame> {
        // Masks are drawn on the photo the right way up.
        let (w, h) = self.upright(photo.0, photo.1);
        self.photo_crop()
            .as_ref()
            .map(|_| crate::mask::Frame::new(self.crop_rect(photo.0, photo.1), w, h))
    }

    /// Every step built, with its mask and pull strokes moved onto the
    /// canvas cut from a photo of `photo` pixels (see `mask::Frame`).
    pub fn prepare_for(&self, photo: (usize, usize)) -> Result<Vec<Prepared>> {
        let mut steps = self.prepare_all()?;
        if let Some(f) = self.mask_frame(photo) {
            for s in &mut steps {
                if let Some(m) = &mut s.mask {
                    *m = m.reframed(&f);
                }
                if let Some(p) = &mut s.pull {
                    p.reframe(&f);
                }
                if let Some(c) = &mut s.collage {
                    c.reframe(&f);
                }
                if let Some(t) = &mut s.text {
                    t.text = t.text.reframed(&f);
                }
                if let Some(d) = &mut s.shape {
                    *d = d.reframed(&f);
                }
            }
        }
        Ok(steps)
    }

    /// The whole run on a photo: canvas, steps, finish.
    fn run_on<S: Sample>(&self, original: &Raster<S>) -> Result<Raster<S>> {
        let mut canvas = self.start(original)?;
        let units = Units::full(canvas.width, canvas.height);
        let photo = (original.width, original.height);
        let mut spans = self.spans_for(photo);
        let mut prepared = self.prepare_for(photo)?;
        if reads_original(&prepared, &spans) {
            let o = match self.smush {
                // The canvas is what `start` just gave.
                None => to_8(&canvas.bytes),
                Some(_) => to_8(&self.untouched(original)?.bytes),
            };
            let area = Area::whole(canvas.width, canvas.height);
            give_original(&mut prepared, &mut spans, &Original::new(area, o));
        }
        run_all(&prepared, &spans, &mut canvas.bytes, &units, NEVER)?;
        Ok(self.finish(canvas, photo))
    }

    /// Bend a raster at full resolution. The raster is the canvas itself
    /// (no crop is taken here); use `render` to start from the photo.
    pub fn apply<S: Sample>(&self, raster: &mut Raster<S>) -> Result<()> {
        let units = Units::full(raster.width, raster.height);
        self.apply_with(&mut raster.bytes, &units, NEVER)
    }

    /// Bend raster bytes measured by `units` (a preview passes its own size
    /// and the full image's), stopping early if `cancel` says so.
    pub fn apply_with<S: Sample>(
        &self,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        // The raster is the canvas: masks need no moving.
        let mut spans = self.spans_with(None);
        let mut prepared = self.prepare_all()?;
        if reads_original(&prepared, &spans) {
            let area = Area::whole(units.width, units.height);
            give_original(&mut prepared, &mut spans, &Original::new(area, to_8(bytes)));
        }
        run_all(&prepared, &spans, bytes, units, cancel)
    }
}

/// True if a mask among them reads the original photo, so it must be made
/// and given ([`give_original`]) before they run.
pub fn reads_original(prepared: &[Prepared], spans: &[Span]) -> bool {
    prepared.iter().any(Prepared::reads_original)
        || spans
            .iter()
            .any(|s| s.mask.as_ref().is_some_and(Mask::reads_original))
}

/// Hand the original photo, at the size they will run at, to every jam and
/// group. [`Recipe::untouched`] is the picture it is.
pub fn give_original(prepared: &mut [Prepared], spans: &mut [Span], original: &Arc<Original>) {
    for p in prepared {
        p.original = Some(original.clone());
    }
    for s in spans {
        s.original = Some(original.clone());
    }
}

/// Run every prepared jam on `bytes`, with the blends of the groups among
/// them (see [`crate::group::Runner`]).
pub fn run_all<S: Sample>(
    prepared: &[Prepared],
    spans: &[Span],
    bytes: &mut [S],
    units: &Units,
    cancel: Cancel<'_>,
) -> Result<()> {
    let mut run = crate::group::Runner::new(spans);
    for (i, s) in prepared.iter().enumerate() {
        run.before(i, bytes);
        s.apply(bytes, units, cancel)?;
        run.after(i, bytes, units, cancel)?;
    }
    Ok(())
}

/// TOML (de)serialization of parameter values.
///
/// Internally every parameter is text (that is how the CLI receives them).
/// In a recipe file, numbers are written as TOML numbers and everything else
/// as strings, so files look natural (`delay = 4096`, `region = "5%:100%"`).
mod param_values {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(m: &BTreeMap<String, String>, s: S) -> Result<S::Ok, S::Error> {
        let typed: BTreeMap<&str, toml::Value> = m
            .iter()
            .map(|(k, v)| {
                let tv = if let Ok(i) = v.parse::<i64>() {
                    toml::Value::Integer(i)
                } else if let Ok(f) = v.parse::<f64>() {
                    toml::Value::Float(f)
                } else {
                    toml::Value::String(v.clone())
                };
                (k.as_str(), tv)
            })
            .collect();
        typed.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<String, String>, D::Error> {
        let raw: BTreeMap<String, toml::Value> = BTreeMap::deserialize(d)?;
        raw.into_iter()
            .map(|(k, v)| {
                let text = match v {
                    toml::Value::String(s) => s,
                    toml::Value::Integer(i) => i.to_string(),
                    toml::Value::Float(f) => f.to_string(),
                    toml::Value::Boolean(b) => b.to_string(),
                    other => {
                        return Err(serde::de::Error::custom(format!(
                            "parameter `{k}` has an unsupported value: {other}"
                        )));
                    }
                };
                Ok((k, text))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step's settings sit beside its own fields in a file, so a setting
    /// and a field of one name would clash, as pixelsort's `order` and a
    /// collage's once did: every setting of every effect comes back.
    #[test]
    fn every_setting_survives_a_file() {
        for info in effects::REGISTRY {
            for p in info.all_params() {
                // An optional setting has no default: any word will do, as
                // this only reads the file.
                let value = if p.default.is_empty() { "x" } else { p.default };
                let mut step = Step::new(info.id, "", 1).unwrap();
                step.params.insert(p.name.into(), value.into());
                let r = Recipe {
                    steps: vec![step],
                    ..Recipe::default()
                };
                let text = r.to_toml();
                let back: Recipe =
                    toml::from_str(&text).unwrap_or_else(|e| panic!("{} {}: {e}", info.id, p.name));
                assert_eq!(
                    back.steps[0].params.get(p.name).map(String::as_str),
                    Some(value),
                    "{} {}",
                    info.id,
                    p.name
                );
            }
        }
    }

    /// As every version since 0.1 wrote it.
    #[test]
    fn pixelsort_keeps_its_order() {
        let r = Recipe::from_toml(
            "format = \"glitchrx-setlist\"\nversion = 10\nencoding = \"u8\"\nchannels = 3\n\
             [[step]]\neffect = \"pixelsort\"\neffect_version = 1\nseed = 5\norder = \"descending\"\n",
        )
        .unwrap();
        assert_eq!(r.steps[0].params["order"], "descending");
        assert!(r.steps[0].order.is_empty());
        assert_eq!(Recipe::from_toml(&r.to_toml()).unwrap(), r);
    }

    #[test]
    fn toml_round_trip() {
        let mut r = Recipe {
            encoding: Encoding::S16Le,
            channels: 2,
            ..Recipe::default()
        };
        r.steps.push(
            Step::new(
                "echo",
                "delay=0.33rows,decay=0.7,region=5%:100%,encoding=ulaw",
                81723,
            )
            .unwrap(),
        );
        r.steps
            .push(Step::new("backwards", "channels=1", 5).unwrap());
        let text = r.to_toml();
        assert!(text.contains("version = 7"), "{text}");
        assert!(text.contains("encoding = \"s16le\""), "{text}");
        assert!(text.contains("encoding = \"ulaw\""), "{text}");
        assert!(text.contains("decay = 0.7"), "{text}");
        assert!(text.contains("delay = \"0.33rows\""), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
    }

    /// Pixel layout (0.10.0): saved and read back, version 13; a region
    /// is a share of the stream (in BMP, the bottom of the picture first);
    /// pixel effects ignore it.
    #[test]
    fn a_smush_renders_as_its_jams_did() {
        use crate::smush::Smush;
        use std::sync::Arc;
        let photo = Raster::new(
            30,
            20,
            (0..30 * 20 * 3).map(|i| (i * 7 % 251) as u8).collect(),
        );
        let plain = Recipe {
            steps: vec![
                Step::new("invert", "mode=negative", 1).unwrap(),
                Step::new("echo", "", 2).unwrap(),
                Step::new("echo", "delay=0.1rows", 3).unwrap(),
            ],
            work_size: Some(64),
            crop: Some(Crop {
                x: 0.1,
                y: 0.0,
                w: 0.8,
                h: 1.0,
            }),
            ..Recipe::default()
        };
        for depth in [Depth::Eight, Depth::Sixteen] {
            let plain = Recipe {
                depth,
                ..plain.clone()
            };
            // The whole run at this depth.
            let run = |r: &Recipe| -> Result<Picture> {
                Ok(match depth {
                    Depth::Eight => Picture::Eight(r.render(&photo)?),
                    Depth::Sixteen => Picture::Sixteen(r.render(&photo.to_16())?),
                })
            };
            let whole = run(&plain).unwrap();
            // The first two jams, kept, pressed into their picture.
            let top = plain.upto(2);
            let canvas = run(&top).unwrap();
            let mut r = plain.clone();
            r.smush = Some(Smush::new(Arc::new(canvas), 2, plain.steps[..2].to_vec()));
            r.steps = plain.steps[2..].to_vec();
            assert_eq!(run(&r).unwrap(), whole);
            assert_eq!(r.unsmushed(), plain);
            assert_eq!(r.needed_version(), 13);

            // In a file: the kept jams under `[[smush.jam]]`, the picture
            // by its fingerprint only.
            let text = r.to_toml();
            assert!(
                text.contains("[smush]") && text.contains("[[smush.jam]]"),
                "{text}"
            );
            let back = Recipe::from_toml(&text).unwrap();
            assert_eq!(back, r);
            assert!(back.smush.as_ref().unwrap().loaded.0.is_none());
            let err = run(&back).unwrap_err();
            assert!(err.to_string().contains("missing"), "{err}");

            // One-way: the same picture, no jams to bring back.
            let mut one_way = r.clone();
            one_way.smush.as_mut().unwrap().jams.clear();
            assert!(one_way.validate().is_ok());
            assert_eq!(run(&one_way).unwrap(), whole);
            assert_eq!(one_way.unsmushed().steps, plain.steps[2..].to_vec());

            // A canvas that changed since is refused.
            let mut moved = r.clone();
            moved.crop = None;
            assert!(run(&moved).is_err());
        }
    }

    /// A smush through a group with a brightness mask and opacity (the
    /// mask reads the picture going into the group) renders as the jams
    /// did, at both depths, kept or one-way (no jams to bring back).
    #[test]
    fn a_smush_through_a_masked_group_renders_as_its_jams_did() {
        use crate::mask::{MaskOp, Mode, Shape};
        use crate::smush::Smush;
        use std::sync::Arc;
        let photo = Raster::new(
            30,
            20,
            (0..30 * 20 * 3).map(|i| (i * 7 % 251) as u8).collect(),
        );
        let mut plain = Recipe {
            steps: vec![
                Step::new("invert", "mode=negative", 1).unwrap(),
                Step::new("echo", "", 2).unwrap(),
                Step::new("echo", "delay=0.1rows", 3).unwrap(),
                Step::new("invert", "mode=negative", 4).unwrap(),
            ],
            ..Recipe::default()
        };
        plain.groups.push(Group {
            opacity: 0.6,
            mask: Some(Mask {
                invert: false,
                off: false,
                ops: vec![MaskOp::new(
                    Shape::Brightness {
                        low: 0.3,
                        high: 1.0,
                        soft: 0.1,
                        original: false,
                    },
                    Mode::Add,
                )],
            }),
            ..Group::default()
        });
        plain.steps[1].group = Some(1);
        plain.steps[2].group = Some(1);
        for depth in [Depth::Eight, Depth::Sixteen] {
            let plain = Recipe {
                depth,
                ..plain.clone()
            };
            let run = |r: &Recipe| -> Result<Picture> {
                Ok(match depth {
                    Depth::Eight => Picture::Eight(r.render(&photo)?),
                    Depth::Sixteen => Picture::Sixteen(r.render(&photo.to_16())?),
                })
            };
            let whole = run(&plain).unwrap();
            // The group blends: it is not the same without its mask.
            let mut bare = plain.clone();
            bare.groups[0].mask = None;
            assert_ne!(run(&bare).unwrap(), whole, "the mask matters");
            // Smushed through the group's last jam: it is whole, and blends.
            let canvas = Arc::new(run(&plain.upto(3)).unwrap());
            for keep in [true, false] {
                let jams = if keep {
                    plain.steps[..3].to_vec()
                } else {
                    Vec::new()
                };
                let mut r = plain.clone();
                r.smush = Some(Smush::new(canvas.clone(), 3, jams));
                r.steps = plain.steps[3..].to_vec();
                assert_eq!(run(&r).unwrap(), whole, "{depth:?}, keep {keep}");
                // Read back from TOML (as a project would), the same.
                let mut back = Recipe::from_toml(&r.to_toml()).unwrap();
                back.smush.as_mut().unwrap().loaded = r.smush.as_ref().unwrap().loaded.clone();
                assert_eq!(back, r);
                if keep {
                    assert_eq!(r.unsmushed(), plain);
                } else {
                    // One-way: nothing comes back but the jams below.
                    assert_eq!(r.unsmushed().steps, plain.steps[3..].to_vec());
                }
            }
        }
    }

    #[test]
    fn groups_blend_their_jams_as_one() {
        let photo = Raster::new(
            30,
            20,
            (0..30 * 20 * 3).map(|i| (i * 7 % 251) as u8).collect(),
        );
        let jams = || {
            vec![
                Step::new("invert", "mode=negative", 1).unwrap(),
                Step::new("echo", "", 2).unwrap(),
                Step::new("echo", "delay=0.1rows", 3).unwrap(),
                Step::new("invert", "mode=negative", 4).unwrap(),
            ]
        };
        let plain = Recipe {
            steps: jams(),
            ..Recipe::default()
        };
        // Jams 2 and 3 in a group.
        let mut r = plain.clone();
        r.groups.push(Group {
            name: Some("Wash".into()),
            ..Group::default()
        });
        r.steps[1].group = Some(1);
        r.steps[2].group = Some(1);
        let text = r.to_toml();
        assert!(
            text.contains("[[group]]") && text.contains("group = 1"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        assert_eq!(r.needed_version(), 13);

        // Whole, a group changes nothing.
        assert!(r.spans_for((30, 20)).is_empty());
        assert_eq!(r.render(&photo).unwrap(), plain.render(&photo).unwrap());

        // At opacity 0 its jams vanish: as if only jams 1 and 4 ran.
        r.groups[0].opacity = 0.0;
        let outer = Recipe {
            steps: vec![jams()[0].clone(), jams()[3].clone()],
            ..Recipe::default()
        };
        assert_eq!(r.render(&photo).unwrap(), outer.render(&photo).unwrap());

        // Halfway: between the two, and the same through `apply` (a
        // raster that is the canvas already).
        r.groups[0].opacity = 0.5;
        let half = r.render(&photo).unwrap();
        assert_ne!(half, plain.render(&photo).unwrap());
        assert_ne!(half, outer.render(&photo).unwrap());
        let mut applied = photo.clone();
        r.apply(&mut applied).unwrap();
        assert_eq!(applied, half);

        // Up to jam 3 (inside the group): the jams' own picture, no blend.
        let upto = r.upto(2);
        assert_eq!(upto.steps.len(), 2);
        assert!(upto.steps.iter().all(|s| s.group.is_none()));
        let upto_plain = Recipe {
            steps: jams()[..2].to_vec(),
            ..Recipe::default()
        };
        assert_eq!(
            upto.render(&photo).unwrap(),
            upto_plain.render(&photo).unwrap()
        );
        // Up to jam 4 (after it): the group is whole and blends.
        assert_eq!(r.upto(3).spans_for((30, 20)).len(), 1);

        // A group's jams sit together, and name a group there is.
        let mut apart = r.clone();
        apart.steps[2].group = None;
        apart.steps[3].group = Some(1);
        assert!(
            apart
                .validate()
                .unwrap_err()
                .to_string()
                .contains("next to each other")
        );
        let mut none = r.clone();
        none.steps[1].group = Some(2);
        assert!(
            none.validate()
                .unwrap_err()
                .to_string()
                .contains("no group 2")
        );
        r.groups[0].opacity = 1.5;
        assert!(r.validate().is_err());
    }

    #[test]
    fn layouts_are_kept_and_run_in_file_order() {
        let photo = Raster::new(
            30,
            20,
            (0..30 * 20 * 3).map(|i| (i * 7 % 251) as u8).collect(),
        );
        let mut r = Recipe {
            layout: Layout::parse("bmp").unwrap(),
            ..Recipe::default()
        };
        r.steps.push(Step::new("echo", "region=0%:50%", 1).unwrap());
        // Only BMP has options.
        assert!(Step::new("echo", "layout=planar+8bit", 2).is_err());
        r.steps.push(Step::new("echo", "layout=planar", 2).unwrap());
        let text = r.to_toml();
        assert!(text.contains("layout = \"bmp\""), "{text}");
        assert!(text.contains("layout = \"planar\""), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        assert_eq!(r.needed_version(), 13);
        let p = r.prepare_all().unwrap();
        assert_eq!((p[0].layout, p[1].layout), (r.layout, Layout::Planar));

        // The first half of a BMP stream is the bottom of the picture.
        let mut only = r.clone();
        only.steps.truncate(1);
        let out = only.render(&photo).unwrap();
        let half = photo.bytes.len() / 2;
        assert_eq!(
            out.bytes[..half],
            photo.bytes[..half],
            "the top is untouched"
        );
        assert_ne!(out.bytes[half..], photo.bytes[half..]);
        only.layout = Layout::Normal;
        let normal = only.render(&photo).unwrap();
        assert_eq!(normal.bytes[half..], photo.bytes[half..]);

        // A pixel effect works on pixels in their places, whatever the layout.
        let mut px = Recipe::default();
        px.steps
            .push(Step::new("invert", "mode=negative", 3).unwrap());
        let plain = px.render(&photo).unwrap();
        px.layout = Layout::parse("bmp+8bit").unwrap();
        assert_eq!(px.render(&photo).unwrap(), plain);
    }

    #[test]
    fn step_overrides_win() {
        let mut r = Recipe::default();
        r.steps
            .push(Step::new("invert", "encoding=s24be", 1).unwrap());
        r.steps.push(Step::new("invert", "", 1).unwrap());
        let p = r.prepare_all().unwrap();
        assert_eq!((p[0].encoding, p[0].channels), (Encoding::S24Be, 1));
        assert_eq!((p[1].encoding, p[1].channels), (Encoding::U8, 1));
        assert_eq!(p[0].frame(), 3);
    }

    #[test]
    fn a_jam_keeps_its_own_name_as_version_10() {
        let mut r = Recipe::default();
        r.steps.push(Step::new("echo", "", 1).unwrap());
        assert!(!r.to_toml().contains("version = 10"));
        r.steps[0].name = Some("warm wash".into());
        let text = r.to_toml();
        assert!(
            text.contains("version = 10") && text.contains("name = \"warm wash\""),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        for bad in ["", "  ", "a\nb"] {
            r.steps[0].name = Some(bad.into());
            assert!(r.validate().is_err(), "{bad:?}");
        }
        r.steps[0].name = Some("x".repeat(MAX_NAME + 1));
        assert!(r.validate().is_err());
    }

    #[test]
    fn recipes_carry_the_new_name_and_old_ones_still_read() {
        let r = Recipe::from_toml(
            "format = \"glitchrx-setlist\"\nversion = 2\n[[jam]]\neffect = \"echo\"\neffect_version = 1\nseed = 7\n",
        )
        .unwrap();
        assert_eq!(r.steps.len(), 1);
        let text = r.to_toml();
        assert!(text.contains("format = \"glitchrx-setlist\""), "{text}");
        assert!(
            text.contains("[[jam]]") && !text.contains("[[step]]"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        // [[step]], from 0.3.0 and earlier.
        let old = Recipe::from_toml(
            "format = \"glitcharaxia-recipe\"\nversion = 2\n[[step]]\neffect = \"echo\"\neffect_version = 1\nseed = 7\n",
        )
        .unwrap();
        assert_eq!(old.steps, r.steps);
        assert!(Recipe::from_toml("format = \"glitchrx-recipe\"\nversion = 2\n").is_ok());
        // Written by 0.3.0 and earlier.
        assert!(Recipe::from_toml("format = \"glitcharaxia-recipe\"\nversion = 2\n").is_ok());
        assert!(Recipe::from_toml("format = \"other\"\nversion = 2\n").is_err());
    }

    #[test]
    fn rejects_wrong_format_and_versions() {
        assert!(Recipe::from_toml("format = \"x\"\nversion = 2\n").is_err());
        let v1 = Recipe::from_toml("format = \"glitcharaxia-recipe\"\nversion = 1\n")
            .unwrap_err()
            .to_string();
        assert!(v1.contains("archive/jpeg-bytes"), "{v1}");
        let text = "format = \"glitcharaxia-recipe\"\nversion = 2\n[[step]]\neffect = \"echo\"\neffect_version = 99\nseed = 1\n";
        assert!(
            Recipe::from_toml(text)
                .unwrap_err()
                .to_string()
                .contains("version")
        );
        let bad_ch = "format = \"glitcharaxia-recipe\"\nversion = 2\nchannels = 4\n";
        assert!(Recipe::from_toml(bad_ch).is_err());
    }

    #[test]
    fn bad_params_fail_at_build_time() {
        assert!(Step::new("echo", "decay=2", 1).is_err());
        assert!(Step::new("echo", "nope=1", 1).is_err());
        assert!(Step::new("echo", "encoding=mp3", 1).is_err());
        assert!(Step::new("echo", "channels=6", 1).is_err());
        assert!(Step::new("nope", "", 1).is_err());
    }

    #[test]
    fn cancel_stops_a_render() {
        let mut r = Recipe::default();
        r.steps.push(Step::new("invert", "hits=0", 1).unwrap());
        let mut raster = Raster::new(10, 10, vec![0; 300]);
        let units = Units::full(10, 10);
        let err = r.apply_with(&mut raster.bytes, &units, &|| true);
        assert!(matches!(err, Err(Error::Cancelled)));
        r.apply(&mut raster).unwrap();
        assert!(raster.bytes.iter().all(|&b| b == 255));
    }

    fn masked_invert() -> Step {
        use crate::mask::{MaskOp, Mode, Shape};
        let mut s = Step::new("invert", "hits=0,opacity=0.5", 1).unwrap();
        s.mask = Some(Mask {
            invert: false,
            off: false,
            ops: vec![MaskOp::new(
                Shape::Linear {
                    from: [0.0, 0.0],
                    to: [0.0, 0.0],
                },
                Mode::Add,
            )],
        });
        s
    }

    #[test]
    fn masks_and_opacity_round_trip_through_toml() {
        use crate::mask::{MaskOp, Mode, Shape, Stroke};
        let mut r = Recipe::default();
        let mut s = masked_invert();
        let m = s.mask.as_mut().unwrap();
        m.invert = true; // a mask-level key, so `[step.mask]` is written
        m.ops.push(MaskOp {
            opacity: 0.75,
            feather: 0.01,
            ..MaskOp::new(
                Shape::Brush {
                    strokes: vec![
                        Stroke {
                            erase: false,
                            size: 0.05,
                            hardness: 0.25,
                            points: vec![0.1, 0.2, 0.3, 0.4],
                            ..Stroke::default()
                        },
                        Stroke {
                            erase: true,
                            size: 0.02,
                            hardness: 0.5,
                            points: vec![0.2, 0.3],
                            ..Stroke::default()
                        },
                    ],
                },
                Mode::Subtract,
            )
        });
        r.steps.push(s);
        r.steps.push(Step::new("backwards", "", 2).unwrap());
        let text = r.to_toml();
        assert!(text.contains("[jam.mask]"), "{text}");
        assert!(text.contains("[[jam.mask.op]]"), "{text}");
        assert!(text.contains("shape = \"brush\""), "{text}");
        assert!(text.contains("[[jam.mask.op.stroke]]"), "{text}");
        assert!(text.contains("erase = true"), "{text}");
        assert!(text.contains("opacity = 0.75"), "{text}");
        assert!(text.contains("feather = 0.01"), "{text}");
        assert!(text.contains("opacity = 0.5"), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
    }

    /// A pull step's strokes and pins share `[[step.pull]]`, in order, and
    /// come back the same; other steps may not have any.
    #[test]
    fn pull_marks_round_trip() {
        use crate::pull::{Mark, Pin};
        let pin = Mark::Pin(Pin {
            size: 0.2,
            from: [0.5, 0.5],
            to: [0.56, 0.47],
        });
        let stroke = Mark::Stroke {
            stroke: crate::pull::Stroke {
                size: 0.1,
                strength: 0.5,
                points: vec![0.5, 0.5, 0.6, 0.5],
            },
            brush: Some(2),
        };
        let mut step = Step::new("pull", "", 0).unwrap();
        step.pull = vec![pin.clone(), stroke];
        let r = Recipe {
            steps: vec![step.clone()],
            ..Recipe::default()
        };
        let text = r.to_toml();
        assert!(
            !text.contains("[[step.pin]]") && text.contains("version = 7"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        let mut echo = Step::new("echo", "", 1).unwrap();
        echo.pull = vec![pin];
        assert!(echo.prepare(Encoding::default(), 1).is_err());
    }

    /// A version 6 recipe with pins, as written by Phase 8's first builds,
    /// keeps loading, with its pins after its strokes: the same picture.
    /// Files saved now must open in every later build (Phil, 2026-11-24).
    #[test]
    fn version_6_recipes_with_pins_load() {
        use crate::pull::Mark;
        let v6 = "format = \"glitcharaxia-recipe\"\nversion = 6\n\n[[step]]\n\
                  effect = \"pull\"\neffect_version = 1\nseed = 0\n\n\
                  [[step.pin]]\nsize = 0.2\nfrom = [0.5, 0.5]\nto = [0.56, 0.47]\n\n\
                  [[step.pull]]\nsize = 0.1\nstrength = 0.6\npoints = [0.5, 0.5, 0.6, 0.5]\n\n\
                  [[step]]\neffect = \"pull\"\neffect_version = 1\nseed = 0\n\n\
                  [[step.pin]]\nsize = 0.2\nfrom = [0.4, 0.5]\nto = [0.3, 0.47]\n";
        let r = Recipe::from_toml(v6).unwrap();
        let pull = &r.steps[0].pull;
        assert_eq!(pull.len(), 2);
        assert!(matches!(pull[0], Mark::Stroke { brush: None, .. }));
        assert!(matches!(&pull[1], Mark::Pin(p) if p.to == [0.56, 0.47]));
        assert!(matches!(&r.steps[1].pull[..], [Mark::Pin(_)]));
        // Written back as the current version, with one list.
        let text = r.to_toml();
        assert!(!text.contains("step.pin"), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        // Version 7 has no `[[step.pin]]`.
        assert!(Recipe::from_toml(&v6.replace("version = 6", "version = 7")).is_err());
    }

    /// D-69: a crop of the result runs the steps on the whole photo and
    /// cuts the frame from what they give, so moving the frame never
    /// changes the glitch inside it. With a work size and `scale_back`,
    /// the frame is cut after the enlargement, and `output_size` says
    /// what comes out.
    #[test]
    fn a_crop_of_the_result_frames_the_finished_picture() {
        let mut bytes = Vec::with_capacity(240 * 160 * 3);
        for i in 0..240 * 160 * 3 {
            bytes.push((i * 7 % 251) as u8);
        }
        let photo = Raster::new(240, 160, bytes);
        let crop = Crop {
            x: 0.25,
            y: 0.1,
            w: 0.5,
            h: 0.6,
        };
        let mut r = Recipe {
            steps: vec![Step::new("echo", "delay=0.4rows", 3).unwrap()],
            ..Recipe::default()
        };
        let whole = r.render(&photo).unwrap();
        r.crop = Some(crop);
        let before = r.render(&photo).unwrap();
        r.crop_result = true;
        let framed = r.render(&photo).unwrap();
        let (x, y, w, h) = crop.rect(240, 160);
        assert_eq!(framed, whole.crop(x, y, w, h));
        assert_eq!(r.output_size(240, 160), (w, h));
        // Cropping first bends a narrower picture: a different glitch.
        assert_eq!((before.width, before.height), (w, h));
        assert_ne!(before, framed);
        // The canvas and the masks ignore it; only the end changes.
        assert_eq!(r.framing(), (None, None, 0, None));
        assert!(r.mask_frame((240, 160)).is_none());

        // Work size, enlarged back, then framed.
        r.work_size = Some(120);
        r.scale_back = true;
        let out = r.render(&photo).unwrap();
        assert_eq!((out.width, out.height), (w, h));
        assert_eq!(r.output_size(240, 160), (w, h));
        r.scale_back = false;
        let out = r.render(&photo).unwrap();
        let (_, _, sw, sh) = crop.rect(120, 80);
        assert_eq!((out.width, out.height), (sw, sh));
        assert_eq!(r.output_size(240, 160), (sw, sh));

        // Saved and read back; left out when false.
        let text = r.to_toml();
        assert!(text.contains("crop_result = true"), "{text}");
        assert!(text.contains("version = 8"), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        // Without it, version 7: the file opens in builds that predate it.
        r.crop_result = false;
        let text = r.to_toml();
        assert!(
            !text.contains("crop_result") && text.contains("version = 7"),
            "{text}"
        );
    }

    /// A pull step's strokes go to `[[step.pull]]` and come back the same.
    #[test]
    fn pull_strokes_round_trip() {
        let mut step = Step::new("pull", "sampling=smooth", 0).unwrap();
        step.pull = vec![
            crate::pull::Stroke {
                size: 0.12,
                strength: 0.6,
                points: vec![0.4, 0.52, 0.43, 0.53, 0.47, 0.55],
            }
            .into(),
            crate::pull::Stroke {
                size: 0.05,
                strength: 1.0,
                points: vec![0.1, 0.1, 0.2, 0.1],
            }
            .into(),
        ];
        let r = Recipe {
            steps: vec![step, Step::new("invert", "", 1).unwrap()],
            ..Recipe::default()
        };
        let text = r.to_toml();
        assert!(text.contains("[[jam.pull]]"), "{text}");
        assert!(text.contains("sampling = \"smooth\""), "{text}");
        let back = Recipe::from_toml(&text).unwrap();
        assert_eq!(back, r);
        assert!(back.steps[1].pull.is_empty());
        // Written by hand, `strength` may be left out.
        let hand = "format = \"glitcharaxia-recipe\"\nversion = 5\n\n[[step]]\n\
                    effect = \"pull\"\neffect_version = 1\nseed = 0\n\n\
                    [[step.pull]]\nsize = 0.1\npoints = [0.5, 0.5, 0.6, 0.5]\n";
        assert!(matches!(
            &Recipe::from_toml(hand).unwrap().steps[0].pull[0],
            crate::pull::Mark::Stroke { stroke, .. } if stroke.strength == 0.6
        ));
    }

    #[test]
    fn strokes_belong_to_pull_and_placement_does_not() {
        let stroke = crate::pull::Stroke {
            size: 0.1,
            strength: 0.5,
            points: vec![0.5, 0.5, 0.6, 0.5],
        };
        let mut echo = Step::new("echo", "", 1).unwrap();
        echo.pull = vec![stroke.clone().into()];
        assert!(echo.prepare(Encoding::U8, 1).is_err());
        assert!(Step::new("pull", "hits=4", 1).is_err());
        assert!(Step::new("pull", "region=0%:50%", 1).is_err());
        let mut bad = Step::new("pull", "", 1).unwrap();
        bad.pull = vec![
            crate::pull::Stroke {
                size: 0.0,
                ..stroke
            }
            .into(),
        ];
        assert!(bad.prepare(Encoding::U8, 1).is_err());
    }

    /// Strokes are drawn on the whole photo; on a crop's canvas they land
    /// on the same pixels. Pulling on the photo then cropping gives what
    /// cropping then pulling does, away from the crop's edges (where the
    /// photo outside the crop can be pulled in).
    #[test]
    fn pull_strokes_follow_a_crop() {
        let photo = ramp(200, 160);
        let stroke = crate::pull::Stroke {
            size: 0.2,
            strength: 1.0,
            points: vec![0.45, 0.5, 0.6, 0.55],
        };
        let mut step = Step::new("pull", "", 0).unwrap();
        step.pull = vec![stroke.into()];
        let whole = Recipe {
            steps: vec![step.clone()],
            ..Recipe::default()
        }
        .render(&photo)
        .unwrap();
        let crop = Crop {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        };
        let cropped = Recipe {
            crop: Some(crop),
            steps: vec![step],
            ..Recipe::default()
        }
        .render(&photo)
        .unwrap();
        assert_eq!((cropped.width, cropped.height), (100, 80));
        // The stroke changed the middle; compare it pixel for pixel. Map
        // points fall differently on the two canvases, so allow a pixel's
        // slack in where each one reads from.
        assert_ne!(whole.crop(50, 40, 100, 80), photo.crop(50, 40, 100, 80));
        let expect = whole.crop(50, 40, 100, 80);
        let (mut same, mut total) = (0, 0);
        for y in 20..60 {
            for x in 20..80 {
                let i = (y * 100 + x) * 3;
                total += 1;
                same += (cropped.bytes[i..i + 3] == expect.bytes[i..i + 3]) as usize;
            }
        }
        assert!(same * 10 >= total * 8, "{same} of {total} pixels agree");
    }

    #[test]
    fn version_2_recipes_still_load() {
        let v2 = "format = \"glitcharaxia-recipe\"\nversion = 2\n\n[[step]]\n\
                  effect = \"invert\"\neffect_version = 1\nseed = 3\n";
        let r = Recipe::from_toml(v2).unwrap();
        assert_eq!(r.version, VERSION);
        assert_eq!(r.steps[0].mask, None);
        assert!(Recipe::from_toml(&v2.replace("version = 2", "version = 19")).is_err());
    }

    /// A 6 x 4 picture whose every pixel differs, so resizing shows.
    fn ramp(w: usize, h: usize) -> Raster {
        Raster::new(w, h, (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect())
    }

    /// D-52: a mask is drawn on the whole photo, so a crop shows exactly the
    /// same masked pixels as cropping the uncropped result.
    #[test]
    fn masks_stay_on_the_photo_when_it_is_cropped() {
        use crate::mask::{Mask, MaskOp, Mode, Shape, Stroke};
        let (w, h) = (256, 128);
        let photo = Raster::new(w, h, (0..w * h * 3).map(|i| (i * 7 % 253) as u8).collect());
        let mut step = Step::new("invert", "hits=0", 1).unwrap();
        step.mask = Some(Mask {
            invert: false,
            off: false,
            ops: vec![
                MaskOp::new(
                    Shape::Radial {
                        from: [0.75, 0.5],
                        to: [0.8125, 0.5],
                        hardness: 1.0,
                    },
                    Mode::Add,
                ),
                MaskOp::new(
                    Shape::Rect {
                        center: [0.625, 0.25],
                        size: [0.125, 0.0625],
                        angle: 0.0,
                    },
                    Mode::Add,
                ),
                MaskOp::new(
                    Shape::Brush {
                        strokes: vec![Stroke {
                            erase: false,
                            size: 0.03125,
                            hardness: 1.0,
                            points: vec![0.5625, 0.75, 0.9375, 0.875],
                            ..Stroke::default()
                        }],
                    },
                    Mode::Add,
                ),
            ],
        });
        let mut r = Recipe {
            steps: vec![step],
            ..Recipe::default()
        };
        let whole = r.render(&photo).unwrap();
        // The right half: x from 128 px, the full height.
        r.crop = Some(Crop {
            x: 0.5,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        });
        let cropped = r.render(&photo).unwrap();
        assert_eq!((cropped.width, cropped.height), (128, 128));
        assert_eq!(cropped, whole.crop(128, 0, 128, 128));
        // And the mask did something, inside and outside.
        assert_ne!(cropped, photo.crop(128, 0, 128, 128));
        let f = r.mask_frame((w, h)).unwrap();
        assert_eq!((f.x, f.sx, f.sy, f.sl), (0.5, 2.0, 1.0, 2.0));
    }

    #[test]
    fn a_turned_photo_is_the_photo_turned_first() {
        // A crop, a work size and a masked jam: with `[frame] turns`, the
        // picture is the same setlist's on the photo turned beforehand, at
        // each of the three turns, masks and crop measured on it upright.
        use crate::mask::{MaskOp, Mode, Shape};
        let original = Raster::new(
            60,
            40,
            (0..60 * 40 * 3).map(|i| ((i * 7) % 253) as u8).collect(),
        );
        let mut step = Step::new("invert", "hits=0", 1).unwrap();
        step.mask = Some(Mask {
            invert: false,
            off: false,
            ops: vec![MaskOp::new(
                Shape::Linear {
                    from: [0.2, 0.1],
                    to: [0.7, 0.9],
                },
                Mode::Add,
            )],
        });
        let level = Recipe {
            crop: Some(Crop {
                x: 0.1,
                y: 0.2,
                w: 0.6,
                h: 0.7,
            }),
            work_size: Some(30),
            steps: vec![step],
            ..Recipe::default()
        };
        for turns in 1..4u8 {
            let turned = Recipe {
                frame: Some(Frame {
                    turns,
                    ..Frame::default()
                }),
                ..level.clone()
            };
            let want = level.render(&original.turned(turns)).unwrap();
            assert_eq!(turned.render(&original).unwrap(), want, "{turns}");
            assert_eq!(
                turned.output_size(60, 40),
                (want.width, want.height),
                "{turns}"
            );
        }
    }

    /// Straighten and perspective, set on the photo or the result.
    #[cfg(feature = "photo")]
    fn tilted(on: TiltOn) -> Frame {
        Frame {
            angle: 4.5,
            vertical: 20.0,
            horizontal: -10.0,
            on,
            ..Frame::default()
        }
    }

    #[cfg(feature = "photo")]
    #[test]
    fn a_tilt_is_of_the_photo_first_or_of_the_result_last() {
        let original = Raster::new(
            60,
            40,
            (0..60 * 40 * 3).map(|i| ((i * 7) % 253) as u8).collect(),
        );
        let t = tilted(TiltOn::Photo).tilt().unwrap();
        let crop = Crop {
            x: 0.1,
            y: 0.2,
            w: 0.6,
            h: 0.7,
        };
        for turns in [0u8, 1] {
            let level = Recipe {
                crop: Some(crop),
                steps: vec![Step::new("reverb", "", 1).unwrap()],
                ..Recipe::default()
            };
            let upright = original.turned(turns);
            // The photo's: as if it had been taken tilted, crop and all.
            let photo = Recipe {
                frame: Some(Frame {
                    turns,
                    ..tilted(TiltOn::Photo)
                }),
                ..level.clone()
            };
            assert_eq!(
                photo.render(&original).unwrap(),
                level.render(&t.apply(&upright)).unwrap()
            );
            // The result's: the level picture tilted, then cut.
            let result = Recipe {
                frame: Some(Frame {
                    turns,
                    ..tilted(TiltOn::Result)
                }),
                crop_result: true,
                ..level.clone()
            };
            let whole = Recipe {
                crop: None,
                ..level.clone()
            };
            let done = t.apply(&whole.render(&upright).unwrap());
            let (x, y, w, h) = crop.rect(done.width, done.height);
            let got = result.render(&original).unwrap();
            assert_eq!(got, done.crop(x, y, w, h));
            assert_eq!(result.output_size(60, 40), (got.width, got.height));
        }
    }

    #[cfg(feature = "photo")]
    #[test]
    fn a_tilt_is_kept_in_the_file_and_checked() {
        let text = |on| {
            Recipe {
                frame: Some(tilted(on)),
                ..Recipe::default()
            }
            .to_toml()
        };
        let photo = text(TiltOn::Photo);
        assert!(photo.contains("version = 16"), "{photo}");
        assert!(photo.contains("on = \"photo\""), "{photo}");
        let back = Recipe::from_toml(&photo).unwrap();
        assert_eq!(back.frame, Some(tilted(TiltOn::Photo)));
        assert!(back.photo_tilt().is_some() && back.result_tilt().is_none());
        // The result is what the table means when it does not say, as in
        // photoRx, and only the photo's changes the canvas.
        let result = text(TiltOn::Result);
        assert!(!result.contains("\non ="), "{result}");
        let back = Recipe::from_toml(&result).unwrap();
        assert!(back.result_tilt().is_some());
        assert_eq!(back.framing(), Recipe::default().framing());
        for bad in [
            "angle = 46",
            "vertical = -101",
            "horizontal = nan",
            "on = \"x\"",
        ] {
            let file = format!("format = \"glitchrx-setlist\"\nversion = 16\n\n[frame]\n{bad}\n");
            assert!(Recipe::from_toml(&file).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_frame_is_kept_in_the_file_and_checked() {
        let r = Recipe {
            frame: Some(Frame {
                turns: 3,
                ..Frame::default()
            }),
            ..Recipe::default()
        };
        let text = r.to_toml();
        assert!(
            text.contains("version = 14") && text.contains("[frame]\nturns = 3"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap().turns(), 3);
        // A level frame is not written; one past three turns, or with a key
        // from the future, is refused, not half read.
        assert!(!Recipe::default().to_toml().contains("[frame]"));
        let with = |table: &str| {
            Recipe::from_toml(&format!(
                "format = \"glitchrx-setlist\"\nversion = 14\n\n[frame]\n{table}\n"
            ))
        };
        assert!(with("turns = 1").is_ok());
        assert!(with("turns = 1\nskew = 3.5").is_err());
        assert!(with("turns = 4").is_err());
    }

    #[test]
    fn crop_comes_first_and_rounds_to_whole_pixels() {
        let c = Crop {
            x: 0.1,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        };
        assert_eq!(c.rect(480, 320), (48, 80, 240, 160));
        // Rounding each edge, never empty, never outside.
        let tiny = Crop {
            x: 0.999,
            y: 0.0,
            w: 0.0001,
            h: 1.0,
        };
        assert_eq!(tiny.rect(100, 10), (99, 0, 1, 10));
        let mut r = Recipe {
            crop: Some(c),
            work_size: Some(120),
            ..Recipe::default()
        };
        let original = Raster::new(
            480,
            320,
            (0..480 * 320 * 3).map(|i| (i % 251) as u8).collect(),
        );
        assert_eq!(r.canvas_size(480, 320), (120, 80));
        assert_eq!(r.render(&original).unwrap().width, 120);
        r.scale_back = true;
        let out = r.render(&original).unwrap();
        assert_eq!((out.width, out.height), (240, 160));
        // Without a work size the canvas is exactly the cropped pixels.
        r.work_size = None;
        assert_eq!(r.canvas(&original), original.crop(48, 80, 240, 160));
        // Kept in the file, refused when it leaves the photo.
        let back = Recipe::from_toml(&r.to_toml()).unwrap();
        assert_eq!(back.crop, Some(c));
        r.crop = Some(Crop {
            x: 0.6,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        });
        assert!(r.validate().unwrap_err().to_string().contains("crop"));
        r.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 1.0,
        });
        assert!(r.validate().is_err());
    }

    #[test]
    fn the_canvas_shrinks_to_the_work_size_and_can_scale_back() {
        let original = ramp(600, 400);
        let mut r = Recipe {
            work_size: Some(150),
            steps: vec![Step::new("invert", "hits=0", 1).unwrap()],
            ..Recipe::default()
        };
        assert_eq!(r.canvas_size(600, 400), (150, 100));
        // Never enlarged.
        assert_eq!(r.canvas_size(100, 60), (100, 60));

        // The run: shrink, bend, write at the work size...
        let out = r.render(&original).unwrap();
        let mut want = original.resize(150, 100);
        r.apply(&mut want).unwrap();
        assert_eq!(out, want);
        // ...or enlarged back with hard edges: each canvas pixel becomes a
        // 4 x 4 block.
        r.scale_back = true;
        let big = r.render(&original).unwrap();
        assert_eq!((big.width, big.height), (600, 400));
        assert_eq!(big, want.enlarge(600, 400));
        assert_eq!(&big.bytes[..3], &big.bytes[9..12]);

        // Written to the file, read back the same; too small is refused.
        let back = Recipe::from_toml(&r.to_toml()).unwrap();
        assert_eq!(back, r);
        assert!(r.to_toml().contains("work_size = 150"), "{}", r.to_toml());
        r.work_size = Some(10);
        assert!(r.validate().unwrap_err().to_string().contains("work_size"));
        // Without one, nothing about it is written.
        assert!(!Recipe::default().to_toml().contains("work_size"));
        assert!(!Recipe::default().to_toml().contains("scale_back"));
    }

    #[test]
    fn a_mask_switched_off_is_kept_but_not_used() {
        // Paint out with a mask that covers everything: the step is hidden.
        let mut r = Recipe::default();
        r.steps.push(masked_invert());
        r.steps[0].mask.as_mut().unwrap().invert = true;
        let mut hidden = Raster::new(4, 2, vec![0; 24]);
        r.apply(&mut hidden).unwrap();
        assert!(hidden.bytes.iter().all(|&b| b == 0));
        assert!(r.to_toml().contains("version = 7"));
        // Switched off, the step shows everywhere (at its opacity, half).
        r.steps[0].mask.as_mut().unwrap().off = true;
        let mut shown = Raster::new(4, 2, vec![0; 24]);
        r.apply(&mut shown).unwrap();
        assert!(shown.bytes.iter().all(|&b| b == 128), "{:?}", shown.bytes);
        // The mask is still in the file, marked off, as version 9.
        let text = r.to_toml();
        assert!(
            text.contains("version = 9") && text.contains("off = true"),
            "{text}"
        );
        let back = Recipe::from_toml(&text).unwrap();
        assert_eq!(back.steps[0].mask, r.steps[0].mask);

        // One component off (the mask itself on) also needs version 9.
        let m = r.steps[0].mask.as_mut().unwrap();
        m.off = false;
        m.ops[0].off = true;
        let text = r.to_toml();
        assert!(
            text.contains("version = 9") && text.contains("off = true"),
            "{text}"
        );
        assert_eq!(
            Recipe::from_toml(&text).unwrap().steps[0].mask,
            r.steps[0].mask
        );
    }

    #[test]
    fn a_mask_confines_the_step_and_opacity_softens_it() {
        // The linear op with equal ends covers everything (1), so the whole
        // picture is inverted at half opacity: 0 becomes 128 (127.5 rounds up).
        let mut r = Recipe::default();
        r.steps.push(masked_invert());
        let mut raster = Raster::new(4, 2, vec![0; 24]);
        r.apply(&mut raster).unwrap();
        assert!(raster.bytes.iter().all(|&b| b == 128), "{:?}", raster.bytes);

        // Inverted, the same mask hides the step entirely.
        r.steps[0].mask.as_mut().unwrap().invert = true;
        let mut raster = Raster::new(4, 2, vec![0; 24]);
        r.apply(&mut raster).unwrap();
        assert!(raster.bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn bad_opacity_and_masks_name_the_effect() {
        let err = Step::new("invert", "opacity=2", 1).unwrap_err().to_string();
        assert!(err.contains("invert") && err.contains("opacity"), "{err}");
        let mut s = masked_invert();
        s.mask.as_mut().unwrap().ops[0].feather = -1.0;
        let err = s.prepare(Encoding::U8, 1).err().unwrap().to_string();
        assert!(err.contains("invert") && err.contains("feather"), "{err}");
    }

    #[test]
    fn steps_from_before_the_whole_picture_default_keep_their_bands() {
        // Invert version 1 started with 4 hits of 4%; a step that left them
        // out still means that, and says so once upgraded.
        let old = "format = \"glitcharaxia-recipe\"\nversion = 4\nencoding = \"u8\"\nchannels = 1\n\n\
                   [[step]]\neffect = \"invert\"\neffect_version = 1\nseed = 7\n\n\
                   [[step]]\neffect = \"invert\"\neffect_version = 1\nseed = 7\nhits = \"9\"\n";
        let r = Recipe::from_toml(old).unwrap();
        assert_eq!(r.steps[0].effect_version, 2);
        assert_eq!(r.steps[0].params["hits"], "4");
        assert_eq!(r.steps[0].params["len"], "4%");
        // What the user gave stays.
        assert_eq!(r.steps[1].params["hits"], "9");
        // A new step starts on the whole picture.
        let new = Step::new("invert", "", 7).unwrap();
        assert!(!new.params.contains_key("hits"));
        let mut img = Raster::new(10, 10, vec![0u8; 300]);
        Recipe {
            steps: vec![new],
            ..Recipe::default()
        }
        .apply(&mut img)
        .unwrap();
        assert!(
            img.bytes.iter().all(|&b| b == 255),
            "the whole picture inverts"
        );
    }

    #[test]
    fn adjustments_from_before_the_neutral_defaults_keep_their_look() {
        // Balance version 1 tinted the midtones warm by default (D-58).
        let old = "format = \"glitcharaxia-recipe\"\nversion = 4\nencoding = \"u8\"\nchannels = 1\n\n\
                   [[step]]\neffect = \"balance\"\neffect_version = 1\nseed = 7\nblue = \"5\"\n";
        let r = Recipe::from_toml(old).unwrap();
        assert_eq!(r.steps[0].effect_version, 3);
        assert_eq!(r.steps[0].params["midtones_red"], "12");
        assert_eq!(r.steps[0].params["midtones_blue"], "5");
        assert!(!r.steps[0].params.contains_key("midtones_green"));
    }

    #[test]
    fn a_setlist_from_before_the_tabs_keeps_its_picture() {
        // Version 13, from before the tabs (0.11.0): each step's values go
        // to the tab it targeted, and the picture stays the same.
        let old = "format = \"glitchrx-setlist\"\nversion = 13\nencoding = \"u8\"\nchannels = 1\n\n\
                   [[step]]\neffect = \"balance\"\neffect_version = 2\nseed = 1\ntones = \"shadows\"\nblue = \"40\"\n\n\
                   [[step]]\neffect = \"hsl\"\neffect_version = 2\nseed = 1\nrange = \"reds+blues\"\nsaturation = \"-60\"\n\n\
                   [[step]]\neffect = \"curves\"\neffect_version = 2\nseed = 1\nchannel = \"green\"\npoints = \"0:30/255:220\"\n\n\
                   [[step]]\neffect = \"levels\"\neffect_version = 2\nseed = 1\nchannel = \"red\"\ngamma = \"1.4\"\n";
        let r = Recipe::from_toml(old).unwrap();
        let lists: Vec<String> = r.steps.iter().map(Step::params_list).collect();
        assert_eq!(
            lists,
            [
                "shadows_blue=40",
                "blues_saturation=-60,lighten=flat,reds_saturation=-60",
                "green_points=0:30/255:220",
                "red_gamma=1.4"
            ]
        );
        let current = |s: &Step| effects::lookup(&s.effect).unwrap().version;
        assert!(r.steps.iter().all(|s| s.effect_version == current(s)));
        // Written out again, it is the current version and reads back alike.
        let again = Recipe::from_toml(&r.to_toml()).unwrap();
        assert!(r.to_toml().contains("version = 14"));
        assert_eq!(again.steps, r.steps);
    }

    #[test]
    fn pictures_travel_by_fingerprint() {
        // A picture and a photo, 64 x 32.
        let photo = Raster::new(64, 32, (0..64 * 32 * 3).map(|i| (i * 13) as u8).collect());
        let picture = Raster::new(
            40,
            40,
            (0..40 * 40 * 3).map(|i| (i * 7 + i / 50) as u8).collect(),
        );
        let mut r = Recipe::default();
        let id = r.loaded.add(picture);
        r.pictures.insert(id.clone(), "texture.png".into());
        r.steps
            .push(Step::new("vocoder", &format!("picture={id},frame=256"), 3).unwrap());
        assert_eq!(r.missing_pictures(), Vec::<String>::new());
        let with = r.render(&photo).unwrap();
        assert_ne!(with.bytes, photo.bytes);
        assert_eq!(with.bytes, r.render(&photo).unwrap().bytes);

        // The table and the jam's fingerprint survive the file, which is
        // marked version 13; the pictures themselves do not.
        let text = r.to_toml();
        assert!(
            text.contains("version = 13") && text.contains("[pictures]"),
            "{text}"
        );
        let back = Recipe::from_toml(&text).unwrap();
        assert_eq!(back.pictures, r.pictures);
        assert_eq!(back.picture_ids(), vec![id.clone()]);
        // Not loaded: named as missing, and the jam passes the photo through.
        assert_eq!(back.missing_pictures(), vec![id.clone()]);
        assert!(back.missing_message().unwrap().contains("texture.png"));
        assert_eq!(back.render(&photo).unwrap().bytes, photo.bytes);

        // A name that is a path is refused.
        let mut bad = r.clone();
        bad.pictures.insert(id, "../texture.png".into());
        assert!(Recipe::from_toml(&bad.to_toml()).is_err());
    }

    /// A setlist with a named mask, a piece of it copied, and a jam on the
    /// copy only.
    const COLLAGE: &str = r#"format = "glitchrx-setlist"
version = 15

[[mask]]
name = "Coat"

[[mask.op]]
shape = "rect"
center = [0.25, 0.5]
size = [0.2, 0.2]

[[piece]]
mask = 1
center = [0.25, 0.5]

[[piece.copy]]
offset = [0.5, 0.0]

[[jam]]
effect = "collage"
effect_version = 1
seed = 1
pieces = [1]

[[jam]]
effect = "invert"
effect_version = INVERT
seed = 1

[[jam.mask.op]]
shape = "piece"
piece = 1
"#;

    fn collage() -> Recipe {
        let v = effects::lookup("invert").unwrap().version.to_string();
        Recipe::from_toml(&COLLAGE.replace("INVERT", &v)).unwrap()
    }

    fn pixel(r: &Raster, x: usize, y: usize) -> &[u8] {
        &r.bytes[(y * r.width + x) * 3..][..3]
    }

    #[test]
    fn a_glitch_goes_with_the_copy_of_a_piece() {
        let photo = ramp(100, 60);
        let r = collage();
        assert_eq!(r.needed_version(), 15);
        assert_eq!(Recipe::from_toml(&r.to_toml()).unwrap(), r);
        let out = r.render(&photo).unwrap();
        // What invert makes of a color, wherever it is (on samples, not
        // quite 255 less it).
        let not = |p: &[u8]| {
            let mut one = Raster::new(1, 1, p.to_vec());
            let mut alone = r.clone();
            alone.steps.remove(0);
            alone.steps[0].mask = None;
            alone.apply(&mut one).unwrap();
            one.bytes
        };
        // The copy, 50 pixels to the right, inverted; the original as it was.
        assert_eq!(pixel(&out, 75, 30), not(pixel(&photo, 25, 30)));
        assert_eq!(pixel(&out, 25, 30), pixel(&photo, 25, 30));
        assert_eq!(pixel(&out, 50, 30), pixel(&photo, 50, 30));

        // Dragged, both follow.
        let mut moved = r.clone();
        moved.pieces[0].copies[0].offset = [0.5, 0.25];
        let out = moved.render(&photo).unwrap();
        assert_eq!(pixel(&out, 75, 45), not(pixel(&photo, 25, 30)));

        // The Collage jam gone, the glitch stays where it was.
        let mut gone = r.clone();
        gone.steps.remove(0);
        let out = gone.render(&photo).unwrap();
        assert_eq!(pixel(&out, 75, 30), not(pixel(&photo, 75, 30)));

        // On the original instead, or on both.
        for (which, here, there) in [("original", true, false), ("both", true, true)] {
            let text = r
                .to_toml()
                .replace("which = \"copy\"", &format!("which = \"{which}\""));
            let out = Recipe::from_toml(&text).unwrap().render(&photo).unwrap();
            assert_eq!(
                pixel(&out, 25, 30) != pixel(&photo, 25, 30),
                here,
                "{which}"
            );
            assert_eq!(
                pixel(&out, 75, 30) != pixel(&photo, 25, 30),
                there,
                "{which}"
            );
        }

        // At 16 bits, the same picture.
        let wide = r.render(&photo.to_16()).unwrap();
        assert_eq!(wide.to_8(), r.render(&photo).unwrap());
    }

    /// Two pieces, their copies on one spot: the order in the file decides,
    /// and is written back. A step with no pieces changes nothing.
    #[test]
    fn a_step_holds_many_pieces_in_order() {
        let photo = ramp(100, 60);
        let mut r = collage();
        r.steps.truncate(1);
        let mut second = r.masks[0].clone();
        let crate::mask::Shape::Rect { center, .. } = &mut second.ops[0].shape else {
            panic!("a box");
        };
        *center = [0.45, 0.2];
        r.masks.push(second);
        let mut piece = r.pieces[0].clone();
        piece.mask = 2;
        piece.center = [0.45, 0.2];
        piece.copies[0].offset = [0.3, 0.3];
        r.pieces.push(piece);
        r.steps[0].pieces = vec![1, 2];
        for (order, from) in [
            (vec![], (45, 12)),
            (vec![[2, 1], [1, 1]], (25, 30)),
            (vec![[2, 1]], (25, 30)),
        ] {
            r.steps[0].order = order;
            let back = Recipe::from_toml(&r.to_toml()).unwrap();
            assert_eq!(back, r);
            let out = back.render(&photo).unwrap();
            assert_eq!(pixel(&out, 75, 30), pixel(&photo, from.0, from.1));
        }
        r.steps[0].pieces.clear();
        r.steps[0].order.clear();
        let back = Recipe::from_toml(&r.to_toml()).unwrap();
        assert_eq!(back.render(&photo).unwrap(), photo);
    }

    #[test]
    fn a_crop_shows_the_same_collage() {
        let photo = ramp(100, 60);
        let mut r = collage();
        let whole = r.render(&photo).unwrap();
        r.crop = Some(Crop {
            x: 0.1,
            y: 0.1,
            w: 0.8,
            h: 0.8,
        });
        assert_eq!(r.render(&photo).unwrap(), whole.crop(10, 6, 80, 48));
    }

    /// "Bright", a named mask, used by two jams that invert. What the first
    /// inverts is dark by the second.
    fn bright(original: bool) -> Recipe {
        use crate::mask::{MaskOp, Mode, Shape};
        let mut r = collage();
        r.pieces.clear();
        r.masks[0].ops = vec![MaskOp::new(
            Shape::Brightness {
                low: 0.6,
                high: 1.0,
                soft: 0.0,
                original,
            },
            Mode::Add,
        )];
        let mut s = Step::new("invert", "", 1).unwrap();
        s.mask = Some(Mask {
            ops: vec![MaskOp::new(Shape::Mask { mask: 1 }, Mode::Add)],
            ..Mask::default()
        });
        r.steps = vec![s.clone(), s];
        r
    }

    #[test]
    fn listed_masks_are_shared_and_read_what_they_say() {
        let photo = ramp(100, 60);
        // What the first jam changes, and what the second does after it.
        let changed = |original| {
            let mut r = bright(original);
            let twice = r.render(&photo).unwrap();
            r.steps.pop();
            let once = r.render(&photo).unwrap();
            [(&photo, &once), (&once, &twice)].map(|(a, b)| {
                let pairs = a.bytes.chunks(3).zip(b.bytes.chunks(3));
                pairs.map(|(a, b)| a != b).collect::<Vec<_>>()
            })
        };
        // Of the original: both jams cover the same pixels.
        let [first, second] = changed(true);
        assert!(first.contains(&true) && first.contains(&false));
        assert!(first == second);
        // At the step: nothing is bright any more by the second.
        let [at_first, at_second] = changed(false);
        assert!(at_first == first && !at_second.contains(&true));
    }

    const WORDS: &str = "words = \"# Hi\\nthere\"\nfont = \"anton\"\nsize = 0.2\n\
                         at = [0.3, 0.3]\nwidth = 0.6\n";

    /// A setlist of one jam, with a table of its own.
    fn worded(effect: &str, table: &str) -> Recipe {
        let head = "format = \"glitchrx-setlist\"\nversion = 18\n[[jam]]\neffect = ";
        Recipe::from_toml(&format!(
            "{head}\"{effect}\"\neffect_version = 1\nseed = 1\n{table}"
        ))
        .unwrap()
    }

    fn plain_photo(w: usize, h: usize) -> Raster<u8> {
        Raster::new(w, h, (0..w * h * 3).map(|i| 60 + (i % 90) as u8).collect())
    }

    #[test]
    fn a_text_jam_draws_its_words_at_either_depth() {
        let r = worded("text", &format!("[jam.text]\n{WORDS}color = \"#ff8000\"\n"));
        let photo = plain_photo(200, 120);
        let out = r.render(&photo).unwrap();
        let ink = out.bytes.chunks_exact(3).filter(|p| *p == [255, 128, 0]);
        assert!(ink.count() > 200, "solid inside the letters");
        let untouched = |p: &(&[u8], &[u8])| p.0 == p.1;
        let same = out.bytes.chunks(3).zip(photo.bytes.chunks(3));
        assert!(
            same.filter(untouched).count() > 12_000,
            "and the rest left alone"
        );
        let wide = r.render(&photo.to_16()).unwrap().to_8();
        let off = wide.bytes.iter().zip(&out.bytes);
        assert!(off.map(|(a, b)| a.abs_diff(*b)).max().unwrap() <= 1);

        // Written as it was read, in the version that has words.
        let text = r.to_toml();
        assert!(
            text.contains("version = 18") && text.contains("[jam.text]"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        // Nothing typed yet: nothing changes.
        assert_eq!(worded("text", "").render(&photo).unwrap(), photo);
    }

    #[test]
    fn a_jam_works_through_letters() {
        let op = format!("[[jam.mask.op]]\nshape = \"text\"\n{WORDS}");
        let r = worded("invert", &op);
        assert_eq!(r.needed_version(), 18);
        assert_eq!(Recipe::from_toml(&r.to_toml()).unwrap(), r);
        let photo = plain_photo(200, 120);
        let (inside, all) = (
            r.render(&photo).unwrap(),
            worded("invert", "").render(&photo),
        );
        let all = all.unwrap();
        // Everywhere but the letters: the two halves of the same mask.
        let around = worded("invert", &format!("[jam.mask]\ninvert = true\n{op}"));
        let around = around.render(&photo).unwrap();
        let mut seen = [0; 2];
        for (i, was) in photo.bytes.iter().enumerate() {
            seen[0] += usize::from(inside.bytes[i] == all.bytes[i] && around.bytes[i] == *was);
            seen[1] += usize::from(inside.bytes[i] == *was && around.bytes[i] == all.bytes[i]);
        }
        assert!(seen[0] > 600 && seen[1] > 40_000, "{seen:?}");
        // Named in the setlist's own list, it says so too.
        let mut listed = Recipe::default();
        listed.masks.push(Listed {
            name: "Title".into(),
            invert: false,
            ops: r.steps[0].mask.clone().unwrap().ops,
        });
        assert_eq!(listed.needed_version(), 18);
    }

    #[test]
    fn a_crop_keeps_words_where_they_were() {
        let mut r = worded("text", &format!("[jam.text]\n{WORDS}color = \"#ff8000\"\n"));
        let photo = plain_photo(200, 120);
        let whole = r.render(&photo).unwrap();
        r.crop = Some(Crop {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        });
        let cut = whole.crop(50, 30, 100, 60);
        let off = r.render(&photo).unwrap();
        let off = off.bytes.iter().zip(&cut.bytes);
        assert!(off.map(|(a, b)| a.abs_diff(*b)).max().unwrap() <= 1);
    }

    #[test]
    fn a_shape_jam_draws_its_shape_and_the_jams_after_it_change_it() {
        const RECT: &str = "[jam.shape]\nshape = \"rect\"\ncenter = [0.5, 0.5]\n\
                            size = [0.4, 0.2]\nfill = \"#ff8000\"\n";
        let mut r = worded("shape", RECT);
        let photo = plain_photo(200, 120);
        let out = r.render(&photo).unwrap();
        let at =
            |r: &Raster<u8>, x: usize, y: usize| r.bytes[(y * r.width + x) * 3..][..3].to_vec();
        assert_eq!(at(&out, 100, 60), [255, 128, 0]);
        assert_eq!(at(&out, 55, 60), at(&photo, 55, 60));
        // Exactly 80 x 40, at either depth.
        let inked = |r: &Raster<u8>| r.bytes.chunks(3).filter(|p| *p == [255, 128, 0]).count();
        assert_eq!(inked(&out), 80 * 40);
        assert_eq!(r.render(&photo.to_16()).unwrap().to_8(), out);
        let text = r.to_toml();
        assert!(
            text.contains("version = 18") && text.contains("[jam.shape]"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);

        // A crop leaves it where it was, border and all.
        r.steps[0].shape.as_mut().unwrap().line = 0.02;
        r.steps[0].shape.as_mut().unwrap().line_color = Some(crate::text::Rgb([16, 32, 48]));
        let whole = r.render(&photo).unwrap();
        r.crop = Some(Crop {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        });
        let off = r.render(&photo).unwrap();
        let cut = whole.crop(50, 30, 100, 60);
        let off = off.bytes.iter().zip(&cut.bytes);
        assert!(off.map(|(a, b)| a.abs_diff(*b)).max().unwrap() <= 1);
        r.crop = None;

        // A jam after it works on it too, as on the rest.
        r.steps.push(worded("invert", "").steps.remove(0));
        let after = worded("invert", "").render(&whole).unwrap();
        assert_eq!(r.render(&photo).unwrap(), after);
        assert_ne!(after, whole);

        // None drawn yet: nothing changes. Nor may another jam have one.
        assert_eq!(worded("shape", "").render(&photo).unwrap(), photo);
        let head = "format = \"glitchrx-setlist\"\nversion = 18\n[[jam]]\neffect = \"invert\"\n";
        let wrong = Recipe::from_toml(&format!("{head}effect_version = 1\nseed = 1\n{RECT}"));
        let wrong = wrong.unwrap_err().to_string();
        assert!(wrong.contains("only a shape jam"), "{wrong}");
    }

    #[test]
    fn a_paper_goes_round_the_finished_picture() {
        let plain = worded("invert", "");
        let table = "[paper]\nborder = [0.1, 0.0, 0.1, 0.2]\ncolor = \"#ffffff\"\n";
        let mut r = worded("invert", table);
        let photo = plain_photo(200, 120);
        let out = r.render(&photo).unwrap();
        assert_eq!((out.width, out.height), (240, 160));
        assert_eq!(r.output_size(200, 120), (240, 160));
        assert_eq!(r.bare_size(200, 120), (200, 120));
        // What a jam gets has no paper round it yet.
        assert_eq!(
            r.upto(1).render(&photo).unwrap(),
            plain.render(&photo).unwrap()
        );
        // The jam worked on the photo, and not on the paper.
        assert_eq!(out.crop(20, 0, 200, 120), plain.render(&photo).unwrap());
        assert!(out.crop(0, 120, 240, 40).bytes.iter().all(|&v| v == 255));
        let text = r.to_toml();
        assert!(
            text.contains("version = 18") && text.contains("[paper]"),
            "{text}"
        );
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        assert!(!plain.to_toml().contains("paper"));

        // Round what a crop of the result leaves, whatever the work size.
        r.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        });
        r.crop_result = true;
        r.work_size = Some(100);
        for back in [false, true] {
            r.scale_back = back;
            let out = r.render(&photo).unwrap();
            let size = r.output_size(200, 120);
            assert_eq!((out.width, out.height), size);
            assert_eq!(size, if back { (124, 144) } else { (62, 72) });
        }
    }

    #[test]
    fn words_in_the_wrong_place_are_refused() {
        let read = |effect: &str, table: &str| {
            let head = "format = \"glitchrx-setlist\"\nversion = 18\n[[jam]]\neffect = ";
            Recipe::from_toml(&format!(
                "{head}\"{effect}\"\neffect_version = 1\nseed = 1\n[jam.text]\n{table}"
            ))
            .unwrap_err()
            .to_string()
        };
        let good = format!("{WORDS}color = \"#ff8000\"\n");
        assert!(read("invert", &good).contains("only a text jam"));
        assert!(read("text", &good.replace("#ff8000", "red")).contains("not a color"));
        assert!(read("text", &good.replace("anton", "arial")).contains("no font `arial`"));
    }

    #[test]
    fn only_a_listed_mask_that_reads_its_step_needs_version_17() {
        let photo = ramp(100, 60);
        assert_eq!(bright(true).needed_version(), 15);
        let r = bright(false);
        assert_eq!(r.needed_version(), 17);
        let text = r.to_toml();
        assert!(text.contains("version = 17"), "{text}");
        assert_eq!(Recipe::from_toml(&text).unwrap(), r);
        // Before that version it read the original, and still does.
        for v in [15, 16] {
            let old = Recipe::from_toml(&text.replace("version = 17", &format!("version = {v}")));
            let old = old.unwrap();
            assert_eq!(old, bright(true));
            assert!(old.render(&photo).unwrap() == bright(true).render(&photo).unwrap());
        }
        assert!(r.render(&photo).unwrap() != bright(true).render(&photo).unwrap());
    }

    #[test]
    fn a_piece_is_always_cut_from_the_original() {
        let photo = ramp(100, 60);
        let made = |original| {
            let mut r = collage();
            r.masks[0].ops = bright(original).masks[0].ops.clone();
            // Dark by the time the collage and the jam after it run.
            r.steps.insert(0, Step::new("invert", "", 1).unwrap());
            r.render(&photo).unwrap()
        };
        assert!(made(false) == made(true));
    }

    #[test]
    fn broken_lists_are_refused() {
        let v = effects::lookup("invert").unwrap().version.to_string();
        let good = COLLAGE.replace("INVERT", &v);
        let refused = |from: &str, to: &str, why: &str| {
            assert!(good.contains(from), "{from}");
            let err = Recipe::from_toml(&good.replacen(from, to, 1)).unwrap_err();
            assert!(err.to_string().contains(why), "{err}");
        };
        refused("pieces = [1]", "pieces = [2]", "no piece 2");
        refused("pieces = [1]", "pieces = [1, 1]", "twice");
        refused("pieces = [1]", "piece = 1", "piece");
        for (order, why) in [
            ("[[2, 1]]", "does not hold piece 2"),
            ("[[1, 2]]", "no copy 2"),
            ("[[1, 1], [1, 1]]", "twice"),
        ] {
            refused(
                "pieces = [1]",
                &format!("pieces = [1]\norder = {order}"),
                why,
            );
        }
        refused("pieces = [1]", "order = [[1, 1]]", "does not hold piece 1");
        refused(
            "shape = \"piece\"\npiece = 1",
            "shape = \"mask\"\nmask = 0",
            "no mask 0",
        );
        refused("[[piece]]\nmask = 1", "[[piece]]\nmask = 3", "no mask 3");
        refused(
            "offset = [0.5, 0.0]",
            "offset = [0.5, 0.0]\nscale = 0.0",
            "scale",
        );
        refused(
            "shape = \"rect\"\ncenter = [0.25, 0.5]\nsize = [0.2, 0.2]",
            "shape = \"mask\"\nmask = 1",
            "uses itself",
        );
        refused("effect = \"collage\"", "effect = \"pixelsort\"", "");
        // Masks that double at every step: refused before they fill memory.
        let mut doubling = String::new();
        for i in 1..40 {
            let part = format!("[[mask.op]]\nshape = \"mask\"\nmask = {}\n", i + 1);
            doubling += &format!("[[mask]]\nname = \"m\"\n{part}{part}");
        }
        doubling += "[[mask]]\nname = \"last\"\n";
        let text = format!("format = \"glitchrx-setlist\"\nversion = 15\n{doubling}");
        let err = Recipe::from_toml(&text).unwrap_err();
        assert!(err.to_string().contains("too large"), "{err}");
    }

    /// Kept in a smush or not, the masks below it read the photo; after a
    /// one-way smush, its picture.
    #[test]
    fn a_smush_keeps_what_the_masks_read() {
        use crate::mask::{MaskOp, Mode, Shape};
        let photo = ramp(100, 60);
        let mut r = collage();
        r.steps[1].mask = Some(Mask {
            ops: vec![MaskOp::new(
                Shape::Brightness {
                    low: 0.5,
                    high: 1.0,
                    soft: 0.1,
                    original: true,
                },
                Mode::Add,
            )],
            ..Mask::default()
        });
        let whole = r.render(&photo).unwrap();
        let smushed = |keep: bool| {
            let mut s = r.clone();
            let below = s.steps.split_off(1);
            let picture = Picture::Eight(s.render(&photo).unwrap());
            let jams = if keep { s.steps } else { Vec::new() };
            s.steps = below;
            s.smush = Some(Smush::new(Arc::new(picture), 1, jams));
            s.render(&photo).unwrap()
        };
        assert_eq!(smushed(true), whole);
        // The copy's light is its own now, not what was under it.
        assert_ne!(smushed(false), whole);
    }
}

#[cfg(test)]
mod heard_tests {
    use super::*;

    /// A preview and the full picture trace the same part of the photo.
    #[test]
    fn a_trace_lies_on_the_same_place_at_any_size() {
        let p = Step::new("echo", "", 7).unwrap();
        let p = p.prepare(Encoding::U8, 1).unwrap();
        for (w, h) in [(136, 91), (1290, 860), (6240, 4160)] {
            let units = Units::full(w, h);
            let (at, step) = p.trace_at(&(0..w * h * 3), &units);
            let x = (at % (w * 3)) as f64 / (w * 3) as f64;
            let y = (at / (w * 3)) as f64 / h as f64;
            let long = (TRACE_FRAMES * step) as f64 / (w * 3) as f64;
            assert!(
                (x - 0.25).abs() < 0.01 && (y - 0.5).abs() < 0.01,
                "{w}: {x} {y}"
            );
            assert!((0.4..0.55).contains(&long), "{w}: {long}");
        }
    }

    /// Listening changes nothing, and what is heard is what was there: the
    /// input's own bytes before the jam, the output's after.
    #[test]
    fn what_is_heard_is_what_ran() {
        let (w, h) = (64, 48);
        let input: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let units = Units::full(w, h);
        for (effect, params) in [("echo", ""), ("shift", "hits=5"), ("bitcrush", "bits=3")] {
            for (encoding, channels) in [
                (Encoding::U8, 1),
                (Encoding::S16Le, 2),
                (Encoding::S24Be, 1),
            ] {
                let p = Step::new(effect, params, 7)
                    .unwrap()
                    .prepare(encoding, channels)
                    .unwrap();
                let (mut plain, mut listened) = (input.clone(), input.clone());
                p.apply(&mut plain, &units, NEVER).unwrap();
                let mut heard = None;
                p.apply_heard(&mut listened, &units, NEVER, &mut heard)
                    .unwrap();
                assert_eq!(plain, listened);
                let x = heard.unwrap();
                let at = x.at..x.at + x.before.len();
                assert_eq!(x.at % p.frame(), 0, "{effect}: whole frames");
                assert_eq!(x.stream, input.len());
                assert_eq!(x.changed, x.before != x.after);
                assert!(x.before.len() <= HEARD_KEEP && !x.before.is_empty());
                assert_eq!(x.after, listened[at.clone()]);
                // Windows may overlap (shift's hits): one alone reads the input.
                let t = &x.trace;
                assert_eq!(t.step % 3, 1);
                assert_eq!(t.before.len(), t.after.len());
                assert!(!t.before.is_empty());
                let kept = t.after.chunks_exact(p.frame()).enumerate();
                for (i, f) in kept {
                    let from = t.at + i * t.step * p.frame();
                    assert_eq!(f, &listened[from..from + p.frame()]);
                }
                if x.window.1 == 1 {
                    assert_eq!(x.before, input[at]);
                }
            }
        }
    }
}
