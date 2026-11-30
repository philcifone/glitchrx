# Roadmap

Where glitcharaxia is going after the planned phases. `SPEC.md` section 10
holds the phases that were planned and built; this file holds everything
else: ideas not yet scheduled, things deliberately put off, and what is
needed before sharing the tool more widely. Updated 2026-11-30.

## Where it stands

Phases 1 to 8 are built and merged into `main` (2026-11-24): the CLI, the
web GUI and desktop app, the effects (audio-style, data, pixel and
adjustments), masks, presets, crop, work size, picking up old edits,
project files, and the pull effect with brushes and pins. Releases since:
0.2.0 (crop the result), 0.2.1 (panning past the edges), 0.3.0
(filters, mask switches and a tidier mask list, 2026-11-26) and 0.4.0
(jams and setlists, the add tab and effect rail, six more effects,
2026-11-28); see `CHANGELOG.md`. It runs on Phil's Arch LXC behind a Cloudflare Tunnel with
Access, and Phil is using it for a week (from 2026-11-25), collecting notes
before more changes.

## Release plan (Phil, 2026-11-30)

The order of the next releases. Details of each item live further down
(linked); this section is the schedule. Each feature still gets a brief
and an options round before it is built (`~/.claude/feature-design.md`).

### 0.4.1: small fixes

- **The levels midtone field** is too narrow (details below, under 0.4.0).
- **The app's fonts:** Outfit and Courier Prime, as on the site (details below, under 0.4.0).
- **`cargo audit` in the gate:** flags dependencies with published
  security advisories. It downloads the advisory database, so it runs
  in the gate (on this machine) and never in the app. Skipped with a note
  when `cargo-audit` is not installed, as the web checks are without
  `node_modules`.

Crossed off: the Host check for a server without a token (Phil: not
needed; he always uses a token, and the desktop app makes one).

### 0.4.2: the name tab, saving, and speed

