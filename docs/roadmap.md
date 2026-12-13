# Roadmap

Where glitcharaxia is going, release by release. Each coming version has a
section saying what goes in it, and that section is the plan it is built
from. Once a version ships it leaves this file: what changed is in
`CHANGELOG.md`, and `SPEC.md` is updated to match. Ideas without a version wait under
[Later](#later-in-no-set-order), and the longer write-ups behind several
items are under [Reference](#reference). Updated 2026-12-09.

## Where it stands

Released: 0.1.0 to 0.9.1. 0.5.0 (2026-12-04): glitchRx's own FFT, six
more effects after Audacity's, five of its own, and the picker grouped
along Audacity's menu. 0.6.0 (2026-12-04): 16-bit pictures. 0.7.0
(2026-12-05): raw photos (RAF, CR2, DNG) and DNG export, through
photoRx's rx-raw. 0.7.1 (2026-12-06): photoRx 0.10.0's rx-raw and its
fixes, and the jam card's folding Toolbox. 0.8.0 (2026-12-07): photoRx
0.14.0 taken up (waiting signals, folders beyond home, desktop downloads,
the dimmed dialogs) and the panel's width by hand. 0.9.0 (2026-12-09):
photoRx 0.15.0 taken up (port 2323, CI and GitHub releases, the AUR
package, Keep running and Open to other devices), the first Mac app, and
the peek at a default (D-108). 0.9.1 (2026-12-09): camera info in
exports and the Include location switch, as photoRx 0.15.2 (D-109). The speed work of 0.4.2 is written up in
`docs/speed/report.md`. Phases 1 to 8 of the spec are built. It
runs on Phil's Arch LXC behind a Cloudflare Tunnel with Access. Since
2026-11-29 the repository is public on GitHub, the site is live at
https://glitchrx.app, and the README and the site ask for beta testers at
beta@glitchrx.app.

## 0.6.1: ready for beta testers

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

## 0.10.0: new effects, groups of jams, and freezing

In this order (Phil, 2026-12-09):

- **Compressor and Limiter** (built on branch `0.10.0`, for Phil to
  try): two effects in the Distortion group, one engine
  (`effects/dynamics.rs`), with a lookahead. Settings as sliders for now;
  a drawn transfer curve (level in against level out) is a possible
  later card. More ideas under More Audacity effects below.
- **Vocoder, with a second picture** (built on branch `0.10.0`, for Phil
  to try): the Spectral group, and the project-wide Pictures card it
  picks from (SPEC 8.3); Shapes and Texture shown as the two pictures,
  with a swap. Later, other jams may use the same pictures (a
  Picture jam, a mask from a picture). Still open: opening a second
  photo should not throw away the one already open, and later, tabs to
  move between open photos.
- **File types, and BMP** (after the effects; talk it through first). A
  beta tester asked how file types change the result: in Audacity
  databending, BMPs come out duller and washed out but more versatile,
  TIFFs oversaturated. glitchRx bends the decoded pixels, so today the
  file type changes nothing (but 16 bits); what the tester describes
  comes from how each format lays out its bytes. The BMP layout note
  under Reference is one answer; opening and exporting `.bmp` is
  another, smaller piece.
- **Groups of jams and smushing** (options round 2026-12-11, in
  photoRx's repo: `docs/options/2026-12-11-groups-and-smush.html`;
  Phil picked layout A with the smush line).
  - **Groups** (built, SPEC 8.5): Edit mode's Group gathers the
    selected jams; one level; a name, one switch, opacity. Preset groups
    stay as they are. The group's mask and the green panel (A2, from
    the group Toolbox options page) are built too.
  - **Smush** (built, SPEC 8.6, with the smush line): the jams above a point become one picture, and
    only the jams below re-render. A smush always takes everything above
    it, so it is "smush through here". Edit mode's bar gets Smush with a
    menu (Smush through the lowest selected jam, Smush all, Unsmush),
    and the card view a **smush line** with a handle, dragged down to
    smush and back up to unsmush. Either smushes at once (undo takes it
    back). The save dialog's **Keep the smushed jams**, on by default: on,
    the `.glrx` keeps the smushed jams and what they use; off, only the
    picture, and sounds and pictures only those jams used leave the
    project. The smushed picture shows as a card at the top of the list.
    A setlist file cannot hold the picture, so it saves the kept jams
    unsmushed.
  - photoRx takes both with its glitchrx-core pin. The word is smush in
    both apps (and in the code), unless it feels wrong in photoRx's GUI;
    the GUI's word can change on its own, the file's and the code's stay.

## 0.11.0: the .glrx format made official

The published spec, checksums and `glitchrx verify`, the version that made
the file, the README inside it; then registration (IANA,
shared-mime-info, `file`, PRONOM). Phil wants to be walked through each
step. See [The .glrx project file](#the-glrx-project-file-archival-integrity-and-registration).

## With photoRx 0.12.0: releases that deploy themselves

Planned in photoRx's roadmap (its 0.12.0, Phil, 2026-12-05: "I want it to
automatically deploy after I tag and push"), for both apps. Pushing a tag
(`vX.Y.Z`) runs the gate, and when it passes, three things update with no
one at a keyboard: personal prod (today `git pull --ff-only && just
build-all && systemctl restart glitchrx`, `docs/hosting.md` section 8.5),
the site (today `just site-deploy`), and **the beta server** (today a
checkout of the tag, section 10.8). photoRx writes the brief, with an
options round: GitHub Actions with a self-hosted runner on the LAN, a
timer on each server that watches for new tags and deploys itself, or
Actions building release binaries the servers fetch. Each deploy keeps
the build before it to roll back to, and a failed build leaves the old
one running. Nothing here is built in glitchRx before that brief.

**What the beta server needs, so a deploy can never touch a tester's
data.** Today everything there is the `glitch` user's: the clone and
its builds in `~/glitchrx`, the token and settings in
`~/.config/glitchrx`, and the tester's photos in `~/media` (the ZFS
dataset). A deploy run as `glitch` could therefore delete or overwrite
the tester's files through a single bug (a `git clean -fdx` or an `rm`
in the wrong folder). So, before beta deploys itself:

