//! The generators (0.4.0): `noise` and `tone`, after Audacity's Generate
//! menu. Audacity's generators replace the selection; these blend what
//! they make with the samples by `mix`, so at 1 they replace them as
//! Audacity's do, and below it they lay grain or stripes over the picture.

use std::cell::Cell;

use super::{Effect, EffectInfo, Filter, Group, PlacementDefaults, Window};
use crate::dsp::{Osc, Wave};
use crate::error::Result;
use crate::params::{Bound, Kind, ParamSpec, Params};
use crate::rng::{Rng, derive};

/// The shared `amplitude` setting.
const AMPLITUDE: ParamSpec = ParamSpec {
    name: "amplitude",
    kind: Kind::Float { min: 0.0, max: 1.0 },
    default: "0.8",
    help: "loudness of what is generated, 1 being full scale (Audacity's default is 0.8)",
};

/// The shared `mix` setting.
const MIX: ParamSpec = ParamSpec {
    name: "mix",
    kind: Kind::Float { min: 0.0, max: 1.0 },
    default: "0.3",
    help: "share of the generated signal in the output; 1 replaces the samples, as Audacity does",
};

/// Every effect starts on the whole picture (D-56); `mix` keeps that from
/// wiping it out.
const WHOLE: PlacementDefaults = PlacementDefaults {
    region: "0%:100%",
    hits: "0",
    len: "10%",
};

// -- noise ---------------------------------------------------------------------

const COLORS: [&str; 3] = ["white", "pink", "brown"];

pub static NOISE: EffectInfo = EffectInfo {
    id: "noise",
    group: Group::Data,
    version: 1,
    upgrades: &[],
    audacity: "Noise (Generate menu)",
    summary: "Mixes random samples into the picture: white for fine grain, pink and brown for blotchier color.",
    details: "Audacity's noise generator. `white` draws every sample afresh, evenly between \
              -`amplitude` and `amplitude`: per-byte static. `pink` runs white noise through Paul \
              Kellet's filter, as Audacity does, so neighboring samples lean together and the \
              grain is coarser. `brown` adds up white noise with a slight leak back to zero: a \
              slow random walk that drifts through colors along the rows. Each window and \
              channel draws from its own stream of the seed.",
    params: &[
        ParamSpec {
            name: "color",
            kind: Kind::Choice(&COLORS),
            default: "white",
            help: "white, pink or brown: how much neighboring samples lean together",
        },
        AMPLITUDE,
        MIX,
    ],
    placement: WHOLE,
    random_within: true,
    // Noise is per sample: a smaller raster has fewer, so its grain is
    // coarser on screen than the export's.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --noise color=brown,mix=1,hits=6,len=2% photo.jpg",
    build: build_noise,
};

fn build_noise(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Noise {
        color: match p.choice("color") {
            "pink" => Color::Pink,
            "brown" => Color::Brown,
            _ => Color::White,
        },
        amplitude: p.float("amplitude"),
        mix: p.float("mix"),
    }))
}

#[derive(Clone, Copy)]
enum Color {
    White,
    Pink,
    Brown,
}

struct Noise {
    color: Color,
    amplitude: f64,
    mix: f64,
}

/// One channel's noise source.
struct Hiss {
    rng: Rng,
    color: Color,
    amplitude: f64,
    mix: f64,
    /// Paul Kellet's seven filter states (pink).
    b: [f64; 7],
    /// The random walk's position (brown).
    y: f64,
}

