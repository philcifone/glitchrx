# Brief: RAW and DNG (glitchRx 0.7.0)

Written 2026-12-04, after photoRx tagged v0.7.0 with the shared crate
`rx-raw`. **Decided** (Phil, 2026-12-05, SPEC D-98): every
recommendation below, 1 A, 2 A, 3 B, 4 A.

Sources: glitchRx's own needs (`docs/briefs/photorx-raw.md`), photoRx's
brief and its note to glitchRx (`~/coding/photoraxia/docs/briefs/raw-and-dng.md`,
"As built"), `crates/rx-raw/README.md`, photoRx's CHANGELOG ("For code
using rx-raw") and photoRx's decisions D-60 to D-63.

**Size:** big feature (a new kind of input, a new export format, a
setlist and project format change). Smaller than photoRx's half: the
decoding, developing and DNG writing are done and tested in rx-raw.
Roughly 0.6.0's size if the answer to question 1 is A, a slice or two
more if it is B.

**Problem.** glitchRx opens JPEG, PNG and TIFF only. Phil's library is
mostly X100V RAFs and Canon 6D CR2s. Today glitchRx refuses them (checked
on photoRx's three public test raws: "not a JPEG, PNG or TIFF file" for
the RAF, a TIFF error for the CR2 and the DNG), so a raw has to go
through another app first. And there is no way to hand a glitch to
Lightroom or darktable at full quality.

**Moment of use.** At the desk or on the phone over WireGuard: open a
RAF from the file browser, glitch it, export it. Now and then, export
the result as DNG to finish in Lightroom.

**Done looks like.**

