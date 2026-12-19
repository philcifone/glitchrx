//! The modulation effects (0.4.0): `tremolo`, `ringmod`, `flanger` and
//! `chorus`. Each is driven by an oscillator whose period is a distance in
//! the picture, like the phaser's LFO: one period is one wave of banding.
//!
//! Tremolo and ring modulation multiply the samples by an oscillator; the
//! flanger and chorus read them back from a delay line whose length the
//! oscillator sweeps. All four are filters ([`Window::filter`]): a fresh
//! oscillator and delay line for every window and channel.

use super::{Effect, EffectInfo, Filter, Group, PlacementDefaults, Window};
use crate::dsp::{DelayLine, Osc, Wave};
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec, Params};
use crate::rng::Rng;

/// The shared `wave` setting.
const WAVE: ParamSpec = ParamSpec {
    name: "wave",
    kind: Kind::Choice(&Wave::NAMES),
    default: "sine",
    help: "the oscillator's shape: sine, triangle, saw, inverse-saw or square",
};

/// The shared `start` setting.
const START: ParamSpec = ParamSpec {
    name: "start",
    kind: Kind::Float { min: 0.0, max: 1.0 },
    default: "0",
    help: "where in its cycle the oscillator starts, in turns (0.5 is half way)",
};

/// The shared `mix` setting.
const fn mix(default: &'static str) -> ParamSpec {
    ParamSpec {
        name: "mix",
        kind: Kind::Float { min: 0.0, max: 1.0 },
        default,
        help: "share of the effect in the output (dry/wet)",
    }
}

/// Every modulation effect starts on the whole picture (D-56).
const WHOLE: PlacementDefaults = PlacementDefaults {
    region: "0%:100%",
    hits: "0",
    len: "10%",
};

/// A distance in the picture as samples per channel in this window, mapped
/// like any distance so a preview shows the same number of waves.
fn samples(w: &Window<'_>, b: Bound) -> usize {
    w.samples(w.units.to_raster(w.units.full_bytes(b)))
}

// -- tremolo -------------------------------------------------------------------

pub static TREMOLO: EffectInfo = EffectInfo {
    id: "tremolo",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "Tremolo",
    summary: "Swells and fades the samples with a slow oscillator: soft bands of washed-out contrast.",
    details: "Audacity's tremolo: each sample is scaled by a gain that the oscillator sweeps \
              between 1 and `1 - depth`, `y = x * ((1 - depth/2) + depth/2 * wave)`. Quieter \
              samples sit nearer the middle of the encoding's range, so in a picture the dips \
              are bands of flattened contrast (mid grey with `u8`). One `period` is one band; \
              a square wave makes them hard-edged.",
    params: &[
        ParamSpec {
            name: "period",
            kind: Kind::Size,
            default: "2rows",
            help: "length of one swell (rows, px, % or bytes)",
        },
        WAVE,
        START,
        ParamSpec {
            name: "depth",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0.4",
            help: "how far the gain dips (Audacity's wet level)",
        },
    ],
    placement: WHOLE,
    random_within: false,
    exact_preview: false,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --tremolo period=6rows,wave=square,depth=0.8 photo.jpg",
    build: build_tremolo,
};

fn build_tremolo(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Tremolo {
        period: p.size("period"),
        wave: Wave::from_name(p.choice("wave")),
        start: p.float("start"),
        depth: p.float("depth"),
    }))
}

struct Tremolo {
    period: Bound,
    wave: Wave,
    start: f64,
    depth: f64,
}

struct Swell {
    osc: Osc,
    depth: f64,
}

impl Filter for Swell {
    fn process(&mut self, x: &mut [f64]) {
        let half = self.depth * 0.5;
        for v in x {
            *v *= (1.0 - half) + half * self.osc.tick();
        }
    }
}

impl Effect for Tremolo {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let period = samples(w, self.period);
        w.filter(|_| Swell {
            osc: Osc::new(self.wave, period, self.start),
            depth: self.depth,
        })
    }
}

// -- ringmod -------------------------------------------------------------------

pub static RINGMOD: EffectInfo = EffectInfo {
    id: "ringmod",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "a ring modulator (Audacity has none built in; the usual Nyquist plug-ins)",
    summary: "Multiplies the samples by a fast oscillator: stripes where the picture flips to its negative and back.",
    details: "`y = x * (1 - mix) + x * wave * mix`. Where the oscillator is negative the \
              sample's sign flips, which in a picture is its negative (about the middle of the \
              encoding's range); where it crosses zero the sample goes quiet. A `period` of a \
              few pixels makes fine stripes across each row, a row or more makes bands.",
    params: &[
        ParamSpec {
            name: "period",
            kind: Kind::Size,
            default: "6px",
            help: "length of one cycle of the carrier (rows, px, % or bytes)",
        },
        WAVE,
        START,
        mix("1"),
    ],
    placement: WHOLE,
    random_within: false,
    // A carrier a few samples long lines up with the color channels
    // differently in a smaller raster, as the phaser's delays do.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --ringmod period=0.5rows,wave=square photo.jpg",
    build: build_ringmod,
};