- **A deploy user of its own** (say `deploy`), owning the code and the
  builds in `/opt/glitchrx` (one folder per release, `current` a symlink
  to the running one), with no write access to `~glitch/media` and no
  read access to `~glitch/.config/glitchrx` (the token). The unit's
  `ExecStart` points at `/opt/glitchrx/current/glitchrx`; the service
  still runs as `glitch`, which `deploy` cannot become.
- **Root for one thing only:** a sudoers (or polkit) rule that lets
  `deploy` run `systemctl restart glitchrx` and nothing else.
- **A tighter unit,** so even a bad build can write only where it must:
  `ProtectSystem=strict`, `ProtectHome=read-only`, and
  `ReadWritePaths=/home/glitch/media /home/glitch/.config/glitchrx`.
- **Builds off the dataset.** The checkout, `target/` (several GB with
  rawler) and Cargo's cache stay on the container's own disk, so a
  build never fills the tester's quota. Building in the container also
  shares its cores with the tester; release binaries fetched from
  Actions would avoid that.
- **Tags only, and only after prod.** Beta never follows `main`. It
  deploys a tag once prod has run it for a while (a hold of an hour, or a
  `hold` file that stops beta updating), so testers get what Phil has
  already used.
- **Not in the middle of someone's session.** A photo the tester opened
  but has not saved lives only in the server's memory and is lost on a
  restart (the jams survive in the browser). The deploy waits until the
  server has been idle for some minutes (an idle time on an endpoint the
  timer can read without the token), or runs at night. The restart
  itself is safe: the server shuts down gracefully, and every save goes
  through a temporary file and a rename, so a stop mid-save never leaves
  half a file.
- **A snapshot first,** from the host: `zfs snapshot
  tank/beta-glitchrx@pre-vX.Y.Z` before each deploy, so whatever goes
  wrong, the tester's files come back. `refquota` does not count
  snapshots, so they do not eat the tester's space. This needs a hook on
  the host, since the container cannot snapshot its own dataset.
- **No runner in the beta container.** A self-hosted Actions runner runs
  whatever a workflow says, with the runner's rights; in the tester's
  container it would be one push away from their files. If Actions is
  chosen, the runner lives elsewhere and beta pulls (a timer, outbound to
  GitHub only, which its firewall already allows), so nothing on GitHub
  holds a key to it.
