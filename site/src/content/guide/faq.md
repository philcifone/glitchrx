# FAQ

## What is databending?

Changing a file's raw data with software made for a different kind of file. The classic way to glitch a photo is to open its raw bytes in an audio editor such as Audacity as if they were sound, run audio effects over them, and save them back as a picture. glitchRx does the same thing, with the effects built in and the picture updating as you move the sliders, instead of exporting and reopening after every guess.

## Do I need Audacity?

No. glitchRx has its own versions of Audacity's effects, written to behave the same way, plus pixel effects and photo adjustments of its own.

## Will it change my original photo?

Never. glitchRx never writes over an original, and never writes over any existing file unless you confirm it. The one exception is a project you opened and choose to save over.

## Are my photos uploaded anywhere?

No. glitchRx runs on your own computer and makes no outgoing connections, ever. A photo you open from your phone goes to your own glitchRx server and nowhere else. The app has no analytics and loads nothing from elsewhere.

## What about the information inside my photos?

Exported pictures carry the camera, lens, date and exposure (JPEG, PNG, TIFF and DNG), never a camera serial. Where the photo was taken goes in only if you turn on **Include location** in Export; it is off by default. The color profile is kept, so colors match. Projects keep the photo's information except its location, which is removed unless Include location is on. See [The .glrx format](/docs/glrx/).

## Can I use it on my phone?

Yes. Run `glitchrx serve` on a computer at home and open it from your phone's browser over your home network, or from anywhere over a VPN such as WireGuard. Add it to your home screen and it opens full screen like an app. [Hosting](/docs/hosting/) has the steps.

## Why does the preview look slightly different from the export?

While you move sliders, the preview runs your jams on a copy of the photo shrunk to your screen, so even a large photo answers quickly. Glitch texture is made of single pixels, and it cannot shrink exactly with the picture, so that copy is close but not identical. Stop for a moment and the preview settles to an exact render, which is what Export gives you. The status bar says which you are looking at.

## It says "too heavy to preview live". What now?

Some setlists take more than three seconds to render on a large photo. Export still works. To keep things live, lower the **work size** (Full, 4K, 2K, 1K) in the Source card: the jams then run on a smaller copy, faster, with coarser texture.

## Can I put a border or words on it?

Yes. **Crop**, then the **Canvas** tab, puts a border round the finished picture, at a print size if you like, with text and shapes over or under the photo. To have the glitches run through your words, add **text** or **shape** from Pixel as a jam instead.

## Will a setlist look the same on another photo?

It applies the same jams with the same settings and seeds, so it gives the same treatment. What comes out depends on the photo, because the effects work on its actual bytes. On the same photo, a setlist always gives exactly the same picture.

## Which encoding should I start with?

`u8` gives clean ghosts and rotating colors. `s16le` and `s16be` add heavy rainbow grain, `s24le` and `s24be` posterize into two-tone fields, and `ulaw` and `alaw` give hard-edged neon blocks. Try a few with a single echo: the encoding changes the look more than any slider.

## Which format should I export?

glitchRx asks the first time and remembers. TIFF keeps every pixel exactly and is ready for further work in Photoshop or similar. PNG is exact and smaller; JPEG, WebP and AVIF are smaller still; DNG is for finishing a picture in Lightroom or darktable. A project keeps the original and every jam, to carry on later. The command line writes TIFF unless you say otherwise. Lossy formats smooth fine glitch texture a little.

## How big a photo can it open?

Up to 200 megapixels. Larger pictures are refused before they are decoded, so a huge file cannot exhaust the computer's memory. Give glitchRx about 2 GB of memory for large photos. On an iPhone, HEIC photos arrive as JPEG.

## Does it run on macOS or Windows?

The web app runs in any current browser, on any device. The program and the desktop app build from source on Linux and on Apple Silicon Macs (see [Install](/docs/install/)); a Windows build is possible from source but untested. There are no ready-made Mac downloads yet.

## Is it free?

Yes. glitchRx is free and open source, under the GNU General Public License, version 3 or later.
