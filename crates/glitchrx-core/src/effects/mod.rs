//! Effects and their registry.
//!
//! Each effect follows one of Audacity's (SPEC 6). It works on one *window*
//! of the raster at a time, in one of two ways:
//!
//! - **Filters** (echo, delay, reverb, amplify, invert, bitcrush, phaser,
//!   wahwah, distort, compressor, limiter, the filters of `filters.rs`, the modulation effects
//!   of `modulation.rs` and the generators of `generate.rs`) read the
//!   window's bytes as audio samples in the step's encoding, process them as
//!   floating point, and clip them back to bytes ([`Window::filter`]). They
//!   stream in blocks, so even a whole 26 MP photo never sits in memory as
//!   floats.
//! - **Edits** (backwards, shift, shuffle, stutter) move whole samples
//!   around, like cut and paste in Audacity. They never change a sample's
//!   value, so they work on the bytes directly, a whole frame at a time.
//!   `speed` is in between: it reads samples at a new rate and
//!   interpolates, so it needs the whole window at once, like an edit.
//!
//! - **Pixel effects** (pixelsort) are not audio at all: they see the
//!   window as whole RGB pixels laid out in rows, so the step's encoding
//!   and channels do not apply, and their windows always cover whole
//!   pixels.
//!
//! Effects only ever write inside their window.

use crate::error::{Error, Result};
use crate::params::{Kind, ParamSpec, Params, Units};
use crate::rng::Rng;
use crate::samples::Encoding;

mod adjust;
mod amplify;
mod backwards;
mod balance;
mod bitcrush;
#[cfg(feature = "photo")]
mod channelmixer;
mod crossrow;
mod curves;
mod delay;
mod denoise;
mod distort;
mod drag;
mod dynamics;
mod echo;
mod eq;
mod filters;
mod freeze;
mod freqshift;
mod generate;
mod hsl;
mod invert;
mod levels;
#[cfg(feature = "photo")]
mod lighting;
mod modulation;
mod paulstretch;
mod phaser;
mod pitch;
mod pixelsort;
mod pluck;
mod reverb;
mod shift;
mod shuffle;
mod slide;
mod speed;
mod stutter;
mod tempo;
mod vocoder;
mod wahwah;

/// Samples processed per block by [`Window::filter`]; also how often a
/// render checks whether it has been cancelled.
const BLOCK: usize = 1 << 16;

/// A configured effect.
pub trait Effect: Send + Sync {
    /// Process one window. `rng` is this hit's own random stream.
    fn run(&self, w: &mut Window<'_>, rng: &mut Rng) -> Result<()>;

    /// True if this step works on whole RGB pixels although its effect's
    /// group works on samples: invert's color modes (D-84). Its windows
    /// then start on whole pixels, as a pixel effect's do.
    fn on_pixels(&self) -> bool {
        false
    }

    /// True if this step has its own way to run on 16-bit samples
    /// ([`Effect::run16`]). Only photo steps (those on whole pixels) are
    /// asked; every other step, and a photo step without one, runs on the
    /// picture rounded to 8 bits (D-97).
    fn sixteen(&self) -> bool {
        false
    }

    /// The picture this jam uses beside the photo (0.10.0): its
    /// fingerprint and how it fits the canvas. `None` for effects without
    /// one, and for a jam whose picture is not chosen yet.
    fn picture(&self) -> Option<(&str, crate::picture::Fit)> {
        None
    }

    /// The sound this jam uses in place of a picture (0.10.0 prototype):
    /// its fingerprint, how it covers the canvas, and where it starts, in
    /// seconds. A sound, when chosen and loaded, wins over the picture.
    fn sound(&self) -> Option<(&str, crate::sound::Reach, f64)> {
        None
    }

    /// Process one window with the jam's picture: `picture` holds the
    /// picture's bytes, fitted to the canvas, at the same places as
    /// `w.bytes`. Called instead of [`Effect::run`] when the effect names a
    /// picture and it is loaded.
    fn run_with(&self, w: &mut Window<'_>, _picture: &[u8], rng: &mut Rng) -> Result<()> {
        self.run(w, rng)
    }

    /// Process one window of 16-bit samples, laid out as the 8-bit bytes
    /// are (see `raster`). Called only when [`Effect::sixteen`] is true.
    fn run16(&self, _w: &mut Window<'_, u16>, _rng: &mut Rng) -> Result<()> {
        Err(Error::Unsupported("this effect has no 16-bit form".into()))
    }
}

/// A streaming sample processor; a fresh one is made for every window and
/// channel, so state (delay lines) never leaks between them.
pub trait Filter {
    fn process(&mut self, x: &mut [f64]);

