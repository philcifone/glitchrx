//! Words on a picture: a little Markdown, set in one of the fonts built in,
//! broken into lines in a box, and given as outlines to fill.
//!
//! Three things use it: the `text` jam, a mask part made of letters
//! (`shape = "text"`), and text on the canvas. In a setlist:
//!
//! ```toml
//! words = "# Slow water\nThe lake, *late July*"
//! font = "young-serif"
//! size = 0.06          # a letter's em, share of the longer side
//! at = [0.1, 0.1]      # the box's top left, shares of width and height
//! width = 0.8          # the box's width, share of the longer side
//! spacing = 1.2        # from line to line, in ems
//! align = "left"       # center, right, justify
//! ```
//!
//! **The same lines at every size.** The text is laid out once, in ems, with
//! no pixels in it; only the finished outlines are scaled to the picture. So
//! a preview breaks its lines where the full picture does. (Laying out in
//! pixels would round differently at each size, and now and then a word
//! would jump to the next line.)
//!
//! **Markdown:** `**bold**`, `*italic*`, `#` to `###` headings, `-` or `*`
//! bullets and `1.` numbers. A `\` before a mark keeps it as it is. Every
//! line of the text is a line of its own, as typed.
//!
//! **Fonts** are files in `fonts/`, which never change once released. A font
//! without a bold or an italic stays as it is, rather than smeared or
//! slanted. A letter the font lacks comes from Inter, and one Inter lacks is
//! left out ([`Text::missing`] names them).

use std::fmt::Write;
use std::sync::LazyLock;

use rayon::prelude::*;
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use serde::{Deserialize, Serialize};

use crate::effects::{Effect, EffectInfo, Group, PlacementDefaults, Window};
use crate::error::{Error, Result};
use crate::fill::{Pt, flatten_cubic};
use crate::mask::{Area, Frame, fill_parts};
use crate::params::Params;
use crate::raster::Sample;
use crate::rng::Rng;

/// The most characters one text may have.
pub const MAX_CHARS: usize = 10_000;

/// Which of a font's files a word is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Style {
    bold: bool,
    italic: bool,
}

/// One of the fonts built in.
pub struct Font {
    /// Its name in a setlist.
    pub id: &'static str,
    pub name: &'static str,
    /// The kind it is listed under.
    pub kind: &'static str,
    /// Regular, bold, italic, bold italic.
    files: [Option<&'static [u8]>; 4],
    /// The bold is the regular file at another weight (a variable font).
    bold_weight: bool,
}

macro_rules! ttf {
    ($($f:literal),+) => {
        Some(include_bytes!(concat!("../fonts/", $($f,)+ ".ttf")) as &[u8])
    };
}

/// A font with all four files, named as most projects name them.
macro_rules! family {
    ($id:literal, $name:literal, $kind:literal, $f:literal) => {
        Font {
            id: $id,
            name: $name,
            kind: $kind,
            files: [
                ttf!($f, "-Regular"),
                ttf!($f, "-Bold"),
                ttf!($f, "-Italic"),
                ttf!($f, "-BoldItalic"),
            ],
            bold_weight: false,
        }
    };
}

/// A font with one file.
macro_rules! single {
    ($id:literal, $name:literal, $kind:literal, $f:literal) => {
        Font {
            id: $id,
            name: $name,
            kind: $kind,
            files: [ttf!($f), None, None, None],
            bold_weight: false,
        }
    };
}

/// Every font, in the order they are offered, kind by kind.
pub static FONTS: [Font; 22] = [
    single!("young-serif", "Young Serif", "Serif", "YoungSerif-Regular"),
    family!("eb-garamond", "EB Garamond", "Serif", "EBGaramond"),
    family!(
        "libre-baskerville",
        "Libre Baskerville",
        "Serif",
        "LibreBaskerville"
    ),
    family!("source-serif", "Source Serif", "Serif", "SourceSerif4"),
    family!("fraunces", "Fraunces", "Serif", "Fraunces72pt"),
    Font {
        id: "outfit",
        name: "Outfit",
        kind: "Sans",
        files: [ttf!("Outfit-Regular"), ttf!("Outfit-Bold"), None, None],
        bold_weight: false,
    },
    family!("inter", "Inter", "Sans", "Inter"),
    family!("work-sans", "Work Sans", "Sans", "WorkSans"),
    single!("anton", "Anton", "Poster", "Anton-Regular"),
    single!("bebas-neue", "Bebas Neue", "Poster", "BebasNeue-Regular"),
    single!(
        "archivo-black",
        "Archivo Black",
        "Poster",
        "ArchivoBlack-Regular"
    ),
    single!(
        "abril-fatface",
        "Abril Fatface",
        "Poster",
        "AbrilFatface-Regular"
    ),
    single!("monoton", "Monoton", "Poster", "Monoton-Regular"),
    single!(
        "permanent-marker",
        "Permanent Marker",
        "Hand",
        "PermanentMarker-Regular"
    ),
    single!(
        "caveat-brush",
        "Caveat Brush",
        "Hand",
        "CaveatBrush-Regular"
    ),
    family!("courier-prime", "Courier Prime", "Typed", "CourierPrime"),
    single!(
        "special-elite",
        "Special Elite",
        "Typed",
        "SpecialElite-Regular"
    ),
    single!("audiowide", "Audiowide", "Tech", "Audiowide-Regular"),
    single!("vt323", "VT323", "Tech", "VT323-Regular"),
    Font {
        id: "orbitron",
        name: "Orbitron",
        kind: "Tech",
        files: [ttf!("Orbitron"), None, None, None],
        bold_weight: true,
    },
    single!(
        "major-mono",
        "Major Mono",
        "Tech",
        "MajorMonoDisplay-Regular"
    ),
    Font {
        id: "silkscreen",
        name: "Silkscreen",
        kind: "Tech",
        files: [
            ttf!("Silkscreen-Regular"),
            ttf!("Silkscreen-Bold"),
            None,
            None,
        ],
        bold_weight: false,
    },
];

/// Where Inter is in [`FONTS`]: it has the letters the others lack.
const FALLBACK: usize = 6;

/// Every font's faces, read the first time one is used: four for each font,
/// as [`Font::files`].
static FACES: LazyLock<Vec<[Option<Face<'static>>; 4]>> = LazyLock::new(|| {
    FONTS
        .iter()
        .map(|f| {
            let mut faces = f.files.map(|b| b.and_then(|b| Face::from_slice(b, 0)));
            if f.bold_weight {
                faces[1] = faces[0].clone().map(|mut bold| {
                    bold.set_variation(Tag::from_bytes(b"wght"), 700.0);
                    bold
                });
            }
            faces
        })
        .collect()
});

