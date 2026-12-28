# Your first jam

A **jam** is one effect on your photo, with its settings. Jams stack: each one works on the picture the jam above it made. The whole stack is your **setlist**.

## 1. Open a photo

Start the app (`glitchrx serve`, then `http://127.0.0.1:2323`) and tap **Open**. **From Device** picks a photo from the phone or computer you are on. To browse a folder of photos on the computer running glitchRx, choose a library folder in Settings first.

glitchRx reads JPEG, PNG and TIFF, and camera raws: Fujifilm RAF, Canon CR2 and DNG. Your original is never changed, whatever you do.

## 2. Add an effect

- **On a computer:** rest the pointer on the green tab on the right edge (or click it), click its **+**, then a group and an effect.
- **On a phone:** pull out the green tab on the right edge (or tap the small arrow beside it), tap its **+**, then a group and an effect.

Try **Delay**, then **echo**. A card for the jam appears, and the picture updates as you move its sliders. Each slider has a small tick at its default; double tap a slider to go back to it.

## 3. Try an encoding

Above the jams, the **Encoding** card decides how the photo's bytes are read as sound. It changes the look more than any slider. Start with `u8` (clean ghosts), then try `s16le` (rainbow grain) and `ulaw` (neon blocks). Any jam can use its own encoding too: open the **Toolbox** at the foot of its card.

## 4. Stack more jams

Add a second effect, say **pixelsort** from Pixel. Jams run top to bottom, so order matters: move them with the arrows at the foot of each card. Switch a jam off to compare without losing it.

**Press and hold the photo** to see your original; let go to come back.

## 5. Keep it to one part of the picture

Every jam has an **opacity**, and can have a **mask** that limits where it shows, both on its card: paint it with a brush, or build it from loops, gradients, ellipses, rectangles, pen paths, words, and color and brightness ranges. The red overlay shows the mask while you work on it; the check ends editing.

## 6. Export

Tap **Export**. The first time, choose a **format**:

- **A picture:** the finished image as TIFF, PNG, JPEG, WebP, AVIF, DNG or BMP, at full size, or at a size for the web or a print.
- **A project** (`.glrx`): the original and every jam in one file, to open again later on any device.

Export opens on that format from then on. Change it in Settings, under **Save as**.

On a phone, **Download** gets the file ready; then tap the floppy disk at the top of the photo to save it to Photos or Files.

## Where next

- [Setlists](/docs/setlists/): save a look and replay it on another photo.
- [Effects](/docs/effects/): every effect and what its settings do.
- [Glossary](/docs/glossary/): the words the app uses.
