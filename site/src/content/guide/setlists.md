# Setlists

A **setlist** is the whole description of a glitch: every jam, its settings and seed, the crop and work size, masks and pulls. It is a short text file you can read, edit by hand, keep and share.

The same setlist on the same photo always gives the same picture, byte for byte, on any machine. On another photo it gives the same treatment, and the picture that photo makes of it.

## In the app

- **Save a look:** the setlists button in the top bar (the circling list) saves your current jams under a name. Saved setlists live on the computer running glitchRx, so your phone and your computer share them.
- **Use one:** replace your jams with it, or add its jams to the ones you have. Added jams stay together under the setlist's name and move as a block; once you change one, the group shows **Modified**, with Revert and Update setlist.
- **Beside an export:** Export can also save the setlist next to the picture (**Also save the setlist beside it**). Open that photo again later and the app offers to continue where you left off.
- **In a project:** a `.glrx` project holds its setlist along with the original photo. See [The .glrx format](/docs/glrx/).

Saved setlists are kept in `~/.config/glitchrx/setlists` on the computer running glitchRx. To share one, copy its file.

## On the command line

```sh
glitchrx --echo --pixelsort --save-setlist photo.jpg   # also writes photo-glitch.setlist.toml
glitchrx --setlist moody.toml photo.jpg                # replay it on another photo
glitchrx --setlist moody.toml --batch *.jpg            # on every photo in a folder
```

Masks and pulls are drawn in the app; the command line replays them exactly from a setlist.

## What is in the file

```toml
format = "glitchrx-setlist"
version = 7
encoding = "u8"
channels = 1
source = "photo.jpg"

[[jam]]
effect = "echo"
effect_version = 1
seed = 81723
delay = "0.33rows"
decay = 0.5

[[jam]]
effect = "pixelsort"
effect_version = 1
seed = 2358846980
opacity = 0.6
```

| Field | What it is |
| --- | --- |
| `format` | Always `glitchrx-setlist`. |
| `version` | The oldest setlist version that can hold what this one uses, so older copies of glitchRx open it whenever they can. |
| `encoding`, `channels` | How the photo's bytes are read as sound, unless a jam sets its own. |
| `work_size`, `scale_back` | Run the jams on a smaller copy (the longer side, in pixels), and enlarge the result back with hard pixel edges. |
| `crop`, `crop_result` | The part of the photo kept, as shares of its width and height; with `crop_result`, the crop frames the finished picture instead. |
| `[paper]` | The canvas the finished picture lies on: its border, color, print size and dpi, with the text and shapes on it. |
| `[develop]` | For a raw photo, how it is developed, and which version of the raw look it was made with. |
| `source` | The name of the photo it was made on. Information only. |
| `[[jam]]` | One per jam, in order: the `effect`, its `effect_version`, its `seed`, an optional `name` of your own, and only the settings you changed from the defaults. A jam can also hold a `mask` and, for a pull, its strokes. |

The `seed` decides everything random in a jam, such as where its bands land. Re-roll in the app picks a new one.

**Old files.** Before 0.4.0 setlists were called recipes, and jams steps. Files with `[[step]]` still open, as do the old flags `--recipe` and `--save-recipe`. Every newer glitchRx opens every older setlist and gives the same picture; an older glitchRx refuses a newer setlist rather than quietly give a different result.