Three phases, in this order, all released as 0.4.2 however large it gets
(Phil: "nerd number"). Each phase merges on its own; the tag comes at the
end. From [Phil's notes of 2026-11-28](#phils-notes-2026-11-28).

**Phase 1: saving and names.** Today every export takes the next free
name (`photo-glitch`, `photo-glitch-1`, ...), so saving the same work
again makes a new copy each time. The rule was only ever meant to protect
the original.
- Proposed: the first export of a photo suggests `photo-glitch`. After
  that, the session remembers the name it saved under, and the next
  export suggests the same name; saving onto it asks first ("photo-glitch.tif
  already exists. Replace it?" Replace / Cancel). A new copy only when you
  type a new name or choose "Save as new". This is what Photoshop and GIMP
  do: the first save asks for a name, later saves go back to the same file.
- The original is never written, as now; the command line keeps its rule
  (`--force` to overwrite).
- Open question for Phil: the ending, `-glitch` (says what it is, short)
  or `-glitchrx` (the brand). Claude leans to `-glitch`: exports carry no
  metadata, so the name is the only label, and "glitch" tells a stranger
  more than the brand does.
- Changes the spec's safety rules (a decision record, and SPEC's "never
  overwritten without --force" gains the GUI's confirmed replace).

**Phase 2: the name tab and its menu.** "glitchRx" in a dark tab at the
top left, as on the site, static (it does not slide like the add tab).
Tapping it opens a menu in the add tab's style ([Phil's list](#phils-notes-2026-11-28)):
New photo, Setlists, Export As, Save (replace the current export beside
the original, from phase 1), Add jam, Settings. Mock-ups first: what stays
in the top bar once the menu has it all, and how it looks on a phone and
a desktop. Replaces the "name tab in the app" idea below.

**Phase 3: rendering speed.** Measure first, then fix the biggest costs.
What is known today (2026-11-30):
- **The engine uses one core.** This machine has 16. Many jams split
  cleanly between threads without changing a byte: adjustments (every
  pixel on its own), pixel effects, masks, pull, and audio effects in
  stereo or RGB (each channel is processed alone). Audio effects in mono
  over the whole picture cannot: each sample depends on the ones before
  it. Those need faster code instead (chorus with 5 voices does 5 times
  the work of one).
- **Changing the work size throws away every cached render**
  (`Doc::canvas` in `crates/glitchrx-serve/src/docs.rs`). Switching 4K →
  1K → Full renders everything again from scratch. Fix: keep the caches of
  the last two or three work sizes (memory permitting), so switching back
  is instant.
- **Jams before the one you change are already cached.** Edit jam 10 of
  12 and only 10 to 12 run again. Moving a jam re-runs everything from its
  old or new place, whichever is earlier. So Phil's "adjustment zone" (cheap
  adjustments on top of the heavy effects) already pays off today by
  keeping adjustments last. A zone that keeps them there could also merge
  several adjustments into one pass over the picture (levels, curves, hsl,
  invert and balance are all "this color becomes that color"). Worth
  doing only if measuring shows adjustments cost much; they are probably
  the cheapest jams.
- **The 12-second renders** are most likely the exact render at Full size
  after an edit early in a long stack. Options, with their sacrifices: run
  the exact render only on request when the stack is heavy (the preview
  stays approximate until you ask); render it in pieces so the screen
  fills in as it goes; or work at 4K by default.
- **How to find the rest:** time every jam (log it, and show it in the
  status bar or on the card in a debug mode), and profile the slow ones
  (`perf` and a flame graph show which lines of code the time goes to).
  The modulation effects are the first suspects.
- **"Smushing" (freezing jams into one picture)** is a real feature, and
  the setlist could keep the jams to unfreeze later. Within a session it
  gains little over the cache, which already keeps the picture after each
  jam. It pays off where the cache cannot: after reopening a project
  (stored in the `.glrx`, at the cost of a full-size picture in the file),
  and as a way to lock finished work. It belongs with [groups of jams](#05x-the-rest-in-order)
  (a frozen group), so it waits for 0.5.x.

### 0.5.x: the rest, in order

- **0.5.0: the FFT, and the first effects that need it.** One shared,
  deterministic FFT (D-25 rules), then Filter Curve EQ (reusing the curves
  editor), Change Pitch and Paulstretch ([More Audacity effects](#more-audacity-effects)).
  Check the palette groups as they fill.
- **0.5.1: the rest of the FFT effects.** Noise Reduction (needs a "noise
  profile": a region of the picture, or all of it), Change Tempo and
  Sliding Stretch.
- **0.5.2: ready for beta testers.** [One set of setup steps](#next-round-after-the-week-of-use)
  across the docs, checked by building a fresh Arch container from the
  hosting guide alone; the accessibility gaps (from the 0.4.0 audit, below)
  and a pass with VoiceOver on an iPhone; the site's about, contributing
  and licensing pages. Could move ahead of 0.5.0 (as a 0.4.3) if testers
  struggle to install it.
- **0.5.3: groups of jams, and freezing.** A parent jam holding others,
  with its own switch, mask and opacity; a group can be frozen into one
  picture and unfrozen. A file format change (setlist version 9): full
  design first.
- **0.5.4: the `.glrx` format made official.** The published spec,
  checksums and `glitchrx verify`, the version that made the file, the
  README inside it; then registration (IANA, shared-mime-info, `file`,
  PRONOM). Phil wants to be walked through each step
  ([details](#the-glrx-project-file-archival-integrity-and-registration)).
- **Later, in no set order:** several pictures (mask cutouts, then an
  image jam, then the vocoder); data carried in pictures (brief first);
  odd uses of ordinary tools as a batch; BMP layout; desktop keyboard
  shortcuts; the low-priority Audacity effects.
- **Big enough for 0.6:** 16-bit pictures (and DNG export with it).
- **With public mode:** the Secure cookie flag and HTTPS on the LAN.
- **Not code:** checking the prod container's hardening (an hour
  together, before sharing it wider).

### Phil's notes 2026-11-28

In Phil's words, lightly tidied; the plan above answers them.

- Put "glitchRx" in the top bar on a black tab, like the add tab but
  static. Perhaps a tap opens a menu in the same style with the options
  already in the top bar and some new ones: New photo, Setlists, Export
  As, Save (overwrite the current one beside the original), Add jam (an
  additional entry?), Settings.
- Naming: "I just wanted to prevent overwriting the original." Once the
  first version is named `*-glitch.*`, it should suggest its existing name
  with a confirmation ("A file with this name already exists. Overwrite?"),
  or whatever is best practice after the first `-glitch`. Perhaps
  `-glitchrx` instead, for the brand. "Something just feels weird when I
  save and it increments... I'm making a billion copies now."
- Performance: what can we gain, even with reasonable sacrifices in
  versatility? Switching from 4K to 1K and back to full seems to throw the
  full-resolution render away. At 12 or so jams, reordering or adjusting
  one has taken 12,000 ms; the new modulation effects seem heavy. Perhaps
  a "rendering zone" for the effect jams with an adjustment area on top
  (curves, levels, hsl), if that is a gain. Engineering-led rendering, or
  deeper code (threads, memory)? See also grouping and merging jams:
  "smushing" to flatten the picture and work from that, with the jams kept
  in the TOML to recreate and ungroup it later.

## Next round (after the week of use)

Agreed on 2026-11-25, to be done together with Phil's notes from the week.

- **Keep the token off the command line and out of the journal.** Done
  (D-77, 2026-11-27): `GLITCHRX_TOKEN` or `--token-file`, masked in the
  startup lines. Prod: drop `--token=...` from the unit and change the
  token once (`docs/hosting.md` 8.5).
- **One set of setup steps across the docs.** Setting up prod from the
  README, `docs/hosting.md` and the rest felt scattered, with steps missing
  from each (Phil, 2026-11-25). Review every place that tells someone how
  to build, install, serve or host it (README, `docs/hosting.md`,
  `docs/macos.md`, `CLAUDE.md`, `justfile` comments, the CLI's own help),
  give each step one home, and have the others link to it instead of
  repeating it. Then walk a fresh Arch container through the hosting doc
  from top to bottom and fix whatever is missing: packages, users and the
  idmap, the bind mounts, the env file, the unit, the tunnel, updating and
  rolling back.

## 0.4.0 (Phil's notes from the week, agreed 2026-11-27)

On branch `token-and-rename` so far: the token (D-77), the file format
names (D-78), how to say `.glrx` ("glerks"), and Add mask (below).

**Names (Phil's, settled 2026-11-27).** Only what people see changes;
the code keeps its names, and VOCAB.md maps one to the other.
- **Steps become jams** ("jamming" the picture).
- **Recipes become setlists**, and the Presets sheet becomes Setlists.
  The top bar's bookmark becomes Lucide's `list-restart`.
- **Projects stay projects.** (`.glrx` is said "glerks"; no other use of
  the word.)
- **In the file:** setlists say `format = "glitchrx-setlist"` (D-78's
  `glitchrx-recipe` never shipped) and write each jam as `[[jam]]`; both
  older forms (`glitcharaxia-recipe`, `[[step]]`) still read.
- **Command line:** new flags (`--setlist`, `--save-setlist`, ...) with the
  old ones kept as hidden aliases.
- **Sweep:** every label, tooltip, aria label, notice and server error
  message, the README and the CLI help. A test that fails on a leftover
  "step" or "recipe" in user-facing text.
- **Done 2026-11-27 (D-79).** Also renamed, since people open them: the
  `.setlist.toml` beside exports, `setlist.toml` inside a `.glrx`, and the
  server's `setlists` folder (moved from `presets` on first start).

**Icons across the app** (Claude builds, Phil reviews): a check for Done,
a floppy disk (Lucide `save`) for Save, an X for Cancel. Each keeps its
name in a tooltip and an aria label. After the rename, so the labels are
swept once. Done 2026-11-27 (D-80).

**Tweaks.**
- Done: the mask section's button reads "Add mask", and the venetian
  mask beside it is gone (the step header's does the same job).

**Features** (brief and an options round each, per
`~/.claude/feature-design.md`):
- **Editing the jam list is a focus mode on phones** (done 2026-11-27,
  D-81, on desktop too). The Encoding and
  Canvas cards hide; a pinned bar at the top of the pane holds "Jams" and
  a check to finish. A check also goes at the bottom, left of the dice,
  copy and trash.
- **Renaming jams** (done 2026-11-27, D-82). A jam can have its own name; in edit mode the
  effect's name shows under it in grey. One optional field in the file.
- **The export bar moves to the top** (done 2026-11-27, D-85), where "Rendering..." shows, with a
  floppy disk and a trash can in place of the words. **Cancel**, and a
  **progress bar**: per jam ("jam 3 of 7"), then an indeterminate bar
  while encoding. An AVIF encode cannot be stopped once started; cancel
  then discards the result when it finishes.
- **More info on encodings and effects** (done 2026-11-27, D-83), behind
  the More info chevron: what each encoding was for (mu-law and A-law were telephone
  companding), and what the effect would do to sound. Claude drafts the
  text, Phil edits; only where it earns its place.

**Effects.**
- **Invert gains color modes** (done 2026-11-27, D-84; Phil: into the existing invert, all of
  them, top priority): GIMP's invert, linear invert (in linear light),
  value invert (HSV), hue invert (rotate 180 degrees), saturation invert,
  lightness invert keeping the color (LAB L), solarize (invert above a
  threshold), and per-channel invert. Today's invert stays the default
  mode, byte for byte.
- **Audacity effects, the half without an FFT** (done 2026-11-28, D-89):
  Tremolo, Ring modulation, Flanger, Chorus, Generate Noise, Generate
  Tone. Their icons are provisional until Phil picks.
- **The palette reorganization** (done 2026-11-28): the add tab on phones
  (D-86), the effect rail on desktops (D-87), and six groups with a new
  Modulation (D-89). Revisit as the FFT effects arrive.

**From the 0.4.0 audit (2026-11-28; D-90 fixed the two urgent ones).**
- **A server started without a token** has no other guard. A web page can
  reach it through the browser by DNS rebinding and read the library.
  Refuse requests whose `Host` is not the machine's own name or address
  when there is no token, and warn when binding beyond 127.0.0.1 without
  one. **Crossed off** (Phil, 2026-11-30: not needed; he always uses a
  token, and the desktop app makes one).
- **HTTPS on the LAN,** if the tunnel goes: a certificate the phones trust
  (Caddy with its own CA installed on them, `mkcert`, or Tailscale's
  `tailscale serve`). Brings the share sheet back in place of the save
  viewer (D-92) and allows the Secure cookie flag. Setup, not code.
- **The Secure cookie flag** once the page is served over HTTPS (behind the
  tunnel): set it when the request came in over HTTPS
  (`X-Forwarded-Proto`). With public mode.
- **`cargo audit` in the gate**, to flag dependencies with security fixes. In 0.4.1.
- **Check the container's hardening** on the box: an unprivileged LXC, the
  unit's sandboxing (section 8.4 of `docs/hosting.md`), write access to
  the glitch dataset only. An hour with Phil.
- **Accessibility, small gaps:** on phones the effect descriptions are only
  tooltips, which VoiceOver does not reliably read; opening the add tab
  from a keyboard leaves focus on the + rather than in the groups; the
  rail's menu has no Home and End; group labels are about 11 px. And one
  pass with real VoiceOver on an iPhone.
- **Data carried in pictures** (Phil's idea): an export carrying its
  setlist, or any payload, in its metadata (XMP or EXIF in a JPEG, a text
  chunk in a PNG), optionally encrypted with a passphrase of its own (not
  the server token, or changing the token would orphan every earlier
  picture), so it reads as noise without the key. A field of random bytes
  shows that something is there, though not what. Hiding it in the pixels
  themselves (steganography) survives only lossless formats and must come
  after the effects. Brief and options round first.

**0.4.1 (or 0.5.0): the app's fonts.** Outfit for all text but headings
(Young Serif stays), Courier Prime for monospace, as the site already has
(Phil, 2026-11-29). Self-hosted like Young Serif (`@fontsource-variable/outfit`,
`@fontsource/courier-prime`); `--font` in `web/src/app.css`, and the two
monospace stacks (app.css, MoreInfo.svelte). Check the smallest labels on a
phone (rail and add-tab labels, column titles at 0.62rem): Outfit may need
a size or weight nudge where SF Pro was tuned for them. Then update SPEC
and the GUI design rule in CLAUDE.md.

**0.4.1: the levels midtone field is too narrow** (Phil, 2026-11-29). On a
desktop, the gamma box between the input sliders' black and white numbers
cuts its value off: 0.99 shows as "0.9(". Seen in the README screenshot
of View from the Alley's levels jam. The field is the middle `input.num`
in `web/src/components/LevelsField.svelte`; size it for four characters
(`1.00`, `0.99`, `10.0`) like its neighbors, check the same row on a phone,
and look for other number fields that are too narrow while there.

**0.4.2 phase 2: the site's name tab in the app.** The site shows
"glitchRx" in a dark grey tab hanging from the top edge, over the
translucent bar (the edge tab's outline turned on its side; `TAB` and
`tabPath` in `site/src/layouts/Base.astro`). Scheduled with its menu in
the [release plan](#042-the-name-tab-saving-and-speed) (2026-11-30).

**After 0.4.0.**
- **The docs and showcase site** (Astro, in `site/` in this repo, so docs
  change in the same commit as the code; Phil, 2026-11-27). Under way on
  the `site` branch (2026-11-29):
  - **Built:** the front page (option D of the mock-ups: the name and
    titles in inverted text across pictures, the docs lists at the top);
    the gallery, each photo with its versions in a filmstrip, press and hold
    for the original, and setlist cards that show jam names with the
    settings on demand; every docs page (install, first jam, setlists,
    hosting, glossary, `.glrx` and FAQ written for readers in
    `site/src/content/guide`; effects and what's new straight from the
    repo). Pictures are served as AVIF, whose full-resolution color keeps
    glitch texture that WebP smears.
  - **The gallery's projects** (a folder per photo of drop-in `.glrx`
    files, rendered at build time) are gitignored, being 9 to 33 MB each,
    and live only in `site/src/content/gallery/PHOTO/` on this machine:
    the site is built here and only `site/dist` (plain files) goes out, so
    the projects never travel (decided 2026-11-29). Not in git means not
    backed up by git: they need this machine's own backups.
  - **Merged into main and live** at https://glitchrx.app (2026-11-29):
    its own container, nginx and a Cloudflare Tunnel (`docs/hosting.md`
    section 9), published with `just site-deploy`. The README has badges
    and screenshots (`docs/images/`, shared with the site), and both call
    for beta testers at beta@glitchrx.app. **Still to come:** about,
    contributing and licensing pages (0.5.2).
- **0.5:** the shared FFT and the effects that need it (Change Pitch,
  Paulstretch, Noise Reduction, Filter Curve EQ, Change Tempo, Sliding
  Stretch).
- **Groups of jams:** a parent jam holding others, with its own on/off,
  mask and opacity. A file format change; full design first.
- **Several pictures**, in this order: a library of mask cutouts to place
  on other photos as a jam; an "image" jam that blends in a second photo;
  only then tabs, linked edits or a project inside a project. Vocoder
  waits for this.
- **Odd uses of ordinary tools** as a batch: wild curves, posterize,
  channel swaps, levels on one channel.

## For Phil before sharing

- **Rewrite the README in your own voice.** Done (2026-11-29): your intro,
  a screenshot, gallery pictures, badges and the beta call at the top; the
  reference parts below. Trimming the reference into the site's docs is
  still open (0.5.2 covers the setup steps).
- Decide how friends will reach it: the desktop app (see
  [macOS](#macos-build-for-friends)) or a hosted page (see
  `docs/hosting.md`).

## Candidates for the next phase

Unscheduled; pick any.

### 16-bit pictures

**Phil wants this** (2026-11-26). It stays here until it is scheduled.

**What it is.** Today every picture is 8 bits per color channel (256
levels) inside the tool. 16-bit TIFFs and PNGs already open, but they are
reduced to 8 bits on the way in, and outputs are 8-bit.

**Why it matters.**
- Edits with many steps, especially levels and curves, keep smoother
  gradients with 65,536 levels than with 256 (less banding in skies).
- The byte effects would see different data: a 16-bit sample would line up
  with one 16-bit color channel, so `s16le` and friends would bend whole
  color values rather than pairs of neighboring bytes. That is a new
  look, not just more precision.
- Exports could be 16-bit TIFF and PNG, which Lightroom and Photoshop edit
  with more headroom.

**Your TIFFs.** Lightroom, Photoshop and most scanners write 16-bit TIFFs
by default, so yours may well be. To check, in a folder of them:

    exiftool -BitsPerSample *.tif

(`8 8 8` is 8-bit, `16 16 16` is 16-bit). Or, without exiftool, `file
*.tif` on Linux or Get Info / Preview's inspector on a Mac.

**Effort.** Large. The raster type, every effect, the golden hashes and the
encoders change. A phase of its own, probably split into a 16-bit pipeline
first (precision, 16-bit export) and the new byte look second.

### The .glrx project file: archival integrity and registration

Phil, 2026-11-26: make the project file something that lasts and that
other tools recognize. Today a `.glrx` is a zip of `mimetype`,
`project.toml`, `recipe.toml`, the original photo (location removed) and
`preview.jpg` (1024 px on the long side, JPEG quality 85), so the photo
and readable steps are recoverable with any unzip tool.

**Done (D-78, 2026-11-27): renamed to `glitchrx`.** New files say
`application/vnd.glitchrx.project`, `glitchrx-project` and
`glitchrx-recipe`; the desktop app id is `app.glitchrx`. Files with the
old names keep opening.

**Archival integrity:**
- **A published format spec** (`docs/glrx-format.md`): every entry, every
  key, the versions and how they upgrade. The biggest single step: a format
  others can read without the app is what makes it real. It should also
  state the compatibility rule: keys that change the picture make an older
  build refuse the file (as now), and display-only keys (notes, overlay
  settings) are skipped by older builds, as PNG does with critical and
  ancillary chunks.
- **Checksums in the manifest** for each entry and for the finished
  render, with a `glitchrx verify` command that confirms the file is
  intact and still replays to the same picture (a fixity check, in
  archive terms).
- **The glitchRx version that made it**, recorded in the manifest. Every
  release is tagged, so any file can be replayed exactly years later.
- **Optional title, author, notes and license fields.**
- **A `README.txt` inside the zip** saying what the file is, how to say
  it (`.glrx`, "glerks"), and how to read it without the app.
- **The Easter egg:** the zip's archive comment (`unzip -z` prints it,
  nothing else reads it), or the README. Not the `mimetype` entry, which
  has to match exactly for the app to recognize the file.

**Phil wants to be closely involved** (2026-11-27): walk him through each
step of making the format legitimate (the spec, the checksums, every
registration) as it happens, explaining what it is and why, rather than
doing it and reporting back. He makes the calls on names and wording.

**Registration (after the spec and the rename):**
- **IANA media type** in the vendor tree (RFC 6838): free, first come,
  a light review; needs the public spec and a contact.
- **shared-mime-info** (Linux desktops recognize and name the file).
- **The `file` command's magic database** (`file x.glrx` says what it is).
- **An exported type (UTI) in the macOS app.**
- **PRONOM**, the UK National Archives' format registry, where archives
  look formats up: the archival credibility.

There is no registry for file extensions; `.glrx` becomes known through
the places above.

### DNG export

**What it is.** DNG is Adobe's open raw format (2004), meant as a lasting,
documented alternative to each camera maker's own raw files. Some cameras
write it directly (Leica, Pentax, Ricoh, and phones through Apple ProRAW
and Android's camera API), and archives such as the US Library of Congress
list it as a preferred format for raw camera files. Most big camera makers
never adopted it, so "the future of raw" came true only in part, but it is
a well-supported, well-documented format that will stay readable.

**What it would mean here.** glitcharaxia's output is finished pixels, not
sensor data, so it would write a "linear DNG": in effect a TIFF with DNG
tags. Lightroom would treat it like a raw file (its raw sliders, profiles,
non-destructive edits), which is a nice way to keep working on a glitch.
For pure archiving it adds little over the TIFF export, which already
keeps every pixel.

**Effort.** Small to medium: the TIFF writer plus the DNG tags, checked in
Lightroom and with Adobe's DNG validator. A good fit together with 16-bit.

### BMP layout

When people databend in Audacity, they often open a BMP file. BMP stores
each pixel as blue, green, red (not red, green, blue) and the rows from the
bottom of the picture to the top. So an echo that runs "forward" through
the file runs upwards on the picture, and channel effects hit different
colors. A recipe setting `layout = "bmp"` would reproduce that look.
Small to medium effort; the main work is tests and making masks and the
crop still line up.

### Desktop keyboard shortcuts

Phil, 2026-11-24: define a sensible set once he has time at a desktop.
No action until then. Today there are undo and redo (Ctrl or Cmd with Z,
Y), `\` held for the original, `Z` to zoom, Esc to leave full view, and
the mask shortcuts (B, E, `[` and `]`, Enter, Esc, Delete).

### More Audacity effects

Phil wants to try nearly all of these (2026-11-25): build them, let him
use them, then decide together which to keep and which to sunset. Listed
by priority. Already built: Echo, Delay, Reverb, Amplify, Invert, a
bitcrusher, Reverse, cut and paste (shift, shuffle), Repeat (stutter),
Phaser, Wahwah, Distortion and Change Speed.

Rules for all of them: the raster's length never changes, and the result
is deterministic (D-25: basic f64 operations, our own sine and FFT, seeded
ChaCha8). Effects that change length in Audacity (Change Tempo,
Paulstretch, Sliding Stretch) work inside their window, as `speed` does.
Several need an FFT, ours, written once and shared; that is the biggest
single piece of work here.

**High priority: what the databending community uses**

Built on 2026-11-25 (SPEC 6.7, D-71), on branch `filters` for Phil to try:
Bass and Treble and the four pass filters (items 1 to 4), in a new
Filters palette group.

1. **Bass and Treble.** Probably the most used after Echo: a low and a
   high shelf. Bass smears color in soft horizontal waves; treble
   sharpens and fringes edges. Cheap (two biquads).
2. **Low-pass filter.** Smears along the rows like a motion blur that
   wraps.
3. **High-pass filter.** Leaves edges and outlines on grey, close to an
   emboss.
4. **Band-pass and Notch filters.** The same family: keep or remove one
   band of detail. Possibly one `filter` effect with a type setting
   rather than four effects; decide when building.
5. **Filter Curve EQ / Graphic EQ.** A drawn frequency curve, the general
   form of all the above. Could reuse the curves editor.
6. **Change Pitch.** Keeps the length, so it fits as is. Repeats and
   squeezes detail with a seam pattern, different from speed. (FFT or
   a time-domain pitch shifter.)
7. **Paulstretch.** Extreme stretching: soft streaks and washes, popular
   for dreamy results. Needs the FFT.
8. **Noise Reduction.** Used for its artifacts: smeary, watercolor-like
   blocks. Needs the FFT and a "noise profile" (a region of the picture,
   or the whole of it).
9. **Tremolo.** (Done in 0.4.0, D-89.) A wave on the volume: regular bands of light and dark that
   drift across the rows. Audacity's waveforms: sine, triangle, sawtooth,
   inverse sawtooth and square (the square gives hard stripes).

**Second priority: recommended, less common in the community**

1. **Vocoder, with a second picture.** One photo's texture carried by
   another's shapes. The first two-input effect: it needs a way to pick
   the second picture (a recipe path, a project asset) and a home for it
   in `.glrx` projects.
2. **Ring modulation.** (Done in 0.4.0, D-89.) Multiplying by a carrier wave: hard, regular
   stripes and moire. (A Nyquist plug-in in Audacity, not built in.)
3. **Flanger and Chorus.** (Done in 0.4.0, D-89.) Short delays that sway: wavy, doubled ghosts,
   a cousin of phaser. (Plug-ins in Audacity.)
4. **Sliding Stretch.** Speed or pitch that changes along the window: a
   gradient from intact to smeared, which masks only approximate today.
5. **Change Tempo.** Stretch without changing pitch, inside a window.
   Close to Paulstretch at small amounts; try both and keep one if they
   look alike.
6. **Generate Noise, mixed in.** (Done in 0.4.0, D-89.) Grain in the data domain (white, pink,
   brown noise), seeded.
7. **Generate Tone, mixed in.** (Done in 0.4.0, D-89.) A stripe or moire pattern laid over the
   photo (sine, square, sawtooth, at a chosen period in rows or px).

**Low priority: rarely wanted results, listed for completeness**

- **Compressor and Limiter.** Mostly move contrast, which levels and
  curves do with more control; the compressor's attack and release give a
  smeared contrast along the rows that levels cannot.
- **Normalize and Loudness Normalization.** Stretch contrast to the full
  range; close to auto levels.
- **Fade In, Fade Out, Adjustable Fade.** A brightness ramp, mostly
  covered by a gradient mask with amplify.
- **Leveler.** A soft, gentle distortion; likely looks like `distort` at
  low settings.
- **Click Removal, Clip Fix, Repair.** Meant to smooth spikes; on a photo
  probably a faint softening. Try once.
- **Auto Duck, Truncate Silence.** Need a second track or change length;
  probably not worth adapting.

**Organizing the palette.** Since 0.4.0 it has six groups: Audio,
Modulation, Data, Filters, Pixel and Adjust (D-89), the GUI's own, so an
effect can sit where it looks at home without changing how it works.
The plan below was the starting point. Before that it had four groups (Audio, Data, Pixel,
Adjust) in rows of five. With up to twenty more effects, Audio alone
would run to five rows. Plan before building: split Audio into smaller
groups, for example

- *Time:* echo, delay, reverb, stutter, speed, pitch, tempo, Paulstretch,
  sliding stretch
- *Filters:* bass and treble, the pass filters, EQ, phaser, wahwah,
  flanger, chorus
- *Volume:* amplify, tremolo, ring modulation, distort, compressor,
  normalize, fade
- *Spectral:* noise reduction, vocoder
- *Generate:* noise, tone

plus Data, Pixel and Adjust as now. Possibly also groups that fold shut,
or the most used ones first. Mock it up with Phil before building.

**Sunsetting.** An effect taken out must still render in old recipes and
projects, byte for byte. So "sunset" means hidden from the palette (and
`--list`, perhaps behind a flag), not removed from the engine. Decide the
details before the first one goes.

### Smaller ideas

- Dragging mask parts from one step to another (copy and paste already
  works).
- Per-effect strength sliders (D-38 explains why opacity covers most of
  this today).
- Pull: build the displacement map on several cores. Resizing a brush whose
  strokes go back a long way rebuilds everything after its first stroke
  (about 0.4 s a frame for 40 strokes on a 12 MP photo). Each small step of
  a stroke reads the map as it was and writes afterwards, so its rows can
  be shared out between threads without changing a byte.

## Done or crossed off

- **App icon.** Phil likes it (2026-11-23). Revisit only when he wants to
  play with it again.
- **Recipe work size.** Built in Phase 5b (D-48).
- **Several hsl color ranges at once.** Built after Phase 6 (D-57).
- **A histogram in the levels editor.** Built as the classic levels view (D-60).

## Future (after the tool is shared)

### RAW import

Put off until well after sharing (Phil, 2026-11-23). There are dozens of
camera raw formats, and turning sensor data into a picture needs
demosaicing, white balance, color profiles and a tone curve: a raw
developer in its own right. Converting to DNG first does not remove that
step. JPEG, PNG, TIFF, WebP and AVIF cover the need for now; export a TIFF
from Lightroom to glitch a raw photo.

If it ever happens, the likely route is a library such as LibRaw (C, LGPL)
or `rawler` (Rust), with the tool's own determinism rules applying only
after the picture is developed.

### macOS build for friends

The full build steps are in `docs/macos.md`. For a close friend or family
member without an Apple developer account:

- **Building it on their own Mac** avoids every security prompt: an app
  you build yourself runs as is. Section 1 and 2 of `docs/macos.md` are
  about 30 minutes of setup.
- **Sending them the app** (AirDrop, a download, a USB stick) works too,
  but macOS marks it as downloaded and refuses to open it the first time.
  On macOS 15 (Sequoia) and later, right-click and Open no longer offers a
  way past this. They need to either:
  - open System Settings, Privacy and Security, scroll down, and click
    **Open Anyway** next to the message about glitchrx, then confirm; or
  - run, once, in Terminal:

        xattr -dr com.apple.quarantine /Applications/glitchrx.app

  Before sending a build, make the static libjpeg-turbo build described in
  `docs/macos.md` section 6, or the app will only run on a Mac with
  Homebrew's `jpeg-turbo` installed.
- **Without any warnings at all** needs the Apple Developer Program (99 USD
  a year), signing and notarization: section 5 of `docs/macos.md`. Only
  worth it for a wider release.

### Public hosting

Steps, hardware and the Cloudflare Tunnel question are in
`docs/hosting.md`. In short: fine for a close circle soon, with a locked
down container and Cloudflare Access; a public site needs a "public mode"
built first.