- **A check after the restart:** the server answers 401 without a token
  (as the LAN server is checked), or the symlink goes back to the build
  before.
- **Rolling back across a format change.** A newer glitchRx always
  opens what an older one saved, not the other way round: a project
  saved after an upgrade may be refused by the build rolled back to. The
  rollback note should say so.

## From photoRx 0.14.0, still to come

Released in 0.8.0 (D-100 to D-104): the waiting
signals, folders beyond home, desktop downloads, the panel's width and the
dimmed dialogs. Left for later:

- **Keep running and Open to other devices** (photoRx's option round C):
  built with photoRx 0.15.0's half (D-106), for 0.9.0.
- **The Lighting step** (highlights, shadows, white and black point, from
  photoRx's `rx-develop`; Phil, 2026-12-07: "I'd like to skip it for now
  ... I'll probably add eventually"). Depend on `rx-develop` as on
  `rx-raw` rather than copy `tone.rs`.

## Later, in no set order

- **Full size with the work size's look** (Phil, 2026-12-12: the 1K
  render looked better than the full one, "is there a way to resample a
  smaller effect during export so that it's the full res but it retains
  the same look?"). Settings in rows or % scale with the canvas; those
  that work sample by sample (reverb's room and damping, filter cutoffs
  and smoothing, grain) reach about 10 times further across the picture
  at 1K than on a 10,000 px scan. Two parts:
  - **A. Enlarged at export** (a point release): the work-size render,
    enlarged to full size with a smooth filter, as an export size
    ("Full, enlarged from 1K"). Exactly the look, as soft as the work
    size enlarged. About a day.
  - **B. Keep the look** (its own release, brief and options round
    first): render at full size with every sample-based setting scaled
    by the ratio to the work size, as audio sounds alike at 44.1 and
    96 kHz. Full detail and nearly the look (grain comes out finer;
    effects with sharp thresholds drift). Opt-in on the setlist, so old
    setlists render as they did. Every effect's settings gone through.
- **Drag to group, in Edit mode** (Phil, 2026-12-12; a point release
  after 0.10.0). As in iOS Reminders: hold a row anywhere and it lifts
  under the finger (Done then leaves Edit mode, not a hold). Between rows
  it reorders, as the grip does now; held a moment (about 0.4 s) over the
  middle of a jam, that jam lights green ("Group with Echo") and letting
  go groups the two; over a group, "Add to Wash"; dragged past a group's
  edge, the jam leaves it. Groups stay one level, preset groups as they
  are; the bar's Group buttons stay. Reuses the smush line's hold, the
  line kept under the finger, and the waiting edge scroll.
- **The name tab's menu** (from 0.4.2, Phil, 2026-12-01: "I don't think we
  have the options really to utilize it well"). A tap on "glitchRx" opens
  a menu in the add tab's style: New photo, Setlists, Export As, Save, Add
  jam, Settings. Worth it once there is more to put there (several
  pictures, project commands). Mock-ups first.
- **Speed, always welcome** (Phil, 2026-12-06: glitchRx is "pretty
  quick" on a 3-core container already; any speed-up we can find is
  still wanted). The candidates are this entry and the two after it.
- **Speed on small machines, measured** (after 0.4.2's speed work;
  measuring only, nothing changes). Run the speed benchmark limited to 1, 2, 3, 4 and 8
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
- **Previews that match the export for the filters in Mono and Stereo**:
  done in 0.5.0 for Bass and Treble, the four pass filters and the EQ
  (`docs/archive/build-plans.md`, parts 5 and 5b).
- **Original effects** (Phil, 2026-12-02: "I think you could create
  something really unique"). All eight ideas were built; five shipped in
  0.5.0 (`docs/archive/build-plans.md`, "0.5.1"). Phase Crush (phases rounded to a
  few angles) and Keep the Loudest were dropped as not outstanding; Row
  resonance became Plucked String at `size=1rows`. More ideas can join
  here.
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
- **Photo tools from photoRx, maybe, much later** (Phil, 2026-12-06:
  glitchRx stays slim on photo effects; the tone equalizer (Zone EQ) and
  the other EQ steps perhaps someday). Not Vignette, Grain, Lens,
  Retouch or Draw lines. The Lighting step is the exception noted above.
- **A bigger project preview for desktop pickers** (Phil, 2026-12-02):
  `preview.jpg` (1024 px) looks fine on a phone but could be a little
  bigger for desktop use, where photoRx's grid shows `.glrx` files by it.
  photoRx reads it by its exact entry name, so keep the name.
- **Smaller ideas.** See [Smaller ideas](#smaller-ideas).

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
  contributing and licensing pages (0.6.1).

### 16-bit pictures

**Shipped in 0.6.0** (2026-12-04, D-97). Kept for the background; the
release itself is in `CHANGELOG.md` and `docs/archive/build-plans.md`.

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

Shipped in 0.7.0 (2026-12-05): a linear DNG of any render, and a raw DNG
of a raw nothing changes (D-98). The notes below are from the planning.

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

1. **Vocoder, with a second picture.** (Planned for 0.10.0.) One photo's texture carried by
   another's shapes. The first two-input effect: it needs a way to pick
   the second picture (a recipe path, a project asset) and a home for it
   in `.glrx` projects.
2. **Ring modulation.** (Done in 0.4.0, D-89.) Multiplying by a carrier wave: hard, regular
   stripes and moire. (A Nyquist plug-in in Audacity, not built in.)
3. **Flanger and Chorus.** (Done in 0.4.0, D-89.) Short delays that sway: wavy, doubled ghosts,
   a cousin of phaser. (Plug-ins in Audacity.)
4. **Sliding Stretch.** (Done in 0.5.0, `slide`.) Speed or pitch that changes along the window: a
   gradient from intact to smeared, which masks only approximate today.
5. **Change Tempo.** (Done in 0.5.0, `tempo`.) Stretch without changing pitch, inside a window.
   Close to Paulstretch at small amounts; try both and keep one if they
   look alike.
6. **Generate Noise, mixed in.** (Done in 0.4.0, D-89.) Grain in the data domain (white, pink,
   brown noise), seeded.
7. **Generate Tone, mixed in.** (Done in 0.4.0, D-89.) A stripe or moire pattern laid over the
   photo (sine, square, sawtooth, at a chosen period in rows or px).

**Low priority: rarely wanted results, listed for completeness**

- **Compressor and Limiter.** (Built in 0.10.0, with a lookahead.) Mostly move contrast, which levels and
  curves do with more control; the compressor's attack and release give a
  smeared contrast along the rows that levels cannot. The useful window is
  narrow: loudness is distance from mid-grey, so only deep shadows and
  bright highlights reach the threshold, and the timings are short beside a
  whole row. Ideas for later, each a real compressor control:
  - *Sidechain from a picture:* a picture from the Pictures card decides
    where the photo is turned down (ducking, the classic pumping). Likely
    the most visible; the most work.
  - *Channel link:* in RGB each color is already compressed on its own
    (unlinked); a link setting would add one gain for all three.
  - *Peak or RMS detection:* RMS follows the average level, so it
    squashes in smoother, broader bands.
  - *Timings as a share of the row,* so the same setting looks alike at
    any size.
  - *A gain-reduction overlay* on the photo, like the mask overlay, showing
    where it acts.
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

### photoRx: cull, then edit (Phil's notes, 2026-12-01 and 02)

Kept from the old `photorx-direction` branch, with where each stands now.
photoRx became a culling app followed by a photo editor (photoRx D-40);
glitchRx stays its own app, growing in step with photoRx rather than
merged into it.

- **The Adjust group as shared code** (Phil: "definitely wanted"): done.
  photoRx's edit mode runs on `glitchrx-core`, so a recipe renders the
  same in both.
- **Opening `.phrx` in glitchRx, and an "Open in glitchRx" link** (Phil,
  2026-12-02 and 06: wanted): overtaken by photoRx D-65 (Phil,
  2026-12-05: "each file should only open in its own app"). The
  workflow is to export from photoRx (a DNG or 16-bit TIFF) and glitch
  that export in glitchRx.
- **The project preview's size:** under Later, above.

### Smaller ideas

- Dragging mask parts from one step to another (copy and paste already
  works).
- Per-effect strength sliders (D-38 explains why opacity covers most of
  this today).

### RAW import

Shipped in 0.7.0 (2026-12-05), through photoRx's rx-raw; the notes below
are from when it was put off (2026-11-23). There are dozens of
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
