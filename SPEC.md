# glitcharaxia: Specification

Status: **v0.3, 2026-11-21, approved by Phil.** v0.3 changes what the effects work on. v0.2 glitched the *compressed* data inside a JPEG. Phil's reference work (`samples/examples/`, uncompressed TIFFs bent in Audacity) shows that the look he wants comes from bending *raw pixels*. v0.3 makes the raw-pixel domain the whole engine and removes JPEG byte glitching from the live project. The source documents are `pre-brief.md` and `BRIEF.md`, and `VOCAB.md` defines the terms used here.

Keywords: **must** means required for the phase to be done. **Should** means expected, but logged and deferred if it proves hard. **Later** means out of scope for the phase.

## What changed from v0.2, in one paragraph

A JPEG stores Huffman-coded frequency data, not pixels. Changing a byte there derails the decoder, which then paints flat color until it recovers: the bands Phil saw on every effect. An uncompressed image stores the pixels themselves, row by row, R G B. Run Audacity's echo over those bytes and you get ghosted copies of the picture, colors rotating through the channels, and smears: the look of Phil's examples. A prototype on his photos confirmed it (2026-11-21, contact sheets in the session). So glitchrx now decodes any input to a raw pixel buffer, bends that buffer the way Audacity would, and saves the result as a normal image. The recipe model, seeds, CLI, web GUI, undo, export and file safety all carry over.

## Decision log

Decisions from earlier versions keep their numbers. Superseded ones say so.