impl Hiss {
    /// Uniform in -1 .. 1, from the top 53 bits of a draw: exact in f64.
    fn white(&mut self) -> f64 {
        let u = (self.rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
        2.0 * u - 1.0
    }

    fn sample(&mut self) -> f64 {
        let w = self.white();
        match self.color {
            Color::White => w,
            Color::Pink => {
                // Paul Kellet's "refined" pink filter: six leaky integrators
                // at spread-out rates whose sum falls 3 dB per octave.
                let b = &mut self.b;
                b[0] = 0.99886 * b[0] + w * 0.0555179;
                b[1] = 0.99332 * b[1] + w * 0.0750759;
                b[2] = 0.96900 * b[2] + w * 0.1538520;
                b[3] = 0.86650 * b[3] + w * 0.3104856;
                b[4] = 0.55000 * b[4] + w * 0.5329522;
                b[5] = -0.7616 * b[5] - w * 0.0168980;
                let pink = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
                b[6] = w * 0.115926;
                // About the loudness of the white noise.
                (pink * 0.2).clamp(-1.0, 1.0)
            }
            Color::Brown => {
                // A leaky random walk, reflected at full scale.
                let mut y = 0.997 * self.y + w * 0.05;
                if y > 1.0 {
                    y = 2.0 - y;
                } else if y < -1.0 {
                    y = -2.0 - y;
                }
                self.y = y;
                y
            }
        }
    }
}

impl Filter for Hiss {
    fn process(&mut self, x: &mut [f64]) {
        for v in x {
            let n = self.sample() * self.amplitude;
            *v = *v * (1.0 - self.mix) + n * self.mix;
        }
    }
}

impl Effect for Noise {
    fn run(&self, w: &mut Window<'_>, rng: &mut Rng) -> Result<()> {
        // One stream per channel, derived from this window's, so a channel's
        // noise never depends on how much another one drew.
        let seed = rng.next_u64();
        let channel = Cell::new(0u64);
        w.filter(|| {
            let ch = channel.get();
            channel.set(ch + 1);
            Hiss {
                rng: Rng::new(derive(seed, ch)),
                color: self.color,
                amplitude: self.amplitude,
                mix: self.mix,
                b: [0.0; 7],
                y: 0.0,
            }
        })
    }
}

// -- tone ----------------------------------------------------------------------

pub static TONE: EffectInfo = EffectInfo {
    id: "tone",
    group: Group::Data,
    version: 1,
    upgrades: &[],
    audacity: "Tone (Generate menu)",
    summary: "Mixes a steady wave into the picture: even stripes, smooth or hard-edged.",
    details: "Audacity's tone generator: a sine, triangle, saw or square wave of `amplitude`, \
              one cycle every `period`. A period of a few pixels makes stripes across each row; \
              since a pixel's colors are neighboring samples, the stripes are colored unless the \
              period is a whole number of pixels. A period that does not divide the row \
              slants them.",
    params: &[
        ParamSpec {
            name: "period",
            kind: Kind::Size,
            default: "8px",
            help: "length of one cycle (px, rows, % or bytes)",
        },
        ParamSpec {
            name: "wave",
            kind: Kind::Choice(&Wave::NAMES),
            default: "sine",
            help: "the wave's shape: sine, triangle, saw, inverse-saw or square",
        },
        ParamSpec {
            name: "start",
            kind: Kind::Float { min: 0.0, max: 1.0 },
            default: "0",
            help: "where in its cycle the wave starts, in turns (0.5 is half way)",
        },
        AMPLITUDE,
        MIX,
    ],
    placement: WHOLE,
    random_within: false,
    // A cycle a few samples long lines up with the color channels
    // differently in a smaller raster.
    exact_preview: true,
    strokes: false,
    notes: &[],
    example: "glitchrx --tone period=0.25rows,wave=square,mix=1,hits=4,len=3% photo.jpg",
    build: build_tone,
};

fn build_tone(p: &Params) -> Result<Box<dyn Effect>> {
    Ok(Box::new(Tone {
        period: p.size("period"),
        wave: Wave::from_name(p.choice("wave")),
        start: p.float("start"),
        amplitude: p.float("amplitude"),
        mix: p.float("mix"),
    }))
}

struct Tone {
    period: Bound,
    wave: Wave,
    start: f64,
    amplitude: f64,
    mix: f64,
}

struct Hum {
    osc: Osc,
    amplitude: f64,
    mix: f64,
}

impl Filter for Hum {
    fn process(&mut self, x: &mut [f64]) {
        for v in x {
            let t = self.osc.tick() * self.amplitude;
            *v = *v * (1.0 - self.mix) + t * self.mix;
        }
    }
}

impl Effect for Tone {
    fn run(&self, w: &mut Window<'_>, _rng: &mut Rng) -> Result<()> {
        let period = w.samples(w.units.to_raster(w.units.full_bytes(self.period)));
        w.filter(|| Hum {
            osc: Osc::new(self.wave, period, self.start),
            amplitude: self.amplitude,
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
    fn no_mix_changes_nothing() {
        for info in [&NOISE, &TONE] {
            let orig = noise(900, 3);
            let mut b = orig.clone();
            run(make(info, "mix=0").as_ref(), &mut b, 10, Encoding::S16Le);
            assert_eq!(b, orig, "{}", info.id);
        }
    }

    #[test]
    fn every_noise_color_stays_in_range_and_repeats_from_its_seed() {
        for color in COLORS {
            let e = make(&NOISE, &format!("color={color},mix=1,amplitude=1"));
            let mut a = vec![128u8; 30_000];
            let mut b = a.clone();
            run(e.as_ref(), &mut a, 100, Encoding::S16Le);
            run(e.as_ref(), &mut b, 100, Encoding::S16Le);
            assert_eq!(a, b, "{color}");
            assert!(a.iter().any(|&v| v != 128), "{color}");
        }
    }

    #[test]
    fn tone_replaces_with_its_wave() {
        // A square wave of period 2 at full scale replaces everything.
        let e = make(&TONE, "period=2,wave=square,amplitude=0.5,mix=1");
        let mut b = u8_of(&[0.0; 6]);
        run(e.as_ref(), &mut b, 2, Encoding::U8);
        assert_eq!(b, u8_of(&[0.5, -0.5, 0.5, -0.5, 0.5, -0.5]));
    }
}
