# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-28.

## In progress

- **0.13.0, before photoRx 0.19.0.** On `main` and pushed: text and canvas (SPEC 8.8),
  `rx-ui` 0.12.0; engine tag `core-v0.13.0-alpha.1`. Still to build (Phil, 2026-12-28:
  everything possible before the next version); how each works is in photoRx's ROADMAP,
  "To bring to glitchRx", and SPEC:
  - ○ **The raw code:** `rx-raw` and `rx-develop` from photoRx's
    `raw-v0.19.0-alpha.1`, once pushed: the new raw look, color noise, the Channel mixer.
    Old projects must render to the same bytes (the five points there, with version
    4 for 3). `scripts/release-check.sh` takes only `v` tags from photoRx: let it
    take a pushed `raw-v` one too.
  - ○ **The save format as one setting,** blank until chosen (photoRx SPEC 15.6).
  - ○ **A group's header held for Edit mode** (`lift` on `GroupPanel`, `onstill`).
  - ○ **The lens on the photo,** by holding the zoom key (`Lens.svelte`, `lens.ts`).
  - ○ **The bigger Jams heading,** with the green line and a mark of its own. Mock-ups of
    the card first: Lucide's `square-activity`; `activity` (High-pass has it now); and a
    jar of jam, drawn, as Lucide has only a pill bottle. The idea with it: the mark beats
    like a heart while a render runs, beside the progress bar, which stays.
  - ○ **The rest of photoRx's list:** check which are still missing, and ask Phil which
    small ones go in. The big ones (speed, several pictures, new looks) are 0.14.0.

## Released

- **0.12.1** (2026-12-27): photoRx's one mask tool on `rx-ui` 0.10.0, the
  iPhone's keyboard, and setlist version 17 (named masks that read the picture
  at the jam). Checked in Chromium only.
- **0.12.0** (2026-12-26), merged, tagged `v0.12.0` and pushed: masks on a
  screen of their own, Collage, Lighting, straighten and perspective.
- **0.11.2** (2026-12-22), merged, tagged `v0.11.2` and pushed. The
  family's depth in the app and the site, and Edit mode, the Toolbox, the
  group panel and Shake on `rx-ui` 0.2.2, level with photoRx 0.17.1.
  Tested in Chromium only.
- **0.11.1** (2026-12-19), merged, tagged `v0.11.1` and pushed. Brings
  glitchRx level with photoRx 0.17.0: the zoom prefetch on `rx-ui`
  v0.1.0's tiles (pinned as the tag's tarball, allowed for npm 12 by
  `web/.npmrc`), and the upgrade of jams kept in the browser from before
  the tabs.
- **0.11.0** (2026-12-19), tagged and pushed. photoRx 0.17.0's "To
  bring to glitchRx" list: tabs that keep their own settings (built here
  first; photoRx pins `v0.11.0`), the Toolbox heading, the fixed top
  bar, the bottom bar, the add tab on the desktop, the systemd Status
  line and quarter turns.
- **Your desktop (prod) has 0.12.0 installed** (`glitchrx` and
  `glitchrx-desktop`, pacman from `~/aur/glitchrx`).
- The old Arch LXC runs an older version and is retiring.

## UI lock

**Once the add bar is picked and built, bugs only until 0.12.0 is out**, as in
photoRx until its 0.18.0. Phil's own boundary, and he asked to be held to it. A
new UI idea before then: say the lock is on, put it in `docs/roadmap.md` for
later, and go back to the release. Only Phil lifts it, by saying so outright.

## Waiting on Phil

Tick a box when it is done; the next session clears it.

- [ ] **Install 0.12.1 on the desktop**: `just aur
  0.12.1`, then `makepkg -si` in `~/aur/glitchrx`, and commit the
  PKGBUILD (the runbook below).
- [ ] **On the phone, zoomed in at 100%:** after the screen sharpens, pan:
  the neighbors should already be sharp, with only the far edge filling
  in. The first zoom should feel as quick as before.
- [ ] **On the phone:** the color dots and "mixed" in Hue and saturation,
  the Curves ghosts, Turn left and right in the crop frame (with a mask
  on).
