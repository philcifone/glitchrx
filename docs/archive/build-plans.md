# glitchRx: build plans (archive)

The plans each phase and release was built from, phases 1 to 8 and releases 0.4.1 to 0.7.0, moved out of `SPEC.md` section 10 on 2026-12-09. History only: what shipped is in `CHANGELOG.md`, how it behaves now is in `SPEC.md`.


### Phase 1: CLI, JPEG byte effects (done, archived)

Built and tested on `phase-1-cli`; the byte engine is now at `archive/jpeg-bytes` (D-22).

### Phase 2: web GUI and pixel engine (branch `phase-2-gui`)

- **2a `glitchrx serve`:** done (D-16..D-21).
- **2b Pixel core.** Raster, decoders (JPEG with orientation, PNG, TIFF), encoders, sample encodings, the f64 effect framework, the first-batch effects, recipe v2, CLI changes, removal of the JPEG byte engine. Tests per section 11.
- **2c GUI on the pixel core.** Section 9.1 and 9.2: scaled previews, cancellation, budget, TIFF export.
- **2d Second-batch effects.** Phaser, wahwah, distort, speed, with contact sheets (D-33). Tuning defaults against `samples/examples/` with Phil is postponed (Phil, 2026-11-22).
- **2d' PWA pass.** App icon, home-screen install, name and splash, so the GUI feels like an app on iOS.
- **2e Tauri wrapper.** Linux done (D-35); macOS (Apple Silicon) later, steps in `docs/macos.md`. Reuses the PWA icon.

### Phase 3: depth (branch `phase-3-depth`)

- **Done:** pixel sorting (D-36), masks and opacity (D-37, D-38), presets (D-39); after Phil's first hands-on round: editable mask components with handles and pins, per-component opacity and feather, multi-select and copy / cut / paste (D-37), previews that settle to exact (D-40), the new-photo choice (D-41), the step card's seed row and action row (9.5), new icons.

### Phase 4: tools (planned with Phil, 2026-11-22; starts on his go-ahead)

- **4a Zoom and pan (done, D-42, 9.6).** Pinch to zoom anywhere, on the phone and the desktop (wheel or trackpad). Press and hold the photo to see the original, as in Instagram; a magnifier button takes the place of "Hold for original". Zoomed in, one finger pans. While masking, one finger works the tool and two fingers pinch and pan, and the zoom stays put between strokes (as in Procreate and Lightroom mobile); the edit bar gets a compare button, since holding the photo there paints. A zoomed view asks the server for just the visible region, so it stays sharp, and settles to exact like the full view. Exact renders also start reusing cached full-resolution steps (today a change to the last step re-runs them all).
- **4b Geometric masks (done, D-43).** A rectangle (corner handles to resize, a handle to rotate, drag inside to move) and a pen tool for polygons: tap to place corners, tap the first to close, drag while placing to bend a side into a curve; points stay editable. Both are components like the others (mode, opacity, feather). Coverage is computed exactly, anti-aliased, with basic f64 operations, so they replay byte for byte (D-25).
- **4c Library, export folder, Save As (done, D-45).** A Settings sheet: a library folder (what Open browses) and an export folder, picked with a folder browser limited to the home directory and saved in `~/.config/glitchrx/config.toml`; `--root` still overrides. The new-photo choice moves there. Export gains Save As (folder, name, format) beside "next to original" and "download to this device".
- **4d Export formats (done, D-44).** WebP (lossy with quality, or lossless; libwebp) and AVIF (quality and speed; a pure-Rust encoder). Same input and settings give the same file. Lossy compression smooths fine glitch texture, which the dialog says.
- **4e Preset groups (done, D-46).** Steps added from a preset form a labelled group in the stack ("From preset: NAME", a divider). Editing one marks the group modified, with Revert (back to the preset's settings) and Update preset. The group moves as a block. Chosen over locking (copies need no lock: the preset file only changes on Update).

### Phase 5: craft (planned with Phil, 2026-11-23, from his first notes on Phase 4)

- **5a Edit mode (done, D-47).** Select, remove, duplicate and drag steps, one line each.
- **5b Work size (done, D-48).** A segmented control under the photo (Full, 4K, 2K, 1K): the recipe runs at that size for the preview and the export, so small sizes are instant and exact, and the glitch texture is coarser. Export at the work size, or scaled back up with hard pixel edges. Saved in the recipe, so the CLI replays it. Replaces Phil's idea of preview-resolution buttons (the preview already settles to exact, D-40); it was parked as the recipe work size.
- **5c Adjustments (done, D-49).** A fourth effect group, as ordinary steps with masks and opacity: curves (all channels, or R, G, B), levels (black, white, gamma), hue / saturation / lightness (whole image), color balance (shadows, midtones, highlights). Deterministic like every effect (D-25).
- **5d Crop (done, D-50).** Not a step (steps keep the size; masks, placement and seeds depend on it): a crop at the top of the recipe, applied before every step. Free, or original, 1:1, 4:5, 16:9.
- **5e Picking up old edits (done, D-51).** Load recipe can browse the server's library; opening an original offers to continue from a recipe saved beside it.

### Phase 6: refinements (planned with Phil, 2026-11-23, from his notes on Phase 5)

- **6a Masks stay on the photo through a crop (done, D-52).** Masks are shares of the whole photo; the core moves them onto the cropped canvas to render.
- **6b Curves editor (done, D-53).** A visual grid (quarters, and fainter eighths; nothing snaps), and a histogram of the picture as it reaches the step.
- **6c Color ranges for hsl (done, D-54).** One range per step (all, reds, yellows, greens, cyans, blues, magentas), with a soft edge between colors.

Also from Phil's notes: step cards keep their collapsed state through Edit mode (fixed on `phase-5`).

Then, from his notes on Phase 6: sliders mark their default and reset with a double tap (D-55), every effect starts on the whole picture with a Bands switch (D-56), and hsl's color ranges became color dots, several at once (D-57).

And from his notes of 2026-11-24: adjustments start neutral (D-58); whole-number sliders spanning up to 360 (tone values, degrees) are linear, since a log scale made levels' output black jump; the curves grid uses the dim text color so it shows in dark mode; a parameter's help line shows in full after a tap; full view (D-59), entered with a tap on the photo, with the grabber left to pull the panel back; the photo toolbox (D-62); folders listed as a plain list with `..` for the folder above; the levels editor (D-60); and remembered pictures for switching steps (D-61).

### Phase 7: project files (done, D-63; branch `phase-7-projects`)

Section 8.1. Each part ends green and usable:

- **7a Format in the core (done).** Read and write `.glrx` (the `zip` crate, deflate only, no other features), the manifest, the safety rules, location removal, tests: round trip, the same raster after location removal, a refused unknown version, refused zip slip and oversized entries, a fixture `.glrx` committed to `tests/fixtures`.
- **7b CLI (done).** Render a `.glrx`, write one with `--project`, `--info`. Outputs are never overwritten without `--force`.
- **7c Server and GUI (done).** The server keeps opened photos' file bytes; new endpoints to make a project from the open photo (download, or save to a folder) and to open one (upload, or from the library); the export sheet's two choices; Open accepts `.glrx`, with thumbnails, and a project can be saved over after a confirmation in the library. To check on Phil's iPhone: that Safari's file picker offers `.glrx` files (it greys out types it does not recognise unless the page asks for them) and that a downloaded `.glrx` lands in Files.
- **7d Desktop (done for Linux).** The file type registered for Linux (installer and bundle) and a double click opens it; macOS with `docs/macos.md`.

Phil's answers (2026-11-24): the extension is `.glrx`; a project can be saved over; location is removed; the thumbnail is a JPEG.

Effort: about Phase 5's size; most of it is 7c.

### Phase 8: pull, and New folder (planned with Phil, 2026-11-24; branch `phase-8-pull`)

Section 8.2. Each part ends green and usable:

- **8a The effect in the core (done).** The displacement map, both samplings, the strokes in the recipe (version 5), mapping onto a cropped or shrunk canvas, golden hashes, a test that a preview and an export agree closely, a contact sheet at a few sizes and strengths.
- **8b Pull mode in the GUI** (done; first cut, waiting for Phil to try it). The edit bar and tool bar, pulling with a live preview, undo per stroke, the step card's count and Clear, `[` and `]` on a desktop. The brush settings (size, strength) are per device, like the mask brush, and sit in the pull step's card, under the photo on a phone. While a stroke is drawn it is in the recipe uncommitted (sent at most once a frame), so the preview follows the finger; a tap that does not move adds nothing.
- **8f One list, brushes, a steady card (done, D-68).** From Phil's use of pins: strokes and pins in one list in the order made (recipe version 7, version 6 loading as it rendered); brushes, with a marker per stroke, select, resize together, New and Delete; the card the same in and out of pull mode, with Done in the top bar only. Resizing a brush rebuilds the map from its first stroke on: about 0.4 s a frame on a 12 MP canvas when that is 40 strokes back (drawing and moving pins stay near 17 to 28 ms).
- **8e Pins (done, D-67).** A Draw or Pins switch in the pull card, always in view (picking one starts pulling with it; Phil could not find Pins while it showed only in pull mode); the grid (spacing; dots, lines or off); placing, moving and removing pins with a live preview, one undo each; `[[step.pin]]` in the recipe (version 6).
- **8c Speed (done).** Measured on a 12 MP canvas (`cargo test --release -p glitchrx-core speed -- --ignored --nocapture`): building the map is about 8.5 ms a stroke and was redone, with every earlier stroke, on each frame of a drag, so a live frame over 50 strokes took about 430 ms. Maps are now kept at checkpoints (where a build first differs from the last, which during a drag is the mark being changed, and whole, which is where the next stroke starts; at most 6, about 13 MB each), and a build starts from the longest one its strokes begin with: the same map, byte for byte (tested). Over 50 strokes a live frame now takes about 17 ms in the core and 26 ms through the server (37 ms with an echo after the pull); moving the first of 20 pins about 28 ms. A step changed after the pull never rebuilt it (the per-step render cache), and the exact render after a drag reuses the whole map.
- **Polish from Phil's first use (done, D-66).** Hold a step for Edit mode; icon-only bars with held names; the dice into Edit mode and Clear gone; one Name at the top of Export; downloads as links, named correctly in Firefox on iOS.
- **Crop the result (done, D-69).** Photo | Result in the crop editor, `crop_result` in the recipe (version 8), `--crop-result`, framed previews, zoom and mask view; tests in the core, the server and the CLI.
- **8d New folder (done, D-65).** `POST /api/folders` making one folder inside a home-relative path, with the name checks and tests for escapes (`..`, slashes, symlinks out of home) and a taken name; the button in the folder browser (Save As and Settings); the new folder opens at once.

Phil's answers (2026-11-24): hard `pixels` sampling by default; only the pull tool for now.

Effort: a little larger than Phase 7; the GUI mode is most of it, and it reuses the mask painter's gestures. 8d is small and independent, so it can go first.

### 0.4.1: small fixes (planned with Phil, 2026-11-30; released 2026-11-30)

Three independent parts, each its own commit; a patch release, so no
format changes.

- **The levels midtone field.** On a desktop the gamma box between the
  input slider's black and white numbers cuts its value off (0.99 shows as
  "0.9("). The middle `input.num` in `web/src/components/LevelsField.svelte`
  gets room for four characters (`0.99`, `1.00`, `10.0`), like its
  neighbors. Check the row on a phone (390 px) and a desktop, and sweep
  the other number fields for the same fault (curves points, hsl, balance,
  the parameter boxes beside sliders). Done when every number field shows
  its longest value whole at both widths.
