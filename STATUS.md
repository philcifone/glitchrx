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
- **0.10.1** (2026-12-13), tagged and pushed; the GitHub Release is up.
- **Your desktop (prod) has 0.10.1 installed** (`glitchrx` and
  `glitchrx-desktop`, pacman from `~/aur/glitchrx`), built with
  `--nocheck`: the DNG preview test needed a raw fixture the source
  tarball lacks. Fixed on `main` (it skips without one), so the next
  release builds with `makepkg -si` as usual.
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

- **Merge `rx-ui-0.2.3` and `engineering`** (0.12.0, part 1), both gated
  and finished. They touch different code.
- **A first fuzzing run,** once photoRx is not fuzzing: `just fuzz decode`,
  then `peek`, `project` and `setlist`, 15 minutes each on one core.
- **To check on the iPhone:** the jam panel's grabber, now `rx-ui`'s (tap,
  drag, short swipe). Tested in Chromium only.
- **To check with the installed app, after the release:** with glitchRx
  open, double-click a `.glrx`: it opens in the window you have. Tested on
  a virtual screen only.
- **Install 0.11.2 on the desktop** (it still has 0.10.1): `just aur
  0.11.2`, then `makepkg -si` in `~/aur/glitchrx`, and commit the
  PKGBUILD (the runbook below).
- **To check on the phone, zoomed in at 100%:** after the screen
  sharpens, pan: the neighbors should already be sharp, with only the
  far edge filling in. The first zoom should feel as quick as before.
- **To check on the phone:** the color dots and "mixed" in Hue and
  saturation, the Curves ghosts, Turn left and right in the crop frame
  (with a mask on), the add tab on the desktop by hover.

- **photoRx's vault sync:** its `STATUS.md` changed on both sides
  (since 2026-12-12) and is not syncing; a prompt for a photoRx session
  merges it. The sync no longer lets one project block another
  (`docs/vault-sync.md`).
- **With the installed desktop app:** Save As a project with Keep the
  smushed jams on and off, and open each again (the desktop's own save
  path is not tested). A problem means a point release.

### 0.10.0, still to watch in real use

- [ ] Reopening, in the GUI: a project saved with Keep off reads "one-way", with no Unsmush; smush more on top of it, and the save dialog's switch is gone. (That such a project opens and renders the same is tested.)
- [ ] Server restart while smushed: the app should rebuild the picture by itself. The server's half is tested; the rebuild itself has not been watched.
- [ ] A raw: smush runs after the develop, as for any 16-bit photo.
- [ ] Group masks by hand: painting one on the phone, with a crop on, undo and Ungroup while painting.
- [ ] Sanity: crop and work size locked while smushed; a new photo puts the kept jams back; before/after shows the photo.

## In progress

- **0.12.0, part 1: engineering** (plan: `docs/roadmap.md`): built, on the
  two branches above. Left in it: the first fuzzing run, and the small
  fixes (the smush line, the crop's whole pixels and its phone screen, the
  Secure cookie flag).
- Then its parts 2 (masks, with photoRx) and 3 (editing, and photoRx's
  tools), 0.13.0 (several pictures, and new looks) and 1.0.0 (the three
  apps' file formats made official).

## For photoRx to copy

From the branch `engineering` until it is merged, then `main`. Delete this
list when a photoRx session has taken it.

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
