# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-28.

## Released

- **0.13.0** (2026-12-28), tagged `v0.13.0` and pushed, on `rx-ui` 0.13.0. The site is
  deployed with it. This and every earlier release: `CHANGELOG.md`.
- **Your desktop (prod) has 0.13.0 installed** (`glitchrx` and
  `glitchrx-desktop`, pacman from `~/aur/glitchrx`).
- The old Arch LXC runs an older version and is retiring.

## Waiting on Phil

Tick a box when it is done; the next session clears it.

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

- **For the next release, on `main`:** `rx-raw` and `rx-develop` pinned to photoRx
  `v0.19.0`, from its alpha; the output is the same.
- **On the phone:** Open with unsaved jams asks to save
  first, and Save there goes on to the Export window.
- **On the phone:** a Collage by hand (`rx-ui` 0.8.4). Pan and
  pinch over a cut by color; a tap near the top of a short last card lands on
  its key.
- **Open question on the bottom bar:** does the signal go above the jam times,
  or stay below them.
- After it: 0.14.0 (photoRx's tools, several pictures, and new looks), and 1.0.0 (the three
  apps' file formats made official).

## Loose ends

- **RUSTSEC-2026-0724** (`zbus` 5, in the Linux desktop app): let through in
  `.cargo/audit.toml`, as in photoRx. At each release, look for a stable
  `tauri-plugin-single-instance` that takes `zbus` 6.9 or later; then update,
  and take out the exception and the CHANGELOG's known issue.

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
