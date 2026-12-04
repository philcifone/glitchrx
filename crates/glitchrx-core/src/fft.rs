//! Our own FFT (0.5.0), and the short-time transform the spectral effects
//! share (EQ, pitch, Paulstretch).
//!
//! Why our own: an FFT library is free to reorder its sums, use fused
//! multiply-adds or the platform's sine, and so give different bits on
//! another machine or version. glitchRx promises the same bytes
//! everywhere (D-25), so this one uses basic f64 operations in a fixed
//! order, with its sines from [`dsp::sin_turns`].
//!
//! The pieces, bottom up:
//!
//! - [`Plan`]: a radix-2 complex FFT of one power-of-two size, its twiddle
//!   factors and bit-reversal table worked out once.
//! - [`RealPlan`]: a real signal of `n` samples transformed as `n / 2`
//!   complex ones (even samples as real parts, odd as imaginary), then
//!   untangled: about twice as fast as a complex FFT of `n`.
//! - [`plan`]: plans kept by size and shared between threads.
//! - [`spectral`]: a window's samples cut into overlapping Hann-windowed
//!   frames, each transformed, changed by the effect, transformed back
//!   and overlap-added. Frames do not depend on each other, so blocks of
//!   output are built on separate cores, each summing its frames in frame
//!   order: the same sums, and so the same bytes, on any number of cores.

