# glitchRx: Specification

How glitchRx behaves now. When behavior changes, update the section it belongs to; there is no decision log to add to. The history lives in `docs/archive/`: `decisions.md` (D-1 to D-109, which code comments cite) and `build-plans.md` (the plan each phase and release was built from). Plans for coming releases are in `docs/roadmap.md`.

Keywords: **must** means required. **Should** means expected, but may be deferred if it proves hard. **Later** means out of scope for now.

## 1. Goals and non-goals

Goals:
- Reproduce the look of Audacity databending on photographs, with live preview.
- Local only. No network calls at runtime. Fonts and assets are bundled.
- Non-destructive and deterministic: originals are never written, and a recipe plus seed always gives the same image.
- A CLI and a web GUI as thin front ends over one core crate.
- The GUI is usable from a phone browser over the LAN or VPN.
- Linux first-class. macOS and Windows supported.

Non-goals:
- General photo editing.
- Bit-exact reproduction of Audacity's own output. The goal is the same character, from the same kinds of math.
- Cloud anything. Telemetry. Plugin ABI.

## 2. Name and license

Project `glitcharaxia`, binary `glitchrx`. GPL-3.0-or-later. libjpeg-turbo (BSD/IJG/zlib), the `png` and `tiff` crates (MIT/Apache) and rawler (LGPL-2.1, later) are compatible.

## 3. Architecture

### 3.1 Pipeline

```
input file --decode--> raster --steps--> raster --encode--> PNG / TIFF / JPEG
                      (RGB bytes)  (each step: bytes -> samples -> effect -> clip -> bytes)
```

1. **Decode** the input to a *raster*: 8-bit RGB, interleaved, rows top to bottom, no padding. EXIF orientation is applied, so the raster is upright. The color profile (ICC) is kept aside and written into the output (should).
2. **Steps** run in order. Each step views a stretch of the raster as audio samples in its encoding (section 5), applies its effect within its windows, and clips the result back to bytes.
3. **Encode** the raster in the output format.

Effects never change the raster's length, so the image keeps its dimensions.

### 3.2 Layout

```
crates/
  glitchrx-core/
    src/
      raster.rs           Raster { width, height, bytes }, scaling for previews
      decode/             jpeg.rs (libjpeg-turbo), png.rs, tiff.rs, orient.rs, icc.rs
      encode.rs           PNG, TIFF, JPEG output
      samples.rs          encodings: bytes <-> f64 samples, clipping
      effects/            one file per effect + mod.rs registry
      dsp.rs              shared building blocks: delay lines, combs, allpass, LFO, sine
      params.rs placement.rs recipe.rs rng.rs io.rs
  glitchrx-cli/
  glitchrx-serve/
web/
tools/ gen-fixtures/ contact-sheet/
```

Removed from the live tree (tag `archive/jpeg-bytes`): `formats/jpeg.rs`, `restart.rs`, the scan-level tests and the restart transform in `turbo.rs`. libjpeg-turbo stays, as the JPEG decoder and encoder.

### 3.3 Determinism

- RNG: ChaCha8 keyed from SplitMix64 expansion of the `u64` step seed, with our own sampling helpers (unchanged).
- Effect math: f64, basic operations only (D-25). Constants that need transcendental functions (for example a decay curve) are computed once with our own deterministic routines, never in a per-sample loop with the platform's `libm`.
- Decoding is part of the output: the same input must decode to the same raster. libjpeg-turbo is pinned to its accurate integer IDCT (`TJPARAM_FASTDCT=0`) with default upsampling; golden tests cover decode-then-bend.
- Every effect has a `VERSION`, every step stores its seed, and per-hit randomness derives from `(step seed, hit index)`.

## 4. Inputs and outputs

| Format | In | Out | Notes |
| --- | --- | --- | --- |
| JPEG | must | must | libjpeg-turbo. Output quality 95, 4:4:4. |
| PNG | must | must | 8- and 16-bit in and out (0.6.0, D-97: a 16-bit PNG keeps its 16 bits). Alpha is dropped. |
| TIFF | must | must (default) | Uncompressed, LZW and Deflate in; uncompressed RGB out, for Photoshop. 8- and 16-bit in and out (0.6.0, D-97). Any size up to the 200-megapixel cap (a film scan of 500 MB and more). |
| WebP, AVIF | later | later | Decode to raster; AVIF behind a feature flag (dav1d). |
| BMP | yes (0.10.0) | yes (0.10.0) | Read by hand: 1, 4 and 8 bits through a palette (also RLE4 and RLE8), 16, 24 and 32 bits (with BI_BITFIELDS masks), bottom-up or top-down; alpha dropped; OS/2 headers and JPEG or PNG inside refused. Out: 24-bit, uncompressed, bottom-up, rows padded, no profile or metadata. |
| RAF, CR2, DNG | must (0.7.0) | DNG (0.7.0) | Through photoRx's `rx-raw` (D-98): developed at 16 bits, as shot or by the setlist's `[develop]`, which records the version of the developing. A raw opened fresh takes today's (version 4) and its setlists and projects say so; a setlist or project with no `[develop]` table is version 2, for good, so it renders to the bytes it always did. DNG out: a raw nothing changes as a raw DNG, anything else as a 16-bit linear DNG; camera, lens and date kept, location never. iPhone ProRAW in JPEG XL is refused with a message. |

- Grayscale and CMYK inputs are converted to RGB.
- **Orientation:** must. A portrait photo shot sideways is bent upright, so "rows" are what Phil sees.
- **ICC profile:** should be carried from input to output, so colors match the original in Photoshop.
- **Later:** a 16-bit raster, where 16-bit samples line up with 16-bit pixel channels.

## 5. Sample encodings (Audacity "Import Raw Data")

The recipe sets `encoding` and `channels` once; any step may override them (D-23, D-29):

| `encoding` | Bytes per sample | Character (from the 2026-11-21 contact sheets) |
| --- | --- | --- |
| `u8` (default) | 1 | Clean ghosts; colors rotate through channels. Closest to Phil's examples. |
| `s8` | 1 | Like `u8`, but the clipping point sits mid-brightness, which inverts highlights. |
| `s16le`, `s16be` | 2 | Ghosts under heavy rainbow grain. Byte order changes the palette. |
| `s24le`, `s24be` | 3 | One sample per pixel: the whole pixel becomes one number. |
| `ulaw`, `alaw` | 1 | Posterized neon blocks with hard edges. |

- **Channels:** `1` (mono), `2` (stereo) or `3`. Samples alternate between the channels, and effects process each channel separately, as Audacity does. With `u8`, three channels are exactly R, G and B, so a filter that blends neighboring samples keeps color instead of greying it (D-33).
- **Clipping:** after the effect, samples are clamped to the encoding's range and converted back to bytes. For `ulaw`/`alaw`, the companding curve is applied on the way back.
- **Byte order** only exists for multi-byte samples. It decides which byte the effect treats as the loud part, which is why it mattered in Audacity.
- **Channel phase.** A delay of a whole number of pixels keeps colors; one or two extra bytes rotate red into green into blue. Delays are therefore given as a size plus a `phase` of 0, 1 or 2 bytes (section 6.2).

### 5.1 Pixel layout (0.10.0)

The recipe sets `layout` too, and any step may override it: the order the bytes are in before the encoding reads them, as another file format holds the same picture. Applied in this order: layout, then encoding, then channels.

| `layout` | The stream |
| --- | --- |
| `normal` (default) | The raster as held: top-down rows of R, G, B. |
| `bmp` | A Windows bitmap's pixels: rows bottom-up (forward in the stream is up the picture), each pixel B, G, R, each row padded with zero bytes to a multiple of 4. The padding shifts which byte is which color from row to row, a diagonal drift, when the width is not a multiple of 4. |
| `bmp+nopad` | The same without the padding. |
| `bmp+8bit` (`+nopad`) | An 8-bit bitmap: the picture is reduced to a 256-color palette (median cut on 5 bits a channel, integer means, sorted dark to light by integer luma; unused entries black), and each pixel is one byte, its color's number. Bending changes which color a pixel points to; the jam's whole picture comes back in the palette's colors. |
| `bmp+8bit+unsorted` (`+nopad`) | 8-bit with the palette's colors left in the order median cut finds them, as an image editor leaves them: neighboring numbers are unrelated colors, so a bend jumps a pixel to any color and the picture breaks into speckle. |
| `planar` | All the red, then all the green, then all the blue. |

