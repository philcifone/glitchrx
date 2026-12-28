<p align="center">
  <img src="docs/images/app-desktop.webp" alt="glitchRx on a computer: rooftops glitched into hot pink, purple and teal, beside its histogram and its jams, the last of them, highpass, open with its mask" width="880">
</p>

# glitchRx (glitcharaxia)

**Corrupt your photos with intention.** Edit photos with sound: run a photo's pixel data through real audio effects, and every glitch is another jam you can edit, mask and see in real time.

<p>
  <a href="https://github.com/philcifone/glitchrx/tags"><img alt="Version" src="https://img.shields.io/github/v/tag/philcifone/glitchrx?label=version&style=flat-square&labelColor=1d2021&color=79740e"></a>
  <img alt="Status: beta" src="https://img.shields.io/badge/status-beta-d79921?style=flat-square&labelColor=1d2021">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-458588?style=flat-square&labelColor=1d2021"></a>
  <img alt="Rust 1.89 or newer" src="https://img.shields.io/badge/rust-1.89%2B-a89984?style=flat-square&labelColor=1d2021&logo=rust&logoColor=d5c4a1">
  <img alt="Runs on Linux and macOS, and in the browser on any device" src="https://img.shields.io/badge/runs%20on-Linux%20%C2%B7%20macOS%20%C2%B7%20any%20browser-a89984?style=flat-square&labelColor=1d2021">
  <a href="https://glitchrx.app"><img alt="Website: glitchrx.app" src="https://img.shields.io/badge/website-glitchrx.app-79740e?style=flat-square&labelColor=1d2021"></a>
  <a href="#beta-testers-wanted"><img alt="Beta testers wanted" src="https://img.shields.io/badge/beta%20testers-wanted-cc241d?style=flat-square&labelColor=1d2021"></a>
</p>

