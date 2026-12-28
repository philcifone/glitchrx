# Glossary

The words glitchRx uses, in alphabetical order.

**Add tab.** The green tab on the right edge of the window that holds the effects. On a computer it comes out when the pointer rests on it; on a phone, pull it out or tap the small arrow beside it. Then its **+**.

**Bands.** Where an audio or data effect lands. By default an effect covers the whole picture; the **Bands** switch scatters it in bands instead, set by **region** (the part of the picture they fall in), **hits** (how many) and **len** (how long each is). The seed decides where they land.

**Channels.** Whether the bytes are read as mono, stereo or three channels. With `u8` and three channels, the channels are exactly red, green and blue, so effects that blend neighboring samples keep the colors.

**Canvas.** The paper the finished picture lies on: a border, a print size, and text and shapes over or under the photo. It is a tab on the crop screen.

**Compare.** Press and hold the photo to see your original; let go to come back.

**Crop: Photo or Result.** *Photo* crops first and glitches what is left. *Result* glitches the whole photo, then crops, so you frame a glitch you already have without changing it.

**Databending.** Changing a file's raw data with software made for a different kind of file, such as reading a photo as sound and running audio effects over it. Named after circuit bending, the rewiring of electronic toys for new sounds.

**Edit mode.** The pencil above the jams (or holding a jam's or a group's header) shows every jam on one line, to select several and re-roll, duplicate, remove, rename or reorder them.

**Encoding.** How the photo's bytes are read as sound samples: `u8`, `s8`, `s16le`, `s16be`, `s24le`, `s24be`, `ulaw` or `alaw`, as in Audacity's Import Raw Data. It changes the look more than any setting of an effect.

**Endianness.** For encodings whose samples are two or three bytes long, which byte is the loud one: `le` (little endian) or `be` (big endian). Neither is wrong; they are different palettes.

**Exact and approximate.** While you change things, the preview works on a copy of the photo shrunk to your screen, which is close to the export but not identical. Once you stop, it settles to an exact render, which is what Export gives.

**Glitch art.** Art made from digital or analog errors, caused on purpose or found by accident, and kept for how they look.

**Jam.** One effect on your photo, with its settings, shown as a card. Jams run top to bottom, each on the picture the one above made.

**Lens.** Hold the zoom key for a small window on the photo that shows what is under it at 100%. Drag it anywhere; tap the key to put it away.

**Mask.** What limits where a jam shows. It is built from components (brush strokes, loops, linear gradients, ellipses, rectangles, pen paths, letters, and color and brightness ranges) that add, subtract or intersect. **Paint in** shows the jam only inside the mask; **Paint out** everywhere else.

**Opacity.** How strongly a jam's result is blended over the picture it received, from 0 to 1.

**Project (`.glrx`).** One file with the original photo, every jam and a preview, to open again on any device. See [The .glrx format](/docs/glrx/).

**Pull.** A jam you draw instead of set: drag on the photo and the pixels under your finger come along. **Draw** makes strokes, grouped into brushes; **Pins** moves points of a grid, and the picture stretches around them.

**Raw data.** A photo's pixels as plain bytes: red, green and blue for each pixel, row after row. This is what the effects read as sound.

**Re-roll.** The dice beside a seed: a new seed, which moves where an effect's bands land and changes anything else random about it.

**Saved setlist.** A setlist you saved under a name, from the setlists button in the top bar. It is kept on the computer running glitchRx, so your devices share it.

**Seed.** The number that decides everything random in a jam. The same seed always gives the same result.

**Setlist.** The whole stack of jams with every setting and seed, as a small text file. The same setlist on the same photo always gives the same picture. See [Setlists](/docs/setlists/).

**Shake.** The shuffle arrows on a jam: new settings at random, within the useful range.

**Work size.** Full, 4K, 2K or 1K: run the jams on a smaller copy of the photo. Faster, with coarser glitch texture.
