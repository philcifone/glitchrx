//! Audio building blocks shared by the effects: delay lines, Freeverb's comb
//! and allpass filters, a slow sweep oscillator (LFO), and deterministic
//! `exp`, `ln`, `pow` and sine.
//!
//! Everything here uses only `+ - * /` and comparisons on `f64` (SPEC D-25).
//! The platform's `exp`, `sin` and `pow` may differ in the last bit between
//! operating systems, which would change output bytes; IEEE basic operations
//! never do.

/// `e^x` from basic operations: split `x = n*ln2 + r` with `|r| <= ln2/2`,
/// sum the Taylor series for `e^r` (converged well below f64 precision by 20
/// terms at that size), and scale by `2^n` by building the exponent bits.
pub fn exp(x: f64) -> f64 {
    const LN2: f64 = std::f64::consts::LN_2;
    if x.is_nan() {
        return x;
    }
    let x = x.clamp(-700.0, 700.0);
    let n = (x / LN2).round();
    let r = x - n * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=20 {
        term = term * r / k as f64;
        sum += term;
    }
    // 2^n as an exact f64: biased exponent n + 1023, zero mantissa.
    let n = n as i64;
    let two_n = f64::from_bits(((n + 1023) as u64) << 52);
    sum * two_n
}

/// Natural logarithm from basic operations, for `x > 0` (0 and below give
/// negative infinity). Split `x = m * 2^e` with `m` in [1, 2) by reading
/// the float's bits, then `ln m = 2 atanh(z)` with `z = (m - 1) / (m + 1)`,
/// at most 1/3, whose odd series `z + z^3/3 + z^5/5 + ...` is below f64
/// precision after 30 terms.
pub fn ln(x: f64) -> f64 {
    const LN2: f64 = std::f64::consts::LN_2;
    if x.is_nan() {
        return x;
    }
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return x;
    }
    // Subnormals: scale into the normal range first (exactly, by 2^54).
    let (x, extra) = if x < f64::MIN_POSITIVE {
        (x * 18014398509481984.0, -54i64)
    } else {
        (x, 0)
    };
    let bits = x.to_bits();
    let e = ((bits >> 52) & 0x7ff) as i64 - 1023 + extra;
    let m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let mut term = z;
    let mut sum = 0.0;
    for k in 0..30 {
        sum += term / (2 * k + 1) as f64;
        term *= z2;
    }
    e as f64 * LN2 + 2.0 * sum
}

/// `x^y` for `x >= 0`, as `exp(y ln x)`; `0^y` is 0 for `y > 0` and 1 for
/// `y = 0`.
pub fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return 1.0;
    }
    // Exact where it is easy to be: exp(ln x) is a hair off x.
    if y == 1.0 {
        return x;
    }
    if x <= 0.0 {
        return 0.0;
    }
    exp(y * ln(x))
}

/// `sin(2 pi t)`, with `t` in turns (1.0 is a full circle), from basic
/// operations only.
///
/// Working in turns makes range reduction exact: `t - round(t)` loses
/// nothing, where reducing radians by a rounded 2 pi would. The symmetry
/// `sin(x) = sin(pi - x)` then folds the angle into a quarter circle,
/// where the Taylor series to x^19 is accurate to about 1e-16.
pub fn sin_turns(t: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    let mut r = t - t.round(); // -0.5 ..= 0.5
    if r > 0.25 {
        r = 0.5 - r;
    } else if r < -0.25 {
        r = -0.5 - r;
    }
    let x = r * TAU; // -pi/2 ..= pi/2
    let x2 = x * x;
    // Horner form of x - x^3/3! + x^5/5! - ... - x^19/19!, innermost first.
    let mut sum = 0.0;
    for k in (1..=9).rev() {
        let n = (2 * k + 1) as f64;
        sum = (1.0 - sum) * x2 / (n * (n - 1.0));
    }
    x * (1.0 - sum)
}

/// `cos(2 pi t)`, with `t` in turns.
pub fn cos_turns(t: f64) -> f64 {
    sin_turns(t + 0.25)
}

