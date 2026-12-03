# Roadmap

Where glitcharaxia is going, release by release. Each coming version has a
section saying what goes in it; the next one or two are specified in
`SPEC.md` section 10, and their decisions go in its decision log. Once a
version ships it leaves this file: what changed is in `CHANGELOG.md`, and
why in the decision log. Ideas without a version wait under
[Later](#later-in-no-set-order), and the longer write-ups behind several
items are under [Reference](#reference). Updated 2026-12-02.

## Where it stands

Released: 0.1.0 to 0.4.2 (2026-12-02; saving keeps the name, Save over,
renders several times faster on a machine with several cores; the speed
work is written up in `docs/speed/report.md`). Phases 1 to 8 of the spec are built. It
runs on Phil's Arch LXC behind a Cloudflare Tunnel with Access. Since
2026-11-29 the repository is public on GitHub, the site is live at
https://glitchrx.app, and the README and the site ask for beta testers at
beta@glitchrx.app.

## 0.5.0: the FFT and the rest of the Audacity effects

Spec: `SPEC.md` section 10, "0.5.0". One shared, deterministic FFT
(D-25's rules), then Filter Curve EQ (reusing the curves editor), Change
Pitch and Paulstretch, in the Filters group for now; Bass and Treble's
preview made to match the export. Then, folded in from 0.5.1 (Phil,
2026-12-02: "go ham with the rest of the Audacity effects in 0.5.0"):
Noise Reduction (needs a "noise profile"), Change Tempo and Sliding
Stretch. See [More Audacity effects](#more-audacity-effects). Check the
palette groups as they fill.

## 0.5.1: original effects

Effects beyond Audacity's list (Phil, 2026-12-02), from the ideas under
[Later](#later-in-no-set-order), "Original effects". Started on the
`original-effects` branch (cut from `fft`, 0.5.0 not yet merged) with
three examples for Phil to judge before the rest (Phil, 2026-12-03:
"I want to see a few examples before you do all of them"): Frequency
Shift, Keep the Loudest and Brightness Drag. Spec: `SPEC.md` section
10, "0.5.1".

## 0.5.2: ready for beta testers

Could move ahead of 0.5.0, as a 0.4.3, if testers struggle to install it.

The first tester (2026-12-02) is hosted by Phil from 0.4.2: their own
container, with its own ZFS dataset under a quota and nothing of Phil's
mounted, reached through Cloudflare Tunnel and Access (`docs/hosting.md`
section 2). Phil's fresh install of that container is the walkthrough
the first item below asks for: what was missing or unclear goes into it.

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
- **Accessibility, small gaps:** on phones the effect descriptions are only
  tooltips, which VoiceOver does not reliably read; opening the add tab
  from a keyboard leaves focus on the + rather than in the groups; the
  rail's menu has no Home and End; group labels are about 11 px. And one
  pass with real VoiceOver on an iPhone.
- **The site's about, contributing and licensing pages.**
- **Trimming the README:** its reference parts into the site's docs, once
  each step has one home.

## 0.5.3: groups of jams, and freezing

- **Groups of jams:** a parent jam holding others, with its own on/off,
  mask and opacity. A file format change; full design first.
- **Freezing** ("smushing", Phil, 2026-11-28): a group rendered into one
  picture and worked on top of, with its jams kept in the setlist so it
  can be unfrozen. Stored in a `.glrx` it saves re-rendering after
  reopening, at the cost of a full-size picture in the file. Designed
  together with groups.

## 0.5.4: the .glrx format made official

The published spec, checksums and `glitchrx verify`, the version that made
the file, the README inside it; then registration (IANA,
shared-mime-info, `file`, PRONOM). Phil wants to be walked through each
step. See [The .glrx project file](#the-glrx-project-file-archival-integrity-and-registration).

## Later, in no set order

- **The name tab's menu** (from 0.4.2, Phil, 2026-12-01: "I don't think we
  have the options really to utilize it well"). A tap on "glitchRx" opens
  a menu in the add tab's style: New photo, Setlists, Export As, Save, Add
  jam, Settings. Worth it once there is more to put there (several
  pictures, project commands). Mock-ups first.
- **Speed on small machines** (after 0.4.2's speed work; measuring only,
  nothing changes). Run the speed benchmark limited to 1, 2, 3, 4 and 8
  threads on the desktop (`RAYON_NUM_THREADS`, plus `taskset` to pin the
  cores), for a curve of time against cores; check that glitchRx sees a
  container's CPU limit (a cgroup quota as well as a core list) and sizes
  its thread pool to it; run the same benchmark and the gallery's setlists
  on the real 3-core server container; measure memory with kept masks and
  three work sizes at 24 MP. Then write the hardware guidance in
  `docs/hosting.md` and the speed report from measurements instead of
  estimates.
- **The serial-effect slowdown** from 0.4.2's threading (speed +22%, echo
  +14%, others +5 to 13%; `docs/speed/report.md` section 6): read the
  generated code for those loops and steer the compiler's inlining.
- **Quick previews while dragging on long setlists.** Editing an early jam
  re-runs every jam after it: thirty chorus jams after a flanger take about
  2 s a preview even on a fast desktop. Options:
  - *A smaller preview while a slider moves,* the full one when it stops.
    Effort: small to medium, about a day. The page sends a smaller box
    while a slider is held; the server keeps a second preview cache at
    that size (today a new size drops the cached jams, so the jams before
    the edited one would re-run at each switch).
  - *The edited jam's own result first,* the jams after it catching up.
    Effort: small to medium, about a day. The page asks for the setlist
    cut at the edited jam (already cached up to there, so fast), then the
    whole; the mask view already asks for such cut setlists. Needs a
    separate request counter so the two do not cancel each other, and a
    sign on the picture that the later jams are still coming.
  - *Leave it as is* (the exact render is the point).

  Phil (2026-12-02): "I would need to see and interact with both of these
  to decide if it's worth changing or leaving as is." So: both as
  prototypes behind a switch in Settings (they share the slider-held
  detection, about two days together), tried on a long setlist, then
  decided.
- **Previews that match the export for the filters in Mono and Stereo**
  (Phil, 2026-12-02: Bass and Treble's live preview is dramatically off,
  and he would like it accurate). Cause, confirmed on a test scene: a
  preview shrinks the picture's shapes, so their frequencies scale, but
  in Mono R, G and B alternate every 3 samples at any size; a filter
  scaled for the shapes lands somewhere else against that alternation
  (`high=2px` at full size gives the preview's colors). Fix: on a scaled
  preview, run the five biquad filters (and `eq`) through the FFT, giving
  each frequency the filter's response at the frequency it stands for at
  full size. Split each frequency into its alternation part, which stays,
  and its shape part, which scales: with g samples to a repeating group
  (3 in Mono u8), f = (v + k) / g becomes (s v + k) / g. Exports are
  untouched; RGB needs nothing (no alternation). Effort: about a day.
- **Original effects** (Phil, 2026-12-02: "I think you could create
  something really unique"). Ideas beyond Audacity's list, for a brief
  and an options round; most use the FFT 0.5.0 built:
  - *Frequency shift:* every frequency moved up by the same amount (not
    pitch, which multiplies), so detail stops lining up with itself:
    metallic, inharmonic stripes.
  - *Spectral freeze:* one frame's spectrum held across the window, with
    fresh phases: a texture sampled from one spot and spread.
  - *Keep the loudest:* each frame rebuilt from its few strongest
    frequencies only: the picture redrawn as a handful of stripes.
  - *Row cross-synthesis:* each row's magnitudes with the phases of the
    row above (or a row further up): a vocoder without a second picture.
  - *Phase crush:* phases rounded to a few angles, as bitcrush rounds
    levels: crystalline, faceted edges.
  - *Self-modulated delay:* an echo whose delay follows each sample's own
    brightness: bright areas drag further, flowing organic warps.
  - *Plucked string (Karplus-Strong):* a short delay fed back through a
    gentle smoothing: each edge rings into a decaying, tinted streak.
  - *Row resonance:* a comb filter tuned to exactly one row, an image's
    own "note": vertical echoes and stacking that no sound effect has.
- **Sweet spots on the sliders** (Phil, 2026-12-03, a spark of an idea,
  no action yet). Zones painted on each effect's sliders by taste: Gruvbox
  green for the sweet spot, yellow for the danger zone, red for absolute
  destruction, perhaps with the slider itself taking the zone's color and
  a glowing marker on top (Phil has a glowing-button element from another
  project to show when this comes up). Purely UI: no effect changes. The
  zones are an artistic call; measuring how far each setting moves the
  picture from the original (and screenshots at several settings) could
  give a first draft for Phil to correct.
- **Each jam's time on its card** (from 0.4.2 phase 3a, parked by Phil,
  2026-12-01: the full render's time below the picture already says how
  long a setlist takes; the work is making it faster). The server logs
  each jam's time with `GLITCHRX_TIMINGS=1` in the meantime.

- **Several pictures**, in this order: a library of mask cutouts to place
  on other photos as a jam; an "image" jam that blends in a second photo;
  only then tabs, linked edits or a project inside a project. Vocoder
  waits for this.
- **Data carried in pictures** (Phil's idea): an export carrying its
  setlist, or any payload, in its metadata (XMP or EXIF in a JPEG, a text
  chunk in a PNG), optionally encrypted with a passphrase of its own (not
  the server token, or changing the token would orphan every earlier
  picture), so it reads as noise without the key. A field of random bytes
  shows that something is there, though not what. Hiding it in the pixels
  themselves (steganography) survives only lossless formats and must come
  after the effects. Brief and options round first.
- **Odd uses of ordinary tools** as a batch: wild curves, posterize,
  channel swaps, levels on one channel.
- **BMP layout.** See [BMP layout](#bmp-layout).
- **Desktop keyboard shortcuts.** See [Desktop keyboard shortcuts](#desktop-keyboard-shortcuts).
- **The low-priority Audacity effects** and the second-priority ones not
  yet built (vocoder, which waits for several pictures). See [More
  Audacity effects](#more-audacity-effects).
- **Smaller ideas.** See [Smaller ideas](#smaller-ideas).

## 0.6: 16-bit pictures

Big enough for a minor version of its own, with DNG export alongside. See
[16-bit pictures](#16-bit-pictures) and [DNG export](#dng-export).

## With public mode

A mode for sharing beyond a close circle, with separate sessions and no
access to the server's files (`docs/hosting.md`). See [Public
hosting](#public-hosting).

- **The Secure cookie flag** once the page is served over HTTPS (behind the
  tunnel): set it when the request came in over HTTPS
  (`X-Forwarded-Proto`). With public mode.
- **HTTPS on the LAN,** if the tunnel goes: a certificate the phones trust
  (Caddy with its own CA installed on them, `mkcert`, or Tailscale's
  `tailscale serve`). Brings the share sheet back in place of the save
  viewer (D-92) and allows the Secure cookie flag. Setup, not code.

## Before sharing more widely (not code)

- **Check the container's hardening** on the box: an unprivileged LXC, the
  unit's sandboxing (section 8.4 of `docs/hosting.md`), write access to
  the glitch dataset only. An hour with Phil.
- Decide how friends will reach it: the desktop app (see
  [macOS](#macos-build-for-friends)) or a hosted page (see
  `docs/hosting.md`).

## Crossed off

- **A Host check for a server started without a token** (DNS rebinding).
  Phil, 2026-11-30: not needed; he always uses a token, and the desktop
  app makes one.
- **App icon.** Phil likes it (2026-11-23). Revisit only when he wants to
  play with it again.
- **Recipe work size.** Built in Phase 5b (D-48).
- **Several hsl color ranges at once.** Built after Phase 6 (D-57).
- **A histogram in the levels editor.** Built as the classic levels view (D-60).

## Reference

The longer write-ups behind items above.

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

### The docs and showcase site

Astro, in `site/` in this repo, so docs change in the same commit as the
code (Phil, 2026-11-27). Built 2026-11-29:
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

### 16-bit pictures

**Phil wants this** (2026-11-26). Scheduled as 0.6 (2026-11-30).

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