- **The app's fonts** (Phil, 2026-11-29). Outfit for all text but headings
  (Young Serif stays), Courier Prime for monospace, as on the site.
  Self-hosted from `@fontsource-variable/outfit` and
  `@fontsource/courier-prime` and embedded in the binary like Young Serif;
  `--font` in `web/src/app.css` and the two monospace stacks (`app.css`,
  `MoreInfo.svelte`). Outfit is wider than SF Pro at the same size, so
  check the smallest labels on a phone (the rail and add tab labels, the
  column titles at 0.62rem, segmented controls, the status bar) and nudge
  size or weight where they crowd; a layout that no longer fits is a
  design question for Phil, not a CSS squeeze. Then update the GUI design
  rule in `CLAUDE.md` and the README's privacy line, which says body text
  uses the system font.
- **`cargo audit` in the gate.** `scripts/check.sh` and `just check` run
  `cargo audit` after the tests when it is installed (`pacman -S
  cargo-audit` or `cargo install cargo-audit`), and print a note and carry
  on when it is not, as the web checks do without `node_modules`. It fails
  on published vulnerabilities; "unmaintained" and similar warnings are
  printed but do not fail the gate. It downloads the advisory database,
  which is fine for a development tool; the app still makes no network
  calls.
- **The top bar as on the site (D-94; Phil, 2026-11-30).** The name and
  Export tabs and the frosted card-colored bar between them; the same tools,
  centered, with Settings beside Export. `web/src/components/TopBar.svelte`.
  Checked from 320 px to a desktop, light and dark, and in the mask and
  pull edit bar.
- **The site's bar to match (Phil, 2026-11-30).** "Get it" becomes "Host
  it" in a green tab at the right, the name tab's mirror image (the hero
  button too; the section's anchor is `#host`). Gallery and Docs are
  centered on the bar on phones, as the app's tools, and sit at the
  right by Host it from 600 px up. "Make your own" becomes "Host it
  yourself", and the Host it links land with the whole heading below
  the bar. The bar takes the card color, as in the app, and
  under 360 px both tabs narrow with a shorter curve.
- **Blur in every browser.** The app's blurs (top bar, rail, palette,
  dialogs) shipped only Safari's `-webkit-backdrop-filter`: the CSS
  minifier merged the two hand-written copies and kept one. As on the
  site: `cssTarget` in `web/vite.config.ts` and the standard property alone
  in the source.
- **Dependencies:** `zip` 9 and `cookie` 0.18.3, for the advisories `cargo
  audit` found on its first run.
- **Release.** The CHANGELOG entry and the version in `Cargo.toml`,
  `web/package.json`, `package-lock.json` (two places), `tauri.conf.json`
  and the site's footer (`site/src/layouts/Base.astro`). Tag `v0.4.1`
  once Phil has merged it.

Effort: small; a day at most, most of it the font check on a phone.

### 0.4.2: the name tab, saving and speed (planned with Phil, 2026-11-30; released 2026-12-02)