- Only jams that read samples use it; pixel effects and pull work on pixels in their places. It lasts for the jam: the bytes go back into the raster after it, the padding dropped.
- Placement windows are the same share of the stream as of the raster (a region of 0% to 50% is the first half of the file: in BMP, the bottom half of the picture). Sizes in rows and pixels are the raster's; in 8-bit the stream counts as a picture a third as wide, so a row stays about a row.
- Masks and opacity blend the result over the jam's input in the picture's own places.
- A second picture is laid out the same way (8-bit through the photo's palette); a sound is laid along the stream.
- A preview's stream is its own size's, so padding (which depends on the width) and the palette (from the preview's colors) can differ slightly from the export's.
- Setlists with a layout other than normal are version 13.

**In the GUI.** The Source card's **Layout** tab (9.7) has a segmented control, Normal | BMP | Planar; with BMP, keys that tint when on, **8-bit** (the palette), **Unsorted** (shown with 8-bit) and **Padding** (on by default). More info explains them. A jam's Toolbox has a **Pixel layout** menu beside Encoding and Channels, "Setlist (...)" first, then every form; a jam with its own shows it on its header, as an encoding override does.

## 6. Effects

### 6.1 Character, not bit-exactness

Effects follow Audacity's built-ins in structure and parameters, computed in f64 and clipped at the end. They are not guaranteed to match Audacity's output to the byte; contact sheets judge them against Phil's examples.

### 6.2 Placement and units (all effects)

- **`region=START:END`**: where hits may land, in percent of the raster. In the raster, percent of the data *is* percent of the image height, so `40%:60%` really is the middle band. Rows (`120rows`) are also accepted.
- **`hits=N`**: seeded windows inside the region; `hits=0` means one window covering the whole region.
- **`len`**: window length, in `%` (of the image), `rows`, `px`, or bytes.
- **Delays and block sizes** take the same units plus **`phase`** (0-2 extra bytes) for channel rotation. Relative units are what make screen-resolution previews possible (section 9.2).

### 6.3 First batch (must)

| Effect | Audacity counterpart | Definition |
| --- | --- | --- |
| `echo` | Echo | Feedback delay: `y[n] = x[n] + decay * y[n - d]`. |
| `delay` | Delay (Nyquist) | Feed-forward taps at `d, 2d, ...`, each `decay^k` loud (the v0.2 `echo`). |
| `reverb` | Reverb | Freeverb-style: parallel damped feedback combs into series allpasses, with `room`, `damping`, `wet`, `dry`, `width`. |
| `amplify` | Amplify | Gain in dB with clipping. |
| `invert` | Invert | `y = -x`, or a color mode (D-84). |
| `backwards` | Reverse | Reverse each window. |
| `shift` | (cut and paste) | Rotate each window. |
| `shuffle` | (cut and paste) | Permute blocks inside each window. |
| `stutter` | Repeat | Repeat the start of each window across it. |
| `bitcrush` | Bitcrush-style | Keep the top bits of each sample. |

### 6.4 Second batch (should, after tuning the first)

| Effect | Audacity counterpart | Notes |
| --- | --- | --- |
| `phaser` | Phaser | All-pass stages swept by an LFO (our own sine). Likely source of the wavy look in `Glitchpicturecool-notmine.jpg`. |
| `wahwah` | Wahwah | Resonant low-pass swept by an LFO (Audacity's biquad). |
| `distort` | Distortion | Waveshaping curves (hard clip, soft clip, fold). |
| `speed` | Change Speed | Resample a window to a new rate, wrapping around to keep its length. Shears and stretches the picture. Whole pixels by default (`step=pixel`); `step=sample` drifts across R, G and B like Audacity. |

### 6.5 Pixel effects (Phase 3)

Whole RGB pixels in two dimensions; encoding and channels do not apply (D-36).

| Effect | Counterpart | Character |
|---|---|---|
| `pixelsort` | ASDF pixel sort | Runs of pixels inside a brightness band, sorted by brightness, hue or saturation, down the columns or along the rows. Bright areas melt into streaks while shadows hold the picture. |

### 6.6 Photo adjustments: tabs that keep their own settings (0.11.0)

Color balance, Hue and saturation, Curves and Levels (the `adjust` group, D-49) each have tabs, and each tab keeps its own values. Every tab holds the same settings: the master tab's under their plain names, the others' as `TAB_NAME`, so a setlist stays readable and writable by hand (`effects::Tabs` in glitchrx-core; photoRx shares them).

| Effect | Tabs, in the order they apply | Each tab holds | Named |
|---|---|---|---|
| `balance` | shadows, midtones, highlights (no master) | `red`, `green`, `blue` | `shadows_red`, `midtones_blue`, ... |
| `hsl` | all (master), reds, yellows, greens, cyans, blues, magentas | `hue`, `saturation`, `lightness` | `hue`, `reds_hue`, `blues_saturation`, ... |
| `curves` | rgb (master), red, green, blue | `points` | `points`, `red_points`, ... |
| `channelmixer` | red, green, blue | `red`, `green`, `blue` | `red_green`, `blue_red`, ... |
| `levels` | rgb (master), red, green, blue | `black`, `white`, `gamma`, `out_black`, `out_white` | `black`, `red_black`, `blue_gamma`, ... |

- **balance:** the three tones' pushes, each weighted by the pixel's original brightness, add up before the clamp. `luminosity` stays one setting for the step.
- **hsl:** the color ranges apply first, chosen by the pixel's own color, then All on the result. Ranges with the same values count as one (their shares add, at most 1); a pixel between ranges with different values takes each one's change by its share, so neighbors meet smoothly. Greys stay untouched by the ranges. `lighten` is one setting for the step, saying how every Lightness in it works: `soft` (the default) gives a tone `l` the value `l + l(1 - l) * lightness / 100`, so black and white stay and the midtones move most; `flat` moves every tone the same share of its way to white (or black). Steps from before effect version 4 open as `flat`, and make the bytes they made.
- **curves, levels:** the RGB curve, then each channel's own, composed into one table per channel (rounding to a sample between them, as two steps in a row would).
- **lighting** (no tabs): highlights, shadows, white and black point, -100 to 100, as one curve on red, green and blue alike. The math is photoRx's (`rx-develop`'s `tone.rs`, pinned to a tag), so the same settings make the same picture in both apps. It sits behind glitchrx-core's `photo` feature, on by default; photoRx builds without it and uses its own step of the same id.
- **channelmixer:** red, green and blue tabs, each the share (-150 to 150) it takes of the photo's red, green and blue, by photoRx's math (`rx-develop`), at 8 or 16 bits. With `grays=keep`, what a channel's shares lack of 100 (or have too much) is made up with the pixel's own brightness, so grays stay gray; `free` leaves it, and tints them.
- A tab left at its defaults is skipped, so it changes nothing and costs nothing.
- **Old setlists** (effect version 2 and before) move each step's values into the tab it targeted (`tones`, `range`, `channel`): `tones=shadows,red=10` becomes `shadows_red=10`; `range=reds+blues` gives each of those colors the values. The upgrade runs on reading, in the core and in the web app (`IntoTabs`), and the picture stays byte for byte the same. A setlist with any of the four is written as version 14.
- **The card** (option round 2026-12-19, 1A 2A 3A 4B): a segmented row of tabs with a dot on each changed one (photoRx's Hue EQ dot); in Curves and Levels, a light in the channel's own color in place of its name, all three on RGB's, lit when that channel is changed; for `hsl`, a row of color dots, All a rainbow dot at its start, a changed color's dot under it. Several colors can be selected and are edited together; a slider over different values reads "mixed", its help line giving each ("Reds 10, Blues 30"), and moving it or typing a value sets them alike. Curves draws the other changed curves faintly, in their channel's color, behind the open one, which alone takes touches. Which tab is open is the card's own (not in the setlist or history); a card opens on its first tab. No color picker in `hsl`: picking a color off the photo is Hue EQ's, in photoRx.

### 6.7 Filters (D-71, built 2026-11-25 on branch `filters`)

Audio filters run along the data, as everything in sections 6.3 and 6.4
does: across each row, then on into the next. Sample-level, so the
encoding and channels apply: Mono on 8-bit samples filters R, G and B as
one stream, mixing neighbors' channels into color fringes; RGB filters
each channel alone (D-36 for the meaning of channels). Placement
(`region`, `hits`, `len`) as in 6.2; each window starts with the filter at
rest. Biquads in direct form I, in f64; the state never carries between
windows or steps. In the add tab they are in EQ.

| Effect | Audacity counterpart | Definition and settings | Look on a photo |
| --- | --- | --- | --- |
| `lowpass` | Low-Pass Filter | Removes detail finer than `size`. `size` (distance, default `16px`): the cutoff's period, so the cutoff is 1/size cycles per sample. `rolloff` (choice `6`, `12`, `24`, `36`, `48` dB per octave, default `12`): 6 is one pole; the rest are 1 to 4 Butterworth biquads in series. | Smears along the rows like a blur that wraps from row to row; steep rolloffs ring. In Mono, colors drain to grey: R, G and B alternate in the data, the finest detail there is, and the filter blends them. With RGB channels each color keeps its hue. |
| `highpass` | High-Pass Filter | Keeps only detail finer than `size`. Same `size` (default `8px`) and `rolloff` (default `12`). | In Mono, brightness flattens while color survives (the R, G, B alternation passes): washed, lit from the side, edges leaning right. With RGB channels, flat areas fall to the middle value (grey in u8) and edges stand out: the classic grey emboss. |
| `bandpass` | (Filter Curve EQ in Audacity) | Keeps one band of detail around `size` (default `6px`). `q` (0.3 to 20, default `1`): how narrow the band is. One cookbook band-pass biquad (constant 0 dB peak). | One texture picked out on grey, colors muted to a tint in Mono; high `q` rings into ripples. |
| `notch` | Notch Filter | Removes one band of detail around `size` (default `6px`). `q` (0.3 to 20, default `1`), as Audacity's. One cookbook notch biquad. | Subtle on most photos; small sizes in Mono shift colors; on patterns (fabric, screens, halftones) it reshapes the moire. |
| `basstreble` | Bass and Treble | Two shelving biquads (cookbook low and high shelf, slope 1) then a gain. `bass` (dB, -30 to 30, default `6`): below `low`; `treble` (dB, -30 to 30, default `0`): above `high`; `gain` (dB, -30 to 30, default `0`). `low` (distance, default `32px`) and `high` (distance, default `3px`): the two corners, as periods. Clips at the limits, as amplify does. | Bass: soft horizontal waves of brightness that blow out to white and black when pushed. Treble sharpens and fringes edges; in Mono it boosts the R, G, B alternation, so colors grow vivid and neon. |

Defaults are first guesses, to be tuned with contact sheets and judged by
Phil (D-7). Each effect gets a `VERSION`, golden hashes, and the usual
tests: dimensions kept, writes only inside its windows, a filter at rest
on silence stays silent, and a check of each response against its
formula at a few frequencies (low-pass passes a slow ramp and removes an
alternating +1, -1; high-pass the reverse; a notch removes a sine at its
size).

### 6.8 Later

- More pixel-space effects.
- Strength sliders (a 0-100 macro per effect; D-38).
- Defaults tuned with contact sheets; Phil judges where the choice is aesthetic (D-7).

## 7. CLI

```
glitchrx [--EFFECT [k=v,...]]... [OPTIONS] INPUT [OUTPUT]
glitchrx [--EFFECT [k=v,...]]... [OPTIONS] --batch INPUT...
glitchrx --info INPUT...     glitchrx --list     glitchrx serve ...
```

Examples:

```
glitchrx --echo photo.jpg                                writes photo-glitch.tif
glitchrx --echo delay=0.33rows,decay=0.5,encoding=ulaw photo.jpg
glitchrx --reverb --echo phase=1 photo.tif photo-bent.tif
glitchrx --recipe moody.toml --batch *.jpg
glitchrx --recipe moody.toml --project photo.jpg       also writes photo-glitch.glrx
glitchrx edit.glrx out.png                               renders a project with its own recipe
```

| Option | Behaviour |
| --- | --- |
| `--seed N` | Master seed. The default is random and is always printed. |
| `--recipe FILE` | Apply a saved recipe instead of effect flags. |
| `--save-recipe[=FILE]` | Write the recipe used. Default `<output-stem>.recipe.toml`. |
| `--project[=FILE]` | Also write a project (8.1): the original without its location, the recipe and a preview. Default `<output-stem>.glrx`. With `--force` it may replace the project given as input (D-63). |
| `--format tiff\|png\|jpeg\|webp\|avif\|dng\|bmp` | Output format when OUTPUT is not given (default `tiff`); otherwise taken from OUTPUT's extension. |
| `--crop X,Y,W,H` | Keep part of the photo before anything else, as shares of its width and height (D-50). |
| `--straighten DEGREES` | Turn the photo by up to 45 degrees either way, clockwise, enlarged to leave no empty corners. |
| `--perspective V,H` | Stand up leaning lines: vertical and horizontal, -100 to 100. |
| `--crop-result` | With `--crop`, `--straighten` or `--perspective`: they are of the finished picture instead; the steps run on the whole photo as it is (D-69). |
| `--work-size N`, `--scale-back` | Run the steps on a copy whose longer side is N px, and optionally enlarge the result back with hard pixel edges (D-48). |
| `--quality N`, `--lossless`, `--avif-speed N` | Encoder settings (D-44): quality 1-100 for JPEG (95), lossy WebP (90) and AVIF (80); lossless WebP; AVIF speed 1-10 (6). |
| `--encoding E`, `--channels 1\|2\|3` | Recipe-wide sample encoding and channel count (default `u8`, `1`). |
| `--layout L` | Recipe-wide pixel layout (5.1): `normal` (default), `bmp`, `bmp+8bit`, `bmp+nopad`, `bmp+8bit+nopad` or `planar`; a jam may have its own, `layout=planar`. |
| `--force` | Allow overwriting an existing output. Never the input, except a project saved over itself with `--project`. |
| `--batch`, `--info`, `--list`, `-q`, `-v`, `--help` | As before. `--info` reports the format, size, orientation and color profile, and for a project also its original's name, steps and preview. |

Removed: `--reverse`, `--mode`, `--restart`, `--bake` (every output is already a normal image).

File safety, auto naming (`-glitch`, `-glitch-1`, ...) and exit codes are unchanged, except that exit code 3 no longer covers irreversible chains.

## 8. Recipe format

In the app a recipe is a **setlist** and a step a **jam** (D-79); this spec keeps the code's words. Since 0.4.0 each step is written `[[jam]]` (`[[step]]` still reads), and `format = "glitchrx-setlist"` (`glitcharaxia-recipe` and `glitchrx-recipe` still read).

TOML, recipe `version = 4`. Versions 2 and 3 load unchanged and are written back as version 4 (version 4 added the canvas, D-48; a build that only knows version 3 refuses it rather than quietly ignore the work size). Version 1 recipes (JPEG byte mode) are refused with a message naming `archive/jpeg-bytes`.

```toml
format = "glitchrx-setlist"
version = 4
encoding = "u8"        # recipe-wide; a step may override
channels = 1
layout = "bmp+8bit"    # optional (0.10.0, section 5.1); a step may override
work_size = 2048       # optional: steps run on a copy this long (D-48)
scale_back = true      # optional: enlarge the result to full size, hard edges

crop_result = true     # optional: the crop frames the result instead (D-69)

[frame]                # optional (version 14): which way up the photo is
turns = 1              # quarter turns clockwise, 1 to 3
angle = 3.5            # these four, version 16: straighten, -45 to 45 degrees
vertical = -20         # perspective, -100 to 100
horizontal = 0
on = "photo"           # the tilt comes before the crop and the jams; left out,
                       # it is of the finished picture, before a crop of it

[crop]                 # optional: the part kept, before anything (D-50)
x = 0.1                # shares of the photo's width and height
y = 0
w = 0.8
h = 1

[[jam]]
effect = "echo"
effect_version = 1
seed = 81723
name = "warm wash"      # optional: a name of its own (version 10)
encoding = "ulaw"       # this step only
opacity = 0.8           # blend of the result over the step's input
delay = "0.33rows"
phase = 1
decay = 0.5
region = "30%:100%"

[jam.mask]             # optional: where the result shows (9.3)
invert = true           # paint out instead of in
off = true              # optional: switched off, kept but not used (version 9)

[[jam.mask.op]]
shape = "brush"         # brush, linear, radial, rect, path or brightness; version 15's are in 8.7
mode = "add"            # add, subtract or intersect
opacity = 0.8           # optional: how strongly this part counts
feather = 0.01          # optional: blur of its edges, share of the longer side
off = true              # optional: this part switched off, kept but not used (version 9)

[[jam.mask.op.stroke]]
size = 0.06             # diameter, share of the longer side
hardness = 0.5
points = [0.21, 0.40, 0.25, 0.43]   # x, y as fractions of the picture

[[jam.mask.op.stroke]]
erase = true            # takes back this brush's own paint
size = 0.02
points = [0.23, 0.41]

[[jam.mask.op]]
shape = "radial"
from = [0.6, 0.5]       # center
to = [0.8, 0.5]         # a point on the edge

[[jam.mask.op]]
shape = "rect"
center = [0.3, 0.6]
size = [0.2, 0.1]       # width, height: shares of the longer side
angle = 15              # degrees clockwise (optional)

[[jam.mask.op]]
shape = "path"          # a closed pen outline
points = [[0.1, 0.1], [0.4, 0.1, 0.5, 0.2], [0.2, 0.4]]   # [x, y] corner, [x, y, hx, hy] smooth

[[jam.mask.op]]
shape = "brightness"
mode = "intersect"
low = 0.5
high = 1.0
soft = 0.1
```

### 8.1 Project files, `.glrx` (Phase 7, done, D-63)

A project file is what a `.psd` is to Photoshop: everything needed to open an edit again on any device and carry on. A recipe alone is not enough, because it replays on the original photo, and the original lives on one device.

**Container.** A zip file, as OpenDocument, EPUB, Krita (`.kra`) and OpenRaster (`.ora`) are. Anyone can unzip it with standard tools; nothing about it is secret or proprietary. Entries, in this order:

| Entry | Stored | What it is |
| --- | --- | --- |
| `mimetype` | first, uncompressed | One line, `application/vnd.glitchrx.project` (`application/vnd.glitcharaxia.project` before 0.4.0, still read; D-78), so a file manager (and `file`) can tell what it is from its first bytes, whatever the name. The OpenDocument convention. |
| `project.toml` | deflated | The manifest: `format = "glitchrx-project"` (`glitcharaxia-project` before 0.4.0, still read), `version = 1`, the original's entry name and file name, the glitchrx version that wrote it. |
| `setlist.toml` | deflated | The recipe (a setlist in the app), exactly as section 8, with `source` naming the original. `recipe.toml` before 0.4.0, still read (D-79). |
| `original.jpg` (or `.png`, `.tif`) | stored | The original file, never re-encoded, so it decodes to the same raster and the recipe replays to the same bytes (D-25). Only its location data is removed (below). |
| `pictures/HEX.jpg` (or `.png`, `.tif`) | stored | The setlist's pictures (8.3), each file as it came, named by its fingerprint's hex digits; location removed as from the original. Only in version 3 projects, which a project with pictures is (a raw's is version 2, others version 1). At most 32. A missing entry leaves that picture missing; the project still opens. |
| `smushed.png` | stored | The picture a smush (8.6) pressed its jams into, at the setlist's depth (16-bit PNG at 16 bits). Version 3. Decoded on reading and checked against the fingerprint the setlist names; one that differs is left out, and the render says the smushed picture is missing. Capped at 1 GB. |
| `preview.jpg` | stored | The finished picture at preview size (1024 px on the longer side), as a JPEG: a thumbnail for the Open dialog, a picture to show while the exact render runs, and something to look at for anyone without the app. Not needed to replay. JPEG because every file manager, unzip tool and phone shows it, and the GUI's previews are JPEGs already; WebP would be a little smaller and less widely shown. |

**Rules.**
- Readers take only the entries above, by exact name, and ignore anything else; entry paths with `..`, absolute paths or links are refused (zip slip). Sizes are capped before anything is unpacked (zip bombs): the original at 1 GB, the TOML files at 1 MB, the preview at 8 MB.
- `version` in the manifest lets the format change later: a reader refuses a version it does not know, with a message, as recipes do. Version 1 is written until something needs a change.
- Writing is atomic: a temporary file next to the target, then a rename, so a crash never leaves half a project.
- **A project can be saved over** (Phil, 2026-11-24): it is a working file, like a `.psd`. The GUI asks first, the CLI needs `--force`. Photos are still never written (section 11).
- **Location is removed** from the original as it goes in (unless **Include location** is on, D-109), as a phone does when sharing a photo: the GPS block of its EXIF (JPEG, TIFF, PNG's `eXIf`) is emptied in place, XMP and IPTC location fields are blanked, and in a PNG the text chunks that hold whole metadata blocks compressed (ImageMagick's and exiftool's "Raw profile type ...", compressed XMP) are dropped, all without touching the image data, so it decodes to the same raster (a test checks this on every fixture). Other metadata (camera, date, orientation, color profile) stays. Exports carried no EXIF until D-109, which gives them the camera's.

**In the GUI.** The Export sheet opens on the **save format**, one setting in `config.toml` for every device (`save_format`: a project, or a picture's format), whatever was saved last. It is blank until chosen, and nothing saves until it is; the first format picked in the sheet becomes it. Another one picked there is for that time only. Save over keeps its file's own format, and each format's quality stays with the browser. A project explains itself ("the original photo, every step and a preview, in one .glrx file") and says the location is left out; it downloads, saves next to the original, or saves into a folder like a picture, and a photo opened from a project on the server offers **Save over NAME.glrx** (after a confirmation) and **Save as new**. The "Also save the recipe beside it" switch is for pictures only. Open has a second button, **Open .glrx**, beside **From Device** (D-70): its file picker has no type filter, since iOS greys out types it does not know, while the photo button keeps its filter, which is what makes iOS hand over a JPEG for a HEIC photo. The library lists projects with a Project tag and their preview as the thumbnail. A project opens as its original with every step in place (undo goes back to the steps before), shows its own name in the status bar, and brings no "continue from" offer. Dropping a `.glrx` on the window opens it too.

**Naming pictures from a project** (Phil, 2026-11-24). A picture exported from a project takes the project's own name, as an editor exports `poster.psd` to `poster.jpg`, so it is plain which project it came from: `IMG_3096-glitch-2.glrx` gives `IMG_3096-glitch-2.jpg`, then `IMG_3096-glitch-2-1.jpg` if that is taken in the folder; `-glitch` is not added again. This holds for Download, Save As (the suggestion), Save next to the project and the command line given a `.glrx`. A new project from a project still takes the photo's next `-glitch-N`, a new version, and never names the input itself.

**From the CLI.** A `.glrx` input replays its own recipe (`glitchrx edit.glrx out.png`; `--recipe` and effect flags are refused with it, the recipe-wide options apply); `--project[=FILE]` writes one beside the picture; `--info` lists what is inside (section 7).

**In the desktop app.** The native Open dialog offers projects beside photos. On Linux, `scripts/install-desktop.sh` registers the file type (a shared-mime-info entry that knows a project by its name and by its first bytes, and `MimeType=` in the launcher entry), so a double click starts the app with the file, which the page opens first; `tauri.conf.json` declares the same for a bundled `.deb`. Each double click starts its own window for now. macOS delivers the file as an event instead, which waits for the macOS build (`docs/macos.md`).

**The server** keeps each opened photo's file bytes beside its decoded image (today it keeps only the decoded image), since a project must hold the original byte for byte.

### 8.1.1 ScanRx's frames, `.snrx`

A `.snrx` is one frame of film scanned by ScanRx: the same kind of zip as a `.glrx`, with `application/vnd.scanrx.project` as its `mimetype`. glitchRx opens its `positive.tif` (the finished 16-bit sRGB picture, at most 4 GB) as a photo with no jams, named after the frame (`roll-3-12.tif`). The negative and the conversion are never read, and a `.snrx` is never written. Exports and projects are made from it as from any TIFF, so a project holds the positive (at most 1 GB, 8.1). Open lists it with its stored preview; the command line and `--info` take it too. One from a newer ScanRx is refused, saying so.

### 8.2 Pull (Phase 8, D-64)

A step whose effect is not a formula but strokes drawn on the photo: drag to pull pixels along with the finger, as Photoshop's Liquify does with its forward warp. Because it is a step, it switches on and off, has opacity and a mask, moves in the stack and goes into presets like any other.

```toml
[[jam]]
effect = "pull"
effect_version = 1
sampling = "pixels"     # pixels (hard, nearest) or smooth (bilinear)

[[jam.pull]]           # one per stroke or pin, applied in order (D-68)
size = 0.12             # brush diameter, share of the photo's longer side
strength = 0.6          # 0 to 1: how far the pixels follow the finger
points = [0.40, 0.52, 0.43, 0.53, 0.47, 0.55]   # x, y as shares of the photo
brush = 1               # optional: the brush it was drawn with (GUI only)

[[jam.pull]]           # a pin: from and to instead of points (D-67)
size = 0.2
from = [0.5, 0.5]
to = [0.56, 0.47]
```

Only pulling for now (Phil, 2026-11-24). Other tools (twirl, pinch, bloat) can come later as a `tool` key on a stroke, absent meaning pull, so today's recipes keep their meaning.

**Where strokes live.** In shares of the whole photo, like masks (D-52), so a crop or a work size change leaves them on the same features of the photo.

**How it renders** (deterministic, D-25). A displacement map at a fixed size (1024 points on the canvas's longer side, whatever the render's size) says, for every output point, where in the input to read. Each stroke updates the map in small steps (one every quarter of the brush radius along its path), each step reading the map as it was, so strokes build on one another as they do in Liquify rather than tearing. The brush falls off as `(1 - t^2)^2` from its center to its edge: basic operations only. Then every pixel is read from the input once, through the map: nearest pixel (`pixels`, hard-edged, the default, to match the raw-pixel look) or bilinear (`smooth`, closer to Liquify). The map has the same size for a preview and an export, so the preview matches the export more closely than most effects do. No seed: nothing is random. Placement (region, bands) does not apply; the strokes are the placement, so a pull has no `region`, `hits` or `len` parameters (giving one is an error), and strokes on any other step are refused. A stroke without `strength` takes 0.6. Added from the command line (`--pull`), the step has no strokes and changes nothing. The raster keeps its size.

**In the GUI.** A **pull mode**, entered like mask editing (and at once when the step is added): the top bar becomes an edit bar (what is being pulled, undo, redo, Done), and a tool bar under the photo has size and strength. One finger draws with the tool, two fingers pinch and pan, `[` and `]` size the brush on a desktop. The preview follows the drag live, rendering the pull step on the cached picture before it. Each stroke is one undo step; the step card says how many strokes there are and has Clear. To take a pull back from part of the photo, paint the step's mask, as with any step: there is no separate restore brush.

**Recipe version 5** (version 4 readers refuse it, as version 3 readers refuse 4; versions 2 to 4 load unchanged).

**Pins** (D-67, Phil, 2026-11-24). A second tool in the same pull step and card, for more control than freehand: **Draw | Pins**. In Pins, a grid lies over the photo (cells across its longer side, 2 to 32, default 8; square cells, centered), shown as dots, lines or not at all (per device, never in the picture). Touching near a grid point picks it up as a new pin; dragging puts it down elsewhere. Touching near a pin (where it was put, or its home) picks that pin up again, to pull it further or change its direction; dropping it back home removes it. Each move is one undo; while one is dragged its reach shows as a dashed circle. Every pin has its own size (Phil, 2026-11-24): the pin last touched is selected (green and larger, its reach drawn; the others plain and faded, like unselected stroke markers), and while one is, Size ("This pin", or `[` and `]`) resizes it alone, live, one undo per change; a tap on an empty spot selects none, and Size then sets the size of new pins. Undo and leaving pull mode clear the selection. The grid only picks points: pins keep plain positions, so a changed grid moves nothing. In the recipe a pin is a `[[jam.pull]]` entry with `size`, `from = [x, y]` and `to = [x, y]` (shares of the photo; version 6 kept them in `[[step.pin]]`, after all strokes, D-68). It renders exactly as a straight stroke from `from` to `to` at full strength, in its place among the strokes, so the point lands where it was put and the picture around it stretches smoothly rather than folding; a move much longer than the pin's reach draws a thin streak behind it. **Recipe version 6** (version 5 readers refuse it; versions 2 to 5 load unchanged; output without pins is unchanged).

**One list, brushes, the card** (D-68, Phil, 2026-11-24). Strokes and pins run in the order made: a stroke drawn after a pin goes over it, and a pin dragged again moves to the end of the list (a tap only selects it). Each stroke belongs to a **brush**, a number kept with it (`brush = n`, which rendering ignores): while a brush is selected, new strokes join it with its size and strength; with none selected, the next stroke starts a new brush with the tool's settings and selects it, so the strokes after it join it until New. Strokes from before brushes count as brushes of one, and get a number when another joins them. A marker sits where each stroke ends; tapping it selects its brush (its markers turn green and show their reach), and a tap elsewhere (a press that never moves 8 px) selects none. Size and Strength then change every stroke of the selected brush, live, one undo per change. In Pins the pin last touched is selected in the same way. The card keeps its shape: Draw or Pins (picking one starts pulling), a line saying what the sliders change, New (labelled, since the add-effect button is a plus too; dimmed while nothing is selected), then Size, Strength and a Markers switch, or Size, Grid and Show. Only while something is selected, a red "Delete this brush" (all its strokes) or "Delete this pin" follows, under the settings so nothing above it moves; the Delete key does the same. There is no Delete all. With Markers off (per device) no markers show, and a tap only selects none, since nothing hidden can be picked. After Done the card keeps the tool and its settings, and says to tap Draw or Pins. The one thing that shows the mode is the tool's segment: filled with the accent while pulling (a drag on the photo pulls), the plain selected look after Done (Phil, 2026-11-24). Markers, pins and the grid show only while pulling: outside it the photo is for looking at the result, and their presence is itself a sign of the mode. Undo keeps a selected brush (its number is stable) and clears a selected pin. **Recipe version 7**: version 6 recipes load with their pins after their strokes, and are written back as version 7.

### 8.3 Pictures (0.10.0)

Some jams use a second picture beside the photo: the vocoder first. A setlist names each picture by its **fingerprint**, `blake3:` and 32 hex digits of the BLAKE3 hash of its decoded 8-bit pixels (width and height as little-endian u64, then the bytes), so a picture with its location removed, or saved again without change, is the same picture. A jam's picture setting holds a fingerprint (or nothing); `[pictures]` maps each fingerprint to a plain file name, found beside the setlist on the command line. Setlists with pictures are version 13.

```toml
[pictures]
"blake3:3f9a..." = "concrete.jpg"

[[jam]]
effect = "vocoder"
picture = "blake3:3f9a..."
```

A picture is fitted to the canvas each jam runs on, by the jam's `fit`: fill (crop the centre, then scale), fit (pad with mid-grey) or stretch, with integer-only scaling. Raws and projects cannot be pictures.

**Missing pictures.** A fingerprint nothing supplies is missing. A preview passes that jam's input through and says "Picture missing: NAME"; the CLI and exports refuse, naming it, so a file is never made with a different picture. Adding the same file again (the same fingerprint) restores the jam exactly.

**In the GUI.** The Source card's Libraries (9.7) have a **Pictures** key, with a count; it opens the **Pictures** card under the Source card (open or folded remembered on the device), which opens out of its button: the row eases open, a circle grows from under the button, the tiles settle one after another; reduced motion shows it at once. The card's tiles count the jams using each picture; a tap shows its name, size and users, and Remove, which waits until no jam uses it. **+** opens the Open dialog as **Add Picture** (no Open .glrx, projects and raws greyed out); picking adds a picture and never replaces the open photo, and the same picture twice is one entry. A jam's picture setting is a strip of the setlist's pictures (12px apart, so a picked one's ring never touches its neighbor) with its own **+**, which adds a picture and picks it for that jam; a new vocoder changes nothing until a picture is picked. The vocoder's `shapes` shows as two columns, **Shapes** and **Texture**, each holding the picture that plays that part (the open photo as "This photo", or the picked picture with its name), with a raised round swap button between them; on a swap the two glide past each other (none with reduced motion). The server keeps every picture it is given in `~/.local/share/glitchrx/pictures` (under `$XDG_DATA_HOME`), as the file came, named `HEX.jpg` (`.png`, `.tif`) by its fingerprint, so pictures outlast a restart and every setlist on that server finds them; it never deletes them, since another setlist may use one. It holds up to 48 in memory, letting go of the one used longest ago. A file there that no longer matches its name is not used. A project opened on the server brings its pictures into the folder.

### 8.4 Sounds (0.10.0)

A jam with a second picture may take a **sound** in its place: the vocoder's `sound`. A sound file (MP3, M4A/AAC, FLAC, WAV, Ogg; up to 20 minutes) is decoded once, when it is read, to 16-bit samples mixed to mono (the integer mean of its channels), and only those are used from then on. Its **fingerprint** is `blake3:` and 32 hex digits of the BLAKE3 hash of `sound`, the sample rate and length, then the samples, so two decoders that disagree on an MP3 give two different sounds, never a quietly different picture. `[sounds]` maps fingerprints to file names, as `[pictures]` does; setlists with sounds are version 13, projects version 3, which keep each sound as `sounds/HEX.wav`, a WAV of its samples.

A sound beats a picture: a jam with both uses the sound. Its samples are laid along the canvas one per frame (every channel of a frame gets the same sample), in the jam's encoding, from `start` seconds in. `reach` decides how it covers the photo: `loop` plays it at its own pace and starts over at its end; `stretch` spreads what follows `start` over the whole photo once. A preview takes the samples a full-size render would at the same places. `shapes=picture` means the sound gives the shapes. Missing sounds work as missing pictures do ("Sound missing: NAME").

**In the GUI.** The Source card's Libraries have a **Sounds** key after Pictures, with a count; it opens the **Sounds** card the way Pictures does (the two take turns). The card is a list, each sound a row that sinks in while open: its waveform, its name, its length and how many jams use it; a tap shows its sample rate, what it adds to a project, its users, and Remove, which waits until no jam uses it. **Add a sound** picks files on this device. A jam that takes either has a **Second input** switch, **Picture | Sound**, which shows that input's picker and settings (Picture: the picture strip and `fit`; Sound: a strip of waveforms with its own **+**, then `reach` and `start`, a slider over the sound's length shown as m:ss). Switching to Picture takes the sound off the jam; switching back brings it back. In **Shapes** and **Texture** a sound shows as its waveform. The server keeps every sound in `~/.local/share/glitchrx/sounds` as `HEX.wav` (8 in memory at once), as it keeps pictures.

### 8.5 Groups of jams (0.10.0)

Jams can be grouped: a `[[group]]` table (its `name`, an `opacity` from 0 to 1, 1 if absent, and a `mask` as a jam's), and `group = N` on each of its jams, N counting the tables from 1. A group's jams are next to each other; a jam names a group that exists; a group with no jams does nothing. Setlists with groups are version 13. One level: a group holds jams, not groups.

A group's jams run one after another as always; with an opacity under 1 or a mask, the picture out of its last jam is then blended over the picture going into its first, as a jam's own blend works (9.3), so a group changes nothing in the picture unless it blends. The picture as it arrives at a jam inside a group (the mask view, histograms) is the jams' own, before the blend. A switched-off group leaves its jams out, as a jam's switch does, so neither is saved.

**In the GUI.** In Edit mode a jam is dragged onto another to group the two, or into a group and out of it (9.5); and Group gathers the selected jams (two or more, none in a group) at the first one's place, as a group named "Group N"; with one group selected whole, the button is Ungroup. Its header row has its own circle and grip, and with it selected, a pencil to rename it. In the stack a group is a panel tinted green: a header with a fold chevron, its name, how many jams, the mask badge (its switch, as on a jam's header) when it has a mask, its opacity when under 100%, and one switch; its jams' cards; then a card in a deeper green holding its Blend section, the same as a jam's, and Ungroup: opacity and a mask, edited on the photo with the same tools (the top bar reads "Group: name"). The group's mask reads the picture going into its first jam. Preset groups (SPEC 4e) stay as they are; a jam is in one group of either kind at most.

### 8.6 Smush (0.10.0)

A smush presses the jams at the top of the setlist into one picture, so only the jams below it run. A jam's picture holds every jam above it, so a smush is always "everything through here", never a run in the middle. In a setlist it is a `[smush]` table: `picture` (the fingerprint of the picture: its size, depth and samples, hashed as a picture's is) and `count` (how many jams went in), then the kept jams as `[[smush.jam]]`, to unsmush later; without them the smush is one-way. The jams in `[[jam]]` run on the smushed picture instead of the canvas, which must still have the canvas's size: a render refuses a smush once the crop or work size has changed. Groups number their tables over the kept jams and the jams below as one list; a smush never cuts a group. The numbers in jams' names (`echo-0`, `echo-1`) count the kept jams too, so none comes back from Unsmush with one already in use. Setlists with a smush are version 13.

The picture is not in the setlist: a project holds it (`smushed.png`, 8.1), and a server holds the latest few in memory. A setlist file cannot hold it, so saving a setlist (or a preset, or the setlist beside an export) writes the kept jams back on top, unsmushed; a one-way smush leaves only the jams below. Rendering is deterministic, so the kept jams make the same picture again: the app rebuilds it when the server no longer has it.

**In the GUI.** The card view has a **smush line**: a thin green line with a handle above the first jam (under the list's title bar). The handle takes a finger at once, so a swipe that starts on it moves the line and never the list; a mouse drags it with the main button. Dragging it down presses the jams it passes (a jam, or a group whole, counts once the line is below its middle; once the line has sat at the top or bottom edge a moment, the pane scrolls, slowly at first), the line staying under the finger but never out of sight past the pane's edge, and letting go smushes them; while it is dragged every card and group folds to its header, and once the smush is made (or the line is put back) they are open again as they were; dragging it up past the title bar unsmushes, when the jams were kept. It goes no higher than where it starts, or than the top of the title bar when they were. A tap on the handle opens a menu: Smush through each jam (the last is Smush all), and Unsmush. Edit mode's bar has **Smush** with a menu: Smush through the lowest selected jam (and the rest of its group), Smush all, and Unsmush when the jams are kept. Either way the smush happens at once, with no sheet (undo takes it back), and the open page keeps the smushed jams, so Unsmush works until it is closed. **Keep the jams in the project** (on by default) decides only what a saved project carries: on, the jams and what only they use; off, the picture alone, without the pictures and sounds only those jams used. It is a switch in the save dialog's Project tab ("Keep the smushed jams"), with the pictures and sounds only those jams use and their size. A smush on top of a one-way one (a project reopened without its jams) cannot keep its jams. The server renders the jams at full size, as an export does. The smushed jams are a line in the Jams title bar, under its name: how many, jams not saved or one-way, and the size of the picture. A tap on it opens the kept jams' names and Unsmush; in Edit mode it is only said. While smushed, the crop and work size are fixed. Undo covers smush and unsmush. Folded cards stay folded through a smush and unsmush, and fold all folds the smushed jams too. A new photo keeps the jams but not a smush: kept jams come back, a one-way smush goes. Before/after shows the photo, not the smushed picture.

### 8.7 Mask parts, named masks and collage (0.12.0)

Built in the engine for photoRx and glitchRx both. Their controls are `rx-ui`'s (9.3). A setlist that uses any of them is version 15; one that uses none is written as before.

**Edges.** Each mask part takes `grow` (its edges moved out, or in below 0, up to 0.05 of the longer side, keeping their softness) and `refine` (up to 0.06: how far around to look for the photo's own edges, for a rough outline to settle onto them; an edge painted within about half of that finds the photo's). The order is shape, grow, refine, feather. Refine is a guided filter with the original photo's color as the guide.

**New parts.**

- `ellipse`: `center`, `size` and `angle`, as a rectangle's. `radial` still reads and renders as it did.
- `color`: up to six `[[jam.mask.op.color]]`, each with its `rgb`, the place it was picked (`at`), and its spans of `hue` (turns) and `light` (OKLab), each a middle and half a width. A pixel counts by the color it fits best. A gray has no hue: a picked gray finds grays, by their light.
- `path` with `loop = true`: drawn as a loop by hand. The mask is the same.
- A brush stroke's `flow` (0 to 1): strokes build up one over another, never within one. Its `pressure`, one value for each point, and what it changes, `press`: `flow` (the default), `size` or `both`.

**What a mask reads.** Refine always reads the original photo: the canvas before any jam, or a one-way smush's picture. `brightness` and `color` read the picture as it arrives at the jam, as brightness always has, or with `original = true` the original photo.

**Named masks.** `[[mask]]` tables (`name`, `invert`, and `op` parts as any mask's) that any jam or group can use through a part, `shape = "mask"`, `mask = N`, counted from 1. Their ranges read what they say, as any mask's do, so one without `original = true` covers what matches on each jam that uses it. A setlist holding such a mask is version 17; in one before that, every range of a named mask reads the original photo, whatever it says. One may use another, but not in a circle.

**Collage.** A `collage` jam copies a piece of the picture as it arrives there and places it again; the original stays. The jam names its pieces, any number of them; each is a `[[piece]]` table, which names its outline (a named mask, always read from the original photo, so that a cut is the same wherever it is used) and lists its copies:

```toml
[[piece]]
mask = 1
center = [0.37, 0.4]    # what the copies turn, grow and flip about

[[piece.copy]]
offset = [-0.3, 0.02]   # shares of the photo's width and height
scale = 1.2             # optional, 0.05 to 20
angle = 15.0            # optional, degrees clockwise
flip = true             # optional, left to right

[[jam]]
effect = "collage"
pieces = [1]            # none: the jam changes nothing
order = [[1, 1]]        # optional: [piece, copy], the bottom one first
```

A copy only moved, flipped or turned by quarters lands on whole pixels and keeps them; any other is resampled. Copies are taken from the picture, not from each other. Those of all the jam's pieces lie in one pile, as `order` says; without it, piece by piece, and a copy it does not name goes on top. An order that names a piece the jam does not hold, a copy that is not there, or one twice, is refused. The jam's own mask and opacity limit where they show. With a crop before the jams, only what is inside the crop can be copied.

A later jam finds the piece with `shape = "piece"`, `piece = N` and `which`: `copy` (the default), `original` or `both`. The piece is a table of its own, so removing or switching off the Collage jam changes no mask.

**In the GUI.** The card holds two icon keys, **Cuts** and **Move** (`rx-ui`'s `CollageCard`), in place of the mask and the Toolbox, which a collage does not offer. One or neither is on, and only a press changes that; Move is there once something is cut. With neither on, an open card shows the copies' tiles; one tapped starts Move with it in hand. Each cut is drawn with the mask tools, in the card, while the copies stay out of the picture and the other cuts show as dashed outlines. Move shows a tile for each copy, bottom first: drag a tile to change what lies on what, or a copy on the photo to place it, with handles to scale and turn; two fingers on it do both. Under the tiles: another copy, flip, and remove (Delete). The copy in hand is drawn by the page over a picture rendered without it, until the new render arrives; `POST /api/docs/{id}/cutout` gives the page a piece as a PNG, with its place as shares of the photo in `x-place`, no larger than on a photo `long` pixels on its long edge (480 while cutting). The pieces load as the card opens and are kept until it closes. The green tab, Enter and Esc finish. Cropping, smushing, masking another jam or switching the jam off ends the work too. A removed piece takes its outline along only when nothing was drawn in it: a drawn one stays among the setlist's masks.

A preset group keeps the masks and pieces its jams name, so a changed one is told apart, put back and saved by what the jams name, whatever numbers they have in the setlist.

### 8.8 Text, shapes, and the paper (setlist version 18)

**Text** (`text.rs`) is laid out in ems from the words, one of 22 fonts in `crates/glitchrx-core/fonts` (never changed once released; licenses beside them), a size and a box width as shares of the photo's longer side, `at` (the box's top left, as shares of the photo), `spacing` and `align`. Lines break the same at every size. A little Markdown: `**bold**`, `*italic*`, `#` to `###`, `-` and `1.` lists. A font without a bold or an italic stays plain. Letters that the font lacks come from another; those none has are left out. It is in three places:

- the jam `text` (`[jam.text]`, with a `color`): drawn on the photo, so the jams after it work on it too;
- a mask part (`shape = "text"`), solid letters with their holes open;
- the paper's items.

**A shape** (`shape.rs`) is a rectangle, an ellipse, a path or brush strokes, written as a mask's part is, with a `fill`, a `fill_to` that makes it a gradient (`turn` degrees from down), and a border (`line`, a share of the longer side; `line_color`). It is an item of the paper, or the jam `shape` (`[jam.shape]`), drawn on the photo, so the jams after it work on it too.

**The paper** (`[paper]`; "canvas" in the engine is the raster the jams run on) is what the finished picture lies on, made last, after a crop or a tilt of the result: `border` (left, top, right, bottom, as shares of the picture's longer side), `color`, `dpi`, and `item`s from the bottom up, the photo being one of them. Without `inches` the picture keeps its pixels. With `inches` (the longer side) the file is `inches * dpi` pixels and the picture is shrunk to it (Catmull-Rom); never enlarged, and the file's dpi is then what it really has. JPEG, PNG and TIFF say the dpi; WebP, AVIF and DNG cannot. A raw with a paper is not exported as a bare DNG.

**In the GUI** (`rx-ui`): the server's previews never have the paper. `GET /api/fonts` and `POST /api/letters` give the page the fonts' names and any text as outlines, and the page draws the paper, its items and the masks' letters itself, as the engine does; no font file is sent. The canvas belongs to the photo, as the crop does: another photo starts without it. A quarter turn leaves it as it is, and words on the photo or in a mask stay upright, keeping their middle.

- **Canvas** is the crop screen's third tab. The **Size** key says the size and is lit once one is set. Opened, it has the image's width and height, its border (empty while the sides differ), the canvas's width and height, unit (kept per device), dpi with its lock, and ratios. An image size typed keeps the border's inches, a border typed keeps the image's, and a canvas size typed fits the image in it; the frame's sides and corners pull only then, a drag moves the photo on the paper, and a pinch sizes the photo while the paper's inches hold. X puts the size back. It starts open while there is nothing on the canvas. The **lock**: closed, the inches hold and the dpi sets the pixels; open, the pixels hold and the dpi sets the inches. Typed inches close it.
- **The list** runs as Jams does, from the top down: the background, then a row for every item, the photo too, the last lying on top. A grip drags one over or under another, its LED shows or hides it (the photo's only lifts it off for a look: files always have it), and the open one has a trash can, Duplicate and its settings. A text is called by its words (the first line; over 18 characters, its first two words) and a shape by its kind, here and in Jams. A row held over the photo's edge crosses it after 0.2 seconds, 0.7 if the list scrolled it there, or at once 44 px past it; a group in Jams is the same. On a wide window it is beside the picture.
- **One list for both places** (`layers.ts`): the Photo row opens to show the text and shape jams, the last on top. A thing is in one place. On the canvas it is whole and no jam changes it; in the photo the jams after it do, and it ends at the photo's edge, though its box shows whole. A drag, or In the photo | On the canvas in its card, moves it: it keeps its place and its look, through the crop and the tilts (under a perspective its middle, unskewed; words stay upright). Out of the photo it loses its mask and opacity, and gets them back if it returns before Done. The other jams are names between, a run of them on one line, and cannot be changed or moved there: Jams is the only list for that. A new thing goes on the canvas. All of it counts from Done on, one undo step.
- **What the canvas has over the photo fades** while a mask is drawn, or a text, a shape or a collage is worked on.
- **A text or shape jam** whose card is open has its box on the photo: a drag on it moves it, its handle makes a text wider and a shape larger. While a finger moves it, here or in the Canvas tab, the page draws it (`ThingLayer`) over a picture made without it, so it keeps up however slow the jams are; those after it change it again once it is let go. One with a mask is rendered at every move instead. Under a tilt of the result the stage is level meanwhile, as for a mask.
- **A tap on a text or a shape** on the stage brings its card to the top, or for one on the canvas opens the Canvas tab with it in hand. The topmost there is picked; full view keeps its tap.
- **An export's size** is chosen on the sheet, for that file alone: `print` (`inches` of the finished picture's longer side, `dpi`) in the export request replaces the paper's own size (`Recipe::printed`). The picture fits inside the print, canvas and all; the sheet says the pixels, the inches and the dpi it really has. Save over repeats it. A project and a recipe never have it.

## 9. GUI

### 9.1 Changes from 2a

- Remove the Bands and Mode controls and the decode status.
- Each step gets `encoding` and `channels` pickers; the effect list shows the Audacity counterpart.
- A recipe-wide encoding picker, with per-step override.
- Export offers TIFF (default), PNG and JPEG; "Save next to original" keeps the CLI naming.
- Everything else (open, step stack, undo/redo, compare, recipes, browsing, token, layout, look) stays.

### 9.2 Preview performance

- **Cached per document:** the decoded full raster, a preview raster sized to the screen, and the raster after each step (both resolutions, within a memory budget).
- **Scaled preview (D-26, D-40).** While things change, steps run on the preview raster; once they stop, the preview settles to an exact render. Relative sizes (`%`, `rows`, `px`) are scaled with it; byte sizes are scaled too, keeping their `phase`. Hit positions are percentages, so they land in the same places. The result should match the export closely; a contact-sheet test compares preview and export at matching scale and fails on large differences. Pictures are shrunk to the screen with every source pixel shared by how much of it each screen pixel covers, so the quick render, the exact one and the photo before the jams lie exactly over each other; exports and work sizes cut at whole pixels, fixed to the byte.
- **Cancellation.** A render checks between hits and every few hundred thousand samples whether a newer request arrived, and stops if so.
- **Budget.** A preview that runs over 3 s stops and the GUI says it is too heavy to preview live; export still works and shows progress.
- **Slider caps.** Sliders cover the useful range; the number field accepts the full range.
- **Target:** under 100 ms per preview for a typical step on a phone-sized screen, any source size.

### 9.3 Masking (Phase 3, D-37)

Pixel-domain glitches stay close to where they are applied, so masking works like a layer mask in Photoshop: each step's result is blended over its input through the step's mask.

- **Step card, Toolbox** (D-99; Phil, 2026-12-06): a heading with the toolbox icon and a chevron at the foot of the card folds the jam's Encoding and Channels and Placement sections, closed unless opened. The heading is always green and says what it holds, "Toolbox · encoding, channels, layout, bands & seed", wrapping where it is long; a dot shows when anything inside differs from a new jam's (the seed aside). The line under the heading stays put as it opens. A pull's strokes stay outside it. **Blend section** (`rx-ui`'s `MaskSection`), always in sight between the jam's settings and the Toolbox: the step's opacity, the mask's parts, and "Add mask", which opens the setlist's masks as tiles, and a button for each kind of part (Brush, Loop, Linear, Ellipse, Rectangle, Letters, Color range, Brightness): a tile's tap has the jam use that mask, a button starts a new one with a part of that kind, a Radial from an older setlist still being edited as one, and Paste when something is copied. The parts are a list, each with its sign (+ paints in, − paints out, ∩ intersects), its venetian-mask switch and a trash can (no mask-wide delete: removing the last component removes the mask, and the step shows everywhere again), its opacity and feather on a second line when not the defaults, and a button beside Add mask copies the whole mask. Tapping a component, or adding one, opens the mask screen.
- **The mask screen** (`rx-ui`'s `MaskScreen`) takes the jams' place in the panel until Done; the list comes back scrolled as it was. Its header names what is masked and has the apple (shows or hides the mask), an arrow that opens the views (color, black and white, cutout) and four colors, and Done. On a desktop: the list of components, then all the settings of the one being edited. On a phone: the components in a strip, and the one being edited in two tabs (its own settings, Edge), or none when it has no settings of its own. Settings: a brush's Paint / Erase, size and hardness, a brightness range's two-handle range and softness, a pen path's points; opacity and feather; and, always in sight, In, Out or Intersect. Copy, Cut and Paste act on the selection. A long press (shift, cmd or ctrl click) adds or removes a component from the selection; opacity and feather then set every selected one.
- **In and Out:** each component has its own; the first says whether the mask starts from nothing (in) or from everything (out). The setlist still holds the mask's `invert` and each component's mode, which say the same, so older setlists read and render as they did.
- **How the mask is shown:** the page draws it itself, with the engine's math (`rx-ui`'s `maskdraw`), so it follows the finger and nothing changes on lifting. It asks the server only for how bright the picture is as it reaches the jam, for a brightness component. A feather stops at the edge of what the jams run on: the crop, or with a crop of the result, the whole photo. A color or brightness part reads the picture as it reaches the jam, which the page asks for once and then draws from (`POST /api/docs/{id}/before`: a JPEG of the whole canvas at preview size). A part with Refine is drawn as the engine makes it, asked for when Refine, Feather or the part changes.
- **Editing on the preview:** the active component decides what a gesture does. A brush paints or erases a stroke. A radial shows a green ring with a center dot (drag to move it; dragging inside does too) and an edge dot (drag to resize; so does the ring). A linear shows a solid line where it is full and a dashed one where it has faded out, with a dot on each (drag either, or the middle to move both). Dragging anywhere else draws the active shape again. Rectangles and pen paths are edited as D-43 (3) describes. Shapes that are not active show a pin (a white dot) that makes them active when tapped; pins take precedence over the active shape's inside, but not over its dots. A new radial starts centered, a fifth of the longer side in radius; a new linear fades from a quarter of the way down to three quarters. The preview follows a drag live; each stroke, finished drag and added component is one undo step. What is dragged stops at the photo's edge. With the mask hidden, a stroke stays drawn until a render that includes it arrives, and holding the photo still shows the original. A magnifier shows what a finger covers, on handles and points as well as brushes; a switch in Settings, per device, on by default. While editing, the top bar becomes an edit bar (what is being masked, undo, redo, Done), so nothing floats over the photo; Open, Presets and Export return after Done.
- **Desktop keys while editing:** B and E paint and erase with a brush (the active one, else the last, else a new one), [ and ] brush size, Enter or Esc to finish. A mouse shows the brush outline, and a grab or move cursor over handles.
- **The Masks card** (`rx-ui`'s `MaskList`), over the jams: every mask is in it, whoever asked for it, each with its picture, its name and how many jams use it, those in use first, then the newest; a plus for a new one, and a tap to edit it for every jam at once. The mask key beside the zoom shows and hides it, and the first mask brings it out. A mask made from a jam's card is named after the jam; a duplicate shares it; one a jam held itself, from an older setlist, joins the list when it is opened.
- **The mask screen's header** has the mask's name and what it is on. A new name for a mask on several jams, typed from one of them, asks: rename it on all of them, or save a new mask for that jam alone, which takes the changes made since the mask was opened and leaves the other as it was then. Leaving in the middle renames it. The trash can asks: Take off leaves the mask in Masks, Delete mask is there only when nothing else uses it. One in use cannot be deleted; emptied while several jams use it, it shows nowhere.
- **Color and brightness parts** read the original photo, or with their switch off the picture as it reaches each jam. Lists the browser kept from before that (no `lists_version`) read the original.
- **Later:** blend modes.

### 9.4 Presets (Phase 3, D-39)

A Presets button in the top bar: save the recipe under a name, use a preset (replaces the steps, undoable), add a preset's steps to the current recipe, delete. Presets with an effect version this build no longer has are listed with the reason and cannot be used. **Opening another photo** clears the jams, their groups and the masks; one undo brings them back, onto the new photo. The Source card's settings stay. With **unsaved work** (jams, masks, a crop or a raw's settings, changed since the photo was opened or last saved) it asks first, whether from Open, a drop or a file the desktop app is given: Save (opens the Export window; the photo is opened again after), Don't save, or Cancel. Any export that finished, a project, a downloaded setlist or a saved setlist (when there is no crop, smush or raw setting it would leave out) counts as saved, and this is kept over a reload. **With no photo open** there are no jams: the add tab is gray, setlists cannot be used and undo is off. When the server has lost the photo (a restart, or room for others), the jams are set aside, the browser keeps them, and one undo after opening a photo brings them back; a notice says so.

### 9.5 Step card

- **Header:** number, effect icon and name, tags (encoding override, the mask switch when masked (D-75), opacity below 100%; the switch is a hardware key, its mask lit while the mask is used, here and on each part of a mask), and the on/off key: a hardware key on its side, its LED lit while the step is on. Effect names are lower case, as on the command line. When an effect is in the stack more than once, each step is numbered (`echo-0`, `echo-1`, ...); a step keeps its number when moved, a new one takes the next after the highest in use, and duplicates get a new number (Phil, 2026-11-23).
- **One card is open at a time:** opening a jam's card folds the others and slides it to the top of the pane (or as near as the list can scroll). A jam just added comes in open, the same way; jams that arrive together (a setlist, a project, a reload) and copies come folded. The title bar's fold key opens them all or folds them all. Nothing opens or folds by scrolling or by itself, and groups' panels fold on their own.
- **Edit mode** (D-47, D-66): holding a step shows every step on one line, with a circle to select and a grip to drag; Done (or the lit Edit key) goes back. A selected row has a pencil after its name, to rename it. The list's title bar is a card, Jams at its left and two keys, fold all and Edit, at its right; it stays pinned in Edit mode and counts the selected jams beside Jams. The keys light while every card is folded and in Edit mode, which the lit Edit key ends. Its bar: select all, Group or Ungroup (8.5), Smush (8.6), then Done, Duplicate and Remove. Done is a gray key with a green check mark. The bar fits any panel from 288 px: where it is narrow, Group and Smush drop their icons and keep their words, and on touch its icon keys narrow from 44 px as far as they must, never under 34. While a smush is made, its key is disabled with a running line.
- **Holding a jam's card** by its header for 0.3 s opens Edit mode with that jam already lifted, under the same finger (or mouse): the list lines up with it, with room above or below when it cannot scroll that far. Let go without moving, the jam stays where it was and is selected. A group's header does the same with the group, and let go there, all its jams are selected.
- **Dragging in Edit mode** (`rx-ui`'s `dragrows`): a finger holds a row still for 0.2 s and it lifts; moving before that scrolls the list. The grip is no different to a finger, as it lies where a thumb scrolls; a mouse drags from anywhere on the row. A copy of the row follows, and the gap where it would land opens as it goes, the picture following too. Between rows it reorders. Resting 0.4 s on the middle half of a jam lights that jam ("Group with Echo"), and letting go groups the two, the dragged one second; on a group's header the whole group lights, and it goes in last. It can also be dropped between a group's jams, and past its group's edge it leaves; a group left with no jam goes, with its mask and opacity. A group moves whole, never into another; a setlist's group takes no jam in and lets none out. At the pane's edges the list scrolls after a moment, as under the smush line. Letting go is one undo step; Escape, or a touch the system takes away, puts everything back.
- **Deleting a jam** shows it go, in one movement of under half a second: its card slips off to the left and fades while the others close the gap behind it, in Edit mode too. Of a card partly out of sight only the part in the pane is animated, and the next card comes up to the pane's top. With reduced motion set, it just goes.
- **Adding a jam** (D-86): the add tab on the jam panel's right edge, on a phone and a desktop alike (the desktop's effect rail, D-87, is cut; photoRx 0.17.0 first). On a desktop a mouse resting 120 ms on the edge brings it out, and it goes back 1.2 s after the mouse leaves; a row of effects too long for the panel moves under a mouse near its ends, and by its wheel; the plus and the groups are clicked, each group's button pressed in while it is open. The groups: Delay, Distortion, Modulation, Tempo, EQ (with the filters in it), Spectral, Data, Pixel, Photo. Each group's button says what it holds in its tooltip. Its tools row stops at the panel's left edge.
- **Body:** the settings, then More info; Samples (encoding, channels); Placement, ending with the seed and the dice that re-rolls it (the seed only decides where hits land, so it belongs there); Blend (9.3); then the step's own actions in a row of their own, as keys with icons (hold one for its name, D-66), all the same faint green: Up, Down, Duplicate and Shake, with Remove, in red, at the far end. A pressed key lights up and goes out quickly; Shake's flashes three times. It is not on the header, where scrolling bumps it.

**Arrow keys** move the slider last clicked by one value a press, ten with Shift; left and right also move the one under the mouse.

**A setting is one line** (`rx-ui`'s `SliderRow`): its name, its slider and its value, in columns that line up down the card. Each card fits its own columns: the names take the room of its longest name, the values that of the longest value its sliders can reach (never the one showing, so a slider does not move while it is dragged), and the sliders the rest. A region's two ends take their own room. What it does is behind a small (i) by its name, opened by a tap and closed by another, and in the name's hover title. Lighting, Levels, Color balance, and Hue and saturation have the title only, but for Hue and saturation's (i) while the selected colors differ, which lists their values. The value is typed into; it is dim at its default and bright once changed. The slider catches at the default, which a tick marks; a double tap goes back to it, and holding the name shows the picture with it. The Pull tools and the Export dialog's quality sliders are the same rows. Settings without a slider (a choice, a curve, a picture) keep their name over them, with the same (i) and a reset key. Names are written as words: `pitch_from` is Pitch from.

### 9.6 Zoom (Phase 4a, D-42)

The same gestures with a finger or the mouse:

- **Press and hold** the photo: the original, until released (as in Instagram). The `\` key too.
- **Double tap**, the **magnifier** (in the Source card's Libraries, 9.7) or **Z**: fit to 100% and back. Zoomed, the magnifier lights and the zoom shows above it.
- **Hold the magnifier** for a lens that stands on the photo and shows what is under it at 100% (twice the zoom once that is there). Drag it, or move it with the arrow keys; it stays where it is left and follows every change, and shows the original while the photo is held. A tap on the key, or Escape, puts it away; it steps aside while a mask, a pull, Collage or the crop screen has the fingers. Its sharp part is asked for after the stage's own renders and never cancels them.
- **A single tap:** full view and back (D-59).
- **Pinch** with two fingers, ctrl + wheel, or a trackpad pinch: zoom about the fingers or the pointer.
- **Zoomed in:** one finger, the middle mouse button or the wheel pans. Each edge of the picture can be dragged a little way into the stage, a quarter of the stage's side up to 160 px, so the photo's border can be worked on clear of the screen's edge and, on a phone, of the step panel, whose rounded top the stage stops above (Phil, 2026-11-25). The fit stays centered; the overpan grows in up to 1.5x.
- **While masking:** one finger works the tool; two fingers pinch and pan; the edit bar has a compare button (hold), since holding the photo paints (with the mask hidden, holding still compares).
- The status bar says exact once the sharp patch for the current recipe is on screen.
- **A picture keeps the shape it was rendered for** until the render of a new crop, turn or undo replaces it, and is never stretched into the new one. After Crop, the stage shows the crop screen's own picture, cut (and turned, if it was) by the page, until that render comes. Zoomed in, a sharp patch of the new shape that comes first is shown alone.
- **Around the view** (0.11.1, as photoRx 0.17.0's, on `rx-ui`'s tiles): once the sharp patch is on screen, the picture around it is made in the background, as map tiles 512 screen pixels square, one at a time, those on screen first and then nearest the middle, out to half a screen each side. After an edit they wait until it is 300 ms old. Tiles made stay under the patch (up to 48), so a pan shows them at once and asks only for the part of the screen still missing. An edit, a pan, a zoom or comparing stops them; an edit drops those made, while a zoom from 100% up keeps them. The first zoom is asked for as before.

- **The histogram** (as photoRx's): on a phone in a strip between the photo and the panel, on a desktop on top of the panel, where it folds away (remembered). It is counted in the page from the preview on screen, so it follows every change and asks the server for nothing. Colors, gray where all three meet; a tap shows brightness instead. The light at each end is lit while something is black (blue) or blown out (red), and pressed, marks where on the photo. It goes away in full view and while cropping, and its marks with it.

### 9.7 The Source card (0.10.1)

The setlist's settings for how the photo becomes sound, at the top of the jam panel under the heading **Source**. First **Crop**, a hardware key: the crop icon alone, which lights while the photo is cropped, turned or tilted; one press opens the crop frame. Then four tabs, **Work size**, **Layout**, **Encoding** and **Channels**, each showing its value (Full, BMP 8-bit, `s16le`, RGB); a tap opens that tab's controls under the row, a tap on the open tab closes them, and the card starts closed. In the crop frame (9.7.1), Reset then Crop removes the crop and the tilts; Reset undoes the turn too, at once, as Turn left and right work. **Turn left** and **Turn right** stand beside the modes: a quarter turn of the photo (`[frame] turns`, from photoRx), one undo step, which moves the crop, every mask and every pull with the photo so each still covers what it did; until the turned picture comes, the last one is drawn turned. The turn applies first, as the photo is read, so the crop, work size, jams and masks all work on the photo the right way up, and the bottom bar shows its size upright. A chosen ratio (Original, 1:1, 5:4, 16:9, either way round) lands on whole pixels, fitted or dragged by a corner, so 1:1 is square to the pixel. On a phone the crop screen fills the screen, over the jam panel and its grabber, and in a home-screen app its handles and buttons stay clear of the status bar and the home bar. The turn and the tilts belong to the photo, as the crop does: opening another photo drops them. Work size: Full, 4K, 2K, 1K. Layout: 5.1. Encoding in two rows: the size (**8-bit**, **16-bit**, **24-bit**, **Law**), then its one choice (**Unsigned** or **Signed**; **Little-endian** or **Big-endian**; **μ-law** or **A-law**), keeping its place in the row on a change of size, with a line on where the encoding comes from in audio. Channels: Mono, Stereo, RGB. Work size, Layout and Encoding have a More info. While smushed, Crop and Work size are fixed. Under the tabs, **Libraries**: Pictures and Sounds (8.3, 8.4) and the magnifier (9.6). With no photo open, only Layout, Encoding and Channels show.

Nothing in the card wraps, at any panel width: it is a size container, and its gaps, padding and type shrink with its width (`clamp()` on `cqi`); a value or a library's name that still cannot fit ends in an ellipsis (the keys in a track do not, since clipping would cut off their sides). On a phone and a desktop alike the panel's right margin is 24 px while the add tab is tucked, so the tab's chevron clears the cards, and 44 px beside the jams while it is out. The cards above the jams (Source, Pictures, Sounds) stand above the tab and keep their full width. As the panel is dragged down, the tab leaves when it comes within 24 px of them. Where a short screen or an open card brings them closer than that at rest, the tab stays, and those cards narrow only if more than its thin tip is beside them.

### 9.7.1 Straighten and perspective

The crop screen is `rx-ui`'s `CropScreen`, with three tabs: **Crop** (with the **Straighten** slider), **Perspective** (Vertical and Horizontal, and **Draw lines**) and **Canvas** (8.8). The arithmetic is photoRx's (`rx-develop`), so the same numbers give the same picture in both apps.

- **Photo | Result** holds for the crop and the tilts together. Of the *result*, the finished picture is tilted, then cropped, and the jams and masks never notice. Of the *photo*, it is tilted right after its quarter turns, and the crop, jams and masks work on the tilted photo.
- **The picture is always enlarged** to fill its frame, so no empty corners show, and its size stays the same.
- **Draw lines:** two or more lines drawn along what should be upright or level set the sliders. Upright lines leave Horizontal as it is, and level ones Vertical.
- **What is drawn on the photo moves with it** when a tilt of the photo changes: masks (the setlist's and groups' too), pulls and pieces, in the same undo step. A straighten keeps every shape exactly. Under perspective, strokes, paths, gradients and pins follow point by point; a rectangle becomes a path of its four corners; an ellipse, a brush's size and a feather take the nearest there is.
- **While a mask, a pull or a collage is worked on** with the result tilted, the stage shows the picture level, and without a crop of the result, since that is what they lie on.
- The page draws the tilt as the sliders move; the engine makes it on Crop. Crop (Done, on Canvas) is one undo step for the crop, the tilts and the canvas; Cancel drops them all. Locked while smushed, as the crop is.

### 9.8 Open's thumbnails (0.10.1)

Made as photoRx's grid makes its own, reading as little of each file as it can:

- **RAF, CR2 and DNG:** only the JPEG the camera (or converter) embedded. A RAF's place is in its header, a CR2's in its first directory; a DNG's previews are in its directories and SubIFDs, and the smallest JPEG at least 240 px on its long side is read. The thumbnail shows that preview, not glitchRx's own develop.
- **Projects (`.glrx`):** only the stored `preview.jpg`, found from the zip's directory.
- **Uncompressed TIFFs** (8- or 16-bit RGB or gray, in strips): no preview inside, so only the rows the thumbnail needs: up to four for each of the 480 it makes, averaged.
- **Everything else**, and any of these whose insides are not as expected (a compressed or tiled TIFF, a DNG with no JPEG preview), is read whole. A picture over the 200-megapixel limit gets no thumbnail, as it cannot be opened.

JPEGs are decoded at 1/2, 1/4 or 1/8 scale inside libjpeg-turbo, to 240 px. Thumbnails are kept in `~/.cache/glitchrx/thumbs` (under `$XDG_CACHE_HOME`), named by a hash of the path, size and modification time, and one not shown for 90 days is removed at startup. At most four are made at once, in the order asked. Open draws only the rows of its file grid in view, so rows scrolled past drop their requests and what is on screen comes first; a thumbnail's address carries the file's modification time, so the browser keeps it until the file changes.

### 9.9 Depth and windows

The Toolbox, Edit mode's bar, the group panel, the Shake row and the Done key are `rx-ui`'s components, shared with photoRx, which take the word "jam" from `web/src/lib/words.ts`. The look is the family's, from `rx-ui`'s `depth.css` (pinned to a tag); `web/src/depth-glitchrx.css` holds what only glitchRx needs. Every scrolling area in a window is a well: a darker floor, with the bars above and below it casting a shade over what scrolls. The jam panel is all one color, the well's floor, from its handle down (`.one-pane`), and what scrolls fades out under its handle and headers. Keys stand up from the surface they are on and go down when pressed, moved by transforms alone; fields, tracks and small screens (waveforms, the vocoder's two roles) are sunk; cards and lists are plates. A photo or a picture casts a shadow and is never shaded, and stands on a neutral gray, the same in every window size. An X is never outlined. The smush line stays a thin flat line; its handle is a key, green while held.

- **The name tab on a phone** (`PullTab.svelte`, as photoRx's) pulls down a short menu: Open, Setlists, light or dark theme, Settings, and the version. While a mask or a pull is drawn, Open and Setlists wait. Its arrow takes the tap or the pull; a tap outside or Escape closes it. Open, Setlists and Settings are in the bar only on wider screens.
- **A window that changes something** has an X at the left, its title, and a green key at the right (Save, Choose). X and Escape leave everything as it was.
- **A window with nothing to save** (Export, Setlists, Open) has only an X, at the right. The "already exists" window keeps its three buttons.
- **Settings** changes on Save: the library, export and Downloads folders. If saving fails the window stays open and says why. These act at once: the theme, Keep running, Open to other devices, the token, and the folders other devices may browse.
- **On a phone** the jam panel floats over the photo, which shows at its rounded corners.
- **Signing in** (with a token) sets a cookie that lasts a year. When the request came over HTTPS, as a proxy in front says in `X-Forwarded-Proto`, the cookies carry the `Secure` flag, and the token's is named `__Secure-...`: a browser lets no page over plain HTTP replace a Secure cookie, and the same host must still sign in at its LAN port. Over plain HTTP there is no flag.

### 9.10 The desktop app: one at a time

Started again while it runs (a `.glrx` double-clicked, or the launcher), the running app opens the file, comes forward, and the new copy quits (`second_start`, `tauri-plugin-single-instance`). A relative file is taken from the second start's own folder. "The same app" means the same settings folder: a copy with its own `$XDG_CONFIG_HOME` runs beside it.

### 9.11 Staying up, and the log

**A panic stops only what it was doing** (`panics.rs`). A request that panics answers 500 with nothing of what broke; the next is served. A lock held through a panic is recovered. A file that breaks its reader is logged and passed over: a thumbnail is missing, a setlist is listed without its photo, a kept picture or sound counts as missing.

**The log** (`logs.rs`) stays on this machine. `glitchrx serve` writes it to stderr (the journal, under Keep running); the desktop app also writes `glitchrx.YYYY-MM-DD.log` (UTC days, the last 7 kept, in a folder only its owner can open) in `~/.local/state/glitchrx` (`$XDG_STATE_HOME`), or `~/Library/Logs/glitchRx` on macOS.

- **Error:** a panic and where, an answer of 500 or over. **Warn:** a file that could not be opened and why, a sign-in with a wrong token and its address, settings that could not be read. **Info:** the start (version, address, library, cache, whether there is a token), every request (method, path, status, milliseconds, why it failed), each photo opened, each render and export with its size, jams and time. **Debug:** thumbnails made or kept, the paths opened, each jam's time (also with `GLITCHRX_TIMINGS=1`).
- **`GLITCHRX_LOG`** sets how much: a level (`debug`, `warn`, `off`) for glitchRx's own crates, or `RUST_LOG`'s syntax for a part (`glitchrx_serve::requests=warn`). Libraries only warn.
- **Never logged:** the token, cookies, a URL's query string, a download link's id, a photo's contents. File and folder names are.
- The banner with the addresses, for a person at a terminal, stays plain text.

### 9.12 The bottom bar

One line: the file's name, the photo's size (and the canvas's where a crop or work size makes it differ), format and raw size, the last render's time, and the version at the right end. A phone shows the name, the time and the version only. A name too long gives way in its middle, so its ending shows. An error or a notice takes the facts' place.

**It opens** by the chevron, a tap anywhere on it, or I, to what the last render did; I, the chevron or Escape closes it, and so do full view and cropping. As photoRx's, a drawer whose front is the bar's own line, starting exactly on the closed bar and rising in 300 ms (375 ms on a desktop), with the bar's surface, square corners and no handle. **On a desktop it is as wide as the window,** its contents side by side (two by two in a narrow window), and the photo moves up to stay whole over it. Unlike photoRx's it takes only part of the room until the user makes it taller or shorter: two fifths on a desktop, never the last 240 px over it, and on a phone less, so the add tab's plus still shows. It is sized by dragging its line (or with the arrow keys on the line's grip); the height is kept on the device, for a phone and a desktop apart. A tap on the line still closes it, and so does dragging it all the way down. It scrolls, so the jams above can be worked while their times show. A phone's photo does not move. The jam list ends at the bar and scrolls to its last jam. The add tab stays where it is and the bar slides over it; what still shows of it works, so a shorter bar leaves the plus in reach, and its palette opens over the bar. The chevron is at the left end, and the opened bar's line says what the closed one does. With the add tab's palette or a dialog up, I does nothing.

**What it shows:**

- The last render's time, exact or approximate, and how many jams ran.
- A row for each jam that is on, with its number in the list: its time and a bar, the slowest in green (when more than one ran), or `kept` for one whose picture was still in the cache. A group's blend counts in its last jam. Smushed jams are one row, not run. "The rest" is the total less the jams: fitting, encoding and any wait.
- Stopped at its time limit (9.2): when, which jam it was in, and which it did not reach.
- A remembered picture says so, with the times from when it was made.
- **Signal:** how one jam turned the picture's bytes into sound and back, from the render on screen: the format it read them in and how many samples, then a short stretch of the stream, one sample to a column: the bytes read, the samples they are, the samples after the effect, and the bytes written, with a wave of the first channel before (grey) and after (green). The wave is of real samples across the middle half of the row they are in, the same part of the photo at any size: every sample in a small preview, one in so many at full size, which its line says. Its axis fits the wave, and moves only when the wave no longer fits it or fills less than about half. While the next bytes are on their way, or when the jam was kept, the last ones stay, so nothing below moves. The bytes are from the middle of the middle hit, at the first change within 4 KB, before any opacity or mask. It shows the jam being edited; tapping a jam's row picks another. A pixel jam shows its R, G, B bytes only; a pull or a 16-bit photo step has no stream to show.
- **Memory:** the whole server's (on Linux), the photo decoded, the previews kept by jam, the full-size pictures, and the finished pictures the browser keeps.
- **Log:** its last 8 lines, without the routine requests, runs of the same line folded into one (`rendered preview x6, 10-21 ms`). As in the log itself, file and folder names are there and secrets are not. The signal and the log stand in wells, in the monospace.
- The photo, file, color profile and work size, and how long the last approximate render took ("While you drag").

Only measured numbers. The server sends them with each preview, stopped ones too: `X-Render-Ms`, and `X-Jams: 3/5 412.0,1204.3` (jams kept, jams in all, then the ms of each that ran). `X-Render-Id` numbers a render, and `GET /api/machine?doc=&render=` gives its jams' bytes (the last 8 renders' are kept), the memory and the log's last lines; the page asks only while the bar is open, one request at a time.

## 10. Testing and quality

### 10.1 Gate

`just check` (`scripts/check.sh`): `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, plus `svelte-check` and `vitest` when `web/node_modules` exists.

### 10.2 Required tests

- **Per-effect unit tests** on small sample buffers, including clipping at the range edges.
- **Encodings:** round trip bytes -> samples -> bytes is the identity for every encoding (no effect applied); U-law and A-law match the G.711 tables.
- **Length and dimensions** never change.
- **Window confinement:** an effect writes only inside its windows.
- **Determinism:** golden BLAKE3 hashes of decode-then-bend for fixed seeds, every effect and encoding, via insta.
- **Decoders:** every fixture decodes; orientation 1-8 fixtures come out upright; malformed files are errors, never panics.
- **Preview fidelity:** scaled preview vs. downscaled export, mean difference under a threshold for each effect at defaults.
- **File safety and naming:** unchanged from v0.2.
- **API tests** (serve): preview, export in each format, cancellation.

### 10.3 Fixtures

Procedural, CC0, committed: JPEG (4:2:0, 4:4:4, grayscale, progressive, CMYK, EXIF orientation 1-8, ICC profile), PNG (8- and 16-bit, alpha, palette), TIFF (uncompressed, LZW, 16-bit).

### 10.4 Contact sheets

`tools/contact-sheet` sweeps one parameter or encoding per sheet. Claude reads them to tune and shows Phil the ones where the choice is his.

### 10.5 The release check

`just package-check` builds and tests `HEAD` as the package does: a clean `git archive`, then the PKGBUILD's own `prepare`, `build` and `check`. Run before tagging, and by CI on every push to `main`.

### 10.6 Fuzzing

`just fuzz TARGET [MINUTES]` feeds a reader mangled files on one core at the lowest priority (nightly Rust and `cargo-fuzz`): `decode` (JPEG, PNG, TIFF, BMP), `peek` (the thumbnails' partial readers), `project` (`.glrx`) and `setlist`. Raws are photoRx's `raw` target's. An input that finds something becomes a test in the normal suite. In the fuzzer's build the size limit is 2 megapixels, not 200.

## 11. Invariants

- **Inputs are never written**, even with `--force`; outputs are never overwritten without `--force` or, in the GUI, an explicit Replace (D-93). The one exception is a project file (`.glrx`), a working file that may be saved over after a confirmation or with `--force` (D-63); the photo inside it is never changed except for removing its location.
- **Dimensions are preserved:** effects never change the raster's length, and write only inside their windows. A mask or opacity only softens a step's own change.
- **Determinism:** same input, recipe and seed give the same output bytes on every supported platform (D-25).
- **No network calls** at runtime.

Dropped: header-safe (no compressed data is edited) and exact reversibility (D-24).