- [ ] **On the desktop:** the add tab by hover.
- [ ] **With the installed desktop app:** Save As a project with Keep the
  smushed jams on and off, and open each again (the desktop's own save
  path is not tested). A problem means a point release.
- [ ] **With the installed app, after 0.12.0:** with glitchRx open,
  double-click a `.glrx`: it opens in the window you have. Tested on a
  virtual screen only.

### 0.10.0, still to watch in real use

- [ ] Reopening, in the GUI: a project saved with Keep off reads "one-way", with no Unsmush; smush more on top of it, and the save dialog's switch is gone. (That such a project opens and renders the same is tested.)
- [ ] Server restart while smushed: the app should rebuild the picture by itself. The server's half is tested; the rebuild itself has not been watched.
- [ ] A raw: smush runs after the develop, as for any 16-bit photo.
- [ ] Group masks by hand: painting one on the phone, with a crop on, undo and Ungroup while painting.
- [ ] Sanity: crop and work size locked while smushed; a new photo clears the jams, and undo brings the kept ones back; before/after shows the photo.

## In progress

- **On the phone:** Open with unsaved jams asks to save
  first, and Save there goes on to the Export window.
- **On the phone:** a Collage by hand (`rx-ui` 0.8.4). Pan and
  pinch over a cut by color; a tap near the top of a short last card lands on
  its key.
- **Open question on the bottom bar:** does the signal go above the jam times,
  or stay below them.
- After it: 0.13.0 (photoRx's tools, several pictures, and new looks), and 1.0.0 (the three
  apps' file formats made official).

## Loose ends

- **RUSTSEC-2026-0724** (`zbus` 5, in the Linux desktop app): let through in
  `.cargo/audit.toml`, as in photoRx. At each release, look for a stable
  `tauri-plugin-single-instance` that takes `zbus` 6.9 or later; then update,
  and take out the exception and the CHANGELOG's known issue.

- `rawler` can ask for gigabytes on a damaged raw (photoRx's fuzzing found
  it). glitchRx reads raws through the same code, `rx-raw`: move its pin to
  photoRx v0.18.0 once that is tagged.
- **A group's on/off switch as a key too,** for both apps: one small key
  component in `rx-ui` (photoRx's and glitchRx's step cards each hold a copy
  now), used by `GroupPanel`, in its next release; then move both pins and
  delete the copies.
- The Mac check from Linux (`cargo check --target aarch64-apple-darwin
  -p glitchrx-desktop`) fails in turbojpeg-sys and libwebp-sys: the
  desktop crate links glitchrx-core in-process, and those C libraries
  need a macOS SDK (photoRx's desktop runs its server as a separate
  binary, so its check passes). Decide: osxcross SDK, or check on the Mac only.
- exiftool's `-validate` gives located TIFF exports one warning (no
  GPSProcessingMethod tag); photoRx's are the same.
- photoRx could use `glitchrx_core::exif` in place of its own
  `exif_out.rs` at its next glitchrx-core bump (a photoRx session's call).

## Release runbook (desktop package)

Before tagging, so that a tag never has to move: `just package-check` on the
release commit builds and tests the package from a clean copy, and `just
release-check` checks the versions, CHANGELOG and pins. After the push of
`main`, start a trial build that publishes nothing (`gh workflow run
release.yml --ref main`), and run `just release-check` again once it and CI
have passed. Tag only when it says "Ready to tag".

After you push a tag and the GitHub Release is up. Nothing goes to the
AUR: new-account registration is closed, so `~/aur/glitchrx` is a local
package build folder that pacman installs from.

```bash
# Once, ever: if an old ~/.local install exists, remove it (its launcher
# hides the package's). Lists nothing = skip this.
ls ~/.local/bin/glitchrx-desktop
cd ~/coding/glitcharaxia
just uninstall-desktop

# Every release.
cd ~/coding/glitcharaxia

# Update the PKGBUILD and copy it to ~/aur/glitchrx.
just aur X.Y.Z

cd ~/aur/glitchrx

# Build and install with pacman.
makepkg -si

# Run the new server under Keep running, then quit and reopen the app.
systemctl --user restart glitchrx.service

cd ~/coding/glitcharaxia

# Commit the updated PKGBUILD.
git add packaging/aur/PKGBUILD
git commit -m "chore(aur): X.Y.Z"
```
