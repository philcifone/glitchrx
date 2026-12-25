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

- [ ] **On the phone,** port 7885 (`main`): the mask tools (paint, pinch, the
  parts' strip, a hold on a part to select several), and the name tab's menu
  with Open and Setlists. Tested in Chromium only.
- [ ] **Push** `main` and the tag `core-v0.12.0-alpha.2`, for photoRx (not a
  release).
- [ ] **On the phone:** a deleted jam sliding away (merged with
  `small-fixes`, tested in Chromium only).
- [ ] **Try and merge `crop-warp`:** the photo is no longer stretched after
  a crop, a turn or an undo while its new render is on its way. Not cured
  by it: a small photo (one shown whole at full size) turned in the crop
  screen, then Crop with the frame untouched, stays the old way up until the
  next change. The crop screen's own request makes the server drop the
  turn's render, and nothing asks again. Larger photos recover by
  themselves.
- [ ] **Try and merge the opened bottom bar** (SPEC 9.12 on the branch).
  Three branches, each on top of the last, so merging one brings those
  before it: `bar-opens` (each jam's time, full height), `bar-half` (half
  height, the jams usable above it; Phil likes it), `bar-signal` (the bytes
  as sound, memory and the log, dragging the bar taller or shorter, and the
  add tab staying put as the bar slides over it). On the phone too: tested
  in Chromium only.
- [ ] **Try and merge `add-tab-room`:** the cards above the jams keep their
  width while the add tab is out; only the jams make room.
- [ ] **Try and merge `step-key`:** a jam's on/off switch as a hardware key.
  A group's switch is still the old one: it is in `rx-ui`'s `GroupPanel`
  (Loose ends).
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
- **0.12.0, part 3: closer to photoRx,** on the branch `parity`: Lighting,
  the histogram and `.snrx` are done; drag to group and the straightening
  and perspective tools are next (`docs/roadmap.md`).
- **For the CHANGELOG,** under "For code using glitchrx-core": new public
  fields on `Step` (`pieces`, `order`), `Recipe` (`masks`, `pieces`),
  `Stroke`, `MaskOp`, `Span` and some `Shape`s. A copy of photoRx needed them
  set empty in four places, and its edit tests then passed.
- **The bottom bar and its neighbors: paused 2026-12-24** for the work
  photoRx needed. Nothing is half done: all of it is committed, and the gate passed on
  `bar-signal`. To pick up again:
  - The unmerged branches are the ones to try under "Waiting on Phil".
    `bar-signal` merges cleanly with each of `add-tab-room`, `crop-warp` and
    `step-key`, tried one at a time, not all together.
  - Two open questions on the bottom bar: should it open shorter on a phone
    the first time, so the add tab's plus shows (recommended); and does the
    signal go above the jam times, or stay below them.
  - Builds to try, while they run: port 7883 `bar-signal`, 7882 `bar-half`,
    7881 `bar-opens`, 7880 `add-tab-room`, each with the dev server's token
    (`~/.local/share/glitchrx-dev/lan.token`); 5181 is the bottom bar's
    options page. The binaries are beside the token. The dev server on 7878
    runs `main`; 7884 is `small-fixes`, merged, and can be
    stopped. Stop the five once the branches are merged.
- **0.12.0, part 1: engineering** (plan: `docs/roadmap.md`): finished and
  merged.
- **Next, in this order:**
  1. The other mask parts' controls, when `rx-ui` has them.
  2. Release 0.12.0 together with photoRx 0.18.0, when Phil says. No release
     of any kind before that.
- After it: 0.13.0 (photoRx's tools, several pictures, and new looks), and 1.0.0 (the three
  apps' file formats made official).

## Loose ends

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
