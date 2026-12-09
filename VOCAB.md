# Vocabulary

Shared terms for glitcharaxia, so we can name things precisely. Grouped by topic, alphabetical within each group. It grows as the project does.

**The app's words and the code's** (Phil, 2026-11-27). People see Phil's words; the code keeps its original names, so this is the map:

| In the app | In the code | Before 0.4.0 |
| --- | --- | --- |
| jam | `Step`, `steps` | step |
| setlist | `Recipe`, `recipe` | recipe |
| saved setlist, Setlists sheet | `Presets`, `/api/presets` | preset, Presets |
| setlist group | preset group (`groups.ts`) | preset group |

## Pixel engine (SPEC v0.3)

- **A-law / U-law.** Two telephone audio encodings that squeeze a 16-bit sample into one byte along a curve. Reading pixel bytes this way and back gives posterized, neon color blocks.
- **Channel phase.** How many extra bytes (0, 1 or 2) a delay adds beyond whole pixels. Phase 0 keeps a ghost's colors; 1 or 2 rotates red into green into blue.
- **Channels (mono / stereo / RGB).** With 2 or 3 channels, samples alternate between them, and effects treat each channel separately, as Audacity does. With `u8` and 3 channels, the channels are exactly red, green and blue ("RGB" in the GUI).
- **Clipping.** Clamping samples to the encoding's range after an effect. It loses information, which is why effects can no longer be reversed exactly, and it gives the bright, saturated look.
- **Filter, cutoff, rolloff** (D-71). A filter keeps detail on one side of its **cutoff** and removes the rest: low-pass keeps broad shapes, high-pass keeps fine detail and edges, band-pass keeps one scale, a notch removes one. Here the cutoff is a **size** (a period in px, rows or %), not a frequency in Hz, since a picture has no sample rate. **Rolloff** is how sharply it cuts past the cutoff, in dB per octave (6 is gentle, 48 is a cliff that rings).
- **Shelf** (D-71). A filter that boosts or cuts everything below (low shelf) or above (high shelf) a corner, leaving the rest alone; Bass and Treble is a pair of them.
- **Biquad.** The two-pole, two-zero filter section most audio filters are built from, five numbers per section; steeper filters chain several. Wahwah already uses one.
- **Databending.** Opening a file as the wrong kind of data (here: an image as audio), editing it with that kind of tool, and opening it as an image again.
- **Encoding (sample encoding).** How bytes are read as audio samples: `u8`, `s8`, `s16le`, `s16be`, `s24le`, `s24be`, `ulaw`, `alaw`. The choice from Audacity's Import Raw Data dialog.
- **Effect palette.** The GUI's grid of effect buttons; one tap adds a jam. Each effect has an icon picked for feel rather than literally (a mountain for echo, a drum for stutter). Grouped into **audio** effects (behave like their Audacity namesakes: echo, delay, reverb, amplify, stutter), **data** effects (treat the bytes as data: invert, bitcrush, backwards, shift, shuffle) and **pixel** effects (whole pixels in two dimensions: pixelsort). The server reports each effect's group. Since 0.4.0 it is no longer a grid: desktops have the **effect rail** (D-87) and phones the **add tab** (D-86).
- **Add tab** (`EdgeTab.svelte`, D-86). On phones, the green edge tab that adding a jam starts from. **Tucked away**, a **sliver** of it shows with a **chevron**; pulled out, its plus opens the **groups column** (the Type column), and picking a group sends out its **effects row** from that button (until 2026-12-03 an **effects column**). The cards' right margin, which grows as the tab comes out, is its **room**.
- **touch-action** (CSS). Tells the browser which touch gestures it may handle itself (scroll, pinch, double-tap zoom) when a touch starts on an element. `none` keeps them all for the page's script, as the curve editor's point handles do; `manipulation` allows scrolling and pinching but not double-tap zoom, as the rest of the curve box does (D-88).
- **pointercancel.** The event a browser sends when it takes over a touch, say to scroll: the page's script will hear no more of that press. The curve editor reads it as "not a tap" (D-88).
- **Long press / hold.** Keeping a finger down without moving, here about half a second. In the curve editor it marks a point, as a hold selects in iOS lists.
- **:focus-visible** (CSS). True for an element focused in a way the user should see, by keyboard or a screen reader, and false for a tap or click. The add tab stays out under such focus (D-90).
- **Save viewer** (`SaveViewer.svelte`, D-92). On a phone over plain HTTP, the full-screen view of a finished export: press and hold to save it to Photos, or Download file.
- **Secure context.** A page served over HTTPS (or from localhost). Browsers keep some features to secure contexts, among them the share sheet (Web Share), so on `http://192.168...` a phone gets the save viewer instead.
- **Effect rail** (`EffectRail.svelte`, D-87). On desktops, the slim column of effect groups at the window's right edge. A group opens its **menu** beside it: each effect's name and what it does. A **tool rail** in general is such a column of tools along a window's edge, as in Photoshop or Figma.
- **Portal.** Moving a component's markup to another place in the page (here `<body>`) while the component still lives where it was written. The add tab uses one because the jam panel clips what it holds.
- **Sticky hover.** iOS Safari keeps a tapped element in the CSS `:hover` state until the next tap elsewhere. The GUI applies hover styles only under `@media (hover: hover)` so tapped buttons never stay highlighted.
- **Exact preview, approximate preview.** An exact preview is bent at full resolution and then shrunk, so it is exactly the export. While you change things the GUI shows an approximate (scaled) preview, then settles to an exact one 600 ms after the last change; the status bar says which is showing. Pixel-level texture is why they differ: a 1 px pattern is a bigger share of a small picture. (Effects flagged `exact_preview`, the phaser and pixelsort, were the first to settle this way.)
- **Export bar.** The glass pill at the top of the photo during an export (D-85): the jam count and a **progress line**, then encoding, with an X to cancel; on a phone, the finished file's floppy disk and trash can. An **indeterminate** progress line slides because there is no telling how long (encoding); a **determinate** one fills.
- **Export id (job).** The name the page gives one export so it can ask the server how far along it is (**polling**: asking again every quarter second, rather than the server pushing updates) or cancel it. Server side in `jobs.rs`. A cancelled request answers **499**, nginx's "client closed request".
- **Color mode.** One of invert's `mode` settings other than `samples` (D-84): negative, linear, value, hue, saturation, lightness, solarize. Color modes treat the picture as colors, not audio, so the encoding does not apply. Terms they bring: **linear light** (brightness as light energy; sRGB bytes store it on a curve, so 128 is about 22% of the light), **HSV value** (a pixel's largest channel), **CIELAB** (a color space built to match how we see lightness; L is lightness, a and b the color) and **solarize** (inverting only the values past a threshold, after the darkroom accident).
- **Filter vs edit.** The two kinds of effect. **Filters** (echo, delay, reverb, amplify, invert, bitcrush, phaser, wahwah, distort) turn bytes into samples, process them, and clip them back. **Edits** (backwards, shift, shuffle, stutter) only move whole samples, like cut and paste. `speed` resamples, so it is in between.
- **Fit / resize.** `fit` picks the largest size inside a box that keeps the aspect ratio; `resize` shrinks to an exact size. They differ because fitting twice can round differently (480x320 into 200x200 is 200x133, but into 200x133 is 199x133).
- **Frame.** One sample for every channel: `encoding width x channels` bytes. Windows start and end on whole frames, so samples line up with the start of the raster. For pixel effects a frame is one pixel (3 bytes).
- **Freeverb.** A classic open reverb design (damped feedback combs plus allpass filters) that Audacity's Reverb is based on.
- **LFO.** Low-frequency oscillator: a slow wave that sweeps a filter, as in phaser and wahwah. Here its period is a picture size (`4rows`), not Hz, and it updates the filter every 16 samples.
- **Raster.** The decoded image as raw bytes: R, G, B for each pixel, row after row, top to bottom. What an uncompressed TIFF stores, and what every effect now edits.
- **Full-resolution mapping (Units).** How a preview stays faithful: every size and position is worked out at full resolution first, then mapped into the smaller raster, with whole rows scaled by height, the rest of a row by width, and the 0-2 byte channel phase kept.
- **Preview budget / too heavy.** A live preview that runs over 3 s (an exact one, 30 s) stops, and the GUI says it is too heavy to preview live instead of showing an error. Export has no limit.
- **Region band.** The shading drawn on the preview while a region's handles are dragged: the band of rows where hits may land.
- **Scaled preview.** Running the jams on a screen-sized copy of the raster, with sizes mapped to match, so previews are fast. Close to the export, not identical: long feedback tails drift, because a delay that wraps past a row moves its ghost down by one row, and one preview row stands for several full rows.
- **Units (rows, px, %).** Sizes in a setlist: `rows` (a fractional row is that share of the width), `px`, `%` of the image (top to bottom) or plain bytes.

