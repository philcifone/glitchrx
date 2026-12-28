# Effect reference

<!-- Generated from the effect registry (`crates/glitchrx-core/src/effects`). Do not edit by hand; run `UPDATE_DOCS=1 cargo test -p glitchrx-core --test docs` to refresh. -->

Every effect works on the decoded image as raw bytes: R, G, B for each pixel, row after row, the way an uncompressed TIFF stores it. Each jam reads those bytes as audio samples in an *encoding* (as Audacity's Import Raw Data does), applies the effect, and clips the result back to bytes.

Sizes take units: `%` of the image (which runs top to bottom), `rows` (a fractional row is that share of the width), `px`, or plain bytes. A distance of whole pixels keeps colors; `phase` adds 1 or 2 bytes, which rotates red into green into blue.

## Encodings

| Encoding | Bytes | Character |
| --- | --- | --- |
| `u8` | 1 | unsigned 8-bit: clean ghosts, colors rotate |
| `s8` | 1 | signed 8-bit: clips at mid-brightness, inverts highlights |
| `s16le` | 2 | signed 16-bit: ghosts under rainbow grain |
| `s16be` | 2 | signed 16-bit: ghosts under rainbow grain |
| `s24le` | 3 | signed 24-bit: one sample per pixel |
| `s24be` | 3 | signed 24-bit: one sample per pixel |
| `ulaw` | 1 | companded 8-bit: posterized neon blocks |
| `alaw` | 1 | companded 8-bit: posterized neon blocks |

Set once per setlist (`--encoding`, `--channels`), or per jam with `encoding=` and `channels=` in the jam's parameters.

## Every jam

- `opacity` (0 to 1, default 1): blend the jam's result over the picture it received, as with a layer's opacity. Example: `--echo opacity=0.5`.
- A mask: where the result shows, drawn in the app from brushes, gradients, ellipses, rectangles, pen paths, and brightness and color ranges, and saved in the setlist with the jam.

## echo

Feedback delay: every sample adds a fading copy of the output `delay` earlier.

`y[n] = x[n] + decay * y[n - delay]`. A delay of a fraction of a row ghosts the picture sideways, whole rows ghost it downwards. Repeats stack until they fade, and the sum is clipped, which is where the bright bands come from.

Follows Audacity's Echo. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `delay` | `0.33rows` | distance to the repeat (rows, px, % or bytes) |
| `phase` | `1` | extra bytes on top of the distance: 0 keeps colors, 1 or 2 rotates them |
| `decay` | `0.5` | loudness of each repeat relative to the one before |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --echo delay=0.33rows,decay=0.5 photo.jpg
```

## delay

A fixed number of repeats of the input, each `decay` times quieter than the last.

`y[n] = x[n] + decay * x[n - d] + decay^2 * x[n - 2d] + ...` for `taps` repeats. Unlike `echo`, repeats come from the input, not the output, so they stop after `taps` copies: crisper, countable ghosts.

Follows Audacity's Delay. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `delay` | `0.33rows` | distance between repeats (rows, px, % or bytes) |
| `phase` | `1` | extra bytes on top of the distance: 0 keeps colors, 1 or 2 rotates them |
| `decay` | `0.5` | loudness of each repeat relative to the one before |
| `taps` | `3` | number of repeats |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --delay delay=2rows,taps=4 photo.jpg
```

## reverb

Freeverb: eight damped feedback combs in parallel, then four allpass diffusers.

Smears the picture into a haze of overlapping ghosts. `size` is the longest comb delay; the others keep Freeverb's ratios to it, so the ghosts never line up. `room` sets how long the tail rings, `damping` how fast fine detail dies out of it.

Follows Audacity's Reverb. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `0.5rows` | longest comb delay (rows, px, % or bytes) |
| `phase` | `1` | extra bytes on top of the distance: 0 keeps colors, 1 or 2 rotates them |
| `room` | `0.7` | length of the tail |
| `damping` | `0.5` | how fast detail fades from the tail |
| `wet` | `0.33` | level of the reverb |
| `dry` | `0.5` | level of the original (0.5 = unchanged) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --reverb room=0.9,wet=0.5 photo.jpg
```

## amplify

Multiply every sample by a gain given in decibels, clipping at the limits.

Positive gains push bytes away from the encoding's silence point and clip them: with `u8` that is a harsh contrast boost around mid grey, with `s8` it folds highlights into shadows, with the multi-byte encodings it explodes into noise.

Follows Audacity's Amplify. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `gain` | `6` | gain in dB (+6 dB doubles, -6 dB halves) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `5%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --amplify gain=12,hits=6 photo.jpg
```

## invert

Flip every sample upside down, or invert the colors in one of seven ways.

`mode` picks how. `samples`, the default, flips the audio. The others invert colors and work on whole pixels, so the encoding and channels do not apply.

- `mode=samples`: Audacity's Invert: every sample flips around the encoding's silence point. With `u8` this is close to a photographic negative; with `s8` and the multi-byte encodings the flip happens around a different point in each byte, so only some channels or some brightness ranges invert.
- `mode=negative`: GIMP's Invert: each value becomes 255 minus itself. `channel` limits it to one color.
- `mode=linear`: Inverts the light itself rather than its sRGB encoding, so midtones come out light and shadows bloom. `channel` limits it to one color.
- `mode=value`: Inverts HSV value (a pixel's brightest channel) and keeps hue and saturation: black turns white, and bright pure colors turn black.
- `mode=hue`: Turns every color halfway round the wheel and keeps its lightness: red becomes cyan, blue becomes yellow. Greys stay grey.
- `mode=saturation`: Vivid colors turn grey and greys turn vivid red (a grey has no hue of its own, so it takes red's). Black and white stay.
- `mode=lightness`: Inverts CIELAB lightness, which follows how bright we see a color: light and dark swap while the colors stay.
- `mode=solarize`: Inverts only the values at or above `threshold`, as in the darkroom: low thresholds invert nearly everything, high ones only the highlights. `channel` limits it to one color.

Follows Audacity's Invert. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `mode` | `samples` | the audio (samples) or the colors |
| `channel` | `rgb` | all three colors, or one (negative, linear, solarize) |
| `threshold` | `128` | values at or above it invert (solarize) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `4%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --invert encoding=s16le,hits=8 photo.jpg
```

## bitcrush

Reduce every sample to `bits` bits of resolution.

Posterizes. With `u8` it is plain color banding; with the multi-byte encodings the lower bytes of each sample are wiped, so whole channels drop to flat values while the others keep their detail.

Follows Audacity's a bitcrusher (Audacity has none built in; the usual Nyquist plug-ins). Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `bits` | `3` | bits kept per sample |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --bitcrush bits=2,encoding=s16be photo.jpg
```

## backwards

Play each window backwards.

Reverses the order of the samples (not the bytes inside a sample). A window covering whole rows mirrors them left to right and flips their order; with `u8` the color channels also swap, red with blue.

Follows Audacity's Reverse. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `2%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --backwards hits=10,len=3rows photo.jpg
```

## shift

Rotate each window forward by `by`; what falls off the end wraps to the start.

A fraction of a row slides a band of the picture sideways. `phase` adds bytes to the distance, which moves the color channels out of step (red into green, green into blue). Edits move whole samples, so with multi-byte encodings the distance is rounded down to a whole sample.

Follows Audacity's cut and paste. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `by` | `0.25rows` | distance (rows, px, % or bytes) |
| `phase` | `1` | extra bytes on top of the distance: 0 keeps colors, 1 or 2 rotates them |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `3%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --shift by=0.5rows,phase=2,hits=12 photo.jpg
```

## shuffle

Split each window into blocks and swap a share of them at random.

Blocks of whole rows rearrange bands of the picture; blocks of part of a row tear it into sideways-displaced strips. A percentage `block` is of the window, not the image. Seeded, so the same seed picks the same blocks.

Follows Audacity's cut and paste. Version: 2.

The seed picks where hits land and what happens inside each window.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `block` | `0.5rows` | block size (rows, px, bytes, or % of the window) |
| `fraction` | `0.5` | share of the blocks that move |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --shuffle block=2rows,fraction=1 photo.jpg
```

## noise

Mixes random samples into the picture: white for fine grain, pink and brown for blotchier color.

Audacity's noise generator. `white` draws every sample afresh, evenly between -`amplitude` and `amplitude`: per-byte static. `pink` runs white noise through Paul Kellet's filter, as Audacity does, so neighboring samples lean together and the grain is coarser. `brown` adds up white noise with a slight leak back to zero: a slow random walk that drifts through colors along the rows. Each window and channel draws from its own stream of the seed.

Follows Audacity's Noise (Generate menu). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed picks where hits land and what happens inside each window.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `color` | `white` | white, pink or brown: how much neighboring samples lean together |
| `amplitude` | `0.8` | loudness of what is generated, 1 being full scale (Audacity's default is 0.8) |
| `mix` | `0.3` | share of the generated signal in the output; 1 replaces the samples, as Audacity does |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --noise color=brown,mix=1,hits=6,len=2% photo.jpg
```

## tone

Mixes a steady wave into the picture: even stripes, smooth or hard-edged.

Audacity's tone generator: a sine, triangle, saw or square wave of `amplitude`, one cycle every `period`. A period of a few pixels makes stripes across each row; since a pixel's colors are neighboring samples, the stripes are colored unless the period is a whole number of pixels. A period that does not divide the row slants them.

Follows Audacity's Tone (Generate menu). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `period` | `8px` | length of one cycle (px, rows, % or bytes) |
| `wave` | `sine` | the wave's shape: sine, triangle, saw, inverse-saw or square |
| `start` | `0` | where in its cycle the wave starts, in turns (0.5 is half way) |
| `amplitude` | `0.8` | loudness of what is generated, 1 being full scale (Audacity's default is 0.8) |
| `mix` | `0.3` | share of the generated signal in the output; 1 replaces the samples, as Audacity does |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --tone period=0.25rows,wave=square,mix=1,hits=4,len=3% photo.jpg
```

## stutter

Copy the first `chunk` of each window over the rest of it, again and again.

Whole rows repeat a strip of the picture down the window; part of a row gives a diagonal smear, since each repeat starts a little further along the row. A percentage `chunk` is of the window.

Follows Audacity's Repeat. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `chunk` | `1rows` | length of the repeated piece (rows, px, bytes, or % of the window) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `5%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --stutter chunk=0.9rows,hits=5 photo.jpg
```

## phaser

All-pass stages swept by a slow oscillator, mixed with the input: wavy, combed bands.

Audacity's phaser: `stages` first-order all-pass filters in series, their coefficient swept between 1 and `1 - depth` by an LFO, with `feedback` from the output back into the input, then mixed with the dry signal. In a picture the sweep runs down the rows, so one LFO `period` is one wave of the banding. Audacity updates the sweep every 20 samples, here every 16.

Follows Audacity's Phaser. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `stages` | `4` | all-pass stages; more gives more, finer notches |
| `period` | `6rows` | length of one LFO sweep (rows, px, % or bytes) |
| `start` | `0` | where in its sweep the LFO starts, in turns (0.5 is half way) |
| `depth` | `0.4` | how far the sweep reaches |
| `feedback` | `0.5` | output fed back into the input; negative inverts it |
| `mix` | `0.5` | share of the phased signal in the output (Audacity's dry/wet) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --phaser stages=8,period=3rows,feedback=0.8 photo.jpg
```

## wahwah

A resonant filter whose cutoff an LFO sweeps up and down: smears that pulse down the picture.

Audacity's wahwah: a two-pole resonant low-pass (a biquad) whose cutoff follows an LFO, from `offset` up to `offset + depth` of the range on an exponential scale. Low cutoffs smear each row sideways; high `resonance` rings, which clips into bright fringes. One LFO `period` is one pulse down the rows. Audacity updates the filter every 30 samples, here every 16.

Follows Audacity's Wahwah. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `period` | `4rows` | length of one LFO sweep (rows, px, % or bytes) |
| `start` | `0` | where in its sweep the LFO starts, in turns (0.5 is half way) |
| `depth` | `0.7` | how far the cutoff sweeps |
| `resonance` | `2.5` | peak at the cutoff; high values ring |
| `offset` | `0.3` | lowest cutoff, as a share of the range |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --wahwah period=8rows,resonance=6 photo.jpg
```

## tremolo

Swells and fades the samples with a slow oscillator: soft bands of washed-out contrast.

Audacity's tremolo: each sample is scaled by a gain that the oscillator sweeps between 1 and `1 - depth`, `y = x * ((1 - depth/2) + depth/2 * wave)`. Quieter samples sit nearer the middle of the encoding's range, so in a picture the dips are bands of flattened contrast (mid grey with `u8`). One `period` is one band; a square wave makes them hard-edged.

Follows Audacity's Tremolo. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `period` | `2rows` | length of one swell (rows, px, % or bytes) |
| `wave` | `sine` | the oscillator's shape: sine, triangle, saw, inverse-saw or square |
| `start` | `0` | where in its cycle the oscillator starts, in turns (0.5 is half way) |
| `depth` | `0.4` | how far the gain dips (Audacity's wet level) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --tremolo period=6rows,wave=square,depth=0.8 photo.jpg
```

## ringmod

Multiplies the samples by a fast oscillator: stripes where the picture flips to its negative and back.

`y = x * (1 - mix) + x * wave * mix`. Where the oscillator is negative the sample's sign flips, which in a picture is its negative (about the middle of the encoding's range); where it crosses zero the sample goes quiet. A `period` of a few pixels makes fine stripes across each row, a row or more makes bands.

Follows Audacity's a ring modulator (Audacity has none built in; the usual Nyquist plug-ins). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `period` | `6px` | length of one cycle of the carrier (rows, px, % or bytes) |
| `wave` | `sine` | the oscillator's shape: sine, triangle, saw, inverse-saw or square |
| `start` | `0` | where in its cycle the oscillator starts, in turns (0.5 is half way) |
| `mix` | `1` | share of the effect in the output (dry/wet) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --ringmod period=0.5rows,wave=square photo.jpg
```

## flanger

Mixes in a copy delayed by a few samples, the delay swept back and forth: shimmering, combed color fringes.

A delay line read at a delay the oscillator sweeps between 1 sample and `delay`, with `feedback` from the delayed signal back into the line, mixed with the input. The short delays cancel and reinforce neighboring samples, and since a pixel's colors are neighboring samples, the fringes change color as the delay sweeps. One `period` is one sweep, down and back.

Follows Audacity's a flanger (Audacity has none built in; the usual Nyquist plug-ins). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `delay` | `3px` | the longest delay in the sweep (px, rows, % or bytes) |
| `period` | `6rows` | length of one sweep (rows, px, % or bytes) |
| `start` | `0` | where in its cycle the oscillator starts, in turns (0.5 is half way) |
| `feedback` | `0.5` | delayed signal fed back into the line; negative inverts it |
| `mix` | `0.5` | share of the effect in the output (dry/wet) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --flanger delay=8px,period=2rows,feedback=0.8 photo.jpg
```

## chorus

Mixes in several copies, each delayed a little and wavering: a soft, doubled, swimming picture.

`voices` copies read from one delay line, each at a delay its own oscillator sweeps between `delay` and `delay * (1 - depth)`, the oscillators spread evenly around the cycle. Their average is mixed with the input; there is no feedback, so unlike the flanger it ghosts rather than rings. Longer delays than the flanger's make separate ghosts instead of color fringes.

Follows Audacity's a chorus (Audacity has none built in; the usual Nyquist plug-ins). Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `delay` | `12px` | the longest delay of each voice (px, rows, % or bytes) |
| `depth` | `0.3` | how far each voice's delay wavers, as a share of the delay |
| `voices` | `3` | delayed copies mixed in |
| `period` | `4rows` | length of one waver (rows, px, % or bytes) |
| `start` | `0` | where in its cycle the oscillator starts, in turns (0.5 is half way) |
| `mix` | `0.5` | share of the effect in the output (dry/wet) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --chorus delay=1rows,voices=4,depth=0.6 photo.jpg
```

## distort

Drive the samples into a curve: hard clipping, soft saturation, or folding back.

Each sample is multiplied by `drive` (dB) and bent by a curve. `hard` clips at full scale, like amplify. `soft` rounds off towards full scale (a cubic curve), for posterized but smooth tones. `fold` reflects anything past full scale back in, again and again, so bright areas turn into stacked bands of inverted contour. `mix` blends with the input.

Follows Audacity's Distortion. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `curve` | `fold` | shape of the distortion |
| `drive` | `12` | gain into the curve, in dB |
| `mix` | `1` | share of the distorted signal in the output |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --distort curve=fold,drive=18 photo.jpg
```

## compressor

Turn the shadows and highlights down where they run long, leaving smeared contrast along the rows.

A sample's loudness is its distance from mid-grey, followed by an envelope that rises over `attack` and falls over `release`. Above `threshold` (dB) the level is reduced by `ratio` (4 turns every 4 dB over into 1), eased in over `knee` dB; `makeup` (dB) then raises the whole result. A long release trails flattened contrast to the right of bright and dark areas; a long attack lets the leading edge of each one through before the gain comes down, a fringe. With makeup, the quiet midtones rise and their texture with them, a gritty local-contrast look. A `lookahead` brings the gain down that much before each loud area, so the flattening reaches ahead of it too.

Follows Audacity's Compressor. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `threshold` | `-18` | level above which the gain comes down, in dB (0 is full scale) |
| `ratio` | `6` | how hard: every RATIO dB over the threshold comes out as 1 |
| `knee` | `6` | width in dB over which the compression eases in around the threshold |
| `attack` | `2px` | how quickly the gain comes down at a loud area (rows, px, % or bytes) |
| `release` | `60px` | how slowly the gain recovers after it: the length of the trail (rows, px, % or bytes) |
| `lookahead` | `1px` | how far ahead the gain looks: it comes down this early before a loud area (rows, px, % or bytes) |
| `makeup` | `12` | gain added after compressing, in dB |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --compressor threshold=-24,ratio=10,release=2rows photo.jpg
```

## limiter

Hold the shadows and highlights under a limit, and lift everything below it.

A compressor with no way past the limit: the gain drops at once to keep every sample within `limit` (dB) of mid-grey, eased in over `knee` dB around it, stays down for `hold`, then recovers over `release`. With `makeup=on` the result is raised by the limit, so the limited extremes reach full scale again and everything quieter gains contrast. Where the hold and release run on past a bright or dark area, the midtones after it stay flat, a trail to the right. A `lookahead` starts the limiting that much early, flattening a band before each area as well.

Follows Audacity's Limiter. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `limit` | `-9` | the most any sample may reach, in dB (0 is full scale) |
| `knee` | `2` | width in dB over which the limiting eases in around the limit |
| `hold` | `1px` | how long the gain stays down after a peak before it recovers (rows, px, % or bytes) |
| `release` | `20px` | how slowly the gain recovers: the length of the trail (rows, px, % or bytes) |
| `lookahead` | `1px` | how far ahead the gain looks: it comes down this early before a loud area (rows, px, % or bytes) |
| `makeup` | `on` | raise the result by the limit, so the loudest samples reach full scale |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --limiter limit=-15,hold=10px,release=1row photo.jpg
```

## speed

Play each window faster or slower, wrapping around to keep its length: shears and stretches.

Output sample `i` reads the input at `i * factor`, between samples by linear interpolation, wrapping back to the start of the window. Faster than 1 squeezes the window's rows and repeats it, and since a squeezed row no longer lines up with the picture's rows, everything leans into a diagonal shear. Slower than 1 stretches the start of the window across all of it. With `step=pixel` (the default) whole pixels are resampled, so colors hold. `step=sample` resamples each sample like Audacity, which drifts across the R, G and B bytes and blends them into grey stripes.

Follows Audacity's Change Speed. Version: 2.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `factor` | `1.5` | playback speed; above 1 squeezes and repeats, below 1 stretches |
| `step` | `pixel` | resample whole pixels (colors hold) or single samples (grey stripes) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `8%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --speed factor=1.1,hits=6 photo.jpg
```

## lowpass

Removes detail finer than a size: smears along the rows; in Mono, colors drain to grey.

A Butterworth low-pass: detail finer than `size` fades out, broad shapes pass. It runs forward through the data, so it smears to the right and on into the next row; larger sizes smear further. Steep rolloffs ring into faint repeated edges. In Mono, R, G and B sit side by side in one stream, the finest detail there is, so the filter blends them and colors drain to grey; with RGB channels each color is smeared on its own and keeps its hue.

Follows Audacity's Low-Pass Filter. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `16px` | the finest detail kept (rows, px, % or bytes) |
| `rolloff` | `12` | how sharply it cuts past the size, in dB per octave; steep ones ring |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --lowpass size=40px,rolloff=24 photo.jpg
```

## highpass

Keeps only detail finer than a size: brightness flattens, edges stand out; RGB gives a grey emboss.

A Butterworth high-pass: broad shapes lose their brightness and only detail finer than `size` stays, so edges stand out and lean to the right. In Mono, R, G and B alternate in the data, which is finer than any size, so color survives while brightness flattens: a washed, lit-from-the-side look. With RGB channels each color is filtered alone and flat areas fall to the middle value (grey in u8): the classic grey emboss. Larger sizes keep more of the picture; steep rolloffs ring.

Follows Audacity's High-Pass Filter. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `8px` | the broadest detail kept (rows, px, % or bytes) |
| `rolloff` | `12` | how sharply it cuts past the size, in dB per octave; steep ones ring |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --highpass size=12px photo.jpg
```

## bandpass

Keeps one scale of detail around a size: one texture picked out on grey.

A band-pass biquad (the cookbook's, peaking at 0 dB): detail around `size` passes, finer and broader detail fade. Like high-pass, flat areas sink to the middle value, but softer, with one texture picked out. High `q` narrows the band until it rings into ripples. In Mono, colors fade towards a muted tint.

Follows Audacity's Filter Curve EQ (a band). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `6px` | the scale of detail kept (rows, px, % or bytes) |
| `q` | `1` | how narrow the band is; high values ring |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --bandpass size=10px,q=4 photo.jpg
```

## notch

Removes one scale of detail around a size: reshapes patterns and moire.

A notch biquad (the cookbook's): detail around `size` is removed and the rest passes. Subtle on most photos; on regular patterns (fabric, screens, halftones) it removes or reshapes the moire, and on a size near a pattern's own it leaves ghostly beats.

Follows Audacity's Notch Filter. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `6px` | the scale of detail removed (rows, px, % or bytes) |
| `q` | `1` | how narrow the band is; high values ring |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --notch size=3px,q=2 photo.jpg
```

## basstreble

Boosts or cuts broad shapes (bass) and fine detail (treble): waves of color, sharp fringes.

Two shelving biquads, as Audacity's Bass and Treble: `bass` raises or lowers detail broader than `low`, `treble` detail finer than `high`, then `gain` sets the level. Results clip at the limits, as amplify's do. Bass boosts give soft horizontal waves of brightness that blow out to white and black when pushed. Treble sharpens and fringes edges; in Mono it also boosts the alternation of R, G and B, so colors grow vivid and neon.

Follows Audacity's Bass and Treble. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `bass` | `6` | dB for broad shapes, below low |
| `treble` | `0` | dB for fine detail, above high |
| `gain` | `0` | dB for everything, after the shelves |
| `low` | `32px` | where bass begins: detail broader than this (rows, px, % or bytes) |
| `high` | `3px` | where treble begins: detail finer than this (rows, px, % or bytes) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --basstreble bass=12,treble=-6 photo.jpg
```

## eq

Boost or cut detail by its size, along a curve you draw.

`points` lists `SIZE:GAIN` pairs from 0 to 255, joined by `/`. Across, size: 0 is broad shapes about 4096 px across, 255 is detail half a pixel wide, on a log scale. Up, gain: 128 changes nothing, 255 boosts by about 24 dB, 0 cuts by 24 dB. The default raises detail about 4 px across by 15 dB, bringing out texture; `0:128/255:128` is flat, `0:128/180:128/255:0` softens the finest detail, `0:60/120:128/255:200` drops broad shading and sharpens. Unlike the filters nothing smears sideways. `frame` is the FFT's frame length in samples: longer frames separate sizes more finely but blur where in the row a change lands.

Follows Audacity's Filter Curve EQ. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `points` | `0:128/150:128/196:208/240:128/255:128` | SIZE:GAIN pairs, 0 to 255, sizes rising, joined by /; 128 is no change |
| `frame` | `4096` | FFT frame length in samples: longer is finer in size, softer in place |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --eq points=0:128/170:128/255:20 photo.jpg
```

## pitch

Shift the pitch, keeping the length: detail squeezes and repeats in pieces, with seams.

Up by `semitones` (12 is an octave, twice the frequency) squeezes detail and repeats it; down widens it. The window is cut into overlapping pieces `size` long, each laid where it best continues the last (Audacity's default, SoundTouch's WSOLA), then read back faster or slower to keep the length; the seams between pieces are part of the look, and larger pieces repeat larger stretches. With `step=pixel` (the default) whole pixels move together, so colors hold; `step=sample` lets the samples drift across R, G and B.

Follows Audacity's Change Pitch. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `semitones` | `7` | up (squeezes, repeats) or down (widens); 12 is an octave |
| `size` | `64px` | the length of each piece (rows, px, % or bytes) |
| `step` | `pixel` | move whole pixels (colors hold) or single samples (colors drift) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --pitch semitones=12,size=40px photo.jpg
```

## paulstretch

Stretch the start of the window across all of it, into soft washes and streaks.

The first `1 / stretch` of the window is stretched to fill it: each frame keeps how much of every size of detail it holds and gets random phases, which turns edges and texture into smooth washes in the window's colors. Larger `stretch` reads less of the window, slower; `size` is the frame length (rounded to a power of two in samples): larger frames keep broader shapes and stripe more along the rows, smaller ones blur into finer grain. A new seed gives new phases. With `step=pixel` (the default) the bytes of a pixel share their phases, so colors hold; `step=sample` breaks them into colored grain. `ripple=on` (as Audacity does it) ripples flat areas into soft bands; `off` keeps them flat.

Follows Audacity's Paulstretch. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed picks where hits land and what happens inside each window.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `stretch` | `1` | how many times longer: the start of the window, slowed to fill it |
| `size` | `1px` | frame length (rows, px, % or bytes): larger keeps broader shapes |
| `step` | `pixel` | share phases across a pixel (colors hold) or not (colored grain) |
| `ripple` | `off` | ripple flat areas into soft bands (as Audacity) or keep them flat |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --paulstretch stretch=20,size=1024px,ripple=on photo.jpg
```

## tempo

Run through the window faster or slower, keeping detail its size: pieces skip or repeat.

`percent` faster (positive) or slower (negative): 100 reads twice as much of the stream into the window, wrapping to its start for the rest; -50 spreads its first half across it. Unlike `speed`, detail keeps its size: the window is cut into overlapping pieces `size` long, each laid where it best continues the last (Audacity's default, SoundTouch's WSOLA), so stretches drop out (faster) or repeat (slower) at the seams. With `step=pixel` (the default) whole pixels move together, so colors hold; `step=sample` lets the samples drift across R, G and B.

Follows Audacity's Change Tempo. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `percent` | `50` | faster (skips pieces, wraps) or slower (repeats pieces), in percent |
| `size` | `64px` | the length of each piece (rows, px, % or bytes) |
| `step` | `pixel` | move whole pixels (colors hold) or single samples (colors drift) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --tempo percent=-50,size=120px photo.jpg
```

## slide

Tempo and pitch that glide along the window: detail squeezes or widens as it goes.

Change Tempo and Change Pitch at once, each gliding from its `_from` value at the window's start to its `_to` value at its end. `tempo_*` in percent, faster (positive) or slower; `pitch_*` in semitones, up (detail squeezes and repeats) or down (widens). The default glides the pitch up an octave, so detail grows finer along the window. Pieces `size` long are laid where each best continues the last (WSOLA, as Change Pitch); faster tempos wrap to the window's start for the extra. With `step=pixel` (the default) whole pixels move together, so colors hold.

Follows Audacity's Sliding Stretch. Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `tempo_from` | `0` | tempo change at the window's start, in percent |
| `tempo_to` | `0` | tempo change at the window's end, in percent |
| `pitch_from` | `0` | pitch shift at the window's start, in semitones |
| `pitch_to` | `12` | pitch shift at the window's end, in semitones |
| `size` | `64px` | the length of each piece (rows, px, % or bytes) |
| `step` | `pixel` | move whole pixels (colors hold) or single samples (colors drift) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --slide tempo_from=-50,tempo_to=100,pitch_to=-12 photo.jpg
```

## denoise

Turn down whatever is not louder than the picture's own grain: smears, or the grain alone.

A spectral gate. The noise profile is learned from the window itself: for each size of detail, the level it stays under in half of the window (its median). Each frame, detail not at least `sensitivity` dB above that is turned down by `reduction` dB, eased open beside what passes over `smoothing` neighbors each side. Strong reductions leave edges standing in soft smears, with the gate's warble along them. `output=residue` keeps only what was taken out: the grain, on mid-grey. `frame` is the FFT's frame length in samples: longer frames gate finer sizes apart but smear further along the row.

Follows Audacity's Noise Reduction. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `reduction` | `12` | dB to turn down what the gate closes on |
| `sensitivity` | `6` | dB above the noise floor detail must reach to pass |
| `smoothing` | `3` | neighboring frequencies each side the gains are averaged over |
| `output` | `reduce` | the picture with the noise turned down, or only what was taken out |
| `frame` | `2048` | FFT frame length in samples: longer is finer in size, softer in place |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --denoise reduction=30,sensitivity=3,output=residue photo.jpg
```

## freqshift

Add the same frequency to all detail, so it stops lining up with itself: metallic stripes.

Pitch multiplies every frequency; this adds to it. Every detail moves up (or down) by one cycle per `by`, so a pattern and its finer echoes fall out of step and edges turn metallic and striped. Smaller `by` shifts further. Shifted down, the broadest shapes drop out; shifted up, the finest. The picture keeps its average. `frame` is the FFT's frame length in samples: longer frames shift more cleanly, shorter ones warble.

Follows Audacity's none (an original, after the analog frequency shifter). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `by` | `12px` | shift by one cycle per this distance; smaller shifts further (rows, px, % or bytes) |
| `direction` | `up` | toward finer detail (up) or broader (down) |
| `frame` | `1024` | FFT frame length in samples: longer is cleaner, shorter warbles |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --freqshift by=6px,direction=down photo.jpg
```

## drag

A delay that follows the picture's brightness: bright areas drag the picture behind them.

Each sample reads the window from up to `depth` back, as far as its brightness says: the brightest read the full `depth`, the darkest none (`follow=dark` the reverse). The brightness is averaged over `smooth` first, so the drag flows along shapes; small `smooth` tears and frays. With `step=pixel` (the default) whole pixels move together, so colors hold; `step=sample` lets the samples drift across R, G and B.

Follows Audacity's none (an original, a delay modulated by its input). Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `depth` | `24px` | the furthest back a sample reads, where it is brightest (rows, px, % or bytes) |
| `smooth` | `4px` | the brightness is averaged over this, so the drag flows (rows, px, % or bytes) |
| `follow` | `bright` | bright areas drag furthest, or dark ones |
| `step` | `pixel` | move whole pixels (colors hold) or single samples (colors drift) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --drag depth=3rows,smooth=20px photo.jpg
```

## freeze

Capture one spot's texture and spread it across the window.

The frame at `at` (percent into the window) is captured, and every frame is rebuilt with its texture: how much of each size of detail it holds. With `phases=own` (the default) shapes stay in place, re-textured in the captured grain; with `random` the texture washes over them. `texture` sets how much of the captured grain each spot takes, against its own. Light and shade are kept. `frame` is the FFT's frame length in samples: longer captures broader texture.

Follows Audacity's none (an original, after the freeze pedal). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `at` | `50` | where the texture is captured, in percent of the window |
| `texture` | `100` | percent of the captured grain each spot takes, against its own |
| `phases` | `own` | keep each spot's shapes (own) or wash them out (random) |
| `frame` | `2048` | FFT frame length in samples: longer captures broader texture |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --freeze at=20,phases=random,frame=4096 photo.jpg
```

## crossrow

Rebuild each spot from the shapes of the rows above, in its own texture: ghosted copies.

Cross-synthesis with the picture itself. Each frame keeps how much of each size of detail it holds (its texture and color) but takes where that detail sits (its phases) from the same spot `up` higher, so the shapes above come down as ghosted, re-textured copies. `take=magnitudes` swaps them: this row's shapes in the texture from above. Light and shade are kept. `frame` is the FFT's frame length in samples: longer frames carry longer stretches of shape.

Follows Audacity's none (an original, after the vocoder's cross-synthesis). Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `up` | `12rows` | how far up the other half comes from; whole rows keep it straight above (rows, px, % or bytes) |
| `take` | `phases` | take the shapes from above (phases) or the texture (magnitudes) |
| `frame` | `1024` | FFT frame length in samples: longer carries longer shapes |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --crossrow up=40rows,take=magnitudes photo.jpg
```

## vocoder

One picture's texture carried by another's shapes: the photo and one of the setlist's pictures.

`picture` is one of the setlist's pictures (on the command line, its file), fitted to the canvas by `fit`: `fill` covers it and crops the rest evenly, `fit` shows all of it on mid-grey, `stretch` ignores its proportions. `shapes` says which of the two gives the shapes; the other gives the texture. Along the rows, each frame of the texture is split into `bands` bands, and each band is set to the shapes' strength in it, with the shapes' broad brightness. Few bands give blocky, posterized shapes; many follow them closely. `frame` is the FFT's frame length in samples: longer frames hold longer shapes. Until a picture is chosen, the jam changes nothing.

Follows Audacity's Vocoder. Version: 1.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `picture` | `` | the second picture, one of the setlist's pictures (on the command line, its file) |
| `sound` | `` | a sound file (MP3, M4A, FLAC, WAV, Ogg) in place of the picture: `shapes=picture` means the sound's |
| `reach` | `loop` | how the sound covers the photo: at its own pace, starting over (loop), or slowed to cover it once (stretch) |
| `start` | `0` | where in the sound to begin, in seconds |
| `shapes` | `photo` | which one gives the shapes; the other gives the texture |
| `bands` | `16` | frequency bands: few are blocky, many follow the shapes closely |
| `fit` | `fill` | how a picture of another shape fits: cover and crop, fit on grey, or stretch |
| `frame` | `1024` | FFT frame length in samples: longer holds longer shapes |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --vocoder picture=texture.jpg,shapes=photo,bands=12 photo.jpg
```

## pluck

Each edge plucks a string that rings after it in fading, softening repeats.

A Karplus-Strong string, `size` long, plucked by the picture as it passes: every edge rings on in repeats `size` apart, each fainter (`ring`) and softer (`tone`) than the last. `ring` near 1 rings long and turns the picture into the string's streaks; lower is a short echo. `tone` 0 keeps the repeats sharp, 1 mellows them fast. With `size=1rows` the string is tuned to the picture's rows and marks ring straight down. With `step=pixel` (the default) each color rings with itself, so colors hold; `step=sample` lets the ring drift across R, G and B.

Follows Audacity's none (an original, the Karplus-Strong string). Version: 1.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `size` | `10px` | the string's length: how far apart the repeats are (rows, px, % or bytes) |
| `ring` | `0.85` | how much survives each trip round the string; higher rings longer |
| `tone` | `0.5` | how fast the ring mellows: 0 stays sharp, 1 softens fastest |
| `step` | `pixel` | each color rings with itself (colors hold) or the ring drifts across them |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --pluck size=1rows,ring=0.95,tone=0.2 photo.jpg
```

## pixelsort

Sort runs of pixels by brightness, hue or saturation: streaks that melt down or across the picture.

Each column (or row, with `direction=horizontal`) is cut into runs of pixels whose brightness lies between `low` and `high`; pixels outside that band stay put and end the runs. Every run is then sorted by `key`: `descending` puts the highest value first (at the top, or on the left), `ascending` the lowest. Raise `low` to let more shadows hold the picture together; lower it to melt more. `max` caps the length of a run (`%` is of the column or row, so `100%` is no cap), which cuts long smooth areas into repeated streaks.

Version: 1.

A pixel effect: it works on whole RGB pixels, so the encoding and channels do not apply.

Live previews of this effect are approximate; the GUI renders it at full resolution when you pause.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `direction` | `vertical` | sort down the columns or along the rows |
| `key` | `brightness` | what the pixels in a run are sorted by |
| `order` | `descending` | descending puts the highest first (top or left) |
| `low` | `0.25` | darkest brightness that is sorted; darker pixels stay and break runs |
| `high` | `0.9` | brightest brightness that is sorted; brighter pixels stay and break runs |
| `max` | `100%` | longest run in px or % of the column or row (100% = no limit) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --pixelsort low=0.3,region=25%:100% photo.jpg
```

## pull

Drag pixels around by hand: strokes drawn on the photo pull what is under the brush along with them.

A jam made of strokes rather than settings, like Photoshop's Liquify forward warp: each stroke drags the pixels under the brush along its path, strongest at the center. Strokes are drawn in the GUI (or written as `[[jam.pull]]` tables in a setlist: `size` as a share of the photo's longer side, `strength` 0 to 1, and `points` as x, y shares of the photo); added on the command line, the jam has none and changes nothing. `sampling=pixels` keeps hard pixel edges; `smooth` blends neighbors, as Liquify does. Placement (`region`, `hits`, `len`) does not apply: the strokes are the placement. Opacity and a mask do, so a pull can be taken back from part of the picture.

