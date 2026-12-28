//! JSON shapes exchanged with the browser.
//!
//! The GUI speaks JSON, not TOML. These types translate between the two and
//! keep one quirk out of the frontend: **seeds travel as strings**. A step
//! seed is a full `u64`, and JavaScript numbers lose precision above 2^53, so
//! a seed sent as a JSON number could silently change on the way back.

use std::collections::BTreeMap;

use glitchrx_core::codec::Image;
use glitchrx_core::collage::Piece;
use glitchrx_core::effects::{self, REGISTRY};
use glitchrx_core::group::Group;
use glitchrx_core::layout::Layout;
use glitchrx_core::mask::{Listed, Mask};
use glitchrx_core::params::Kind;
use glitchrx_core::raster::Depth;
use glitchrx_core::raw::{self, Develop};
use glitchrx_core::recipe::{Crop, Frame};
use glitchrx_core::smush::Smush;
use glitchrx_core::{Encoding, Recipe, Result, Step};
use serde::{Deserialize, Serialize};

/// A recipe as the GUI holds it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecipeDto {
    /// Recipe-wide sample encoding; a step may override it in its params.
    #[serde(default)]
    pub encoding: Encoding,
    #[serde(default = "one")]
    pub channels: usize,
    /// The order steps read the bytes in (`Recipe::layout`, 0.10.0):
    /// `bmp+8bit` and the like, absent for normal; a step may override it.
    #[serde(default, skip_serializing_if = "Layout::is_normal")]
    pub layout: Layout,
    /// The canvas the steps run on (see `Recipe::work_size`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_size: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scale_back: bool,
    /// The photo's file name, recorded in saved recipes (`Recipe::source`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The part of the photo kept, as shares of it (see `Recipe::crop`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    /// The paper the finished picture lies on (`Recipe::paper`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<glitchrx_core::paper::Paper>,
    /// The crop frames the finished picture (`Recipe::crop_result`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crop_result: bool,
    /// Which way up the photo is, and its tilts (`Recipe::frame`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    /// Bits per channel the steps run at (`Recipe::depth`, D-97): 16, or
    /// absent for 8.
    #[serde(default, skip_serializing_if = "Depth::is_eight")]
    pub depth: Depth,
    /// How a raw is developed (`Recipe::develop`, D-98): absent for as
    /// shot by the first look. The GUI has no controls for it; it sends the
    /// version the raw opened with, and keeps what a loaded setlist or
    /// project brought.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "page_develop"
    )]
    pub develop: Option<Develop>,
    /// The setlist's pictures (`Recipe::pictures`): fingerprint to name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<String, String>,
    /// The setlist's sounds (`Recipe::sounds`): fingerprint to name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sounds: BTreeMap<String, String>,
    /// Groups of jams (`Recipe::groups`, 0.10.0); a step names its own
    /// with `group`, counted from 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// The setlist's named masks and pieces (`Recipe::masks` and `pieces`,
    /// 0.12.0); jams and mask parts name them by number, from 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<Listed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
    /// The jams at the top pressed into one picture (`Recipe::smush`,
    /// 0.10.0); `steps` are the jams below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smush: Option<SmushDto>,
    #[serde(default)]
    pub steps: Vec<StepDto>,
}

/// A smush (`glitchrx_core::smush::Smush`): its picture by fingerprint,
/// held by the server; how many jams went in; the kept ones.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SmushDto {
    pub picture: String,
    pub count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jams: Vec<StepDto>,
}

fn one() -> usize {
    1
}

/// The page's raw settings. One that sends no version means the developing of
/// a setlist that does not say (not 1, as a setlist's bare table does, whose
/// Highlights ran the other way).
fn page_develop<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<Develop>, D::Error> {
    let Some(mut v) = Option::<serde_json::Value>::deserialize(de)? else {
        return Ok(None);
    };
    if let Some(table) = v.as_object_mut() {
        table
            .entry("version")
            .or_insert_with(|| raw::UNRECORDED.into());
    }
    serde_json::from_value(v)
        .map(Some)
        .map_err(serde::de::Error::custom)
}

/// The last part of a path-like name (either slash), at most 255 bytes.
fn source_name(s: &str) -> String {
    let name = s.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let mut end = name.len().min(255);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_string()
}