- A RAF, CR2 or DNG opens wherever a photo opens (file browser, upload,
  the desktop app's dialogs, the CLI), developed by rx-raw at full size
  and 16 bits, and runs through 0.6.0's 16-bit pipeline (D-97).
- DNG is an export format in the app and the CLI.
- A raw developed in glitchRx looks exactly as the same raw does in
  photoRx with the same settings.

**Must keep.** Inputs never written. Same bytes everywhere (D-25), raws
included. No network at runtime. Every 8-bit and 16-bit golden hash
unchanged. Projects remove the location (D-63; photoRx changed its own
rule, glitchRx keeps its). Memory well under prod's `MemoryMax=3G`.
photoRx's code untouched.

**Out of scope.** Opening `.phrx` projects: never, since each app opens only its own files (photoRx D-65). Cameras
beyond what rawler reads (CR3, NEF and ARW may just work; not promised).
Lens correction, noise reduction, camera profiles, film-simulation
look-alikes. Editing the mosaic itself (a glitch on the sensor data:
tempting, see "Later").

**Reversible?** Partly not: the `[develop]` table in setlists (its shape
is rx-raw's, shared with photoRx), a new setlist version, a new project
version for raw originals, `.dng` as a CLI output. Everything on screen
stays cheap to change.

## What rx-raw gives (photoRx's answers to the nine points)

| glitchRx asked | rx-raw 0.7.0 |
|---|---|
| 1. 16-bit RGB in the `Raster16` layout | `develop(bytes, &Develop) -> Picture { width, height, samples: Vec<u16> }`, upright sRGB, taken by `Raster::from_samples` with no copy. No ICC needed. |
| 2. Settings, recordable | `Develop` is a `[develop]` table (serde, unknown fields refused, zeros left out): `version`, `temperature`, `tint`, `exposure`, `highlights`, `shadows`. Empty means "as shot". |
| 3. Same bytes everywhere | Option (a): deterministic developing (`+ - * /`, own `pow`, no fused multiply-add), golden hashes, rawler pinned `=0.8.0`. Checked on x86-64 only, not ARM. |
| 4. Header and preview | `probe(bytes)` (size, camera, orientation, about 40 ms) and `preview(bytes)` (the embedded JPEG, about 50 ms). |
| 5. Speed and memory | Decode and demosaic of a 26 MP X-Trans RAF: 1.3 s on 16 threads, 2.8 s on 4, about 10 s on 1; a CR2 much quicker. Peak about 0.9 GB while decoding. Prod's figures not yet measured. |
| 6. Fixtures | `just fixtures` downloads three CC0 raws from raw.pixls.us (X100V RAF, 6D CR2, Pixel 3a DNG) by URL and checksum; tests say "skipped" without them. |
| 7. DNG writer | `dng::from_raw(bytes, name, software)` (a raw DNG, mosaic kept) and `dng::linear(&Picture, Option<&[u8]>, software)` (a linear DNG; the second argument copies the source raw's camera, lens, date and location). Checked in darktable; not yet in Lightroom. |
| 8. Licenses | rx-raw GPL-3.0-or-later; rawler LGPL-2.1; about 100 more crates under Apache-2.0, MIT, BSD-3-Clause, Zlib, Unicode-3.0. |
| 9. A pin | `rx-raw = { git = "https://github.com/philcifone/photorx.git", tag = "v0.7.0" }`; breaking changes under "For code using rx-raw". |

Also from photoRx: rawler misplaces the color pattern of X-Trans DNGs and
panics on JPEG XL ProRAW; rx-raw corrects the first and turns the second
into an error. rx-raw develops its own linear DNGs with no look, so a
glitchRx DNG reopened in either app comes back as it went out.

## How it runs (technical; my call unless you object)

- **The pin.** rx-raw at photoRx's `v0.7.0` tag, in glitchrx-core (the
  CLI, server and desktop app all decode through `codec`). Always built,
  no feature switch.
- **Sniffing.** `codec::decode` recognizes a RAF by its first bytes
  (`FUJIFILMCCD-RAW`), and a CR2 or DNG among TIFF files (a CR2 marks
  itself after the header, a DNG carries a `DNGVersion` tag), before the
  ordinary TIFF reader sees them. Never by extension.
- **Decoding.** A raw becomes an `Image` with `wide` set (the developed
  16 bits) and `raster` its 8-bit view, as a 16-bit TIFF does today. The
  setlist says `depth = 16` (D-97). `MAX_PIXELS` is checked from
  `probe` before anything is decoded.
- **The `[develop]` table** is rx-raw's `Develop`, written beside
  `[crop]` only when the photo is a raw, so a setlist moves between the
  two apps unchanged. A setlist that has one is written at a new setlist
  version, so glitchRx 0.6.0 refuses it with its "newer setlist" message
  instead of quietly ignoring the table. A newer developing `version` is
  refused by rx-raw's own message.
- **One raw decode at a time,** queued in the server, so two tabs never
  peak at 1.8 GB together. A 26 MP raw then holds about 235 MB (16 and
  8 bits), as a 16-bit TIFF of that size does. If question 1 is B, the
  decoded sensor data (156 MB) is kept too, for the two most recent raws,
  so a slider re-develops in milliseconds, as photoRx does.
- **The file browser** lists `.raf`, `.cr2` and `.dng` (the desktop
  dialogs too) and makes their thumbnails from the embedded JPEG through
  `preview`, never by developing. A DNG with no usable preview (a phone's
  may hold a tiny one) is developed small.
- **While a raw develops** (a second or two here, perhaps 5 to 10 s on
  prod), the app shows its usual loading state. It does not show the
  camera's embedded JPEG first: glitches on that would jump when the
  developed picture replaced it.
- **Projects** carry a raw original byte for byte, location removed:
  CR2 and DNG are TIFF inside, which `meta::remove_location` already
  handles in place; a RAF's location sits in its embedded JPEG's EXIF
  and is cleared in place the same way. Slice 3 proves it on all three
  fixtures. A project holding a raw is written as a new project version,
  so glitchRx 0.6.0 refuses it with its newer-project message.
- **Tests.** glitchRx gets its own `just fixtures` (the same three files,
  URLs and checksums as photoRx's), golden hashes of the developed
  fixtures and of a jam on each, and skips without them. A tiny DNG made
  by `dng::linear` is enough for the tests that need no camera.
- **Credits.** The README gains a short third-party section naming rawler
  (LGPL-2.1) and how to list the rest; the same note on the site's
  docs page.

## Questions for Phil

### 1. Raw settings in glitchRx

photoRx has a Raw card and a Raw screen (its D-62): five ruler dials
(Temperature, Tint, Exposure, Highlights, Shadows) and a gray-point
loupe, working on the sensor data before it clips.

- **A. None on screen in 0.7.0.** A raw opens as shot, with photoRx's
  default look. A `[develop]` table that arrives in a setlist (made in
  photoRx, or by hand for the CLI) is honored and kept, and the status
  bar names it ("Raw: 4800 K, +0.7 EV"), but the app has no controls for
  it. glitchRx's own Levels, Curves and Balance already run at 16 bits
  on the developed picture.
- **B. Copy photoRx's Raw card and screen** into glitchRx, as glitchRx
  copied photoRx's steps before. The family looks the same, and blown
  skies come back in glitchRx too. Costs a slice or two, plus a layout
  round: photoRx put the Raw card where glitchRx keeps its Encoding card,
  so glitchRx needs its own spot.
- **C. A few plain sliders** (Exposure, Highlights) in a small card of
  glitchRx's own. Cheaper than B, but a third way of doing the same thing
  in the family.

**Recommendation: A** now, B as a 0.7.x release if you miss it. glitchRx
is for glitching; developing a raw well is photoRx's job, and the two
apps share the setlist, so a raw developed in photoRx renders the same
here. A keeps 0.7.0 small and the door to B open (the table is already
in the format). Choose B if you expect to start raws in glitchRx rather
than in photoRx.

### 2. Which kind of DNG an export writes

- **A. photoRx's rule (its D-63).** A photo left as it is (no jams, no
  crop, raw as shot) goes out as a raw DNG: the RAF's or CR2's sensor
  data, lossless; an untouched DNG goes out as its own bytes. Anything
  else is a linear DNG of the finished picture at 16 bits. One meaning in
  both apps: "DNG" is always the picture as you see it, in a form
  another editor can develop further.
- **B. Always a linear DNG,** the render, even of an untouched raw. One
  code path; an untouched raw loses its sensor latitude in a format
  that suggests it has it.

**Recommendation: A.** It is the same rule as photoRx, and rx-raw does
both kinds. Also recommended: DNG offered for every photo, an 8-bit one
widened to 16 bits (as photoRx does), with an Export note on size, since
a 26 MP linear DNG is about 125 MB (16-bit noise does not compress).

### 3. What a DNG export carries

glitchRx's exports carry no camera metadata today: the pictures only,
plus their color profile. A DNG is the one format where Lightroom uses
it (date for sorting, camera and lens for search).

- **A. Nothing,** as every other glitchRx export.
- **B. The camera, lens and date, no location:** rx-raw copies the
  source raw's metadata, then glitchRx empties the location as its
  projects do (a DNG is TIFF inside).
- **C. Everything, location included,** as photoRx now does (its D-60).

**Recommendation: B.** The date and camera help in Lightroom; the
location stays out, as in everything else glitchRx writes, since glitches
tend to end up posted. A raw DNG (question 2, A) gets the same treatment.

### 4. RAF + JPEG pairs in the file browser

The X100V shoots RAF and JPEG together, so a folder shows each photo
twice, with near-identical thumbnails (the RAF's is its embedded JPEG).

- **A. Both shown, a raw labeled** with a small RAF, CR2 or DNG tag on
  its thumbnail, as photoRx labels DNG and PHRX in its grid.
- **B. Paired:** one tile per photo, opening the raw; the JPEG only by
  name. Tidier, but hides a file and adds a rule to learn.
- **C. Both shown, no label;** the file name says which.

**Recommendation: A.** The cheapest that removes the guesswork, and it
reuses photoRx's labels. The tag's look and wording are yours.

## States

- Loading: a raw takes seconds the first time; the usual loading state
  (no camera JPEG first, see above).
- Error: an unreadable raw or an unsupported camera says so in a
  sentence (rx-raw's message, for example a JPEG XL ProRAW).
- Big files: uploads stay capped at 256 MB (raws are 20 to 50 MB); a
  linear DNG download is about 125 MB at 26 MP.
- Phone: nothing new on screen if question 1 is A, beyond the browser's
  tag and the DNG choice in Export.

## Slices

1. **Opening raws in the core and CLI.** The pin, sniffing, decoding,
   `MAX_PIXELS` through `probe`, `--info` naming the camera, fixtures,
   golden hashes, timings and peak memory here; Phil runs one timing on
   prod (one command, given then).
2. **Raws in the app.** File browser (thumbnails, question 4), uploads,
   desktop dialogs, the decode queue, `depth = 16`, the `[develop]`
   table (question 1).
3. **Projects of raws.** Location removed in place from RAF, CR2 and DNG;
   the new project version.
4. **DNG export,** app and CLI (questions 2 and 3), checked in darktable
   here; one file checked in Lightroom by Phil.
5. **Docs and release:** SPEC decisions, VOCAB, CHANGELOG, README and
   site (formats, credits), roadmap.

## Risks

- **Prod speed.** An X-Trans develop could take 5 to 10 s on prod's
  cores. Paid once per photo per session; slice 1 measures it.
- **ARM.** Same bytes everywhere is checked on x86-64 only. The desktop
  app on an Apple Silicon Mac would be the first ARM run; until it is
  checked, the raw golden hashes hold on x86-64.
- **Build time.** rawler brings about 100 crates; `just build-all` on prod
  gets slower the first time, and `cargo audit` covers them.
- **A shared name.** rx-raw marks every linear DNG with the camera name
  "photoRx linear sRGB" (that is how both apps recognize their own), so a
  glitchRx DNG carries photoRx's name in that one field, next to
  "glitchRx 0.7.0" as its software. Renaming it is a photoRx change; say
  if it bothers you.

## Later

- photoRx's Raw card and screen in glitchRx, if question 1 is A now.
- Glitching the sensor data itself, before demosaicing: a new kind of
  databending only raws allow. Needs its own brief and a look at
  rx-raw's API (the mosaic is not exposed today).
- Opening `.phrx` projects (photoRx's own steps): dropped, each app opens only its own files (photoRx D-65).

## The note to photoRx (filled in at release)

- **The loading screen** (Phil, 2026-12-05: "I may want to replicate the
  loading screen on photoRx"): while a photo opens, glitchRx shows a
  spinner over the stage with "Opening NAME" beneath it
  (`web/src/components/Preview.svelte`, the `app.working` state set by
  `opening()` in `web/src/lib/app.svelte.ts`). A raw keeps it up for the
  seconds its developing takes. photoRx may copy it; Phil's call there.
- **Pinning glitchrx-core 0.7.0:** keep `default-features = false`. The
  new `raw` feature (on by default) pulls rx-raw from photoRx's git tag,
  which would be a second copy beside photoRx's own path crate. Without
  it, glitchrx-core's `Recipe` has no `develop` field, so photoRx's own
  `[develop]` handling stays as it is.
- **Raw DNGs are not byte-stable:** rawler's converter writes the time of
  conversion into `DateTime`. glitchRx blanks it (`meta::blank_write_time`)
  for its same-bytes rule; photoRx may want the same, or not.
- **Debug builds:** glitchRx copied photoRx's `overflow-checks = false`
  profile for rawler; without it, X-Trans demosaicing panics in tests.
