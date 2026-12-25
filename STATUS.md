# glitchRx status

Where things stand, kept current by the agent at the end of every block of
work. Newest first. Synced two-way with the Obsidian vault
(`tech-docs/projects/glitcharaxia/claude-docs/`): edit it there or here.

Updated 2026-12-24.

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

- [ ] **On the phone:** a deleted jam sliding away (merged with
  `small-fixes`, tested in Chromium only).
- [ ] **On the phone, port 7886 (`main`):** the mask tools and Collage, the
  histogram, Lighting, a real `.snrx`, the opened bottom bar with its wave,
  the jams' on/off keys, and a crop, which no longer stretches the photo.
  Tested in Chromium only.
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

- **0.12.0, part 2: Collage, Refine and the channel lights are merged**
  (`rx-ui` 0.5.0). Tested in Chromium only; to try on the phone: port 7886.
  Left in this part: the ellipse, color, named mask and piece parts'
  controls, which `rx-ui` needs first.
- **0.12.0, part 3: closer to photoRx:** Lighting, the histogram, `.snrx`
  and the opened bottom bar are merged; drag to group and the straightening
  and perspective tools are next (`docs/roadmap.md`).
- **The rest of the mask tools and one-line sliders** (`rx-ui` 0.6.0), on the
  branch `rx-ui-0.6`, port 7885: finished, to be tried by Phil and merged
  when he says. Then: which settings lose their (i) line, for him to pick.
- **When `rx-ui` 0.6.1 is tagged** (photoRx's session says so): pass each
  `SliderRow` its `chars` (`valueChars`, from `rx-ui/rowfit`), then delete
  `lib/rowfit.ts`, `fitNames` and the `.slider-row` rules in `app.css`, and
  check that the longest names (Sensitivity) still fit. `ListBar.svelte` takes
  the place of `.bar-card` and `SmushedCard.svelte`: what is smushed goes
  inside the Jams card, as a line under the name. `SmushLine.svelte` then
  looks for `.list-bar` in its parent.
- **For the CHANGELOG,** under "For code using glitchrx-core": new public
  fields on `Step` (`pieces`, `order`), `Recipe` (`masks`, `pieces`),
  `Stroke`, `MaskOp`, `Span` and some `Shape`s. A copy of photoRx needed them
  set empty in four places, and its edit tests then passed.
- **Two open questions on the bottom bar:** should it open shorter on a phone
  the first time, so the add tab's plus shows (recommended); and does the
  signal go above the jam times, or stay below them.
- **0.12.0, part 1: engineering** (plan: `docs/roadmap.md`): finished and
  merged.
- **Next, in this order:**
  1. `rx-ui-0.6`, then drag to group, then straighten and perspective.
  2. Release 0.12.0 together with photoRx 0.18.0, when Phil says. No release
     of any kind before that.
- After it: 0.13.0 (photoRx's tools, several pictures, and new looks), and 1.0.0 (the three
  apps' file formats made official).

## Loose ends

- **A small photo turned on the crop screen** (one shown whole at full size),
  then Crop with the frame untouched, stays the old way up until the next
  change: the crop screen's own request makes the server drop the turn's
  render, and nothing asks again. Larger photos recover by themselves.
- **Mask parts `rx-ui` does not draw yet** (ellipse, color, named mask,
  piece) are listed but missing from the mask on screen, though they render,
  until their controls are made.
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