impl Default for RecipeDto {
    fn default() -> Self {
        RecipeDto {
            encoding: Encoding::default(),
            channels: 1,
            layout: Layout::Normal,
            work_size: None,
            scale_back: false,
            source: None,
            crop: None,
            crop_result: false,
            paper: None,
            frame: None,
            depth: Depth::Eight,
            develop: None,
            pictures: BTreeMap::new(),
            sounds: BTreeMap::new(),
            groups: Vec::new(),
            masks: Vec::new(),
            pieces: Vec::new(),
            smush: None,
            steps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StepDto {
    pub effect: String,
    /// Absent means "this build's version" (a step made in the GUI).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_version: Option<u32>,
    pub seed: SeedText,
    /// The jam's own name (D-82); absent shows the effect's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Parameter overrides as text; defaults are omitted. Also carries the
    /// step keys `encoding`, `channels` and `opacity`.
    #[serde(default)]
    pub params: BTreeMap<String, String>,
    /// Where the result shows; absent means everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Mask>,
    /// A pull step's strokes and pins, in the order made (SPEC 8.2, D-68);
    /// absent for every other step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pull: Vec<glitchrx_core::pull::Mark>,
    /// Pins sent apart, as pages before D-68 did (a tab left open across
    /// an update): read only, and run after the strokes, as they were then.
    #[serde(default, skip_serializing)]
    pub pin: Vec<glitchrx_core::pull::Pin>,
    /// A collage step's pieces (`Step::pieces`), counted from 1, and how
    /// their copies lie on each other (`Step::order`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<[usize; 2]>,
    /// A text step's words (`Step::text`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<glitchrx_core::text::Lettering>,
    /// A `shape` step's shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<glitchrx_core::shape::Drawn>,
    /// The group the jam is in (`Step::group`): its place in `groups`,
    /// counted from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<usize>,
}

/// A seed that is written as a JSON string but also accepted as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedText(pub u64);

impl Serialize for SeedText {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for SeedText {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Num(u64),
            Text(String),
        }
        match Raw::deserialize(d)? {
            Raw::Num(n) => Ok(SeedText(n)),
            Raw::Text(t) => {
                t.trim().parse().map(SeedText).map_err(|_| {
                    serde::de::Error::custom(format!("seed `{t}` is not a whole number"))
                })
            }
        }
    }
}

impl RecipeDto {
    /// Build and validate a core recipe.
    pub fn to_recipe(&self) -> Result<Recipe> {
        let steps = Self::core_steps(&self.steps)?;
        let smush = match &self.smush {
            Some(s) => Some(Smush {
                picture: s.picture.clone(),
                count: s.count,
                jams: Self::core_steps(&s.jams)?,
                loaded: Default::default(),
            }),
            None => None,
        };
        let r = Recipe {
            encoding: self.encoding,
            channels: self.channels,
            layout: self.layout,
            work_size: self.work_size,
            scale_back: self.scale_back,
            // A name only: anything with a folder in it is cut to its last part.
            source: self
                .source
                .as_deref()
                .map(source_name)
                .filter(|s| !s.is_empty()),
            crop: self.crop,
            crop_result: self.crop_result,
            paper: self.paper.clone(),
            // A level frame is none, as the file leaves it out.
            frame: self.frame.filter(|f| !f.is_level()),
            depth: self.depth,
            develop: raw::read(self.develop)?,
            // Names only, as for the source.
            pictures: self
                .pictures
                .iter()
                .map(|(id, n)| (id.clone(), source_name(n)))
                .collect(),
            sounds: self
                .sounds
                .iter()
                .map(|(id, n)| (id.clone(), source_name(n)))
                .collect(),
            smush,
            groups: self
                .groups
                .iter()
                .map(|g| Group {
                    // Blank means no name of its own.
                    name: g
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string),
                    ..g.clone()
                })
                .collect(),
            masks: self.masks.clone(),
            pieces: self.pieces.clone(),
            steps,
            ..Recipe::default()
        };
        r.validate()?; // fail fast with a message naming the step
        Ok(r)
    }

    /// The GUI's jams as core steps, each brought up to its effect's
    /// current version.
    fn core_steps(steps: &[StepDto]) -> Result<Vec<Step>> {
        steps
            .iter()
            .map(|s| {
                let info = effects::lookup(&s.effect)?;
                let mut step = Step {
                    effect: s.effect.clone(),
                    effect_version: s.effect_version.unwrap_or(info.version),
                    seed: s.seed.0,
                    // Blank means no name of its own.
                    name: s
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string),
                    params: s.params.clone(),
                    mask: s.mask.clone(),
                    pull: s
                        .pull
                        .iter()
                        .cloned()
                        .chain(s.pin.iter().cloned().map(Into::into))
                        .collect(),
                    pieces: s.pieces.clone(),
                    order: s.order.clone(),
                    text: s.text.clone(),
                    shape: s.shape.clone(),
                    group: s.group,
                };
                step.upgrade(); // an older step keeps its picture (D-56)
                Ok(step)
            })
            .collect()
    }