| # | Topic | Decision |
| --- | --- | --- |
| D-1 | Binary name | `glitchrx`. Project name `glitcharaxia`. Crates `glitchrx-core`, `glitchrx-cli`, `glitchrx-serve`. |
| D-2 | License | GPL-3.0-or-later for everything. |
| D-3 | `--save-recipe` default | Off. The CLI prints the replay command instead. |
| D-4 | `--reverse` | **Superseded by D-24.** |
| D-5 | LAN/web GUI | Yes, and it is the **primary** GUI (`glitchrx serve`). The Tauri desktop app (D-35) wraps the same server. |
| D-6 | Frontend | Svelte 5 + TypeScript + Vite. |
| D-7 | Region default | Claude chooses it during tuning and tells Phil when there is a visible difference to judge. |
| D-8 | CLI output | A normal terminal tool: writes files, prints a summary line, never displays images. |
| D-9 | DNG | In scope as input. With a raw-pixel engine, every input format is "decode to pixels" (section 4). |
| D-10 | Icons | Lucide, sparingly. No emojis anywhere. |
| D-11 | Test photos | Phil's photos live in `samples/` (git-ignored). Reference work in `samples/examples/`. |
| D-12 | 16-bit sample view | **Superseded by D-23**: sample encodings, 16-bit included, are now central. |
| D-13 | `backwards`, not `reverse` | Kept. |
| D-14 | Window-relative sizes | Kept in spirit: sizes can be relative (section 6.2). |
| D-15 | Restart markers | **Superseded by D-22** (JPEG-only concept). |
| D-16 | `glitchrx serve` shape | Kept. |
| D-17 | Access token | Kept. |
| D-18 | Preview pipeline | **Revised by D-26.** Seeds still travel as JSON strings. |
| D-19 | Preview speed | **Revised by D-26 and D-27.** |
| D-20 | GUI step switch | Kept. |
| D-21 | Gate and the web GUI | Kept. |
| D-22 | **Raw pixels only** | Effects operate on the decoded image as a raw buffer of interleaved RGB bytes, like an uncompressed TIFF. JPEG byte glitching (scan parser, safe/raw mode, restart markers, header-safe tests) is removed from the live code and kept at git tag `archive/jpeg-bytes`. Phil's call, 2026-11-21. |
| D-23 | **Audacity sample encodings** | Each step reads the bytes as audio samples in a chosen encoding, as Audacity's Import Raw Data does: 8-bit unsigned (default), 8-bit signed, 16-bit and 24-bit signed (little or big endian), U-law, A-law, with 1 or 2 channels (section 5). All four tested encodings looked useful (Phil, 2026-11-21). |
| D-24 | **Audacity math, no `--reverse`** | Effects work like Audacity's: samples become floating-point audio, the effect runs, and the result is clipped back to the encoding. This gives the saturated look but loses information, so exact inversion and `--reverse` are dropped. Undo in the GUI works from recipes as before. Phil: "whatever it takes". |
| D-25 | **Deterministic floating point** | Same input, recipe and seed still give the same bytes on every machine. Effect math uses IEEE f64 with basic operations only (`+ - * /`, `sqrt`, comparisons). No `sin`, `exp` or `pow` from the platform math library in sample loops, since those can differ by a last bit between systems; oscillators use our own polynomial sine. Per-effect `VERSION` and golden-hash tests stay. This replaces "integer math only (Q8)". |
| D-26 | **Preview at screen resolution** | Live previews bend a screen-sized copy of the image, with sizes and delays scaled to match (section 9.2). Close to the export, not byte-identical. Exports always run at full resolution. This trades exact WYSIWYG for about 10-20 times less work per preview. Amended by D-40: once changes stop, the preview settles to exact by itself. |
| D-27 | **CPU limits, no GPU** | No GPU: Audacity's echo and reverb feed back on themselves, so each sample depends on the previous one, which GPUs cannot speed up; GPU float results also vary by hardware, which would break D-25. Instead: screen-resolution previews (D-26), cancelling stale renders mid-way, capped slider ranges, and a preview time budget (section 9.2). |
| D-28 | **Output is a normal image** | The glitched pixels are saved as uncompressed TIFF (default, for Phil's Photoshop masking), PNG, or JPEG (quality 95). There is no "glitched file itself" any more: the pixels *are* the result. |
| D-29 | **Recipe-wide encoding** | A recipe sets `encoding` and `channels` once, like Audacity's import dialog; any step may override them. Claude's call, delegated by Phil. |
| D-30 | **Sizes mapped from full resolution** | Found while measuring preview fidelity in 2b. Scaling byte counts by the area ratio misplaces things twice: a third of a row at full size became a twelfth of one in a quarter-size preview, and the byte remainder (the color rotation) came out arbitrary, so `reverb` previews had different colors. Every size and hit position is now worked out at full resolution and mapped into the preview by rows (height ratio), the rest of the row (width ratio) and the 0-2 byte phase (kept). Hits are drawn as a fraction of the free space. Measured mean preview error at defaults, quarter size: 1.5-5.8 per byte for every effect except `reverb` (10.3, against an effect strength of 30); `tests/fixtures.rs` prints the table. The remaining gap is inherent: a delay that wraps past a row moves its ghost down one row, and a preview row stands for several full rows, so long feedback tails drift. 2c can offer a full-resolution preview on demand. |
| D-31 | **2b deviations** | (1) Decoding and encoding live in one `codec.rs` rather than `decode/` plus `encode.rs`; each format is small. (2) `reverb` has no `width`: it only applies to joint stereo processing, and channels are processed separately (section 5). Can be added with a stereo filter in 2d. (3) Screen-resolution previews and cancellation are already in the server (pulled forward from 2c), since the 2a cache did not fit rasters. (4) Fixtures dropped the restart-marker JPEG and added PNG, TIFF, CMYK, ICC and orientation variants. |
| D-32 | **2c GUI choices** | (1) An effect palette of icon buttons replaces the effect dropdown; Phil picked the icons from a contact sheet (echo mountain, delay copy, reverb iteration-cw, amplify megaphone, invert eclipse, bitcrush blocks, backwards rewind, shift move-horizontal, shuffle orbit, stutter drum). (2) Placement is always shown, not folded away ("that's where the juice is"); the region is one two-handle slider that shades the preview outside its band while dragged. (3) **Shake**: random settings for a step's own parameters, drawn from the middle 80% of each slider (sizes in rows), separate from re-rolling the seed. (4) **Exact preview** on demand (D-26 follow-up): full-resolution bend, then shrink. (5) Over budget, the server answers 503 with `X-Too-Heavy: 1`; the GUI keeps the last image and offers an exact render. (6) The dice is disabled when a step has nothing random (`random_within` in the registry). |
| D-33 | **2d effects** | (1) `phaser` and `wahwah` follow Audacity's algorithms, with the LFO period in picture units (rows) instead of Hz, and our own sine (`dsp::sin_turns`, range reduction in turns, Taylor to x^19). Swept coefficients are recomputed every 16 samples (Audacity: 20 and 30), which made them 4-9x faster with no visible steps. (2) The phaser cannot be previewed at scale: its all-pass stages act as delays of a few samples, and which color bytes they mix depends on that delay modulo 3, which a smaller raster cannot reproduce (measured error 28.6 against strength 13.9). Warping the stage frequencies made it no better. Instead the registry flags it (`exact_preview`) and the GUI renders exactly 600 ms after the last change. Wahwah previews well (8.5 against 36.9). (3) Low-pass filters over interleaved R, G, B bytes average the colors into grey, so channels gained a third choice, `3`: with `u8` each color is its own channel, as in Audacity's raw import with 3 channels. (4) `speed` resamples whole pixels by default (`step=pixel`). (5) Default tuning is postponed. |
| D-34 | **PWA pass** | The GUI installs to the home screen: a web app manifest, icons rendered from one SVG (`web/public/icon.svg`, an eclipse sliced into shifted scanlines, generated by `scripts/icon.py`; `scripts/icons.sh` makes the PNGs, which are committed; Phil: fine for now, iterate later), iOS meta tags, theme colors that follow the toggle, and an HTML launch splash. (1) The manifest and icons are public, since browsers fetch them without cookies; everything else still needs the token. (2) A browser without the token gets a sign-in page with one field, because an iOS home-screen app may start with its own cookie jar. (3) On touch devices, exports go to the share sheet via a Save button (sharing needs a fresh tap, and a full render outlasts the one that started it); a plain download in a standalone app could open the file with no way back. (4) No service worker: the app is useless offline, and a cache would only risk serving a stale GUI after an upgrade. (5) Status bar style `default`, since iOS reads it once at launch and `black-translucent` would hide the clock on the light theme. No per-device iOS startup images; the HTML splash covers the load. |
| D-35 | **2e desktop app** | (1) Tauri 2 (stable 2.11; 3.0 is alpha), crate `glitchrx-desktop`. The app starts the `glitchrx-serve` router in-process on `127.0.0.1:0` with a random per-launch token, and opens a native window on that URL. One code path for the LAN GUI and the desktop. (2) The page gets no Tauri IPC. Native dialogs come from the server side: a `Dialogs` trait in `glitchrx-serve`, implemented with `tauri-plugin-dialog`, behind `/api/desktop/open` and `/api/docs/{id}/save-as` (404 in `glitchrx serve`). (3) Save as: the system dialog's "replace?" confirmation counts as `--force` for that file; the input is still never written, and the recipe beside it is never replaced. (4) Linux install is user-local (`scripts/install-desktop.sh`: `~/.local/bin`, a launcher entry named after the binary to match the Wayland app id, hicolor icons). `deb`/AppImage bundling is configured for later (needs the Tauri CLI). (5) The workspace gate now builds the desktop crate (needs `webkit2gtk-4.1`). macOS next, on Apple Silicon. |
| D-36 | **Pixel sorting** | (1) Effects belong to a group, `audio`, `data` or `pixel`, reported by the server; the palette shows them as three sections (Phil: pixel sorting "is a totally different kind of glitch art", so it gets its own). (2) Pixel effects see whole RGB pixels in two dimensions: their windows cover whole pixels and the window's position in the raster is passed in, so a sort can find its columns. Encoding and channels do not apply and the GUI hides them. (3) `pixelsort` is the classic ASDF sort, matched to `samples/examples/PENN-6076-small-pixelsort.jpg`: each column (or row) is cut into runs of pixels whose brightness lies between `low` and `high`; pixels outside the band stay and break the runs; each run is sorted by brightness, hue or saturation, highest first by default; `max` caps run length. Integer Rec. 709 luma and a stable sort keep it deterministic. Defaults are a first guess; tuning is with the rest. (4) Where runs break depends on texture that a shrunken preview averages away (preview error 22.8 against strength 40.7), so it is `exact_preview`, like the phaser. It sorts 24 MP in about 0.4 s. |
| D-37 | **Masks** | (1) Per step, stored in the recipe as operations (components), not pixels: `brush` (a set of strokes, each with points, size and hardness, some of which may `erase` that brush's own paint), `linear` gradients, `radial` circles (hard-edged by default, an optional `hardness` fades them inward; Phil: "the feather should be what makes it fade"), and `brightness` ranges (read from the picture as it arrives at the step). Each is added, subtracted or intersected with the mask so far, starting from empty; then `invert` and `feather` (three box blurs, about a Gaussian). (2) Positions are fractions of the picture and sizes fractions of its longer side, so a mask lands in the same place on a phone preview and on the export (measured preview error 1.8 against strength 62.8). (3) After the step runs, its result is blended over its input: `out = in + (out - in) * mask * opacity`, rounded. A mask can only soften the step's own change, never add one, so it never writes outside the step's windows (tested). (4) In the GUI, Paint in / Paint out sets `invert` (Phil's "masking in a glitch or masking out the glitch"); intersect operations are kept last, so a brightness limit restricts everything painted; the overlay comes from the server (`/api/docs/{id}/mask`), so what is shown is exactly what renders. (5) Recipe version 3; version 2 loads unchanged. (6) Every component stays editable (Phil, 2026-11-22: "I can't seem to readjust the first one I put down"): in the GUI one is active at a time, a radial or linear is adjusted by its handles, and a brush keeps adding strokes. That is why a brush's eraser only reaches its own strokes; to cut into everything, add a brush that subtracts. The first cut of v3 had one `stroke` op per stroke; it never left the phase branch, and the GUI folds such masks into brushes when it loads them. (7) Each component has its own `opacity` and `feather` (Phil: "when a mask is active and I adjust feathering or opacity, it should only adjust that mask's settings"). Feather blurs the component's own coverage before it joins the mask. Opacity moves the mask that share of the way toward the full combination, which for add and subtract scales the shape, and for intersect limits only partly instead of darkening everything. The mask-wide feather is gone; a recipe that still has one is refused rather than rendered without it. The step's own opacity and Paint in / Paint out apply on top. (8) In the GUI a long press (or a shift, cmd or ctrl click) selects several components; opacity, feather, Copy and Cut act on all of them, and Paste adds copies to any step's mask, so Cut then Paste moves parts between steps. Dragging between steps is parked: the cards are a screen apart on a phone. |
| D-38 | **Opacity, strength** | Every step has `opacity` (0-1, a step key like `encoding`), which blends the whole result over the input; it also works from the CLI (`--echo opacity=0.5`). Phil asked whether a strength slider and an opacity slider are the same idea: for most effects they are close, and opacity is exact and effect-independent, so it ships now. Per-effect strength macros (one slider driving several parameters) wait for the tuning pass, where they need Phil's eye. |
| D-40 | **Previews settle to exact** | Phil, 2026-11-22: exports did not match what he had liked on screen. Pixel-level texture cannot scale with the screen-sized copy (a 1 px pattern is 1/1170 of a phone preview but 1/5500 of the export), so 600 ms after the last change the preview settles to a full-resolution render shrunk to the screen: exactly the export. Measured 0.3-1.6 s on 20-26 MP samples (16 cores). The Make exact button is gone; the status bar says approximate or exact. Later idea: a recipe "work size" (glitch at a chosen resolution, then scale up with hard pixels) would let the chunkier preview look export at full size. |
| D-41 | **New photo, old steps** | Opening another photo while the stack has steps asks: Keep steps, or Start fresh (the main button, undoable). "Don't ask again" remembers the choice on that device, and Presets holds the setting (until Phase 4's Settings). Presets are the way to reuse a look on purpose (agreed with Phil, 2026-11-22). Restoring the last photo after a reload does not ask. |
| D-42 | **Zoom** (Phase 4a) | (1) A zoomed view shows the whole-photo preview enlarged, with a sharp patch on top: the part on screen cut from the full-resolution render, asked for 150 ms after the view holds still. No part of a picture can be bent on its own, since effects run along the whole raster, so a patch is always exact. (2) The server keeps two full-resolution rasters per photo being worked on: the picture just before the step being edited (a first render guesses the last step) and the last finished render. On a 6000 x 3750 photo, editing a light last step after a phaser went from 2.0 s to 0.35 s per exact render, a pan's patch takes about 7 ms, and exporting what was just shown takes 29 ms instead of a full run. Opening another photo frees the others' rasters. Crops and whole-picture previews cancel only their own kind. (3) 100% shows one photo pixel per device pixel, as in Lightroom; zoom goes to 800%, and past 100% pixels show as squares. (4) Masking: one finger works the tool and two fingers pinch and pan; the zoom stays put between strokes. The brush is sized against the screen, as in Procreate, so zooming in paints finer lines; its setting is its size at fit. Positions are kept to 1/100,000 of the side (was 1/10,000) for strokes painted at 800%. The mask overlay stays at screen resolution, soft when zoomed. |
| D-43 | **Rectangles and pen paths** (Phase 4b) | (1) Two more mask components. `rect`: `center` (fractions), `size` (width and height as shares of the longer side, so a square stays square on any picture) and `angle` (degrees, clockwise, left out when 0). `path`: a closed outline of `points`, each `[x, y]` (a corner) or `[x, y, hx, hy]` (a smooth point whose handle bends the side after it; its mirror bends the side before, so the outline passes through smoothly, as with Photoshop's pen). The last point joins the first. (2) Both are filled with exact area coverage (`fill.rs`, the signed-area accumulation font rasterizers use): each pixel gets the share of it inside the outline, so edges are anti-aliased and crisp, and feather softens them like any component. Paths that cross themselves fill by the nonzero rule. Curves are flattened to within a tenth of a pixel (Wang's formula). Rotation uses `dsp.rs`'s sine, so all of it is basic f64 operations (D-25); a golden hash covers a turned rectangle and a curved path that runs off the picture. (3) GUI: a rectangle's corners resize it against the opposite corner, a handle 30 px above its top edge turns it (settling on multiples of 45 within 2 degrees; shift for 15 degree steps), inside moves it, and a drag elsewhere draws it again at the same angle. A pen path is drawn by tapping points; dragging while placing one pulls out its handle; tapping the first point (or Finish, Enter, Esc) ends drawing. Afterwards a point drags, the picked point shows its handles, a tap on a side adds a point (smooth on a curve, keeping its shape), inside moves the whole path, and the card offers Corner / Smooth and Remove (or Delete). Each placed point is one undo step. |
| D-44 | **WebP and AVIF export** (Phase 4d) | (1) WebP through libwebp (`libwebp-sys`, built from its bundled source): lossy with a quality (default 90) or lossless; the color profile goes in an ICCP chunk; at most 16383 px a side (the format's limit), which the dialog checks first. (2) AVIF through ravif/rav1e, pure Rust, assembly off (no `nasm` needed; turning it on later is about twice as fast and gives the same file): quality (default 80) and speed 1-10 (default 6). rav1e makes one tile per thread and tiles change the file, so the thread count is fixed at 8: the same input and settings give the same bytes on any machine. (3) AVIF holds no ICC profile, only color codes. sRGB and Display P3 (found by the profile's name) are written as codes (P3: primaries 12, sRGB transfer); any other profile is dropped with a warning in the CLI and a note in the dialog. (4) JPEG gains a quality setting (default 95, as before). (5) CLI: `--format webp\|avif`, `--quality 1-100`, `--lossless`, `--avif-speed 1-10` (not `--speed`, which is the Change Speed effect). (6) Timings on a 22 MP photo (whole run, one bitcrush step): TIFF 0.7 s / 65 MB, PNG 0.7 s / 17 MB, WebP lossy 2.1 s / 5.7 MB, WebP lossless 5.3 s / 4.9 MB, AVIF speed 10 2.7 s / 4.6 MB, speed 6 11 s / 4.0 MB. (7) The dialog says that lossy compression smooths fine glitch texture. WebP and AVIF are not read as inputs (parked). |
| D-45 | **Settings, library and export folders, Save As** (Phase 4c) | (1) A Settings sheet (the gear, which replaces the theme button): Appearance (Light, Dark, System), the library folder (what Open browses) and the export folder (where Save As starts), and the new-photo choice (moved from Presets). (2) The folders are kept by the server in `~/.config/glitchrx/config.toml` (`--config FILE` to move it), so every device shares them, and are picked with a folder browser that never leaves the server user's home folder; the browser sees them only as paths relative to home. A folder that has gone, or lies outside home, is dropped on load with a warning. `--root` still decides what Open browses for that run, and the sheet says so. The theme and the new-photo choice stay per device. (3) Save As (browser): a folder (default: the export folder, else the library) and a name, prefilled with the photo's next free `-glitch` name there. The name is one file name (no folders, no leading dot); the format's extension is added. It never overwrites: a taken name is refused (409) before rendering, and the dialog says so. The desktop app keeps its native Save dialog. (4) The export format and its settings are remembered per device. |
| D-46 | **Preset groups** (Phase 4e) | (1) Steps added from a preset, or a preset used in place of the recipe, form a group in the stack: a tinted panel labelled "From preset NAME" with its actions below (Revert, Update preset, Ungroup) and arrows to move it. (2) The group keeps the preset's steps as added (its base). It is modified when its steps that are switched on differ from the base, compared in the preset's own terms: a step's encoding and channels are spelled out against the preset's settings, so pins added to fit another recipe do not count, while a changed recipe-wide encoding does. Modified is worked out, not stored, so undo and setting a value back clear it. Turning a step off, reordering inside the group and removing a step all count. (3) Revert puts the base back in place (removed steps return, switched-off ones are replaced). Update preset asks, then writes the group's steps that are on to the preset file in its own encoding and channels, and they become the new base. Both are undoable in the stack; undoing an Update does not change the file back. (4) A group's steps stay together: they move only inside the group, a loose step hops over a whole group, and the group moves as a block. Duplicating a grouped step keeps it in the group. Ungroup keeps the steps and drops the label. (5) Groups live in the GUI's state (history, this device's saved recipe) only; recipes sent to the server or saved to files are unchanged. |
| D-47 | **Edit mode** (Phase 5a) | Phil wanted to reorder collapsed steps and select several at once, suggesting arrows, drag and drop, or press-and-hold. Chosen: an Edit button in the Steps header, as in iOS Mail and Reminders (press-and-hold and dragging whole cards both fight with scrolling on a phone). In Edit mode each step is one line: a circle to select it, its icon and name, and a grip on the right to drag it; a preset group keeps its panel and has a grip of its own. Selected steps can be duplicated (new seeds) or removed together, one undo each. Dragging uses the arrow buttons' moves, so groups stay whole; a row swaps with its neighbor once the finger passes the neighbor's middle (measured on the neighbor, so a tall group cannot make it bounce), the list scrolls near its edges, and a drop is one undo. The finger is followed on the window: a swapped row's element moves in the DOM and loses its pointer capture. The arrows stay on each card. |
| D-48 | **Work size** (Phase 5b) | Phil asked for preview-resolution buttons, having seen that effects look different at different resolutions. They do because pixel-level texture cannot shrink with the picture (D-40), so a preview resolution would not change what is exported. The size the steps run on is made a recipe setting instead. (1) `work_size` (the longer side, at least 64 px; never enlarges): the image is shrunk to it with the core's integer box filter, then the steps run on that canvas, measuring their sizes against it. Coarser texture and faster renders; at sizes no larger than the preview it is shown whole, so the live preview is already exact. (2) The file is the canvas size, or with `scale_back`, enlarged to the original size by repeating pixels (nearest neighbor, integer arithmetic), so the coarse texture stays crisp. (3) GUI: Full, 4K (4096), 2K (2048), 1K (1024) in the photo toolbox (D-62; sizes not below the photo's are greyed out), undoable like any edit; the export sheet offers the two output sizes; the status bar shows both sizes; 100% zoom is a canvas pixel. The original (press and hold) is the unbent canvas, so before and after show the same pixels. (4) CLI: `--work-size N`, `--scale-back`. (5) Recipe version 4. The server keeps one shrunk canvas per photo (the image itself at full size, not a copy) and clears its render caches when the work size changes. |
| D-49 | **Adjustments** (Phase 5c) | Phil asked for basic photo tools as steps with masking and opacity, with the scope kept tight. A fourth effect group, `adjust`, of ordinary steps: they take opacity, masks and placement (hits default 0, the whole picture) and work on whole RGB pixels like pixelsort, so encoding and channels do not apply. (1) `levels`: black, white, gamma, output black and white, optionally one channel. (2) `curves`: points `IN:OUT/...` (0 to 255, 2 to 16, inputs rising; `/` because commas separate CLI parameters), a new parameter kind `curve`, joined by a monotone cubic (Fritsch-Carlson), so the curve never overshoots its points; flat beyond the end points; optionally one channel. (3) `hsl`: hue turn in degrees, saturation and lightness -100 to 100, whole picture (no per-color ranges); greys stay grey. (4) `balance`: one tone range per step (shadows, midtones, highlights; weights from the quadratic Bernstein polynomials of Rec. 709 brightness), red/cyan, green/magenta, blue/yellow, and `luminosity=keep` (default) restores brightness. Three tone ranges in one step would be nine sliders; a step per range keeps cards short, and duplicating a step is quick. Defaults first did something visible, as every effect's do (gentle contrast, an S curve, +30 saturation, a warm midtone tint); since D-58 they start neutral. Determinism (D-25): basic f64 operations; `ln` and `pow` added to `dsp.rs` (atanh series, and exp of y ln x), and `sqrt`, which IEEE 754 rounds correctly; levels and curves compute a 256-entry table per step. GUI: an Adjust section in the picker, a curve editor (gestures as in D-88, text form below), no Shake for adjustments (random black and white points can cross). |
| D-50 | **Crop** (Phase 5d) | Not a step: steps keep the size (D-2), and their masks, placement and seeds measure against the picture they get. A recipe-wide `[crop]` (x, y, w, h as shares of the upright photo) is the first stage of the canvas: crop, then work size (D-48), then the steps, then `scale_back` (to the crop's size). Shares become pixels by rounding each edge (floor(share x n + 0.5), at least one pixel, inside the photo), the same in the core and the GUI. Masks are shares of the whole photo, so they stay on it when the crop changes (D-52); placement is measured on the canvas. GUI: a crop button beside the zoom button opens a crop mode on the whole, unbent photo (outside the crop there is nothing bent to show): a frame with thirds lines, corner handles, edge handles when free, drag inside to move; ratios Free, Original, 1:1, 5:4 and 16:9, turned with a portrait/landscape switch (labels follow: 4:5, 9:16), starting the photo's way round; choosing one fits the largest frame of it, centered on the current one. Done (or Enter) applies it as one undoable change; Cancel (or Escape) leaves things as they were; Reset frames the whole photo, which removes the crop. CLI: `--crop X,Y,W,H`. Kept in recipe version 4 (not yet released outside this phase, so no version bump). |
| D-51 | **Picking up old edits** (Phase 5e) | Phil could not find how to continue from a recipe saved with an export; on iOS the file picker cannot see the server's folders. (1) Recipes carry an optional `source`: the file name (no folders) of the photo they were made on. Saves, downloads and the CLI's `--save-recipe` write it; presets do not (they belong to no photo). It changes nothing in the output. (2) The server finds `.recipe.toml` files in the library (or `--root`) and the export folder, up to three folders deep and a few thousand entries per folder, newest first. Read-only, confined to those folders, files up to 1 MB. API: `GET /api/recipes`, `GET /api/recipe?place=library|export&path=`. (3) A recipe matches a photo when its `source` is the photo's name, or (older recipes without one) when its file name is the export name: `photo-glitch`, `photo-glitch-N` or `photo`. Opening a photo returns its matches in `DocInfo.recipes`. (4) GUI: a banner over the photo, "Continue from NAME", with Continue (load the newest, replacing the steps; undoable), More (all of them) and Not now. The export sheet's Recipe section has "Saved on the server", which lists every recipe, those made on this photo first. Matching by name can only guess for recipes saved before `source`, and photos renamed since are not matched; the list still shows them. |
| D-52 | **Masks belong to the photo, not the crop** (Phase 6a) | Phil: masks must stay in place when cropping. Mask positions are shares of the whole, uncropped photo, and lengths (brush size, rectangle size, feather) shares of its longer side, so a crop never changes them and they cannot run into the limits `validate` checks, however tight the crop. To render, the core moves a mask onto the canvas (`mask::Frame`, from the crop in whole pixels): positions shift by the crop's corner and scale by photo size over crop size, lengths by photo longer side over crop longer side; in pixels that is just a shift. Previews, exports, the mask view and the CLI all go through `Recipe::prepare_for(photo size)`. The GUI's painter measures against the rectangle where the whole photo would sit on screen (reaching past the crop), so what it records is already a share of the photo; the server's mask view is drawn over the canvas. New components are laid out on the visible canvas and then converted, so they appear in the middle of the crop. Without a crop nothing changes. Placement (`region`, `hits`) is still measured on the canvas: it is a share of the raster's bytes, which has no place on the photo. |
| D-53 | **Curves editor: grid and histogram** (Phase 6b) | Phil asked for a grid (to look at, not to snap to). Eighths, with the quarters stronger. Behind it, a histogram of the picture as it reaches the step, as in Photoshop: `POST /api/docs/{id}/histogram {recipe, step, max_w, max_h}` returns 256 counts each for red, green, blue and brightness (Rec. 709 with integer weights), measured on the cached preview of the steps before it, so it costs almost nothing. The editor shows the channel the step changes (brightness for all three), scaled to the tallest level other than 0 and 255, where clipped pixels pile up, and refreshes a moment after each new preview. |
| D-54 | **Color ranges for hsl** (Phase 6c) | `range`: all (default), reds, yellows, greens, cyans, blues, magentas; one per step, like balance's tones (D-49). A pixel's share is its closeness on the color wheel to the range's center (full within 15 degrees, fading out by 45, so neighbors overlap and orange is half red, half yellow) times its colorfulness (full from a chroma of 1/8), so greys, whose hue is arbitrary, never change. The result moves that share of the way from the pixel to its adjusted color. `range=all` is exactly the old algorithm, so the effect's version and golden hashes stay as they were. |
| D-55 | **Sliders know their default** | Phil, 2026-11-23: the reset button above a slider vanished at the default, so the row changed height and the slider jumped under his finger. Sliders now have no reset button (Phil: one way to reset is enough): a small tick under the track marks the default, the thumb snaps onto it within 1.2 % of the track, and a double tap (or double click) on the slider resets it. Fields without a slider (curves, region, color dots, sizes in bytes or pixels) keep the button, which stays in place, dimmed, at the default. The double tap is detected by hand from pointer events, since iOS does not reliably send `dblclick` to a range input, and the second tap's own movement is ignored. |
| D-56 | **Every effect starts on the whole picture; bands are a choice** | Phil, 2026-11-23: seven effects (amplify, backwards, invert, shift, shuffle, speed, stutter) opened with bands across the picture. All now default to `hits=0`, and the Placement section has a **Bands** switch: off covers the whole region; on scatters the step in 4 seeded bands (or as many as it had) and shows hits, length and the seed. Recipes do not write defaults out, so the seven effects went to version 2, and each effect has `upgrades`: a version 1 step that relied on the old default gets it written in (`hits`, `len`) when read, by the core for files, presets and the CLI, and by the GUI for the recipe it keeps in the browser. Old recipes replay exactly. Two effects cannot be previewed at scale over the whole picture (shuffle's block permutation, stutter's copied first row); their live preview settles to the exact render once you pause (D-40). |
| D-57 | **Several color ranges at once; color dots** | Phil asked for a row of color dots instead of the dropdown, with several on together. A new parameter kind, `set`: `all`, or words from a fixed list joined by `+` (`range=reds+blues`), any order. hsl adds the shares of the chosen ranges (at most 1), so neighbors together take the color between them fully. In the GUI each range is a dot in its muted Gruvbox color: tap on, tap off; none on is all colors. A single range or `all` gives the same picture as before, so hsl keeps its version. |
| D-58 | **Adjustments start neutral** | Phil, 2026-11-24: color balance opening at 12, 0, -12 reads as a mistake; an adjustment should start at zero and be moved from there, like Photoshop's. levels (black 0, white 255), curves (`0:0/255:255`), hsl (saturation 0) and balance (0, 0, 0) now change nothing when added. The other effects keep defaults that do something visible: a glitch that does nothing at first gives nothing to judge. All four went to version 2 with an upgrade (D-56) that writes the old defaults into older steps, so old recipes replay exactly; the tests run them with the old values, and their golden hashes did not change. |
| D-59 | **Full view** | Phil asked for a way to see the photo bigger. A tap on the photo (once the double tap's window has passed, as in Photos), or a swipe down on the panel's grabber when it is not expanded, hides the top bar and the status bar and lowers the step panel to just its grabber, so the stage fills the screen; another tap, a tap or pull up on the grabber, or Esc brings them back. (At first a corner button did this and the panel went away entirely, leaving nothing to pull back up; Phil, 2026-11-24.) The grabber now swipes: up expands the panel, down shrinks it, then hides it; a tap still toggles. CSS only: the Fullscreen API does not work on the iPhone for anything but video. The panel follows the finger while dragged and the photo scales with the stage; on release it eases (0.38 s, an iOS sheet's curve) to the nearest place, or one place on after a real swipe, and the bars slide away rather than vanish. Grid rows animate only between sizes of the same kind, so the bars are measured and their rows written in pixels, and the stage and panel as shares in fr out of 100. A sharper render waits until the stage holds still. Not while masking or cropping, which need the top bar. The resume banner hides in full view. |
| D-60 | **Levels editor** | Phil wanted the classic levels view, which is also shorter than five sliders. As in Photoshop: the histogram of the picture reaching the step (as in curves, D-53), with the clipped ends shaded; an input strip under it with black, midtone and white handles; an output strip with its two handles between their numbers. Dragging anywhere on a strip moves the nearest handle; a double tap puts it back on its default; handles take the arrow keys. The midtone handle sits where an input comes out half way, `0.5^gamma` of the stretch, so it keeps its place in the stretch as black and white move, and dragging it left lightens. Black and white stay two levels apart, so the midtone has room. `channel` stays an ordinary field. |
| D-61 | **Remembered pictures** | Phil asked for switching a step off and on to be about as quick as holding for the original. Steps run in a chain, each on the output of the one before, so there is no per-step layer to show or hide: switching off step 2 changes what steps 3 and 4 make. What can be kept is whole results. Renders are deterministic (D-25), so the browser keeps the last 24 exact pictures (up to 64 MB) keyed by photo, render size and the recipe as sent, and shows one at once, without a request, when the recipe comes back to it. Switching a step back on, or off again, is then instant and exact; the status bar says "remembered". The first switch still renders, and its exact render follows after 120 ms instead of the 600 ms that waits out a slider. A result from an older change that arrives after a remembered one is dropped. |
| D-62 | **Photo toolbox** | Phil found the crop button, the magnifier and the work size distracting on the photo while editing. They move into a toolbox card at the top of the step panel, above the encoding: crop and zoom as icon buttons (zoom shows the percentage while zoomed in), the work size as a segmented control on the right, one row. Nothing floats over the photo now but messages and the resume banner. The full view button went with them; a tap on the photo does that instead (D-59). |
| D-63 | **Project files** (Phase 7) | Phil wanted an edit to open on any device, as a `.psd` does, without carrying the original and the recipe around separately. A zip container (the OpenDocument pattern) holding the original, the recipe and a JPEG preview; section 8.1. The extension is `.glrx` (Phil: four letters, and closer to the name). The original keeps its image data exactly, so replays match, but loses its location. A project may be saved over, after a confirmation or `--force`: the rule that inputs are never written protects photos, and a project is a working file. |
| D-64 | **Pull** (Phase 8) | Phil asked for a manual way to push pixels around, like a crop-style mode, but as a step that switches on and off and takes a mask. Strokes stored in shares of the photo, rendered through a fixed-size displacement map, hard pixels by default; section 8.2. Pull only; twirl and others later. |
| D-65 | **New folder** (Phase 8) | Phil, 2026-11-24: when saving on the server he wants to make a folder there and then (a `projects` folder, a folder per format), by his own choice; the app never sorts files into folders by itself. The folder browser that Save As and Settings share gains a **New folder** button: a name, then the folder is made inside the one being shown and opened, ready to save into. Same rules as a file name in Save As: one name (no slashes, no leading dot), never outside the server user's home folder, and an existing name is refused (409) rather than reused silently. Only a folder is made: nothing is moved or renamed, and an empty folder is left for the user to remove. Permissions are not a new risk: the server already writes files under home as the user it runs as, and making a folder there is the same right; a folder it may not write in gives a plain error. |
| D-66 | **Hold for Edit mode, icon bars, one export name, download links** (Phase 8) | Phil, 2026-11-24. (1) Edit mode has no button: holding a step's header (not its switch) for 0.45 s turns it on, and holding a row (not its grip) turns it off; Done stays. D-47 had passed on press-and-hold because it fights with scrolling; here a press that drifts more than 10 px, or that the browser takes for a scroll, cancels the hold, and the click after a hold is swallowed so it never also taps. The Steps header says "Hold a step to edit the list". (2) The Steps header's dice and Clear go. The dice moves into Edit mode's bar, where it re-rolls the selected steps, or all of them with none selected, and the status bar says how many changed; Clear is Select all and Remove. (3) The card's Up, Down, Duplicate, Remove row and Edit mode's bar are icons only (the selection box is a checkbox: empty, partial, all; the count sits in the middle). Holding an icon shows its name in a bubble, as iOS toolbars do; a mouse gets the title tooltip. The dice looks dimmed when nothing is random but still answers, to say why. (4) Export has one Name, at the top, for Download, Save next to original and Save As; it suggests the next free name and stops following the folder and format once typed over. Save next to original adds `-1`, `-2`, ... when the name (or its recipe) is taken; Save As still refuses a taken name. (5) Downloads are links: the server holds the finished file for 10 minutes at `/api/downloads/{id}/{name}` (128 random bits; at most 6 files, 768 MB) and the page follows the link, instead of a `blob:` URL that Firefox on iOS saves under the blob's id. The link needs no cookie, so a download manager fetching it outside the page still can; making one needs the token. A recipe download goes the same way. |
| D-67 | **Pull pins** (Phase 8) | Phil, 2026-11-24, after first using pull: more control, keeping the freehand drawing. A grid over the photo; a point snapped to it is picked up and stretched elsewhere, and can be picked up again, redirected or put back. Phil chose: the grid shown as dots or lines (or off, as he first imagined it), its spacing and the pin's reach as separate settings, and pins inside the pull step's card rather than a step of their own (one mask and one blend for both). A pin is built as a full-strength straight stroke run after the strokes (not a sum of weighted offsets, which folds the picture over itself once a move exceeds the reach); see 8.2. Recipe version 6. |
| D-68 | **Pull: one list, brushes, a card that stays put** (Phase 8) | Phil, 2026-11-24, after using pins: the card was hard to follow (Done twice, the settings vanished on Done, no clear way to start a new pin while one was selected), and a stroke drawn after moving pins went under them. (1) Strokes and pins are one list in the order made, so whatever is done last goes on top; a pin dragged again comes to the top too (tapping it does not), and its home then marks what it picks up in the picture as it is shown. (2) Strokes belong to **brushes** (Phil chose groups that resize together): drawing with a brush selected adds to it, with its size and strength; New starts another. Every stroke has a marker where it ends; tapping one selects its brush, and the sliders then change all its strokes. (3) The card is the same in and out of pull mode: Draw or Pins, what the sliders change ("Selected brush, 3 strokes", "Selected pin", "New brush", "New pin"), New, then the tool's settings. Done is in the top bar only. Clear all is gone, and there is no Delete all: only "Delete this pin" or "Delete this brush", while one is selected (Phil). (4) A Markers switch in Draw hides the markers (Phil liked the idea). Recipe version 7: `[[step.pull]]` holds both kinds (a stroke has `points` and maybe `brush`, a pin `from` and `to`); version 6 files load with their pins after their strokes, the picture they made. |
| D-69 | **Crop the result** | Phil, 2026-11-25: he wanted to crop over the glitch he had made, but the crop runs first (D-50), so cropping re-bends a narrower picture and the glitch changes. The crop editor gains **Crop the: Photo \| Result**. Photo is D-50 as before. Result runs every step on the whole photo (shrunk to the work size) and cuts the frame from what they give, after `scale_back`: the glitch inside the frame stays exactly as it was, and moving the frame re-runs nothing (it is not part of the canvas's framing, so no cache drops). Masks and pulls are unaffected, since the steps see the whole photo. In the editor, Result shows the whole glitch under the frame; Photo the unbent photo. Recipe-wide `crop_result = true` beside `[crop]`, version 8; `--crop-result` on the CLI (needs `--crop`). The server frames live previews (rendering the whole canvas larger so the frame fills the box, at most 8192 px), exact previews, the original for compare and the mask view; zoomed views are measured within the frame. Files are written as the oldest version that holds them, so only a recipe that crops the result is version 8 and everything else still opens on version 7 builds. On a phone the crop editor takes the whole screen (the bars and the panel slide away), and its button reads Crop rather than Done (Phil). Rejected: a crop step placed anywhere in the stack, since a step that changes the size breaks D-2 and moves every later mask and pull. |
| D-70 | **Polish from Phil's use, 2026-11-25** | (1) Open's two buttons are equal and neutral, **From Device** and **Open .glrx**: Phil picked a project under the photo button, whose type filter makes iOS grey projects out, and took it for a bug. (2) Opening another photo drops the crop (undoable): a crop belongs to the photo it was made on, and the old frame sat over the new picture. Steps are kept or not as before. (3) Edit mode: the step held to start it comes in selected; a selected row shows a green ring inside its edge and sinks slightly (scale 0.975), animated, instead of changing anything about the layout. (4) **Save As may update a project** of the same name, after "Update NAME.glrx?": the rule that nothing is overwritten exists to protect photos (Phil: in the Audacity workflow, renaming extensions by hand is how originals were lost), and a project is a working file (D-63). The server answers the first try with 409 and `X-Replaceable: 1`, and replaces only a file that is a project by its first bytes; pictures and anything else are still never overwritten. (5) Follow-up, same day: a new crop starts on **Result** (what is on screen); an existing crop keeps its mode. The Steps header gets two buttons in place of the "Hold a step" hint: double carets that fold every card shut (pointing together) or open them all (pointing apart), and a pencil into Edit mode. Holding a step still works. (6) The encoding card and the photo toolbox sit side by side (encoding and channels on the left; crop, zoom and an info button above the work size on the right), with their notes in one line under both. The info button shows a note on work sizes there, inline like the encoding's description: the app has no popups, and on a phone one would cover what it explains. Version 0.2.0, with `CHANGELOG.md`. |
| D-71 | **Filters: low-pass, high-pass, band-pass, notch, Bass and Treble** (specced and built 2026-11-25) | Phil's first pick from the Audacity list in `docs/roadmap.md`, high-pass above all ("my favorite"). Five effects in a new Filters group, defined in 6.7. (1) Separate effects, as in Audacity, rather than one `filter` with a type: each is a button in the palette, which is how people find them, and they share one biquad module. (2) The cutoff is a distance (`size`: rows, px, % or bytes, the units delays use), not a frequency in Hz: an image has no sample rate, and "detail finer than 3 px" means something on a photo. A size scales with the work size and the preview like every other distance (6.2); one under 2 samples is clamped there, as no filter can reach past half the sample rate. That clamp, and Mono's color mixing (which depends on the size in samples modulo 3), mean a scaled preview cannot match the export, so the filters render exactly when the view pauses, as the phaser does. (3) Causal, one pass forward, as in Audacity: the phase shift smears to the right and down the rows, which is the databending look; a zero-phase (forward and back) option is left for later if wanted. (4) Our own code, from the published math (Robert Bristow-Johnson's Audio EQ Cookbook and Butterworth pole placement), not Audacity's: its filters use 32-bit floats and the platform's trigonometry, and results must be the same on every machine (D-25), so coefficients use `dsp.rs`. No dry/wet setting: the step's opacity is that (D-38). |
| D-72 | **Settings you can see, and a gradient that stays level** (Phil, 2026-11-25) | (1) A choice shows as a segmented control when its options fit a phone's card (up to five, short), so every option is in view; longer lists keep the dropdown. A size in `px` gets a log slider (1 to 2000 px) beside its text, as sizes in rows and percent already had. (2) A linear gradient mask's ends do different jobs: the dashed end turns and stretches it, settling on level and plumb within 4 degrees and on 45 within 2; the solid end (or its line) slides along the gradient without turning it. A tap on an end selects it (a ring) or lets it go, and a tap elsewhere lets both go; with both selected, dragging either moves the whole gradient. Shipped without hints in the UI on purpose: Phil tries it cold first, as a blind test. |
| D-73 | **A mask can be switched off** (Phil, 2026-11-25) | A switch (since D-75 the venetian-mask badge) turns the step's mask off and on without losing it, to compare the step with and without it. Stored as `off = true` in `[step.mask]`, read as no mask; the mask still opens for editing. Recipe version 9, written only when some mask is off (D-70's oldest-version rule), so other files still open on 0.2. |
| D-74 | **Hiding the overlay** (Phil, 2026-11-25; moved 2026-11-26) | While masking, an apple on the part being edited hides and shows the red overlay (rubylith), so the picture can be judged while working; handles and pins stay. Filled with the overlay's red (`--rubylith`, the server's tint) while it shows, hollow and struck through while hidden. The overlay shows the mask as drawn, ignoring D-73's and D-75's off switches (`Mask::as_drawn`), so a part switched off can still be seen and edited: the switches change the render, the apple the overlay. It replaces the Show mask switch at the foot of the Blend section (too far from the photo to find) and a first try, an eye in the top bar. Lucide has no apple-off, so `Slashed.svelte` strikes any Lucide icon through with an SVG mask. Not to be confused with D-73 and D-75, which change the render. |
| D-75 | **Icons in place of switches in the mask list** (Phil, 2026-11-26) | The mask section had run out of room, so controls became icons, reusing ones already in use. (1) The venetian mask is a switch: on a step's header it switches the step's whole mask (D-73), and (since 0.4.0) only there; beside each part it switches that part. Accent-filled when used, struck through and dim when off. A part switched off is left out of the mask as if absent (`off = true` on its `[[step.mask.op]]`, recipe version 9 like D-73), and stays editable. No recipe-wide switch, by design. The step's switch is the master: while it is off every part shows off, over each part's own setting, which it keeps, so switching the mask back on restores them; switching a part on while the mask is off turns the mask back on with only that part on (the others are set off, as the list showed). (2) Removing a part is a red trash can (destructive; undo brings it back) and does not end editing. (3) The part being edited has a check that ends editing, as the top bar's Done does, and tapping its row does the same (with several selected, a tap first narrows to that one); the Mask row with its switch and Edit / Done button is gone (tapping a part starts editing). (4) Add / Subtract / Intersect is a full-width segmented control under the part's sliders, not a menu in the row; the list shows a mode other than Add in the part's second line. (5) The notes under Paint in / Paint out and under each part are gone: the options read plainly. The pen's placing hint, which goes with its Finish button, stays. |
| D-76 | **Headings and More info on the top cards** (Phil, 2026-11-26) | The two cards above the steps get headings, **Encoding** and **Canvas** (the project's word for what crop and work size make: the picture the steps run on). D-70 (6)'s info button and the notes line under both cards give way to a **More info** disclosure (chevron down / up) at the foot of each card, which opens its note inside that card; the two open independently, and a card's height follows its own content. Considered and left out: a color space or CMYK / RGB control. Pictures are read as RGB bytes (CMYK TIFFs are converted on the way in, profiles pass through untouched), and the closest existing control, Channels (Mono / Stereo / RGB), is about how samples are grouped, so it stays with Encoding. |
| D-77 | **The token stays out of `ps` and the journal** (agreed 2026-11-25, built 2026-11-27) | `glitchrx serve` takes the token from, in order: `--token=SECRET`, `--token-file FILE` (its first line; a warning if others can read the file), the `GLITCHRX_TOKEN` environment variable (empty counts as unset), or a bare `--token`, which generates one. Setting `GLITCHRX_TOKEN` alone turns the token on, so a systemd unit passes it through `EnvironmentFile=` and no flag. Only a generated token is printed in full in the startup URL, since there is no other way to learn it; a supplied one prints as `?token=...`. Every source is checked for the URL-safe characters. Plain text in a `chmod 600` file stays: the server must hold the secret to compare it, and a random token is not a reused password, so hashing it buys little. |
| D-78 | **The file formats are named glitchRx** (Phil, 2026-11-27) | Before anything is registered, the names that travel inside files take the product name instead of the working name, glitcharaxia: the project media type is `application/vnd.glitchrx.project`, the manifest `format = "glitchrx-project"`, and recipes `format = "glitchrx-recipe"` (then `glitchrx-setlist`, D-79, before release). The old names are still read and never written. So files from this version do not open in 0.3.0 or earlier; Phil accepted that, with two installs in the world, both his. The desktop app id becomes `app.glitchrx` (reverse of glitchrx.app, which Phil owns): the Linux file type, the icons and later the macOS bundle; the shared-mime-info file keeps the old type as an alias so old projects still open on a double click, and `install-desktop.sh` clears files left under the old id. The project and repository stay `glitcharaxia`. |
| D-79 | **Phil's words in the app: jams and setlists** (Phil, 2026-11-27) | Everything people read says **jam** for a step and **setlist** for a recipe; the Presets sheet is **Setlists** (saved setlists), behind Lucide's `list-restart` in the top bar instead of the bookmark; preset groups say "From setlist". Projects stay projects (`.glrx` is said "glerks", nowhere else). Only the surface changes: the code, the API routes and the JSON keep their names, and VOCAB.md maps one to the other. The files people open change with it, since they read them: setlists write `format = "glitchrx-setlist"` and `[[jam]]`; the file beside an export is `NAME.setlist.toml`; the entry in a `.glrx` is `setlist.toml`; the server's folder is `~/.config/glitchrx/setlists` (renamed from `presets` on first start when only that exists). Every older form still reads. The CLI says `--setlist`, `--save-setlist` and `serve --setlists`; `--recipe`, `--save-recipe` and `--presets` stay as hidden aliases. Server and core error messages say jam and setlist. A test (`web/src/lib/wording.test.ts`) fails on "step", "recipe" or "preset" in text the GUI shows. |
| D-80 | **Check, X and floppy disk for Done, Cancel and Save** (Phil, 2026-11-27) | App-wide: every Done is a check (the Export, Settings and Setlists sheets, the Jams header in Edit mode, and the top bar while painting or pulling, which keeps its filled button), every Cancel an X (Open, Saved setlists, Add an effect (that sheet gave way to the add tab, D-86), the folder picker and its new folder, crop), and the Setlists sheet's Save a floppy disk (Lucide `save`). Each keeps its word as title and aria-label. Left as words: buttons that say where or what (Download, Save next to original, Save as..., Crop, Choose, Make, Revert, Ungroup). The status bar's Save and Discard became a floppy disk and a trash can in the export bar (D-85). |
| D-81 | **Editing the jam list is a focus mode** (Phil, 2026-11-27) | While Edit mode is on, the Encoding and Canvas cards and the inline palette hide, on phones and desktop alike (Phil chose both), so the list has the panel to itself; the panel keeps its height, so the photo stays in view while jams are reordered or switched. The Jams bar (heading and check) is pinned to the top of the panel and the list scrolls under it; the selection bar at the foot gains a check, left of the dice, so Done is in reach of the thumb. Leaving Edit mode brings the cards back. |
| D-82 | **A jam can have its own name** (Phil, 2026-11-27) | In Edit mode a selected jam shows a pencil beside its name; it turns the name into a text field, a plain fill with no outline and no grey effect name until the name is kept (Enter or leaving the field keeps it, Escape drops it, a blank name goes back to the effect's). The name shows in place of the effect's on the card, in Edit mode and in the mask and pull bars, with the effect's label (`echo-1`) beside it in grey on the card and under it in Edit mode. Stored as `name` on the `[[jam]]` (at most 60 characters, one line), setlist version 10, written only when some jam has a name (D-70's oldest-version rule). The name is left out of what is sent for a render, so renaming never re-renders; it is kept in saved setlists, projects and the setlist saved beside an export, and renaming a jam of a setlist group counts as modifying it. |
| D-83 | **More info on every jam** (Phil, 2026-11-27) | Each jam card has a More info toggle under its settings, closed by default, with the effect's summary and write-up (the same text as `docs/effects.md`, names in backticks set as code) and, for effects from Audacity, which one. The Encoding card's More info adds where the encoding comes from in audio (ulaw and alaw are telephone companding) and a sentence on what an encoding is. Toggleable everywhere, so nothing grows unless asked. |
| D-84 | **Invert gains color modes** (Phil, 2026-11-27) | Invert has a `mode`: `samples` (the default, today's Audacity invert, byte for byte, so the version stays 2), `negative` (GIMP's Invert, 255 minus each value), `linear` (inverted in linear light), `value` (HSV value; hue and saturation kept), `hue` (turned 180 degrees: `max + min - c` per channel), `saturation` (HSL), `lightness` (CIELAB L; a and b kept) and `solarize` (values at or above `threshold`, 0 to 255, default 128). `channel` (rgb, red, green, blue, as levels and curves have) limits `negative`, `linear` and `solarize`; it is the per-channel invert. The color modes work on whole pixels: the encoding and channels do not apply, and their bands start on pixel boundaries (an effect can say it works on pixels per step, `Effect::on_pixels`, beside its group). In the GUI the mode is a dropdown; Channel shows only for the three modes it limits and Threshold only for solarize, and in a color mode the Encoding and Channels pickers give way to "Color modes work on whole pixels: Encoding doesn't apply." More info gives the general line and then the note for the mode picked (each mode's note lives with the effect as a `ChoiceNote`, so the reference lists them all); "In Audacity" shows only for `samples`. Phil picked short plain mode names, a Channel setting over three extra modes, a Threshold slider, and hiding the pickers. All in basic `f64` operations (D-25): sRGB curves by table and search, cube roots by Newton's method. |
| D-100 | **While you wait, from photoRx (0.14.0's D-80)** (Phil, 2026-12-07) | photoRx's waiting signals, in glitchRx's look. **The working line** keeps photoRx's rules (nothing for 200 ms, then at least 400 ms; `lib/work.svelte.ts`) but sits on the stage's top edge, under the top bar, since glitchRx's bar slides away in full view; it shows for renders, openings and folder listings. **Sharpen-in:** opening a photo shows a stand-in at once (the file browser's thumbnail, or an uploaded JPEG or PNG itself), soft after 200 ms, and the first render sharpens in over it; the first sharp patch after a zoom or a change sharpens in too. **The sheen** is on the file browser's thumbnails still being made. **Busy buttons:** Save preset and Make folder (export closes its dialog and has its own bar). **The desktop opening:** the window opens at once on a bundled page whose icon assembles from scattered strips (Phil's pick of five, "Assemble"), at least 1.3 s from its first frame, scattering and assembling again on a long wait; a server that cannot start is said on that page; the token's SameSite=Strict cookie needs the second trip photoRx found. Reduced motion stands everything still. | Phil, 2026-12-07 |
| D-101 | **Folders beyond home, from photoRx (0.14.0's D-76)** (Phil, 2026-12-06: "Allowed folders for the folder browser") | The folder picker (library, export folder, Save As) opens **places**: the server user's home, plus the folders in `config.toml`'s **`browse`** list (missing ones skipped). A folder in another place travels in full (`/srv/photos/2024`); home's stay relative. The listing names its place (`root`) and every place (`places`), a segmented control when there is more than one. Library and export folders already in `config.toml` are kept wherever they are, and anyone may keep or save into them; choosing a new one needs a place, or the desktop app. **The desktop app** keeps the same settings file as `glitchrx serve` (it had none before, browsing home) and makes a **desktop key** each launch, held by the server in-process; the window takes it as a second session cookie (`glitchrx_desktop`, from `/?token=...&desktop=KEY`), not photoRx's script and header, since no IPC is needed: the server calls the system's dialogs itself. With the key: the system's Open, Save and folder dialogs (`POST /api/desktop/folder`), any folder in full, the launch file, and `PUT /api/places` (`{folders}`, in full, not `/`), saved at once. Without it (a phone or browser with the token alone) the dialogs answer 404 and the list 403, so the token's reach is set by whoever runs the server. Settings in the desktop app gains **Other devices** (photoRx's wording): Home folder (always), the listed folders with Remove, and Add folder. | Claude, at Phil's request, 2026-12-07 |
| D-102 | **Downloads in the desktop app, from photoRx (0.14.0's D-74)** (Phil, 2026-12-07: "Downloads only, now") | The desktop app's web view has no download bar, so its own window (the key, D-101) saves each download itself (`POST /api/desktop/save-download`, the link's url) into the **Downloads folder** (`downloads` in `config.toml`, chosen with the system's folder dialog in Settings, `PUT /api/desktop/downloads`; default the system's, `XDG_DOWNLOAD_DIR`, else `~/Downloads`, made if missing), under a free name (`-1`, `-2`, before a setlist's whole `.setlist.toml`), never replacing a file. A notice at the bottom names the file and folder, with **Show in folder** (`POST /api/desktop/reveal`, files saved this session only: `FileManager1.ShowItems` over D-Bus, else `xdg-open` on the folder). In a browser nothing changes. Desktop exports keep the system's Save dialog. photoRx's option round C (Keep running, a systemd user service; Open to other devices, the address, a QR code and a stable token) is not built in photoRx yet: it waits for photoRx 0.15.0, built for both apps there. | Claude, at Phil's request, 2026-12-07 |
| D-103 | **The panel's width, by hand** (Phil, 2026-12-07: "I also kind of want to be able to have like a manual slider ... make that sidebar bigger and smaller as needed") | On a desktop the jam panel's left edge is a resizer (an ARIA separator): drag it, or the arrow keys (Shift for bigger steps, Home to reset), double-click to reset. 320 to 760 px, always leaving the photo 360 px; 380 px by default. Kept per device in localStorage (`glitchrx.panelWidth`), as the theme is. In Edit mode the effect rail steps aside and its 72 px go to the photo, not the panel (photoRx 0.14.0 widens its panel instead; Phil: "why didn't I think of the picture getting bigger"). Phones are unchanged. A note for photoRx is on its branch `glitchrx-panel-width`. | Phil, 2026-12-07 |
| D-104 | **More Young Serif** (Phil, 2026-12-07: "Anything in that green accent tab to young serif", then "keep the type sidebar font outfit. The pop-up effect cards titles should be young serif to match the step cards on desktop") | The green tab's word (Export, or Done while painting or pulling) and the effect names in the desktop rail's menu take `--font-head`, Young Serif at its one regular weight, as photoRx's rail menu does. The rail's group names, the lines under the effect names and the phone's add tab stay in Outfit. A note for photoRx (the green tab) is on its branch `glitchrx-panel-width`. | Phil, 2026-12-07 |
| D-105 | **Port 2323** (Phil, 2026-12-07; photoRx's D-15) | glitchRx's default port is **2323** since 0.9.0 (photoRx 4242); it was 7878 (photoRx 7979). Development keeps 7878, given by hand (`just serve`), so the installed app and a dev server never meet on one port. The frontend dev server stays on 5173. |
| D-106 | **Keep running and Open to other devices, from photoRx (0.15.0's D-83)** (Phil, 2026-12-07; dialogs on the page: Phil's choice, 2026-12-07) | The desktop app's server listens on glitchRx's port (2323, D-105) rather than a free one, with the token and the desktop key in `~/.config/glitchrx` (`token`, `desktop-key`, mode 600, made by whichever of the app and the server starts first), so a phone stays signed in from one start to the next; on 127.0.0.1, or on every address when `config.toml`'s **`open_to_other_devices`** is true (`--host` still overrides). **`glitchrx serve --desktop`** serves the same way outside the app. Settings' **Other devices**, in the window only, gains two switches. **Keep running** (Linux with a systemd user manager, port 2323) enables the user unit `glitchrx.service` (`/usr/lib/systemd/user` from the package, else written to `~/.config/systemd/user` naming the `glitchrx` beside the app): the app's in-process server stops and the service takes over, serving with the window closed and from login; the window joins it when opened (and any server on 2323 that answers to these secrets). Off stops the service and the app serves again. If something else holds 2323 the app serves on a free port, this computer only, without Keep running. **Open to other devices** (`POST /api/desktop/other-devices`) saves the setting and starts the server again: the service replaces itself (`exec`, same process), the in-process server stops its task and binds again. Below it, this computer's addresses (no loopback, link-local or container bridges; the default route's first), a QR code of the first or the one tapped (`GET /api/desktop/qr`, SVG of `http://ADDRESS:PORT/?token=...`, made locally by the `qrcode` crate), and the token, hidden, with Copy and **New** (`POST /api/desktop/token`: a new token file and a restart; the window signs itself back in). Only the window may call these three (403 otherwise). Each restart reloads the window, which loses the photos the server had open. **The system's dialogs move to the page** (glitchRx differs from photoRx here): before, the server opened Open, Save As and the folder dialog, which only worked in-process; now the window opens them through Tauri's dialog plugin and sends the server the path (`/api/desktop/open {path}`, `/api/docs/{id}/save-as` with `path` after `/save-as/where` suggests the start, `/api/desktop/folder {path}`), which it takes only from the window. The file the app was started with comes the same way (the `launch_file` command). The window's capability allows the dialog plugin's `open` and `save` and the app's commands `keep_running`, `set_keep_running` and `launch_file`, from the server's address only. The token cookie is now **`glitchrx_token_PORT`**; the old `glitchrx_token` is still read. |
| D-107 | **Folders on a Mac: the same as on Linux** (Phil, 2026-12-07: "Whatever you think is best"; for both apps) | On a Mac, glitchRx keeps `config.toml`, its setlists and the desktop app's secrets in `~/.config/glitchrx` (`$XDG_CONFIG_HOME` if set), and photoRx its data folder in `~/.local/share/photorx`, exactly as on Linux, rather than in `~/Library/Application Support`. photoRx's Mac app already runs this way, so nothing moves; the paths, the docs and the backup advice stay one set for every system; and a server run from a terminal on a Mac finds the same files as the app. The cost: the folders are hidden, where a Mac user would not look. |
| D-109 | **Camera info in exports, location by choice** (Phil, 2026-12-09, from photoRx's D-87: "I like having options, and I like giving the user options"; "We should be consistent with this across all formats and all apps"; "make the default off for everyone") | **Camera info:** JPEG, PNG and TIFF exports carry a fresh EXIF block (`glitchrx-core`'s `exif.rs`) read from the original: make, model, lens, capture date, ISO, aperture, shutter and focal length, plus orientation 1 (the pixels are already upright), software, and the tags the EXIF standard requires. Fresh, not copied: a camera's own block holds maker notes whose offsets break once rewritten. A photo with none of these (the test fixtures) exports byte for byte as before. **Location, one switch for every kind of export:** **Include location** in the Export sheet, off by default and remembered on the device, outside the Picture and Project cards, as in photoRx. On, the original's GPS goes into a picture's EXIF, and a DNG or a project's original keeps the location it has. Off, a picture gets none, and a DNG and a project's original are cleared of it as before (`meta::remove_location`). This **reverses D-63's and D-98 (4)'s "the location is always removed"**: now only with the switch off. **Save over** follows the switch as it is now. A DNG made from a photo that is not a raw gets the same camera block as a TIFF; one from a raw keeps the raw's own (rx-raw). The CLI's `--include-location` is the switch. WebP and AVIF carry no metadata yet; the switch is greyed for them. The writer is photoRx's `exif_out.rs`, ported; the reader is glitchRx's own, on `meta.rs`'s TIFF reader, so the core takes no EXIF library. Being in `glitchrx-core`, photoRx may use it in place of its copy. |
| D-108 | **Hold a setting's name to peek at its default** (Phil, 2026-12-09: option A, "each setting by itself") | Holding a jam setting's name shows the picture with that one setting at its default; letting go puts the value back. A peek is not a change: nothing enters the history, and the setlist kept in the browser is untouched. The name turns the accent color while held, and the control shows the default. The hold is on the name, not the slider, because pressing a slider already moves its thumb. The way back is instant once the picture had settled, since its exact render is remembered. A setting at its default has nothing to peek at. A double tap on a slider still resets it (D-55). |
| D-99 | **photoRx 0.10.0 taken up** (Phil, 2026-12-06; released as 0.7.1) | (1) **rx-raw from photoRx v0.10.0**, which brings photoRx's rx-develop with it. Its `[develop]` table is version 2 (Highlights and Shadows -100 to 100, plus brighter), with new optional keys (white and black points, a curve, rebuilt highlights, noise, color noise, sharpen, dehaze, vibrance, saturation). glitchRx still has no raw controls: it reads, keeps and names every key, and upgrades a version 1 table when it reads it (`raw::read`, the web's `cleanDevelop`: Highlights' sign changes, the picture stays). A table is checked before an as-shot one is dropped, so a newer developing is refused rather than ignored. A table without a version is version 1, as rx-raw reads it. Setlists stay version 12; glitchRx 0.7.0 refuses a version 2 table with rx-raw's message. The golden hashes of the three raws did not change. (2) **Three web fixes from photoRx,** whose stage and cards are copies of glitchRx's: pinch zoom clears a stale finger and steps from the last move; the sharp zoomed crop counts as current after a change that ends where it began; jam cards lose the Settings heading, and a folding Toolbox holds the jam's encoding and channels, placement, and blend (Phil, 2026-12-06: placement and encoding too, beyond photoRx's opacity and mask). (3) photoRx's new steps and region rendering are proposed, not built (Phil decides), each on its own merit: glitchRx never opens photoRx's edits (photoRx D-65, "one application for each file", Phil 2026-12-06), so nothing needs them for that. | Phil, 2026-12-06 |
| D-98 | **RAW and DNG on photoRx's rx-raw** (Phil, 2026-12-05, every recommendation of the 0.7.0 options round, brief `docs/briefs/raw-and-dng.md`) | (1) **Raws open like any photo:** RAF, CR2 and DNG, recognized by their bytes, developed by photoRx's shared crate `rx-raw` (pinned at a photoRx tag) at full size and 16 bits, so a raw always runs at `depth = 16` (D-97). The look is rx-raw's, so a raw looks the same in both apps. (2) **No raw controls on screen** (option A): a raw opens as shot. A setlist's `[develop]` table (rx-raw's `Develop`: temperature, tint, exposure, highlights, shadows, version), made in photoRx or by hand, is honored and kept, and the status bar names it; photoRx's Raw card may follow in a 0.7.x release. (3) **Which DNG** (option A, photoRx's D-63 rule): a raw left as it is (no jams, no crop, no work size, as shot) is written as a raw DNG (a RAF's or CR2's sensor data, lossless; a DNG as its own bytes); anything else as a linear DNG of the finished picture at 16 bits, in sRGB (a photo with another color profile converted). DNG is offered for every photo, an 8-bit one widened. (4) **What a DNG carries** (option B): the source raw's camera, lens and date; never the location, removed as in projects. (5) **The file browser** (option A) shows raws beside their JPEGs, each raw tagged with its kind. (6) Projects carry a raw original byte for byte, its location removed in place, at a new project version; a setlist with a `[develop]` table is written at a new setlist version. | Phil, 2026-12-05 |
| D-97 | **16-bit pictures: glitches in 8 bits, photos in 16** (Phil, 2026-12-04, every recommendation of the 0.6.0 options round; he most wanted old setlists unchanged) | (1) Steps of the Audio, Data and Filter groups (and invert's sample modes) run exactly as at 8 bits, on the picture rounded to 8 bits; after each, a channel it left alone keeps its 16 bits and one it changed takes the new value times 257. Adjust and Pixel steps, the crop and blending of photo steps work at 16; masks read the 8-bit view. So a glitch-only setlist at 16 bits, rounded, equals its 8-bit render, and old setlists look the same at either depth. Rejected: the raw 16-bit bytes (every `u8` glitch turns to noise; later, as an explicit choice) and redefining the encodings over 16-bit values (a rewrite, and everything looks slightly different). (2) The setlist records `depth = 16` (default 8, written only when 16, which needs version 11); a new setlist takes the photo's depth (16 for 16-bit TIFF and PNG), the CLI's `--depth` overrides. Promoting is v x 257, reducing rounds as decoding always has. (3) TIFF and PNG export at the render's depth; JPEG, WebP and AVIF at 8; no 8-bit TIFF or PNG of a 16-bit render yet. (4) The core's API grows without breaking photoRx: `Raster<S = u8>` over `u8` or native `u16` samples, generic `Prepared::apply`, `mask::composite`, `codec::encode_with`, `Recipe::canvas`, `finish` and `render`; `Units` and `EncodeSettings` unchanged. (5) DNG export is 0.7.0, its own release, right after. Section 10, "0.6.0". |
| D-96 | **Save over, at the top of Export** (Phil, 2026-12-01, option A of three: a Save over card, two tabs, or Save beside Export As at the foot) | Editors save over the file they last wrote and export elsewhere on purpose; glitchRx only had the second. Once the open photo has been saved on the server (next to the original, Save As into a folder, the desktop app's Save as, or over its project), the server remembers where and how (`Doc::last_save`: the path, its folder as shown, the format and its settings, project or picture, the setlist beside it or not), for the session. Export then opens with one card on top: **Save over**, the file's name in full, and its folder with "PNG as before"; under it, "Or export as" and the rest of the sheet. A tap renders the current jams and writes over that file the same way, setlist too, without asking: the card names the file (`POST /api/docs/{id}/save-over`; `GET .../last-save` for the card). Whatever the sheet's format now shows does not apply to it. Downloads do not count (the file is on the device). The original is never written: the write refuses the input file, as every save does. Rejected: tabs (a tap more every time), Save beside Export As at the foot (crowds a phone). |
| D-95 | **A page out of date stops before saving** (2026-12-01) | A page left open while the server is updated keeps running its old code against the new server, which may misread its answers (D-93's `.glrx` question). Each web build gets an id (`web/vite.config.ts`), compiled into the page and written to `dist/build-id.txt`, which `build.rs` embeds; `/api/config` reports it as `build`. Before any download or save, the page compares the two and, when they differ, saves nothing and says: "glitchRx was updated on the server since this page opened. Reload the page, then save again. Nothing was saved." The dev server (`build` "dev") and a server without a built page (empty) are never compared. Pages from before this have no check; the server's removal of `X-Replaceable` covers them for D-93. |
| D-94 | **The top bar as on the site** (Phil, 2026-11-30; moved from 0.4.2 into 0.4.1) | (1) "glitchRx" in a static dark tab at the top left (`#1d2021`, text `#d5c4a1`, Young Serif), flush with the edge, its right end one S-curve up to the top edge, its corners bending as round as the add tab's (radius about 28 px; `hangingCurve` in `web/src/lib/edgetab.ts`, and the site's tab likewise), reaching 6 px below the bar; Export in its mirror image at the top right, in the accent, flush with the edge. (2) Between them, a bar in each theme's card color, frosted (`backdrop-filter: saturate(180%) blur(20px)`), with a hairline below, running beneath both curves. Its icons are the accent, as everywhere in the app. (The first build used the site's frosted negative; Phil chose the card color the same day, for the app and the site.) (3) The tools stay as they were, centered: Open, Setlists, Undo, Redo; Settings moves to just left of Export. Nothing added or removed. (4) While a mask or pull is drawn, the middle shows what is drawn with compare, undo and redo, and the right tab is Done. (5) Each tab's contents are centered on its visible body (from the screen edge to the middle of its curve), and the tools on the bar as it shows, from curve to curve (Phil, 2026-11-30). Only the painted tabs take taps. (6) Phones get a narrower name tab and an icon-only Export tab (to 320 px wide); there the five icons, Settings included, are spread evenly from curve to curve like an iOS toolbar, and so are the items of the edit bar. The menu behind the name tab stays in 0.4.2. |
| D-93 | **Saving again keeps the name** (Phil, 2026-11-30, with Replace, Keep both and Cancel confirmed; built 2026-12-01 for 0.4.2) | Exports kept taking the next free name (`photo-glitch`, `photo-glitch-1`, ...), so saving the same work again made a new copy every time; the rule was only meant to protect the original. (1) The ending stays `-glitch` (Phil chose it over `-glitchrx`: exports carry no metadata, so the name is their only label, and it says what the file is). (2) In the GUI, a new photo's first export suggests `NAME-glitch`; after that, the open photo remembers the name it was last saved under, and Export suggests that again. (3) Saving onto a name that is taken asks first: **Replace**, **Keep both** (the next free `-N`, today's behavior) or **Cancel**. Replace also replaces the `.setlist.toml` beside it. (4) The open photo's own file is never offered or replaced: a photo that is itself `photo-glitch.tif` suggests `photo-glitch-1`. Inputs are never written, as before. (5) The command line is unchanged: automatic names continue the sequence, and only `--force` overwrites. **How (2026-12-01):** the server's document remembers the stem of every successful save, Save As or download (`Doc::export_name`), and `/suggest` answers it, else the download's name (no longer the folder's next free number), else, where that is the open photo's own file, the next free `-N`. Save next to original and Save As into a folder check a typed name before rendering; taken, they answer 409 with `X-Taken` and a body naming the file in the way (`file`, exactly as on disk: the one Replace writes over) and whether Replace may be offered (`replaceable`; never over the open photo, directly or through a link, over a folder, or as a project over a file that is not one). The page shows that name as it is and never builds one (Phil, 2026-12-01, after a page from an older build asked about `IMG-glitch.glrx` while the file was `IMG-glitch.jpg`: it read the old `X-Replaceable` header as "a project" and added `.glrx` itself; the header is gone, and tests hold the name to the file for every format, a project and a setlist). The page asks first with `check: true` (nothing rendered), so the question comes before the export bar; the answer goes back as `taken: "replace"` or `"keep_both"`. A file that appears while the export renders is asked about again, never replaced. The question is `TakenDialog.svelte`: Cancel, Keep both, Replace (the accent; Cancel first, so Enter on a fresh dialog cancels); Escape cancels. Save As's old project-only update (`replace`) is the same Replace. Section 13 has the confirmed replace. |
| D-92 | **The save viewer** (Phil, 2026-11-28, option A of three) | Browsers give the share sheet (Web Share) only to secure contexts, so over plain HTTP on the LAN a phone fell back to a download, which in the home-screen app opens the file in place with only a swipe back. Now a touch device without the share sheet keeps the export's download link as the waiting export, and the floppy disk opens it in a full-screen viewer (`SaveViewer.svelte`, a modal `<dialog>`): the file name, the export fit to the screen, "Press and hold the picture to save it to Photos" (the browser saves the file it loaded, the full export, so nothing is downscaled), and **Download file** (the old download) for Files or when the picture cannot show. States: a spinner while it loads; "can't show it here" when the browser cannot draw it (too large, or TIFF outside Safari); "no longer on the server" when the ten-minute link has gone (a HEAD answering 404), which also clears the waiting export. The X and Escape close it and focus returns to Save; the export stays waiting until discarded. HTTPS (the tunnel) keeps the share sheet; desktops download as before. Rejected: the export in the bottom panel (smaller), or in the stage (its long press would fight the stage's gestures). HTTPS on the LAN would make it unused again (roadmap). |
| D-91 | **Column titles and three icons** (Phil, 2026-11-28) | The palette's columns get small grey titles, **Type** over the groups and **Effect** over the effects: on the phone's add tab, over each column; on the desktop, over the rail (which had none, D-87) and as the menu's heading in place of the group's name. Icons: Adjust becomes Lucide's `aperture` (was `contrast`), Modulation `chart-bell-curve` (was `waves`, which the low-pass filter also uses), and curves a tone curve of its own (`CurvesIcon.svelte`): Lucide's `chart-spline` axes with a photo editor's S curve in place of its wandering line, built on Lucide's `Icon` so it takes the same props. |
| D-90 | **Before 0.4.0: a pixel limit, and the add tab under focus** (Phil, 2026-11-28, from a security and accessibility audit) | (1) A file's header can claim a picture far larger than the file (a decompression bomb: a few MB of near-blank JPEG or PNG claiming 65,000 pixels a side, 13 GB decoded), and nothing checked before decoding. Now `codec` refuses more than `MAX_PIXELS` (200 megapixels, about 600 MB decoded) from the header's size, for JPEG, PNG and TIFF, on every path: uploads, projects, thumbnails, the CLI and the desktop app. Medium-format cameras make about 100 MP. Public mode may set a lower budget (`docs/hosting.md`). (2) The add tab tucked away 4 s after showing even with a keyboard's or screen reader's focus on it. Now focus that is `:focus-visible` holds it out (a tap's focus is not, or a tapped + on Android would stay), and the usual 4 s pause starts when focus leaves; Escape leaves it out while focus is on the tab. Other findings went to the roadmap. |
| D-89 | **Six more Audacity effects, and the palette's groups** (Phil, 2026-11-28) | The half of Audacity's effects that needs no FFT (roadmap): `tremolo` (Audacity's: gain `(1 - depth/2) + depth/2 * wave` over a `period`, waves sine, triangle, saw, inverse saw, square), `ringmod` (`x * ((1 - mix) + wave * mix)`, a carrier a few pixels long), `flanger` (a delay line read at a delay swept between 1 sample and `delay` by a sine, with feedback, mixed), `chorus` (`voices` taps on one line, each swept between `delay` and `delay * (1 - depth)` by its own sine, spread around the cycle, averaged, no feedback), and the generators `noise` (white uniform from ChaCha8, pink through Paul Kellet's filter as Audacity's, brown a leaky random walk reflected at full scale; a stream per window and channel) and `tone` (a wave of `amplitude` every `period`). Audacity's generators replace the selection; these blend by `mix` (default 0.3) so that, starting on the whole picture as every effect does (D-56), they lay grain or stripes over it rather than wiping it; `mix=1` replaces. Oscillators run per sample from the sample count (`dsp::Osc`, no drift), waves from basic operations (`sin_turns`, floor); the flanger and chorus read between samples by linear interpolation (`dsp::DelayLine`). Ringmod, flanger, noise and tone preview exactly (D-40): periods and delays of a few samples meet the color channels differently in a smaller raster, and noise is per sample. Flanger, chorus and ringmod are plug-ins in Audacity, not built in. **Groups:** the picker's groups are now the GUI's own (`web/src/lib/palette.ts`, `SHELF`), since the core's group also decides how an effect reads the picture: Audio (echo, delay, reverb, amplify, distort, speed), a new Modulation (phaser, wahwah, tremolo, ringmod, flanger, chorus; Lucide `waves`), Data (bitcrush, backwards, shift, shuffle, noise, tone), Filters, Pixel (pixelsort, pull, stutter), Adjust (levels, curves, hsl, balance, invert). Stutter and invert move for display only: they still read samples. Effect icons are provisional until Phil picks. |
| D-88 | **The curve editor's gestures** (Phil, 2026-11-28) | On a phone, scrolling past the editor added a point: the whole box took the touch (`touch-action: none`) and added a point the moment a finger came down. Now every change takes a deliberate gesture. A tap on the line (within 14 curve units of its nearest spot, not merely straight down, so a tap beside a steep stretch counts) adds a point on it without changing the shape; a tap anywhere else adds one there and bends the curve. Both happen on a finished tap, never on touch-down. Drag a point to move it; double-tap (350 ms) removes it; hold (450 ms) marks it with a ring. With any marked, a tap on a point marks or unmarks it, a tap on empty space clears the marks, and the trash removes them all (else the current point); shift-click marks with a mouse. Only the points' fingertip handles (30 px) take the touch; the rest of the box scrolls with the card, and the browser's `pointercancel` tells a scroll from a tap. The box shrinks from 320 to 256 px so it fits on a phone's half-height sheet. |
| D-87 | **The effect rail: adding jams on a desktop** (Phil, 2026-11-28) | Phil picked the tool rail over a task bar under the jams and the phone's tab with hover. A 72 px column at the window's right edge, right of the jam panel, holds the five groups (the add tab's icons and names, no heading): the phone's groups column, kept out because a desktop has the room. It replaces the palette above the jams, which took about 540 of the panel's 750 px. A group tints, the others fade, the screen dims a little (Phil kept the dim) and a menu slides out beside it over the jams: the group's name (no count, Phil), then each effect's icon, name and summary (two lines). Its first effect sits level with the group, moved up to stay inside the rail (`menuTop`); switching groups glides it there. Picking adds the jam and closes it; shift-click adds and keeps it open. Up and down move through it (wrapping), Enter on a group opens it with the first effect focused, Escape or a click outside closes it. It steps aside in Edit mode and full view (its column shrinks with the panel's); phones have the add tab (D-86) instead. The menu is nearly opaque, as the jams' text must not show through where a browser skips the blur. |
| D-86 | **The add tab: adding jams on a phone** (Phil, 2026-11-27 and 28) | Replaces the floating + and its Add an effect sheet on phones (760 px wide or less); desktops have the effect rail (D-87). A green tab on the screen's right edge, shaped like the iPhone's Camera Control overlay (Phil's screenshot): 34 px wide, its ends curving out to meet the edge in an S (one cubic Bezier each, tangent to the edge and to the side), with a plus in the accent's own text color. **Tucked away** it waits past the edge with a 3 px sliver showing and a chevron beside it that nudges three times, then rests. Pulled out it follows the finger (let go past 40% or flicked, it stays out); a tap on the chevron brings it out too. It goes back when the palette closes, after 4 s unused, or swiped back; with no jams yet it stays out. **The cards make room**: their right margin grows from 20 px to 44 px (left-justified, never under the tab), a moment behind the tab, holding still for the first fifth of a pull. **The palette**: the plus turns into an X, the screen dims, and a glass column of the five groups (icons Phil picked: audio-lines, binary, blend, grid-3x3, contrast) slides in from past the edge; a group tints and the others fade, and its effects slide out leftwards in a second column of the same width (72 px). Picking one adds the jam. **Motion** (Phil: calm and professional, nothing staggered or bouncing but the tab's press): iOS's deceleration curve for things arriving (0.36 to 0.38 s), a quick ease-in leaving, and a sine ease (0.5 s) when the tab goes back on its own. Away in Edit mode, while painting, and when the jam panel is pulled down. The tab lives in StepStack but its markup moves to `<body>`, as the panel clips what it holds. |
| D-85 | **The export bar: progress and cancel at the top** (Phil, 2026-11-27) | An export shows in the glass pill at the top of the photo, where "Rendering..." showed (Phil chose the pill over a full-width strip): "Jam 3 of 7" with a thin accent line along its bottom that fills jam by jam, then "Encoding JPEG" (or "Encoding AVIF (slow)", "Packing the project") with a soft band sweeping across (easing in and out, clear of the track before the next pass: Phil found a short, fast, hard-edged bar choppy), and an X to cancel throughout. On a phone it then becomes "photo-glitch.jpg is ready" with a floppy disk (filled: Save, the share sheet) and a red trash can (Discard), which leave the status bar; after a download or save it says "Downloaded ..." or "Saved ..." with a check for a few seconds (Phil: start and finish in one place). Export is disabled while one runs. **How:** the page names each export with an id of its own (`job` in the export, save, save-as and save-to requests); the server tracks it (`jobs.rs`), `GET /api/exports/{id}` answers `{stage, done, total}` (polled every 250 ms: plain JSON gets through any tunnel, where a stream may be buffered), and `POST /api/exports/{id}/cancel` sets a flag the render checks between pieces of work, as a live preview's cancel does. A cancelled export answers 499 and writes nothing, not even a cancel that arrived before the export did. An encode cannot be stopped (the AVIF encoder has no way to), so Cancel still clears the pill at once and the finished encode is thrown away unwritten (Phil chose this over hiding the X). Jams the full-resolution cache already holds count as done from the start, so an export after a pause may skip straight to encoding. |
| D-39 | **Presets** | Presets are Phil's own saved recipes, not built-in looks. The server keeps them as ordinary recipe files in `~/.config/glitchrx/presets` (`--presets DIR` to move them), so phone and desktop share them and the CLI replays them with `--recipe`. Names are checked, not cleaned up (no slashes, no leading dot), so two names never share a file and nothing escapes the directory. Saving over a name needs an explicit confirmation. Using a preset replaces the steps (undoable); adding one appends its steps and pins their encoding and channels if they differ from the current recipe. |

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
| TIFF | must | must (default) | Uncompressed, LZW and Deflate in; uncompressed RGB out, for Photoshop. 8- and 16-bit in and out (0.6.0, D-97). |
| WebP, AVIF | later | later | Decode to raster; AVIF behind a feature flag (dav1d). |
| RAF, CR2, DNG | must (0.7.0) | DNG (0.7.0) | Through photoRx's `rx-raw` (D-98): developed at 16 bits, as shot or by the setlist's `[develop]`. DNG out: a raw nothing changes as a raw DNG, anything else as a 16-bit linear DNG; camera, lens and date kept, location never. iPhone ProRAW in JPEG XL is refused with a message. |

- Grayscale and CMYK inputs are converted to RGB.
- **Orientation:** must. A portrait photo shot sideways is bent upright, so "rows" are what Phil sees.
- **ICC profile:** should be carried from input to output, so colors match the original in Photoshop.
- **Later:** a 16-bit raster, where 16-bit samples line up with 16-bit pixel channels.
- **Later:** a BMP-style layout (BGR, rows bottom to top), which gives the mirrored look of bending BMP files.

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

### 6.7 Filters (D-71, built 2026-11-25 on branch `filters`)

Audio filters run along the data, as everything in sections 6.3 and 6.4
does: across each row, then on into the next. Sample-level, so the
encoding and channels apply: Mono on 8-bit samples filters R, G and B as
one stream, mixing neighbors' channels into color fringes; RGB filters
each channel alone (D-36 for the meaning of channels). Placement
(`region`, `hits`, `len`) as in 6.2; each window starts with the filter at
rest. Biquads in direct form I, in f64; the state never carries between
windows or steps. A new group in the palette, **Filters**, after Audio.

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
| `--format tiff\|png\|jpeg\|webp\|avif` | Output format when OUTPUT is not given (default `tiff`); otherwise taken from OUTPUT's extension. |
| `--crop X,Y,W,H` | Keep part of the photo before anything else, as shares of its width and height (D-50). |
| `--crop-result` | With `--crop`: frame the finished picture instead; the steps run on the whole photo (D-69). |
| `--work-size N`, `--scale-back` | Run the steps on a copy whose longer side is N px, and optionally enlarge the result back with hard pixel edges (D-48). |
| `--quality N`, `--lossless`, `--avif-speed N` | Encoder settings (D-44): quality 1-100 for JPEG (95), lossy WebP (90) and AVIF (80); lossless WebP; AVIF speed 1-10 (6). |
| `--encoding E`, `--channels 1\|2\|3` | Recipe-wide sample encoding and channel count (default `u8`, `1`). |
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
work_size = 2048       # optional: steps run on a copy this long (D-48)
scale_back = true      # optional: enlarge the result to full size, hard edges

crop_result = true     # optional: the crop frames the result instead (D-69)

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
shape = "brush"         # brush, linear, radial, rect, path or brightness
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
| `preview.jpg` | stored | The finished picture at preview size (1024 px on the longer side), as a JPEG: a thumbnail for the Open dialog, a picture to show while the exact render runs, and something to look at for anyone without the app. Not needed to replay. JPEG because every file manager, unzip tool and phone shows it, and the GUI's previews are JPEGs already; WebP would be a little smaller and less widely shown. |

**Rules.**
- Readers take only the entries above, by exact name, and ignore anything else; entry paths with `..`, absolute paths or links are refused (zip slip). Sizes are capped before anything is unpacked (zip bombs): the original by the server's upload limit, the TOML files at 1 MB, the preview at 8 MB.
- `version` in the manifest lets the format change later: a reader refuses a version it does not know, with a message, as recipes do. Version 1 is written until something needs a change.
- Writing is atomic: a temporary file next to the target, then a rename, so a crash never leaves half a project.
- **A project can be saved over** (Phil, 2026-11-24): it is a working file, like a `.psd`. The GUI asks first, the CLI needs `--force`. Photos are still never written (section 13).
- **Location is removed** from the original as it goes in (unless **Include location** is on, D-109), as a phone does when sharing a photo: the GPS block of its EXIF (JPEG, TIFF, PNG's `eXIf`) is emptied in place, XMP and IPTC location fields are blanked, and in a PNG the text chunks that hold whole metadata blocks compressed (ImageMagick's and exiftool's "Raw profile type ...", compressed XMP) are dropped, all without touching the image data, so it decodes to the same raster (a test checks this on every fixture). Other metadata (camera, date, orientation, color profile) stays. Exports carried no EXIF until D-109, which gives them the camera's.

**In the GUI.** The Export sheet starts with **Picture | Project** (remembered on the device). Picture is what Export always did. Project explains itself ("the original photo, every step and a preview, in one .glrx file") and says the location is left out; it downloads, saves next to the original, or saves into a folder like a picture, and a photo opened from a project on the server offers **Save over NAME.glrx** (after a confirmation) and **Save as new**. The "Also save the recipe beside it" switch is for pictures only. Open has a second button, **Open .glrx**, beside **From Device** (D-70): its file picker has no type filter, since iOS greys out types it does not know, while the photo button keeps its filter, which is what makes iOS hand over a JPEG for a HEIC photo. The library lists projects with a Project tag and their preview as the thumbnail. A project opens as its original with every step in place (undo goes back to the steps before), shows its own name in the status bar, and brings no "continue from" offer. Dropping a `.glrx` on the window opens it too.

**Naming pictures from a project** (Phil, 2026-11-24). A picture exported from a project takes the project's own name, as an editor exports `poster.psd` to `poster.jpg`, so it is plain which project it came from: `IMG_3096-glitch-2.glrx` gives `IMG_3096-glitch-2.jpg`, then `IMG_3096-glitch-2-1.jpg` if that is taken in the folder; `-glitch` is not added again. This holds for Download, Save As (the suggestion), Save next to the project and the command line given a `.glrx`. A new project from a project still takes the photo's next `-glitch-N`, a new version, and never names the input itself.

**From the CLI.** A `.glrx` input replays its own recipe (`glitchrx edit.glrx out.png`; `--recipe` and effect flags are refused with it, the recipe-wide options apply); `--project[=FILE]` writes one beside the picture; `--info` lists what is inside (section 7).

**In the desktop app.** The native Open dialog offers projects beside photos. On Linux, `scripts/install-desktop.sh` registers the file type (a shared-mime-info entry that knows a project by its name and by its first bytes, and `MimeType=` in the launcher entry), so a double click starts the app with the file, which the page opens first; `tauri.conf.json` declares the same for a bundled `.deb`. Each double click starts its own window for now. macOS delivers the file as an event instead, which waits for the macOS build (`docs/macos.md`).

**The server** keeps each opened photo's file bytes beside its decoded image (today it keeps only the decoded image), since a project must hold the original byte for byte.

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

## 9. GUI

### 9.1 Changes from 2a

- Remove the Bands and Mode controls and the decode status.
- Each step gets `encoding` and `channels` pickers; the effect list shows the Audacity counterpart.
- A recipe-wide encoding picker, with per-step override.
- Export offers TIFF (default), PNG and JPEG; "Save next to original" keeps the CLI naming.
- Everything else (open, step stack, undo/redo, compare, recipes, browsing, token, layout, look) stays.

### 9.2 Preview performance

- **Cached per document:** the decoded full raster, a preview raster sized to the screen, and the raster after each step (both resolutions, within a memory budget).
- **Scaled preview (D-26, D-40).** While things change, steps run on the preview raster; once they stop, the preview settles to an exact render. Relative sizes (`%`, `rows`, `px`) are scaled with it; byte sizes are scaled too, keeping their `phase`. Hit positions are percentages, so they land in the same places. The result should match the export closely; a contact-sheet test compares preview and export at matching scale and fails on large differences.
- **Cancellation.** A render checks between hits and every few hundred thousand samples whether a newer request arrived, and stops if so.
- **Budget.** A preview that runs over 3 s stops and the GUI says it is too heavy to preview live; export still works and shows progress.
- **Slider caps.** Sliders cover the useful range; the number field accepts the full range.
- **Target:** under 100 ms per preview for a typical step on a phone-sized screen, any source size.

### 9.3 Masking (Phase 3, D-37)

Pixel-domain glitches stay close to where they are applied, so masking works like a layer mask in Photoshop: each step's result is blended over its input through the step's mask.

- **Step card, Toolbox** (D-99; Phil, 2026-12-06): a heading with the toolbox icon and a chevron at the foot of the card folds the jam's Encoding and Channels, Placement and Blend sections, closed unless opened and open while the mask is edited, green when anything inside differs from a new jam's (the seed aside). A pull's strokes stay outside it. **Blend section:** the step's opacity; without a mask, six buttons (Brush, Linear, Radial, Rectangle, Pen, Brightness) start one with that component, and Paste when something is copied. With a mask (D-75): Paint in / Paint out; the list of components, each with its venetian-mask switch and a trash can (no mask-wide delete: removing the last component removes the mask, and the step shows everywhere again), and its mode, opacity and feather on a second line when not the defaults; "Add mask" (the same six), Copy, Cut and Paste. Tapping a component starts editing, makes it the only selected one and the active one (a green outline) and opens its controls: the apple (overlay, D-74) and a check (end editing) in its row, opacity and feather side by side, then a brush's Paint / Erase, size and hardness, or a brightness range's two-handle range and softness, then Add / Subtract / Intersect. A long press (shift, cmd or ctrl click) adds or removes a component from the selection, also outlined; the sliders then set every selected one.
- **Editing on the preview:** the active component decides what a gesture does. A brush paints or erases a stroke. A radial shows a green ring with a center dot (drag to move it; dragging inside does too) and an edge dot (drag to resize; so does the ring). A linear shows a solid line where it is full and a dashed one where it has faded out, with a dot on each (drag either, or the middle to move both). Dragging anywhere else draws the active shape again. Rectangles and pen paths are edited as D-43 (3) describes. Shapes that are not active show a pin (a white dot) that makes them active when tapped; pins take precedence over the active shape's inside, but not over its dots. A new radial starts centered, a fifth of the longer side in radius; a new linear fades from a quarter of the way down to three quarters. The preview follows a drag live; each stroke, finished drag and added component is one undo step. The mask overlay (red, like a rubylith) can be shown or hidden; a stroke stays drawn until a render that includes it arrives. While editing, the top bar becomes an edit bar (what is being masked, undo, redo, Done), so nothing floats over the photo; Open, Presets and Export return after Done.
- **Desktop keys while editing:** B and E paint and erase with a brush (the active one, else the last, else a new one), [ and ] brush size, Enter or Esc to finish. A mouse shows the brush outline, and a grab or move cursor over handles.
- **Later:** blend modes.

### 9.4 Presets (Phase 3, D-39)

A Presets button in the top bar: save the recipe under a name, use a preset (replaces the steps, undoable), add a preset's steps to the current recipe, delete. Presets with an effect version this build no longer has are listed with the reason and cannot be used. What opening another photo does with the steps (Ask, Keep steps, Start fresh; D-41) moved to Settings in 4c (D-45).

### 9.5 Step card

- **Header:** number, effect icon and name, tags (encoding override, the venetian-mask switch when masked (D-75), opacity below 100%), and the on/off switch. Effect names are lower case, as on the command line. When an effect is in the stack more than once, each step is numbered (`echo-0`, `echo-1`, ...); a step keeps its number when moved, a new one takes the next after the highest in use, and duplicates get a new number (Phil, 2026-11-23).
- **Edit mode** (D-47, D-66): holding a step shows every step on one line, with a circle to select and a grip to drag; holding a row (or Done) goes back. Its bar, icons only: select all, the count, re-roll (the selection, or every step), Duplicate and Remove.
- **Body:** the effect's settings, headed by Shake (moved off the header, where it was easy to bump; Phil, 2026-11-23); Samples (encoding, channels); Placement, ending with the seed and the dice that re-rolls it (the seed only decides where hits land, so it belongs there); Blend (9.3); then the step's own actions in a row of their own, as icons (hold one for its name, D-66): Up, Down, Duplicate, Remove.

### 9.6 Zoom (Phase 4a, D-42)

The same gestures with a finger or the mouse:

- **Press and hold** the photo: the original, until released (as in Instagram). The `\` key too.
- **Double tap**, the **magnifier** (in the photo toolbox, D-62) or **Z**: fit to 100% and back. Zoomed, the magnifier shows the zoom.
- **A single tap:** full view and back (D-59).
- **Pinch** with two fingers, ctrl + wheel, or a trackpad pinch: zoom about the fingers or the pointer.
- **Zoomed in:** one finger, the middle mouse button or the wheel pans. Each edge of the picture can be dragged a little way into the stage, a quarter of the stage's side up to 160 px, so the photo's border can be worked on clear of the screen's edge and, on a phone, of the step panel, whose rounded top the stage stops above (Phil, 2026-11-25). The fit stays centered; the overpan grows in up to 1.5x.
- **While masking:** one finger works the tool; two fingers pinch and pan; the edit bar has a compare button (hold), since holding the photo paints.
- The status bar says exact once the sharp patch for the current recipe is on screen.

## 10. Phases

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

## 11. Testing and quality

### 11.1 Gate

`just check` (`scripts/check.sh`): `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, plus `svelte-check` and `vitest` when `web/node_modules` exists.

### 11.2 Required tests

- **Per-effect unit tests** on small sample buffers, including clipping at the range edges.
- **Encodings:** round trip bytes -> samples -> bytes is the identity for every encoding (no effect applied); U-law and A-law match the G.711 tables.
- **Length and dimensions** never change.
- **Window confinement:** an effect writes only inside its windows.
- **Determinism:** golden BLAKE3 hashes of decode-then-bend for fixed seeds, every effect and encoding, via insta.
- **Decoders:** every fixture decodes; orientation 1-8 fixtures come out upright; malformed files are errors, never panics.
- **Preview fidelity:** scaled preview vs. downscaled export, mean difference under a threshold for each effect at defaults.
- **File safety and naming:** unchanged from v0.2.
- **API tests** (serve): preview, export in each format, cancellation.

### 11.3 Fixtures

Procedural, CC0, committed: JPEG (4:2:0, 4:4:4, grayscale, progressive, CMYK, EXIF orientation 1-8, ICC profile), PNG (8- and 16-bit, alpha, palette), TIFF (uncompressed, LZW, 16-bit).

### 11.4 Contact sheets

`tools/contact-sheet` sweeps one parameter or encoding per sheet. Claude reads them to tune and shows Phil the ones where the choice is his.

## 12. Repository and agent harness

- `main` holds the bootstrap only; each phase has a branch; feature branches merge back once the gate is green; Claude never pushes or merges into `main`.
- Conventional commits, no AI attribution lines.
- At each phase boundary, stop and summarize: what was built, real test output, deviations, open questions, next step, effort outlook.
- `CLAUDE.md` holds the operational rules; its invariants change with v0.3 (section 13). `VOCAB.md` grows with the project.

## 13. Invariants (replacing v0.2's)

- **Inputs are never written**, even with `--force`; outputs are never overwritten without `--force` or, in the GUI, an explicit Replace (D-93). The one exception is a project file (`.glrx`), a working file that may be saved over after a confirmation or with `--force` (D-63); the photo inside it is never changed except for removing its location.
- **Dimensions are preserved:** effects never change the raster's length, and write only inside their windows. A mask or opacity only softens a step's own change.
- **Determinism:** same input, recipe and seed give the same output bytes on every supported platform (D-25).
- **No network calls** at runtime.

Dropped: header-safe (no compressed data is edited) and exact reversibility (D-24).

## 14. Open items

1. Default encoding: `u8`, unless the second round of contact sheets says otherwise.
2. Preview fidelity threshold (9.2), to be set from measurements.
3. Resolved: TIFF is the default output (D-28); encoding is recipe-wide with per-step override (D-29); close-not-identical previews accepted (D-26).