    /// How many samples late the output comes (a lookahead's delay, 0.10.0).
    /// [`Window::filter`] makes up for it, as a DAW does for a plugin's
    /// latency: output `j` is written at sample `j - latency`, and
    /// [`Filter::flush`] gives the last `latency` samples. So nothing moves.
    fn latency(&self) -> usize {
        0
    }

    /// The `out.len()` (= latency) samples still held when the input ends.
    fn flush(&mut self, _out: &mut [f64]) {}
}

/// One window of the raster, as an effect sees it: bytes, or for a photo
/// step at 16 bits, `u16` samples in the same places.
pub struct Window<'a, S = u8> {
    /// The window's bytes (samples), a whole number of frames.
    pub bytes: &'a mut [S],
    /// Where the window starts in the raster, in bytes. Pixel effects use
    /// it to find rows and columns; for them it is a multiple of 3.
    pub start: usize,
    pub encoding: Encoding,
    /// 1 (mono), 2 (stereo: samples alternate left/right) or 3 (one channel
    /// per color: with 8-bit samples, R, G and B each processed alone).
    pub channels: usize,
    /// Converts sizes for this raster (full resolution or a preview).
    pub units: &'a Units,
    pub cancel: crate::recipe::Cancel<'a>,
}

impl Window<'_> {
    /// Bytes per frame: one sample for every channel.
    pub fn frame(&self) -> usize {
        self.encoding.width() * self.channels
    }

    /// Number of frames (samples per channel).
    pub fn frames(&self) -> usize {
        self.bytes.len() / self.frame()
    }

    /// A byte distance as a whole number of samples per channel (at least 1).
    pub fn samples(&self, bytes: usize) -> usize {
        (bytes / self.frame()).max(1)
    }

    /// Change every sample on its own by `f`, for effects with no memory
    /// from one sample to the next (gain, waveshaping, negating, crushing).
    /// Nothing ties one sample to another, so blocks of them go to
    /// different cores (0.4.2 phase 3c), even in mono, and each sample is
    /// decoded, changed and written exactly as [`Window::filter`] does.
    pub fn map(&mut self, f: impl Fn(f64) -> f64 + Sync) -> Result<()> {
        use rayon::prelude::*;
        let (enc, width) = (self.encoding, self.encoding.width());
        let cancel = self.cancel;
        // Whole frames per block, so no sample is split between blocks.
        self.bytes
            .par_chunks_mut(BLOCK * self.frame())
            .try_for_each(|block| {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                for s in block.chunks_exact_mut(width) {
                    enc.write(f(enc.read(s)), s);
                }
                Ok(())
            })
    }

    /// Run every channel through a fresh filter from `make`, which is given
    /// the channel's number (0 for mono): decode a block
    /// of samples, process it, clip and write it back.
    ///
    /// Channels never share anything (a fresh filter each, reading only its
    /// own samples), so in stereo and RGB they run on separate cores (0.4.2
    /// phase 3c): each writes its samples into a buffer of its own, and the
    /// buffers are woven back into the frames afterwards. In mono there is
    /// one stream, each sample depending on the last, and it runs as before.
    pub fn filter<F: Filter>(&mut self, make: impl Fn(usize) -> F + Sync) -> Result<()> {
        use rayon::prelude::*;
        let (enc, width, frame) = (self.encoding, self.encoding.width(), self.frame());
        let frames = self.frames();
        let cancel = self.cancel;
        if self.channels == 1 {
            // In place, block by block: each block is read before it is
            // written. With a latency, outputs land up to `latency` samples
            // back, which were read already.
            let mut f = make(0);
            let lat = f.latency();
            let mut j: usize = 0; // outputs so far
            let mut x = Vec::with_capacity(BLOCK.min(frames));
            let mut start = 0;
            while start < frames {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let end = (start + BLOCK).min(frames);
                x.clear();
                for i in start..end {
                    x.push(enc.read(&self.bytes[i * width..(i + 1) * width]));
                }
                f.process(&mut x);
                for &v in &x {
                    if let Some(i) = j.checked_sub(lat) {
                        enc.write(v, &mut self.bytes[i * width..(i + 1) * width]);
                    }
                    j += 1;
                }
                start = end;
            }
            if lat > 0 {
                let mut tail = vec![0.0; lat];
                f.flush(&mut tail);
                for &v in &tail {
                    if let Some(i) = j.checked_sub(lat) {
                        enc.write(v, &mut self.bytes[i * width..(i + 1) * width]);
                    }
                    j += 1;
                }
            }
            return Ok(());
        }
        // Each channel from the shared bytes into a buffer of its own, the
        // same blocks, reads and writes as in mono.
        let one = |src: &[u8], ch: usize| -> Result<Vec<u8>> {
            let mut f = make(ch);
            let lat = f.latency();
            let mut j: usize = 0; // outputs so far; see the mono case
            let mut out = vec![0u8; frames * width];
            let mut x = Vec::with_capacity(BLOCK.min(frames));
            let mut start = 0;
            while start < frames {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let end = (start + BLOCK).min(frames);
                x.clear();
                for i in start..end {
                    let at = i * frame + ch * width;
                    x.push(enc.read(&src[at..at + width]));
                }
                f.process(&mut x);
                for &v in &x {
                    if let Some(i) = j.checked_sub(lat) {
                        enc.write(v, &mut out[i * width..(i + 1) * width]);
                    }
                    j += 1;
                }
                start = end;
            }
            if lat > 0 {
                let mut tail = vec![0.0; lat];
                f.flush(&mut tail);
                for &v in &tail {
                    if let Some(i) = j.checked_sub(lat) {
                        enc.write(v, &mut out[i * width..(i + 1) * width]);
                    }
                    j += 1;
                }
            }
            Ok(out)
        };
        let src: &[u8] = self.bytes;
        let outs = (0..self.channels)
            .into_par_iter()
            .map(|ch| one(src, ch))
            .collect::<Result<Vec<_>>>()?;
        // Weave the channels back into the frames.
        self.bytes
            .par_chunks_exact_mut(frame)
            .enumerate()
            .for_each(|(i, f)| {
                for (ch, out) in outs.iter().enumerate() {
                    f[ch * width..(ch + 1) * width]
                        .copy_from_slice(&out[i * width..(i + 1) * width]);
                }
            });
        Ok(())
    }

    /// Run every channel through a short-time Fourier transform (0.5.0):
    /// frames of `n` samples, `hop` apart, each changed in the frequency
    /// domain by `f` and overlap-added back. See [`crate::fft::spectral`].
    /// Frames are independent, so this uses every core even in mono.
    pub fn spectral(&mut self, n: usize, hop: usize, f: &dyn crate::fft::Frame) -> Result<()> {
        crate::fft::spectral(
            self.bytes,
            self.encoding,
            self.channels,
            n,
            hop,
            self.cancel,
            f,
        )
    }
}