    pub fn from_recipe(r: &Recipe) -> RecipeDto {
        RecipeDto {
            encoding: r.encoding,
            channels: r.channels,
            layout: r.layout,
            work_size: r.work_size,
            scale_back: r.scale_back,
            source: r.source.clone(),
            crop: r.crop,
            crop_result: r.crop_result,
            paper: r.paper.clone(),
            frame: r.frame,
            depth: r.depth,
            develop: r.develop,
            pictures: r.pictures.clone(),
            sounds: r.sounds.clone(),
            groups: r.groups.clone(),
            masks: r.masks.clone(),
            pieces: r.pieces.clone(),
            smush: r.smush.as_ref().map(|s| SmushDto {
                picture: s.picture.clone(),
                count: s.count,
                jams: s.jams.iter().map(StepDto::from_step).collect(),
            }),
            steps: r.steps.iter().map(StepDto::from_step).collect(),
        }
    }
}

impl StepDto {
    fn from_step(s: &Step) -> StepDto {
        StepDto {
            effect: s.effect.clone(),
            effect_version: Some(s.effect_version),
            seed: SeedText(s.seed),
            name: s.name.clone(),
            params: s.params.clone(),
            mask: s.mask.clone(),
            pull: s.pull.clone(),
            pin: Vec::new(),
            pieces: s.pieces.clone(),
            order: s.order.clone(),
            text: s.text.clone(),
            shape: s.shape.clone(),
            group: s.group,
        }
    }
}

/// The effect registry, for building the step editor.
#[derive(Debug, Serialize)]
pub struct EffectDto {
    pub id: &'static str,
    pub version: u32,
    /// Picker section: "audio", "data", "filter", "pixel" or "adjust". Pixel and adjust effects ignore
    /// the encoding and channels.
    pub group: &'static str,
    /// The Audacity effect this one follows.
    pub audacity: &'static str,
    pub summary: &'static str,
    pub details: &'static str,
    /// Draws random numbers inside each window (see `EffectInfo`).
    pub random_within: bool,
    /// A scaled preview cannot match; render exactly when idle.
    pub exact_preview: bool,
    /// Drawn by hand (`pull`): the step holds strokes, has no placement and
    /// no seed, and the GUI edits it in its own mode (SPEC 8.2).
    pub strokes: bool,
    /// What single values of a choice setting do (invert's modes), for
    /// More info: `param`, `value`, `text`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<NoteDto>,
    pub params: Vec<ParamDto>,
    /// How steps from older versions become current (D-56), for recipes
    /// the GUI kept in the browser.
    pub upgrades: Vec<UpgradeDto>,
    /// Tabs that each keep their own values (Color balance, Hue and
    /// saturation, Curves, Levels): the editor shows one tab's settings at
    /// a time and dots the changed ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<TabsDto>,
}

#[derive(Debug, Serialize)]
pub struct TabsDto {
    pub names: &'static [&'static str],
    /// The tab whose settings keep their plain names; the others' are
    /// `TAB_NAME`.
    pub master: Option<&'static str>,
    pub params: &'static [&'static str],
    /// Several tabs selected at once, edited together.
    pub multi: bool,
}

#[derive(Debug, Serialize)]
pub struct NoteDto {
    pub param: &'static str,
    pub value: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Serialize)]
