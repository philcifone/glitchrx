# Changelog

All notable changes to glitchRx. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/): before 1.0, a new feature raises
the middle number and a fix the last. Recipes and projects made by any
earlier version always open in a later one.

## [Unreleased]

## [0.13.0] - 2026-12-28

### Added

- **Canvas,** a new tab on the crop screen: a border round the photo, in any
  color, at a size in inches or centimeters. Pull the frame's sides, drag and
  pinch the photo on the paper, pick a ratio, or type the inches.
- **Print sizes.** The lock beside the dpi holds the inches, so a large photo is
  made smaller for the print: a 4x6 at 300 dpi is 1800 x 1200 pixels. It is never
  made larger than it is; the size says when a print has fewer dots than you
  asked for. JPEG, PNG and TIFF files carry the dpi.
- **Text and shapes on the canvas,** over or under the photo: rectangles,
  ellipses, loops and words, with colors, gradients and borders. Each is a row to
  drag, switch off or open, and all of it stays editable.
- **Text** and **shape,** two jams: words, a rectangle or an ellipse on the photo,
  which the jams after them glitch like anything else. Drag them on the photo.
- **One list of layers.** The canvas's list shows what is in the photo too. Drag
  text or a shape out of the photo to keep it clean and whole, or into it to
  have the jams change it. It stays where it was.
- **A size for each export:** full size, for the web, or a 4x6, 5x7, 8x10 or any
  other print with its dpi. It fits inside that size, nothing is cropped or made
  larger, and the project keeps its own.
- **Tap a text or a shape** on the photo and its card comes up; one on the canvas
  opens in the Canvas tab.
- **Letters,** a new kind of mask, so a jam shows inside words, or around them.
- **22 fonts,** built in, with a little Markdown for bold, italic, headings and
  lists.
- **A lens on the photo.** Hold the zoom key and it stands on the photo, showing
  what is under it at 100%. Drag it where you like and watch a slider through it.
  Tap the key or press Escape to put it away.
- **Channel mixer,** a new jam in Photo: makes red, green and blue each out of all
  three. **Keep grays** leaves what has no color alone.
- **The Jams heading** has a jar of jam for its mark, and while a render runs, a heart
  monitor: beats run along its line and the jar glows with them. With reduced
  motion on, the jar is lit and the line stays still.
- **Hold a group's header** to edit the list with the whole group selected.

### Changed

- **What Export saves is one setting,** the same on every device and blank until you
  first choose. Nothing is saved in a format you did not pick. Another format picked
  in Export is for that time only; the setting is in Settings, **Save as**.
- **Raws you open from now on** have photoRx's newer look, with color noise cleaned
  from the start. Setlists and projects you already have keep the look they were made with,
  to the byte.
- **"Too heavy to preview"** is a card its words fit inside, also on a narrow phone.
- **Straighten** is now on the crop screen's Crop tab.
- While the list is edited, Done is in the corner and the trash can beside Duplicate.
- A jam dragged over the edge of a group waits a moment before it goes in or out.

### Fixed

- On a short screen the add tab no longer lies over the Jams title bar.

### Known issues

- An advisory in a library of the Linux desktop app (`zbus`, RUSTSEC-2026-0724)
  has no fix we can take yet. Only a program already on your computer could use
  it, and all it could do is stop a second window from finding the first.

### For setlists, and code using glitchrx-core

- Setlist version 18: a `[paper]` round the picture, the `text` and `shape` jams, and
  words as a mask. A setlist that uses none of them says an older version, as before.
- A raw's setlist and project now always say which look they were made with, in
  `[develop]`. One with no `[develop]` table has the first look, for good. glitchRx
  0.12.1 and older refuse one made with the new look.
- Building needs Rust 1.89.

## [0.12.1] - 2026-12-27

### Changed

- **One mask tool.** Every mask is now in **Masks**, whichever jam you made it
  for, so any jam can use it and there is nothing to save to a list. Add mask on
  a jam shows the masks you have first; a tap uses one. A mask starts with its
  jam's name, and a copy of a jam shares its mask. Masks inside older jams join
  the list when you open them, and look the same.
- **The Masks key**, beside the zoom, shows and hides them. The ones in use come
  first.
- **The mask screen says what the mask is on**, and a tap on its name renames it.
  If several jams use it, choose: rename it on all of them, or save it as a new
  mask for this jam. The new one takes the changes you just made, and the other
  goes back to how it was.
- **The trash can asks:** take the mask off this jam, or delete it.
- **Color and brightness ranges in Masks** can read the picture as it reaches the
  jam, not only the original photo.
- **The magnifier** shows what your finger covers on every handle and point, and
  on the crop screen. It is on by default; the switch is in Settings.
- **Cancel on the crop screen asks first** if you changed something.

### Fixed

- **On an iPhone,** the keyboard no longer covers the field you are typing in.
- **Leaving the app in the middle of a drag** no longer leaves the jam stuck on
  the screen.

### Known issues

- An advisory in a library of the Linux desktop app (`zbus`, RUSTSEC-2026-0724)
  has no fix we can take yet. Only a program already on your computer could use
  it, and all it could do is stop a second window from finding the first.

### For setlists, and code using glitchrx-core

- A setlist with a named mask that reads the picture at the jam is version 17,
  which 0.12.0 does not open. All others are written as before, and named masks
  in older setlists still read the original photo.

## [0.12.0] - 2026-12-26

### Added

- **Masks have a screen of their own**, and follow your finger as you
  draw. New ways to make one: a loop drawn by hand, an ellipse, and a color
  range picked from the photo. Every part can grow or shrink, and **Refine**
  settles a rough outline onto the photo's own edges. Brushes have flow and
  pen pressure.
- **Named masks:** save a mask under a name and use it on any jam. The
  Masks card over the jams lists them; change one, and every jam that uses
  it follows.
- **Collage**, a new jam: cut pieces out of the picture and place copies of
  them, moved, turned, resized or flipped, in any order.
- **Lighting**, a new jam: highlights, shadows, white and black point, on
  photoRx's math.
- **Straighten and perspective** on the crop screen, by sliders or by
  drawing lines along what should be upright or level. They apply to the
  photo or to the result, as a crop does. On the command line:
  `--straighten` and `--perspective`.
