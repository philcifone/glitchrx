# Handoff: what glitchRx needs from photoRx's RAW and DNG work

For the photoRx session that plans photoRx 0.7.0 ("RAW and DNG", photoRx
SPEC 15.9, D-47, D-48). Written by the glitchRx session after glitchRx
0.6.0 (16-bit pictures), 2026-12-04. photoRx owns the design: under D-48
RAW decoding and the DNG writer are one shared crate in photoRx's
workspace, depending on neither app, and glitchRx takes it up in a
release of its own (glitchRx 0.7.0, "RAW and DNG"). This says what
glitchRx will depend on, so the choices made there work for both.

Phil's goal, in his words: "I want to be able to edit .cr2s and .rafs and
.dngs and also export .dngs", in both apps.

## How glitchRx reads and writes pictures (0.6.0)

- `codec::decode(bytes)` sniffs the format from its first bytes (JPEG,
  PNG, TIFF) and returns an `Image`: `raster` (8-bit RGB, always),
  `wide: Option<Raster16>` (the full 16 bits of a 16-bit TIFF or PNG),
  `icc`, `format` and the EXIF `orientation` it applied. The picture is
  always upright.
- `codec::decode_scaled(bytes, max)` makes the file browser's 240 px
  thumbnails; it shrinks while decoding where the format allows.
- A picture over `MAX_PIXELS` (200 MP) is refused from its header's size,
  before decoding. Uploads are capped at 256 MB.
- `Raster16` is native `u16` samples, R, G, B interleaved, pixels left to
  right, rows top to bottom, no padding; `Raster::from_samples(w, h,
  samples)` wraps a `Vec<u16>` without copying. A photo with `wide` runs
  at 16 bits (`Recipe::depth`, D-97); the glitches work on an 8-bit view
  of it and look as they always did.
- A project (`.glrx`) carries the original file's bytes untouched (only
  its location removed), so a project of a RAW carries the RAW.
- glitchRx's invariants: the same input, setlist and seed give the same
  bytes on every machine (D-25, enforced by golden hashes, decoding
  included); effect math uses basic float operations only, with its own
  `dsp::exp` and `dsp::pow` instead of the platform's; no network calls;
  GPL-3.0.

## What glitchRx needs, in order of importance

1. **A developed picture at 16 bits.** One call, file bytes in, upright
   RGB out: width, height and a `Vec<u16>` in the layout above, so
   glitchRx wraps it as its `wide` picture with no copy and no
   conversion. Recommended: sRGB primaries and the sRGB curve by
   default, so a RAW drops in exactly like a 16-bit TIFF exported from
   Lightroom. If photoRx works in a wider space, say which, and hand back
   an ICC profile glitchRx can carry into its exports. glitchRx makes the
   8-bit `raster` from it itself.
2. **Development settings, stated and recordable.** Which settings shape
   the picture (white balance as shot or chosen, exposure, highlight
   recovery, the demosaic method), their defaults, and how a setlist or
   project records them, so a RAW renders the same next time.
   glitchRx copies whatever photoRx decides (as it did photoRx's `owner`
   steps); a `[develop]` table beside `[crop]` is one option. glitchRx
   will start with "as shot" and no controls unless Phil asks.
3. **Reproducibility, said plainly.** Does the decoder give the same
   bytes on x86 and ARM, Linux and macOS? `rawler` works in `f32`, and
   any `powf`, `exp` or SIMD path can differ by platform. Two acceptable
   answers: (a) development made deterministic (basic operations, the
   crate's own `pow`), with golden hashes on RAW fixtures; or (b)
   determinism starts after development, the decoder's version pinned
   and recorded, and RAW golden hashes kept per platform. (a) is better
   if it is cheap; report which, and what it costs.
4. **Header and preview without a full decode.** The size and
   orientation from the header (for the `MAX_PIXELS` check and the file
   browser), and the embedded JPEG preview (for thumbnails, as photoRx
   already shows it), each in milliseconds.
5. **Speed and memory, measured.** A 26 MP X-Trans RAF from the X100V
   and a CR2, on Phil's server: decode time and peak memory. glitchRx
   holds a 16-bit photo twice (8 and 16 bits, 216 MB at 24 MP) plus its
   caches, and prod runs under `MemoryMax=3G`.
6. **Fixtures anyone can use.** A few small RAW files (an X-Trans RAF, a
   CR2 and a DNG) whose licenses allow committing them, such as CC0 files
   from raw.pixls.us. Phil's own photos are never fixtures.
7. **One DNG writer, two uses.**
   - photoRx's: a RAF or CR2's sensor data rewritten as a raw DNG (the
     mosaic kept), as `dnglab` does.
   - glitchRx's: a finished 16-bit render as a **linear DNG**
     (`LinearRaw`, the sRGB curve taken off, a color matrix for sRGB D65,
     neutral white balance; see glitchRx's roadmap, "DNG export"). It
     needs a call like `write_linear(width, height, &[u16], metadata)`.
   Both checked with Adobe's DNG validator and in Lightroom. glitchRx
   needs only the linear kind, plus reading DNGs through the decoder.
8. **Licenses listed.** `rawler` is LGPL-2.1, which GPL-3.0 allows; the
   crate's license and its dependencies' go in both apps' credits.
9. **A pin like the others.** glitchRx pins the crate at a photoRx tag
   with no default features it does not need, and reads a plain list of
   breaking changes in photoRx's CHANGELOG when it moves the pin.

## What glitchRx does itself, in its 0.7.0

- Accepts RAF, CR2 and DNG wherever it opens pictures: `codec::decode`
  (sniffed, never trusted from the extension), the file browser,
  uploads, the desktop app's dialogs and the CLI.
- A RAW is always 16-bit: its setlists get `depth = 16` (D-97).
- DNG as an export format beside TIFF, PNG, JPEG, WebP and AVIF, in the
  app and the CLI.
- Any develop controls, and every name and piece of wording: Phil's
  calls, through an options round.

## What not to do

- Do not change glitchRx's code; it takes up the crate in its own
  release.
- Do not make the crate depend on `glitchrx-core`: plain `Vec<u16>` and
  numbers at its edges keep it neutral, as D-48 says.
- Do not block on glitchRx: it is ready. 0.6.0's 16-bit pipeline is
  what a developed RAW goes into.

## After photoRx tags its release

Back in glitchRx: pin the crate, then plan glitchRx 0.7.0 (RAW and DNG)
from this brief and photoRx's answers, starting with an options round
for anything Phil sees.