pub struct UpgradeDto {
    pub to: u32,
    pub fill: BTreeMap<&'static str, &'static str>,
    /// The old parameter whose choice the values move into, and its
    /// default (`glitchrx_core::effects::IntoTabs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub into_tabs: Option<IntoTabsDto>,
}

#[derive(Debug, Serialize)]
pub struct IntoTabsDto {
    pub by: &'static str,
    pub default: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ParamDto {
    pub name: &'static str,
    /// `int`, `float`, `size`, `region` or `choice`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<&'static [&'static str]>,
    pub default: &'static str,
    pub help: &'static str,
    /// True for the shared placement parameters (`region`, `hits`, `len`),
    /// which the UI tucks away under "placement".
    pub placement: bool,
}

pub fn effects() -> Vec<EffectDto> {
    REGISTRY
        .iter()
        .map(|e| {
            let own = e.params.len();
            EffectDto {
                id: e.id,
                version: e.version,
                group: e.group.name(),
                audacity: e.audacity,
                summary: e.summary,
                details: e.details,
                random_within: e.random_within,
                exact_preview: e.exact_preview,
                strokes: e.strokes,
                notes: e
                    .notes
                    .iter()
                    .map(|n| NoteDto {
                        param: n.param,
                        value: n.value,
                        text: n.text,
                    })
                    .collect(),
                upgrades: e
                    .upgrades
                    .iter()
                    .map(|u| UpgradeDto {
                        to: u.to,
                        fill: u.fill.iter().copied().collect(),
                        into_tabs: u.into_tabs.map(|i| IntoTabsDto {
                            by: i.by,
                            default: i.default,
                        }),
                    })
                    .collect(),
                tabs: e.tabs.map(|t| TabsDto {
                    names: t.names,
                    master: t.master,
                    params: t.params,
                    multi: t.multi,
                }),
                params: e
                    .all_params()
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let (kind, min, max, choices) = match p.kind {
                            Kind::Int { min, max } => {
                                ("int", Some(min as f64), Some(max as f64), None)
                            }
                            Kind::Float { min, max } => ("float", Some(min), Some(max), None),
                            Kind::Size => ("size", None, None, None),
                            Kind::Region => ("region", None, None, None),
                            Kind::Choice(c) => ("choice", None, None, Some(c)),
                            Kind::Set(c) => ("set", None, None, Some(c)),
                            Kind::Curve => ("curve", None, None, None),
                            Kind::EqCurve => ("eq-curve", None, None, None),
                            Kind::Picture => ("picture", None, None, None),
                            Kind::Sound => ("sound", None, None, None),
                        };
                        ParamDto {
                            name: p.name,
                            kind,
                            min,
                            max,
                            choices,
                            default: p.default,
                            help: p.help,
                            placement: i >= own,
                        }
                    })
                    .collect(),
            }
        })
        .collect()
}

/// A sample encoding, for the encoding pickers.
#[derive(Debug, Serialize)]
pub struct EncodingDto {
    pub id: &'static str,
    pub bytes: usize,
    pub describe: &'static str,
}

pub fn encodings() -> Vec<EncodingDto> {
    Encoding::ALL
        .iter()
        .map(|e| EncodingDto {
            id: e.name(),
            bytes: e.width(),
            describe: e.describe(),
        })
        .collect()
}

/// What the GUI shows about an opened photo.
#[derive(Debug, Serialize)]
pub struct DocDto {
    pub id: String,
    pub name: String,
    /// Path relative to `--root` when opened from the server.
    pub path: Option<String>,
    /// Upright size in pixels.
    pub width: usize,
    pub height: usize,
    /// `jpeg`, `png`, `tiff`, or a raw: `raf`, `cr2`, `dng`.
    pub format: &'static str,
    /// The EXIF orientation that was applied (1 = none).
    pub orientation: u8,
    pub has_icc: bool,
    /// The color profile's name, when it has one.
    pub profile: Option<String>,
    /// AVIF export keeps these colors (no profile, sRGB or Display P3).
    pub avif_keeps_profile: bool,
    pub file_len: usize,
    /// Raw RGB bytes the effects work on.
    pub raw_len: usize,
    /// Bits per channel in the file: 16 for a 16-bit TIFF or PNG or a raw,
    /// else 8.
    /// The GUI runs a photo's jams at its depth (D-97).
    pub depth: u8,
    /// For a raw: the developing (rx-raw's version, its look) of a setlist
    /// that does not say: today's for one opened fresh, its own for a
    /// project's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub developing: Option<u32>,
    /// Recipes on the server made on this photo, newest first (to offer
    /// "continue from"; see `recipes`).
    pub recipes: Vec<crate::recipes::Found>,
    /// Opened from a project (`.glrx`): its file name. `name` is then the
    /// original photo's.
    pub project: Option<String>,
    /// The project's recipe, when one was just opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<RecipeDto>,
}

