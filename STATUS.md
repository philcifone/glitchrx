# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-19.

## Released

- **0.11.0** (2026-12-19) is prepared on `release-0.11.0`, stacked on
  the topic branches; not yet merged, tagged or pushed. photoRx 0.17.0's
  "To bring to glitchRx" list: tabs that keep their own settings (built
  here first, for photoRx to pin), the Toolbox heading, the fixed top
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

- **Release 0.11.0:** merge the branches in order, tag `v0.11.0`, push,
  then `just aur 0.11.0` and `makepkg -si` (the runbook below). photoRx then pins `v0.11.0` for the
  tabs.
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

- **Next: 0.11.1, surviving bad files, logs, a release check and
  fuzzing** (plan: `docs/roadmap.md`), not started; the nightly
  compiler and `cargo-fuzz` are approved, fuzzing on one core at nice
  19, 15 minutes a target. photoRx copies it after. Then the smush-line
  issue above.

## Next up (no order)

- From photoRx: several photos in one window (with a single-instance
  plugin) for both apps.
- The Mac check from Linux (`cargo check --target aarch64-apple-darwin
  -p glitchrx-desktop`) fails in turbojpeg-sys and libwebp-sys: the
  desktop crate links glitchrx-core in-process, and those C libraries
  need a macOS SDK (photoRx's desktop runs its server as a separate
  binary, so its check passes). Decide: osxcross SDK, or check on the Mac only.
- The zoom prefetch from `rx-ui`, once photoRx tags it
  (`docs/roadmap.md`, "Alongside photoRx").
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