- **The histogram** of the finished picture, with a light at each end for
  what is crushed to black or blown out; press one to see where.
- **The bottom bar opens** to what the last render did: each jam's time,
  how one jam turned the picture into sound and back, the memory in use and
  the end of the log. On a computer it spans the window.
- **Drag to group:** in Edit mode, hold one jam over another and let go.
- **Opening another photo over unsaved work asks first:** save it, don't, or
  cancel. Any export, project or saved setlist counts as saved.
- **ScanRx's film frames** (`.snrx`) open as photos.
- **A log** of what the server did, how long it took and why anything
  failed. It stays on your machine: `journalctl --user -u glitchrx` with
  Keep running, or the desktop app's files in `~/.local/state/glitchrx`
  (the last 7 days). It names files, and never holds the access token or a
  photo's contents. `GLITCHRX_LOG` sets how much.

### Changed

- **A new photo starts with no jams or masks.** One undo brings them back,
  onto the new photo.
- **Lightness in Hue and saturation is softer:** it moves the midtones most
  and leaves black and white alone. Jams made before keep the look they
  had; the **flat** setting is the old way.
- **One jam's card is open at a time.** The key beside Jams still opens or
  folds them all.
- **Every setting is on one line,** with what it does behind an (i).
- **On/off, Crop, Shake and the row at a card's foot are keys** whose light
  says what is on. Crop opens the crop screen in one press.
- **The add tab:** the open group is pressed in and its icon glows, and the
  filters are in EQ.
- **The color channels** of Curves and Levels are lights.
- **On a phone,** Open and Setlists are in the name tab, which pulls down,
  Undo and Redo are beside Export, and the crop screen fills the screen,
  clear of the status bar and the home bar.
- **A deleted jam slips away** as the others close the gap.
- **Sharper corners** on cards and controls, as photoRx's.
- **The sign-in cookie is marked Secure over HTTPS** (behind a tunnel or a
  proxy that sends `X-Forwarded-Proto`), so a browser never sends it in
  the clear. Devices signed in already stay signed in, on their old
  cookie; plain HTTP on your own network works as before.

### Fixed

- **No jams without a photo:** after the server restarts, the list starts
  empty, and the add tab is gray until a photo is open. One undo then brings
  the last jams back.
- **A crop ratio lands on whole pixels:** 1:1 is square to the pixel.
- **The picture is never stretched** into a new crop's shape while its
  render is on the way, and it stays put when the sharp one arrives.
- **The smush line stays in its place on a right click.** It came loose,
  sat on the first jam's card and followed the mouse.
- **A row of effects too long for the panel** can be reached with a mouse:
  it moves near the row's ends, and with the wheel.
- **One desktop window at a time.** A second one shared the first one's
  server, and stopped working when the first was closed. Started again,
  glitchRx now opens the file in the window you have.
- **A damaged file cannot take the server down with it:** it is passed
  over and logged, and everything else carries on. One bad setlist in the
  library could have kept every photo from opening.
- The website's tabs no longer show through Safari's address bar.

### For code using glitchrx-core

- **Setlists are written as version 15** when they use a new mask part, a
  named mask or a collage, and as **version 16** with a straighten or a
  perspective; others are written as before. Older versions still read.
- **New effects:** `lighting` and `collage`, both at version 1. `hsl` is at
  version 4, with `lighten` (`soft` or `flat`); older steps read as `flat`.
- **New public fields:** `Step` gained `pieces` and `order`; `Recipe`
  gained `masks` and `pieces`; `Stroke`, `MaskOp`, `Span` and some
  `Shape`s gained fields too. Code that builds these with struct syntax
  needs the new fields, left empty.
- **`Frame`** gained `angle`, `vertical`, `horizontal` and `on`, and is no
  longer `Eq`. `Recipe::framing()` returns a `Framing`, not a tuple.
