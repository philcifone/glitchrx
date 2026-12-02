# glitchRx speed, 16 threads, all used (final: channels, kept masks)
Picture: 6000x4000 (24 MP); 4K work size 3840x2560; preview 1600x1067.
## 1. Every effect at its defaults
| Effect | Group | Full | 4K | Preview | Full, RGB |
|---|---|---:|---:|---:|---:|
| chorus | Audio | 1.53 s | 624 ms | 107 ms | 548 ms |
| phaser | Audio | 1.34 s | 551 ms | 95 ms | 489 ms |
| wahwah | Audio | 1.12 s | 460 ms | 80 ms | 411 ms |
| reverb | Audio | 1.01 s | 414 ms | 71 ms | 379 ms |
| basstreble | Filter | 790 ms | 322 ms | 56 ms | 304 ms |
| highpass | Filter | 787 ms | 321 ms | 56 ms | 299 ms |
| lowpass | Filter | 784 ms | 321 ms | 56 ms | 299 ms |
| flanger | Audio | 739 ms | 300 ms | 52 ms | 284 ms |
| speed | Audio | 672 ms | 281 ms | 48 ms | 670 ms |
| delay | Audio | 653 ms | 267 ms | 46 ms | 259 ms |
| noise | Data | 467 ms | 191 ms | 33 ms | 191 ms |
| bandpass | Filter | 454 ms | 184 ms | 32 ms | 182 ms |
| notch | Filter | 450 ms | 183 ms | 32 ms | 183 ms |
| tone | Data | 419 ms | 167 ms | 30 ms | 169 ms |
| ringmod | Audio | 379 ms | 155 ms | 27 ms | 162 ms |
| tremolo | Audio | 376 ms | 154 ms | 27 ms | 162 ms |
| echo | Audio | 375 ms | 154 ms | 27 ms | 158 ms |
| pixelsort | Pixel | 62 ms | 27 ms | 4.0 ms | same |
| distort | Audio | 61 ms | 25 ms | 4.6 ms | 62 ms |
| bitcrush | Data | 52 ms | 22 ms | 3.9 ms | 53 ms |
| hsl | Adjust | 41 ms | 17 ms | 3.5 ms | same |
| amplify | Audio | 34 ms | 14 ms | 2.8 ms | 35 ms |
| invert | Data | 34 ms | 14 ms | 2.5 ms | 35 ms |
| balance | Adjust | 25 ms | 10 ms | 2.2 ms | same |
| shuffle | Data | 21 ms | 7.9 ms | 1.2 ms | 21 ms |
| shift | Data | 5.7 ms | 2.9 ms | 0.2 ms | 5.8 ms |
| backwards | Data | 3.7 ms | 1.4 ms | 0.2 ms | 20 ms |
| stutter | Audio | 3.0 ms | 1.2 ms | 11 ms | 2.8 ms |
| levels | Adjust | 2.8 ms | 1.0 ms | 0.2 ms | same |
| curves | Adjust | 2.6 ms | 1.1 ms | 0.2 ms | same |
## 2. Masks and opacity (Full)
| Jam | Plain | Opacity 50% | Gradient mask | Brush mask |
|---|---:|---:|---:|---:|
| invert | 35 ms | 66 ms | 56 ms | 53 ms |
| echo | 379 ms | 429 ms | 396 ms | 393 ms |
## 3. Opening and exporting (Full)
| Step | Time | Size |
|---|---:|---:|
| Decode a 24 MP JPEG | 91 ms | 10.8 MB |
| Encode TIFF | 8.6 ms | 72.0 MB |
| Encode PNG | 101 ms | 55.4 MB |
| Encode JPEG q95 | 78 ms | 10.8 MB |
| Encode WebP q90 | 1.64 s | 6.7 MB |
| Encode WebP lossless | 6.47 s | 16.6 MB |
| Encode AVIF speed 6 | 6.58 s | 3.3 MB |
## 4. A 12-jam setlist, jam by jam
**12 jams**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 312 ms | 27 ms |
| 2 | levels | 2.8 ms | 0.2 ms |
| 3 | curves | 2.8 ms | 0.3 ms |
| 4 | pixelsort | 35 ms | 2.3 ms |
| 5 | flanger | 290 ms | 19 ms |
| 6 | echo | 160 ms | 12 ms |
| 7 | reverb (50%) | 448 ms | 32 ms |
| 8 | phaser | 492 ms | 35 ms |
| 9 | distort | 58 ms | 5.4 ms |
| 10 | hsl | 38 ms | 3.4 ms |
| 11 | lowpass (masked) | 344 ms | 23 ms |
| 12 | chorus | 557 ms | 40 ms |
| | **All jams** | **2.74 s** | **199 ms** |
| | canvas + finish (6000x4000) | 5.8 ms | |
## 5. Setlists from site/src/generated/gallery
**creek/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 22 ms | 22 ms |
| 2 | pixelsort | 1.7 ms | 1.7 ms |
| 3 | invert | 0.5 ms | 0.5 ms |
| 4 | levels | 0.1 ms | 0.1 ms |
| | **All jams** | **25 ms** | **25 ms** |
| | canvas + finish (1024x682) | 22 ms | |
**img-3275/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 2.8 ms | 0.3 ms |
| 2 | distort | 80 ms | 7.0 ms |
| 3 | pixelsort | 66 ms | 4.3 ms |
| 4 | basstreble | 462 ms | 35 ms |
| | **All jams** | **611 ms** | **47 ms** |
| | canvas + finish (6000x4000) | 5.8 ms | |
**night-6586/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | curves | 0.2 ms | 0.1 ms |
| 2 | levels | 0.1 ms | 0.2 ms |
| 3 | hsl | 1.8 ms | 1.9 ms |
| 4 | pixelsort | 1.8 ms | 1.8 ms |
| 5 | delay (masked) | 8.3 ms | 8.0 ms |
| 6 | levels (masked) | 0.6 ms | 0.5 ms |
| 7 | invert (masked) | 3.0 ms | 2.8 ms |
| 8 | backwards (masked) | 0.9 ms | 0.9 ms |
| | **All jams** | **17 ms** | **16 ms** |
| | canvas + finish (1024x682) | 22 ms | |
**night-8910/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 2.9 ms | 0.3 ms |
| 2 | distort | 60 ms | 5.2 ms |
| 3 | hsl | 42 ms | 3.8 ms |
| 4 | highpass (masked) (21%) | 157 ms | 9.5 ms |
| | **All jams** | **262 ms** | **19 ms** |
| | canvas + finish (6000x4000) | 5.9 ms | |
**nyc-9611/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 314 ms | 27 ms |
| 2 | levels | 2.6 ms | 0.2 ms |
| 3 | levels (masked) | 44 ms | 2.1 ms |
| 4 | distort (75%) | 94 ms | 5.4 ms |
| 5 | invert | 2.8 ms | 0.2 ms |
| 6 | curves | 2.8 ms | 0.2 ms |
| 7 | pixelsort | 55 ms | 3.6 ms |
| 8 | flanger (25%) | 355 ms | 24 ms |
| 9 | hsl | 48 ms | 4.3 ms |
| 10 | curves (masked) | 34 ms | 2.7 ms |
| 11 | lowpass (masked) (39%) | 337 ms | 24 ms |
| | **All jams** | **1.29 s** | **94 ms** |
| | canvas + finish (6000x4000) | 5.9 ms | |
**nyc-9611/2.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | chorus | 398 ms | 61 ms |
| 2 | bandpass | 125 ms | 21 ms |
| | **All jams** | **523 ms** | **82 ms** |
| | canvas + finish (4096x2730) | 83 ms | |
**penn-6384/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 147 ms | 28 ms |
| 2 | levels | 1.3 ms | 0.3 ms |
| 3 | levels (masked) | 19 ms | 1.9 ms |
| 4 | distort (75%) | 41 ms | 5.7 ms |
| 5 | invert | 1.2 ms | 0.2 ms |
| 6 | curves | 1.3 ms | 0.3 ms |
| 7 | pixelsort | 22 ms | 3.3 ms |
| 8 | flanger (25%) | 161 ms | 24 ms |
| 9 | hsl | 23 ms | 4.2 ms |
| 10 | curves (masked) | 22 ms | 2.5 ms |
| 11 | lowpass (masked) (39%) | 162 ms | 24 ms |
| | **All jams** | **601 ms** | **95 ms** |
| | canvas + finish (5813x3875) | 116 ms | |
**penn-6423/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 147 ms | 27 ms |
| 2 | levels | 1.3 ms | 0.3 ms |
| 3 | invert | 1.1 ms | 0.2 ms |
| 4 | curves | 1.2 ms | 0.2 ms |
| 5 | pixelsort | 7.5 ms | 1.2 ms |
| 6 | pixelsort | 31 ms | 4.4 ms |
| 7 | flanger (25%) | 165 ms | 24 ms |
| 8 | lowpass (masked) | 184 ms | 28 ms |
| | **All jams** | **537 ms** | **84 ms** |
| | canvas + finish (4096x2730) | 82 ms | |
**penn-6433/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 147 ms | 27 ms |
| 2 | levels | 1.2 ms | 0.3 ms |
| 3 | levels (masked) | 14 ms | 1.2 ms |
| 4 | invert | 1.2 ms | 0.2 ms |
| 5 | curves | 1.3 ms | 0.2 ms |
| 6 | pixelsort | 24 ms | 3.6 ms |
| 7 | flanger (25%) | 165 ms | 24 ms |
| 8 | reverb (masked) | 208 ms | 31 ms |
| 9 | hsl | 16 ms | 3.5 ms |
| | **All jams** | **578 ms** | **91 ms** |
| | canvas + finish (6000x4000) | 104 ms | |
**pennsylvania-2022/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 347 ms | 54 ms |
| 2 | pixelsort | 32 ms | 4.5 ms |
| 3 | invert | 5.7 ms | 1.0 ms |
| 4 | levels | 1.1 ms | 0.2 ms |
| 5 | curves | 1.3 ms | 0.2 ms |
| 6 | hsl | 17 ms | 3.4 ms |
| 7 | hsl | 21 ms | 3.8 ms |
| | **All jams** | **425 ms** | **67 ms** |
| | canvas + finish (6000x4000) | 100 ms | |
Took 135 s in all.