impl DocDto {
    pub fn new(id: &str, name: &str, path: Option<String>, file_len: usize, img: &Image) -> DocDto {
        DocDto {
            id: id.into(),
            name: name.into(),
            path,
            width: img.raster.width,
            height: img.raster.height,
            format: img.format.name(),
            orientation: img.orientation,
            has_icc: img.icc.is_some(),
            profile: img
                .icc
                .as_deref()
                .and_then(glitchrx_core::avif::profile_name),
            avif_keeps_profile: glitchrx_core::avif::keeps_profile(img.icc.as_deref()),
            file_len,
            raw_len: img.raster.bytes.len(),
            depth: img.depth().bits() as u8,
            developing: None,
            recipes: Vec::new(),
            project: None,
            recipe: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_seeds_survive_json() {
        let big = u64::MAX - 12345;
        let dto = RecipeDto {
            steps: vec![StepDto {
                effect: "echo".into(),
                effect_version: None,
                seed: SeedText(big),
                name: None,
                params: BTreeMap::new(),
                mask: None,
                pull: Vec::new(),
                pin: Vec::new(),
                pieces: Vec::new(),
                order: Vec::new(),
                text: None,
                shape: None,
                group: None,
            }],
            ..RecipeDto::default()
        };
        let json = serde_json::to_string(&dto).unwrap();
        assert!(json.contains(&format!("\"{big}\"")), "{json}");
        let back: RecipeDto = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_recipe().unwrap().steps[0].seed, big);
        // Numbers are accepted too, for hand-written requests.
        let n: StepDto = serde_json::from_str(r#"{"effect":"echo","seed":7}"#).unwrap();
        assert_eq!(n.seed, SeedText(7));
    }

    #[test]
    fn recipe_round_trip_and_validation() {
        let json = r#"{"encoding":"ulaw","channels":2,"steps":[
            {"effect":"echo","seed":"5","params":{"decay":"0.7","encoding":"s16be"}},
            {"effect":"backwards","seed":"6"}]}"#;
        let dto: RecipeDto = serde_json::from_str(json).unwrap();
        let r = dto.to_recipe().unwrap();
        assert_eq!((r.encoding, r.channels), (Encoding::ULaw, 2));
        assert_eq!(r.steps.len(), 2);
        assert_eq!(RecipeDto::from_recipe(&r).to_recipe().unwrap(), r);
        // Fields from the 2a GUI (mode, restart) are ignored, not errors.
        let old: RecipeDto = serde_json::from_str(r#"{"mode":"safe","restart":"10%"}"#).unwrap();
        assert_eq!(old, RecipeDto::default());

        let bad = r#"{"steps":[{"effect":"echo","seed":"1","params":{"decay":"3"}}]}"#;
        let dto: RecipeDto = serde_json::from_str(bad).unwrap();
        assert!(dto.to_recipe().unwrap_err().to_string().contains("echo"));
    }

    #[test]
    fn registry_lists_placement_params_last() {
        let all = effects();
        assert_eq!(all.len(), REGISTRY.len());
        for e in &all {
            let names: Vec<_> = e
                .params
                .iter()
                .filter(|p| p.placement)
                .map(|p| p.name)
                .collect();
            // A pull's strokes are its placement.
            let expect: &[&str] = if e.strokes {
                &[]
            } else {
                &["region", "hits", "len"]
            };
            assert_eq!(names, expect, "{}", e.id);
        }
    }
}