fn build_ringmod(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Ringmod {
        period: p.size("period"),
        wave: Wave::from_name(p.choice("wave")),
        start: p.float("start"),
        mix: p.float("mix"),
    }))
}

struct Ringmod {
    period: Bound,
    wave: Wave,
    start: f64,
    mix: f64,
}

struct Carrier {
    osc: Osc,
    mix: f64,
}

impl Filter for Carrier {
    fn process(&mut self, x: &mut [f64]) {
        for v in x {
            *v *= (1.0 - self.mix) + self.osc.tick() * self.mix;
        }
    }
}

impl Effect for Ringmod {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let period = samples(w, self.period);
        w.filter(|_| Carrier {
            osc: Osc::new(self.wave, period, self.start),
            mix: self.mix,
        })
    }
}

// -- flanger -------------------------------------------------------------------

pub static FLANGER: EffectInfo = EffectInfo {
    id: "flanger",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "a flanger (Audacity has none built in; the usual Nyquist plug-ins)",
    summary: "Mixes in a copy delayed by a few samples, the delay swept back and forth: shimmering, combed color fringes.",
    details: "A delay line read at a delay the oscillator sweeps between 1 sample and `delay`, \
              with `feedback` from the delayed signal back into the line, mixed with the input. \
              The short delays cancel and reinforce neighboring samples, and since a pixel's \
              colors are neighboring samples, the fringes change color as the delay sweeps. \
              One `period` is one sweep, down and back.",
    params: &[
        ParamSpec {
            name: "delay",
            kind: Kind::Size,
            default: "3px",
            help: "the longest delay in the sweep (px, rows, % or bytes)",
        },
        ParamSpec {
            name: "period",
            kind: Kind::Size,
            default: "6rows",
            help: "length of one sweep (rows, px, % or bytes)",
        },
        START,
        ParamSpec {
            name: "feedback",
            kind: Kind::Float {
                min: -0.99,
                max: 0.99,
            },
            default: "0.5",
            help: "delayed signal fed back into the line; negative inverts it",
        },
        mix("0.5"),
    ],
    placement: WHOLE,
    random_within: false,
    // Delays of a few samples: which color channels they mix depends on the
    // delay modulo 3, as for the phaser.
    exact_preview: true,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --flanger delay=8px,period=2rows,feedback=0.8 photo.jpg",
    build: build_flanger,
};

fn build_flanger(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Flanger {
        delay: p.size("delay"),
        period: p.size("period"),
        start: p.float("start"),
        feedback: p.float("feedback"),
        mix: p.float("mix"),
    }))
}

struct Flanger {
    delay: Bound,
    period: Bound,
    start: f64,
    feedback: f64,
    mix: f64,
}

struct Flange {
    line: DelayLine,
    osc: Osc,
    /// The sweep's reach: from 1 sample to `1 + reach`.
    reach: f64,
    feedback: f64,
    mix: f64,
}

impl Filter for Flange {
    fn process(&mut self, x: &mut [f64]) {
        for v in x {
            let input = *v;
            // A sine from 0 to 1 and back: (1 + wave) / 2.
            let d = 1.0 + self.reach * (1.0 + self.osc.tick()) * 0.5;
            let delayed = self.line.read(d);
            self.line.push(input + delayed * self.feedback);
            *v = input * (1.0 - self.mix) + delayed * self.mix;
        }
    }
}

impl Effect for Flanger {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        // A delay longer than the window is never heard; capping it caps
        // the line's memory too.
        let longest = samples(w, self.delay).min(w.frames().max(1));
        let period = samples(w, self.period);
        w.filter(|_| Flange {
            line: DelayLine::new(longest),
            osc: Osc::new(Wave::Sine, period, self.start),
            reach: (longest - 1) as f64,
            feedback: self.feedback,
            mix: self.mix,
        })
    }
}

// -- chorus --------------------------------------------------------------------

