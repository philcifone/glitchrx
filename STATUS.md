# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-22.

## Released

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

- **Install 0.11.1 on the desktop** (it still has 0.10.1): `just aur
  0.11.1`, then `makepkg -si` in `~/aur/glitchrx`, and commit the
  PKGBUILD (the runbook below).
- **To check on the phone, zoomed in at 100%:** after the screen
  sharpens, pan: the neighbors should already be sharp, with only the
  far edge filling in. The first zoom should feel as quick as before.
- **Where the 0.11.3 features go:** the geometry modes (with the
  `[frame]` tilts), the Lighting step and opening projects from the
  library are feature-sized; by our SemVer they belong in a minor
  release, not 0.11.3 (`docs/roadmap.md`, "From photoRx, in 0.11.3").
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

## Usability issues found in regular use

- **Desktop: the smush line sits on top of the first jam card.** A fix
  to make, small.

## In progress

- **Branch `edit-mode`**, waiting for the word to merge: Edit mode, the
  Toolbox, the group panel and Shake uniform with photoRx, on `rx-ui`
  0.2.0's components. Tested in Chromium only.
- **For `rx-ui` 0.2.1:** on touch, EditBar overflows a phone (each app
  holds icon keys to 44 px): Remove ran 5 px off at 390 with Ungroup, up
  to 25 at 320. Fixed here in `StepEditList.svelte`; photoRx has the same
  44 px rule, so check it there. Once EditBar has the fix, drop ours.
- **0.11.2, depth** (the family's look): on main, the app and the site. The
  release waits for `edit-mode` and photoRx's branch. Tested here in Chromium only.
- **Then: 0.11.3, two windows on one server, surviving bad files, logs, a
  release check and fuzzing,** then photoRx's list for it (plan: `docs/roadmap.md`), not
  started; the nightly compiler and `cargo-fuzz` are approved, fuzzing
  on one core at nice 19, 15 minutes a target. photoRx copies it as its
  0.17.2. Then the smush-line issue above.

## Next up (no order)

- From photoRx: several photos in one window (with a single-instance
  plugin) for both apps.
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