Version: 1.

A pixel effect: it works on whole RGB pixels, so the encoding and channels do not apply.

Drawn by hand: no seed, and placement (`region`, `hits`, `len`) does not apply.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `sampling` | `pixels` | pixels keeps hard pixel edges; smooth blends neighbors |

Example:

```
glitchrx --setlist pulled.toml photo.jpg
```

## collage

Copy a piece of the photo and place it again, moved, scaled, turned or flipped.

A jam made of outlines and their copies rather than settings. An outline is one of the setlist's named masks, so any mask tool can draw it, and a feather gives a soft-edged piece; the original stays where it is. The piece is a `[[piece]]` table in the setlist, which names its mask and lists its copies, and the jam names its pieces with `pieces = [1, 2]`; `order` says which copy lies on which. Added on the command line, the jam has none and changes nothing. A mask on a later jam can follow the piece (`shape = "piece"`), its copies or its original. Placement (`region`, `hits`, `len`) does not apply. Opacity and a mask do: the mask limits where the copies land.

Version: 1.

A pixel effect: it works on whole RGB pixels, so the encoding and channels do not apply.

Drawn by hand: no seed, and placement (`region`, `hits`, `len`) does not apply.

| Parameter | Default | Meaning |
| --- | --- | --- |

Example:

```
glitchrx --setlist collage.toml photo.jpg
```

