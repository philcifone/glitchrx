# Making glitchRx fast without changing a pixel

*A benchmark report from glitchRx 0.4.2, December 2026.*

glitchRx bends photos by treating their pixels as audio: a setlist of
effects ("jams") such as echo, chorus, phaser, pixel sort and masks runs over
the raw bytes of a picture. This report follows one round of speed work from
first measurement to last: what was slow, why, what changed, what did not
work, and what is left. It is written for anyone building an image editor, or
anything that pushes tens of millions of numbers through a chain of filters.

**The result, in one line:** a 12-jam setlist on a 24 megapixel photo took
19.4 seconds to render and now takes 2.7, and the live preview of it went
from 1.36 s to 0.20 s. Every output is byte for byte what it was before.
Measured on a desktop with an 8-core AMD Ryzen 7 7700X (16 threads); a
machine with fewer cores gains less, see
[section 8](#8-what-to-expect-on-other-machines).

![The 12-jam setlist at each stage](charts/progress.svg)

| Stage | Export (24 MP) | Preview (1600 px) |
|---|---:|---:|
| Before | 19.35 s | 1.36 s |
| Oscillator table, first threads | 6.42 s | 0.46 s |
| Channels side by side, masks kept | 2.74 s | 0.20 s |

## Contents

1. [The rule that shaped everything](#1-the-rule-that-shaped-everything)
2. [How it was measured](#2-how-it-was-measured)
3. [The baseline: where the time went](#3-the-baseline-where-the-time-went)
4. [What changed](#4-what-changed)
5. [How we know nothing else changed](#5-how-we-know-nothing-else-changed)
6. [What did not work, and one regression](#6-what-did-not-work-and-one-regression)
7. [Results](#7-results)
8. [What to expect on other machines](#8-what-to-expect-on-other-machines)
9. [What is left](#9-what-is-left)
10. [Lessons for anyone building an image editor](#10-lessons-for-anyone-building-an-image-editor)
11. [Reproducing these numbers](#11-reproducing-these-numbers)

## 1. The rule that shaped everything

glitchRx is **deterministic**: the same photo, setlist and seed give the same
bytes on every machine, every time. A setlist saved today must replay
exactly next year, on a laptop or a server. That rules out most of the usual
speed tricks:

- **No fast-math.** Floating-point addition is not associative: `(a + b) + c`
  can differ from `a + (b + c)` in the last bit, and one bit in a feedback
  loop grows into a visible difference over millions of samples. So no
  reordering sums, no fused multiply-add the compiler picks for itself, no
  approximate reciprocals or reciprocal square roots.
- **No platform math libraries** in the sample loops. `sin` and `exp` differ
  between systems; glitchRx has its own, built from `+ - * /` only, which
  IEEE 754 specifies exactly.
- **No splitting a stream.** An echo or a filter in mono is one long stream
  where every sample depends on the one before. Cutting it into pieces for
  several cores would change the picture at every seam.

Every change below had to argue why the bytes cannot change, and then
prove it with a test (section 5). That constraint is also what made the work
interesting: the easy wins were off the table.

## 2. How it was measured

**A benchmark before any change.** It is an ordinary Rust test, ignored
by default because it takes minutes:
`crates/glitchrx-core/tests/speed.rs`. It measures:

1. every effect at its defaults, at three sizes: the full 6000 x 4000 photo
   (24 MP, as many cameras make), a 4K working size (3840 x 2560) and a
   phone preview (1600 x 1067); and once more at full size in RGB mode;
2. what a mask and opacity add to a jam;
3. opening a JPEG and exporting each format;
4. a 12-jam setlist in the manner of real ones, jam by jam;
5. real setlists, taken from the project's gallery of finished pieces.

**A made-up picture, not a photo.** The input is generated: a gradient, hard
edges and a little noise, the same on every run and on every machine, with
nothing to download, so results compare between machines and versions.
Effects that depend on content (pixel sort's brightness thresholds, masks
that select by brightness) still get smooth areas, edges and texture to
work on.

**Median of three.** Each timing is the middle of three runs, so one slow
run (another program waking up) does not skew it the way an average would.

**Real setlists matter.** The made-up 12-jam setlist suggested modulation
effects were the problem. The gallery's setlists added two things it missed:
artists use RGB mode (three color channels processed separately), and they
paint masks, which turned out to cost more than most effects.

**The machine:** an AMD Ryzen 7 7700X (8 cores, 16 threads), 61 GB of RAM,
Arch Linux, Rust 1.91, release build. Profiles came from `perf`.

## 3. The baseline: where the time went

At full size, one core, before any change (all numbers:
[runs/1-baseline.md](runs/1-baseline.md)):

| Jam (defaults) | Full | 4K | Preview |
|---|---:|---:|---:|
| chorus | 8.14 s | 3.35 s | 603 ms |
| invert, lightness mode | 3.7 s | 1.7 s | 262 ms |
| flanger | 2.65 s | 1.09 s | 189 ms |
| tone, ringmod, tremolo | 1.7 s each | 0.7 s | 120 ms |
| phaser | 1.30 s | 529 ms | 92 ms |
| wahwah | 1.08 s | 441 ms | 77 ms |
| reverb | 975 ms | 394 ms | 69 ms |
| lowpass, highpass, bass and treble | 0.75 s | 0.3 s | 53 ms |
| pixelsort | 526 ms | 209 ms | 34 ms |
| hsl | 350 ms | 144 ms | 25 ms |
| echo | 329 ms | 135 ms | 23 ms |
| levels, curves | 18 ms | 7 ms | 1.3 ms |

A brush mask added about **1.8 seconds** to whatever jam it was on (levels:
18 ms plain, 1.87 s masked). Opening a 24 MP JPEG took 90 ms; exporting
took 77 ms as JPEG and 97 ms as PNG, but 1.65 s as WebP and 6.5 s as AVIF.

Reading the slowest code with the profile beside it found four causes:

1. **The modulation oscillators.** Chorus, flanger, tremolo, ring modulation
   and tone sweep a wave over the picture. Each computed a full sine for every
   sample: a 19th-order series with nine divisions, so the result is exact on
   every machine. Chorus runs three voices, so that is 72 million sines for
   one 24 MP jam. The profile put 85% of chorus's time in its per-sample
   loop.
2. **A cube root, by hand.** Invert's lightness mode converts every pixel to
   CIELAB, which needs three cube roots. Like the sine, the cube root is
   home-made for exactness: 12 steps of Newton's method each, 36 refinement
   steps per pixel.
3. **Brush masks.** A painted stroke is drawn as a chain of short segments
   with round ends. For each segment, every pixel in its box computes a
   distance (a division and a square root) and keeps the largest coverage.
   With a wide brush the boxes overlap many times over. Then a feathered
   edge blurs the whole mask three times in each direction.
4. **Long serial chains.** Phaser, wahwah, reverb, the filters, echo and
   delay keep state from one sample to the next. Their time is a chain of
   dependent multiplications: each waits for the last.

The first three were candidates for faster code. The fourth could only be
helped by running other work beside it.

## 4. What changed

### 4.1 Compute a repeating wave once

An oscillator's wave repeats every `period` samples. Its value at sample
`n` depends only on `n mod period`, so the first period can be computed,
kept in a table and read back for every later period. The values in the
table are produced by the very same expression as before, so they are the
same bits; nothing is approximated. The table is filled as it is first
reached, and periods longer than about a million samples (slow sweeps over
many rows) are computed each time, as before, so memory stays bounded.

This took chorus from 8.1 s to 1.5 s, flanger from 2.65 s to 0.74 s, and
tremolo, ring modulation and tone from 1.7 s to about 0.4 s, all on one core.

A smaller change came with it: the delay line read its ring buffer with
`% len`, an integer division, twice per sample. The index is always below
`2 * len`, so one subtraction wraps it exactly.

### 4.2 Use every core where order does not matter

Most of the remaining work turned out to be independent piece by piece,
which is the easy case for threads (**data parallelism**). glitchRx uses
[rayon](https://crates.io/crates/rayon), Rust's standard work-stealing thread
pool, which was already in the build through the AVIF encoder.

The argument for each piece is the same: if every output value is computed
from inputs no other piece writes, then the order the pieces run in cannot
change any value.

| Work | Split by | Why the bytes cannot change |
|---|---|---|
| Adjustments (levels, curves, hsl, balance), invert's color modes | blocks of pixels | each pixel from itself alone |
| Amplify, distort, bitcrush, invert's default mode | blocks of samples | pointwise: no memory between samples, so even mono splits |
| Pixel sort | each column (or row) | lines share no pixels; each is gathered, sorted alone and written back |
| Stroke coverage in masks | rows | a pixel keeps the largest value any segment gives it, and the largest of the same values is the same in any order |
| Mask feather blur | rows, then strips of columns | each column's running sum is added up in the same order as before |
| Blending a jam over its input (mask, opacity) | pixels | each from its own before and after |
| Stereo and RGB channels in audio effects | channel | each channel reads only its own samples, through its own filter |
| Pull (the liquify brush) | rows of each brush step; rows of the final image | each step computes all new offsets from the map as it stood, then writes |

Two details were needed for this to be safe:

- **Noise numbered its channels by counting.** The noise generator gave each
  channel its own random stream by counting how many filters it had made.
  Made in parallel, the count could come in any order, so the filter is now
  handed its channel's number directly.
- **Splitting interleaved data without unsafe code.** Pixel sort's columns
  and the RGB channels are interleaved in memory, so they cannot be handed
  out as separate slices. Each piece is instead gathered into a buffer of its
  own, processed, and woven back in a second parallel pass over the rows.
  This costs one extra copy and needs no `unsafe`.

Results on 16 threads: hsl 350 to 41 ms, balance 316 to 25 ms, pixel sort
526 to 62 ms, invert's lightness mode 3.7 s to 0.31 s, amplify 294 to 34 ms.
In RGB mode, chorus takes 0.55 s against 1.53 s in mono. Pull's own test on
12 MP: drawing an export through the map went from about 250 ms to 30 ms, a
frame of live drawing over 50 strokes from 17 ms to 3.5 ms.

### 4.3 Do not do the same work twice

Two caches, both of which keep a result and never approximate one:

- **Masks.** Editing jam 3 of 11 re-runs jams 4 to 11, and every mask among
  them was drawn again, though masks change only when edited. A mask that
  does not read the picture (all shapes except a brightness range) is now
  kept, keyed by the mask and the size, and reused: least recently used
  first out, up to 384 MB.
- **Framings.** glitchRx can run the setlist on a smaller copy of the photo
  (a work size of 4K, 2K or 1K) for speed. Switching work size used to throw
  away every cached render. The last three framings now keep theirs, so
  switching from 4K back to Full shows the earlier render at once.

## 5. How we know nothing else changed

Each change was checked three ways:

- **Golden hashes.** The test suite hashes the output of every effect, in
  every sample encoding, in mono, stereo and RGB, plus every invert mode,
  masks and pull strokes. Any changed byte anywhere fails it. They passed
  unchanged after every commit.
- **One core against all cores.** A new test runs every effect, every invert
  mode, pixel sort's directions and partial windows, two complex masks with
  and without opacity, and pull, once in a single-thread pool and once on all
  cores, and requires identical bytes.
- **Bit-exact unit tests** for the rewritten pieces: the oscillator table
  against the old formula for every wave shape and many periods, including
  one too long to keep; the division-free delay line against `%`; and the
  kept masks against freshly drawn ones, including a brightness mask that
  must follow the picture rather than come back stale.

## 6. What did not work, and one regression

**A cheaper rounding.** The profile showed 5 to 10% of every audio effect in
`round`, which plain x86-64 compiles as a library call. An exact
replacement (truncate through an integer conversion, then compare the
remainder with one half) passed a test over millions of values, including
every half-way case. It was slower: its branches mispredict on noisy
samples, and a version without branches was only as fast as the library
call. Dropped. The profile was right about where the time was, and wrong
about whether it could be saved.

**A regression in some serial effects.** The final run showed several mono
effects slower than the baseline although their code was never touched:
speed 551 to 672 ms (+22%), echo +14%, noise +13%, the filters +5 to 12%.
A bisection across the commits pinned it to the first threading commit, and
a profile showed the compiler had changed how it inlines the sample-writing
function into those loops. Adding code elsewhere in a crate can shift these
decisions. Two quick fixes were tried and neither restored it: keeping that
function out of line, and compiling the crate as one unit. It is open (see
section 9). In every setlist measured, the gains elsewhere outweigh it many
times over.

## 7. Results

All numbers: [runs/3-final.md](runs/3-final.md); the stage in between:
[runs/2-threads.md](runs/2-threads.md).

### Every effect, mono, full size

![Every effect before and after, mono](charts/effects.svg)

| Jam | Before | After | Speedup | Preview before | after | RGB before | after |
|---|---:|---:|---:|---:|---:|---:|---:|
| chorus | 8.14 s | 1.53 s | 5.3x | 603 ms | 107 ms | 8.28 s | 548 ms |
| flanger | 2.65 s | 739 ms | 3.6x | 189 ms | 52 ms | 2.66 s | 284 ms |
| tone | 1.73 s | 419 ms | 4.1x | 124 ms | 30 ms | 1.74 s | 169 ms |
| ringmod | 1.72 s | 379 ms | 4.5x | 121 ms | 27 ms | 1.71 s | 162 ms |
| tremolo | 1.70 s | 376 ms | 4.5x | 120 ms | 27 ms | 1.71 s | 162 ms |
| phaser | 1.30 s | 1.34 s | 1.0x | 92 ms | 95 ms | 1.29 s | 489 ms |
| wahwah | 1.08 s | 1.12 s | 1.0x | 77 ms | 80 ms | 1.08 s | 411 ms |
| reverb | 975 ms | 1.01 s | 1.0x | 69 ms | 71 ms | 983 ms | 379 ms |
| lowpass | 744 ms | 784 ms | 0.9x | 53 ms | 56 ms | 744 ms | 299 ms |
| delay | 622 ms | 653 ms | 1.0x | 44 ms | 46 ms | 621 ms | 259 ms |
| speed | 551 ms | 672 ms | 0.8x | 39 ms | 48 ms | 551 ms | 670 ms |
| pixelsort | 526 ms | 62 ms | 8.5x | 34 ms | 4.0 ms | | |
| bitcrush | 462 ms | 52 ms | 8.9x | 33 ms | 3.9 ms | 476 ms | 53 ms |
| distort | 446 ms | 61 ms | 7.3x | 32 ms | 4.6 ms | 443 ms | 62 ms |
| noise | 415 ms | 467 ms | 0.9x | 29 ms | 33 ms | 413 ms | 191 ms |
| hsl | 350 ms | 41 ms | 8.5x | 25 ms | 3.5 ms | | |
| echo | 329 ms | 375 ms | 0.9x | 23 ms | 27 ms | 329 ms | 158 ms |
| balance | 316 ms | 25 ms | 12.6x | 22 ms | 2.2 ms | | |
| invert | 295 ms | 34 ms | 8.7x | 22 ms | 2.5 ms | 294 ms | 35 ms |
| amplify | 294 ms | 34 ms | 8.6x | 21 ms | 2.8 ms | 295 ms | 35 ms |
| levels | 18 ms | 2.8 ms | 6.4x | 1.3 ms | 0.2 ms | | |

Pixel effects have no RGB mode (they always work on whole pixels). Speed
resamples on its own rather than through the shared filter, so its RGB
channels do not run side by side yet.

### In RGB

![The slowest effects in RGB mode](charts/effects-rgb.svg)

### The 12-jam setlist, jam by jam

![The 12-jam setlist, jam by jam](charts/twelve.svg)

The masked lowpass is timed from its second render, when its mask is kept.
Its mask is a gradient, which costs about 0.1 s to draw the first time.

### Every setlist

![Every setlist before and after](charts/setlists.svg)

| Setlist | Canvas | Before | After | Preview before | after |
|---|---|---:|---:|---:|---:|
| benchmark (12 jams, RGB) | 6000 x 4000 | 19.35 s | 2.74 s | 1.36 s | 199 ms |
| nyc-9611 (11 jams, RGB) | 6000 x 4000 | 14.33 s | 1.29 s | 995 ms | 94 ms |
| penn-6384 (11 jams) | 4096 x 2730 | 6.53 s | 601 ms | 989 ms | 95 ms |
| nyc-9611, second (2 jams) | 4096 x 2730 | 6.43 s | 523 ms | 990 ms | 82 ms |
| penn-6433 (9 jams) | 4096 x 2730 | 5.52 s | 578 ms | 846 ms | 91 ms |
| penn-6423 (8 jams) | 4096 x 2730 | 5.49 s | 537 ms | 823 ms | 84 ms |
| img-3275 (4 jams) | 6000 x 4000 | 2.20 s | 611 ms | 155 ms | 47 ms |
| pennsylvania-2022 (7 jams) | 4096 x 2730 | 1.98 s | 425 ms | 292 ms | 67 ms |
| night-8910 (4 jams) | 6000 x 4000 | 1.58 s | 262 ms | 100 ms | 19 ms |

Real setlists gained more than the made-up one: they lean on RGB mode,
masks and invert's lightness mode, all of which this work sped up most.

### Masks and opacity

After, the masks are timed from their second render, with the mask kept.

| Jam (full size) | Plain | 50% opacity | Gradient mask | Brush mask |
|---|---:|---:|---:|---:|
| invert, before | 299 ms | 433 ms | 420 ms | 390 ms |
| invert, after | 35 ms | 66 ms | 56 ms | 53 ms |
| echo, before | 331 ms | 910 ms | 449 ms | 412 ms |
| echo, after | 379 ms | 429 ms | 396 ms | 393 ms |

## 8. What to expect on other machines

Every number above comes from one fast desktop: 8 cores at up to 5.4 GHz.
glitchRx often runs elsewhere, in a small container on a home server or a
cloud machine with 2 to 4 cores, usually at lower clock speeds. Not yet
measured there, but the shape of the result can be reasoned out:

- **Work split by pixels or rows** (adjustments, pixel sort, masks, invert's
  lightness mode, pull) scales with cores. Three cores do it roughly 2.5 to 3
  times slower than this machine's eight.
- **Work split by channel** uses at most three cores (RGB) or two (stereo),
  so a 3-core container keeps nearly all of that gain.
- **Mono serial effects** use one core anywhere. They run at the speed of
  one core, so a slower clock (a server core at 3 GHz against this one's
  5.4) shows directly.
- **The oscillator table and the kept masks** help on any machine, one core
  or many.

A rough estimate for the 12-jam setlist on a 3-core container with slower
cores: 4 to 6 seconds for a 24 MP export, where the code before this work
would have taken 25 to 35 seconds on the same container. Most of the gain
there comes from the table and the color channels, not from many cores.

Several people on one server share its cores: the thread pool is one per
process, so two renders at once each get about half, rather than both
fighting over every core.

What a long setlist feels like while editing depends less on cores than on
where the edit is. Changing the last jam re-runs only the last jam; changing
the first re-runs every jam after it. Thirty chorus jams after a flanger,
with the flanger's slider moving, re-run thirty choruses for each preview:
about two seconds even on this machine.

*To be measured* (planned for the next round): the benchmark limited to 1,
2, 3, 4 and 8 threads here, for a curve of time against cores; and the same
run on a real small container, to see the effect of slower cores.

## 9. What is left

- **Mono serial effects.** Phaser, wahwah, reverb, the filters, echo and
  delay are now most of the time in a long mono setlist (0.4 to 1.3 s each at
  24 MP). Their loops are chains of dependent multiplications. Making them
  faster means computing something different, which changes the picture:
  that is an artistic decision per effect, not an optimization.
- **The regression** in section 6: reading the generated machine code
  (`cargo asm`) for speed and echo, then steering the compiler's inlining
  where it chose badly.
- **Exporting AVIF and lossless WebP** takes about 6.5 s at 24 MP, now longer
  than rendering a 12-jam setlist. Those encoders are libraries; their speed
  settings trade time for file size.
- **Effects that resample on their own** (speed) could run their channels
  side by side as the shared filter now does.

## 10. Lessons for anyone building an image editor

1. **Measure before changing anything, and keep the numbers.** The saved
   baseline made every later claim checkable, including the one nobody was
   looking for (the regression).
2. **Measure with real work.** A made-up setlist pointed at the right effects
   but missed how artists actually use the tool: RGB mode and masks.
3. **A profile tells you where the time is, not whether you can save it.**
   The rounding call was 5 to 10% of the time, and every exact replacement
   cost as much.
4. **Look for repetition before reaching for threads.** The oscillator table
   was a few lines and gave 4 to 5 times on one core. Threads then multiplied
   on top of it.
5. **Ask what depends on what.** Pixels, mask rows, sorted lines and color
   channels are independent, so threads cannot change them. A feedback loop
   is not, and no amount of cores will help it without changing its output.
6. **Make the determinism argument a test.** "Same result on one core as on
   sixteen", byte for byte, catches the subtle cases (here, a noise
   generator that counted its channels) that reasoning alone misses.
7. **Unrelated code can slow down a hot loop.** Compilers decide what to
   inline per crate and per build; adding code in one place moved a
   decision somewhere else. Re-run the whole benchmark, not only the part
   you changed.

## 11. Reproducing these numbers

```sh
# Every table in the runs (about three minutes; add the gallery's setlists
# with GLITCHRX_SPEED_SETLISTS=site/src/generated/gallery):
cargo test --release -p glitchrx-core --test speed -- --ignored --nocapture

# A few effects alone, quick enough to run under a profiler:
GLITCHRX_SPEED_EFFECTS=chorus,phaser cargo test --release -p glitchrx-core \
  --test speed -- --ignored --nocapture

# Pull's own speed test:
cargo test --release -p glitchrx-core --lib pull::tests::speed -- --ignored --nocapture

# A running server logs each jam's time with GLITCHRX_TIMINGS=1.

# Redraw the charts from the saved runs:
python3 docs/speed/charts.py
```

The saved runs are in [runs/](runs/), the charts in [charts/](charts/),
and the decisions behind each step in `SPEC.md`, section 10 (0.4.2, phase 3).