/// Default placement for an effect (the shared `region`, `hits`, `len`).
#[derive(Debug, Clone, Copy)]
pub struct PlacementDefaults {
    pub region: &'static str,
    pub hits: &'static str,
    pub len: &'static str,
}

/// How a step saved with an older version of an effect becomes current,
/// for changes that only move a default (D-56). Recipes do not write
/// defaults out, so a step that relied on the old default gets it written
/// in: the picture it makes stays the same.
#[derive(Debug, Clone, Copy)]
pub struct Upgrade {
    /// The version this upgrade leads to; it applies to older steps.
    pub to: u32,
    /// Parameters to fill in when the step does not give them.
    pub fill: &'static [(&'static str, &'static str)],
    /// Values that move into the tab their step targeted, when an effect's
    /// one set of values became one per tab (see [`IntoTabs`]).
    pub into_tabs: Option<IntoTabs>,
}

/// How an old step that chose a target (`tones=shadows`, `range=reds+blues`)
/// moves its values into that target's tab: each of the effect's
/// [`Tabs::params`] it gives goes to the same parameter of the chosen tab
/// (of each chosen tab, for a set), and the choice itself goes. The tabs
/// it did not choose start neutral, so the step makes the same picture.
#[derive(Debug, Clone, Copy)]
pub struct IntoTabs {
    /// The old parameter that chose the target.
    pub by: &'static str,
    /// Its default, for a step that did not give it.
    pub default: &'static str,
}