## text

Put words on the picture, in a font and a color.

The words, their font, size, place and color are the jam's `[jam.text]` table rather than settings. They take a little Markdown: `**bold**`, `*italic*`, `#` headings, and `-` or `1.` lists. The jams after it work on the words as on the rest of the picture. Added on the command line, the jam has none and changes nothing. Placement (`region`, `hits`, `len`) does not apply. Opacity and a mask do. To have a jam work through the letters instead, give its mask a part of letters (`shape = "text"`).

Version: 1.

A pixel effect: it works on whole RGB pixels, so the encoding and channels do not apply.

Drawn by hand: no seed, and placement (`region`, `hits`, `len`) does not apply.

| Parameter | Default | Meaning |
| --- | --- | --- |

Example:

```
glitchrx --setlist words.toml photo.jpg
```

## shape

Put a rectangle, an ellipse or a drawn shape on the picture.

The shape, its place, its fill and its border are the jam's `[jam.shape]` table rather than settings. It is filled with a color or a gradient, or is only a border. The jams after it work on it as on the rest of the picture. Added on the command line, the jam has none and changes nothing. Placement (`region`, `hits`, `len`) does not apply. Opacity and a mask do. To have a jam work inside a shape instead, give its mask that shape.

Version: 1.

A pixel effect: it works on whole RGB pixels, so the encoding and channels do not apply.

