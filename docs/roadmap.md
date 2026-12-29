# Roadmap

Where glitchRx is going, release by release. Each coming version has a
section, the plan it is built from; every idea has a release, or is on hold.
Once a version ships it leaves this file: `CHANGELOG.md` says what changed,
and `SPEC.md` is updated. Longer write-ups are under [Reference](#reference).

## 0.14.0: photoRx's tools, several pictures, and new looks

### Editing, and photoRx's tools

The tools photoRx has and glitchRx lacks, and a smoother time editing long
setlists. Briefs and mock-ups first where an item says so.

#### Editing

- **Full size with the work size's look** (Phil, 2026-12-12: the 1K
  render looked better than the full one, "is there a way to resample a
  smaller effect during export so that it's the full res but it retains
  the same look?"). Settings in rows or % scale with the canvas; those
  that work sample by sample (reverb's room and damping, filter cutoffs
  and smoothing, grain) reach about 10 times further across the picture
  at 1K than on a 10,000 px scan. Two parts; B is under New looks:
  - **A. Enlarged at export, smoothly**: export can
    already enlarge the work-size render to the photo's size, with hard
    pixel edges; add a smooth filter (Lanczos) as the other choice.
    Exactly the look, as soft as the work size enlarged. About a day.
- **Desktop keyboard shortcuts.** See [Desktop keyboard shortcuts](#desktop-keyboard-shortcuts).
- **Accessibility, small gaps:** on phones the effect descriptions are only
  tooltips, which VoiceOver does not reliably read; opening the add tab
  from a keyboard leaves focus on the + rather than in the groups; group labels are about 11 px. And one
  pass with real VoiceOver on an iPhone.

#### Speed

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
- **Zoomed in, only the part on screen is rendered,** through masks, groups
  and Collage, with the parts kept between changes, as photoRx does
  (`edit/part.rs` and `parts.rs`). Today the whole photo is rendered and the
  part cut from it.
- **The serial-effect slowdown** from 0.4.2's threading (speed +22%, echo
  +14%, others +5 to 13%; `docs/speed/report.md` section 6): read the
  generated code for those loops and steer the compiler's inlining.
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

### Several pictures

- **Several photos in one window,** as photoRx is to have; built on
  0.12.0's one app at a time.
- **Several pictures**, in this order: a library of mask cutouts to place
  on other photos as a jam; an "image" jam that blends in a second photo;
  only then tabs, linked edits or a project inside a project.
- **The name tab's menu** (from 0.4.2, Phil, 2026-12-01: "I don't think we
  have the options really to utilize it well"). A tap on "glitchRx" opens
  a menu in the add tab's style: New photo, Setlists, Export As, Save, Add
  jam, Settings. Worth it once there is more to put there (several
  pictures, project commands). Mock-ups first.
- **A bigger project preview for desktop pickers** (Phil, 2026-12-02):
  `preview.jpg` (1024 px) looks fine on a phone but could be a little
  bigger for desktop use, where photoRx's grid shows `.glrx` files by it.
  photoRx reads it by its exact entry name, so keep the name.

### New looks

- **Full size, keeping the look** (part B of the smooth enlarging above;
  brief and options round first): render at full size with every sample-based setting scaled
  by the ratio to the work size, as audio sounds alike at 44.1 and
  96 kHz. Full detail and nearly the look (grain comes out finer;
  effects with sharp thresholds drift). Opt-in on the setlist, so old
  setlists render as they did. Every effect's settings gone through.
- **Odd uses of ordinary tools** as a batch: wild curves, posterize,
  channel swaps, levels on one channel.
- **More from Audacity:** the compressor's ideas (a sidechain from a
  picture first) and one try each of the low-priority effects. See [More
  Audacity effects](#more-audacity-effects).
- **Sweet spots on the sliders** (Phil, 2026-12-03, a spark of an idea,
  no action yet). Zones painted on each effect's sliders by taste: Gruvbox
  green for the sweet spot, yellow for the danger zone, red for absolute
  destruction, perhaps with the slider itself taking the zone's color and
  a glowing marker on top (Phil has a glowing-button element from another
  project to show when this comes up). Purely UI: no effect changes. The
  zones are an artistic call; measuring how far each setting moves the
  picture from the original (and screenshots at several settings) could
  give a first draft for Phil to correct.

### Setlists and mask parts

- Dragging mask parts from one step to another (copy and paste already
  works).
- Per-effect strength sliders (D-38 explains why opacity covers most of
  this today).

## 1.0.0: the file formats made official

`.glrx`, photoRx's `.phrx` and ScanRx's `.snrx` together (Phil,
2026-12-22), once all three apps are up to it. 1.0.0 because a published
format is a promise to keep reading it. What is written below for `.glrx`
is the model for the other two, each worked out in its own repository.

The published spec, checksums and `glitchrx verify`, the version that made
the file, the README inside it; then registration (IANA,
shared-mime-info, `file`, PRONOM). Phil wants to be walked through each
step. See [The .glrx project file](#the-glrx-project-file-archival-integrity-and-registration).

### Setup docs and the site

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
- **The site's about, contributing and licensing pages.**
- **Trimming the README:** its reference parts into the site's docs, once
  each step has one home.

### Before sharing more widely (not code)

- **Check the container's hardening** on the box: an unprivileged LXC, the
  unit's sandboxing (section 7.4 of `docs/hosting.md`), write access to
  the glitch dataset only. An hour with Phil.
- Decide how friends will reach it: the desktop app (see
  [macOS](#macos-build-for-friends)) or a hosted page (see
  `docs/hosting.md`).

### Releases that deploy themselves

Planned in photoRx's roadmap (its 0.12.0, Phil, 2026-12-05: "I want it to
automatically deploy after I tag and push"), for both apps. Pushing a tag
(`vX.Y.Z`) runs the gate, and when it passes, three things update with no
one at a keyboard: personal prod (today `git pull --ff-only && just
build-all && systemctl restart glitchrx`, `docs/hosting.md` section 7.5),
the site (today `just site-deploy`), and **the beta server** (today a
checkout of the tag, section 9.8). photoRx writes the brief, with an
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

## On hold until Phil asks

Not planned, and not to be raised.

- **The iPhone icon's background** (Phil is trying his icon theme first).
  All three apps' icons have the same `#1d2021` background; iOS's dark
  look swaps photoRx's and ScanRx's for its own gradient and leaves
  glitchRx's as drawn, why is not known. To try, in order: remove it from
  the home screen and add it again; redraw the slices in
  `scripts/icon.py` without the hairlines between them; draw iOS's
  gradient into `apple-touch-icon.png` (right in the dark look only).
- ○ **Maybe, someday: the buttons and settings, as scanRx's and
  photoRx's** (Phil, 2026-12-20; an idea for Phil to go over, not a plan).
  **Hold: nothing here starts until Phil asks for it, and then only what
  he names.** He considers this app's look finished and delicate: no key,
  button or settings change on the strength of this note, scanRx's look
  or the keys pattern. Its hardware keys (LEDs) are his call, setting by
  setting.
  For reference only: `~/.claude/patterns/keys.md`, "One key for
  everything"; scanRx's `NamingDialog.svelte` and photoRx's
  `SettingsDialog.svelte` for a settings layout.
- **Each jam's time on its card** (from 0.4.2 phase 3a, parked by Phil,
  2026-12-01: the full render's time below the picture already says how
  long a setlist takes; the work is making it faster). The server logs
  each jam's time with `GLITCHRX_TIMINGS=1`, and the opened bottom bar
  shows them (SPEC 9.12).
- **Photo tools from photoRx, maybe, much later** (Phil, 2026-12-06:
  glitchRx stays slim on photo effects; the tone equalizer (Zone EQ) and
  the other EQ steps perhaps someday). Not Vignette, Grain, Lens,
  Retouch or Draw lines. The Lighting step (0.12.0) is the exception.
- **HTTPS on the LAN,** if the tunnel goes: a certificate the phones trust
  (Caddy with its own CA installed on them, `mkcert`, or Tailscale's
  `tailscale serve`). Brings the share sheet back in place of the save
  viewer (D-92) and allows the Secure cookie flag. Setup, not code.

## Alongside photoRx: shared code

How the family shares code is in `CLAUDE.md` ("The family"). The work:

- **Moving the existing copies** (the design tokens, the top bar, the add
  tab, the controls, the server shell): each moves into `rx-ui` or a
  shared crate only when it next changes in both apps. The list is the `RX-UI:`
  comments (`just shared` in `~/coding/scanrx`).

## Crossed off

- **A Host check for a server started without a token** (DNS rebinding).
  Phil, 2026-11-30: not needed; he always uses a token, and the desktop
  app makes one.
- **App icon.** Phil likes it (2026-11-23). Revisit only when he wants to
  play with it again.

## Reference

The longer write-ups behind items above.

### Phil's notes 2026-11-28

What is left of them: the top bar's tab, saving under the same name and
smush are built, and the name tab's menu is in 0.14.0.

- Performance: perhaps a "rendering zone" for the effect jams with an
  adjustment area on top (curves, levels, hsl), if that is a gain.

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

### Desktop keyboard shortcuts

Phil, 2026-11-24: define a sensible set once he has time at a desktop.
No action until then. Today there are undo and redo (Ctrl or Cmd with Z,
Y), `\` held for the original, `Z` to zoom, Esc to leave full view, and
the mask shortcuts (B, E, `[` and `]`, Enter, Esc, Delete).

### More Audacity effects

Phil wants to try nearly all of these (2026-11-25): build them, let him
use them, then decide together which to keep and which to sunset. Listed
by priority; what is built is in `docs/effects.md`.

Rules for all of them: the raster's length never changes, and the result
is deterministic (D-25: basic f64 operations, our own sine and FFT, seeded
ChaCha8). Effects that change length in Audacity (Change Tempo,
Paulstretch, Sliding Stretch) work inside their window, as `speed` does.
Several need an FFT: ours, shared (0.5.0).

The high and second priorities are all built.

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

**Sunsetting.** An effect taken out must still render in old recipes and
projects, byte for byte. So "sunset" means hidden from the palette (and
`--list`, perhaps behind a flag), not removed from the engine. Decide the
details before the first one goes.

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