From Phil's notes of 2026-11-28 (`docs/roadmap.md`). Three phases, each
merged on its own once Phil has tried it; the release is 0.4.2 however
large it grows (Phil). Phases 2 and 3 each start with a brief and an
options round.

**Phase 1: saving and names (D-93).** Built 2026-12-01.
- The open photo remembers its export name in the session (the server's
  document, so every device editing it agrees; lost when the photo is
  closed or the server restarts). Set by every successful save: Save next
  to original, Save As, and a download (the name typed).
- Export's Name suggests it; with none yet, `NAME-glitch` (or the
  project's name for a picture from a project, as now), skipping the open
  photo's own file name.
- Saving onto a taken name (picture, its setlist, or a project as a new
  file) opens a confirmation: "photo-glitch.tif already exists." with
  Replace, Keep both and Cancel. Replace overwrites it and the
  `.setlist.toml` beside it; Keep both saves under the next free `-N` and
  remembers that name; Cancel saves nothing. Never offered for the open
  photo's own file, or for a file outside the folders the server may
  write. The server checks again when it writes (the file may have
  appeared since).
- The desktop app's system Save dialog already asks before replacing; it
  only gains the suggested name.
- The command line does not change.
- Tests: a second save suggests the same name; Replace writes over an
  earlier export and its setlist; Keep both writes `-1`; the open photo's
  file is never replaced (also through a symlink or hard link, as the
  safety rules test today); the name survives switching photos and back
  within the store's limit of open photos.

**Phase 2: Save and Export As in the Export window** (Phil, 2026-12-01,
in place of the name tab's menu, which waits for more to hold: roadmap,
Later). Built 2026-12-01 as option A, the Save over card (D-96).
- Phil wants the Export window to offer saving over the last export (Save)
  beside saving under a new name (Export As), as editors do. Phase 1
  already suggests the last name and asks before replacing; this phase is
  about how the window presents the two. Options round first.