Drawn by hand: no seed, and placement (`region`, `hits`, `len`) does not apply.

| Parameter | Default | Meaning |
| --- | --- | --- |

Example:

```
glitchrx --setlist shapes.toml photo.jpg
```

## lighting

Bring back or lift the highlights and shadows, and set the white and black point.

`highlights` and `shadows` bend the tones above and below the middle, and leave black, white and the middle alone. `whites` and `blacks` move the ends themselves. Each works on red, green and blue alike, as a curve does. photoRx has the same step, with the same result.

Version: 1.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `highlights` | `0` | the bright tones: down brings detail back, up brightens them |
| `shadows` | `0` | the dark tones: up opens them, down deepens them |
| `whites` | `0` | the white point: up clips the brightest tones sooner, down holds white back |
| `blacks` | `0` | the black point: down deepens the darkest tones, up fades black to gray |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --lighting highlights=-40,shadows=30 photo.jpg
```

## levels

Set the black point, white point and midtone gamma.

Input values at or below `black` become `out_black`, at or above `white` become `out_white`, and the range between is stretched to fit. `gamma` bends the middle: above 1 lightens the midtones, below 1 darkens them. Each color has levels of its own as well (`red_black`, `blue_gamma`, ...), applied after them, which shifts the color balance.

Version: 3.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `black` | `0` | input black point: this value and below become out_black |
| `white` | `255` | input white point: this value and above become out_white |
| `gamma` | `1` | midtones: above 1 lighter, below 1 darker |
| `out_black` | `0` | darkest output value |
| `out_white` | `255` | lightest output value (below out_black inverts) |
| `red_black` | `0` | Red: input black point: this value and below become out_black |
| `red_white` | `255` | Red: input white point: this value and above become out_white |
| `red_gamma` | `1` | Red: midtones: above 1 lighter, below 1 darker |
| `red_out_black` | `0` | Red: darkest output value |
| `red_out_white` | `255` | Red: lightest output value (below out_black inverts) |
| `green_black` | `0` | Green: input black point: this value and below become out_black |
| `green_white` | `255` | Green: input white point: this value and above become out_white |
| `green_gamma` | `1` | Green: midtones: above 1 lighter, below 1 darker |
| `green_out_black` | `0` | Green: darkest output value |
| `green_out_white` | `255` | Green: lightest output value (below out_black inverts) |
| `blue_black` | `0` | Blue: input black point: this value and below become out_black |
| `blue_white` | `255` | Blue: input white point: this value and above become out_white |
| `blue_gamma` | `1` | Blue: midtones: above 1 lighter, below 1 darker |
| `blue_out_black` | `0` | Blue: darkest output value |
| `blue_out_white` | `255` | Blue: lightest output value (below out_black inverts) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --levels black=20,white=230,gamma=1.2,blue_out_black=16 photo.jpg
```

