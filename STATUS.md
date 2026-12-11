# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-10.

## Released

- **0.9.1** (2026-12-09), tagged and pushed; the GitHub Release is up.
  Camera info in JPEG, PNG, TIFF and DNG exports, and one **Include
  location** switch for every kind of export, off by default (D-109), as
  photoRx 0.15.2.
- **Your desktop (prod) has 0.9.1 installed**, with pacman from
  `~/aur/glitchrx` on 2026-12-09 (`glitchrx` and `glitchrx-desktop`). The
  old `~/.local` copy is removed. The package's Keep running service
  (`glitchrx.service`) is installed but not turned on.
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

- **Turn on Keep running and Open to other devices**, if the desktop is
  to serve your phone: open glitchRx from the app menu, then Settings,
  Other devices. Or from a terminal:

  ```bash
  # Same as the Keep running switch: serves from login, window or not.
  systemctl --user enable --now glitchrx.service
  ```

## In progress

- **0.10.0** on branch `0.10.0` (scope in `docs/roadmap.md`).
  Built: Compressor and Limiter (with a lookahead); the vocoder and the
  Pictures card (SPEC 8.3); Sounds (SPEC 8.4): a Sounds card in the
  Canvas card, the vocoder's Picture | Sound switch, Reach and Start;
  pixel layout (SPEC 5.1: normal, BMP with 8-bit and padding, planar,
  setlist-wide with a per-jam override, as tabs in the Toolbox too);
  BMP files in and out; Shake beside a jam's More info; groups of jams
  (SPEC 8.5: Edit mode's Group, a panel with a name, switch and
  opacity) and Edit mode's count up top; smush (SPEC 8.6: Edit mode's
  Smush menu, the Keep the jams sheet, the smushed card, `smushed.png`
  in projects, and the smush line in the card view). Next: the
  group's mask (plan in
  `docs/roadmap.md`). Waiting on Phil: the group Toolbox's layout
  (options page `2026-12-11-group-toolbox.html` in photoRx's
  `docs/options`); whether to offer the unsorted 8-bit palette too
  (sheet sent); photoRx's word for smush.
  For the CHANGELOG's "For code using glitchrx-core": `Recipe` gained
  `pictures`, `loaded`, `sounds`, `loaded_sounds` and `layout`;
  `Project` gained `pictures`, `sounds`, `with_sounds` and
  `load_sounds`; `Effect` gained `picture()`, `run_with()` and
  `sound()`; `Prepared` gained `sounds` and `layout`; `Format` gained
  `Bmp`; `Kind::Picture`, `Value::Picture`, `Kind::Sound`,
  `Value::Sound` and the `sound`, `layout`, `bmp` and `group` modules
  are new; `Step` gained `group` and `Recipe` gained `groups`,
  `spans_for` and `upto`, with `recipe::run_all` (a jam made with
  struct syntax needs `group: None`); the `smush` module is new,
  `Recipe` gained `smush`, `start` and `unsmushed`, and `Project`
  gained `smushed` and `with_smushed` (a recipe made with struct syntax
  needs `smush: None`).

## Next up (no order)

- See `docs/roadmap.md`: 0.10.0, groups of jams and freezing. From
  photoRx: several photos in one window (with a single-instance plugin)
  for both apps.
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