## JPEG anatomy

Background, mostly from the archived JPEG byte engine (`archive/jpeg-bytes`). JPEG is still read and written as a file format.

- **EXIF orientation.** A tag saying how a camera photo must be turned to display upright (values 1-8). The decoder applies it, so effects see upright rows.
- **ICC profile.** The color profile embedded in a photo. It is carried from input to output so colors match in Photoshop.

- **Byte stuffing.** Inside scan data, a real `0xFF` byte is always written as `FF 00`, so it cannot be mistaken for a marker. "De-stuffing" removes the `00`s. "Re-stuffing" puts them back.
- **DC drift.** Each block's average brightness (its DC value) is stored as a difference from the previous block. Corrupt one, and every later block in that component is shifted. This causes the color and brightness bands that run to the end of the image.
- **EOI.** End Of Image marker, `FF D9`. A decoder stops reading here.
- **Entropy-coded data / scan data.** The compressed image itself, made of Huffman-coded bits that follow an SOS marker. This is the only part the effects touch.
- **Entropy run.** A stretch of scan data between two markers (for example between an SOS and an RST). The payload is all runs, de-stuffed and joined together.
- **Fill bytes.** Extra `FF` bytes allowed just before a marker. They are kept as structure.
- **Header / structure.** Everything that is not scan data: markers, tables, metadata, thumbnails. The tool copies it byte for byte (the "header-safe" rule).
- **Huffman desync.** Huffman codes have variable lengths. After one corrupted bit, the decoder reads every following code from the wrong position until something resynchronizes it. This is the main source of smeared, shifted glitches.
- **Marker.** A two-byte signal starting with `FF` that labels the next part of the file (`FF D8` start, `FF DA` scan, `FF D9` end, and so on).
- **MCU.** Minimum Coded Unit, the 8x8 or 16x16 pixel tile that JPEG encodes one at a time, left to right and top to bottom. An **MCU row** is one horizontal strip of them.
- **Progressive JPEG.** A JPEG stored as several scans that refine the image in passes. A **baseline** JPEG has a single scan.
- **Restart interval.** How often restart markers appear, counted in MCUs or MCU rows. The `DRI` header segment stores it. In glitchrx it sets the **band height**: how far one glitch can spread down the image before the decoder recovers.
- **Lossless transform.** Rewriting a JPEG by moving its DCT coefficients into a new file, without decoding to pixels and re-compressing. Adding restart markers this way changes the bytes but not the image.
- **RST marker.** Restart marker, `FF D0` to `FF D7`. It appears every N MCUs when the encoder enables a restart interval, and lets a decoder recover from damage. That makes glitches more contained.
- **SOS.** Start Of Scan marker, `FF DA`. The scan data follows its short header.
- **Subsampling.** Storing color (chroma) at lower resolution than brightness. Written as 4:2:0 (half width and half height), 4:2:2 (half width) or 4:4:4 (full).
- **EXIF block, IFD.** EXIF is the camera's metadata, laid out as a small TIFF: each **IFD** (image file directory) is a list of 12-byte entries (tag, type, count, value or where it is). IFD0 holds the make and model and points to the **EXIF IFD** (exposure, date, lens) and the **GPS IFD** (the location). glitchRx writes a fresh one into exports rather than copying the camera's (`exif.rs`, D-109).
- **Camera info.** What an export carries from the original: make, model, lens, capture date, ISO, aperture, shutter, focal length (D-109). Never the serial or the maker notes (a maker's private block whose offsets break when copied).
- **Include location.** The Export sheet's switch (and `--include-location`) that lets the GPS position go out with an export or stay in a project; off by default. The same switch, name and default in photoRx (its D-87). "Geotag" and "GPS data" mean the same thing.
- **Thumbnail (EXIF).** A small, complete JPEG embedded in the metadata of camera and phone photos. Left untouched.
- **Trailing data.** Bytes after the main image's EOI, such as phone gain maps (Ultra HDR) or extra MPF pictures. Left untouched.

## Project concepts

- **Backwards.** The effect that reverses the order of samples inside each window, like playing audio in reverse (Audacity's Reverse). The name dates from when `--reverse` meant undo.
- **Chain.** Several effects applied in order. On the CLI, the order of the effect flags is the chain order.
- **Contact sheet.** A grid image showing one effect at a range of parameter values, side by side. Used to tune defaults.
- **Effect.** One operation, such as echo or shuffle. Most follow one of Audacity's and work on the raster's raw bytes as samples. **Pixel effects** (pixelsort) work on whole pixels as colors, in rows and columns, instead.
- **Adjustment.** A photo tool rather than a glitch (levels, curves, hsl, balance), in the effect group `adjust`. Adjustments are ordinary jams, so masks, opacity and placement apply.
- **Levels.** Black point (input values at or below it become black), white point, and **gamma**, which bends the midtones lighter (above 1) or darker.
- **Histogram.** How many pixels have each value, 0 to 255, drawn as a mountain range behind a curve: the picture as it reaches the jam.
- **Curve.** A tone curve: points `IN:OUT` mapping input values to output values, joined by a **monotone cubic**, a smooth curve that never overshoots between its points (Fritsch-Carlson).
- **Color range.** One family of colors on the color wheel (reds, yellows, greens, cyans, blues, magentas) that an hsl jam can be limited to, alone or several together (tapped on as color dots); neighboring ranges fade into each other, and greys belong to none.
- **Color balance.** Tinting one tone range (shadows, midtones or highlights) towards red or cyan, green or magenta, blue or yellow; with luminosity kept, only the color changes.
- **Pixel sorting.** Reordering pixels along a column or row by a key (brightness, hue, saturation). The classic version (Kim Asendorf's ASDF sort) only sorts **runs**: stretches of pixels whose brightness lies inside a band (`low` to `high`). Pixels outside the band stay put and break the runs, which is why shadows keep the picture recognisable while bright areas melt into streaks.
- **Luma (Rec. 709).** Perceived brightness from R, G and B: 0.2126 R + 0.7152 G + 0.0722 B. Pixelsort uses it scaled to integers, so its comparisons are exact everywhere.
- **Golden test.** A test that checks the output's hash matches a stored value. It proves that the same input, setlist and seed always give the same bytes.
- **Hit.** One window where an effect is applied. `hits=3` means three windows at seeded random places inside the region.
- **Mask.** Where a jam's result shows: 1 shows it, 0 keeps the picture as the jam received it, in between blends. Like a Photoshop layer mask, but stored in the setlist as **mask operations** (brushes, gradients, brightness ranges), not as an image, so it is exact at any size. Each jam has its own.
- **Mask operation (op), mask component.** One part of a mask: a **brush** (its strokes, each with points, size and hardness; an **erase** stroke takes back that brush's own paint and nothing else), a **linear** gradient (full at `from`, faded out at `to`), a **radial** circle (center `from`, edge through `to`; hard-edged, so the mask's feather is what fades it), a **rect** (rectangle: center, size, angle), a **path** (a closed pen outline; see Pen path), or a **brightness** range (pixels whose brightness lies between `low` and `high`, with a `soft` edge). Each combines with the mask so far by **add** (toward 1), **subtract** (toward 0; a subtracting brush cuts into everything before it) or **intersect** (keep only where both are; a limit). The GUI calls them components (or parts) and keeps intersections last. A component can be switched **off** (kept, but drawn as if absent).
- **Active component.** The one mask component being edited in the GUI, outlined in green in the list. Its handles show on the photo, and the photo's gestures act on it.
- **Selected components.** The active component plus any added by a long press (shift, cmd or ctrl click on a desktop), all outlined. Opacity and feather changes, Copy and Cut act on every selected one.
- **Mask clipboard.** Copy or Cut takes mask components; Paste adds copies to any jam's mask (positions are fractions of the picture, so they land in the same place). Cut then Paste moves them between jams.
- **New photo choice.** What opening another photo does with the jams already in the stack: ask, keep them, or start fresh (undoable). Set per device, in Settings.
- **Pen path, corner, smooth point.** A mask component drawn with the pen tool: points joined into a closed outline. A corner is just a position; a smooth point also has a handle that bends the side after it, and the mirror of that handle bends the side before, so the outline runs through it without a kink. While drawing (placing), taps add points and tapping the first closes it.
- **Work size, canvas.** The canvas is the picture the jams run on: the photo, cropped (see Crop), then shrunk so its longer side is the work size (or kept at full size). Pixel-level effects look coarser on a smaller canvas. **Scale back** enlarges the result to the photo's size by repeating pixels (**nearest neighbor**), so edges stay hard.
- **Source (of a setlist).** The file name of the photo a setlist was made on, recorded when it is saved, so opening that photo again can offer to **continue from** it. Information only.
- **Crop.** The part of the photo kept, before the jams run; stored as shares of the photo (`[crop]` in a setlist). Not a jam, since jams never change the size. Masks are shares of the whole photo, so a crop leaves them where they are; the core's **frame** moves them onto the cropped canvas to render.
- **Crop the result** (Photo | Result in the crop editor; `crop_result` in a setlist). The crop frames the finished picture instead of the photo: the jams run on the whole photo and the frame is cut from the result, so the glitch inside it does not change (D-69).
- **Edit mode.** The jam list as one line per jam, for selecting several and dragging them into order. Turned on and off by **holding** a jam: a press that stays put for about half a second (moving cancels it).
- **Peek** (D-108). Holding a setting's name to see the picture with that setting at its default, without changing anything; letting go shows the value again. Other apps call this a momentary preview or A/B compare; holding the photo to see the original is the same idea for the whole setlist.
- **Download link.** A finished export the server holds for a few minutes at an unguessable address, so the browser downloads it as an ordinary file with its real name.
- **Jam name.** The effect's name, with a number when the stack holds more than one of it (`echo-0`, `echo-1`). The number stays with the jam when it moves. A jam can also have a name of its own (D-82; `name` in the file); then the effect's label, called the **effect label** in the code (`effectLabel`), shows beside it in grey. Changing it is **renaming** a jam.
- **Setlist group.** Jams that came in from a setlist, kept together in the stack under its name. It remembers the setlist's jams as added (its **base**), so it can show that it was **modified**, **revert** to them, or **update** the setlist with the edits.
- **Library folder, export folder.** Folders on the server, chosen in the GUI's Settings sheet and kept in `~/.config/glitchrx/config.toml`. The library is what Open browses (`--root` overrides it); the export folder is where Save As starts. Both must lie inside the server user's home folder.
- **Save As.** Exporting into a chosen folder under a chosen name. In the browser it writes on the server and asks before replacing (see Name clash); the desktop app uses the system's Save dialog.
- **Save over** (D-96). Writing the current jams over the file a photo was last saved to on the server, the same way (format, settings, setlist), from the card at the top of Export. Its counterpart is **Export As**: everything under the card, a new name or place. Editors call the pair Save and Save As.
- **Version skew.** Two parts of a system running different versions against each other: here, a page loaded from an older build, still open in a browser, talking to a server that has been updated. glitchRx guards it with a **build id** (D-95): each web build gets one, the page and the server compare theirs, and a mismatch stops saving until a reload.
- **Name clash** (Phil: "save over"). Saving onto a name that is already taken. The GUI asks (`TakenDialog.svelte`, D-93): **Replace** writes over the file, **Keep both** saves under the next free `-1`, `-2`, ..., **Cancel** saves nothing. The **export name** is the name a photo was last saved under, which Export suggests again; it lasts until the photo is closed or the server restarts. A **preflight check** (`check: true`) asks the server whether a name is free before rendering anything.
- **Lossy, lossless.** A lossless file decodes to exactly the pixels written (TIFF, PNG, lossless WebP). A lossy one (JPEG, WebP, AVIF) throws away detail the eye is said not to miss, which for glitch art includes single-pixel noise and hard stripes. **Quality** (1-100) sets how much is kept.
- **Exact area coverage.** How rectangles and pen paths are filled: each pixel gets the share of its area inside the outline, computed by adding up signed areas along each row (as font rasterizers do), so edges are anti-aliased with no extra samples.
- **Handle, pin.** A handle is a dot on the active shape (radial, linear, rectangle, pen point) that moves, resizes or turns it when dragged. A pin is the white dot that marks a shape that is not active; tapping it makes that one active. Both borrowed from Lightroom.
- **Paint in / paint out.** The mask's `invert` switch in the GUI. Paint in: the glitch shows only where you paint. Paint out: everywhere except where you paint.
- **Hardness vs feather.** Hardness is the edge of one brush stroke, or of a radial in a setlist file (1 crisp, 0 soft all the way in). Feather blurs one mask component's edges before it joins the mask, as a share of the picture's longer side; each component has its own, as it has its own opacity.
- **Mask overlay (rubylith).** The translucent red shown over the preview while painting, where the jam shows. Named after the red masking film of print shops. The server renders it, so it is exactly the mask that will be used. The apple on the part being edited hides and shows it (D-74); hiding it changes nothing in the render. Switching a mask or a part off (the venetian mask, D-75) changes the render but not the overlay, which always shows the mask as drawn.
- **Working line.** The short green segment gliding along the stage's top edge while glitchRx works on something you are waiting for. Nothing for 200 ms, then at least 400 ms, so it never flickers or blinks (D-100).
- **Stand-in, sharpen-in.** A stand-in is a quick picture shown while the real one is made (the thumbnail of a photo being opened); sharpen-in is the real one coming into focus over it.
- **Sheen.** The slow band of light across a thumbnail still being made.
- **Debounce vs minimum display time.** Waiting before showing a signal (200 ms) keeps quick work from flickering it; holding it once shown (400 ms) keeps it from blinking. Both together are what makes a loading signal feel calm.
- **Opening page (desktop).** The page bundled inside the desktop app that the window shows at once, while the server starts: glitchRx's icon assembling from its strips.
- **Place (folder picker).** A folder tree the picker may open: the server user's home, or one listed as `browse` in config.toml (D-101). Phil's "allowed folders".
- **Desktop key.** A second secret, kept in `~/.config/glitchrx/desktop-key` since 0.9.0 (made each launch before); the app's own window holds it as a cookie, so the server can tell the person at the computer from a phone that has only the token.
- **Keep running** (D-106). The desktop app's switch that hands its server to a **systemd user service** (`glitchrx.service`: a background program systemd starts for you at login, without root), so phones can use glitchRx with the window closed. The window then **joins** that server instead of starting its own. **Linger** (`loginctl enable-linger`) keeps user services running after you log out.
- **Open to other devices** (D-106). The desktop app's switch between listening on 127.0.0.1 (this computer only, **loopback**) and on 0.0.0.0 (every network address: the LAN, a VPN). Phil's "LAN mode".
- **In-process vs joined server.** The desktop app's server runs inside the app (in-process, on its tokio runtime) or is a separate program the window talks to (joined: Keep running's service).
- **Restart in place, exec.** `glitchrx serve --desktop` restarts by replacing its own program with a fresh copy (`exec`): same process id, so systemd sees nothing. The in-process server instead stops its task and binds again.
- **Cookie per port.** Browsers keep cookies per host, not per port, so the token's cookie is named `glitchrx_token_PORT`; two glitchRx servers on one computer (the app on 2323, a dev server on 7878) no longer sign each other out.
- **IPC (Tauri), capability.** Inter-process communication: how the page asks the app for something (a file dialog, Keep running). A capability lists exactly which calls pages from a given address may make; everything else is refused.
- **Session cookie vs persistent cookie.** A cookie without `Max-Age` or `Expires` lives until the browser (here, the app) closes; the token's cookie has a year's `Max-Age` and survives restarts.
- **Downloads folder (desktop).** Where the desktop app saves downloads itself, since its web view has no download bar (D-102). **Show in folder** asks the file manager, over D-Bus (the desktop's message bus), to open the folder with the file selected.
- **Resizer, splitter.** The grab strip on the jam panel's edge that sets its width (D-103). Phil's "manual slider" for the sidebar. In ARIA it is a focusable *separator* with a value.
- **Toolbox (on a jam card).** The folding section at the foot of a jam card that holds how and where the jam applies: its encoding and channels, its placement (bands, region, hits, length, seed) and its blend (opacity and mask). The fold came from photoRx 0.10.0's cards, where it holds only opacity and mask. Closed unless opened, open while its mask is edited, its heading green when anything inside differs from a new jam's (the seed aside). A pull's strokes stay outside it.
- **Opacity.** How much of a jam's result is blended over the picture it received, 0 to 1. A jam key like `encoding`, so `--echo opacity=0.5` works on the CLI. With a mask, the two multiply.
- **Strength slider (deferred).** A single 0-100 control per effect that would drive several of its parameters at once. Waiting for the tuning pass; opacity covers the simple case.
- **Re-roll vs shake.** Re-roll (dice) gives a jam a new seed, which moves where its hits land. Shake (shuffle arrows) gives it new random settings for its own parameters, leaving placement and encoding alone. Both write into the setlist, so results stay replayable.
- **Icon buttons for Done, Cancel, Save** (D-80). A check finishes, an X cancels, a floppy disk saves, everywhere in the app; the word stays as the button's tooltip and accessible name.
- **Jam.** One effect in the list, with its settings, seed, opacity and mask; "jamming" the picture (Phil's word, 2026-11-27). Called a **step** before 0.4.0 and still in the code (`Step`, `StepCard`, `[[step]]` in old files). Jams run top to bottom, each on what the one above made.
- **Setlist.** A TOML file listing the jams (`[[jam]]`), their parameters, seeds, opacities and masks, plus the setlist-wide encoding, channels, crop and work size; `format = "glitchrx-setlist"`. Replaying it on the same input gives the same output. Called a **recipe** before 0.4.0 and still in the code (`Recipe`, `recipe.rs`); old files (`glitcharaxia-recipe`, `[[step]]`, `.recipe.toml`) still load.
- **Saved setlist.** A setlist saved under a name on the server (`~/.config/glitchrx/setlists/NAME.toml`), shared by every device that uses the server; the Setlists sheet, behind the circling list in the top bar. Your own looks, not built-in ones. Use one to replace the jams, or add its jams to the current setlist. Called a **preset** before 0.4.0 and still in the code (`PresetsDialog`, `/api/presets`).
- **Region.** The part of the raster where hits may land, for example `40%:60%`. In the raster, percent of the data is percent of the image height, so that really is the middle band.
- **Bands.** A jam scattered in seeded windows (`hits` above 0) instead of covering its whole region; a switch in Placement. Every effect starts without them.
- **Full view.** The photo on the whole screen, with the bars hidden and the jam panel lowered to its grabber; a tap on the photo or a swipe down on the grabber.
- **Project file (`.glrx`).** A zip holding the original photo (without its location, unless Include location is on), the setlist and a preview, so an edit opens again on any device; like a `.psd` (SPEC 8.1, D-63).
- **Media type (MIME type).** The standard label for a kind of file, like `image/jpeg`. A `.glrx` says `application/vnd.glitchrx.project` in its first bytes; `vnd.` is the vendor tree, where a product registers its own types with IANA (D-78).
- **App id (bundle identifier).** A reverse domain name that names an app to the operating system: `app.glitchrx`, from glitchrx.app. Linux uses it for icons and file types, macOS for the bundle, its settings and its permissions; changing it later makes the app look new to the system.
- **Pull.** A jam made of strokes drawn on the photo, each dragging pixels along with the finger (SPEC 8.2, D-64). Its **displacement map** says, for every point of the output, where in the input to read. **Pull mode** is drawing those strokes on the preview: the top bar becomes an edit bar, and the jam's card holds the brush's size and strength. A **pin** is a point of a pull picked up from the **pin grid** and put down elsewhere; it can be picked up again, and dropping it back **home** (where it came from) removes it. Strokes and pins together are the jam's **marks**, kept in the order made (D-68). A **brush** is a group of strokes drawn with one size and strength, resized together; each stroke has a **marker** where it ends (the Markers switch hides them), and tapping one selects its brush. The **selected brush** or **selected pin** is what the card's sliders change; with none, they set the next one (**New**).
- **Photo toolbox.** The card at the top of the jam panel, beside the encoding's, with crop, zoom, an info button and the work size (D-62, D-70).
- **Remembered picture.** An exact result the browser keeps, keyed by the setlist that made it, so going back to that setlist (a jam switched off and on) shows it without rendering.
- **Midtone handle.** The grey handle of the levels editor; where it sits in the stretch between black and white sets `gamma`.
- **Upgrade.** How a jam saved with an older version of its effect is brought up to date when its only change was a moved default: the old value is written in, so the picture stays the same.
- **Set (parameter).** Any of a fixed list of words, joined by `+` (`reds+blues`), or `all`; shown as toggles, such as hsl's color dots.
- **Seed.** The number that drives a jam's randomness: where its hits land, and anything else the effect randomizes. The same seed always gives the same result on any machine, which is what makes setlists replay. Any whole number from 0 to 2^64 - 1; the dice picks one under a million so it is easy to type. No seed is stronger than another and neighbors are unrelated (41 and 42 differ as much as 41 and 900,000): think of it as a variation number. With `hits=0` nothing is random, so the dice is greyed out. In the GUI it sits at the end of Placement.
- **Target.** Choosing a byte region by image position, for example "rows 40-60%" (Phase 3). It is approximate, because damage bleeds downward.
- **Bottom sheet.** On a phone, the jam panel sits under the preview and can be pulled taller with its handle. A common mobile pattern.
- **Compare.** Pressing and holding the photo (or the `\` key) to see the untouched original in place of the glitch, as in Instagram. While masking, holding the photo paints, so the top bar has a compare button to hold instead.
- **Zoom, fit, 100%.** Fit shows the whole picture; 100% shows one photo pixel per device pixel (as in Lightroom). The magnifier in the photo toolbox, a double tap or Z switch between them; a pinch or ctrl + wheel goes anywhere up to 800%.
- **Patch.** The sharp part of a zoomed view: what is on screen, cut from the full-resolution render and laid over the enlarged preview once the view holds still. Always exact.
- **Full-resolution cache.** The server's two kept full-size rasters for the photo being worked on: the picture just before the jam being edited, and the last finished render. They make exact previews, pans and exports of what was just shown cheap.
- **Document (doc).** A photo open in `glitchrx serve`. The server keeps up to four, closing the least recently used.
- **Latest wins.** The preview scheduling rule: at most one render runs and one waits, and a new request replaces the waiting one. While a slider moves, the preview keeps up with the newest value instead of falling behind.
- **Preview.** The GUI's on-screen render: a scaled preview, bent on the server and sent as a JPEG. Exports are full resolution.
- **Render cache / jam cache.** What the server keeps per document so re-renders are fast: the screen-sized raster, and the raster after each jam. Changing jam 3 re-runs jams 3 onwards only.
- **Root (`--root`).** The one folder `glitchrx serve` may browse, open from and save into. Paths outside it are refused.
- **Jam switch.** The on/off box on a GUI jam. A switched-off jam stays in the stack but is left out of renders and setlists.
- **Desktop app.** `glitchrx-desktop`: the GUI in a native window (Tauri). It runs its own server on 127.0.0.1 and uses the system's Open and Save dialogs.
- **Tauri / web view.** Tauri is the framework behind the desktop app: a small native shell around the system's web engine (the web view; WebKitGTK on Linux, WebKit on macOS), instead of bundling a browser.
- **Native dialogs (`Dialogs`).** The system's file choosers. The server asks for them through the `Dialogs` trait, which only the desktop app supplies.
- **Token.** The shared secret of `glitchrx serve --token`. Opening the printed URL once stores it in a cookie; without it, a browser gets the sign-in page to paste it into. It comes from `--token=SECRET`, `--token-file`, the `GLITCHRX_TOKEN` environment variable, or is generated; only a generated one is printed in full.
- **Environment variable / EnvironmentFile.** A named value a program inherits from whatever starts it (`GLITCHRX_TOKEN=...`). systemd's `EnvironmentFile=` loads them from a file, which can be `chmod 600`; unlike command-line arguments, other users cannot read them with `ps`.
- **PWA (home-screen app).** The GUI added to a phone's home screen: it opens full screen with its own icon, from the web app manifest and iOS meta tags. Nothing is installed; it still talks to your server.
- **Share sheet.** The phone's system menu for sending a file somewhere (Save Image, Save to Files, AirDrop). Exports on touch devices go through it.
- **Window.** The bytes a single hit covers (`len`), a whole number of frames. Some parameters (`shuffle` block, `stutter` chunk) can be a percent of the window. Effects write only inside their windows.

## Archived: JPEG byte engine

Terms from Phase 1 and 2a, when effects edited the compressed data inside a JPEG (tag `archive/jpeg-bytes`).

- **Bake.** Decoding the glitched JPEG and saving the result as a clean PNG, since viewers rendered a broken JPEG differently. Every output is a normal image now.
- **Band.** The strip a glitch damaged, from the hit down to the next restart marker, set by `--restart`.
- **Decode status.** The decoder's verdict on a glitched JPEG: `clean`, `recovered`, `partial` or `failed`.
- **Invert / reverse / undo hint.** Running an effect's math backwards to recover the exact input, and the printed command that did it. Clipping makes this impossible in the pixel engine.
- **Mode: safe / raw.** Whether effects saw de-stuffed bytes (safe) or the bytes as stored, forged markers included (raw).
- **Payload.** The de-stuffed scan data of the main image, the buffer byte effects edited.
- **Prepared input.** The input losslessly rewritten with restart markers before glitching.

## Math and audio terms

- **All-pass filter.** A filter that keeps every frequency's loudness but delays some more than others. Mixed with the dry signal, a chain of them cancels some frequencies: the phaser's notches.
- **Biquad.** A two-pole, two-zero filter, the standard building block of equalizers; the wahwah is one, set as a resonant low-pass.
- **Box blur (three passes).** Averaging each value with its neighbors in a square window. Done three times in a row it closely approximates a Gaussian blur, at a cost that does not grow with the radius (a running sum). Used to feather masks.
- **Smoothstep.** The curve 3t^2 - 2t^3: a fade from 0 to 1 that starts and ends flat, so a soft brush edge shows no ring.
- **Comb filter.** An echo fed back into itself at a fixed delay. Several in series make a cheap reverb.
- **Waveshaping / fold.** Passing each sample through a fixed curve (`distort`). Hard clipping flattens at full scale, soft clipping rounds off before it, and folding reflects anything past full scale back in, so highlights turn into stacked bands.
- **Resampling.** Reading a signal at a different rate, interpolating between samples (`speed`).
- **Endianness.** The order in which a multi-byte number is stored. Big endian puts the most significant byte first; little endian puts it last. It only matters for 16- and 24-bit encodings, where it decides which color byte is the loud part.
- **Feed-forward vs feedback.** A feed-forward echo adds delayed copies of the *input*. A feedback echo adds delayed copies of its own *output*, so the echoes repeat and decay.
- **Basic IEEE operations.** `+ - * /` and square root on floating-point numbers are exactly specified, so they give identical bits on every machine; library functions like `exp` and `sin` are not. Effects use only the former (`dsp.rs` has its own `exp`).
- **Modular (wraparound) arithmetic.** Byte values wrap at 256, so 250 + 10 = 4. The archived engine used it to make effects exactly reversible.
- **Tremolo.** A wave on the volume: the gain swells and dips at a steady rate (`tremolo`). Not vibrato, which wavers the pitch.
- **Ring modulation.** Multiplying a signal by another wave, the **carrier**. Where the carrier goes negative the signal flips sign, which in a picture is its negative (`ringmod`).
- **Flanger.** Mixing in a copy delayed by a few samples while the delay sweeps back and forth: the moving comb of notches gives the "jet plane" whoosh in audio, color fringes in a picture.
- **Chorus.** Several copies at longer, slowly wavering delays (the **voices**), mixed in without feedback: one singer made to sound like a few.
- **Fractional delay / linear interpolation.** Reading a delay line between two samples, weighting them by how close the read falls to each. Lets a swept delay glide instead of jumping a sample at a time.
- **White, pink and brown noise.** White noise has every frequency equally loud: each sample independent. Pink falls 3 dB per octave (each octave equally loud), brown 6 dB: neighboring samples lean together more and more, so the grain coarsens into blotches and drifts. Named by analogy with light.
- **Generator.** An effect that makes a signal rather than changing one (Audacity's Generate menu): `noise`, `tone`.
- **Picker group.** Where an effect appears in the palette (Audio, Modulation, Data, Filters, Pixel, Adjust). Usually the core's group, which also decides whether an effect reads samples or whole pixels; a few appear elsewhere for display only (D-89).
- **Q8.** A fixed-point number scaled by 256, used by the archived engine to keep math integer-only.

## The FFT and spectral effects (0.5.0)

- **Frequency.** How fast a signal changes. In a picture read as sound, low frequencies are broad, gradual changes along a row (soft bands of color); high frequencies are fine detail and edges.
- **Time domain vs frequency domain.** The same signal seen two ways: as samples one after another (time domain, how glitchRx stores pixels), or as how much of each frequency it holds (frequency domain). Most effects so far work in the time domain; the spectral ones work in the other.
- **Fourier transform (DFT).** The math that turns a stretch of samples into the frequencies it is made of, and back (the inverse). Done plainly it costs N x N steps for N samples.
- **FFT (fast Fourier transform).** A way to compute the same transform in about N x log N steps, by splitting it in halves again and again. For 4096 samples that is about 50,000 steps instead of 16 million. glitchRx writes its own so the result is identical on every machine.
- **Radix-2 and butterflies.** The common FFT: it needs a power-of-two size (1024, 2048, 4096...), and its basic step, combining two values into two, is drawn as a butterfly.
- **Twiddle factors.** The fixed sine and cosine values an FFT multiplies by. Computed once per size with glitchRx's own sine and kept (the FFT's **plan**).
- **Spectrum, bins, magnitude and phase.** The FFT's output is the spectrum: one **bin** per frequency band. Each bin holds a **magnitude** (how much of that frequency) and a **phase** (where its wave starts). EQ changes magnitudes; Paulstretch randomizes phases.
- **Bit reversal.** The in-place FFT first shuffles its input so that index 6 (binary 110) swaps with index 3 (011): each index's bits read backwards. The butterflies then work on neighbors, pairs, quads and so on up to the whole (**decimation in time**).
- **Radix-4.** An FFT whose basic step combines four values instead of two: fewer multiplies, more code. Not used; changing the FFT now would change every spectral effect's bytes.
- **Real FFT.** Samples are plain numbers (real), not pairs (complex), so half the spectrum mirrors the other half; a real FFT skips the mirror and runs about twice as fast.
- **STFT (short-time Fourier transform).** Cutting a long signal into short overlapping **frames** and transforming each, so an effect can change over the length of a picture. The **window size** is the frame length; the **hop** is how far the next frame starts.
- **Window function (Hann window).** A smooth bump each frame is multiplied by, so its ends fade to zero and the cuts between frames do not click (or, in a picture, show seams).
- **Mirroring (edge handling).** Frames reach past a window's ends; there the samples are read mirrored back into the window (... 2 1 0 | 0 1 2 ...), so the effect sees no sudden silence and the edges show no dark seam.
- **Overlap-add.** Putting the frames back: each transformed frame is added into the output where it came from, overlapping its neighbors.
- **Matched preview.** glitchRx's name for making a smaller live preview filter the way the full-size export does: shapes shrink with the picture, but in Mono and Stereo the R, G, B alternation repeats every 3 samples at any size, so each frequency is split into the two parts and only the shapes part is scaled.
- **Equalizer (EQ).** A filter that raises or lowers chosen frequencies. A **graphic EQ** or **filter curve** lets you draw the gain against frequency; **dB** (decibels) measure the gain on a log scale: +6 dB is about twice as strong, -6 dB about half.
- **Pitch shifting vs time stretching.** Pitch shifting moves every frequency up or down while keeping the length; time stretching changes the length while keeping the pitch. Either can be built from the other plus resampling.
- **WSOLA (time-domain stretching).** Cutting a signal into overlapping pieces and fitting them back together at another spacing, choosing each cut where the pieces match best. Audacity's default for Change Pitch and Change Tempo (the SoundTouch library); its seams are part of the look.
- **Phase vocoder.** Stretching or pitch-shifting in the frequency domain, with an STFT, by advancing each bin's phase at a new rate. Smoother than WSOLA, with a phasey smear.
- **Paulstretch.** Extreme time stretching by Paul Nasca: each frame keeps its magnitudes and gets random phases, which turns any sound (or picture) into slow, smooth washes.
- **Tempo.** How fast a recording plays through its material while the pitch stays put. In a picture: how much of the stream a window runs through, with detail kept its size (Change Tempo). Speed changes both at once.
- **Sliding stretch.** Tempo and pitch that change gradually over a selection, from a start value to an end value (Audacity's Sliding Stretch, glitchRx's `slide`). The settings are **ramped** or **interpolated** between the ends.
- **Noise reduction and noise profile.** Removing steady background noise (hiss, hum). Audacity first learns a **noise profile**, the level of each frequency in a stretch of noise alone; glitchRx learns it from the window itself.
- **Noise floor.** The level the background noise sits at, below which nothing is worth keeping. glitchRx's Noise Reduction takes each frequency's median level across the window as its floor.
- **Spectral gate.** A noise reduction that, frame by frame, turns down each frequency that is not clearly above the noise floor (the gate **closes** on it) and leaves the rest alone (the gate is **open**). **Sensitivity** is how far above the floor counts as clearly; **reduction** is how far a closed frequency is turned down.
- **Residue.** What a noise reduction took out, kept on its own: in audio, the hiss; in a picture, the grain without the shapes.
- **Minimum statistics.** Finding noise in a recording that has no noise-only part, by watching each frequency's quietest moments. glitchRx's floor is a cousin of it: the median rather than a low mark.
- **Histogram (for a median).** Counting values into buckets, then walking the buckets to the middle count: a median without sorting, and the counts add up the same in any order, so cores can share the work exactly.
- **Frequency shifter (Bode shifter).** Adds the same amount to every frequency, where a pitch shifter multiplies them all by the same ratio. Harmonics, the multiples of a tone that make it sound like one note, stop being multiples: the sound turns metallic, inharmonic. glitchRx's `freqshift`.
- **Inharmonic.** Frequencies that are not whole multiples of one base frequency: bells and metal plates, rather than strings and voices.
- **Sideband.** The new frequencies that appear beside a tone when it is modulated; a frequency shifter keeps one side only (**single sideband**), which is why everything moves one way.
- **Spectral leakage.** A frame's window spreads each frequency into its neighbors: a flat color, windowed, lands in bins 0 and 1. Effects that move bins keep that share of bin 1 with the average.
- **Modulated delay.** A delay whose length changes as it runs: by a steady wave in a flanger or chorus, by the signal itself in glitchRx's `drag` (**self-modulation**).
- **Box average (moving average).** The plain average of a fixed stretch around each point, slid along one step at a time by adding the value coming in and taking off the one going out.
- **Spectral freeze.** Holding one moment's spectrum (its magnitudes) and playing it on: in audio a sustained chord from a single instant; in glitchRx one spot's texture spread over the window.
- **Cross-synthesis.** Making one sound from two: the magnitudes (tone color) of one with the phases (timing) of the other. A **vocoder** is the best-known kind. glitchRx's `crossrow` crosses the picture with itself, rows apart.
- **Phase quantization.** Rounding phases to a few angles, as bit crushing rounds levels. Tried as `phasecrush` and dropped (too quiet).
- **Karplus-Strong.** The 1983 plucked-string algorithm: a delay line as long as the string, fed back through a gentle average, so a burst rings and mellows like a plucked string. glitchRx's `pluck`.
- **Comb filter and resonance.** A delay fed back into itself reinforces everything that repeats at the delay's length, like teeth of a comb in the spectrum; the system **resonates** at that length. Tuned to one row, a picture resonates down its rows.
- **Feedback and decay.** Feedback sends output back into the input; how much survives each trip round is the decay (glitchRx's `ring`).
- **Range (minimum and maximum).** The values a setting allows, which set its slider's ends. Phil's "truncate the slider" is lowering the maximum (narrowing the range).
- **Dry/wet (mix).** In audio, how much of the effected ("wet") signal plays against the original ("dry"). In glitchRx a step's **opacity** does this for every effect; a few Audacity effects keep their own `mix`, which blends samples before they are written (it differs from opacity in 16- and 24-bit encodings and where results clip).
- **Segmented control (tabs) vs dropdown (select menu).** The row of buttons the GUI shows for a short list of choices, and the pop-up menu it falls back to for a long one.
- **Picker groups vs effect groups.** The groups in the add menu (Audio, Modulation, Data, EQ, Filters, Tempo, Spectral, Pixel, Photo) are display only; each effect also has a group on the server (audio, data, filter, pixel, adjust) that decides how it reads the picture. Photo is the server's "adjust".
- **Display-only change.** A change to how something is shown, with no effect on results, recipes or saved projects.

## 16-bit pictures (0.6.0)

- **Bit depth.** How many bits each color channel of a pixel has: 8 (256 levels, what glitchRx uses today) or 16 (65,536 levels, what Lightroom, Photoshop and scanners often write in TIFFs). Phil's "16-bit pictures" means 16 bits per channel, 48 per pixel; "48-bit color" is the same thing counted per pixel.
- **Banding (posterization).** Visible steps in a smooth gradient, such as a sky, when too few levels are left after several edits. More bits mean more levels to spare.
- **Promote, reduce.** Widening an 8-bit value to 16 bits (v x 257, so 255 becomes 65,535 exactly) and narrowing a 16-bit one to 8 (rounded, v x 255 / 65,535). Also called up-converting and down-converting, or quantizing for the narrowing.
- **8-bit view.** The picture rounded to 8 bits per channel for the glitch steps to work on, so they look exactly as they do at 8 bits. After a glitch step, only the channels it changed take its 8-bit values (x 257); the others keep their 16 bits.
- **Depth.** A setlist's bit depth, `depth = 16` in the file (absent for 8). In the app it follows the photo; on the command line `--depth`.
- **Picture (in the code).** `Picture`: a render at either depth, `Picture::Eight(Raster)` or `Picture::Sixteen(Raster16)`. A `View` (in the server) is the same, borrowed.
- **Fallback.** A photo step with no 16-bit form of its own (pull and invert's other color modes, for now) runs on the 8-bit view, like a glitch: correct, but without the extra precision.
- **Trait.** Rust's word for a set of methods several types share: `Sample` is implemented by `u8` and `u16`, so code written once with `S: Sample` works for both. A *sealed* trait is one only its own crate can implement.
- **Property test.** A test that checks a rule over many inputs rather than one example: here, that every glitch at 16 bits, rounded, equals its 8-bit result.
- **Sample type, generic.** `Raster<S>`: one raster type written once for any sample type `S` (`u8` or `u16`), rather than two copies of the code. A *default type parameter* (`S = u8`) keeps plain `Raster` meaning the 8-bit one, so code written before still compiles.
- **Source-compatible.** A change after which code that used the library compiles unchanged, even if the library's own types changed shape. Adding a field to a struct breaks it for anyone who builds that struct as a literal (photoRx builds `Units` and `EncodeSettings` that way).
- **Endianness (byte order).** Which byte of a 16-bit number comes first: little-endian (low byte first, as `s16le`, x86 and ARM) or big-endian (high first, as PNG stores 16-bit samples). Native means whatever the machine uses.
- **Linear DNG.** A DNG holding finished RGB pixels rather than a sensor's mosaic, with the brightness curve taken off (*linear*: values proportional to light). Its photometric interpretation tag says `LinearRaw`. Raw editors treat it as a raw file.

## Raw photos and DNG (0.7.0)

- **Raw (camera raw).** The file a camera writes with its sensor's own data, before it is made into a picture: Fujifilm's RAF, Canon's CR2, Adobe's DNG. Phil's "raws", ".rafs", ".cr2s".
- **Developing.** Turning a raw into a picture: demosaicing, white balance, the camera's colors to sRGB, a tone curve. In glitchRx it is done by photoRx's crate, `rx-raw`.
- **Demosaicing.** A sensor sees one color per pixel through a pattern of filters (the *mosaic*, or CFA, color filter array); demosaicing fills in the other two. *Bayer* is the common 2x2 pattern (the Canon 6D); *X-Trans* is Fujifilm's 6x6 one (the X100V), demosaiced with Markesteijn's method.
- **As shot.** A raw developed with the camera's own white balance and no changes. A setlist leaves the `[develop]` table out for it.
- **`[develop]` table.** A setlist's raw settings (rx-raw's `Develop`): `temperature` and `tint` (white balance), `exposure` in stops, `highlights`, `shadows`, and the `version` of the developing; since photoRx 0.10.0 also `whites` and `blacks` (white point, black point), a `curve`, `rebuild_highlights`, `noise`, `color_noise`, `sharpen`, `dehaze`, `vibrance` and `saturation`. Written by photoRx's Raw toolbox; glitchRx keeps and honors it, with no controls of its own (D-98, D-99).
- **Version 2 of the developing.** photoRx 0.10.0's: Highlights and Shadows run -100 to 100, plus brighter and minus darker. Version 1's Highlights ran the other way (up pulled the bright tones down), so a version 1 table is *upgraded* when read: the sign changes and the picture stays the same.
- **Recovery (highlight recovery).** Pulling bright tones back down so detail in them shows again; in version 2, minus Highlights.
- **Vibrance vs saturation.** Saturation moves every color alike; vibrance mostly the muted ones, sparing strong colors and skin.
- **Dehaze.** Estimates how much haze lies over each part of a photo and takes it away (minus adds it). Based on the *dark channel*: in clear air most patches have some pixel near black in one channel, so a lifted floor means haze.
- **Raw DNG vs linear DNG.** A *raw DNG* keeps the sensor's mosaic, so another app still develops it (a converted RAF or CR2). A *linear DNG* holds finished RGB pixels with the brightness curve taken off (see Linear DNG above). glitchRx writes a raw DNG for a raw nothing changes, a linear DNG for everything else.
- **rx-raw.** The shared crate in photoRx's workspace that reads RAF, CR2 and DNG (through rawler, the library behind dnglab), develops them, and writes DNG. glitchRx pins it at a photoRx tag, as photoRx pins glitchrx-core.
- **Cargo feature.** An optional part of a crate, switched on when it is built. glitchrx-core's `raw` feature brings in rx-raw; photoRx builds glitchrx-core without it, since it has rx-raw already.
- **Embedded preview.** The JPEG a camera stores inside a raw, made with its own look (on the X100V, the film simulation). The file browser's thumbnails of raws are these; the picture you edit is developed from the sensor data, so it looks different.
- **Write time vs capture time.** A file's `DateTime` (when it was written) and `DateTimeOriginal` (when the photo was taken). glitchRx blanks the first in DNGs it converts, so the same raw gives the same file; the second stays.

## Speed (0.4.2 phase 3)

- **Benchmark.** A program that times the same work on the same input every run, so results compare across versions and machines. glitchRx's is `crates/glitchrx-core/tests/speed.rs`, an ignored test (it takes minutes, so the gate skips it).
- **Baseline.** The numbers measured before any change, recorded so later results can be compared with them (SPEC section 10).
- **Median of three.** The middle of three timed runs: one slow run (another program waking up) does not skew it the way an average would.
- **Profiler / flame graph.** A profiler samples where a running program is, thousands of times a second; a flame graph draws the result as stacked bars, each function as wide as its share of the time. `perf` is Linux's profiler.
- **Hot loop.** The innermost loop where the time goes: in glitchRx, the per-sample or per-pixel code. A small saving there is multiplied by 24 million.
- **Lookup table.** Values computed once and then read instead of recomputed. Exact when the table holds the very same computation, so the bytes cannot change: the plan for the oscillators, whose wave repeats every period.
- **Newton's method.** Finding a root (here a cube root) by repeated refinement: each step roughly doubles the correct digits. Invert's lightness mode runs 12 steps, three times a pixel.
- **Embarrassingly parallel.** Work that splits into independent pieces with nothing shared, like the rows of an adjustment or a mask: easy to spread over cores. Its opposite here is a **serial dependency**: a mono audio effect's samples each depend on the one before, so one stream stays on one core.
- **Thread pool / rayon.** A set of worker threads, one per core, kept running and handed pieces of work. rayon is Rust's standard library for it: `par_chunks_mut` splits a buffer into pieces for the pool. (Phil's "multithreading".)
- **Data parallelism.** Doing the same work on many pieces of data at once, one piece per core: the pixels of an adjustment, the rows of a mask. Opposite: **task parallelism**, different jobs at once.
- **Branch misprediction.** The processor guesses which way an `if` goes before it knows; on noisy data it guesses wrong often, and each wrong guess costs about 15 cycles. Why a rounding with fewer instructions but two `if`s was no faster.
- **LRU (least recently used).** A cache that throws out what was used longest ago when it is full. The kept masks and the earlier framings work this way.
- **Framing.** The work size and crop together: what decides the canvas the jams run on. glitchRx keeps the renders of the last three framings.
- **Bisection (bisecting).** Finding which commit caused a change by testing commits between a good one and a bad one, halving the range each time. `git bisect` automates it; here it pinned a slowdown on the first threading commit.
- **Inlining.** The compiler copying a small function's body into its caller, saving the call. It decides per build; adding code elsewhere can change its choice and so the speed of an untouched loop.
- **Codegen units.** The pieces a crate is split into so it compiles in parallel; a function is only inlined within its piece. Release builds use 16 by default.
- **Regression.** Something that got worse after a change: here, a few serial effects 5 to 22% slower.
- **Scaling (with cores).** How much faster work gets with more cores. Work split by pixels scales almost in proportion; a serial stream does not scale at all. A curve of time against cores shows both.
- **Worktree.** A second checkout of the same repository in another folder (`git worktree add`), so an old commit can be built beside the current one.

- **Timing log.** `GLITCHRX_TIMINGS=1` makes the server print one line per render: its size, how many jams came from the cache, and each jam's time.

## Tools and stack

- **axum.** The Rust web server library behind `glitchrx serve` (Phase 2).
- **Cargo workspace.** One repository holding several Rust crates that build together.
- **clippy / rustfmt.** Rust's linter and formatter. Both are part of the gate.
- **Crate.** A Rust package. Ours are `glitchrx-core` (the engine) and `glitchrx-cli` (the `glitchrx` command), plus tools.
- **Gate.** `just check` (or `scripts/check.sh`): format check, lint, tests. It must pass before work is called done.
- **insta.** A snapshot-testing library. It stores expected outputs (here, hashes) in files next to the tests.
- **just.** A small command runner, like `make` but simpler. The recipes live in `justfile`.
- **libjpeg-turbo / TurboJPEG.** The JPEG library used by browsers and most viewers. TurboJPEG is its simple API. It is our JPEG decoder and encoder.
- **WebP, libwebp.** Google's image format, lossy or lossless, and its reference library, built into glitchrx from source.
- **AVIF, rav1e, ravif.** An image format built on the AV1 video codec; rav1e is a pure-Rust AV1 encoder and ravif wraps it for still images. Slow, and its **speed** setting (1-10) trades encoding time for file size. It stores color as codes (primaries, transfer), not as an ICC profile.
- **Display P3.** The wider color space of Apple devices and most recent phones. Photos from them carry a Display P3 profile.
- **png / tiff crates.** Pure-Rust PNG and TIFF readers and writers.
- **proptest.** Property-based testing: it throws hundreds of random inputs at a rule (such as "an effect writes only inside its windows") and shrinks any failure to the smallest example.
- **Svelte.** The frontend framework for the web GUI (Phase 2). It compiles to small plain JavaScript.
- **Tauri.** A toolkit for wrapping a web UI in a native desktop window (optional, Phase 2e).
- **AUR, PKGBUILD, makepkg.** The Arch User Repository holds build recipes (PKGBUILDs) that `makepkg` turns into Arch packages. glitchRx's builds two from one recipe: `glitchrx` and `glitchrx-desktop`. **LTO** (link-time optimization), which makepkg turns on by default, is switched off (`options=(!lto)`) because it breaks linking Rust with C.
- **GitHub Actions, CI, workflow.** GitHub's machines run `check.yml` (the gate) on every push and `release.yml` (build and publish) on every version tag: continuous integration.
- **rust-toolchain.toml.** Pins the Rust version (1.91.0) so rustup, here and in CI, checks with the same clippy; a newer one's lints arrive when chosen.
- **Content-Security-Policy (CSP).** A response header telling the browser where a page may load things from. `glitchrx serve` allows only itself, which enforces "no external requests" in the browser.
- **Embedding.** Building the compiled web GUI into the `glitchrx` binary (`build.rs` + `include_bytes!`), so it runs with nothing on disk.
- **Lucide.** The open-source icon set used in the GUI. Where it lacks an "off" icon (apple-off, venetian-mask-off), `Slashed.svelte` strikes one through.
- **Icon toggle (toggle button).** A button that keeps a state, shown by its look (filled or struck through) and announced with `aria-pressed`. The venetian mask and the apple are icon toggles; the iOS-style pill is a **switch**. Reach for an icon toggle when a badge that shows a state can also change it.
- **Segmented control (tabs).** A row of joined buttons, one chosen: Paint in / Paint out, Add / Subtract / Intersect. Better than a dropdown for a few short options, since all of them show at once.
- **Stretched link.** A CSS technique: a button's `::after` covers its whole row, so the row is one big target, while the other controls in the row sit above it (`z-index`). Used where a row needs to be tappable but also holds buttons, since HTML does not allow a button inside a button.
- **Affordance.** A visible hint of how something is used: the chevron at the screen edge says "pull from here". **Discoverability** is how readily people find a feature without being told; hiding a control trades some of it for space.
- **Camera Control.** Apple's name for the sapphire button on the side of the iPhone 16 and later (Phil: "the iPhone side camera button"). A light press brings up an on-screen **overlay** on the edge beside it, an edge tab, the shape Phil wants for the effect palette's button (0.4.0 mock-up).
- **Edge tab.** A control flush with a screen edge whose ends curve out to meet it in an S (a **reverse curve**; its hollow half is also called an inverse fillet), so it looks grown out of the edge. CSS `border-radius` only rounds corners outwards, so the shape is an SVG path.
- **Scroll fade (edge fade, fade-out mask).** A soft gradient at the end of a scrolling strip where more content waits, a cue that it scrolls; drawn here with a CSS `mask-image`, shown only on the sides that have more.
- **Edge swipe.** A drag that starts at a screen edge. Safari on iPhone keeps some for itself (back from the left edge, forward from the right), so a control there should be grabbed a little in from the edge, and should also work with a tap.
- **Scrim.** The dimming layer behind an open sheet, drawer or menu; tapping it closes what is open.
- **Scroll spy.** A page's navigation marking the section you have scrolled to, worked out from the scroll position as you go. On the site's front page, the bar's Gallery, Docs or Host it is underlined by one (Phil: "while active or in view"). **`aria-current`** is the attribute that tells a screen reader a link is the current page, as Docs is on a docs page.
- **Spring animation.** Motion driven by a simulated spring (stiffness and damping) instead of a fixed duration and curve: it can overshoot a little and settle, and when interrupted it carries on from where it is. CSS can approximate one with a `linear()` easing; Svelte has `Spring` in `svelte/motion`.
- **svelte-check / vitest.** The frontend's type checker and unit-test runner. Both are part of the gate once web dependencies are installed.
- **tokio.** The async runtime under axum.
- **Vite.** The frontend build tool: it compiles the Svelte app into `web/dist` and runs the hot-reload dev server.
- **WireGuard.** The VPN Phil uses to reach the home network. `glitchrx serve` is reached through it.
- **Decompression bomb.** A small file that decodes into something enormous: a picture's header can claim 65,000 pixels a side while its data, mostly blank, compresses to a few megabytes. Defused by checking the claimed size before decoding (D-90).
- **DNS rebinding.** A trick in which a web page's own domain is made to resolve to an address on your machine or network, so the browser lets that page talk to a local server as if it were its own. A server's defenses: requiring a token (glitchRx), or refusing requests whose `Host` is not one it expects.
- **Secure (cookie flag).** Tells the browser to send a cookie only over HTTPS. glitchRx cannot set it on the plain-HTTP LAN; it matters once the page is served over HTTPS.
- **Astro.** The framework the docs and showcase site (`site/`) is built with. It turns Markdown and components into plain HTML files at build time (a **static site generator**), so the site needs no server program, just files.
- **Content collection.** An Astro folder of entries with a checked shape, such as the gallery: one Markdown file per picture whose front matter (the `---` block at the top) gives its title, alt text and order.
- **Filmstrip** (site gallery). The row of small frames beside a photo: the original, then each version. Press and hold the picture to peek at the original.
- **Inverted text** (`mix-blend-mode: difference`). White text that subtracts itself from whatever is behind it, so over a pink picture it shows green, and over the page it shows dark or light. The site's big titles use it.
- **Badge (shield).** The small two-part labels at the top of a README ("version | 0.4.0", "license | GPL-3.0"). Ours are images from shields.io: **static** ones spell out their text in the URL; **dynamic** ones read the repository on GitHub (the latest tag, the license), so they show "repo not found" until it is public. Projects with CI usually add a build-status badge; glitchRx has no CI yet, so it has none.
- **Email routing (Cloudflare).** Forwarding mail sent to an address on your own domain (`beta@glitchrx.app`) to an inbox you already have, with no mail server of your own. The public address never reveals the inbox behind it.
- **Hero image.** The large picture at the very top of a page or README that shows what the thing is before any text does.
- **Profiling, flame graph.** Measuring where a program spends its time. `perf` samples the running program many times a second; a **flame graph** draws the result as stacked bars, one per function, as wide as its share of the time, so the slow code is the widest bar.
- **Multithreading (threads, cores).** Running parts of one job at the same time on several CPU cores. Safe for determinism only when the parts do not depend on each other: every pixel of an adjustment can go to any thread, but a mono echo's every sample depends on the ones before it.
- **Cache invalidation.** Throwing away saved results because something they depended on changed. The render cache keeps the picture after each jam; changing jam 3 invalidates 3 onward, and (until 0.4.2) changing the work size invalidates everything.
- **Freezing (Phil: "smushing", flattening).** Rendering several jams into one picture and working on top of it, as video editors freeze a track. The jams stay in the setlist so the group can be unfrozen. Planned with groups of jams (0.5.3).
- **LUT (lookup table).** A precomputed table of answers: for color, "this input color becomes that output color". Several color adjustments in a row can be merged into one LUT and applied in one pass.
- **Tabular figures (`tnum`).** Digits that all take the same width, so a number that changes (a slider's value, a timer) does not jiggle sideways. A font feature, switched on with `font-variant-numeric: tabular-nums`; Outfit has it.
- **Word spacing.** The width of the space between words, set by the font and adjustable in CSS (`word-spacing`). Outfit's is narrow, so the app adds 0.06em; browsers reset it on buttons and inputs, which have to be told to inherit it.
- **Backdrop filter (`backdrop-filter`).** A CSS effect applied to whatever lies behind an element rather than to the element itself: the frosted blur of iOS bars such as the top bar, or the site's first frosted negative (`invert`). Safari long needed its own prefixed name (`-webkit-backdrop-filter`); the build adds it.
- **Vendor prefix.** A browser's own name for a CSS feature before (or alongside) the standard one, such as `-webkit-` for Safari. Write the standard property and let the build add prefixes (`cssTarget`); hand-written pairs got merged into one by the minifier, here and on the site.
- **Name tab, Export tab** (the top bar, 0.4.1). The dark tab with "glitchRx" hanging from the top-left corner, and its green mirror image at the top right that is the Export button (Done while drawing). Both are edge tabs turned to hang from the top edge.