## curves

Reshape the tones with a curve through a few points.

`points` lists `IN:OUT` pairs from 0 to 255, inputs rising, joined by `/`. The default `0:0/255:255` changes nothing; `0:0/64:52/192:204/255:255` is a gentle S that adds contrast, and `0:255/255:0` is a negative. The curve passes smoothly through every point without overshooting. `red_points`, `green_points` and `blue_points` are curves of their own for each color, applied after it.

Version: 3.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `points` | `0:0/255:255` | IN:OUT pairs, 0 to 255, inputs rising, joined by / |
| `red_points` | `0:0/255:255` | Red: IN:OUT pairs, 0 to 255, inputs rising, joined by / |
| `green_points` | `0:0/255:255` | Green: IN:OUT pairs, 0 to 255, inputs rising, joined by / |
| `blue_points` | `0:0/255:255` | Blue: IN:OUT pairs, 0 to 255, inputs rising, joined by / |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --curves points=0:0/64:52/192:204/255:255,blue_points=0:20/128:150/255:235 photo.jpg
```

## hsl

Turn the hues, and change saturation and lightness.

`hue`, `saturation` and `lightness` change every color; each family of colors has its own three as well (`reds_hue`, `blues_saturation`, ...), fading softly into the neighboring ones, with greys left alone. The families apply first, then the three for every color. `hue` turns the colors round the color wheel, in degrees (120 makes red green, green blue and blue red). `saturation` from -100 (grey) to 100 (twice as vivid, clipping at full). `lightness` from -100 (darker) to 100 (lighter): with `lighten=soft` the midtones move most, and black and white stay; with `lighten=flat` every tone moves the same share of its way, reaching black at -100 and white at 100. Greys stay grey under hue and saturation.

Version: 4.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `hue` | `0` | turn the colors round the wheel, in degrees |
| `saturation` | `0` | -100 grey, 0 unchanged, 100 twice as vivid |
| `lightness` | `0` | darker below 0, lighter above |
| `reds_hue` | `0` | Reds: turn the colors round the wheel, in degrees |
| `reds_saturation` | `0` | Reds: -100 grey, 0 unchanged, 100 twice as vivid |
| `reds_lightness` | `0` | Reds: darker below 0, lighter above |
| `yellows_hue` | `0` | Yellows: turn the colors round the wheel, in degrees |
| `yellows_saturation` | `0` | Yellows: -100 grey, 0 unchanged, 100 twice as vivid |
| `yellows_lightness` | `0` | Yellows: darker below 0, lighter above |
| `greens_hue` | `0` | Greens: turn the colors round the wheel, in degrees |
| `greens_saturation` | `0` | Greens: -100 grey, 0 unchanged, 100 twice as vivid |
| `greens_lightness` | `0` | Greens: darker below 0, lighter above |
| `cyans_hue` | `0` | Cyans: turn the colors round the wheel, in degrees |
| `cyans_saturation` | `0` | Cyans: -100 grey, 0 unchanged, 100 twice as vivid |
| `cyans_lightness` | `0` | Cyans: darker below 0, lighter above |
| `blues_hue` | `0` | Blues: turn the colors round the wheel, in degrees |
| `blues_saturation` | `0` | Blues: -100 grey, 0 unchanged, 100 twice as vivid |
| `blues_lightness` | `0` | Blues: darker below 0, lighter above |
| `magentas_hue` | `0` | Magentas: turn the colors round the wheel, in degrees |
| `magentas_saturation` | `0` | Magentas: -100 grey, 0 unchanged, 100 twice as vivid |
| `magentas_lightness` | `0` | Magentas: darker below 0, lighter above |
| `lighten` | `soft` | Lightness moves the midtones most (soft), or every tone alike (flat) |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --hsl saturation=-50,reds_saturation=40,blues_hue=-20 photo.jpg
```

