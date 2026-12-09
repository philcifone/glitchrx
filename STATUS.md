# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-09.

## Released

- **0.9.1** (2026-12-09), merged on `main`, **not tagged or pushed**:
  camera info in exports and the **Include location** switch (D-109), as
  photoRx 0.15.2. A patch number although it adds a feature: 0.10.0 is
  already the roadmap's groups-and-freezing release, and photoRx shipped
  the same as 0.15.2.
- **0.9.0** (2026-12-09), tagged and pushed: photoRx 0.15.0 taken up,
  the first Mac app, the peek at a default (D-108).

## Waiting on Phil

- **Push `main` and tag 0.9.1:** `git push`, then
  `git tag -a v0.9.1 -m "glitchRx 0.9.1"` on the merge commit and
  `git push origin v0.9.1`. The release workflow publishes it.
- **Local package build (desktop prod)**, once the 0.9.1 release is up:
  `git clone https://aur.archlinux.org/glitchrx.git ~/aur/glitchrx` (once;
  the folder does not exist yet), `just aur 0.9.1`, `just
  uninstall-desktop`, then `cd ~/aur/glitchrx && makepkg -si`. Nothing
  goes to the AUR.
- **Branch `aur-local-build`:** `aur.sh` and CLAUDE.md no longer talk of
  pushing to the AUR (as photoRx's already say). Safe to merge.

## In progress

- Nothing.

## Next up

- See `docs/roadmap.md`: 0.10.0, groups of jams and freezing. From
  photoRx: several photos in one window (with a single-instance plugin)
  for both apps.
- photoRx could use `glitchrx_core::exif` in place of its own
  `exif_out.rs` at its next glitchrx-core bump (a photoRx session's call).