/// Tabs that each keep their own values (Color balance's tones, Hue and
/// saturation's colors, the channels of Curves and Levels). Every tab has
/// the same parameters: the master tab's under their plain names, the
/// others' as `TAB_NAME` (`shadows_red`, `reds_hue`, `red_points`), so a
/// setlist stays readable and writable by hand. Only the front ends treat
/// them as tabs; to the engine they are ordinary parameters.
#[derive(Debug, Clone, Copy)]
pub struct Tabs {
    /// The tabs, in the order they show and apply.
    pub names: &'static [&'static str],
    /// The tab whose parameters keep their plain names (RGB, All), if any.
    pub master: Option<&'static str>,
    /// The parameters each tab holds, by their plain names.
    pub params: &'static [&'static str],
    /// Several tabs may be selected and edited together (Hue and
    /// saturation's colors); otherwise one at a time.
    pub multi: bool,
}

impl Tabs {
    /// The name of parameter `param` (a plain name) in tab `tab`.
    pub fn param(&self, tab: &str, param: &str) -> String {
        if self.master == Some(tab) {
            param.to_string()
        } else {
            format!("{tab}_{param}")
        }
    }
}

/// Which section of the effect picker an effect belongs to, and how it sees
/// the raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Behaves like its Audacity namesake: repeats, ghosts, gain, sweeps.
    Audio,
    /// Treats the bytes as data: flipping, crushing, moving them around.
    Data,
    /// Audio filters (D-71): low-pass, high-pass, band-pass, notch, and
    /// Bass and Treble. Samples, like Audio.
    Filter,
    /// Works on whole RGB pixels in two dimensions (pixel sorting); the
    /// sample encoding and channels do not apply.
    Pixel,
    /// Photo adjustments (levels, curves, ...): whole pixels, not glitches.
    Adjust,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Audio => "audio",
            Group::Data => "data",
            Group::Filter => "filter",
            Group::Pixel => "pixel",
            Group::Adjust => "adjust",
        }
    }

    /// Effects that see whole RGB pixels, for which encoding and channels
    /// do not apply.
    pub fn on_pixels(self) -> bool {
        matches!(self, Group::Pixel | Group::Adjust)
    }
}

/// What one value of a choice setting does: the GUI's More info shows the
/// note for the value picked, and the reference lists them all.
pub struct ChoiceNote {
    pub param: &'static str,
    pub value: &'static str,
    pub text: &'static str,
}