use crate::dsp;
use crate::error::{Error, Result};
use crate::recipe::Cancel;
use crate::samples::Encoding;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A complex number. Its operations are written out (no operator
/// overloading) so the order of every multiply and add is plain to see.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

// Named methods rather than `+ - * /` on purpose (see the struct), so
// Clippy's suggestion to implement the operator traits is declined.
#[allow(clippy::should_implement_trait)]
impl Complex {
    pub const ZERO: Complex = Complex { re: 0.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> Complex {
        Complex { re, im }
    }

    /// `cos(2 pi t) + i sin(2 pi t)`: a point on the unit circle, `t` in
    /// turns.
    pub fn turns(t: f64) -> Complex {
        Complex::new(dsp::cos_turns(t), dsp::sin_turns(t))
    }

    #[inline]
    pub fn add(self, o: Complex) -> Complex {
        Complex::new(self.re + o.re, self.im + o.im)
    }

    #[inline]
    pub fn sub(self, o: Complex) -> Complex {
        Complex::new(self.re - o.re, self.im - o.im)
    }

    #[inline]
    pub fn mul(self, o: Complex) -> Complex {
        Complex::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }

    /// `self / o`, by the conjugate: (a b*) / |b|^2.
    #[inline]
    pub fn div(self, o: Complex) -> Complex {
        let d = o.re * o.re + o.im * o.im;
        Complex::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }

    #[inline]
    pub fn conj(self) -> Complex {
        Complex::new(self.re, -self.im)
    }

    #[inline]
    pub fn scale(self, k: f64) -> Complex {
        Complex::new(self.re * k, self.im * k)
    }

    /// The magnitude, `sqrt(re^2 + im^2)` (square root is a basic IEEE
    /// operation, exact everywhere).
    pub fn abs(self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }
}

/// A complex FFT of one power-of-two size.
pub struct Plan {
    n: usize,
    /// The twiddles each stage uses, stage after stage, in the order its
    /// butterflies use them: for blocks of `2 * half`, `e^(-2 pi i j /
    /// (2 * half))` for `j < half` (n - 1 in all). Laid out this way the
    /// inner loop reads them in order rather than every so-many.
    forward: Vec<Complex>,
    /// The same, conjugated, for the inverse.
    inverse: Vec<Complex>,
    /// Where each index goes in the bit-reversed order the in-place
    /// algorithm starts from.
    reversed: Vec<u32>,
}

impl Plan {
    /// A plan for `n` points; `n` a power of two, at least 2.
    pub fn new(n: usize) -> Plan {
        assert!(n >= 2 && n.is_power_of_two(), "FFT size {n}");
        // Every stage's twiddle is one of the size-n ones, e^(-2 pi i m / n)
        // with m = j * n / (2 * half): computed once each, then copied.
        let all: Vec<Complex> = (0..n / 2)
            .map(|m| Complex::turns(-(m as f64) / n as f64))
            .collect();
        let mut forward = Vec::with_capacity(n);
        let mut half = 1;
        while half < n {
            let step = n / (2 * half);
            forward.extend((0..half).map(|j| all[j * step]));
            half *= 2;
        }
        let inverse = forward.iter().map(|w| w.conj()).collect();
        let bits = n.trailing_zeros();
        let reversed = (0..n as u32)
            .map(|i| i.reverse_bits() >> (32 - bits))
            .collect();
        Plan {
            n,
            forward,
            inverse,
            reversed,
        }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The forward transform in place: `X[k] = sum x[j] e^(-2 pi i jk/n)`.
    pub fn forward(&self, x: &mut [Complex]) {
        self.run(x, false);
    }

    /// The inverse in place, scaled by `1 / n` so that
    /// `inverse(forward(x)) == x` to within rounding.
    pub fn inverse(&self, x: &mut [Complex]) {
        self.run(x, true);
        let k = 1.0 / self.n as f64;
        for v in x.iter_mut() {
            *v = v.scale(k);
        }
    }

    /// Iterative radix-2 decimation in time: reorder into bit-reversed
    /// order, then combine pairs, quads and so on up to the whole, each
    /// "butterfly" turning two values into their sum and difference with
    /// one twiddle multiply. The inverse is the same with conjugate
    /// twiddles.
    ///
    /// The first stage's only twiddle is 1, so its butterflies are a plain
    /// sum and difference.
    fn run(&self, x: &mut [Complex], inverse: bool) {
        let n = self.n;
        assert_eq!(x.len(), n);
        for (i, &j) in self.reversed.iter().enumerate() {
            let j = j as usize;
            if i < j {
                x.swap(i, j);
            }
        }
        for pair in x.chunks_exact_mut(2) {
            let (u, v) = (pair[0], pair[1]);
            pair[0] = u.add(v);
            pair[1] = u.sub(v);
        }
        let twiddles = if inverse {
            &self.inverse
        } else {
            &self.forward
        };
        let mut half = 2;
        while half < n {
            // This stage's twiddles follow the earlier stages' (1 + 2 + ...).
            let w = &twiddles[half - 1..2 * half - 1];
            for block in x.chunks_exact_mut(2 * half) {
                let (lo, hi) = block.split_at_mut(half);
                for ((l, h), &w) in lo.iter_mut().zip(hi.iter_mut()).zip(w) {
                    let t = h.mul(w);
                    let u = *l;
                    *l = u.add(t);
                    *h = u.sub(t);
                }
            }
            half *= 2;
        }
    }
}

/// An FFT of `n` real samples, giving the `n / 2 + 1` bins that matter
/// (the rest mirror them).
pub struct RealPlan {
    n: usize,
    half: Plan,
    /// `e^(-2 pi i k / n)` for `k <= n / 2`, for untangling.
    split: Vec<Complex>,
}

impl RealPlan {
    /// A plan for `n` real samples; `n` a power of two, at least 4.
    pub fn new(n: usize) -> RealPlan {
        assert!(n >= 4 && n.is_power_of_two(), "real FFT size {n}");
        let split = (0..=n / 2)
            .map(|k| Complex::turns(-(k as f64) / n as f64))
            .collect();
        RealPlan {
            n,
            half: Plan::new(n / 2),
            split,
        }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Number of bins: `n / 2 + 1`, from 0 (the average) up to the
    /// highest frequency, which alternates every sample.
    pub fn bins(&self) -> usize {
        self.n / 2 + 1
    }

    /// Transform `x` (`n` samples) into `out` (`n / 2 + 1` bins). `work`
    /// is scratch of `n / 2` points.
    ///
    /// The trick: pack even samples as real parts and odd as imaginary,
    /// take one complex FFT of half the size (`Z`), and untangle the two
    /// halves' spectra, `E` (even) and `O` (odd), from it:
    /// `E[k] = (Z[k] + conj Z[h-k]) / 2`, `O[k] = (Z[k] - conj Z[h-k]) / 2i`,
    /// and `X[k] = E[k] + e^(-2 pi i k/n) O[k]`.
    pub fn forward(&self, x: &[f64], out: &mut [Complex], work: &mut [Complex]) {
        let h = self.n / 2;
        assert_eq!(x.len(), self.n);
        assert_eq!(out.len(), h + 1);
        for (m, z) in work[..h].iter_mut().enumerate() {
            *z = Complex::new(x[2 * m], x[2 * m + 1]);
        }
        let z = &mut work[..h];
        self.half.forward(z);
        for k in 0..=h {
            let a = z[k % h];
            let b = z[(h - k) % h].conj();
            let even = a.add(b).scale(0.5);
            // (a - b) / 2i = (a - b) * (-i / 2): (re, im) -> (im / 2, -re / 2).
            let d = a.sub(b);
            let odd = Complex::new(d.im * 0.5, -d.re * 0.5);
            out[k] = even.add(self.split[k].mul(odd));
        }
    }

    /// The inverse: `bins` (`n / 2 + 1`) back into `x` (`n` samples),
    /// scaled so that `inverse(forward(x)) == x` to within rounding. Only
    /// the real part of bins 0 and `n / 2` is used, as for any real
    /// signal.
    ///
    /// Undoing the untangling: `E[k] = (X[k] + conj X[h-k]) / 2`,
    /// `O[k] = (X[k] - conj X[h-k]) / 2 * e^(2 pi i k/n)`, then
    /// `Z[k] = E[k] + i O[k]`, a half-size inverse FFT, and unpacking.
    pub fn inverse(&self, bins: &[Complex], x: &mut [f64], work: &mut [Complex]) {
        let h = self.n / 2;
        assert_eq!(bins.len(), h + 1);
        assert_eq!(x.len(), self.n);
        let z = &mut work[..h];
        for (k, zk) in z.iter_mut().enumerate() {
            let (a, b) = if k == 0 {
                // Bins 0 and n/2: real parts only.
                (Complex::new(bins[0].re, 0.0), Complex::new(bins[h].re, 0.0))
            } else {
                (bins[k], bins[h - k].conj())
            };
            let even = a.add(b).scale(0.5);
            let odd = a.sub(b).scale(0.5).mul(self.split[k].conj());
            // even + i * odd: i * (re, im) = (-im, re).
            *zk = Complex::new(even.re - odd.im, even.im + odd.re);
        }
        self.half.inverse(z);
        for (m, v) in z.iter().enumerate() {
            x[2 * m] = v.re;
            x[2 * m + 1] = v.im;
        }
    }
}

/// The real FFT plan for `n`, made once and shared. Plans are small (a
/// few hundred KB at the largest sizes) and the same every time they are
/// made, so keeping them changes nothing but speed.
pub fn plan(n: usize) -> Arc<RealPlan> {
    static PLANS: Mutex<Option<HashMap<usize, Arc<RealPlan>>>> = Mutex::new(None);
    let mut plans = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    plans
        .get_or_insert_with(HashMap::new)
        .entry(n)
        .or_insert_with(|| Arc::new(RealPlan::new(n)))
        .clone()
}

/// The periodic Hann window of `n` points, `(1 - cos(2 pi i / n)) / 2`:
/// a smooth bump, zero at the start, so frames fade in and out and their
/// joins leave no seams.
pub fn hann(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| 0.5 * (1.0 - dsp::cos_turns(i as f64 / n as f64)))
        .collect()
}

/// Output frames per block in [`spectral`]: each block of output is built
/// on one core. Large enough that the frames a block shares with its
/// neighbors (computed by both) are a small part of its work.
const BLOCK: usize = 1 << 16;

/// What a spectral effect does to one frame: given the channel, the
/// frame's index (from the window's start, so it can seed randomness the
/// same way on any core) and the frame's `n / 2 + 1` bins, change the bins
/// in place.
pub trait Frame: Sync {
    fn spectrum(&self, channel: usize, frame: usize, bins: &mut [Complex]);
}

impl<F: Fn(usize, usize, &mut [Complex]) + Sync> Frame for F {
    fn spectrum(&self, channel: usize, frame: usize, bins: &mut [Complex]) {
        self(channel, frame, bins)
    }
}

/// Run every channel of `bytes` (whole frames of `channels` samples in
/// `enc`) through a short-time Fourier transform: frames of `n` samples,
/// `hop` apart, each Hann-windowed, transformed, changed by `f`,
/// transformed back, windowed again and overlap-added.
///
/// - **Edges.** Frames start before the window and run past its end, so
///   every sample is covered by the same number of frames; samples
///   outside the window are read mirrored back into it, so an effect sees
///   no sudden drop to silence at the edges.
/// - **Gain.** Windowing twice multiplies each sample by a sum of squared
///   window values that repeats every `hop` samples; dividing by it makes
///   a frame function that changes nothing give back the input.
/// - **Cores.** The output is cut into blocks of [`BLOCK`] frames built in
///   parallel. A block computes every frame that overlaps it, adding them
///   in frame order; frames on a border are computed by both blocks, the
///   same way, so the result does not depend on how the work is split.
#[allow(clippy::too_many_arguments)]
pub fn spectral(
    bytes: &mut [u8],
    enc: Encoding,
    channels: usize,
    n: usize,
    hop: usize,
    cancel: Cancel<'_>,
    f: &dyn Frame,
) -> Result<()> {
    use rayon::prelude::*;
    assert!(n >= 4 && n.is_power_of_two() && hop > 0 && n.is_multiple_of(hop));
    let width = enc.width();
    let frame = width * channels;
    let len = bytes.len() / frame;
    if len == 0 {
        return Ok(());
    }
    let p = plan(n);
    let window = hann(n);
    // The squared-window sum at each position within a hop. Frame k starts
    // at k * hop - (n - hop), so sample t sits at (t + n - hop) - k * hop in
    // frame k, and as hop divides n that is t mod hop plus whole hops.
    let norm: Vec<f64> = (0..hop)
        .map(|j| {
            let mut s = 0.0;
            let mut i = j;
            while i < n {
                s += window[i] * window[i];
                i += hop;
            }
            1.0 / s
        })
        .collect();
    let block = BLOCK.div_ceil(hop) * hop;
    let src: &[u8] = bytes;
    let mut out = vec![0u8; bytes.len()];

    struct Scratch {
        /// The block's input for one channel, from the first frame's start
        /// to the last one's end, decoded and mirrored once.
        input: Vec<f64>,
        x: Vec<f64>,
        bins: Vec<Complex>,
        work: Vec<Complex>,
        acc: Vec<f64>,
    }
    out.par_chunks_mut(block * frame)
        .enumerate()
        .try_for_each_init(
            || Scratch {
                input: Vec::new(),
                x: vec![0.0; n],
                bins: vec![Complex::ZERO; n / 2 + 1],
                work: vec![Complex::ZERO; n / 2],
                acc: Vec::new(),
            },
            |s, (b, chunk)| {
                if cancel() {
                    return Err(Error::Cancelled);
                }
                let b0 = b * block;
                let b1 = b0 + chunk.len() / frame;
                // Frames overlapping [b0, b1): k * hop + hop > b0 and
                // k * hop - (n - hop) < b1.
                let (k0, k1) = (b0 / hop, (b1 + n - 1) / hop);
                // The input the block's frames span.
                let first = (k0 * hop) as isize - (n - hop) as isize;
                let span = (k1 - k0 - 1) * hop + n;
                for ch in 0..channels {
                    s.input.clear();
                    s.input.extend((0..span).map(|i| {
                        let at = mirror(first + i as isize, len) * frame + ch * width;
                        enc.read(&src[at..at + width])
                    }));
                    s.acc.clear();
                    s.acc.resize(b1 - b0, 0.0);
                    for k in k0..k1 {
                        let start = (k * hop) as isize - (n - hop) as isize;
                        let from = (k - k0) * hop;
                        for ((v, &x), &w) in
                            s.x.iter_mut().zip(&s.input[from..from + n]).zip(&window)
                        {
                            *v = x * w;
                        }
                        p.forward(&s.x, &mut s.bins, &mut s.work);
                        f.spectrum(ch, k, &mut s.bins);
                        p.inverse(&s.bins, &mut s.x, &mut s.work);
                        // Add the part of the frame inside this block.
                        let lo = start.max(b0 as isize);
                        let hi = (start + n as isize).min(b1 as isize);
                        for t in lo..hi {
                            let i = (t - start) as usize;
                            s.acc[t as usize - b0] += s.x[i] * window[i];
                        }
                    }
                    for (i, &v) in s.acc.iter().enumerate() {
                        let t = b0 + i;
                        let at = i * frame + ch * width;
                        enc.write(v * norm[t % hop], &mut chunk[at..at + width]);
                    }
                }
                Ok(())
            },
        )?;
    bytes.copy_from_slice(&out);
    Ok(())
}

/// Sample `t` of a signal `len` long, mirrored at both ends
/// (`.. 2 1 0 | 0 1 2 .. len-1 | len-1 len-2 ..`), repeating every
/// `2 * len` for windows shorter than a frame.
pub(crate) fn mirror(t: isize, len: usize) -> usize {
    let period = 2 * len as isize;
    let r = t.rem_euclid(period) as usize;
    if r < len { r } else { period as usize - 1 - r }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain DFT, N x N steps, with the same sines: the reference.
    fn dft(x: &[f64]) -> Vec<Complex> {
        let n = x.len();
        (0..=n / 2)
            .map(|k| {
                let mut s = Complex::ZERO;
                for (j, &v) in x.iter().enumerate() {
                    let w = Complex::turns(-(((j * k) % n) as f64) / n as f64);
                    s = s.add(w.scale(v));
                }
                s
            })
            .collect()
    }

    fn signal(n: usize, seed: u64) -> Vec<f64> {
        let mut r = crate::rng::Rng::new(seed);
        (0..n)
            .map(|_| (r.next_u64() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0)
            .collect()
    }

    #[test]
    fn the_fft_matches_a_plain_dft() {
        for n in [4, 8, 16, 64, 256, 1024] {
            let x = signal(n, n as u64);
            let p = RealPlan::new(n);
            let mut out = vec![Complex::ZERO; n / 2 + 1];
            let mut work = vec![Complex::ZERO; n / 2];
            p.forward(&x, &mut out, &mut work);
            for (a, b) in out.iter().zip(dft(&x)) {
                assert!(a.sub(b).abs() < 1e-11 * n as f64, "n={n}: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn the_round_trip_gives_back_the_input() {
        for n in [4, 32, 4096, 65536] {
            let x = signal(n, 7 + n as u64);
            let p = RealPlan::new(n);
            let mut bins = vec![Complex::ZERO; n / 2 + 1];
            let mut work = vec![Complex::ZERO; n / 2];
            let mut back = vec![0.0; n];
            p.forward(&x, &mut bins, &mut work);
            p.inverse(&bins, &mut back, &mut work);
            let worst = x
                .iter()
                .zip(&back)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            assert!(worst < 1e-13, "n={n}: off by {worst}");
        }
    }

    #[test]
    fn a_pure_tone_lands_in_one_bin() {
        let n = 1024;
        let x: Vec<f64> = (0..n)
            .map(|i| dsp::cos_turns(5.0 * i as f64 / n as f64))
            .collect();
        let p = RealPlan::new(n);
        let mut bins = vec![Complex::ZERO; n / 2 + 1];
        let mut work = vec![Complex::ZERO; n / 2];
        p.forward(&x, &mut bins, &mut work);
        for (k, b) in bins.iter().enumerate() {
            let want = if k == 5 { n as f64 / 2.0 } else { 0.0 };
            assert!((b.abs() - want).abs() < 1e-9, "bin {k}: {}", b.abs());
        }
    }

    #[test]
    fn mirroring_stays_inside() {
        let got: Vec<usize> = (-4..8).map(|t| mirror(t, 3)).collect();
        assert_eq!(got, [2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1]);
        for t in -100..100 {
            assert!(mirror(t, 1) == 0);
        }
    }

    fn noise_bytes(len: usize, seed: u64) -> Vec<u8> {
        let mut r = crate::rng::Rng::new(seed);
        (0..len).map(|_| r.next_u64() as u8).collect()
    }

    /// A frame function that changes nothing gives back every byte, in
    /// every encoding and channel count, for windows shorter than a frame,
    /// spanning several blocks, and with either hop.
    #[test]
    fn changing_nothing_gives_back_the_bytes() {
        let never = || false;
        let keep = |_: usize, _: usize, _: &mut [Complex]| {};
        for enc in [
            Encoding::U8,
            Encoding::S16Le,
            Encoding::S24Be,
            Encoding::ULaw,
        ] {
            for channels in [1, 2, 3] {
                for (len, n, hop) in [(100, 256, 64), (5000, 1024, 256), (200_000, 4096, 2048)] {
                    let frame = enc.width() * channels;
                    let before = noise_bytes(len * frame, len as u64);
                    let mut bytes = before.clone();
                    spectral(&mut bytes, enc, channels, n, hop, &never, &keep).unwrap();
                    let diff = before.iter().zip(&bytes).filter(|(a, b)| a != b).count();
                    assert_eq!(diff, 0, "{enc:?} x{channels}, len {len}, n {n}, hop {hop}");
                }
            }
        }
    }

    /// Frames get the indices and channels they should, and zeroing every
    /// bin silences the signal (to mid-grey in U8).
    #[test]
    fn frames_are_numbered_from_the_start_and_zeroing_silences() {
        use std::sync::Mutex;
        let seen = Mutex::new(Vec::new());
        let note = |ch: usize, k: usize, bins: &mut [Complex]| {
            seen.lock().unwrap().push((ch, k));
            bins.fill(Complex::ZERO);
        };
        let mut bytes = noise_bytes(2 * 1000, 3);
        spectral(&mut bytes, Encoding::U8, 2, 256, 64, &|| false, &note).unwrap();
        assert!(bytes.iter().all(|&b| b == 128));
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        // (1000 + 256 - 1) / 64 = 19 frames per channel, each once (one block).
        let want: Vec<(usize, usize)> = (0..2).flat_map(|c| (0..19).map(move |k| (c, k))).collect();
        assert_eq!(seen, want);
    }

    /// Any number of cores gives the same bytes as one.
    #[test]
    fn threads_give_the_same_spectrum_as_one_core() {
        // A frame function that does something: tilt the bins by frequency.
        let tilt = |_: usize, _: usize, bins: &mut [Complex]| {
            let n = bins.len() as f64;
            for (k, b) in bins.iter_mut().enumerate() {
                *b = b.scale(1.5 - k as f64 / n);
            }
        };
        let before = noise_bytes(3 * 300_000, 11);
        let run = |threads: usize| {
            let mut bytes = before.clone();
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| spectral(&mut bytes, Encoding::U8, 3, 4096, 1024, &|| false, &tilt))
                .unwrap();
            bytes
        };
        let one = run(1);
        assert_ne!(one, before);
        assert_eq!(run(4), one);
        assert_eq!(run(16), one);
    }
}