pub static CHORUS: EffectInfo = EffectInfo {
    id: "chorus",
    group: Group::Audio,
    version: 1,
    upgrades: &[],
    audacity: "a chorus (Audacity has none built in; the usual Nyquist plug-ins)",
    summary: "Mixes in several copies, each delayed a little and wavering: a soft, doubled, swimming picture.",
    details: "`voices` copies read from one delay line, each at a delay its own oscillator sweeps \
              between `delay` and `delay * (1 - depth)`, the oscillators spread evenly around the \
              cycle. Their average is mixed with the input; there is no feedback, so unlike the \
              flanger it ghosts rather than rings. Longer delays than the flanger's make \
              separate ghosts instead of color fringes.",
    params: &[
        ParamSpec {
            name: "delay",
            kind: Kind::Size,
            default: "12px",
            help: "the longest delay of each voice (px, rows, % or bytes)",
        },
        ParamSpec {
            name: "depth",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0.3",
            help: "how far each voice's delay wavers, as a share of the delay",
        },
        ParamSpec {
            name: "voices",
            kind: Kind::Int { min: 1, max: 6 },
            default: "3",
            help: "delayed copies mixed in",
        },
        ParamSpec {
            name: "period",
            kind: Kind::Size,
            default: "4rows",
            help: "length of one waver (rows, px, % or bytes)",
        },
        START,
        mix("0.5"),
    ],
    placement: WHOLE,
    random_within: false,
    exact_preview: false,
    strokes: false,
    tabs: None,
    notes: &[],
    example: "glitchrx --chorus delay=1rows,voices=4,depth=0.6 photo.jpg",
    build: build_chorus,
};

fn build_chorus(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Chorus {
        delay: p.size("delay"),
        depth: p.float("depth"),
        voices: p.int("voices") as usize,
        period: p.size("period"),
        start: p.float("start"),
        mix: p.float("mix"),
    }))
}

struct Chorus {
    delay: Bound,
    depth: f64,
    voices: usize,
    period: Bound,
    start: f64,
    mix: f64,
}

struct Choir {
    line: DelayLine,
    oscs: Vec<Osc>,
    longest: f64,
    depth: f64,
    mix: f64,
}

impl Filter for Choir {
    fn process(&mut self, x: &mut [f64]) {
        let share = 1.0 / self.oscs.len() as f64;
        for v in x {
            let input = *v;
            self.line.push(input);
            // Each voice from `longest` down by up to `depth` of it. The
            // line was just pushed, so 1 sample ago is this input itself:
            // read one further.
            let mut wet = 0.0;
            for o in &mut self.oscs {
                let dip = self.depth * (1.0 + o.tick()) * 0.5;
                wet += self.line.read(1.0 + self.longest * (1.0 - dip));
            }
            *v = input * (1.0 - self.mix) + wet * share * self.mix;
        }
    }
}

impl Effect for Chorus {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let longest = samples(w, self.delay).min(w.frames().max(1));
        let period = samples(w, self.period);
        let voices = self.voices.max(1);
        w.filter(|_| Choir {
            line: DelayLine::new(longest + 1),
            oscs: (0..voices)
                .map(|k| Osc::new(Wave::Sine, period, self.start + k as f64 / voices as f64))
                .collect(),
            longest: longest as f64,
            depth: self.depth,
            mix: self.mix,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testutil::*;
    use crate::samples::Encoding;

    #[test]
    fn dry_settings_change_nothing() {
        for (info, dry) in [
            (&TREMOLO, "depth=0"),
            (&RINGMOD, "mix=0"),
            (&FLANGER, "mix=0"),
            (&CHORUS, "mix=0"),
        ] {
            let orig = noise(900, 3);
            let mut b = orig.clone();
            run(make(info, dry).as_ref(), &mut b, 10, Encoding::S16Le);
            assert_eq!(b, orig, "{}", info.id);
        }
    }

    #[test]
    fn defaults_change_the_picture_deterministically() {
        for info in [&TREMOLO, &RINGMOD, &FLANGER, &CHORUS] {
            let e = make(info, "");
            let orig = noise(6000, 9);
            let (mut a, mut b) = (orig.clone(), orig.clone());
            run(e.as_ref(), &mut a, 20, Encoding::U8);
            run(e.as_ref(), &mut b, 20, Encoding::U8);
            assert_ne!(a, orig, "{}", info.id);
            assert_eq!(a, b, "{}", info.id);
        }
    }

    #[test]
    fn tremolo_dips_to_one_minus_depth() {
        // A square wave, period 4 bytes: gain 1 for two samples, then 0.5.
        let e = make(&TREMOLO, "period=4,wave=square,depth=0.5");
        let mut b = u8_of(&[0.5; 8]);
        run(e.as_ref(), &mut b, 1, Encoding::U8);
        assert_eq!(b, u8_of(&[0.5, 0.5, 0.25, 0.25, 0.5, 0.5, 0.25, 0.25]));
    }

    #[test]
    fn ringmod_square_flips_the_sign() {
        let e = make(&RINGMOD, "period=2,wave=square");
        let mut b = u8_of(&[0.5; 6]);
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, u8_of(&[0.5, -0.5, 0.5, -0.5, 0.5, -0.5]));
    }
}