- New modules: `collage`, `scan` (ScanRx's frames) and `tilt`.
  `Mask::render_area` draws a mask for a part of the canvas.

## [0.11.2] - 2026-12-22

### Changed

- **A look with depth**, shared with photoRx (`rx-ui` 0.2.2): bars,
  windows and cards are raised, fields and tracks are sunk, and every
  button is a key that goes down when pressed. Photos are never shaded;
  they cast a shadow on a neutral gray.
- **Scrolling areas are wells:** the jams and the windows scroll over a
  darker floor, under a shade from the bars above and below.
- **One head for every window that changes something:** X at the left, the
  green key at the right. The folder picker changes nothing until Choose.
- **Settings changes on Save** for the library, export and Downloads
  folders and what opening another photo does; X and Escape cancel. The
  theme, Keep running, Open to other devices, the token and the folders
  other devices may browse still act at once.
- **One folder list** in Open and the folder picker, as photoRx's.
- **Edit mode as photoRx's:** Done is a green key with a check mark, at
  the top and in the bar at the foot. A group's panel matches too.
- **The Toolbox's heading says what it holds**, and its line stays put as
  it opens.
- **Shake has a row of its own** above a jam's settings.
- The website has the same look, new screenshots, and code that is
  readable in light mode.

### Fixed

- Edit mode's bar fits a phone.
- A long list no longer squashes Edit mode's header, which left Done
  sticking out below it.
- The website no longer scrolls sideways on the narrowest phones.

### For code using glitchrx-core

- No changes.

## [0.11.1] - 2026-12-19

### Changed

- **Zoom loads around the view.** Zoomed in, once the screen is sharp,
  the parts of the picture around it render in the background, nearest
  first, so panning shows them sharp at once instead of waiting; the
  first zoom is as quick as before. As photoRx 0.17.0's, on the family's
  shared web package, `rx-ui`.

### Fixed

- Jams kept in the browser from before 0.11.0 that used Color balance's
  tones, Hue and saturation's colors, or a channel of Curves or Levels
  now move into their tabs when the page opens, keeping their picture.
  The kept jams now record their effect's version, so a later version
  tells them apart. Found in photoRx, whose fix this is, as photoRx
  0.17.0's.

### For code using glitchrx-core

- No changes.

## [0.11.0] - 2026-12-19

### Added

- **Tabs that keep their own settings.** Color balance's Shadows,
  Midtones and Highlights, Hue and saturation's colors, and the channels
  of Curves and Levels each hold their own values in one jam, so warming
  the highlights and cooling the shadows is one Color balance, not three.
  A dot marks a tab that changes something. In Hue and saturation, All
  is a rainbow dot at the start of the color row; several colors can be
  selected and edited together, and a slider over colors set differently
  reads "mixed" until it is moved. Curves draws the other changed curves
  faintly behind the one open. A setlist from an earlier version keeps
  its picture: its values go to the tab it had selected (for reds and
  blues, to each of them). Shared with photoRx, which builds its own
  controls on these.
- **Quarter turns**, as photoRx has them: **Turn left** and **Turn
  right** in the crop frame turn the photo a quarter, with the crop,
  every mask and every pull moved along. The turn comes first, so the
  jams run on the photo the right way up. Setlists keep it as photoRx's
  `[frame] turns`. On the command line, `glitchrx info` names it.
- **The systemd Status line.** Under Keep running, `systemctl --user
  status glitchrx` shows the version and the library folder served, and
  systemd knows when the server is ready (`Type=notify`); the hosting
  guide's units say so too. As photoRx 0.17.0's.

### Changed

- **The add tab on the desktop too**, in place of the effect rail: the
  same green tab on the right edge as on a phone. With a mouse it comes
  out when the pointer rests on it and goes back a moment after it
  leaves; each group's button tells what the group is for. As photoRx
  0.17.0's.
- **The Toolbox heading** is always green, with a dot while anything in
  it is in use, and says what it holds (encoding, channels, bands,
  opacity, masks), wrapping on a phone. As photoRx's.
- **The bottom bar** shows `glitchrx` and the version at its right end
  at all times, phones included, as photoRx's does.

### Fixed

- Added to an iPhone's home screen, the app no longer starts with its
  top bar blurred: the bar is fixed to the top of the window. Fixed the
  same way in photoRx.

### For code using glitchrx-core

- **Setlists are written as version 14** when a jam uses a tabbed effect
  or the photo is turned; others are written as before. Versions 2 to 13
  still read.
- **New effect versions:** `balance`, `hsl`, `curves` and `levels` are at
  version 3, with one parameter per tab: `shadows_red` to
  `highlights_blue`; `hue`, `saturation`, `lightness` (All) and
  `reds_hue` to `magentas_lightness`; `points` and `red_points` to
  `blue_points`; `black` to `out_white` and `red_black` to
  `blue_out_white`. The `tones`, `range` and `channel` parameters are
  gone: `Step::upgrade` moves an older step's values into the tab it
  named, and the picture stays byte for byte the same.
- **New:** `effects::Tabs` and `EffectInfo::tabs` (which effects have tabs
  and what each holds), `effects::IntoTabs` and `Upgrade::into_tabs` (the
  move). Code that builds `EffectInfo` or `Upgrade` literals needs the new
  fields (`tabs: None`, `into_tabs: None`).
- **New:** `Recipe::frame` (`recipe::Frame`, the `[frame]` table with
  `turns`), `Recipe::turns`, `Recipe::upright` and `Raster::turned`. Every
  `Recipe` function that takes the photo's size takes it as read and
  turns it; `Recipe::framing` now returns the turns too. A `[frame]` with
  photoRx's tilts is refused, so photoRx still takes its own table out
  before parsing.

## [0.10.1] - 2026-12-13

### Changed

- **The Source card** takes the place of the Encoding and Canvas cards: a
  row of tabs for **Crop**, **Work size**, **Layout**, **Encoding** and
  **Channels**, each showing its setting, whose controls open under the
  row. Encoding is chosen in two steps: its size (**8-bit**, **16-bit**,
  **24-bit** or **Law**), then its sign, byte order or law. **Libraries**
  (Pictures, Sounds and the zoom) sit below. Nothing in the card wraps
  at any panel width; it shrinks instead.
- The crop can be cleared in one tap, from the Crop tab.
- **Open is much faster in large folders.** A thumbnail reads only the
  preview inside a RAF, CR2 or DNG, or a project, and only the rows it
  needs of an uncompressed TIFF, instead of the whole file. Thumbnails
  are kept on disk (`~/.cache/glitchrx/thumbs`), so a folder seen once
  fills at once; they are made a few at a time, what is on screen first,
  and only the rows in view are drawn. The photo opened is still the
  whole file.

### Fixed

- On a phone, the tucked add tab's chevron no longer overlaps the cards.

### For code using glitchrx-core

- New: `project::preview_of`, a project's preview read without its
  original. Nothing else changed: existing setlists render the same
  bytes.

## [0.10.0] - 2026-12-12

### Added

- **Compressor** and **Limiter**, in the Audio group: they turn long
  shadows and highlights down (or hold them under a limit and lift the
  rest), leaving smeared contrast along the rows, with a lookahead that
  starts early.
- **Vocoder**, in the Filter group: one picture's texture carried by
  another's shapes. It takes a second picture from the new **Pictures**
  card (in the Canvas card), shown as Shapes and Texture with a swap, or
  a **sound** (MP3, M4A, FLAC, WAV or Ogg, up to 20 minutes) from the new
  **Sounds** card, with its reach and start. Setlists and projects keep
  their pictures and sounds, and the server keeps them across restarts.
- **Pixel layout**: the order the jams read the photo's bytes in, as
  another file would hold them. **BMP** (rows bottom-up, blue-green-red,
  rows padded, and an **8-bit** palette, sorted dark to light or
  **Unsorted**) and **Planar** (all the red, then the green, then the
  blue), for the whole setlist or one jam. On the command line,
  `--layout`.
- **BMP files**, in and out.
- **Groups of jams**: in Edit mode, **Group** gathers the selected jams
  into a green panel with a name, one switch, an opacity and a mask of
  its own; **Ungroup** lets them go.
- **Smush**: the jams above a point pressed into one picture, so only
  the jams below re-render. Drag the green **smush line** above the jams
  down past them (on a phone, hold it a moment first), tap it for a
  menu, or use Edit mode's **Smush**; drag it up, or **Unsmush**, to
  bring them back. The smushed jams become one card at the top. A
  project keeps them unless **Keep the smushed jams** is off in the save
  dialog: then it holds only their picture, and the smush is one-way
  once reopened.
- **Shake** sits beside a jam's More info; Edit mode shows how many jams
  are selected at the top.

### Changed

- **Large TIFFs open**, up to the 200-megapixel cap: a 16-bit TIFF over
  about 44 megapixels was refused before. Uploads take up to 1.5 GB, and
  a project's original up to 1 GB, so a 500 MB film scan opens, saves as
  a project and opens again.
- The export dialog closes with an X, not a check: closing it saves
  nothing.
- Setlists that use pictures, sounds, a pixel layout, groups or a smush
  are version 13; projects with pictures, sounds, a smush or a BMP
  original are version 3. Others are written as before, so older versions
  still open them.

### For code using glitchrx-core

- `Step` gained `group`, and `Recipe` gained `pictures`, `loaded`,
  `sounds`, `loaded_sounds`, `layout`, `groups` and `smush`: a `Step` or
  `Recipe` made with struct syntax needs `group: None`, or the new fields
  (`..Recipe::default()` covers them).
- `Recipe` gained `spans_for`, `upto`, `start` and `unsmushed`, with
  `recipe::run_all`. `Project` gained `pictures`, `sounds`, `smushed`,
  `with_sounds`, `with_smushed` and `load_sounds`; `project::MAX_ORIGINAL`
  is public (1 GB). `Effect` gained `picture()`, `run_with()` and
  `sound()`; `Prepared` gained `sounds` and `layout`; `Format` gained
  `Bmp`.
- New: `Kind::Picture`, `Value::Picture`, `Kind::Sound`, `Value::Sound`,
  and the `sound`, `layout`, `bmp`, `group` and `smush` modules.
- No effect's output changed: existing setlists render the same bytes.

## [0.9.1] - 2026-12-09

### Added

- **Camera info in exports.** A JPEG, PNG, TIFF or DNG now carries the
  camera, lens, capture date and exposure of the photo it was made from,
  so a photo app or a site shows them. Written fresh, without the
  camera's serial or maker notes. As photoRx 0.15.2.
- **Include location**, a switch in Export for every kind of export
  (pictures, DNG and projects, Download, Save and Save over alike): off by
  default and remembered on the device. On, where the photo was taken goes
  in too; off, it is left out, as before. On the command line,
  `--include-location`. WebP and AVIF carry no metadata yet.

### Changed

- Projects and DNGs keep the photo's location when Include location is on;
  before, it was always removed.

## [0.9.0] - 2026-12-09

### Added

- Each release on GitHub comes with Linux binaries (`glitchrx` and the
  desktop app), the source and their checksums, built by GitHub Actions
  in an Arch Linux container, as photoRx's are.
- An AUR package for Arch Linux: `glitchrx` (the command line and the
  server) and `glitchrx-desktop` (the window, its launcher entry and the
  `.glrx` file type), built from one PKGBUILD, as photoRx's.
- **Keep running**, in the desktop app's Settings (Linux): glitchRx's
  server keeps serving with the window closed and starts at login, as a
  systemd user service, so a phone can use it any time. The window joins
  it when opened. As photoRx 0.15.0's.
- **Open to other devices**, in the desktop app's Settings: one switch to
  let phones and browsers on your network in, with this computer's
  address, a QR code that signs a phone in, and the token (Copy, or New
  to sign every other device out). As photoRx 0.15.0's.
- **The desktop app on a Mac** (Apple Silicon). `just mac-app` builds
  `glitchrx.app` and a zip to send, with libjpeg-turbo built in, so it
  needs nothing from Homebrew to run. Projects open with a double click
  in Finder, whether the app is running or not, and the icon sits on
  Apple's grid like its neighbors in the Dock. Pictures come out byte for
  byte as on Linux. Keep running is Linux-only for now. Build steps in
  the README and `docs/macos.md`.
- **Peek at a default:** hold a setting's name to see the picture with
  that setting at its default, and let go to see your value again.
  Nothing is changed, so there is nothing to undo.

### Changed

- glitchRx's default port is now **2323** (it was 7878). A server
  started with `--port` is unchanged; one started without it moves, so
  update bookmarks and home screen icons.
- The desktop app keeps its token, so a phone stays signed in from one
  start to the next (it is in `~/.config/glitchrx/token`).
- The desktop app's Open, Save As and folder dialogs are opened by the
  window itself, so they work the same with Keep running on. Nothing
  looks different.
- The token's cookie is named for its port, so the desktop app and a
  server on another port no longer sign each other out. Nobody is signed
  out by the update.
- The desktop app's loading screen says "Glitching".

### Fixed

- The effect rail's groups scroll when the window is too short to show
  them all, as on a laptop, instead of being cut off.
- Holding a jam to start Edit mode brings that jam into view, where the
  shorter rows could leave it off screen.

## [0.8.0] - 2026-12-07

### Changed

- Raw photos are developed by photoRx 0.14.0's rx-raw (from 0.10.0's).
  Nothing looks or saves differently: developed raws, raw and linear
  DNGs and glitched exports of them are byte for byte as in 0.7.1.
  photoRx's new tools (Vignette, Grain, Lens, Retouch, and Draw lines for
  straightening) come with it but are not in glitchRx.