/// Static description of an effect: identity, docs, parameters, constructor.
pub struct EffectInfo {
    pub id: &'static str,
    pub group: Group,
    /// Bumped whenever the effect's output for a given input, parameters and
    /// seed changes, so old recipes are refused instead of silently
    /// replaying differently.
    pub version: u32,
    /// How steps from older versions become current, oldest first. A
    /// version not reachable this way is refused.
    pub upgrades: &'static [Upgrade],
    /// The Audacity effect this one follows.
    pub audacity: &'static str,
    pub summary: &'static str,
    pub details: &'static str,
    pub params: &'static [ParamSpec],
    pub placement: PlacementDefaults,
    /// True if the effect draws random numbers inside each window (beyond
    /// where its hits land). With `hits=0` and this false, the seed changes
    /// nothing: there is one window over the whole region and nothing to
    /// pick. Front ends use this to say when re-rolling a seed is pointless.
    pub random_within: bool,
    /// True if a scaled preview cannot resemble the export, so front ends
    /// should render it at full resolution once the user pauses. The
    /// phaser is the case: its all-pass stages act as delays of a few
    /// samples, and which color channels they mix depends on that delay
    /// modulo 3, which no smaller raster can reproduce.
    pub exact_preview: bool,
    /// True for a step drawn by hand (`pull`): it runs on the whole raster
    /// through the strokes kept in the step, so placement does not apply.
    pub strokes: bool,
    /// Tabs that each keep their own values, for the adjustments that
    /// have them; none for most effects.
    pub tabs: Option<&'static Tabs>,
    /// Notes on single values of a choice setting, shown with the value
    /// that is picked (invert's modes); empty for most effects.
    pub notes: &'static [ChoiceNote],
    pub example: &'static str,
    pub build: fn(&Params) -> Result<Box<dyn Effect>>,
}

impl EffectInfo {
    /// The effect's own parameters followed by the shared placement ones
    /// (none for a step drawn by hand, whose strokes are its placement).
    pub fn all_params(&self) -> Vec<ParamSpec> {
        let mut v = self.params.to_vec();
        if !self.strokes {
            v.extend(self.placement_params());
        }
        v
    }

    /// The shared placement parameters, with this effect's defaults.
    pub fn placement_params(&self) -> Vec<ParamSpec> {
        vec![
            ParamSpec {
                name: "region",
                kind: Kind::Region,
                default: self.placement.region,
                help: "where hits may land, START:END; percent of the image runs top to bottom",
            },
            ParamSpec {
                name: "hits",
                kind: Kind::Int { min: 0, max: 1000 },
                default: self.placement.hits,
                help: "number of windows at seeded places; 0 = one window over the whole region",
            },
            ParamSpec {
                name: "len",
                kind: Kind::Size,
                default: self.placement.len,
                help: "length of each window (%, rows, px or bytes); unused when hits=0",
            },
        ]
    }
}

/// Every effect, in the order `--list` shows them.
pub static REGISTRY: &[&EffectInfo] = &[
    &echo::INFO,
    &delay::INFO,
    &reverb::INFO,
    &amplify::INFO,
    &invert::INFO,
    &bitcrush::INFO,
    &backwards::INFO,
    &shift::INFO,
    &shuffle::INFO,
    &generate::NOISE,
    &generate::TONE,
    &stutter::INFO,
    &phaser::INFO,
    &wahwah::INFO,
    &modulation::TREMOLO,
    &modulation::RINGMOD,
    &modulation::FLANGER,
    &modulation::CHORUS,
    &distort::INFO,
    &dynamics::COMPRESSOR,
    &dynamics::LIMITER,
    &speed::INFO,
    &filters::LOWPASS,
    &filters::HIGHPASS,
    &filters::BANDPASS,
    &filters::NOTCH,
    &filters::BASSTREBLE,
    &eq::INFO,
    &pitch::INFO,
    &paulstretch::INFO,
    &tempo::INFO,
    &slide::INFO,
    &denoise::INFO,
    &freqshift::INFO,
    &drag::INFO,
    &freeze::INFO,
    &crossrow::INFO,
    &vocoder::INFO,
    &pluck::INFO,
    &pixelsort::INFO,
    &crate::pull::INFO,
    &crate::collage::INFO,
    &crate::text::INFO,
    &crate::shape::INFO,
    #[cfg(feature = "photo")]
    &lighting::INFO,
    &levels::INFO,
    &curves::INFO,
    &hsl::INFO,
    &balance::INFO,
    #[cfg(feature = "photo")]
    &channelmixer::INFO,
];