/// The angle of the point (`x`, `y`) in turns, 0 up to 1, counted from the
/// x axis toward the y axis; 0 for the origin. Folded until the ratio is at
/// most tan(1/16 turn), where the series for the arctangent is below f64
/// precision after 20 terms.
pub fn atan2_turns(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    let (low, high) = if ax > ay { (ay, ax) } else { (ax, ay) };
    if high == 0.0 {
        return 0.0;
    }
    let z = low / high;
    // atan z = 1/8 turn + atan((z - 1) / (z + 1)).
    let (z, base) = if z > 0.414213562373095 {
        ((z - 1.0) / (z + 1.0), 0.125)
    } else {
        (z, 0.0)
    };
    let z2 = z * z;
    let mut sum = 0.0;
    for k in (0..20).rev() {
        sum = 1.0 / (2 * k + 1) as f64 - z2 * sum;
    }
    let mut t = base + z * sum / std::f64::consts::TAU;
    if ay > ax {
        t = 0.25 - t;
    }
    if x < 0.0 {
        t = 0.5 - t;
    }
    if y < 0.0 {
        t = 1.0 - t;
    }
    // A hair below the axis rounds up to a full turn.
    if t >= 1.0 { 0.0 } else { t }
}

/// The cube root, for `x >= 0`: a first guess from a third of the float's
/// exponent, within a few percent, then Newton's method, which squares the
/// error each time.
pub fn cbrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits(x.to_bits() / 3 + 0x2A9F_7893_0000_0000);
    for _ in 0..4 {
        y = (2.0 * y + x / (y * y)) / 3.0;
    }
    y
}

/// How often (in samples) an [`Lfo`] yields a new value. Effects recompute
/// their swept coefficients only then, which is what makes them fast: the
/// exponentials and sines cost far more than the filtering. Audacity does
/// the same (every 20 samples in its phaser, 30 in its wahwah); a sweep
/// lasts thousands of samples, so the steps never show.
pub const LFO_EVERY: u64 = 16;

/// A low-frequency oscillator, as Audacity's phaser and wahwah use, with
/// its period in samples rather than Hz. Yields `(1 + cos)/2`, a smooth
/// sweep between 0 and 1, every [`LFO_EVERY`] samples.
pub struct Lfo {
    period: f64,
    start: f64,
    n: u64,
}

impl Lfo {
    /// `period` in samples (at least 1); `start` in turns.
    pub fn new(period: usize, start: f64) -> Lfo {
        Lfo {
            period: period.max(1) as f64,
            start,
            n: 0,
        }
    }

    /// Advance one sample. Every [`LFO_EVERY`] samples (starting with the
    /// first) returns the sweep's value there, 0 ..= 1; otherwise `None`,
    /// and the caller keeps using the last value.
    pub fn tick(&mut self) -> Option<f64> {
        let n = self.n;
        self.n += 1;
        if !n.is_multiple_of(LFO_EVERY) {
            return None;
        }
        // Phase from the sample count each time, not by adding up a step,
        // so rounding never drifts over millions of samples.
        let t = self.start + (n % self.period as u64) as f64 / self.period;
        Some((1.0 + cos_turns(t)) * 0.5)
    }
}

/// Decibels to a linear gain factor: `10^(db/20)`.
pub fn db_to_gain(db: f64) -> f64 {
    exp(db * (std::f64::consts::LN_10 / 20.0))
}

/// A fixed-length delay line (ring buffer) of past values.
pub struct Ring {
    buf: Vec<f64>,
    pos: usize,
}

impl Ring {
    /// A line `len` samples long, full of silence. `len` must be >= 1.
    pub fn new(len: usize) -> Ring {
        Ring {
            buf: vec![0.0; len.max(1)],
            pos: 0,
        }
    }

    /// The value written `len` samples ago.
    #[inline]
    pub fn oldest(&self) -> f64 {
        self.buf[self.pos]
    }

    /// Replace the oldest value with `v` and advance.
    #[inline]
    pub fn push(&mut self, v: f64) {
        self.buf[self.pos] = v;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
    }
}

/// Freeverb's lowpass-feedback comb filter.
pub struct Comb {
    ring: Ring,
    store: f64,
    feedback: f64,
    damp: f64,
}