## balance

Tint the shadows, midtones and highlights.

Each range of tones has its own three sliders: push it towards red or cyan (`shadows_red`), green or magenta, blue or yellow (-100 to 100; at 100 a full-weight pixel moves by about 100 of 255). Warm highlights and cool shadows are one jam. `luminosity=keep` restores each pixel's brightness so only the color changes.

Version: 3.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `shadows_red` | `0` | Shadows: towards red; below 0 towards cyan |
| `shadows_green` | `0` | Shadows: towards green; below 0 towards magenta |
| `shadows_blue` | `0` | Shadows: towards blue; below 0 towards yellow |
| `midtones_red` | `0` | Midtones: towards red; below 0 towards cyan |
| `midtones_green` | `0` | Midtones: towards green; below 0 towards magenta |
| `midtones_blue` | `0` | Midtones: towards blue; below 0 towards yellow |
| `highlights_red` | `0` | Highlights: towards red; below 0 towards cyan |
| `highlights_green` | `0` | Highlights: towards green; below 0 towards magenta |
| `highlights_blue` | `0` | Highlights: towards blue; below 0 towards yellow |
| `luminosity` | `keep` | keep each pixel's brightness, so only the color changes |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --balance shadows_blue=30,highlights_red=20,highlights_blue=-20 photo.jpg
```

## channelmixer

Make red, green and blue anew, each from a mix of all three.

Each tab is a channel being made, and its sliders say how much of the photo's red, green and blue go into it, in percent. Red made of 100 red and nothing else is the photo as it is. Every color moves together, so strong changes still look of a piece: in Blue, trade some of the blue for green to turn blue skies teal; in Red, add green for warmer foliage. With `grays` on keep, whites, grays and blacks stay as they are; on free, shares that do not add up to 100 tint the whole photo. photoRx has the same step, with the same result.

Version: 1.

An adjustment: a photo tool rather than a glitch. It works on whole RGB pixels, so the encoding and channels do not apply; masks, opacity and placement do, as for any jam.

The seed only picks where hits land, so it has no effect with `hits=0`.

| Parameter | Default | Meaning |
| --- | --- | --- |
| `red_red` | `100` | red: how much of the photo's red goes in |
| `red_green` | `0` | red: how much of the photo's green goes in |
| `red_blue` | `0` | red: how much of the photo's blue goes in |
| `green_red` | `0` | green: how much of the photo's red goes in |
| `green_green` | `100` | green: how much of the photo's green goes in |
| `green_blue` | `0` | green: how much of the photo's blue goes in |
| `blue_red` | `0` | blue: how much of the photo's red goes in |
| `blue_green` | `0` | blue: how much of the photo's green goes in |
| `blue_blue` | `100` | blue: how much of the photo's blue goes in |
| `grays` | `keep` | keep: grays stay gray; free: shares that do not add up to 100 tint the photo |
| `region` | `0%:100%` | where hits may land, START:END; percent of the image runs top to bottom |
| `hits` | `0` | number of windows at seeded places; 0 = one window over the whole region |
| `len` | `10%` | length of each window (%, rows, px or bytes); unused when hits=0 |

Example:

```
glitchrx --channelmixer blue_green=40,blue_blue=60 photo.jpg
```

