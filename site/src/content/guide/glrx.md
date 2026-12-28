# The .glrx format

A project (`.glrx`, said "glerks") is to glitchRx what a `.psd` is to Photoshop: the original photo, every jam and a preview in one file, so you can open an edit again on any device and carry on.

## Making and opening one

- **In the app:** choose **Project (.glrx)** as the format in Export. Open one with **Open .glrx**, or from your library, where projects show their preview. A project you opened from the library can be saved over (after a confirmation) or saved as a new one.
- **On the command line:** `glitchrx --setlist moody.toml --project photo.jpg` writes a project beside the picture, and `glitchrx edit.glrx out.png` renders a project with its own jams.
- **In the desktop app:** double click a `.glrx` to open it.

## Inside

A `.glrx` is an ordinary zip file. Rename it to `.zip`, or open it with any unzip tool, and you will find:

| Entry | What it holds |
| --- | --- |
| `mimetype` | `application/vnd.glitchrx.project`, stored first and uncompressed, so the file can be recognized from its first bytes (the same trick as OpenDocument and EPUB files). |
| `project.toml` | The manifest: `format = "glitchrx-project"`, the format `version`, which entry is the original, the photo's file `name`, and the version of glitchRx that wrote it. |
| `setlist.toml` | The jams, as a [setlist](/docs/setlists/). |
| `original.jpg` | The original photo, or `original.png` or `original.tif`. |
| `preview.jpg` | The finished picture, 1024 pixels on its longer side, to show before anything is rendered. |

## Your photo inside it

- **Its location is removed** as it goes in: the GPS data, as a phone does when sharing a photo, unless **Include location** is on in Export. Camera, date, orientation and color profile stay.
- **The image data itself is untouched,** so the setlist replays to exactly the same picture.
- Your original photo file is never changed; the project holds a copy.

## Promises the format keeps

- **Same project, same bytes.** Writing a project is deterministic: fixed timestamps, entries in a fixed order.
- **Old projects always open.** Projects written before 0.4.0, under the working name glitcharaxia, still open.
- **Safe to open.** glitchRx reads only the entries above, by their exact names, into memory; nothing is unpacked onto your disk. Each entry has a size limit, checked against what is actually read, so a small file cannot unpack into gigabytes.
