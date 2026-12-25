# Roadmap

Where glitcharaxia is going, release by release. Each coming version has a
section saying what goes in it, and that section is the plan it is built
from; every idea has a release, or is on hold. Once a version ships it leaves this file: what changed is in
`CHANGELOG.md`, and `SPEC.md` is updated to match. The longer write-ups behind several
items are under [Reference](#reference). Updated 2026-12-22.

## Where it stands

Released: 0.1.0 to 0.11.2. 0.5.0 (2026-12-04): glitchRx's own FFT, six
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
exports and the Include location switch, as photoRx 0.15.2 (D-109). 0.10.0
(2026-12-12): Compressor and Limiter, the vocoder with pictures and
sounds, pixel layout and BMP, groups of jams, smush, and large TIFFs. 0.10.1 (2026-12-13): the Source card and a
faster Open. 0.11.0 (2026-12-19): photoRx 0.17.0 taken up (tabs that
keep their own settings, built here first; quarter turns; the add tab on
the desktop; the fixed top bar; the systemd Status line). 0.11.1
(2026-12-19): photoRx 0.17.0's zoom prefetch, on `rx-ui`'s tiles, and
its fix for jams kept in the browser from before the tabs. 0.11.2
(2026-12-22): the family's depth, and Edit mode and the Toolbox on
`rx-ui`'s components, with photoRx 0.17.1. The speed work of 0.4.2 is written up in
`docs/speed/report.md`. Phases 1 to 8 of the spec are built. Prod is
Phil's desktop, the pacman package (the Arch LXC is retiring). Since
2026-11-29 the repository is public on GitHub, the site is live at
https://glitchrx.app, and the README and the site ask for beta testers at
beta@glitchrx.app.

## 0.12.0: solid ground, and masks

Fewer, bigger releases (Phil, 2026-12-22): several finished pieces of
work, each its own branch, merged when it is done; the version goes out
when Phil says. A bug that bites in the meantime can still get a small fix
release of its own. Two parts, in this order:

1. [Engineering](#part-1-engineering)
2. [Masks](#part-2-masks)

### Part 1: engineering

Engineering, and a few small fixes: but for those, nothing in the app
looks or works differently, and every render stays byte for byte the same (the
golden hashes do not move). From the senior-engineer review (Phil, 2026-12-15). Built here
alongside photoRx's half (its 0.18.0, part 1): glitchRx builds Logs, the
release check and the fuzzing setup with its `decode`, `peek`, `project`
and `setlist` targets, and photoRx copies them; photoRx builds Surviving a
panic and the `raw` target, and glitchRx copies those. One app fuzzes at a
time. Then the small fixes ([below](#-small-fixes)).

- **Problem.** When something goes wrong in the running server (Keep
  running, or the desktop app), nothing records what happened: the server
  prints a startup banner and a couple of dozen loose `eprintln!` lines,
  with no request, timing or error record. 0.10.1's package failed to
  build from its source tarball, in a test CI never runs that way. And
  every photo, raw and project glitchRx opens is a file from anywhere,
  read by parsers (some hand-written, like `peek.rs`) that only ever see
  well-formed test files.
- **Done looks like.** `journalctl --user -u glitchrx` (or the desktop
  app's log file) says what the server did, how long it took and why
  anything failed. A release cannot be tagged whose package will not
  build. Each file reader has spent hours being fed mangled files without
  crashing, hanging or running out of memory.
- **Must keep.** No network calls; logs stay on the machine. The token
  never appears in a log. The CLI's own messages (not `serve`) stay as
  they are: they are its output, not logs.
- **Out of scope.** Browser tests of the UI; crash reports sent anywhere.

#### ✓ Two windows on one server (a bug, found in ScanRx)

○ **Problem.** Started a second time (a double-clicked `.glrx` while the
app is open, or the launcher), `glitchrx-desktop` opens a second window,
which joins the server running inside the first app (it joins any
server on 2323 that answers to its secrets). Close the first window and
the server goes with it, under the second window, which then fails
every request ("Load failed"), with nothing said; an export running on
it is cut short. Keep running turned off in one window does the same in
the other direction. Found in ScanRx's copy of photoRx's desktop app
(its slice 14), where a preview was cut short.

○ **Fix, as ScanRx did** (ScanRx's `crates/scanrx-desktop/src/main.rs`,
`second_start`; read it first): one app at a time with
`tauri-plugin-single-instance` (2.4), registered first. A second start
hands the running app its file (the `launch_file` path, then the page's
launch event, as macOS's open event already does) and brings the window
forward; the new copy quits. A relative file argument is taken from the
second start's own folder.

#### ✓ Surviving a panic

- **Requests.** A panic in a handler answers 500 instead of dropping the
  connection (tower-http's `CatchPanic`); work in `spawn_blocking`
  already answers 500.
- **Locks.** The server's mutexes (the open photos, the render caches,
  the thumbnail cache) recover from poisoning (`PoisonError::into_inner`)
  where a panic can reach them, through one helper, so one bad file does
  not leave every later request failing.
- **Background work.** The thumbnail and folder-listing threads clear
  their "busy" state in a guard dropped on the way out, panic or not, and
  read each file inside `catch_unwind`: a file that panics is logged and
  skipped.
- A test per case: a reader that panics on one file, the rest still
  listed; a poisoned lock, the next request answered.

#### ✓ Logs

- **`tracing`** (the Rust ecosystem's standard: `tracing` and
  `tracing-subscriber` with `env-filter`), replacing the server's
  `eprintln!`s. Each event has a level (error, warn, info, debug) and
  fields, so a line reads as text and greps by field.
- **What is logged, at info:** the start (version, address, library and
  cache folders, whether a token is set), every request (method, path
  without its query, status, milliseconds), each render and export (the
  photo's size, the jams, the time), files refused and why (over the
  pixel cap, a damaged project, a picture that is not what its name
  says), settings that could not be read, the server stopping. At debug:
  cache hits and misses, thumbnails made or kept, the paths opened.
- **Never logged:** the token, the cookie, a URL's query string (the
  token can ride in it), a photo's contents. A test makes sure the token
  never reaches a log line.
- **Where it goes** (local only, no telemetry, no sudo needed; the paths
  are documented in `docs/hosting.md` and the site's guide). `glitchrx serve` writes to stderr, which systemd
  keeps in the journal under Keep running (`journalctl --user -u
  glitchrx`) and a terminal shows. The desktop app has no terminal, so
  it also writes a file: `~/.local/state/glitchrx/glitchrx.DATE.log`
  (`$XDG_STATE_HOME`), a new one each day and the last 7 kept (macOS:
  `~/Library/Logs/glitchRx/`).
- **How much:** info by default; `GLITCHRX_LOG=debug` (the usual
  `RUST_LOG` syntax, so `GLITCHRX_LOG=glitchrx_serve::thumbs=debug`
  narrows it) for more.
- **Panics are logged** with where they happened, and a panic inside a
  request answers 500 instead of dropping the connection (tower-http's
  `CatchPanic`), so one bad file cannot take the page down silently.
- The startup banner people read in a terminal (the LAN addresses, the
  token's note) stays as plain text.

#### ✓ The release check

- **`just package-check`:** builds and tests the way the package does,
  from a clean `git archive` of `HEAD` with no raw fixtures and the
  PKGBUILD's own test command (`cargo test --frozen --release -p
  glitchrx-core -p glitchrx-serve -p glitchrx-cli`). It catches what
  0.10.1 hit (a test needing a file that is not in git) and a
  `Cargo.lock` that does not match (`--frozen`).
- Run in CI on every push to `main` (a job of its own, after the gate),
  and as a step in the release runbook before tagging.

#### ✓ Fuzzing

- **`cargo-fuzz`** (libFuzzer) targets in `fuzz/`, outside the workspace
  and the gate (it needs the nightly compiler, installed for fuzzing
  only):
  - `decode`: `codec::decode` on any bytes (JPEG, PNG, TIFF and BMP, as
    sniffed). Raws are photoRx's `raw` target's.
  - `project`: `Project::from_bytes` and `project::preview_of`.
  - `peek`: the RAF, CR2, DNG and TIFF readers, on bytes in memory.
  - `setlist`: `Recipe::from_toml` on any text (setlists are shared
    files too).
- Each starts from the test fixtures, runs with a time limit per input
  (catches hangs) and a memory limit (catches a header that talks the
  reader into a huge allocation). `just fuzz TARGET [MINUTES]`.
- **What it finds gets fixed,** and the input that found it becomes a
  regression test in the normal suite, so the gate keeps it fixed
  without any fuzzing.
- **How it runs** (Phil, 2026-12-19: not the machine at full tilt for
  hours): one core, at the lowest priority (`nice -n 19`), a set time per
  target. A first run: 15 minutes a target, about an hour in all. The
  nightly compiler and `cargo-fuzz` are approved to install.

#### ✓ Small fixes

- **The smush line on the desktop** sat on top of the first jam card: a
  right click on its handle left it loose.
- **The crop's ratio fit in whole pixels,** photoRx's, and for a corner's
  drag too.
- **The crop screen full-screen on the phone,** over the panel's place, as
  photoRx's.
- **`rx-ui` 0.2.3,** in place of the copies here.
- **The Secure cookie flag** when a request came in over HTTPS
  (`X-Forwarded-Proto`, behind the tunnel).

#### Also in this part

- The DNG preview test skips without its raw fixture (already on `main`).
- Public mode is no longer planned: taken out of the roadmap and
  `docs/hosting.md`.
- `docs/vault-sync.md`: how the docs sync with the vault, and adding a
  project.

### Part 2: masks

Shared with photoRx, which has the plan (its ROADMAP, "0.18.0", part 2) and
the brief (`docs/briefs/masks-and-pieces.md`).

- ✓ **The engine** (SPEC 8.7): color, ellipse, loop,
  grow, refine, flow and pen pressure, named masks, Collage, and a mask drawn
  for part of the canvas.
- ✓ **A tag for photoRx to pin:** `core-v0.12.0-alpha.2`. Tags named
  `core-v...` are for that alone; they make no release. If the engine
  changes before 0.12.0, the next is `alpha.3`; photoRx releases on `v0.12.0`,
  and the two apps go out together.
- ✓ **The screen** (SPEC 9.3): the mask tools on `rx-ui` 0.4.0, in place of
  the copies here.
- ✓ **Collage's and Refine's controls** (SPEC 8.7), and the color channels
  as lights, on `rx-ui` 0.5.0.
- ○ **The other new parts' controls** (ellipse, color, a named mask, a
  piece), once they are in `rx-ui`.

### Part 3: closer to photoRx

So the two apps match when they come out together.

- ✓ **The Lighting jam** (SPEC 6.6), on photoRx's own math.
- ✓ **The histogram** under the photo (SPEC 9.6), as photoRx's.
- ✓ **ScanRx's frames** (`.snrx`) open as their finished picture (SPEC 8.1.1).
- ✓ **The bottom bar opens** (SPEC 9.12): each jam's time, the signal, the
  memory and the log.
- ✓ **Drag to group** in Edit mode, and one card open at a time (SPEC 9.5).
- ○ **Straighten and perspective,** below: planned, not built.

#### Straighten and perspective

The crop screen gets photoRx's modes, **Crop | Straighten | Perspective**,
with its ruler dials and guided lines (`GeometryTool`, `Ruler`, and its
`CropTool`), moved to `rx-ui`. The warp is `rx-develop`'s, the same in the
tag pinned now (v0.14.0) and in photoRx's latest.

**They follow Photo | Result, as the crop does.**

- *Result:* the finished picture is tilted, then cropped, as in photoRx.
  Jams and masks never notice.
- *Photo:* the photo is tilted first, right after its quarter turns, and the
  crop, jams and masks work on the straightened photo.

**Masks already drawn, with Photo.** Proposed: they are moved as the tilt is
applied, as a quarter turn moves them now, so what is saved always lies on
the photo as it is shown. A straighten moves every shape exactly. Under
perspective, brush strokes, paths and gradients follow their points exactly;
a rectangle becomes a path with four corners, and an ellipse and a feather
keep the nearest size. The other way, tilting the finished mask in the
engine, is exact for all, but every mask tool would then have to draw on a
tilted photo.

**What is saved.** photoRx's `[frame]` as it is (`angle`, `vertical`,
`horizontal`), plus one new key, since a tilt can come without a crop:

```toml
[frame]
turns = 1
angle = 3.5            # degrees, clockwise
vertical = -20         # -100 to 100
horizontal = 0
on = "photo"           # left out: the result, as photoRx means it
```

A new setlist version, written only when a tilt is set. photoRx's tables
read correctly as they are.

**To solve on the way.** The warp takes its sine from the platform, whose last
digit can differ between machines, and glitchRx promises the same bytes
everywhere: `rx-develop` needs a sine of its own first (photoRx's change).
photoRx builds `glitchrx-core` without `rx-develop`, so there a tilt stays
refused. While smushed, a tilt of the photo is locked, as the crop is.

**In slices:** the setlist field, the engine and the CLI; the three pieces to
`rx-ui`; the crop screen; the masks that move.

## 0.13.0: photoRx's tools, several pictures, and new looks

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
  from a keyboard leaves focus on the + rather than in the groups; the
  rail's menu has no Home and End; group labels are about 11 px. And one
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

- **Taken in 0.11.1:** photoRx 0.17.0's "To bring to glitchRx" items
  for 0.11.1, the zoom prefetch (`rx-ui` v0.1.0's tiles, pinned as the
  tag's tarball) and the upgrade of jams kept in the browser.
- **Moving the existing copies** (the design tokens, the top bar, the add
  tab, the controls, the server shell): each moves into `rx-ui` or a
  shared crate only when it next changes in both apps; photoRx's roadmap
  keeps the list.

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
  section 8), published with `just site-deploy`. The README has badges
  and screenshots (`docs/images/`, shared with the site), and both call
  for beta testers at beta@glitchrx.app. **Still to come:** about,
  contributing and licensing pages (1.0.0).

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

1. **Vocoder, with a second picture.** (Built in 0.10.0.) One photo's texture carried by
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
- **The project preview's size:** in 0.13.0, above.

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