### Waiting, calmer and clearer

- The working line along the top of the photo now waits 200 ms before
  it shows, so quick renders never flicker it, and once shown stays at
  least 400 ms, so it never blinks. It also shows while the file
  browser and folder picker list a folder.
- Opening a photo from the file browser shows its thumbnail at once
  (an uploaded JPEG or PNG shows itself), going slightly soft if the
  photo takes a moment; the photo then sharpens in over it. Before, the
  last photo stayed on screen until the new one arrived. Zoomed in, the
  first sharp view after a zoom or a change sharpens in too.
- In the file browser, a thumbnail still being made shows a slow sheen
  instead of an empty box.
- Saving a preset and making a new folder show a short moving line
  along the button while they work.
- The desktop app opens its window at once: glitchRx's icon assembles
  from scattered strips while the server starts, then the app appears.
  If it cannot start, the window says why instead of the app quietly
  failing to open.
- With reduced motion, every one of these stands still.

### Folders beyond home

- The folder picker (the library, the export folder and Save As) can open
  folders outside the server's home folder: list them as `browse` in
  `~/.config/glitchrx/config.toml`, and they appear as a choice above the
  picker's folders.
- In the desktop app, Settings chooses folders with the system's folder
  dialog, which goes anywhere, and a new Other devices list adds or
  removes the folders a phone or browser may open. Only the app's own
  window can change that list, never a page with only the token.