impl Font {
    pub fn find(id: &str) -> Option<&'static Font> {
        FONTS.iter().find(|f| f.id == id)
    }

    /// The font's own file: its regular one.
    pub fn data(&self) -> &'static [u8] {
        self.files[0].expect("every font has a regular")
    }

    pub fn has_bold(&self) -> bool {
        self.bold_weight || self.files[1].is_some()
    }

    pub fn has_italic(&self) -> bool {
        self.files[2].is_some()
    }
}

/// Font `font`'s face for a style: the nearest it has.
fn face(font: usize, style: Style) -> &'static Face<'static> {
    let faces = &FACES[font];
    let order: &[usize] = match (style.bold, style.italic) {
        (false, false) => &[0],
        (true, false) => &[1, 0],
        (false, true) => &[2, 0],
        (true, true) => &[3, 1, 2, 0],
    };
    order
        .iter()
        .find_map(|&i| faces[i].as_ref())
        .expect("every font has a regular")
}

/// How the lines sit in the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    /// Both edges, but for a paragraph's last line.
    Justify,
}

fn default_spacing() -> f64 {
    1.2
}

/// Words, and how they are set. See the module documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub words: String,
    /// One of [`FONTS`], by its id.
    pub font: String,
    pub size: f64,
    pub at: [f64; 2],
    pub width: f64,
    #[serde(default = "default_spacing")]
    pub spacing: f64,
    #[serde(default)]
    pub align: Align,
}

