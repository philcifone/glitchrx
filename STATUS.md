# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-13.

## Released

- **0.10.0** (2026-12-12), tagged and pushed; the GitHub Release is up. Compressor and Limiter, the vocoder with pictures and sounds,
  pixel layout and BMP, groups of jams, smush, and large TIFFs (see
  `CHANGELOG.md`).
- **Your desktop (prod) has 0.10.0 installed**, with pacman from
  `~/aur/glitchrx` (`glitchrx` and `glitchrx-desktop`, 2026-12-12); Keep
  running serves it.
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

- **With the installed desktop app:** Save As a project with Keep
  the smushed jams on and off, and open each again (the desktop's own
  save path is not tested). A problem means a 0.10.1.
- **photoRx 0.15.3**, alongside: the pin moved to `v0.10.0`, the export
  dialog's X, and `.glrx` originals up to 1 GB. Brief in photoRx's
  `docs/briefs/glitchrx-0.10.0-pin.md`, for a photoRx session.

### 0.10.0, still to watch in real use

- [ ] Reopening, in the GUI: a project saved with Keep off reads "one-way", with no Unsmush; smush more on top of it, and the save dialog's switch is gone. (That such a project opens and renders the same is tested.)
- [ ] Server restart while smushed: the app should rebuild the picture by itself. The server's half is tested; the rebuild itself has not been watched.
- [ ] A raw: smush runs after the develop, as for any 16-bit photo.
- [ ] Group masks by hand: painting one on the phone, with a crop on, undo and Ungroup while painting.
- [ ] Sanity: crop and work size locked while smushed; a new photo puts the kept jams back; before/after shows the photo.

## In progress

- **0.10.1 on branch `0.10.1`** (plan: `docs/roadmap.md`), both items
  built, gate green, on the LAN dev server:
  - The Source card (option D, mock-up on the design canvas).
  - Open's thumbnails fast in large folders. Measured on 60 RAFs, files
    already in the OS cache: 1.56 s on 0.10.0, 0.43 s new, 0.03 s
    shown again from the disk cache; 8x fewer bytes read.
  - The same for DNGs, projects and uncompressed TIFFs: a 429 MB scan's
    thumbnail in about 90 ms instead of 1.8 s.
  - Next: Phil tries both (a big raw folder in Open; the card on the
    phone with the add tab in and out), then the release branch.

## Next up (no order)

- See `docs/roadmap.md`. From photoRx: several photos in one window
  (with a single-instance plugin) for both apps.
- The Mac check from Linux (`cargo check --target aarch64-apple-darwin
  -p glitchrx-desktop`) fails in turbojpeg-sys and libwebp-sys: the
  desktop crate links glitchrx-core in-process, and those C libraries
  need a macOS SDK (photoRx's desktop runs its server as a separate
  binary, so its check passes). Decide: osxcross SDK, or check on the Mac only.
- `/home` was full (16K free) on 2026-12-09: 139G of `target/debug` build
  cache was cleared (now 86% used). Worth watching; old build caches in
  other projects may be the same.
- exiftool's `-validate` gives located TIFF exports one warning (no
  GPSProcessingMethod tag); photoRx's are the same.
- The version in `systemctl --user status glitchrx`, from the next release
  on (no branch yet; photoRx's STATUS has the same item). Way: the
  server sends systemd a status line, `STATUS=glitchRx 0.9.2, serving`
  (sd_notify, `Type=notify` in the unit), which shows as a `Status:`
  line and is the running process's own version. Not the unit's
  Description: that is the installed package, wrong when the server
  was not restarted after an upgrade. Until then, by hand:
  `glitchrx --version`, and `ls -l /proc/<pid>/exe` showing `(deleted)`
  means the running server predates the upgrade.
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