- The desktop app now keeps the same settings as `glitchrx serve` (the
  library and export folders), in the same file.

### Downloads in the desktop app

- The desktop app saves downloads (a setlist, or a file from the viewer)
  itself, into a Downloads folder you can change in Settings (the
  system's by default), never over a file already there. A notice names
  the file and folder, with Show in folder.

### A panel as wide as you like

- On a desktop, drag the jam panel's left edge to make it wider or
  narrower (the arrow keys work on it too; double-click to reset). Each
  device remembers its own width.
- While the jam list is being edited, the effect rail steps aside and
  the photo takes its space.

### Dialogs

- Dialogs dim the page behind them without blurring it, as iOS does.

### Type

- The green Export (or Done) tab, and the effect names in the desktop
  rail's menu, are in Young Serif, as the jam cards' names are.

### Fixed

- On a desktop, the effect rail no longer covers the bottom edge of the
  Export tab.

### Shared with photoRx

- The waiting signals above are photoRx 0.14.0's (its D-80), copied:
  `lib/work.svelte.ts` and its tests, `WorkingLine.svelte` (placed on
  the stage here, since glitchRx's top bar slides away in full view),
  `lib/fade.ts`'s sheen (on the file browser here, its grid there),
  sharpen-in and the busy buttons. The desktop opening follows photoRx's
  (a bundled page, at least 1.3 s from its first frame, the failure
  shown on it, and the second trip that carries the token's cookie),
  with glitchRx's icon and its own motion.
- Folders beyond home come from photoRx 0.14.0 (its D-76): the `browse`
  list, the places in the folder picker, the system folder dialog and the
  Other devices list, with their wording. glitchRx's desktop key travels
  as a second cookie rather than a script and a header, since its server
  runs inside the app.
- The Downloads folder and the saved notice come from photoRx 0.14.0 (its
  D-74), with its wording; glitchRx numbers a taken name from -1, as its
  Save As always has. Keep running and Open to other devices wait for
  photoRx 0.15.0, to be built for both apps together.
- The rail stepping aside in Edit mode follows photoRx 0.14.0's (its
  editor's `rail-away`), but gives the room to the photo rather than the
  panel, now that the panel's width is the user's to choose. The
  draggable width is new here, for photoRx to take.
- The dimmed dialog backdrop is photoRx 0.14.0's (0.45 black, no blur).

- photoRx's copy of the crop tool (`CropTool.svelte`) can now draw over
  the crop frame (an optional `overlay`, for its Draw lines). glitchRx's
  crop tool is unchanged and takes it only if glitchRx adopts Draw lines.

## [0.7.1] - 2026-12-06

### Changed

- Raw photos are developed by photoRx 0.10.0's rx-raw. A setlist's raw
  settings may now hold everything photoRx 0.10.0 sets (white and black
  points, a tone curve, rebuilt highlights, noise reduction, sharpen,
  dehaze, vibrance and saturation); glitchRx develops the raw that way and
  the status bar names them. glitchRx still has no raw controls of its
  own.
- Raw settings are written the way photoRx 0.10.0 writes them, where
  Highlights runs from -100 to 100 with minus for recovery. Setlists from
  glitchRx 0.7.0 and photoRx 0.7.0 to 0.9.0 open with the sign of their
  Highlights changed and look exactly as before. glitchRx 0.7.0 cannot
  open a setlist saved this way that holds raw settings, and says so.
- Jam cards are shorter: no Settings heading over a jam's settings (Shake
  sits alone at the right), and a jam's encoding and channels, placement,
  opacity and mask fold away under Toolbox at the foot of the card,
  closed until you open it. It opens by itself while you edit the mask,
  and its heading turns green when anything in it differs from a new
  jam's. The card's header still shows the jam's own encoding, a mask's
  badge and an opacity under 100%. The fold comes from photoRx 0.10.0's
  cards (which are glitchRx's own), where it holds opacity and mask.

### Fixed

- Pinch zoom on phones no longer jumps around or refuses to zoom out: a
  finger whose lift was missed no longer turns every later touch into a
  pinch, and past the zoom's limits a pinch reverses at once. Found and
  fixed in photoRx, which shares the stage's gestures.
- The sharp, full-resolution view when zoomed in no longer stays hidden,
  leaving the picture soft, after a change that ends where it began, such
  as a slider let go on its old value. Found and fixed in photoRx, which
  shares this code.

### For code using glitchrx-core

- `raw::Develop` is rx-raw 0.10.0's, with more fields; build it with
  `..Develop::default()`. `raw::as_shot()` is version 2. New
  `raw::read`, which checks a table and then keeps it (upgraded, or none
  when as shot).

## [0.7.0] - 2026-12-05

### Added

- **Raw photos.** glitchRx opens Fujifilm RAF (X-Trans included), Canon
  CR2 and DNG files wherever it opens photos: the file browser, uploads,
  the desktop app and the command line. A raw is developed from its sensor
  data at full size and 16 bits, as shot, and then works like any 16-bit
  photo. It looks the same as in photoRx, whose developing glitchRx shares.
- **DNG export,** in the app and with `-o NAME.dng` or `--format dng`. A
  raw that nothing changes goes out as a raw DNG of its sensor data,
  lossless; anything else as the finished picture, a 16-bit linear DNG
  for Lightroom or darktable to take further. A DNG keeps the camera,
  lens and date, never the location. Any photo can be exported as DNG.
- On a phone, a DNG export opens as a download only: browsers can show
  just the small preview inside it.
- In the file browser, raws carry a RAF, CR2 or DNG tag, so a raw and its
  camera JPEG are easy to tell apart.
- A setlist from photoRx keeps how its raw was developed (its `[develop]`
  table: white balance, exposure, highlights, shadows). glitchRx develops
  the raw that way, the status bar names the settings, and saved setlists
  and projects keep them. There are no controls for them in glitchRx.
- Projects can hold a raw original, its location removed as for any
  photo. `glitchrx --info` names a raw's camera.

### Changed

- A setlist with a `[develop]` table is version 12, and a project holding
  a raw is project version 2; glitchRx 0.6 refuses both with its "newer"
  message. Every other setlist and project is written as before.

### For code using glitchrx-core

- New `raw` feature (on by default): `raw` module (`sniff`, `probe`,
  `develop`, `thumbnail`, `raw_dng`, `linear_dng`, `leaves_as_is`,
  `Develop`), `codec::decode_developed`, `Format::Raf`, `Format::Cr2`,
  `Format::Dng`, `Format::writable`, `Format::is_raw`,
  `Recipe::develop`, `Recipe::develop_settings`, `Recipe::has_develop`,
  `meta::blank_write_time`. Built without it (as photoRx does, having
  rx-raw itself), raws are recognized and refused with a message, and
  `Recipe` has no `develop` field.
- `Format` has three more variants: a `match` over it needs arms for them.
- `Error::UnknownFormat` now reads "not a JPEG, PNG, TIFF, RAF, CR2 or DNG
  file".

## [0.6.0] - 2026-12-04

### Added

- **16-bit pictures.** A 16-bit TIFF or PNG (as Lightroom, Photoshop and
  scanners write them) now keeps its 16 bits per channel all the way
  through: Levels, Curves, Hue/Saturation, Color Balance, pixel sorting
  and Invert's negative and solarize work at full precision, so chains of
  adjustments no longer band in smooth skies, and TIFF and PNG exports
  are written at 16 bits for the next editor to use. JPEG, WebP and AVIF
  stay 8-bit.
- The glitches look exactly as they do on an 8-bit photo: they work on
  the picture rounded to 8 bits, and only the channels they change lose
  the extra precision.
- The app works at the photo's depth on its own, and the status bar says
  "16-bit". Export's notes say which formats keep it.
- On the command line, `--depth 8|16`. Effect flags take the photo's
  depth; a setlist or project keeps its own. `glitchrx info` shows a
  photo's depth.
- A 16-bit setlist records `depth = 16` (and so needs this version to
  open). Every older setlist is 8-bit and renders exactly as before.

### For code using glitchrx-core

All source-compatible with 0.5.0: calls written for 8 bits compile and
behave as before.

- `Raster` is now `Raster<S = u8>`, generic over the sample type (`u8`
  or `u16`), with `Raster16 = Raster<u16>`, `Raster::new16`,
  `Raster::from_samples`, and `to_16` (x 257) and `to_8` (rounded). At 16
  bits `bytes` holds native `u16` samples. The `Sample` trait names the
  two.
- `codec::Image` gains `wide: Option<Raster16>` (the 16 bits of a 16-bit
  TIFF or PNG; `raster` is still the 8-bit picture) and `depth()`.
- `Recipe` gains `depth: Depth` (8 by default), and `render_image`, which
  renders an `Image` at that depth into a `Picture` (8 or 16 bits).
- Generic over the sample type: `Prepared::apply`, `Recipe::apply`,
  `apply_with`, `canvas`, `render` and `finish`, and `codec::encode` and
  `encode_with` (TIFF and PNG are written at 16 bits from a 16-bit
  raster). `mask::composite` stays 8-bit; `mask::composite_at` is the
  generic one.
- At 16 bits, `Units` and step windows are measured exactly as at 8: one
  sample of a 16-bit raster is one byte of the 8-bit one.

## [0.5.0] - 2026-12-04

### Added

- **Six new effects**, after Audacity's:
  - **Filter Curve EQ**: draw a gain against the size of detail, on the
    same editor as Curves, to bring out texture, soften the finest
    detail or drop broad shading.
  - **Change Pitch**: detail squeezes and repeats (or widens) in pieces,
    with seams where they join, and the window keeps its length.
  - **Paulstretch**: the start of the window stretched into soft washes.
    It opens gently; push the stretch and the size.
    Ripple on bands flat areas, as Audacity does.
  - **Change Tempo**: run through the window faster or slower with
    detail kept its size, so pieces skip or repeat.
  - **Sliding Stretch**: tempo and pitch that glide from the window's
    start to its end.
  - **Noise Reduction**: turns down whatever is not louder than the
    picture's own grain, leaving edges in soft smears, or with Residue,
    keeps only the grain.
- Under them, glitchRx has its own fast Fourier transform, written so
  every machine gives the same picture byte for byte.
- **Five effects of glitchRx's own**, beyond Audacity's list:
  - **Frequency Shift**: every size of detail moved by the same amount,
    up or down, so textures turn metallic and fringe.
  - **Brightness Drag**: each spot echoes from further back the brighter
    (or the darker) it is, so light smears into streaks.
  - **Spectral Freeze**: one moment of the window held across all of it,
    as a frozen chord, its texture kept or smoothed.
  - **Row Cross-Synthesis**: each spot rebuilt from the shapes of the rows
    above in its own texture, or the other way round: ghosted copies.
  - **Plucked String**: the picture rings like a plucked string, tuned to
    a size of detail; at one row, rows that ring down the picture.
- **Wave choices are drawn**: the modulation effects' waves are small
  drawings rather than a list.

### Changed

- **The effect groups follow Audacity's menu**: Delay, Distortion,
  Modulation, Tempo, EQ, Filters, Spectral, then glitchRx's own Data,
  Pixel and Photo (Adjust, renamed). The new effects sit where Audacity
  puts them.
- **On phones, a group's effects slide out in a row** from the group
  picked, instead of a second column. A row that holds more than fits
  scrolls sideways and fades at the edge that has more.
- **Short choices are tabs**, such as the spectral effects' frame
  lengths, which were a dropdown.
- **The sign-in page** (where a browser without the token pastes it)
  has its name in Young Serif, as the app does, and spells it glitchRx.
- **The filters' previews match the export.** In Mono and Stereo, Bass
  and Treble, the high-pass, band-pass and notch filters, and the new EQ
  could show quite different colors while you dragged than the export
  (and the settled render) gave, most of all with a strong treble boost.
  The live preview now gets the export's colors.

## [0.4.2] - 2026-12-02

### Added

- **Timing what takes long.** Start the server with `GLITCHRX_TIMINGS=1`
  and it logs a line for each render with every jam's time, so a slow
  setlist shows which jam is slow. For developers, a speed benchmark:
  `cargo test --release -p glitchrx-core --test speed -- --ignored
  --nocapture`.

### Changed

- **Faster renders, the same pictures.** glitchRx now uses every core of
  the machine where the result cannot change: adjustments, pixel sort,
  pull (drawing and dragging pins feel several times quicker), masks,
  invert, amplify, distort and bitcrush, and in Stereo and RGB the
  channels side by side. Chorus, flanger, tremolo, ring modulation and
  tone are three to six times faster on their own. Masks are drawn once
  and reused, and switching work size (Full, 4K and back) keeps the
  render you had. Every picture comes out byte for byte as before. A
  12-jam setlist at 24 MP took 19.4 s and now takes 2.7 s.
- **Saving again keeps the name.** Export suggests the name you last saved
  or downloaded this photo under, instead of a new `-1`, `-2`, ... every
  time; the first time, it is still `photo-glitch`. When the name is
  taken, it asks before anything is written: **Replace** (the file and
  the setlist beside it), **Keep both** (the next free `-1`, `-2`, ...,
  as before) or **Cancel**. The open photo itself is never replaced, and
  the command line is unchanged.
- **Save over.** Once a photo has been saved on the server, Export opens
  with a Save over card naming the file and its folder: one tap writes
  the current jams over it, in the format and settings it was saved with,
  setlist too. Everything under it exports as something new.
- **A page left open while glitchRx is updated on the server** stops
  before saving or downloading, and asks you to reload it. An outdated
  page could misread the new server's answers.
- **A shorter top bar,** in the app and on the site: 44 px, with the
  name tab and the green tab reaching 4 px below it (it was 52 px in the
  app and 56 px on the site). The tabs look less tall, and the bar now
  matches philcifone.com and photo.philcifone.com.
- **The website's bar shows where you are:** Gallery and Docs are
  underlined in green while you are on that part of the page (Docs on
  every docs page), and Host it in its own text color.

## [0.4.1] - 2026-11-30

### Changed

- **The top bar, as on the website.** "glitchRx" sits in a dark tab
  hanging from the top-left corner, and Export in its green mirror image
  at the top right; between them, a frosted bar in the cards' color. The
  tools stay in the middle, and Settings moves beside Export. On a phone
  the five icons spread evenly across the bar, and Export is an icon. While
  painting a mask or a pull, the green tab is Done.
- **Outfit for text, Courier Prime for numbers and code,** the website's
  typefaces, with Young Serif still for headings. All are built in, as
  before; nothing is fetched.

### Fixed

- Levels' values were cut off in Chrome and Safari on a computer, which
  draw spinner arrows inside number fields. The arrows are gone.
- The frosted bars, the rail and the dialogs were blurred only in Safari;
  Chrome and Firefox showed them sharp. Every browser blurs them now.
- **Security:** updated `zip` (to 9) and `cookie` (to 0.18.3), clearing nine
  published advisories. Most concerned zip extraction, which glitchRx does
  not use; the development gate now runs `cargo audit` to catch these.

## [0.4.0] - 2026-11-28

### Added

- **Six effects from Audacity and its plug-ins.** `tremolo` swells and
  fades the samples with a wave (sine, triangle, saw, inverse saw or
  square); `ringmod` multiplies them by one, flipping the picture to its
  negative in stripes; `flanger` mixes in a copy delayed by a few samples,
  the delay swept, for shimmering color fringes; `chorus` mixes in several
  wavering copies further back. `noise` (white, pink or brown) and `tone`
  mix a generated signal into the picture; at `mix=1` they replace it, as
  Audacity's generators do.
- **The save viewer** (phones on plain HTTP). Without HTTPS, browsers
  offer no share sheet, and a download opened the file in place with only
  a swipe back. Now the floppy disk opens the export full screen in the
  app: press and hold it to save it to Photos, or tap Download file; the X
  comes back.
- **A Modulation group** in the palette, for the phaser, wahwah and the
  four new swept effects, so Audio keeps to six. Noise and tone join Data,
  stutter now sits with the pixel effects and invert with the adjustments;
  both still work as before.

### Changed

- **The token stays out of `ps` and the logs.** `glitchrx serve` reads it
  from the `GLITCHRX_TOKEN` environment variable or `--token-file`, and a
  token you supply prints as `?token=...`; only a generated one is shown.
  `--token=SECRET` still works. Hosting: drop `--token=...` from the
  systemd unit and change the token once (`docs/hosting.md` 8.5).
- **Jams and setlists.** Steps are now jams, recipes are setlists, and
  Presets is Setlists, behind a new icon (a circling list) in the top
  bar. On the command line: `--setlist`, `--save-setlist` and
  `serve --setlists`; the old flags still work. Setlists are written as
  `NAME.setlist.toml` with `[[jam]]` tables, and saved setlists move from
  `~/.config/glitchrx/presets` to `setlists` on first start.
- **Files are named glitchRx inside.** Projects say
  `application/vnd.glitchrx.project` and setlists `format =
  "glitchrx-setlist"`; the desktop app's id is `app.glitchrx`. Files from
  earlier versions still open, but files from this one need this version
  or later.
- Editing the jam list is a focus mode: the Encoding and Canvas cards step
  aside, the Jams bar stays pinned at the top, and a check at the foot
  ends it too.
- Done, Cancel and Save are icons across the app: a check, an X and a
  floppy disk.
- **The export bar**: exports show at the top of the photo, counting the
  jams with a progress line, then encoding, with an X to cancel (nothing
  is saved). On a phone the finished file waits there behind a floppy
  disk and a trash can, in place of the status bar's Save and Discard.
- **Invert gains seven color modes** beside today's (still the default):
  negative, linear, value, hue, saturation, lightness and solarize, with a
  channel to invert one color and a threshold for solarize. They work on
  whole pixels, so the encoding does not apply.
- More info on every jam card: what the effect does and how its settings
  play, folded away until tapped. The Encoding card's note says what an
  encoding is.
- A jam can have its own name: in Edit mode, the pencil beside a selected
  jam renames it, and the effect's name stays beside it in grey. Saved in
  setlists and projects as `name` (setlist version 10, only when used).
- **The add tab** (phones). Adding a jam starts from a green tab on the
  right edge, in place of the floating + and its sheet. Tucked away, a
  sliver of it shows with a chevron: pull it out, or tap. Its + opens a
  column of effect groups, then the group's effects beside it. The cards
  make room as it comes out, and it tucks away again once a jam is added
  or after a few seconds unused. With no jams yet it stays out.
- **The effect rail** (desktops). The effect groups sit in a slim rail at
  the window's right edge, in place of the palette above the jams, which
  get the panel's full height. A group opens a menu beside it with each
  effect's name and what it does; shift-click adds several. Arrow keys,
  Enter and Escape work in it.
- **The curve editor takes deliberate gestures.** Tap the line to add a
  point on it, or anywhere else in the box to add one there and bend the
  curve; drag a point to move it; double-tap one to remove it; hold one to
  mark it, then tap others to mark them too and remove them all with the
  trash. Scrolling past the editor no longer adds points, and the editor is
  a little smaller so it fits on a phone.
- The palette's columns are titled **Type** and **Effect**, on phones and
  desktops. Adjust has an aperture for its icon, Modulation a bell curve,
  and curves a photo editor's S curve.
- The add tab waits while a keyboard or screen reader is on it, and
  tucks away a few seconds after focus moves on.
- The mask section's "Add to mask" is now "Add mask", and the venetian
  mask beside it is gone: the one on the step's header switches the whole
  mask.

### Security

- **Pictures over 200 megapixels are refused** from the size in their
  header, before decoding. A small file can claim a huge picture (a
  "decompression bomb") and used to make the server run out of memory;
  now it gets a clear message instead. Real photos, up to medium-format
  cameras' 100 megapixels, are unaffected.

## [0.3.0] - 2026-11-26

### Added

- **Filters**, a new group in the palette (D-71): `lowpass`, `highpass`,
  `bandpass`, `notch` and `basstreble`, after Audacity's Low-Pass Filter,
  High-Pass Filter, Notch Filter and Bass and Treble. The cutoff is a size
  (`size=8px`), not a frequency, since a picture has no sample rate.

- **Masks switch off without being lost.** The venetian mask on a step's
  header (and beside Add to mask) switches the whole mask off and on;
  the one beside each part switches just that part. The whole-mask switch
  wins while off, and turning a part on brings the mask back with just
  that part. Off is kept as `off = true` (recipe version 9, written only
  when something is off, so such files need 0.3.0 to open; the rest
  still open on 0.2).

- **An apple hides the red overlay** while you edit a part, to see the
  picture. The overlay shows parts even while they are switched off.
- Tapping the part you are editing closes it, as its check does.

### Changed

- The two cards above the steps have headings, Encoding and Canvas, and
  each has its own More info in place of the info button and the notes
  under both.
- The mask list is tidier: a red trash can removes a part, a check ends
  editing (the Mask row with Edit and Done is gone), Add / Subtract /
  Intersect are tabs under the part's sliders, and the explanatory notes
  are gone.
- Effect settings with a few options show them all as buttons instead of
  a dropdown, and sizes in px get a slider.
- A linear gradient mask stays level more easily: only its dashed end
  turns it (settling on level and plumb), the solid end slides along it,
  and tapping both ends selects them so a drag moves the whole gradient.

## [0.2.1] - 2026-11-25

### Fixed

- A zoomed photo can be panned a little past its edges (a quarter of the
  screen, up to 160 px), so its border can be masked or pulled away from
  the edge of the screen. On a phone, the step panel's rounded top used
  to hide the bottom 14 px for good.

## [0.2.0] - 2026-11-25

### Added

- **Crop the result.** The crop editor has *Crop the: Photo | Result*.
  Result glitches the whole photo and then frames it, so the glitch inside
  the frame stays as it is; a new crop starts on Result. CLI:
  `--crop-result`. Recipes record it as `crop_result = true` (recipe
  version 8).
- **Save As updates a project.** Saving a project onto the name of an
  existing project asks "Update NAME.glrx?" and replaces it. Photos and
  other files are still never overwritten.
- **Collapse all and an Edit button** beside Steps: double carets fold every
  card shut or opens them all, and a pencil opens Edit mode. Holding a step
  still works.
- **A note on work sizes**, behind an info button in the photo's toolbox.

### Changed

- The encoding and the photo's tools sit side by side in two cards, with
  their notes in one line underneath.
- Cropping takes the whole screen, and its button reads Crop.
- Open has two equal buttons, From Device and Open .glrx.
- Opening another photo drops the crop.
- In Edit mode the held step starts out selected, and selected rows show
  a green ring.
- Recipes and projects are written as the oldest version that holds them,
  so files that use nothing new still open on 0.1.0.

## [0.1.0] - 2026-11-24

First release: the engine (14 audio and data effects, pixel sort, pull,
four adjustments), recipes, projects (`.glrx`), the web GUI, the desktop
app and the command line.

[Unreleased]: https://github.com/philcifone/glitchrx/compare/v0.13.0...HEAD
[0.13.0]: https://github.com/philcifone/glitchrx/compare/v0.12.1...v0.13.0
[0.12.1]: https://github.com/philcifone/glitchrx/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/philcifone/glitchrx/compare/v0.11.2...v0.12.0
[0.11.2]: https://github.com/philcifone/glitchrx/compare/v0.11.1...v0.11.2
[0.11.1]: https://github.com/philcifone/glitchrx/compare/v0.11.0...v0.11.1
[0.11.0]: https://github.com/philcifone/glitchrx/compare/v0.10.1...v0.11.0
[0.10.1]: https://github.com/philcifone/glitchrx/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/philcifone/glitchrx/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/philcifone/glitchrx/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/philcifone/glitchrx/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/philcifone/glitchrx/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/philcifone/glitchrx/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/philcifone/glitchrx/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/philcifone/glitchrx/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/philcifone/glitchrx/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/philcifone/glitchrx/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/philcifone/glitchrx/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/philcifone/glitchrx/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/philcifone/glitchrx/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/philcifone/glitchrx/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/philcifone/glitchrx/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/philcifone/glitchrx/releases/tag/v0.1.0