impl Text {
    /// A few words on one line, for a font's name on its key.
    pub fn label(words: &str, font: &str) -> Text {
        Text {
            words: words.into(),
            font: font.into(),
            size: 0.1,
            at: [0.0, 0.0],
            width: 8.0,
            spacing: default_spacing(),
            align: Align::default(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Recipe(format!("text: {msg}")));
        if Font::find(&self.font).is_none() {
            return bad(format!("no font `{}` in this build", self.font));
        }
        if self.words.chars().count() > MAX_CHARS {
            return bad(format!("more than {MAX_CHARS} letters"));
        }
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !within(self.size, 0.001, 4.0) {
            return bad(format!("size {} must be 0.001..4", self.size));
        }
        if !within(self.width, 0.001, 8.0) {
            return bad(format!("width {} must be 0.001..8", self.width));
        }
        if !within(self.spacing, 0.3, 5.0) {
            return bad(format!("spacing {} must be 0.3..5", self.spacing));
        }
        if !self.at.iter().all(|&v| within(v, -4.0, 5.0)) {
            return bad("it must be near the picture".into());
        }
        Ok(())
    }

    /// The letters no font here has, once each; they are left out.
    pub fn missing(&self) -> Vec<char> {
        let font = self.font_index();
        let mut out: Vec<char> = Vec::new();
        for c in self.words.chars().filter(|c| !c.is_whitespace()) {
            if source(font, Style::default(), c).is_none() && !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// How tall the text is, as a share of the longer side: its box's height.
    pub fn height(&self) -> f64 {
        self.lay_out().1 * self.size
    }

    /// The letters' outlines on a picture `w` x `h`, in its pixels.
    pub fn outlines(&self, w: usize, h: usize) -> Vec<Vec<Pt>> {
        let em = self.size * w.max(h) as f64;
        let (x0, y0) = (self.at[0] * w as f64, self.at[1] * h as f64);
        let mut out = Vec::new();
        for g in self.lay_out().0 {
            let mut pen = Pen {
                scale: em * g.scale / f64::from(g.face.units_per_em()),
                x: x0 + g.x * em,
                y: y0 + g.y * em,
                at: (0.0, 0.0),
                outline: Vec::new(),
                out: &mut out,
            };
            g.face.outline_glyph(GlyphId(g.id), &mut pen);
            pen.close();
        }
        out
    }

    /// The letters as an SVG path, for a page to draw and move about
    /// without asking again: what it draws is what the render has.
    pub fn sketch(&self) -> Sketch {
        let (glyphs, height) = self.lay_out();
        let mut pen = Tracer {
            scale: 0.0,
            x: 0.0,
            y: 0.0,
            right: 0.0,
            out: String::new(),
        };
        for g in glyphs {
            let to_em = 1.0 / f64::from(g.face.units_per_em());
            (pen.scale, pen.x, pen.y) = (g.scale * to_em, g.x, g.y);
            g.face.outline_glyph(GlyphId(g.id), &mut pen);
        }
        Sketch {
            path: pen.out,
            width: pen.right,
            height,
        }
    }

    /// Moved onto a cropped canvas, as a mask is ([`Frame`]).
    pub fn reframed(&self, f: &Frame) -> Text {
        let (x, y) = f.at(self.at[0], self.at[1]);
        Text {
            size: self.size * f.sl,
            at: [x, y],
            width: self.width * f.sl,
            ..self.clone()
        }
    }

    fn font_index(&self) -> usize {
        FONTS
            .iter()
            .position(|f| f.id == self.font)
            .unwrap_or(FALLBACK)
    }

    /// Every glyph in its place, in ems from the box's top left, and the
    /// height of it all.
    fn lay_out(&self) -> (Vec<Placed>, f64) {
        let font = self.font_index();
        let full = self.width / self.size;
        let blocks = blocks(&self.words);
        // Numbers line up on the widest one's.
        let marker = |b: &Block| b.mark.as_deref().map(|m| shape(font, m, Style::default()));
        let widest = blocks
            .iter()
            .filter_map(marker)
            .map(|m| m.width)
            .fold(0.0, f64::max);
        let indent = (widest + MARK_GAP).max(1.15);
        let mut out = Vec::new();
        let mut y = 0.0;
        for b in &blocks {
            let lead = b.scale * self.spacing;
            if b.text.trim().is_empty() && b.mark.is_none() {
                y += lead * BLANK;
                continue;
            }
            let left = if b.mark.is_some() { indent } else { 0.0 };
            let room = full - left;
            let words = words(&b.text, font, b.style, b.scale);
            let space = shape(font, " ", b.style).width * b.scale;
            let lines = wrap(&words, space, room);
            for (n, line) in lines.iter().enumerate() {
                let width: f64 = line.iter().map(|w| w.width).sum();
                let gaps = line.len().saturating_sub(1) as f64;
                let spare = room - width - gaps * space;
                let mut gap = space;
                let mut x = left;
                match self.align {
                    Align::Left => {}
                    Align::Center => x += spare / 2.0,
                    Align::Right => x += spare,
                    Align::Justify if n + 1 < lines.len() && gaps > 0.0 && spare > 0.0 => {
                        gap += spare / gaps;
                    }
                    Align::Justify => {}
                }
                // Capitals sit in the middle of their line's height; the
                // same for every font, so changing it moves no baseline.
                let base = y + lead / 2.0 + b.scale * RISE;
                if n == 0
                    && let Some(m) = marker(b)
                {
                    m.place(x - MARK_GAP - m.width, base, 1.0, &mut out);
                }
                for w in *line {
                    let mut at = x;
                    for run in &w.runs {
                        run.place(at, base, b.scale, &mut out);
                        at += run.width * b.scale;
                    }
                    x += w.width + gap;
                }
                y += lead;
            }
        }
        (out, y)
    }
}

/// A color in a setlist: `"#rrggbb"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub [u8; 3]);

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(s: String) -> std::result::Result<Rgb, String> {
        s.strip_prefix('#')
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .map(|v| Rgb([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
            .ok_or_else(|| format!("`{s}` is not a color (#rrggbb)"))
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> String {
        format!("#{:02x}{:02x}{:02x}", c.0[0], c.0[1], c.0[2])
    }
}

/// Lay a color over pixels: all of it where `cover` is 1, none at 0.
/// `color` is given each pixel's place, so it can be a gradient.
pub(crate) fn paint<S: Sample>(
    pixels: &mut [S],
    cover: &[f32],
    color: impl Fn(usize) -> [f64; 3] + Sync,
) {
    pixels
        .par_chunks_exact_mut(3)
        .zip(cover)
        .enumerate()
        .for_each(|(i, (px, &c))| {
            if c > 0.0 {
                let c = f64::from(c);
                for (v, to) in px.iter_mut().zip(color(i)) {
                    let was = v.unit();
                    *v = S::of_unit(was + (to - was) * c);
                }
            }
        });
}

impl Rgb {
    pub(crate) fn units(self) -> [f64; 3] {
        self.0.map(|v| f64::from(v) / 255.0)
    }
}

/// A text with its color: what the `text` jam draws (`[jam.text]`), and a
/// text on the paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    #[serde(flatten)]
    pub text: Text,
    pub color: Rgb,
}

impl Lettering {
    /// Draw the words over `pixels`, the part `area` of a picture.
    pub fn draw<S: Sample>(&self, pixels: &mut [S], area: &Area) {
        let mut cover = vec![0f32; area.w * area.h];
        fill_parts(
            &mut cover,
            area,
            self.text.outlines(area.full.0, area.full.1),
        );
        let color = self.color.units();
        paint(pixels, &cover, |_| color);
    }
}

/// The `text` jam's id.
pub const ID: &str = "text";

pub static INFO: EffectInfo = EffectInfo {
    id: ID,
    group: Group::Pixel,
    version: 1,
    upgrades: &[],
    audacity: "none (typed by hand)",
    summary: "Put words on the picture, in a font and a color.",
    details: "The words, their font, size, place and color are the jam's `[jam.text]` table \
              rather than settings. They take a little Markdown: `**bold**`, `*italic*`, `#` \
              headings, and `-` or `1.` lists. The jams after it work on the words as on the \
              rest of the picture. Added on the command line, the jam has none and changes \
              nothing. Placement (`region`, `hits`, `len`) does not apply. Opacity and a mask \
              do. To have a jam work through the letters instead, give its mask a part of \
              letters (`shape = \"text\"`).",
    params: &[],
    placement: PlacementDefaults {
        region: "0%:100%",
        hits: "0",
        len: "100%",
    },
    random_within: false,
    exact_preview: false,
    strokes: true,
    tabs: None,
    notes: &[],
    example: "glitchrx --setlist words.toml photo.jpg",
    build: |_: &Params| Ok(Box::new(Words)),
};

/// Its place in the registry; [`crate::recipe::Prepared`] draws the words.
struct Words;

impl Effect for Words {
    fn run(&self, _: &mut Window<'_>, _: &mut Rng) -> Result<()> {
        Ok(())
    }
}

/// Between a bullet and its words, in ems.
const MARK_GAP: f64 = 0.4;
/// An empty line's height, as a share of a full one's.
const BLANK: f64 = 0.6;
/// How far under the middle of its line a baseline is, in ems: half a
/// capital's height.
const RISE: f64 = 0.34;
/// The headings' sizes, `#` first.
const HEADINGS: [f64; 3] = [2.0, 1.5, 1.2];

// ---- Markdown ----

/// A line of the text as typed: a paragraph, a heading or a list's item.
#[derive(Debug, PartialEq)]
struct Block {
    text: String,
    scale: f64,
    style: Style,
    mark: Option<String>,
}

fn blocks(words: &str) -> Vec<Block> {
    // A list counts from its first number, whatever the others say.
    let mut count: Option<u32> = None;
    words
        .lines()
        .map(|line| {
            let line = line.trim_end();
            let plain = |text: &str, scale: f64, mark: Option<String>| Block {
                text: text.trim_start().to_string(),
                scale,
                style: Style::default(),
                mark,
            };
            let numbered = line.split_once(". ").and_then(|(n, rest)| {
                let digits = (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
                digits.then(|| (n.parse::<u32>().unwrap_or(1), rest))
            });
            if let Some((n, rest)) = numbered {
                let n = count.map_or(n, |c| c + 1);
                count = Some(n);
                return plain(rest, 1.0, Some(format!("{n}.")));
            }
            if !line.is_empty() {
                count = None;
            }
            if let Some(rest) = line.strip_prefix("- ").or(line.strip_prefix("* ")) {
                return plain(rest, 1.0, Some("\u{2022}".into()));
            }
            let level = line.bytes().take_while(|&b| b == b'#').count();
            match line.get(level..).and_then(|r| r.strip_prefix(' ')) {
                Some(rest) if (1..=3).contains(&level) => plain(rest, HEADINGS[level - 1], None),
                _ => Block {
                    text: line.to_string(),
                    ..plain("", 1.0, None)
                },
            }
        })
        .collect()
}

/// The text with its `*` marks read: each letter with its style.
fn styled(text: &str, base: Style) -> Vec<(char, Style)> {
    let chars: Vec<char> = text.chars().collect();
    let mut style = base;
    let mut out = Vec::new();
    // A mark is one only if the other of its pair is there: "2 * 3" is not.
    let run = |i: usize| chars[i..].iter().take_while(|&&c| c == '*').count();
    let closes = |from: usize, len: usize| {
        let mut j = from;
        while j < chars.len() {
            if chars[j] == '\\' {
                j += 2;
                continue;
            }
            let n = run(j);
            if n == 0 {
                j += 1;
                continue;
            }
            if (n == len || n == 3) && !chars[j - 1].is_whitespace() {
                return true;
            }
            j += n;
        }
        false
    };
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && matches!(chars.get(i + 1), Some('*' | '\\' | '#' | '-')) {
            out.push((chars[i + 1], style));
            i += 2;
            continue;
        }
        let n = run(i);
        if n == 0 {
            out.push((chars[i], style));
            i += 1;
            continue;
        }
        let before = i > 0 && !chars[i - 1].is_whitespace();
        let after = chars.get(i + n).is_some_and(|c| !c.is_whitespace());
        let (b, it) = (style.bold != base.bold, style.italic != base.italic);
        // Closing what is open, or opening what is closed further on.
        let turn = match n {
            1 if (it && before) || (!it && after && closes(i + 1, 1)) => (false, true),
            2 if (b && before) || (!b && after && closes(i + 2, 2)) => (true, false),
            3 if (b && it && before) || (!b && !it && after && closes(i + 3, 3)) => (true, true),
            // `**bold *and italic***`, or one opened by three and closed apart.
            3 if before && (b || it) => (b, it),
            _ => {
                out.extend(std::iter::repeat_n(('*', style), n));
                i += n;
                continue;
            }
        };
        style.bold ^= turn.0;
        style.italic ^= turn.1;
        i += n;
    }
    out
}

// ---- Shaping: letters to glyphs ----

/// A glyph of a run: ems from the run's start.
struct Glyph {
    id: u16,
    x: f64,
    y: f64,
}

/// Letters in one face, side by side.
struct Run {
    parts: Vec<(&'static Face<'static>, Vec<Glyph>)>,
    width: f64,
}

/// A glyph in its place, in ems from the box's top left (`y` its baseline).
struct Placed {
    face: &'static Face<'static>,
    id: u16,
    x: f64,
    y: f64,
    scale: f64,
}

impl Run {
    fn place(&self, x: f64, base: f64, scale: f64, out: &mut Vec<Placed>) {
        for (face, glyphs) in &self.parts {
            out.extend(glyphs.iter().map(|g| Placed {
                face,
                id: g.id,
                x: x + g.x * scale,
                y: base - g.y * scale,
                scale,
            }));
        }
    }
}

/// The face that has the letter: the font's own, or else Inter's.
fn source(font: usize, style: Style, c: char) -> Option<&'static Face<'static>> {
    [face(font, style), face(FALLBACK, style)]
        .into_iter()
        .find(|f| f.glyph_index(c).is_some())
}

/// Shape `text`, all in one style, kerned and with its ligatures.
fn shape(font: usize, text: &str, style: Style) -> Run {
    let mut run = Run {
        parts: Vec::new(),
        width: 0.0,
    };
    // Stretches of letters from the same face, each shaped at once.
    let mut stretch = String::new();
    let mut from: Option<&'static Face<'static>> = None;
    for c in text.chars() {
        // What no font has is left out: better than an empty box.
        let Some(f) = source(font, style, c) else {
            continue;
        };
        if let Some(was) = from
            && !std::ptr::eq(was, f)
        {
            run.add(was, &stretch);
            stretch.clear();
        }
        from = Some(f);
        stretch.push(c);
    }
    if let Some(f) = from {
        run.add(f, &stretch);
    }
    run
}

impl Run {
    fn add(&mut self, face: &'static Face<'static>, text: &str) {
        let mut buf = UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        // The fonts here are Latin, Greek and Cyrillic: all left to right.
        buf.set_direction(Direction::LeftToRight);
        let shaped = rustybuzz::shape(face, &[], buf);
        let em = f64::from(face.units_per_em());
        let glyphs = shaped
            .glyph_infos()
            .iter()
            .zip(shaped.glyph_positions())
            .map(|(info, pos)| {
                let g = Glyph {
                    id: info.glyph_id as u16,
                    x: self.width + f64::from(pos.x_offset) / em,
                    y: f64::from(pos.y_offset) / em,
                };
                self.width += f64::from(pos.x_advance) / em;
                g
            })
            .collect();
        self.parts.push((face, glyphs));
    }
}

/// A word: a run for each style in it.
struct Word {
    runs: Vec<Run>,
    /// At its line's scale.
    width: f64,
}

fn words(text: &str, font: usize, base: Style, scale: f64) -> Vec<Word> {
    styled(text, base)
        .split(|(c, _)| c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let runs: Vec<Run> = w
                .chunk_by(|a, b| a.1 == b.1)
                .map(|same| {
                    let s: String = same.iter().map(|(c, _)| c).collect();
                    shape(font, &s, same[0].1)
                })
                .collect();
            Word {
                width: runs.iter().map(|r| r.width).sum::<f64>() * scale,
                runs,
            }
        })
        .collect()
}

/// Words into lines no wider than `room`; a word wider than that has a line
/// to itself and runs out of the box.
fn wrap(words: &[Word], space: f64, room: f64) -> Vec<&[Word]> {
    let mut out = Vec::new();
    let (mut start, mut width) = (0, 0.0);
    for (i, w) in words.iter().enumerate() {
        // A hair over is rounding, not a word too many.
        if i > start && width + space + w.width > room + 1e-9 {
            out.push(&words[start..i]);
            (start, width) = (i, 0.0);
        }
        width += w.width + if i > start { space } else { 0.0 };
    }
    out.push(&words[start..]);
    out
}

/// Draws a glyph's outline as points in the picture's pixels. A font's y
/// goes up, a picture's down.
struct Pen<'a> {
    scale: f64,
    x: f64,
    y: f64,
    /// The last point.
    at: Pt,
    outline: Vec<Pt>,
    out: &'a mut Vec<Vec<Pt>>,
}

impl Pen<'_> {
    fn pt(&self, x: f32, y: f32) -> Pt {
        (
            self.x + f64::from(x) * self.scale,
            self.y - f64::from(y) * self.scale,
        )
    }

    fn cubic(&mut self, b: Pt, c: Pt, d: Pt) {
        flatten_cubic(self.at, b, c, d, &mut self.outline);
        self.at = d;
    }
}

/// A text as an SVG path ([`Text::sketch`]), from its box's top left. It
/// depends only on the words, the font, the spacing, the alignment and the
/// width in ems (`width / size`): moved or scaled, it stays the same.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sketch {
    /// In [`SKETCH_UNITS`] to the em, whole numbers.
    pub path: String,
    /// How far right the letters reach, in ems.
    pub width: f64,
    /// The height of the lines, in ems.
    pub height: f64,
}

/// A sketch's units to the em: finer than any font here.
pub const SKETCH_UNITS: f64 = 16384.0;

struct Tracer {
    scale: f64,
    x: f64,
    y: f64,
    right: f64,
    out: String,
}

impl Tracer {
    fn put(&mut self, command: char, points: &[(f32, f32)]) {
        self.out.push(command);
        for (i, &(x, y)) in points.iter().enumerate() {
            let x = self.x + f64::from(x) * self.scale;
            let y = self.y - f64::from(y) * self.scale;
            self.right = self.right.max(x);
            let whole = |v: f64| (v * SKETCH_UNITS).round() as i64;
            let gap = if i > 0 { " " } else { "" };
            // Writing to a String cannot fail.
            let _ = write!(self.out, "{gap}{} {}", whole(x), whole(y));
        }
    }
}

impl OutlineBuilder for Tracer {
    fn move_to(&mut self, x: f32, y: f32) {
        self.put('M', &[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.put('L', &[(x, y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.put('Q', &[(x1, y1), (x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.put('C', &[(x1, y1), (x2, y2), (x, y)]);
    }

    fn close(&mut self) {
        self.out.push('Z');
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.at = self.pt(x, y);
        self.outline.push(self.at);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.at = self.pt(x, y);
        self.outline.push(self.at);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        // The same curve as a cubic: its handles two thirds of the way.
        let (a, q, d) = (self.at, self.pt(x1, y1), self.pt(x, y));
        let third = |p: Pt| (p.0 + (q.0 - p.0) * 2.0 / 3.0, p.1 + (q.1 - p.1) * 2.0 / 3.0);
        self.cubic(third(a), third(d), d);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (b, c, d) = (self.pt(x1, y1), self.pt(x2, y2), self.pt(x, y));
        self.cubic(b, c, d);
    }

    fn close(&mut self) {
        if !self.outline.is_empty() {
            self.out.push(std::mem::take(&mut self.outline));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill::fill;

    fn text(words: &str) -> Text {
        Text {
            words: words.into(),
            font: "inter".into(),
            size: 0.1,
            at: [0.1, 0.1],
            width: 0.8,
            spacing: 1.2,
            align: Align::Left,
        }
    }

    /// The styles of a line, as `b`, `i`, `x` (both) and `.`.
    fn marks(line: &str) -> (String, String) {
        styled(line, Style::default())
            .into_iter()
            .map(|(c, s)| {
                let k = match (s.bold, s.italic) {
                    (true, true) => 'x',
                    (true, false) => 'b',
                    (false, true) => 'i',
                    _ => '.',
                };
                (c, k)
            })
            .unzip()
    }

    fn drawn(t: &Text, w: usize, h: usize) -> Vec<f32> {
        let mut c = vec![0f32; w * h];
        fill(&mut c, w, h, &t.outlines(w, h));
        c
    }

    /// The lines' baselines, and how many glyphs each has.
    fn lines(t: &Text) -> Vec<usize> {
        let mut out: Vec<(f64, usize)> = Vec::new();
        for g in t.lay_out().0 {
            match out.last_mut() {
                Some((y, n)) if (*y - g.y).abs() < 1e-6 => *n += 1,
                _ => out.push((g.y, 1)),
            }
        }
        out.into_iter().map(|(_, n)| n).collect()
    }

    #[test]
    fn every_font_opens_and_draws() {
        assert_eq!(FONTS[FALLBACK].id, "inter");
        for (f, faces) in FONTS.iter().zip(FACES.iter()) {
            for (file, face) in f.files.iter().zip(faces) {
                assert!(file.is_none() || face.is_some(), "{} opens", f.id);
            }
            let mut t = text("Ag");
            t.font = f.id.into();
            t.validate().unwrap();
            assert!(t.missing().is_empty(), "{}", f.id);
            let ink: f32 = drawn(&t, 200, 100).iter().sum();
            assert!(ink > 20.0, "{}: {ink}", f.id);
            // A bold is a bold, and where there is none nothing changes.
            t.words = "**Ag**".into();
            let bold: f32 = drawn(&t, 200, 100).iter().sum();
            assert_eq!(f.has_bold(), bold > ink * 1.02, "{}: {ink} {bold}", f.id);
        }
        let ids: std::collections::BTreeSet<_> = FONTS.iter().map(|f| f.id).collect();
        assert_eq!(ids.len(), FONTS.len());
    }

    #[test]
    fn a_sketch_is_the_text_wherever_it_lies() {
        let mut t = text("Slow *water*");
        let sketch = t.sketch();
        assert!(sketch.path.starts_with('M') && sketch.path.ends_with('Z'));
        assert!((sketch.height * t.size - t.height()).abs() < 1e-9);
        // Its corners are the outline's, at the size it is drawn.
        let (w, h) = (4000, 3000);
        let right = t
            .outlines(w, h)
            .iter()
            .flatten()
            .map(|p| p.0)
            .fold(0.0, f64::max);
        let em = t.size * w as f64;
        let drawn = t.at[0] * w as f64 + sketch.width * em;
        assert!((right - drawn).abs() < em * 0.01, "{right} {drawn}");
        t.at = [0.7, 0.9];
        (t.size, t.width) = (t.size * 2.0, t.width * 2.0);
        assert_eq!(t.sketch(), sketch);
    }

    #[test]
    fn marks_are_read_in_pairs() {
        assert_eq!(marks("a **b** *c*"), ("a b c".into(), "..b.i".into()));
        assert_eq!(marks("***a*** b"), ("a b".into(), "x..".into()));
        assert_eq!(marks("**a *b***"), ("a b".into(), "bbx".into()));
        assert_eq!(marks("un**bel**ievable").1, "..bbb.......");
        // Not marks: alone, or with space where a word should be.
        for plain in ["2 * 3 * 4", "a* b", "**a", "5 ** 6"] {
            assert_eq!(marks(plain).0, plain);
        }
        assert_eq!(marks("\\*a\\*").0, "*a*");
    }

    #[test]
    fn headings_and_lists_are_read() {
        let b = blocks("# One\n### Three\n#no\n- dot\n3. three\n9. four\n\n5. five\nx\n2. two");
        let marks: Vec<_> = b.iter().map(|b| b.mark.as_deref().unwrap_or("")).collect();
        let dot = "\u{2022}";
        assert_eq!(marks, ["", "", "", dot, "3.", "4.", "", "5.", "", "2."]);
        assert_eq!((b[0].scale, b[1].scale, b[2].scale), (2.0, 1.2, 1.0));
        assert_eq!((b[0].text.as_str(), b[2].text.as_str()), ("One", "#no"));
    }

    #[test]
    fn lines_break_the_same_at_every_size() {
        let mut t = text("The quick brown fox jumps over the lazy dog, and over it again");
        t.size = 0.05;
        t.width = 0.37;
        let lines = lines(&t);
        assert!(lines.len() > 2, "{lines:?}");
        // What is drawn small is what is drawn large, shrunk.
        let (big, small) = (drawn(&t, 1200, 800), drawn(&t, 300, 200));
        for (i, v) in small.iter().enumerate() {
            let (x, y) = (i % 300 * 4, i / 300 * 4);
            let there: f32 = (0..16).map(|k| big[(y + k / 4) * 1200 + x + k % 4]).sum();
            assert!((there / 16.0 - v).abs() < 0.12, "{x},{y}");
        }
    }

    #[test]
    fn alignment_moves_lines_within_the_box() {
        let edges = |align| {
            let mut t = text("one two three four five six");
            (t.width, t.align) = (0.5, align);
            let gs = t.lay_out().0;
            let first = gs[0].y;
            let on: Vec<f64> = gs.iter().filter(|g| g.y == first).map(|g| g.x).collect();
            (on[0], *on.last().unwrap())
        };
        let (left, center) = (edges(Align::Left), edges(Align::Center));
        let (right, both) = (edges(Align::Right), edges(Align::Justify));
        assert_eq!(left.0, 0.0);
        assert!(center.0 > left.0 && right.0 > center.0);
        assert!((right.0 - 2.0 * center.0).abs() < 1e-9);
        // Justified: it starts at the left and ends where the right one does.
        assert_eq!(both.0, 0.0);
        assert!((both.1 - right.1).abs() < 1e-9);
    }

    #[test]
    fn letters_keep_their_holes() {
        let mut t = text("O");
        (t.size, t.at) = (0.9, [0.1, 0.0]);
        let c = drawn(&t, 100, 100);
        let g = &t.lay_out().0[0];
        // On the row through the middle of the O: ink, its hole, ink.
        let y = ((g.y - 0.36) * 90.0) as usize;
        let row: String = (0..100)
            .map(|x| if c[y * 100 + x] > 0.5 { '#' } else { ' ' })
            .collect();
        assert_eq!(row.split_whitespace().count(), 2, "[{row}]");
    }

    #[test]
    fn a_letter_the_font_lacks_comes_from_inter() {
        let mut t = text("\u{0416}"); // Zhe: Anton may lack it, Inter does not
        t.font = "monoton".into();
        assert!(t.missing().is_empty());
        assert_eq!(t.lay_out().0.len(), 1);
        t.words = "a\u{1F600}b\u{4E2D}".into();
        assert_eq!(t.missing(), ['\u{1F600}', '\u{4E2D}']);
        assert_eq!(t.lay_out().0.len(), 2, "left out, not a box");
    }

    #[test]
    fn a_word_too_long_and_no_words_at_all() {
        let mut t = text("incomprehensibilities so");
        t.width = 0.1;
        assert_eq!(lines(&t), [21, 2]);
        for empty in ["", " \n ", "# ", "****"] {
            t.words = empty.into();
            t.validate().unwrap();
            t.outlines(100, 100);
        }
    }

    #[test]
    fn bad_settings_are_refused() {
        let refused = |f: fn(&mut Text)| {
            let mut t = text("a");
            f(&mut t);
            t.validate().unwrap_err().to_string()
        };
        assert!(refused(|t| t.font = "comic".into()).contains("no font `comic`"));
        assert!(refused(|t| t.size = f64::NAN).contains("size"));
        assert!(refused(|t| t.width = 0.0).contains("width"));
        assert!(refused(|t| t.spacing = 9.0).contains("spacing"));
        assert!(refused(|t| t.at[1] = 9.0).contains("near"));
        assert!(refused(|t| t.words = "a".repeat(MAX_CHARS + 1)).contains("letters"));
    }
}