impl Comb {
    pub fn new(len: usize, feedback: f64, damp: f64) -> Comb {
        Comb {
            ring: Ring::new(len),
            store: 0.0,
            feedback,
            damp,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let out = self.ring.oldest();
        // One-pole lowpass in the feedback path: high frequencies die out
        // faster, which is what "damping" means.
        self.store = out * (1.0 - self.damp) + self.store * self.damp;
        self.ring.push(input + self.store * self.feedback);
        out
    }
}

/// Freeverb's allpass diffuser (feedback 0.5).
pub struct Allpass {
    ring: Ring,
}

impl Allpass {
    pub fn new(len: usize) -> Allpass {
        Allpass {
            ring: Ring::new(len),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let delayed = self.ring.oldest();
        self.ring.push(input + delayed * 0.5);
        delayed - input
    }
}

/// An oscillator's waveform, for tremolo, ring modulation and tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    /// Rising ramp, then a drop.
    Saw,
    /// A drop, then a falling ramp (Audacity's "inverse sawtooth").
    InverseSaw,
    Square,
}

impl Wave {
    /// The names a `wave` setting takes, in this order.
    pub const NAMES: [&'static str; 5] = ["sine", "triangle", "saw", "inverse-saw", "square"];

    /// The wave for one of [`Wave::NAMES`]; sine for anything else.
    pub fn from_name(name: &str) -> Wave {
        match name {
            "triangle" => Wave::Triangle,
            "saw" => Wave::Saw,
            "inverse-saw" => Wave::InverseSaw,
            "square" => Wave::Square,
            _ => Wave::Sine,
        }
    }

    /// The wave at `t` turns, -1 ..= 1. Every shape starts at 0 rising
    /// (the square at +1), so `start` means the same for all of them.
    pub fn at(self, t: f64) -> f64 {
        let f = t - t.floor(); // 0 .. 1
        match self {
            Wave::Sine => sin_turns(t),
            Wave::Triangle => {
                let g = f + 0.25;
                let g = g - g.floor();
                1.0 - 4.0 * (g - 0.5).abs()
            }
            Wave::Saw => {
                let g = f + 0.5;
                2.0 * (g - g.floor()) - 1.0
            }
            Wave::InverseSaw => -Wave::Saw.at(t),
            Wave::Square => {
                if f < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

/// An oscillator with its period in samples, evaluated at every sample
/// (unlike [`Lfo`], which steps): tones and ring modulation run at periods
/// of a few samples, where steps would show.
///
/// The wave repeats every `period` samples, so the first period's values
/// are kept in a table and read back after that (0.4.2 phase 3d). Each is
/// the very same computation as before, so the bytes do not change; only
/// the sine series (nine divisions) is no longer run for every sample.
pub struct Osc {
    wave: Wave,
    period: f64,
    start: f64,
    /// Where in the period the current sample falls: the count modulo
    /// the period, kept by wrapping instead of dividing.
    at: usize,
    /// The first period's values, filled as they are first reached; empty
    /// for a period too long to be worth keeping.
    table: Vec<f64>,
    keep: bool,
}

/// The longest period kept in a table: 2^20 values, 8 MB. Longer waves
/// (sweeps over many rows) are computed each time, as before.
const OSC_TABLE_MAX: usize = 1 << 20;

impl Osc {
    /// `period` in samples (at least 1); `start` in turns.
    pub fn new(wave: Wave, period: usize, start: f64) -> Osc {
        let period = period.max(1);
        Osc {
            wave,
            period: period as f64,
            start,
            at: 0,
            table: Vec::new(),
            keep: period <= OSC_TABLE_MAX,
        }
    }

    /// The value at the current sample, -1 ..= 1, then advance one.
    #[inline]
    pub fn tick(&mut self) -> f64 {
        // Phase from the position in the period each time, so it never
        // drifts.
        let v = match self.table.get(self.at) {
            Some(&v) => v,
            None => {
                let v = self.wave.at(self.start + self.at as f64 / self.period);
                if self.keep {
                    // Reached in order, so this is the table's next value.
                    self.table.push(v);
                }
                v
            }
        };
        self.at += 1;
        if self.at as f64 == self.period {
            self.at = 0;
        }
        v
    }
}

/// A delay line read at fractional delays, by linear interpolation between
/// the two nearest samples: the swept delays of the flanger and chorus.
pub struct DelayLine {
    buf: Vec<f64>,
    /// Where the next value goes.
    pos: usize,
}

impl DelayLine {
    /// Room for delays up to `max` samples.
    pub fn new(max: usize) -> DelayLine {
        DelayLine {
            buf: vec![0.0; max.max(1) + 2],
            pos: 0,
        }
    }

    /// The value from `d` samples ago (1 is the last one pushed), clamped
    /// to the line's length. Silence before anything was pushed.
    #[inline]
    pub fn read(&self, d: f64) -> f64 {
        let len = self.buf.len();
        let d = d.clamp(1.0, (len - 2) as f64);
        let k = d.floor();
        let frac = d - k;
        let k = k as usize;
        // `pos + len - k - 1` is at least `pos + 1` and below `2 len`, so
        // one subtraction wraps it: the same index as `% len`, without a
        // division per read.
        let wrap = |i: usize| if i >= len { i - len } else { i };
        let a = self.buf[wrap(self.pos + len - k)];
        let b = self.buf[wrap(self.pos + len - k - 1)];
        a + (b - a) * frac
    }

    #[inline]
    pub fn push(&mut self, v: f64) {
        self.buf[self.pos] = v;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table gives the very bits the oscillator computed before it had
    /// one (the phase from the count, every sample), for every wave, over
    /// several periods, including one too long to keep.
    #[test]
    fn angles_and_cube_roots_match_the_platforms() {
        for i in 0..1000 {
            let t = i as f64 / 1000.0;
            let r = 0.001 + (i % 7) as f64;
            let (y, x) = (sin_turns(t) * r, cos_turns(t) * r);
            let d = (atan2_turns(y, x) - t).abs();
            assert!(d.min(1.0 - d) < 1e-14, "{t}: {d}");
        }
        assert_eq!(atan2_turns(0.0, 0.0), 0.0);
        assert_eq!(atan2_turns(0.0, -1.0), 0.5);
        for i in 1..2000 {
            let x = i as f64 * i as f64 * 1e-6;
            assert!((cbrt(x) / x.cbrt() - 1.0).abs() < 1e-14, "{x}");
        }
        assert_eq!(cbrt(0.0), 0.0);
    }

    #[test]
    fn the_oscillator_table_changes_no_bits() {
        for wave in Wave::NAMES.map(Wave::from_name) {
            for period in [1, 2, 3, 7, 100, 6001, OSC_TABLE_MAX + 3] {
                for start in [0.0, 0.3, 0.75] {
                    let mut osc = Osc::new(wave, period, start);
                    let ticks = (3 * period + 5).min(40_000);
                    for n in 0..ticks as u64 {
                        let p = period as f64;
                        let want = wave.at(start + (n % period as u64) as f64 / p);
                        assert_eq!(osc.tick().to_bits(), want.to_bits(), "{n} of {period}");
                    }
                }
            }
        }
    }

    /// The delay line's wrapped index equals the one `%` gave.
    #[test]
    fn the_delay_line_reads_as_before() {
        for max in [1, 2, 5, 64] {
            let mut line = DelayLine::new(max);
            for i in 0..300 {
                line.push(i as f64);
                let len = line.buf.len();
                for d in [0.5, 1.0, 1.25, 2.7, max as f64, max as f64 + 9.0] {
                    let dc = d.clamp(1.0, (len - 2) as f64);
                    let k = dc.floor() as usize;
                    let a = line.buf[(line.pos + len - k) % len];
                    let b = line.buf[(line.pos + len - k - 1) % len];
                    let want = a + (b - a) * (dc - dc.floor());
                    assert_eq!(line.read(d).to_bits(), want.to_bits());
                }
            }
        }
    }

    #[test]
    fn ln_and_pow_match_the_platform_closely() {
        for &x in &[
            1e-300, 1e-9, 0.001, 0.1, 0.5, 1.0, 1.5, 2.0, 3.0, 10.0, 255.0, 1e9, 1e300,
        ] {
            let (ours, std) = (ln(x), x.ln());
            assert!(
                (ours - std).abs() <= 1e-14 * std.abs().max(1.0),
                "ln({x}): {ours} vs {std}"
            );
        }
        assert_eq!(ln(1.0), 0.0);
        assert_eq!(ln(0.0), f64::NEG_INFINITY);
        for &(x, y) in &[
            (0.5, 2.2),
            (0.25, 0.5),
            (0.9, 1.0 / 2.2),
            (2.0, 10.0),
            (0.01, 3.0),
        ] {
            let (ours, std) = (pow(x, y), x.powf(y));
            assert!(
                (ours - std).abs() <= 1e-13 * std.max(1e-300),
                "pow({x}, {y}): {ours} vs {std}"
            );
        }
        assert_eq!(pow(0.0, 2.0), 0.0);
        assert_eq!(pow(0.0, 0.0), 1.0);
    }

    #[test]
    fn exp_matches_std_closely() {
        for x in [-20.0, -3.3, -1.0, -0.1, 0.0, 0.5, 1.0, 2.5, 10.0, 40.0] {
            let rel = (exp(x) - x.exp()).abs() / x.exp();
            assert!(rel < 1e-14, "exp({x}): {} vs {}", exp(x), x.exp());
        }
        assert_eq!(exp(0.0), 1.0);
    }

    #[test]
    fn sine_matches_std_closely() {
        for i in -400..=400 {
            let t = i as f64 / 97.0;
            let want = (t * std::f64::consts::TAU).sin();
            assert!((sin_turns(t) - want).abs() < 1e-14, "sin_turns({t})");
            let want = (t * std::f64::consts::TAU).cos();
            assert!((cos_turns(t) - want).abs() < 1e-14, "cos_turns({t})");
        }
        assert_eq!(sin_turns(0.0), 0.0);
        assert!((sin_turns(0.25) - 1.0).abs() < 1e-15);
        assert!((cos_turns(0.0) - 1.0).abs() < 1e-15);
    }

    #[test]
    fn lfo_sweeps_between_zero_and_one() {
        let p = 8 * LFO_EVERY as usize;
        let mut lfo = Lfo::new(p, 0.0);
        let all: Vec<Option<f64>> = (0..=p).map(|_| lfo.tick()).collect();
        // A value every LFO_EVERY samples, nothing in between.
        assert!(
            all.iter()
                .enumerate()
                .all(|(i, v)| v.is_some() == (i as u64).is_multiple_of(LFO_EVERY))
        );
        let v: Vec<f64> = all.into_iter().flatten().collect();
        assert!((v[0] - 1.0).abs() < 1e-15); // starts at the top
        assert!(v[4].abs() < 1e-15); // bottom half a period later
        assert_eq!(v[8], v[0]); // and repeats
        assert!(v.iter().all(|x| (0.0..=1.0).contains(x)));
    }

    #[test]
    fn decibels() {
        assert!((db_to_gain(20.0) - 10.0).abs() < 1e-12);
        assert!((db_to_gain(-6.0) - 0.501_187_233_627_272_2).abs() < 1e-12);
    }

    #[test]
    fn ring_delays_by_its_length() {
        let mut r = Ring::new(3);
        let mut out = Vec::new();
        for v in 1..=6 {
            out.push(r.oldest());
            r.push(v as f64);
        }
        assert_eq!(out, [0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn waves_start_at_zero_and_stay_in_range() {
        for (name, at0) in Wave::NAMES.iter().zip([0.0, 0.0, 0.0, 0.0, 1.0]) {
            let w = Wave::from_name(name);
            assert!((w.at(0.0) - at0).abs() < 1e-12, "{name}");
            for k in 0..=400 {
                let v = w.at(k as f64 / 100.0 - 2.0);
                assert!((-1.0..=1.0).contains(&v), "{name} {v}");
            }
        }
        assert!((Wave::Triangle.at(0.25) - 1.0).abs() < 1e-12);
        assert!((Wave::Saw.at(0.25) - 0.5).abs() < 1e-12);
        assert!((Wave::InverseSaw.at(0.25) + 0.5).abs() < 1e-12);
        assert_eq!(Wave::Square.at(0.75), -1.0);
    }

    #[test]
    fn delay_line_reads_between_samples() {
        let mut d = DelayLine::new(4);
        for v in [1.0, 2.0, 3.0, 4.0] {
            d.push(v);
        }
        assert_eq!(d.read(1.0), 4.0);
        assert_eq!(d.read(3.0), 2.0);
        assert_eq!(d.read(1.5), 3.5);
        // Past its length it reads its oldest.
        assert_eq!(d.read(99.0), 1.0);
    }
}
