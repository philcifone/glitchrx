# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-15.

## Released

- **0.10.1** (2026-12-13), tagged and pushed; the GitHub Release is up.
  The Source card and a faster Open (see `CHANGELOG.md`).
- **Your desktop (prod) has 0.10.1 installed** (`glitchrx` and
  `glitchrx-desktop`, pacman from `~/aur/glitchrx`), built with
  `--nocheck`: the DNG preview test needed a raw fixture the source
  tarball lacks. Fixed on `main` (it skips without one), so the next
  release builds with `makepkg -si` as usual.
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

- **The vault sync is stuck** (since 2026-12-12 23:56): photoRx's
  `STATUS.md` changed on both sides, Unison will not pick one, and
  `docs-sync.service` stops at that first profile, so glitchRx's never
  runs either. glitchRx's was synced by hand on 2026-12-15. Fix photoRx's
  (merge the two copies, or let a photoRx session do it), then
  `systemctl --user start docs-sync.service`.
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
- **Desktop: the add area redone to match the phone's add tab.** A design
  change: an options round first.

## In progress

- Nothing on a branch. Candidates, when Phil picks: the two usability
  issues above; from `docs/roadmap.md` "Later", drag to group in Edit
  mode and full size with the work size's look (both point releases);
  0.11.0, the .glrx format made official.

## Next up (no order)

- From photoRx: several photos in one window (with a single-instance
  plugin) for both apps.
- The Mac check from Linux (`cargo check --target aarch64-apple-darwin
  -p glitchrx-desktop`) fails in turbojpeg-sys and libwebp-sys: the
  desktop crate links glitchrx-core in-process, and those C libraries
  need a macOS SDK (photoRx's desktop runs its server as a separate
  binary, so its check passes). Decide: osxcross SDK, or check on the Mac only.
- The version in `systemctl --user status glitchrx`: the server sends
  systemd `STATUS=glitchRx X.Y.Z, serving` (sd_notify, `Type=notify`),
  the running process's own version (photoRx's STATUS has the same
  item). Until then: `glitchrx --version`, and `ls -l /proc/<pid>/exe`
  showing `(deleted)` means the server predates the upgrade.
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