**Phase 3: rendering speed.** Measure, then fix the biggest costs, without
changing a byte of any output (golden hashes unchanged, no effect
`VERSION` bumps) unless Phil agrees to one.
- **3a Measure.** A timing per jam in the server's debug log and, behind a
  setting, beside each jam card; a benchmark (`cargo test --release
  speed -- --ignored`, like pull's) over a procedural 24 MP picture and a
  12-jam setlist that includes the modulation effects, at Full and 4K;
  a flame graph of the slowest jams. Record the baseline here before 3b.

  *Built (2026-12-01):* the benchmark is `crates/glitchrx-core/tests/speed.rs`
  (`cargo test --release -p glitchrx-core --test speed -- --ignored
  --nocapture`; `GLITCHRX_SPEED_SETLISTS=site/src/generated/gallery` adds
  the gallery's setlists), and `GLITCHRX_TIMINGS=1` makes the server log
  one line per render with each jam's time. The timing beside each jam
  card is parked (Phil, 2026-12-01; roadmap, Later). Profiled with `perf`
  (a flat profile: `perf record -e cpu-clock:u`, as call graphs are not
  allowed on this machine's settings), which agreed with the code.

  *Baseline* (Ryzen 7 7700X, one core; 6000x4000, so 24 M samples in
  mono; 4K is 3840x2560; preview 1600x1067):

  | Jam at its defaults | Full | 4K | Preview |
  |---|---:|---:|---:|
  | chorus | 8.14 s | 3.35 s | 603 ms |
  | flanger | 2.65 s | 1.09 s | 189 ms |
  | tone, ringmod, tremolo | 1.7 s each | 0.7 s | 120 ms |
  | phaser | 1.30 s | 529 ms | 92 ms |
  | wahwah | 1.08 s | 441 ms | 77 ms |
  | reverb | 975 ms | 394 ms | 69 ms |
  | lowpass, highpass, basstreble | 0.75 s each | 0.3 s | 53 ms |
  | pixelsort | 526 ms | 209 ms | 34 ms |
  | echo | 329 ms | 135 ms | 23 ms |
  | levels, curves | 18 ms | 7 ms | 1.3 ms |
  | invert, `mode=lightness` | 3.7 s | | 262 ms |

  The 12-jam setlist in the benchmark: 19.4 s at Full, 1.36 s for a
  preview. The gallery's heaviest (nyc-9611, 11 jams at Full): 14.3 s,
  1.0 s for a preview. A brush mask adds about 1.8 s to a jam at Full
  (levels: 18 ms plain, 1.87 s masked); opacity and a gradient mask add
  0.1 to 0.6 s. Decoding a 24 MP JPEG takes 90 ms; encoding PNG 97 ms,
  JPEG 77 ms, WebP 1.65 s (lossless 6.5 s), AVIF 6.5 s.

  What it shows: the modulation effects spend their time in the
  oscillator, a full `dsp::sin_turns` (nine divisions) per voice per
  sample, where the wave repeats every `period` samples and could be
  computed once per period, bit for bit the same (3d). Invert's lightness
  mode spends it in three 12-step Newton cube roots per pixel. Brush masks
  are the next largest cost, and split by rows (3c). Mono audio, most of
  the time in a typical setlist, gains nothing from threads.
- **3b Keep renders across work sizes.** Today a new framing (work size
  or crop) drops every cached render (`Doc::canvas` in
  `crates/glitchrx-serve/src/docs.rs`). Keep the canvas and both caches
  for the last three framings, within the memory budget (evicting the
  oldest first), so switching back to a work size shows its render at
  once.

  *Built (2026-12-01):* the framing set aside keeps its canvas, preview
  cache and finished full render (not the picture before the edited jam,
  to save memory), for two framings besides the current one. Opening
  another photo drops their full renders, as it drops the current one's.
- **3c Threads.** Split work across cores where the bytes cannot change:
  adjustments and pixel effects by rows, masks, pull's displacement map
  (see the roadmap's smaller ideas), and audio effects in stereo or RGB
  by channel. Mono audio effects run over one stream of samples, each
  depending on the last, and stay on one core. Tests: every effect's
  output with threads equals its output on one thread, byte for byte, at
  several sizes; the golden hashes pass unchanged.

  *Built (2026-12-01)* with rayon (already built in for the AVIF
  encoder): `per_pixel` (adjustments, invert's color modes), pixelsort
  (each line alone), mask drawing (stroke coverage by rows, the feather
  blur by rows and column strips), compositing, `Window::map` for the
  pointwise effects (amplify, bitcrush, distort, invert's samples mode,
  which run on every core even in mono), and `Window::filter`'s channels
  in stereo and RGB. A filter is now given its channel's number (noise
  picked its streams by the order its filters were made). The test
  `threads_give_the_same_bytes_as_one_core` covers every effect, invert
  mode, pixelsort's directions and partial windows, and both test masks,
  in mono, stereo and RGB. Pull too: a brush step's rows (when it covers
  4096 map points or more) and the picture drawn through the map, row by
  row; `threads_give_the_same_pull_as_one_core` checks it. On pull's own
  speed test (12 MP): an export through the map 250 ms to 30 ms, a frame
  of drawing over 50 strokes 17 ms to 3.5 ms, resizing a brush of 40
  strokes 392 ms to 147 ms a frame.
- **3d The slowest effects.** Whatever 3a finds at the top (the modulation
  effects are the first suspects): faster code with the same bytes, or a
  proposal to Phil where a faster version would change the look.

  *Built (2026-12-01):* the oscillators (`dsp::Osc`) keep one period of
  their wave in a table, computed exactly as before; the delay line
  wraps its index without a division; drawn masks that do not read the
  picture are kept for the next render (up to 384 MB). Tried and dropped:
  a rounding without the library call, exact but no faster (its branches
  mispredict on noisy samples). Left as they are: phaser, wahwah, the
  filters, reverb, echo and delay in mono, whose time is a chain of
  dependent multiplications that cannot be reordered without changing
  the bytes.
- **3e Exact renders on heavy stacks.** Only if 3b to 3d leave the exact
  render too slow: an options round on the sacrifices (render the exact
  view only on request above a time limit, render it in pieces as it
  goes, or a smaller default work size).
- Done when 3a's benchmark is rerun and reported against the baseline.

  *Rerun (2026-12-01, after 3b to 3d), same machine, all 16 threads:*
  the 12-jam setlist (RGB) 19.4 s to 2.7 s at Full, 1.36 s to 0.20 s for
  a preview; the gallery's nyc-9611 (RGB, 11 jams, Full) 14.3 s to 1.3 s,
  1.0 s to 0.09 s; the gallery's 4096 setlists 5.5 to 6.5 s to about
  0.6 s. One at a time at Full: chorus 8.1 s to 1.5 s (0.55 s in RGB),
  flanger 2.65 s to 0.74 s, invert's lightness 3.7 s to 0.31 s, pixelsort
  526 ms to 62 ms, hsl 350 ms to 42 ms. Masked jams are timed from their
  second render on, with the mask kept. Still slowest in mono: chorus
  1.5 s, phaser 1.3 s, wahwah 1.1 s, reverb 1.0 s, the filters 0.8 s.
  3e is not needed for now.

Not in 0.4.2: freezing ("smushing") jams into one picture waits for
groups of jams (0.10.0; was 0.9.0, 0.8.0, then 0.5.3), and an adjustment zone waits for 3a's numbers.

Effort: large for a patch release. Phase 1 is small to medium; phase 2
medium, most of it the options round; phase 3 medium to large, depending
on 3a.

### 0.5.0: the FFT and the rest of the Audacity effects (planned with Phil, 2026-12-02; released 2026-12-04)

One shared FFT, then three effects built on it, each its own commit and
tried on the LAN server before the next. A minor release: new effects, no
format change (each starts at `VERSION` 1).

Phil's calls (2026-12-02): the new effects go in the **Filters** group for
now; Filter Curve EQ is drawn with the curves editor; the work keeps
0.4.2's speed (threads where the bytes cannot change), and each new effect
is benchmarked on its own as it is built, not with full setlist reruns.
The back end is left to judgment.

**1. The FFT** (`fft.rs` in the core). Our own, so its output is
the same everywhere (D-25: basic f64 operations only):

- An iterative radix-2 complex FFT on power-of-two sizes, with a fixed
  butterfly order. The twiddle factors come from `dsp::sin_turns` and
  `cos_turns`, worked out once per size and kept (a plan per size, shared
  between threads), never from the platform's `sin`.
- A real-input transform on top (a real signal of N samples packed as N/2
  complex ones), about twice as fast, since samples are real.
- The short-time transform (STFT) the effects share: a Hann window from
  `cos_turns`, a hop of N/4 (EQ, pitch) or N/2 (Paulstretch), and
  overlap-add back. Each effect supplies only what it does to one frame's
  spectrum.

Speed, from the start. Unlike the mono IIR effects, frames do not depend
on each other, so even a mono FFT effect uses every core: frames are
transformed in parallel, and the overlap-add runs in parallel over blocks
of output, each block summing its frames in frame order, so the sums (and
the bytes) are the same on any number of cores. Stereo and RGB channels
run side by side as now. Frame buffers are allocated once per thread,
not per frame.

Tests: the round trip gives back the input to within rounding; the FFT
matches a plain DFT on small sizes; the threads-against-one-core test
covers each new effect; golden hashes as for every effect. A micro
benchmark (one 24 MP channel through the STFT and back) is recorded in
section 10's speed notes, so the effects' numbers can be read against it.

*Built 2026-12-02 (branch `fft`).* `fft.rs`: `Plan`, `RealPlan`, shared
plans, the Hann window and `spectral`, with `Window::spectral` for the
effects. Each block decodes its input once (mirrored at the window's
edges) and the twiddles are laid out stage by stage; a profile then put
about half the time in the butterflies. The STFT alone, changing
nothing, on the 24 MP picture with 16 threads (`tests/speed.rs`,
`fft_speed`): 1024/256 0.36 s, 4096/1024 0.40 s, 16384/4096 0.51 s,
4096/2048 0.22 s, the same mono or RGB (frames, not channels, are what
run in parallel). A preview (1.7 MP) is about 30 ms. A radix-4 FFT might
save another tenth; not done, and it would have to come before the
first effect ships, since changing the FFT changes the effects' bytes.
Tests: against a plain DFT, the round trip, a pure tone in one bin,
mirroring, a frame function that changes nothing giving back every byte
(four encodings, one to three channels, windows shorter than a frame,
several blocks, both hops), frame numbering, and 1, 4 and 16 threads
giving the same bytes.

**2. Filter Curve EQ** (`eq`). A drawn gain curve over frequency, the
general form of bass, treble and the pass filters. In a picture,
frequency is the size of detail along the rows: the left of the curve is
broad bands, the right fine detail and edges. Drawn in the curves editor,
with three differences from a tone curve (the same editor, other axes):

- across, frequency on a log scale (as Audacity draws it);
- up, gain in dB (about -24 to +24), with a flat line at 0 dB, the
  default, which changes nothing;
- the ends move up and down only, as the middle points do; no histogram
  behind it.

Each frame's bins are multiplied by the curve's gain at their frequency,
read through the same monotone cubic as the tone curves. Window size: a
setting (1024 to 16384, default 4096). The axis labels and the dB range
are for the options round when it is tried.

*Built 2026-12-02 (branch `fft`).* `eq` in `effects/eq.rs`. The axis is
a size in pixels, as the filters' cutoff is: 4096 px at the left to half
a pixel at the right, log scale; up is 3/16 dB per step from 128 (no
change), so -24 to about +23.8 dB. A size in pixels means the same
detail in Mono, Stereo or RGB and at any work size: on a preview, frames
shrink to the nearest power of two and each bin is read at the size it
stands for in the export (`exact_preview`, as the filters, for Mono's
channel interleave). The default boosts detail about 4 px across by
15 dB (an effect must change the picture at its defaults; flat is
`0:128/255:128`). `frame`: 1024 to 16384, default 4096. A new parameter
kind, `eq-curve` (the curve's text, drawn with a flat middle line, ends
fixed at the edges, no histogram, Size in px and Gain in dB under it).
Icon provisional (a chart spline). Speed at defaults, 24 MP: 0.40 s mono
or RGB, 4K 165 ms, preview 26 ms (Bass and Treble, serial: 1.27 s
mono).

**3. Change Pitch** (`pitch`). Semitones (-24 to +24) inside the window,
the length kept. Audacity's default is a time-domain shifter (SoundTouch,
WSOLA): it cuts the signal into overlapping pieces and resamples them,
which leaves the seam pattern the roadmap describes, and needs no FFT. Its
other method is a phase vocoder (STFT): smoother, phasey smears. Build the
time-domain one first (Audacity's look, cheaper); add the phase vocoder as
a method setting only if Phil finds it different enough to keep.

*Built 2026-12-02 (branch `fft`).* `pitch` in `effects/pitch.rs`,
time-domain as planned: WSOLA (pieces `size` long, half overlapping,
each placed within a quarter piece of its nominal spot where its first
half best matches what would have followed the last piece; a coarse then
a fine search), then read back at `2^(semitones/12)` times the speed by
linear interpolation. `step=pixel` (default) moves whole pixels, as
`speed` does: every byte of a pixel its own stream, all cut at the same
places. The chain of pieces is serial, so the output is cut into fixed
blocks of 32768 groups, each starting its own chain at its nominal
place: parallel, and the same bytes on any number of cores. Defaults
`semitones=7`, `size=64px`. Speed, 24 MP: 157 ms mono or RGB, 4K 65 ms,
preview 12 ms (`speed`, serial: 629 ms). Icon provisional (a keyboard).

**4. Paulstretch** (`paulstretch`). Extreme stretching: soft streaks and
washes. Like `speed`, it keeps the window's length by stretching the
start of the window to fill it. Settings: stretch (1 to 50, default 8) and
time resolution (the window size, 1024 to 65536). Each frame keeps its
magnitudes and gets random phases, drawn from the effect's seed and the
frame's index (ChaCha8, D-25), so frames stay independent and parallel.

*Built 2026-12-02 (branch `fft`).* `paulstretch` in
`effects/paulstretch.rs`, its own frame driver (frames read
`1 / stretch` as far apart as they are laid), built on the same plans,
window and block scheme as `fft::spectral`. A windowed flat color is a
slow wave, and a random phase on it ripples flat areas into soft bands:
Audacity's behavior (audio shows it only with a DC offset), kept as
`ripple=on`, the default (Phil, 2026-12-02: "sounds kinda cool"); `off`
keeps each frame's average out of the randomizing. With the ripple on
the bands land elsewhere on a smaller raster, so `exact_preview`. Bins 0
and n/2 keep their phases.
Phases from a 4096-angle table, drawn from the seed and the frame's
index (ChaCha8), shared by the bytes of a pixel with `step=pixel`
(default). `size` in px, rounded to a power of two in samples (64 to
65536). Defaults from Phil (2026-12-02), so the effect opens gently and
is pushed from there: `stretch=1`, `size=1px`, `step=pixel`,
`ripple=off` (at first `stretch=8`, `size=512px`, which opened as full
static). Only the defaults changed (Phil, 2026-12-03): the smallest frame
was briefly lowered to 8 samples and put back, as it made small sizes
change faster and harder. Icon provisional (fog).

**5. Bass and Treble's preview like the export** (Phil, 2026-12-02: its
live preview was dramatically off in Mono). *Built the same day.* A
preview shrinks the shapes but not Mono's R, G, B alternation, so the
shrunk shelf lands elsewhere against it. On a scaled preview with an
alternation (Mono, Stereo), `filters.rs` now filters through the FFT
(frames of 2048, hop 512), each frequency `(v + k) / g` given the
export filter's complex response at `(s v + k) / g`: `k` whole cycles
per group of `g` samples (the alternation, kept), `v` the shapes
(scaled by the preview's scale `s`). Exports and RGB are unchanged; the
other four filters can use the same function when wanted. On the test
photo at a quarter scale with `bass=1,treble=18` (Phil's settings) the
preview's error against the export fell from 78.7 to 5.5 levels (the
effect's own strength is 54); a test keeps it under 6 at 1/4 and 1/2
scale, Mono and Stereo.

**5b. The matched preview for the other filters and the EQ** (Phil,
2026-12-03). High-pass, Band-pass and Notch use Bass and Treble's
preview path (low-pass too, as it shares the code; its preview only
improved); `eq` reads each bin at `filters::at_full_size`, the
alternation kept and the shapes scaled, instead of scaling the whole
frequency. Preview error against the export at defaults, before and
after: `highpass` 13.6 to 1.5, `bandpass` 9.4 to 1.0, `notch` 9.1 to
1.0, `eq` 61.4 to 3.1, `lowpass` 1.3 to 0.8. The fixtures test (now
`filter_previews_look_like_the_export`) keeps pushed settings of each
under 6 levels at 1/4 and 1/2 scale, Mono and Stereo. Exports and RGB
unchanged.

**Picker groups** (Phil, 2026-12-03: "mostly Audacity categories +
photo"). The web picker splits the server's `filter` group along
Audacity's own menu: **EQ** (`basstreble`, `eq`; icon a drawn curve),
**Filters** (the four pass filters; icon unchanged), **Tempo**
(`speed`, moved from Audio as Audacity files Change Speed under Pitch
and Tempo, then `tempo`, `pitch`, `slide`, `paulstretch`; icon a
metronome) and **Spectral** (`denoise`, `freqshift`, `freeze`,
`crossrow`; icon a ghost). Adjust is shown as **Photo**. Then the rest
along the same menu (Phil, 2026-12-03: he expected Modulation and Data
reorganized too): **Delay** (Audacity's "Delay and Reverb"; the old
Audio group, its sound-lines icon kept: `echo`, `delay`, `reverb`,
`pluck`, `drag`), **Distortion** (Audacity's "Volume" and the
distortion half of "Distortion and Modulation"; icon distort's shell,
Phil, 2026-12-04: `amplify`, `distort`, `bitcrush`), **Modulation** unchanged, and
**Data** keeps `backwards`, `shift`, `shuffle`, `noise` and `tone`
(Audacity files Reverse under "Special" and the two generators under
Generate; glitchRx's own moves have no Audacity home). Ten groups, in
the order Delay, Distortion, Modulation, Tempo, EQ, Filters, Spectral,
Data, Pixel, Photo. Display only
(`palette.ts`'s `SHELF`): the server's groups, recipes and how each
effect reads the picture are unchanged.

**Wave drawings** (Phil, 2026-12-03). The oscillators' `wave` choice
(Tone, Tremolo, Ring Modulation; sine, triangle, saw, inverse-saw,
square) was a dropdown, its words too long for tabs; the tabs now show
a small drawing of each wave (`web/src/lib/waves.ts`, Lucide's stroke),
the name as its label for screen readers and on hover. A core test,
`every_choice_fits_the_tabs`, lists any choice that would fall back to a
dropdown; Invert's eight modes are the one on purpose.

**6. Folded in from 0.5.1** (Phil, 2026-12-02: "go ham with the rest of
the Audacity effects in 0.5.0"). *Built the same day.* Names, defaults
and icons provisional, for Phil.

- **Shared WSOLA.** Change Pitch's piece-laying became
  `pitch::stretch(w, pixels, size, wrap, course)`: a `Course` says where
  output sample `t` reads the stretched stream and where piece `m`
  nominally starts in the input. Pitch's bytes did not change (golden
  hashes). Input before the window mirrors; past its end it wraps
  (`wrap`, tempo and slide, as `speed` does) or mirrors (pitch).
- **`tempo`** (Change Tempo): pieces read every half piece times
  `1 + percent / 100`, the stretch read straight back, so detail keeps
  its size; faster wraps to the window's start, slower spreads its start.
  Params `percent` (-90 to 400, default 50), `size` (64px), `step`.
  Icon a metronome.
- **`slide`** (Sliding Stretch): tempo and pitch each linear from
  `_from` at the window's start to `_to` at its end. Rates exact at 513
  knots and linear between, so where they lead is trapezoids plus a
  quadratic, inverted per segment (`Glide::at`, `Glide::when`). Params
  `tempo_from`, `tempo_to` (0), `pitch_from` (0), `pitch_to` (12),
  `size`, `step`. Steady settings match `pitch` to within 1% of bytes.
  Icon a rising line.
- **`denoise`** (Noise Reduction; `noise` was taken by 0.4.0's
  generator): a spectral gate. The profile is learned from the window:
  each bin's median power over its frames laid end to end (a quarter
  mark was tried first and let a third of the noise through), counted
  in histograms keyed by the power's float bits (exponent and two
  mantissa bits, about 1 dB), integer counts so any split of the frames
  sums alike. A bin under the floor times `sensitivity` is scaled by
  `reduction`; a closed bin is averaged with `smoothing` neighbors each
  side, an open one stays at 1 (averaged too, a strong wave lost half
  its level); bin 0 always open. `output=residue` keeps `1 - gain`.
  Frames shrink with a preview as the EQ's (`eq::scaled_frame`), and
  `exact_preview`. Params `reduction` (0 to 48 dB, default 12),
  `sensitivity` (0 to 24, default 6), `smoothing` (0 to 12, default 3),
  `output`, `frame` (512 to 8192, default 2048). A steady pattern
  across the whole window sets its own floor and is gated as noise.
  Icon a cleaning brush. Open for Phil: the profile could instead come
  from a region the user picks, as Audacity's does (a second region on
  the card, a UI question).
- **Speed**, 24 MP, 16 threads (Full mono / 4K / preview / Full RGB):
  `tempo` 172 / 61 / 11 / 148 ms; `slide` 204 / 85 / 16 / 206 ms;
  `denoise` 521 / 225 / 35 / 537 ms (722 ms at first: the floor pass
  kept a 2 MB tally per rayon split, hundreds of them; capped at 64).
- **Preview error** against the export (fixtures test, strength first):
  `tempo` 53.6 / 11.1, `slide` 8.5 / 6.1, `denoise` exact on pause.

**Benchmarks.** Each new effect gets a row in the speed test's effect
table (`tests/speed.rs`: 6000 x 4000, mono and RGB, defaults), run once
when the effect is built and noted here. No setlist reruns unless a
change touches the shared render path.

**Effort:** medium. The FFT and STFT with their tests are the biggest
part; the EQ is small once the editor takes other axes; pitch is medium;
Paulstretch is small once the STFT exists.

### 0.5.1: original effects (started 2026-12-03; released as part of 0.5.0, 2026-12-04)

Effects no audio editor has, from the roadmap's "Original effects"
list, built on 0.5.0's FFT and drivers. In the Filters group for now
(Phil decides the grouping as it fills); names, ids, defaults and icons
provisional. `audacity` reads "none (an original ...)", so the card
shows no "In Audacity" line. Three first, for Phil to see before the
rest (Phil, 2026-12-03).

- **`freqshift`, Frequency Shift.** Every frequency moved by the same
  amount, one cycle per `by` (Size, default 12px), `direction` up or
  down, `frame` 256 to 4096 (default 1024). Each frame's bins move by a
  whole number of bins, past the ends dropped; each frame turned by
  `delta * k / 4` turns (hop n/4) so frames join. The average stays: bin
  0 and its Hann share of bin 1 (minus half of bin 0), else flat areas
  stripe. `exact_preview`. Speed 24 MP: 376 ms mono, 364 ms RGB, 4K 156,
  preview 24. Its live preview is far off (error 39 against a strength
  of 42). Not the alternation, it turned out (2026-12-03): the matched
  preview, each bin moved to where the export's shift lands it, changed
  nothing (38.9), and in RGB, with no alternation, the error is 20
  against 23 too. There the top rows match (0.5) and the error grows
  where the picture has fine detail: shifted up, detail lands where a
  quarter-size picture has no room for it (past its finest frequency),
  so the preview drops what the export keeps. Possibly only a smaller
  preview frame or a gentler shift there would help; it settles to the
  exact render on pause.
  Icon a radio tower.
- **`loudest`, Keep the Loudest: built and dropped** (Phil, 2026-12-03:
  "I don't think I like 'loudest'"). Each frame kept its `keep`
  strongest bins by power (ties to the lower bin), the average always
  kept.
- **`drag`, Brightness Drag.** A delay modulated by its input: each
  group reads from `depth * brightness` back (Size, default 24px;
  `follow=dark` inverts), the brightness a box average over `smooth`
  (4px) of the mean of a group's samples, reads blended linearly,
  mirrored before the window. Fixed blocks of 2^15 groups on every core,
  each restarting its running sum. `step` pixel or sample. Speed: 130 ms,
  132 ms RGB, 4K 54, preview 10; preview error 1.1 against 7.0. Icon a
  magnet.

The rest, on Phil's go-ahead (2026-12-03: "Keep going, finish the
rest"):

- **`freeze`, Spectral Freeze.** The frame centered at `at` (0 to 100%
  of the window, default 50) is captured per channel; every frame's bins
  take its magnitudes (blended by `texture`, default 100%; named `mix` at
  first, renamed as it is not a fade between pictures, Phil, 2026-12-03), keeping their own
  phases (`phases=own`, default) or random ones (`random`). Bins with no
  phase to keep (under 1e-9 of the frame's level) take random ones, else
  the captured texture lines up into a pulse each frame. Random phases
  from a 4096-angle table, seeded by a fixed constant and the frame
  index, not the recipe seed, so `random_within` stays false. The average
  is each frame's own. `frame` 512 to 8192 (2048; 256 dropped so the list
  fits the tabs, 2026-12-03). Speed 415 ms mono,
  407 RGB, 4K 167, preview 27. Icon a snowflake.
- **`crossrow`, Row Cross-Synthesis.** Each frame's magnitudes with the
  phases of the frame `up` back in the stream (Size, default `12rows`;
  whole rows put it straight above), or the reverse
  (`take=magnitudes`). The other frame is transformed afresh from a
  copy of the window, mirrored, so frames stay independent. First built
  with `rows` as a count of the raster's rows, which a preview reaches
  four times as far with: preview error 32 against a strength of 13; as
  a Size, 2.9. `frame` 256 to 4096 (1024). Speed 617 ms, 627 RGB, 4K 260,
  preview 42 (two transforms a frame). Icon rows slotting in.
- **`phasecrush`, Phase Crush: built and dropped** (Phil, 2026-12-03:
  "I want these original ones to be outstanding ... this one isn't").
  Each bin's phase rounded to `steps` angles by the largest dot product;
  on the test photo it moved the picture 21 levels at 2 steps, 6 at its
  default of 6, 1 at 32. The idea stays in the roadmap's list, marked so.
- **`pluck`, Plucked String.** Karplus-Strong as a filter:
  `y[t] = (1 - ring) x[t] + ring (a y[t-L] + (1 - a) y[t-L-g])`, `L` =
  `size` (default 10px) in whole groups, `g` a pixel's worth of samples
  (`step=pixel`) or 1, `a = 1 - tone / 2`; `ring` 0 to 0.99 (0.85),
  `tone` 0 to 1 (0.5). A `mix` was dropped (Phil, 2026-12-03): the
  step's opacity does the same. The string starts filled with the
  window's first sample, so the start does not fade in from grey. Serial
  per channel (`Window::filter`): 501 ms mono, 198 RGB, 4K 204, preview
  35. At `size=1rows` it is the idea list's row resonance. Icon a guitar.

### 0.6.0: 16-bit pictures (planned with Phil, 2026-12-04; D-97; released 2026-12-04)

From `docs/roadmap.md` ("16-bit pictures", "DNG export") and photoRx's
handoff brief (`~/coding/photoraxia/docs/briefs/glitchrx-16bit.md`).
photoRx pins `glitchrx-core` at a tag (v0.5.0 today) and runs glitchRx's
prepared steps one by one between its own, so what the core exposes is
part of this design. Nothing in photoRx or `rx-develop` changes here.

Size: a big feature. It changes the setlist format (a `depth`) and the
core's public API, both hard to undo, so the choices came before any
code. **Phil's calls (2026-12-04), all as recommended:** C below; a new
setlist's depth follows the photo; no 8-bit TIFF or PNG of a 16-bit
render for now; DNG is its own release, 0.7.0, right after. He was most
concerned that old setlists not change: under C they cannot. 0.6.0 goes
ahead of the beta-tester release and the others, which moved back a
number each (`docs/roadmap.md`).

**Brief.**

- **Problem.** Every picture is cut to 8 bits per channel on the way in,
  16-bit TIFFs and PNGs included. Chains of levels and curves band
  (skies), and an export cannot hand 16 bits on to Lightroom or
  Photoshop.
- **Done looks like.** A 16-bit TIFF or PNG goes in and comes out at 16
  bits, with the photo steps (levels, curves, hsl, balance) worked at
  full precision, while the glitches look exactly as they do today.
- **Must keep.** Every existing setlist renders byte for byte as now (the
  golden hashes do not move); determinism (D-25); photoRx's calls into the
  core compile unchanged.
- **Out of scope.** Glitches that see the 16-bit bytes (the "new byte
  look", later, below); 16-bit JPEG, WebP and AVIF; RAW decoding
  (photoRx 0.7's shared crate). `.phrx` and photoRx-owned steps were
  planned as a handoff and then dropped: each app opens only its own
  files (photoRx D-65, Phil 2026-12-05).

#### The central choice: what the glitches see at 16 bits

- **A. The bytes as they are.** The picture is stored as bytes, two per
  channel, and every effect reads that stream as today. `s16le` lines up
  with one color channel, which is a new look. But `u8`, the default,
  alternates each channel's high and low byte, so every glitch turns
  into heavy noise. An old setlist would look nothing like itself at 16
  bits, depth would become an aesthetic choice, and a preview at 8 bits
  could not stand in for an export at 16. It is the honest "Audacity on
  a 16-bit TIFF".
- **B. Samples are channel values.** The encodings are redefined over
  16-bit channel values (`u8` reads a channel's top byte, and so on). The
  glitches come out smoother, but every byte-level idea (shifts by bytes,
  the color rotation of a phase, bitcrush, the companded encodings) needs
  a second definition. It is a large rewrite, and everything looks
  slightly different.
- **C. Glitches in 8 bits, photos in 16 (recommended).** Steps of the
  Audio, Data and Filter groups (and invert's sample modes) run exactly
  as today, on an **8-bit view** of the picture: each channel rounded to 8
  bits, as decoding does now. After each such step, a channel it left
  alone keeps its 16 bits, and a channel it changed takes its new 8-bit
  value (times 257). Adjust and Pixel steps, and the crop, work on the 16
  bits. (Step by step rather than once per run of glitch steps, so that
  photoRx, which runs the steps one at a time, gets the same result as
  glitchRx's own render. The two would differ only in a channel changed
  and then changed back, and only below the 8th bit.)

  What follows from C:
  - A setlist of glitches only, rendered at 16 bits and rounded to 8,
    equals the 8-bit render exactly. This is tested across random
    setlists. With photo steps the two differ only by rounding.
  - So depth is about precision, not look. An old setlist looks the same
    at either depth, and photoRx can preview at 8 and export at 16 (its
    brief's point 4).
  - Option A can come later, as an explicit choice, without changing
    anything C renders.

Chosen: C (D-97).

#### Depth in the setlist

- A new recipe field, `depth = 16`. It defaults to 8, so every existing
  setlist is 8-bit and renders as now. It is written only when 16, which
  raises `needed_version` to 11 only then, so 8-bit setlists still open in
  older builds.
- Rendering at 16 a photo that has only 8 bits **promotes** it (v x 257,
  exact). Rendering at 8 a 16-bit photo **reduces** it, as decoding does
  today (`from16`).

Where a new setlist's depth comes from (chosen: 1):

1. **It follows the photo (recommended).** A new setlist on a 16-bit TIFF
   or PNG gets 16, anything else 8. There is no new control. The status
   bar says "16-bit", the CLI's `--depth 8|16` overrides, and an existing
   setlist keeps its own depth.
2. **A segmented control, 8-bit and 16-bit,** under the photo beside Work
   size (the same control), defaulting as in 1. This lets a JPEG be
   promoted for smoother adjustments.
3. **Always 16 for new setlists.** The simplest rule, but double the
   memory and slower previews for JPEGs, which gain little.

#### Export

TIFF and PNG are written at the render's depth (16-bit RGB; PNG stores
its samples big-endian, as the format requires). JPEG, WebP and AVIF are
reduced to 8 bits, with the same rounding as `from16`. No 8-bit TIFF or
PNG of a 16-bit render for now (Phil, 2026-12-04: not until someone
asks).

#### The core's API (photoRx's brief, points 1, 2, 5 and 6)

All of it is additive, and existing calls compile unchanged:

- `Raster` becomes `Raster<S = u8>` over a sample type (`u8` or `u16`),
  with `Raster16 = Raster<u16>`. The 8-bit form, `Raster::new` and the
  `bytes` field stay as they are. At 16 bits, `bytes` holds native `u16`
  samples: R, G, B interleaved, pixels left to right, rows top to bottom,
  no padding. Conversions `to_16` (x 257) and `to_8` (rounded) go both
  ways.
- `Prepared::apply`, `mask::composite`, `codec::encode_with` and
  `Recipe::canvas`, `finish` and `render` become generic over the sample
  type. An 8-bit call compiles as before; photoRx passes a `&mut [u16]`
  to run a step at 16 bits.
- `Units` gains no field, because photoRx builds it as a struct literal.
  Sizes and windows are measured in the 8-bit geometry at both depths,
  which is also what keeps the glitches identical. `EncodeSettings` is
  left alone for the same reason: the output depth follows the raster.
- The samples are native `u16` rather than bytes: arithmetic in the photo
  steps, and no byte-order question. If option A ever comes, its byte
  stream is defined as little-endian and built explicitly, so it is the
  same on every machine.
- The CHANGELOG gets a "For code using glitchrx-core" list. No breaking
  change is expected for photoRx's current calls; any type-inference edge
  case found while building is listed there.

#### Inside

- **Decoders** keep 16 bits for 16-bit TIFFs and PNGs (gray becomes RGB,
  alpha is dropped, CMYK as now). JPEG and 8-bit TIFFs and PNGs stay 8.
- **Adjust.** The per-channel tables grow from 256 entries to 65,536,
  each worked out from the continuous input v / 257 on the 0 to 255
  scale. The parameters (black and white points 0 to 255, curve points)
  mean the same at both depths, so no parameter or format changes.
- **Pixel sort** takes its sort key (brightness) from the 8-bit view, so
  the same pixels move at both depths; the pixels it moves keep their 16
  bits. **Pull** moves 16-bit pixels, with its smooth sampling at full
  precision. **Invert's color modes** work at 16.
- **Masks** that read the picture (brightness, color range) read the
  8-bit view, so a mask is identical at both depths. Blending (opacity,
  mask) happens at 16 bits for photo steps. For a run of glitch steps it
  happens in the 8-bit view, as part of the glitch.
- **Previews.** Measured (2026-12-04, 24 MP, 16 threads, `speed.rs`
  `sixteen_speed`): a jam at 16 bits takes 0 to 25 ms more than at 8
  (levels 3 to 5 ms, pixel sort 66 to 77, echo 382 to 404, reverb 1.06
  to 1.07 s), and the same on a 1600 px preview. Converting is 7 to 12
  ms; the 16-bit shrink to a preview 68 ms against 30. So there are no
  8-bit live previews: everything runs at the setlist's depth.
- **In the GUI** there is no control (choice 1): the depth sent with
  every render is the photo's own, so a setlist loaded from a file or
  a project takes the photo's depth too (the CLI keeps a setlist's own).
  Under C that changes nothing but the precision of photo steps, and it
  means a 16-bit TIFF is never exported at 8 bits by an old setlist.
- **Built:** the 16-bit forms of levels, curves, hsl, balance,
  pixel sort and invert's negative and solarize. Invert's other color
  modes and pull run on the 8-bit view for now (correct, without the
  extra precision); each can gain a 16-bit form later without changing
  anything at 8 bits.
- **Memory.** A 24 MP picture is 144 MB at 16 bits, so the server's
  caches double for a 16-bit photo: its two full renders, the earlier
  framings' finished renders, and the per-jam previews (whose cap,
  `STEP_CACHE_BYTES`, counts bytes, so it holds half as many). An open
  16-bit photo also keeps both its 8- and 16-bit pictures. `MAX_PIXELS`
  is unchanged for now.

#### Tests

- The 8-bit golden hashes do not change: this proves old setlists still
  look the same.
- A 16-bit golden hash per effect.
- A property test: random glitch-only setlists rendered at 16 and rounded
  to 8 equal the 8-bit render.
- 16-bit TIFFs and PNGs round-trip through the decoders and encoders
  sample for sample.
- Photo steps at 16 bits stay within rounding of 8.

#### DNG export: 0.7.0, right after (Phil, 2026-12-04)

- **What it writes.** A linear DNG: the 16-bit render with the sRGB curve
  taken off (`dsp::pow`, so it stays deterministic), photometric
  interpretation `LinearRaw`, the DNG version tags, a color matrix for
  sRGB (D65) and a neutral white balance.
- **How it is checked.** In Lightroom and with Adobe's DNG validator.
- **Sharing it.** photoRx 0.7 wants a DNG writer too, for raw sensor data
  from a RAF, and its brief asks for one writer, shared. Recommended:
  build it as a module whose tag plumbing is separate from what it
  writes, and move it to a crate both apps depend on when photoRx needs
  it. Where that crate lives is Phil's call, then.

#### Slices

Each slice is its own commits, tried on the LAN server before the next:

1. **The 16-bit pipeline.** `Raster<S>`, decoders at 16, `depth` in the
   setlist, 16-bit TIFF and PNG out, glitches through the 8-bit view,
   and adjust, pixel effects and masks at 16. Gate: the 8-bit goldens
   unchanged and the property test green. Most of the work.
2. **Speed and memory** measured at 24 MP; decide on 8-bit live
   previews; size the server's caches.
3. **The GUI:** depth as chosen above, the status bar, Export's notes.

Effort: large, as the roadmap says, most of it in slice 1.

#### Later, not 0.6.0

- **The new byte look:** option A, as an explicit choice per setlist or
  per step.
- **An unsigned 16-bit encoding.** Audacity has none. `s16le` on 16-bit
  pixels behaves as `s8` does on 8-bit ones: it clips at mid-brightness
  and inverts the highlights.

### 0.7.0: RAW and DNG (released 2026-12-05, D-98)

Phil, 2026-12-04: edit CR2, RAF and DNG files, and export DNG, in both
apps. photoRx tagged v0.7.0 with the shared crate `rx-raw` (its D-48,
D-60 to D-63). The brief, with rx-raw's answers to glitchRx's needs
(`docs/briefs/photorx-raw.md`), the technical plan, four questions and
five slices: `docs/briefs/raw-and-dng.md`. Phil took every recommendation
(D-98, 2026-12-05). The linear DNG export planned above (under 0.6.0) is
part of it.

**Built (2026-12-05, branch `raw-dng`):**

- **Core** (`raw` module, the `raw` feature, on by default): raws are
  recognized by their bytes before TIFF (a RAF by its header, a CR2 by
  Canon's mark, a DNG by `DNGVersion`) and developed by rx-raw, one at a
  time (decoding peaks near 0.9 GB). The setlist's `[develop]` is
  rx-raw's `Develop`; an as-shot table reads as none; a setlist with one
  is version 12. `Format` gains `Raf`, `Cr2` (read only) and `Dng`.
  Location removal covers the three: CR2 and DNG as TIFF files, a RAF's
  camera JPEG and its sensor TIFF, in place. Projects of raws are project
  version 2 (`original.raf`, `.cr2`, `.dng`, as photoRx's).
- **DNG out:** `raw::raw_dng` (rawler's converter; a DNG as itself) and
  `raw::linear_dng` (rx-raw's writer; an ICC photo converted to sRGB
  with moxcms first, as photoRx does), both then without location.
  rawler stamps the conversion time in a raw DNG's `DateTime`; glitchRx
  blanks it to EXIF's unknown form, so the same raw gives the same bytes
  (D-25). Checked in darktable (both kinds open and develop); Lightroom is
  Phil's check.
- **CLI:** raws in; `.dng` and `--format dng` out; `.raf` and `.cr2` as
  outputs refused with a message; `--info` names the camera.
- **Server and app:** a raw doc remembers its settings; a request whose
  setlist asks for others develops it anew under the same id (seconds,
  once; a second request waits). The browser lists raws with their
  camera JPEG as the thumbnail and a RAF, CR2 or DNG tag (the Project
  tag's style). The status bar says "Raw: ..." when a `[develop]` table
  is set. A raw's settings are dropped on opening another photo, as a
  crop is. Export offers DNG for every photo. The save viewer shows no
  picture for a DNG, only its download (a browser that draws one shows its
  small preview; Phil, 2026-12-05).
- **Tests:** `just raw-fixtures` (photoRx's three CC0 raws, in
  `tests/raw/`, gitignored); golden hashes of the developed raws and a
  jam on each; location, DNG round trips and byte stability; CLI and
  server ends. Without the fixtures those tests say "skipped".
- **Measured** here (Ryzen 7 7700X, 16 threads, release): opening the
  26 MP X100V RAF through the server 2.2 s, the 6D CR2 0.6 s, the Pixel
  DNG 0.3 s; a RAF to a linear DNG on the command line 2.9 s. Prod not
  yet measured.

### Parked

Ideas not yet scheduled, and the longer-term plans (RAW import, the macOS build, public hosting), live in `docs/roadmap.md`.

Each phase ends in a working, tested tool, followed by a stop-and-summarize.