/// Find an effect by id.
pub fn lookup(id: &str) -> Result<&'static EffectInfo> {
    REGISTRY
        .iter()
        .copied()
        .find(|e| e.id == id)
        .ok_or_else(|| Error::UnknownEffect(id.to_string()))
}

/// Shared parameter: a channel-phase offset added to a distance.
pub(crate) const PHASE: ParamSpec = ParamSpec {
    name: "phase",
    kind: Kind::Int { min: 0, max: 5 },
    default: "1",
    help: "extra bytes on top of the distance: 0 keeps colors, 1 or 2 rotates them",
};

/// Render the effect reference as Markdown (the source of `docs/effects.md`).
pub fn markdown_reference() -> String {
    let mut s = String::new();
    s.push_str("# Effect reference\n\n");
    // A note for whoever edits the file, as an HTML comment: Markdown viewers
    // and the docs site leave it out, so readers see only the reference.
    s.push_str(
        "<!-- Generated from the effect registry (`crates/glitchrx-core/src/effects`). \
         Do not edit by hand; run `UPDATE_DOCS=1 cargo test -p glitchrx-core --test docs` to refresh. -->\n\n",
    );
    s.push_str(
        "Every effect works on the decoded image as raw bytes: R, G, B for each pixel, row \
         after row, the way an uncompressed TIFF stores it. Each jam reads those bytes as \
         audio samples in an *encoding* (as Audacity's Import Raw Data does), applies the \
         effect, and clips the result back to bytes.\n\n",
    );
    s.push_str(
        "Sizes take units: `%` of the image (which runs top to bottom), `rows` (a fractional \
         row is that share of the width), `px`, or plain bytes. A distance of whole pixels \
         keeps colors; `phase` adds 1 or 2 bytes, which rotates red into green into blue.\n\n",
    );
    s.push_str("## Encodings\n\n| Encoding | Bytes | Character |\n| --- | --- | --- |\n");
    for e in Encoding::ALL {
        s.push_str(&format!(
            "| `{}` | {} | {} |\n",
            e.name(),
            e.width(),
            e.describe()
        ));
    }
    s.push_str(
        "\nSet once per setlist (`--encoding`, `--channels`), or per jam with \
         `encoding=` and `channels=` in the jam's parameters.\n\n",
    );
    s.push_str(
        "## Every jam

\
         - `opacity` (0 to 1, default 1): blend the jam's result over the picture it \
         received, as with a layer's opacity. Example: `--echo opacity=0.5`.\n\
         - A mask: where the result shows, drawn in the app from brushes, gradients, \
         ellipses, rectangles, pen paths, and brightness and color ranges, and saved in the setlist \
         with the jam.\n\n",
    );
    for e in REGISTRY {
        s.push_str(&format!(
            "## {}\n\n{}\n\n{}\n\n",
            e.id, e.summary, e.details
        ));
        for n in e.notes {
            s.push_str(&format!("- `{}={}`: {}\n", n.param, n.value, n.text));
        }
        if !e.notes.is_empty() {
            s.push('\n');
        }
        if e.group.on_pixels() {
            s.push_str(&format!("Version: {}.\n\n", e.version));
        } else {
            s.push_str(&format!(
                "Follows Audacity's {}. Version: {}.\n\n",
                e.audacity, e.version
            ));
        }
        if e.group == Group::Pixel {
            s.push_str(
                "A pixel effect: it works on whole RGB pixels, so the encoding and channels \
                 do not apply.\n\n",
            );
        }
        if e.group == Group::Adjust {
            s.push_str(
                "An adjustment: a photo tool rather than a glitch. It works on whole RGB \
                 pixels, so the encoding and channels do not apply; masks, opacity and \
                 placement do, as for any jam.\n\n",
            );
        }
        if e.strokes {
            s.push_str(
                "Drawn by hand: no seed, and placement (`region`, `hits`, `len`) does not \
                 apply.\n\n",
            );
        } else if e.exact_preview {
            s.push_str(
                "Live previews of this effect are approximate; the GUI renders it at full \
                 resolution when you pause.\n\n",
            );
        }
        if !e.strokes {
            s.push_str(if e.random_within {
                "The seed picks where hits land and what happens inside each window.\n\n"
            } else {
                "The seed only picks where hits land, so it has no effect with `hits=0`.\n\n"
            });
        }
        s.push_str("| Parameter | Default | Meaning |\n| --- | --- | --- |\n");
        for p in e.all_params() {
            s.push_str(&format!(
                "| `{}` | `{}` | {} |\n",
                p.name, p.default, p.help
            ));
        }
        s.push_str(&format!("\nExample:\n\n```\n{}\n```\n\n", e.example));
    }
    s
}

