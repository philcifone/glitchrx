# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-22.

## Released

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
- **Your desktop (prod) has 0.11.1 installed** (`glitchrx` and
  `glitchrx-desktop`, pacman from `~/aur/glitchrx`).
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

Tick a box when it is done; the next session clears it.

- [ ] **Merge `small-fixes` and `ci-speed`** (0.12.0, the end of part 1),
  then push once. That push is the first real run of the new CI: check
  that `check` and `package` pass. The next docs-only push should start
  nothing.
- [ ] **Give photoRx its prompt,** once that is pushed: everything under
  "For photoRx to copy" below.
- [ ] **Say whether the smush line is fixed.** The one way found to get it
  onto the first jam card was a right click on its handle, which left it
  loose. If you saw it some other way, say what you were doing.
- [ ] **On the phone, from the home-screen app:** the crop screen reaches
  the foot of the screen, with the frame's top handles clear of the status
  bar and Crop clear of the home bar.
- [ ] **Install 0.11.2 on the desktop** (it has 0.11.1): `just aur
  0.11.2`, then `makepkg -si` in `~/aur/glitchrx`, and commit the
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
- [ ] Sanity: crop and work size locked while smushed; a new photo puts the kept jams back; before/after shows the photo.

## In progress

- **0.12.0, part 1: engineering** (plan: `docs/roadmap.md`): finished. The
  small fixes are on `small-fixes`, gated; the rest is on `main`.
- **Next, in this order:**
  1. photoRx takes the list below (a photoRx session).
  2. Part 2, masks, shared with photoRx: a brief and an options round
     first, for Phil to choose from, then the build.
  3. Part 3: photoRx's geometry tools, drag to group, quicker previews.
  4. Release 0.12.0 when Phil says.
- After it: 0.13.0 (several pictures, and new looks), and 1.0.0 (the three
  apps' file formats made official).

## For photoRx to copy

From `main` (the last four from `small-fixes` and `ci-speed` until they
are merged). Delete
this list when a photoRx session has taken it.

- **Logs:** `crates/glitchrx-serve/src/logs.rs` and `tests/logs.rs` (the
  test that no secret is ever logged); in `src/api.rs` the order of the
  layers in `router`, `Why`, `BadToken` and `panicked`; in `src/lib.rs` the
  connect-info service and `started`; `logs::init` in
  `crates/glitchrx-cli/src/serve_cmd.rs` (stderr) and
  `crates/glitchrx-desktop/src/main.rs` (a file too). photoRx's
  `/api/downloads/{id}` links need the same masking (`SafePath`).
- **The release check:** `scripts/package-check.sh`, `package-check` in the
  `justfile`, the `package` job in `.github/workflows/check.yml`.
- **Fuzzing:** `fuzz/fuzz_targets/{decode,peek,project,setlist}.rs`,
  `fuzz/seeds/`, and `seed` in `scripts/fuzz.sh`. For `peek`, the `_from`
  readers over any `Read + Seek` in `crates/glitchrx-serve/src/peek.rs`,
  with `sampled_tiff_from`'s new check that a row fits in the file.
- **An idea:** `instance_name` in `crates/glitchrx-desktop/src/main.rs`, so
  a development copy of the desktop app runs beside the installed one.
- **Small fixes its copies need too:** in `SmushLine.svelte`, `grab`'s
  button check and `move`'s lost release; `ratioSize` in
  `web/src/lib/canvas.ts` (photoRx's fit can lose a pixel on Original, and
  a corner's drag is not on whole pixels).
- **The crop:** the phone's crop screen to the foot of the screen
  (`.app.cropping` in `web/src/App.svelte`, `.room` and the bar's padding
  in `CropTool.svelte`); and Crop as a hardware key, its icon under an LED
  (`.part.hk` in `SourceCard.svelte`), if Phil wants it there too.
- **CI:** `.github/workflows/check.yml`: no run for docs alone, caches
  that stay under GitHub's 10 GB, `package` beside `check`.
- **The Secure cookie:** `over_https` and `SECURE_PREFIX` in
  `crates/glitchrx-serve/src/api.rs`, with their test.

## Loose ends

- photoRx's fuzzing found that `rawler` can ask for gigabytes on a damaged
  raw. glitchRx reads raws through the same code (`rx-raw`), so it needs
  the fix too, by moving its `rx-raw` pin once photoRx has it.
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

Before tagging: `just package-check` on the release commit builds and tests
the package from a clean copy.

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