**[Website](https://glitchrx.app)** · **[Docs](https://glitchrx.app/docs/install/)** · **[What's new](CHANGELOG.md)** · **[Beta testing](#beta-testers-wanted)**

<p align="center">
  <img src="docs/images/gallery-athens.webp" alt="Lights over Athens(ville): a bare tree against a blue night sky, a lit building below, cut by streaks of colored lines" width="32%">
  <img src="docs/images/gallery-trips.webp" alt="Trips End: a boardwalk through a forest turned pink and violet, smeared sideways" width="32%">
  <img src="docs/images/gallery-commute.webp" alt="Her Commute: a figure on a subway stairwell, the tiles smeared into orange, green and magenta" width="32%">
</p>

Create your own glitch art from digital images through databending. Inspired by my previous workflow for glitch art: importing a photo's raw data into Audacity as if its pixels were audio, running audio effects over them (echo, reverb, delay, amplify &c.) and turning the result back into an image. This old process was arduous, non-responsive, and if one wasn't careful: destructive. I've had this idea for years now, to create a glitch-specific photo editor that uses the same effects from Audacity but with a live visual editor so you can see in real time what the different settings and encodings do. Previously in Audacity, all you would see was a sound wave. The glitch artist would have to take a wild guess at settings, export and add the file extension, and then open in an image viewer before you could see the result. With the help of Claude, I created a photo editor to replicate this workflow but also added the features listed below to overcome hurdles I'd often run into.

### glitchRx:

- never modifies your original
- is repeatable: the same seed gives the same result, byte for byte
- previews live, fast enough to use from a phone. This was developed outside of my home network on a WireGuard VPN, accessing and editing remotely was a breeze.
- keeps your photo's size, orientation and color profile

Everything runs locally. No image is ever uploaded anywhere besides the server or computer you host it on.

**Status: beta (0.13.0; see `CHANGELOG.md`), with [testers wanted](#beta-testers-wanted).** Three ways to use it, all from one build:

- **A web GUI** (`glitchrx serve`) for a browser on the same computer, or a phone or tablet over your LAN or a VPN. It can be added to a phone's home screen and used like an app.
- **A desktop app** (Linux and macOS) with the same GUI in its own window.
- **A command-line tool** (`glitchrx`) for scripts and batches.

It reads JPEG, PNG, TIFF and BMP photos, camera raws (Fujifilm RAF, Canon CR2, DNG), ScanRx's film frames (`.snrx`) and its own project files (`.glrx`), and writes TIFF (the default), PNG, JPEG, WebP, AVIF, DNG and BMP. There are 50 effects: audio, data and filter effects that read the pixels as sound, pixel sorting, a hand-drawn pull, collage, text and shapes, and photo adjustments.

**One engine, three ways in.** All three use the same engine, so every effect, format and safety rule is the same everywhere, and an export from the GUI is byte for byte what the command line writes (the tests check this). Setlists and projects move freely between them: make something in the GUI, replay it with `glitchrx --setlist`, open the project on another device. The differences are in how you work, not in what comes out:

- The command line cannot draw: masks and pulls are made in the GUI, and the command line replays them exactly from a setlist or project.
- The desktop app uses the system's Open and Save dialogs instead of the in-app folder browser.
- Appearance, export quality and brush settings are remembered per browser or device; the format Export saves is one setting for all of them. Setlists are kept per machine; they are plain setlist files, so copy them to share.

## Beta testers wanted

glitchRx is in beta, and looking for artists to try it, break it and say what is missing: on a computer, from a phone, or on a home server. Write to **[beta@glitchrx.app](mailto:beta@glitchrx.app)**.

## On a phone

The same GUI, served from your own computer and opened in the phone's browser. Added to the home screen, it runs full screen like an app.

<p align="center">
  <img src="docs/images/app-phone.webp" alt="glitchRx on a phone: the photo at the top, the Source card and the jams in a sheet below" width="300">
  &nbsp;
  <img src="docs/images/app-phone-palette.webp" alt="glitchRx on a phone with the add tab pulled out: the effect groups, and the delay effects from echo to drag" width="300">
</p>

## Contents

- [Beta testers wanted](#beta-testers-wanted)
- [Install](#install)
- [Quick start](#quick-start)
- [Using the GUI](#using-the-gui)
- [Pull: moving pixels by hand](#pull-moving-pixels-by-hand)
- [Projects](#projects)
- [Command line](#command-line)
- [Encodings, sizes and effects](#encodings)
- [Setlists](#setlists)
- [Running it on a server or for a phone](#running-it-on-a-server-or-for-a-phone)
- [Desktop app](#desktop-app)
- [How it works](#how-it-works)
- [Safety rules](#safety-rules)
- [Privacy](#privacy)
- [Development](#development)

## Install

There are no ready-made downloads yet: you build it from source. It takes a few minutes and about 2 GB of memory; the result is a single program that needs nothing else to run but libjpeg-turbo.

### Requirements

- **Rust**, stable, 1.89 or newer: your distribution's package if it is new enough (Arch's is), otherwise [rustup](https://rustup.rs), then `rustup default stable`.
- **Node.js and npm** (a current LTS), only to build the GUI. Without them you get the command line alone.
- **libjpeg-turbo** with its TurboJPEG headers.
- **git**, and optionally [just](https://github.com/casey/just), which runs the build steps below by name.

| System | Install |
| --- | --- |
| Arch Linux | `sudo pacman -S --needed base-devel git rust nodejs npm libjpeg-turbo just` |
| Debian, Ubuntu | `sudo apt install build-essential git pkg-config nodejs npm libturbojpeg0-dev`, then rustup from rustup.rs |
| Fedora | `sudo dnf install gcc git pkgconf nodejs npm turbojpeg-devel`, then rustup |
| macOS (Apple Silicon) | `xcode-select --install`, then [Homebrew](https://brew.sh) and `brew install node just cmake`, then rustup. libjpeg-turbo is built from source and linked in on its own |
| Windows | rustup and Node.js; build with `--features glitchrx-core/vendored` (below), which builds libjpeg-turbo itself and needs cmake and nasm |

Distribution Node.js packages are sometimes old; if the GUI build complains, install a current LTS from nodejs.org or with a version manager.

### Build

```
git clone https://github.com/philcifone/glitchrx.git
cd glitchrx
just build-all                       # the GUI, then the program with the GUI inside
cp target/release/glitchrx ~/.local/bin/     # optional: put it on your PATH
```

Without `just`:

```
cd web && npm ci && npm run build && cd ..
cargo build --release -p glitchrx-cli
```

The program is `target/release/glitchrx`. The GUI is built into it, so it runs anywhere you copy it (with libjpeg-turbo installed). If you build without Node.js, `glitchrx serve` shows a page explaining how to add the GUI.

On Windows, add `--features glitchrx-core/vendored` to the cargo command. A Mac needs nothing extra: libjpeg-turbo is always built in there.

### Update

`git pull` alone does not change the program you run: the GUI is built into it, so build again after pulling.

```
git pull && just build-all
```

Setlists and projects made with an older version always open in a newer one.

## Quick start

```
glitchrx serve
```

Open `http://127.0.0.1:2323` in a browser, then:

1. **Open** a photo (from this device, or from a folder on the computer once you choose one in Settings).
2. Pick an effect from behind the green tab on the right edge: on a computer, rest the pointer on it (or click it); on a phone, pull it out. Then its **+**, a group and the effect. Say **echo**. The preview updates as you move its sliders.
3. Add more jams; they run top to bottom. Switch one off to compare, or hold the photo to see the original.
4. **Export** to download the picture, or save it beside the original. Your original is never changed.

To use it from your phone, see [Running it on a server or for a phone](#running-it-on-a-server-or-for-a-phone).

## Using the GUI

### The screen

- **Top bar:** Open, Setlists, Undo, Redo, Export, Settings. Throughout, a check means Done, an X Cancel and a floppy disk Save. While you paint a mask or pull, it becomes an edit bar instead: what you are working on, compare, undo, redo and the check (**Done**).
- **The photo,** with its histogram: the light at each end is lit while something is crushed to black or blown out; press it to see where.
- **Source,** the card above the jams: **Crop**, then the work size, layout, encoding and channels, then the picture and sound libraries and the zoom.
- **The jams:** a card per effect, top to bottom, in the order they run. Effects are added from behind the green **add tab** on the right edge: on a computer it comes out when the pointer rests on it; on a phone, pull it out (or tap the chevron beside its sliver). Then its **+**, a group and an effect. It tucks away again on its own.
- **Bottom bar:** the photo's name and size, how long the last render took, and whether the view is approximate or exact. Tap it (or press I) to open it: each jam's time, how a jam turned the picture into sound and back, the memory in use and the end of the log.

Icon-only buttons show their name when you hold them on a phone (with a mouse, hover).

### Photos

- **Open** a photo with **From Device** (it goes to your own server, nowhere else), a project with **Open .glrx**, or from the server's library folder, chosen in Settings or with `--root`. On an iPhone, a HEIC photo arrives as a JPEG. Pictures of up to 200 megapixels open; larger ones are refused before they are decoded.
- Another photo starts with no jams or masks, and glitchRx asks first if your work on this one isn't saved; undo brings the last jams back, onto the new photo. To use a look again, save it as a setlist.
- **Continue from a saved setlist.** Setlists saved beside an export remember the photo they were made on. Opening that photo again offers to continue from the newest one; Export, then "Saved on the server", lists them all.

### Jams

- **Encoding** for the whole setlist (and mono, stereo or RGB) sits above the jams. Any jam can override both. See [Encodings](#encodings).
- **Add jams** from the palette, in nine groups: Delay (echo, delay, reverb, pluck, drag), Distortion (amplify, compressor, limiter, distort, bitcrush), Modulation (phaser, wahwah, tremolo, ringmod, flanger, chorus), Tempo (speed, tempo, paulstretch, pitch, slide), EQ (basstreble, eq, lowpass, highpass, bandpass, notch), Spectral (denoise, freqshift, freeze, crossrow, vocoder), Data (backwards, shift, shuffle, noise, tone), Pixel (pixelsort, pull, collage, text, shape, stutter) and Photo (lighting, levels, curves, hsl, balance, channel mixer, invert). Stutter and invert sit where they look at home; they still work on samples like the audio effects.
- Each jam can be switched off, moved up or down, duplicated or removed (the icons at the foot of its card).
- **Pixel layout** (in the Source card, or a jam's own): the order the jams read the bytes in, as another file would hold them. **BMP** is rows bottom-up in blue-green-red, padded, with an **8-bit** palette (sorted dark to light, or **Unsorted**); **Planar** is all the red, then the green, then the blue.
- **Pictures and sounds:** the vocoder plays the photo through a second picture, or through a sound file (the Pictures and Sounds buttons in the Source card keep them for the setlist).
- **Groups:** in Edit mode, **Group** gathers the selected jams into a green panel with a name, one switch, an opacity and a mask of its own. Or hold one jam over another and let go.
- **Smush:** drag the green **smush line** above the jams down past some of them (on a phone, hold it first), or use Edit mode's **Smush**, and those jams are pressed into one picture, so only the jams below re-render. Drag it back up, or **Unsmush**, to bring them back. A project keeps the smushed jams unless **Keep the smushed jams** is off when you save it.
- **Sliders** mark their default with a small tick and snap onto it; double tap a slider to go back to the default. Fields without a slider have a reset arrow.
- **Collage** cuts pieces out of the picture and places copies of them: draw an outline with any mask tool, then move, turn, resize or flip the copies on the photo.
- **Text** and **shape** put words (22 fonts, with a little Markdown for bold, italic, headings and lists), a rectangle or an ellipse on the photo, for the jams after them to glitch. Drag them on the photo; tap one to bring up its card.
- **Shake** (the shuffle arrows at the foot of a jam's card) rolls its settings at random, within the useful range; placement and encoding stay.
- **Placement:** every effect starts on the whole picture. The **Bands** switch scatters it in seeded bands instead and shows `hits`, `len` and the seed. Dragging the region's two handles shades the preview outside the band. **Re-roll** (the dice beside the seed) picks a new seed, which moves where the bands land; it is greyed out when nothing is random.
- **Collapse and Edit mode:** the double caret beside Jams folds every card shut or opens them all; otherwise one card is open at a time. The pencil (or holding a jam's or a group's header) shows every jam on one line, with the cards above out of the way and Jams pinned at the top; a held jam starts out selected (a green ring). Tap the circles to select more, then re-roll, duplicate or remove them together; the pencil beside a selected jam renames it (the effect's name stays in grey under yours); drag the grip on the right to reorder. Hold a row (or tap a check, at the top or the foot) to go back. With nothing selected, the dice re-rolls every jam.

### Blend and masks

Every jam has an **opacity**, and can have a **mask** that limits where it shows. A mask is made on a screen of its own and built from components:

- **Brush** strokes (paint and erase).
- A **loop** drawn by hand.
- **Linear** gradients and **ellipses** (hard-edged; feather fades them).
- **Rectangles** that resize, turn and move.
- **Pen** paths: tap out points, drag while placing one to curve the sides, tap the first to close. Points stay editable.
- **Letters:** words as the mask, so a jam shows inside them or around them.
- **Color ranges** picked from the photo, and **brightness ranges** that limit the mask to light or dark parts.

Each can grow or shrink, and **Refine** settles a rough outline onto the photo's own edges. Every mask is in **Masks** (the mask key beside the zoom), so any jam can use it, and a change shows on all of them.

Tap a component to make it active; an ellipse, linear or rectangle then shows handles on the photo, and the others show small pins to tap. Each component adds, subtracts or intersects, and has its own opacity and feather; long-press to select several and set them together. Copy, Cut and Paste move components between jams. **Paint in** shows the jam only inside the mask; **Paint out** everywhere else. The venetian mask switches a mask off and on without losing it: on the jam's header the whole mask, beside a component just that one. With the whole mask off every component shows off; switching the mask on brings each back as it was, and switching one component on turns the mask back on with just that one. The red overlay shows the mask (the apple hides it); the check, or Done in the top bar, ends editing. On a keyboard, B and E paint and erase, and `[` and `]` size the brush. Masks are saved as strokes and shapes, so they replay exactly at full resolution.

### Saved setlists

Setlists (the circling list in the top bar) are your own saved jams, kept by the server in `~/.config/glitchrx/setlists` (`--setlists DIR` moves them; before 0.4.0 the folder was `presets`, and it is renamed on first start), so your phone and computer share them. Use one to replace the jams, or add its jams to the current setlist: they stay together under the setlist's name and move as a block. Once you change one, the group shows Modified, with Revert and Update setlist. They are ordinary setlist files: `glitchrx --setlist ~/.config/glitchrx/presets/NAME.toml photo.jpg`.

### Viewing

- **Compare:** press and hold the photo (or the `\` key) to see the untouched original. While masking or pulling, the photo is for drawing, so hold the compare button in the top bar instead.
- **Zoom** with a pinch, ctrl + wheel or a trackpad pinch; double-tap, tap the magnifier or press Z for 100% and back. Hold the magnifier for a lens that stands on the photo and shows it at 100%: drag it where you like, and watch a slider through it. Zoomed in, drag (or scroll) to pan. Once the view holds still, what is on screen is cut from the full-resolution render, so it is sharp and exactly the export; then the parts around it are made in the background, so a pan shows them sharp at once.
- **Crop** with the button beside the zoom: free, or at the photo's own shape, 1:1, 4:5 or 16:9, turned with the portrait and landscape switch. **Crop the: Photo | Result** decides when it happens; a new crop starts on Result. *Photo* crops first and glitches what is left, so the glitch is made for the crop (and changes with it). *Result* glitches the whole photo and then crops, so you frame the glitch you already have without changing it. Masks and pulls stay on the same part of the photo either way. The crop screen also has **Straighten** and **Perspective**, by sliders or by drawing lines along what should be upright or level.
- **Canvas,** a tab on the crop screen, puts the finished picture on paper: a border in any color, at a size in inches or centimeters, with a ratio to pick or the frame's sides to pull. Lock the size and the export is made for that print, never enlarged. Text and shapes go over or under the photo, and one list shows them with those that are in the photo: drag one out of the photo to keep it clean, or into it for the jams to change.
- **Work size** (Full, 4K, 2K, 1K) runs the jams on a smaller copy: the glitch texture gets coarser and everything is faster. Export writes that size, or enlarges it back to the photo's size with hard pixel edges.
- **Undo and redo** with the buttons, or Ctrl+Z and Ctrl+Shift+Z. History holds setlists, not images, so it costs almost nothing.

While you change things, the preview runs the setlist on a copy of the photo shrunk to your screen, so even a 26 MP photo answers quickly. That copy is close to the export but not identical, because pixel-level texture cannot shrink with the picture; once you stop for a moment the preview settles to an exact render, which is exactly what Export gives. The status bar says which you are looking at. A live preview that takes over 3 seconds stops with a "too heavy to preview live" notice; export still works.

### Export

- **Name** at the top: one name for every way of saving. It suggests the next free name (`photo-glitch`, `photo-glitch-1`, ...) until you type your own.
- **Format.** The first time, you choose what Export saves: a picture, or a [project](#projects), which keeps the original and every jam to open again later. Export opens on that format from then on, on every device; another one picked there is for that time only. Change it in Settings, Save as.
- **Pictures:** TIFF, PNG, JPEG (with quality), WebP (quality, or lossless), AVIF (quality and speed; slow) or DNG (for Lightroom or darktable). Lossy formats smooth fine glitch texture a little.
- **Size:** full size, for the web, or a 4x6, 5x7, 8x10 or any other print with its dpi. The picture fits inside it; nothing is cropped or enlarged.
- **Download** to this device. On a phone, the floppy disk at the top of the photo then opens the share sheet (Save Image, Save to Files, AirDrop); the trash can discards it. Browsers offer the share sheet only over HTTPS, so on a plain `http://` address the floppy disk opens the picture full screen instead: press and hold it to save it to Photos, or tap Download file.
- While it renders, the bar at the top of the photo counts the jams ("Jam 3 of 7"), then encodes; the X cancels, and nothing is saved.
- **Save next to original** puts it beside the photo in the library, under the name you typed, adding `-1`, `-2` if that is taken.
- **Save As** into any folder in the server user's home folder. **New folder** makes one on the spot.
- **Also save the setlist beside it** writes the jams as a small `.setlist.toml` next to a picture, so you can continue later.

Nothing is ever written over, except a project you opened and chose to save over, after a confirmation.

### Settings

The gear: light, dark or system appearance; the **library folder** (what Open browses) and the **export folder** (where Save As starts), picked from the server user's home folder, and the format Export saves as; kept in `~/.config/glitchrx/config.toml` for every device.

## Pull: moving pixels by hand

**pull** is a jam you draw instead of set: drag on the photo and the pixels under your finger come along, as Photoshop's Liquify does. Like any jam it switches on and off, takes a mask and an opacity, and moves in the stack. Adding one starts pulling straight away.

Its card has two tools, **Draw** and **Pins**. Tapping one starts pulling with it, and while the photo is taking your strokes that tool turns green; the check (**Done**) in the top bar stops. One finger draws, two fingers zoom and pan.

- **Draw:** drag to pull. Strokes belong to **brushes**: your first stroke starts one and selects it, and the strokes after it join it, with its size and strength, until you tap **New**. Each stroke has a small marker where it ends; tap one to select its brush, and Size and Strength then change all of its strokes together. The **Markers** switch hides them.
- **Pins:** a grid lies over the photo (its spacing, and dots, lines or nothing, are settings). Drag a grid point to pick it up and put it down elsewhere; the picture stretches smoothly around it. Drag a pin again to move it further or change its direction, or back home to remove it. The selected pin is green and larger, and Size changes it alone.
- **Order:** whatever you do last goes on top. A stroke drawn after moving pins goes over them, and a pin you drag again comes to the top.
- **Delete this brush** or **Delete this pin** appears while one is selected. Each stroke or move is one undo.
- **Sampling:** `pixels` (the default) moves whole pixels with hard edges; `smooth` blends between them.
- On a keyboard, `[` and `]` size the selection (or the next stroke), Delete removes it, and Enter or Esc finish.

Strokes are saved in the setlist as positions on the photo, so they replay exactly at full resolution and stay put when you crop.

## Projects

A project (`.glrx`, said "glerks") is to glitchRx what a `.psd` is to Photoshop: the original photo, every jam and a preview in one file, to open again on any device and carry on. Choose **Project (.glrx)** as the format in Export; open one with **Open .glrx** in Open, or from the library, where projects show their preview.

- It is an ordinary zip file: anyone can unzip it and find the photo, the setlist and a JPEG preview.
- The photo's **location is removed** as it goes in (the GPS data, as a phone does when sharing), unless **Include location** is on in Export; camera, date, orientation and color profile stay. The image data itself is untouched, so the setlist replays to the same bytes.
- A project you opened from the library can be saved over (after a confirmation) or saved as a new one. Save As onto an existing project's name offers to update it. Photos are never written over. A picture exported from a project takes the project's name.
- From the command line: `glitchrx edit.glrx out.png` renders a project with its own jams, and `--project` writes one beside a picture.

## Command line

```
glitchrx --echo photo.jpg                       # writes photo-glitch.tif
glitchrx --echo photo.jpg                       # again: photo-glitch-1.tif
glitchrx --echo photo.jpg out.png               # explicit output; its extension sets the format
glitchrx --echo --format jpeg photo.jpg         # photo-glitch.jpg
glitchrx --echo --format webp --quality 85 photo.jpg   # smaller files; --lossless keeps every pixel
glitchrx --echo --format avif --avif-speed 8 photo.jpg # smallest; slow to encode
glitchrx --echo delay=0.33rows,decay=0.6 --reverb photo.jpg
glitchrx --echo --encoding ulaw photo.jpg       # read the pixels as mu-law audio
glitchrx --shift by=0.5rows,phase=2,hits=12 photo.jpg
glitchrx --pixelsort low=0.3 photo.jpg          # melt the bright areas into streaks
glitchrx --echo opacity=0.5 photo.jpg           # blend the jam at half strength
glitchrx --levels black=20,white=230 --hsl saturation=-40 photo.jpg   # photo adjustments
glitchrx --curves blue_points=0:20/128:150/255:235 photo.jpg
glitchrx --shift --crop 0.1,0,0.8,1 photo.jpg   # crop first: X,Y,W,H as shares of the photo
glitchrx --shift --crop 0.1,0,0.8,1 --crop-result photo.jpg   # glitch the whole photo, then crop
glitchrx --shift --straighten -2.5 --perspective 20,0 photo.jpg   # level it and stand it up first
glitchrx --pixelsort --work-size 1024 photo.jpg # run on a 1024 px copy: coarser, faster
glitchrx --shift --work-size 1024 --scale-back photo.jpg   # ...enlarged back, hard pixel edges
glitchrx --levels --depth 8 scan.tif              # a 16-bit TIFF or PNG stays 16-bit unless told otherwise
glitchrx --setlist moody.toml photo.jpg          # replay a saved setlist (a pull is drawn in the GUI and replayed this way)
glitchrx --setlist moody.toml --project photo.jpg   # also write photo-glitch.glrx
glitchrx edit.glrx out.png                      # render a project with its own jams
glitchrx --stutter --batch *.jpg                # every file, automatic names
glitchrx --info photo.jpg                       # format, size, orientation, color profile
glitchrx --list                                 # every effect and parameter
```

Effects run in the order you give them, and each takes optional `key=value` parameters. Every run prints the output name, its size and the seed:

```
photo-glitch.tif  (6240 x 4160, tiff, seed 81723)
```

Re-run with `--seed` to reproduce a result you liked. `--save-setlist` keeps the whole chain in a small TOML file, and `--setlist` replays it later. `glitchrx --help` lists every option.

The output is TIFF by default: uncompressed RGB, ready for masking in Photoshop. A 16-bit TIFF or PNG keeps its 16 bits per channel through the photo adjustments and into TIFF and PNG outputs (the glitches look the same either way); JPEG, WebP and AVIF are 8-bit. The color profile of the original is written into every output, so colors match. AVIF is the exception: it can only mark sRGB and Display P3 (most phone photos are one of the two), and warns when it drops another profile. The same input, setlist, seed and settings give the same file every time, on every machine.

**Raw photos.** A RAF, CR2 or DNG is developed from its sensor data at full size and 16 bits, as shot, by photoRx's shared crate `rx-raw`, then glitched like any 16-bit photo. A setlist's `[develop]` table (from photoRx) changes how it is developed. `-o NAME.dng` writes a DNG: a raw that nothing changes as a raw DNG of its sensor data, anything else as a 16-bit linear DNG of the picture. A DNG keeps the camera, lens and date, and the location only with `--include-location`.

## Encodings

Audacity's Import Raw Data dialog asks how to read the bytes as samples. That choice changes the look more than any effect parameter, so it is a setting here too: `--encoding` for the whole chain, or `encoding=` on one effect (in the GUI, above the jams, or in a jam's Samples section).

| Encoding | Look |
| --- | --- |
| `u8` (default) | Clean ghosts; colors rotate through the channels |
| `s8` | Like `u8`, but highlights clip and invert |
| `s16le`, `s16be` | Ghosts under heavy rainbow grain; byte order changes the palette |
| `s24le`, `s24be` | One sample per pixel; posterized two-tone fields |
| `ulaw`, `alaw` | Posterized neon blocks with hard edges |

`--channels 2` reads the bytes as stereo, as Audacity did when you imported stereo: alternate samples are left and right, and each side is processed on its own. `--channels 3` does the same with three channels; with `u8` those are exactly red, green and blue, so filters that blend neighboring samples (`wahwah`, `reverb`) keep the colors instead of turning them grey.

**Endianness.** In Audacity you chose little or big endian when importing raw data. That only matters when one sample is two or more bytes: it decides whether the first byte of each pair is the loud (high) or the quiet (low) part. With `s16le` the green and blue bytes of a pixel tend to be the loud parts; with `s16be` it flips. Neither is wrong; they are different palettes.

### Sizes

Every pixel is three bytes (R, G, B), and rows follow each other, so a distance in the data is a distance in the picture. Sizes take units: `rows` (`0.33rows` is a third of the width, sideways; `6rows` is six rows down), `px`, `%` of the image (which runs top to bottom, so `40%:60%` is the middle band), or plain bytes.

A distance of whole pixels keeps colors. `phase=1` or `phase=2` adds one or two bytes, which shifts red into green into blue: the color fringes of databent images.

### Effects

| Effect | Audacity counterpart | What it does |
| --- | --- | --- |
| `echo` | Echo | Fading repeats that feed back on themselves |
| `delay` | Delay | A fixed number of crisp repeats |
| `reverb` | Reverb | A haze of overlapping ghosts (Freeverb) |
| `amplify` | Amplify | Gain in dB, with clipping |
| `invert` | Invert | Flips samples; close to a negative with `u8`. Or `mode=` one of seven color inversions: negative, linear, value, hue, saturation, lightness, solarize |
| `bitcrush` | (plug-ins) | Fewer levels per sample: banding |
| `backwards` | Reverse | Mirrors stretches of the picture |
| `shift` | cut and paste | Slides bands sideways |
| `shuffle` | cut and paste | Swaps blocks around |
| `noise` | Generate Noise | Mixes in white, pink or brown noise: grain, seeded |
| `tone` | Generate Tone | Mixes in a sine, triangle, saw or square wave: even stripes |
| `stutter` | Repeat | Repeats a strip down the picture |
| `phaser` | Phaser | Combed, wavy bands from swept all-pass filters |
| `wahwah` | Wahwah | A swept resonant filter: pulsing smears and ringing fringes |
| `tremolo` | Tremolo | A wave on the volume: bands of washed-out contrast, soft or hard-edged |
| `ringmod` | (plug-ins) | Multiplies by a carrier wave: stripes where the picture flips to its negative |
| `flanger` | (plug-ins) | A swept delay of a few samples, fed back: shimmering color fringes |
| `chorus` | (plug-ins) | Several wavering delayed copies: a soft, doubled, swimming picture |
| `distort` | Distortion | Hard clip, soft saturation, or folding highlights into bands |
| `compressor` | Compressor | Turns long shadows and highlights down: smeared contrast along the rows |
| `limiter` | Limiter | Holds the shadows and highlights under a limit and lifts everything below it |
| `vocoder` | Vocoder | One picture's texture carried by another's shapes: the photo with a second picture, or a sound |
| `speed` | Change Speed | Squeezes or stretches parts of the picture: shears |
| `pixelsort` | (pixel effect) | Sorts runs of pixels by brightness, hue or saturation: streaks down or across the picture |
| `pull` | (pixel effect) | Drags pixels along with your finger, and moves grid points as pins ([Pull](#pull-moving-pixels-by-hand)) |
| `lighting` | (adjustment) | Highlights, shadows, white and black point, as photoRx's |
| `levels` | (adjustment) | Black point, white point and midtone gamma, for RGB and for each channel (`red_black`, ...) |
| `curves` | (adjustment) | Tone curves through up to 16 points, `points=0:0/64:52/192:204/255:255` for RGB and `red_points` to `blue_points` for each channel; the GUI has a curve editor |
| `hsl` | (adjustment) | Hue turn, saturation and lightness, for every color (`hue`, `saturation`, `lightness`) and for each of six (`reds_hue`, `blues_saturation`, ...) |
| `balance` | (adjustment) | Tints the shadows, midtones and highlights, each its own way (`shadows_blue`, `highlights_red`, ...), keeping brightness |
| `channelmixer` | (adjustment) | Makes each color channel out of all three (`red_green`, `blue_red`, ...); **Keep grays** leaves gray gray |

`pixelsort`, `pull` and the adjustments are not audio: they work on whole pixels, so the encoding and channels do not apply. Adjustments are ordinary jams, so masks and opacity limit them like any other. Every jam also takes `opacity` (0 to 1), which blends its result over the picture it received. Where an effect lands is set by `region`, `hits` and `len`, shared by every audio and data effect.

The table shows the main ones. All 50, with every parameter, are in `docs/effects.md`, which is generated from the code, and in `glitchrx --list`.

## Setlists

A setlist is the whole description of a glitch: the jams, their settings and seeds, the crop and work size, masks and pulls, in a short TOML file you can read and edit by hand. The same setlist on the same photo always gives the same bytes. The GUI saves them beside exports and as saved setlists; the command line writes them with `--save-setlist` and replays them with `--setlist`.

```toml
format = "glitchrx-setlist"
version = 8
encoding = "u8"
channels = 1

[[jam]]
effect = "echo"
effect_version = 1
seed = 81723
delay = "0.33rows"
decay = 0.5
```

Before 0.4.0 setlists were called recipes and jams steps; files with `[[step]]` and the old flags (`--recipe`, `--save-recipe`, `--presets`) still work.

Every newer version opens older setlists and projects unchanged (and with the same picture). An older version refuses a newer setlist rather than quietly give a different result. Version 1 setlists, from an early design that glitched JPEG data, replay only at the git tag `archive/jpeg-bytes`.

## Running it on a server or for a phone

```
glitchrx serve                                   # http://127.0.0.1:2323, this machine only
glitchrx serve --root ~/Pictures                 # browse this folder, whatever Settings says
glitchrx serve --host 0.0.0.0 --token --root ~/Pictures   # from a phone over LAN or WireGuard
```

- `--host 0.0.0.0` listens on every network interface and prints a URL for each address.
- **Use `--token`** whenever anything but this computer can reach it: there are no accounts, so anyone who can reach the port can use the server, and through it read and write in the server user's home folder. `--token` adds a generated secret to the printed URL; open that URL once per browser and a cookie keeps you signed in. To keep the same token across restarts, set your own in the `GLITCHRX_TOKEN` environment variable or a file (`--token-file FILE`); it is then printed as `?token=...` and stays out of logs. `--token=SECRET` also works, but other users on the machine can see it with `ps`. A browser without the cookie gets a sign-in page where you can paste it.
- **Reach it over your own network or a VPN** such as WireGuard. Do not forward the port to the internet; `docs/hosting.md` covers sharing it with friends safely.
- **Folders:** `--root` fixes the folder Open browses. The folder pickers in Settings and Save As only reach folders inside the home folder of the user running the server.
- **On a phone, add it to the home screen** (Safari: Share, then Add to Home Screen). It opens full screen with its own icon, like an app; it may ask for the token once, since it keeps its own cookies.
- The server keeps the four most recently used photos in memory; give it about 2 GB for large photos.

`docs/hosting.md` has a worked example of running it as a service in a Linux container, with your photo library mounted, and updating it with `git pull`.

## Desktop app

The same GUI in a native window, for working on one computer. It runs its own copy of the server on port 2323, on this computer only unless **Open to other devices** is on in Settings, with a token it keeps between launches, so everything behaves as in the browser, except that **Open** and **Export** use the system's file dialogs, and double-clicking a project opens it. There is one window: started again, the running app opens the file and comes forward.

Linux (needs `webkit2gtk-4.1`; on Arch: `pacman -S webkit2gtk-4.1`):

```
scripts/install-desktop.sh            # or: just install-desktop
scripts/install-desktop.sh --remove   # or: just uninstall-desktop
```

This builds the app and installs it for your user only: `~/.local/bin/glitchrx-desktop`, a launcher entry, icons and the project file type under `~/.local/share`.

macOS (Apple Silicon), after the requirements above and Tauri's CLI (`cargo install tauri-cli --version "^2" --locked`):

```
just mac-app
```

This builds `glitchrx.app` (drag it into Applications) and a zip of it to send to another Mac. An app you built yourself opens as is; one that arrived from elsewhere is quarantined by macOS until you allow it once. `docs/macos.md` has the details, including Gatekeeper and signing. Keep running is Linux-only for now.

## How it works

1. **Decode** the photo to a *raster*: R, G, B for each pixel, row after row, exactly what an uncompressed TIFF stores. A sideways phone photo is turned upright first, so rows are the rows you see.
2. **Bend.** Each audio or data effect reads a stretch of those bytes as audio samples in its encoding, processes them in floating point the way Audacity would, and clips the result back to bytes. Clipping is where the bright, saturated colors come from. Pixel effects and adjustments work on whole pixels instead; a pull builds a displacement map from its strokes that says, for every pixel, where to read from.
3. **Encode** the raster as TIFF, PNG, JPEG, WebP or AVIF, with the original color profile.

The raster always keeps its length, so the image keeps its dimensions. The math uses only basic floating-point operations, which give identical results on every machine, and randomness comes from the seed alone, so a setlist reproduces the same bytes everywhere.

**Earlier: JPEG byte glitching.** Until SPEC v0.3, glitchRx glitched the *compressed* data inside a JPEG. That gives flat color bands, not the databent look, and was retired. It is kept at the git tag `archive/jpeg-bytes`.

## Safety rules

- **Your original is never written,** even with `--force`, and also through symlinks and hard links.
- **Existing files are never overwritten** unless you pass `--force` (or confirm in the GUI). The one exception is a project you choose to save over.
- **Output names continue a sequence:** `-glitch`, `-glitch-1`, `-glitch-2`. Bending `photo-glitch-1.tif` produces the next free `photo-glitch-N.tif`, not `photo-glitch-1-glitch.tif`. The numbers are shared across formats.
- **Exit codes** of the command line: 0 success, 1 runtime error, 2 bad command line, 3 refused (for safety), 4 unsupported file (not a JPEG, PNG, TIFF, raw or project).

## Privacy

- **The log stays on your machine.** It says what the server did, how long it took and why anything failed, with file names, but never the access token or a photo's contents.
  - With Keep running, read it with `journalctl --user -u glitchrx`; `glitchrx serve` prints it in the terminal.
  - The desktop app keeps the last 7 days in `~/.local/state/glitchrx` (macOS: `~/Library/Logs/glitchRx`), as plain text only you can open. Delete the files whenever you like.
  - `GLITCHRX_LOG=warn` logs only problems, `GLITCHRX_LOG=debug` more, and `GLITCHRX_LOG=off` nothing.
- glitchRx makes **no outgoing network connections**, ever. `glitchrx serve` only answers the browsers that connect to it.
- Every font, script and icon of the GUI is built into the program (Young Serif, Outfit and Courier Prime), and a Content-Security-Policy stops the page from loading anything from elsewhere. No analytics, no tracking.
- **Exports carry the camera, not the place.** A JPEG, PNG, TIFF or DNG gets the camera, lens, date and exposure, in a small EXIF block written fresh (no camera serial, no maker notes). Where the photo was taken goes in only with **Include location** in Export (off by default; `--include-location` on the command line). WebP and AVIF carry no metadata yet. The color profile is kept.
- **Projects** keep the photo's metadata except its location, which is removed unless Include location is on.
- Photos opened from a phone live in the server's memory only, unless you save them.
- Test images in this repository are generated procedurally. Personal sample photos belong in `samples/`, which git ignores.

## Development

```
just check        # fmt, clippy (warnings denied), all tests, cargo audit if installed; or scripts/check.sh
just web          # install web deps and build the GUI into web/dist
just web-check    # svelte-check and vitest (also part of `just check` once web deps exist)
just web-dev      # GUI with hot reload on :5173, proxying /api to `glitchrx serve` on :2323
just fixtures     # regenerate tests/fixtures (procedural, CC0)
just sheets       # parameter-sweep contact sheets into out/sheets
```

Layout:

- `crates/glitchrx-core`: the engine (decoding, effects, masks, pull, recipes, projects)
- `crates/glitchrx-cli`: the `glitchrx` command
- `crates/glitchrx-serve`: the web server behind `glitchrx serve`
- `crates/glitchrx-desktop`: the desktop app (Tauri), which embeds that server
- `web/`: the Svelte GUI, embedded into the program at build time
- `tools/`: fixture generator, contact sheets
- `docs/`: effect reference, roadmap, hosting, macOS build, decision records, README images
- `site/`: the website, docs and gallery (Astro)

The website ([glitchrx.app](https://glitchrx.app)) is built from `site/`; see `site/README.md`.

`SPEC.md` describes how everything behaves (its history, the decision log and build plans, is in `docs/archive/`); `VOCAB.md` defines the terms. Plans and ideas are in `docs/roadmap.md`.

## License

GPL-3.0-or-later. See `LICENSE`.

Raw photos are read through photoRx's `rx-raw` (GPL-3.0-or-later) and rawler, the decoder behind dnglab (LGPL-2.1, which GPL-3.0 allows). Every other dependency is under a permissive license (Apache-2.0, MIT, BSD, Zlib, Unicode-3.0). To list them: `cargo tree -e normal --prefix none -f "{p} {l}" | sort -u`.