#[cfg(test)]
pub(crate) mod testutil {
    //! Helpers shared by the per-effect unit tests.
    use super::*;
    use std::collections::BTreeMap;

    /// Build an effect from a `k=v` list (defaults for the rest).
    pub fn make(info: &EffectInfo, list: &str) -> Box<dyn Effect> {
        let given: BTreeMap<String, String> = crate::params::parse_list(info.id, list).unwrap();
        let p = Params::new(info.id, &info.all_params(), &given).unwrap();
        (info.build)(&p).unwrap()
    }

    /// A step of `info` saved at an older `version` with the `k=v` list
    /// given, brought up to date: its parameters as `k=v`, in order. The
    /// upgraded step must be one this build accepts.
    pub fn upgraded(info: &EffectInfo, list: &str, version: u32) -> Vec<String> {
        let mut s = crate::recipe::Step {
            effect: info.id.to_string(),
            effect_version: version,
            seed: 1,
            name: None,
            params: crate::params::parse_list(info.id, list).unwrap(),
            mask: None,
            pull: Vec::new(),
            pieces: Vec::new(),
            order: Vec::new(),
            text: None,
            shape: None,
            group: None,
        };
        s.upgrade();
        assert_eq!(s.effect_version, info.version);
        s.prepare(Encoding::default(), 1).unwrap();
        s.params.iter().map(|(k, v)| format!("{k}={v}")).collect()
    }

    /// Run `e` over all of `bytes` as one window of a `width`-pixel-wide
    /// raster, mono, in `enc`.
    pub fn run(e: &dyn Effect, bytes: &mut [u8], width: usize, enc: Encoding) {
        let units = Units::full(width, bytes.len() / (width * 3));
        let mut w = Window {
            bytes,
            start: 0,
            encoding: enc,
            channels: 1,
            units: &units,
            cancel: &|| false,
        };
        e.run(&mut w, &mut Rng::new(1)).unwrap();
    }

    /// Deterministic pseudo-random test buffer.
    pub fn noise(n: usize, seed: u64) -> Vec<u8> {
        let mut r = Rng::new(seed);
        (0..n).map(|_| r.next_u64() as u8).collect()
    }

    /// u8 samples for the given levels (-1.0..1.0).
    pub fn u8_of(levels: &[f64]) -> Vec<u8> {
        levels
            .iter()
            .map(|&l| {
                let mut b = [0u8];
                Encoding::U8.write(l, &mut b);
                b[0]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_channels_filter_each_color_alone() {
        // A pure red picture through a wahwah: mono blends R, G and B into
        // grey-ish values; three channels leave G and B untouched at zero.
        let red: Vec<u8> = [255u8, 0, 0].repeat(400);
        let units = Units::full(20, 20);
        let e = testutil::make(lookup("wahwah").unwrap(), "");
        for (channels, keeps_red) in [(1, false), (3, true)] {
            let mut b = red.clone();
            let mut w = Window {
                bytes: &mut b,
                start: 0,
                encoding: Encoding::U8,
                channels,
                units: &units,
                cancel: &|| false,
            };
            e.run(&mut w, &mut Rng::new(1)).unwrap();
            let pure = b
                .chunks(3)
                .skip(50)
                .all(|p| p[1] < 4 && p[2] < 4 && p[0] > 250);
            assert_eq!(pure, keeps_red, "channels={channels}");
        }
    }

    #[test]
    fn stereo_filters_process_channels_separately() {
        // Invert only touches samples; with 2 channels every byte is still
        // processed exactly once.
        let e = testutil::make(&invert::INFO, "");
        let mut b = vec![128u8 + 10; 12];
        let units = Units::full(4, 1);
        let mut w = Window {
            bytes: &mut b,
            start: 0,
            encoding: Encoding::U8,
            channels: 2,
            units: &units,
            cancel: &|| false,
        };
        e.run(&mut w, &mut Rng::new(1)).unwrap();
        assert!(b.iter().all(|&v| v == 128 - 10), "{b:?}");
    }

    #[test]
    fn cancellation_stops_a_filter() {
        let e = testutil::make(&invert::INFO, "");
        let mut b = vec![0u8; 30];
        let units = Units::full(10, 1);
        let mut w = Window {
            bytes: &mut b,
            start: 0,
            encoding: Encoding::U8,
            channels: 1,
            units: &units,
            cancel: &|| true,
        };
        assert!(matches!(
            e.run(&mut w, &mut Rng::new(1)),
            Err(Error::Cancelled)
        ));
    }

    /// Every choice fits the GUI's segmented control (tabs), so no card
    /// falls back to a dropdown (Phil, 2026-12-03: Spectral Freeze's frame
    /// list of six showed as one). The numbers mirror `segmented` in
    /// `web/src/components/ParamField.svelte`; change both together.
    #[test]
    fn every_choice_fits_the_tabs() {
        const MOST: usize = 5; // options
        const LETTERS: usize = 28; // all options' letters together
        // Choices the tabs draw instead of spelling (`web/src/lib/waves.ts`),
        // so their letters do not count: the oscillators' waves.
        const DRAWN: &[&str] = &crate::dsp::Wave::NAMES;
        // A dropdown on purpose: Invert's eight modes.
        const DROPDOWNS: &[&str] = &["invert.mode"];
        let mut misfits = Vec::new();
        for e in REGISTRY {
            for p in e.params {
                if DROPDOWNS.contains(&format!("{}.{}", e.id, p.name).as_str()) {
                    continue;
                }
                if let Kind::Choice(options) = p.kind {
                    let letters: usize = options.iter().map(|o| o.len()).sum();
                    let pictures = options.iter().all(|o| DRAWN.contains(o));
                    if options.len() > MOST || (letters > LETTERS && !pictures) {
                        misfits.push(format!(
                            "{}.{} ({} options, {letters} letters)",
                            e.id,
                            p.name,
                            options.len()
                        ));
                    }
                }
            }
        }
        assert!(misfits.is_empty(), "dropdowns: {}", misfits.join(", "));
    }

    #[test]
    fn registry_ids_are_unique_and_documented() {
        let mut ids: Vec<_> = REGISTRY.iter().map(|e| e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), REGISTRY.len());
        for e in REGISTRY {
            assert!(!e.summary.is_empty() && !e.audacity.is_empty(), "{}", e.id);
            // Every default must parse.
            let p = Params::new(e.id, &e.all_params(), &Default::default());
            assert!(p.is_ok(), "{}: {:?}", e.id, p.err());
        }
    }
}
