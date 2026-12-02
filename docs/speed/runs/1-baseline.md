# glitchRx speed, 16 threads available, one used (before any change)
Picture: 6000x4000 (24 MP); 4K work size 3840x2560; preview 1600x1067.
## 1. Every effect at its defaults
| Effect | Group | Full | 4K | Preview | Full, RGB |
|---|---|---:|---:|---:|---:|
| chorus | Audio | 8.14 s | 3.35 s | 603 ms | 8.28 s |
| flanger | Audio | 2.65 s | 1.09 s | 189 ms | 2.66 s |
| tone | Data | 1.73 s | 713 ms | 124 ms | 1.74 s |
| ringmod | Audio | 1.72 s | 702 ms | 121 ms | 1.71 s |
| tremolo | Audio | 1.70 s | 696 ms | 120 ms | 1.71 s |
| phaser | Audio | 1.30 s | 529 ms | 92 ms | 1.29 s |
| wahwah | Audio | 1.08 s | 441 ms | 77 ms | 1.08 s |
| reverb | Audio | 975 ms | 394 ms | 69 ms | 983 ms |
| basstreble | Filter | 751 ms | 308 ms | 53 ms | 752 ms |
| lowpass | Filter | 744 ms | 304 ms | 53 ms | 744 ms |
| highpass | Filter | 743 ms | 304 ms | 53 ms | 743 ms |
| delay | Audio | 622 ms | 254 ms | 44 ms | 621 ms |
| speed | Audio | 551 ms | 232 ms | 39 ms | 551 ms |
| pixelsort | Pixel | 526 ms | 209 ms | 34 ms | same |
| bitcrush | Data | 462 ms | 189 ms | 33 ms | 476 ms |
| distort | Audio | 446 ms | 182 ms | 32 ms | 443 ms |
| noise | Data | 415 ms | 170 ms | 29 ms | 413 ms |
| bandpass | Filter | 407 ms | 167 ms | 29 ms | 407 ms |
| notch | Filter | 406 ms | 166 ms | 29 ms | 407 ms |
| hsl | Adjust | 350 ms | 144 ms | 25 ms | same |
| echo | Audio | 329 ms | 135 ms | 23 ms | 329 ms |
| balance | Adjust | 316 ms | 129 ms | 22 ms | same |
| invert | Data | 295 ms | 126 ms | 22 ms | 294 ms |
| amplify | Audio | 294 ms | 121 ms | 21 ms | 295 ms |
| shuffle | Data | 21 ms | 7.7 ms | 1.1 ms | 21 ms |
| curves | Adjust | 18 ms | 7.3 ms | 1.3 ms | same |
| levels | Adjust | 18 ms | 7.3 ms | 1.3 ms | same |
| shift | Data | 5.7 ms | 2.9 ms | 0.2 ms | 5.6 ms |
| backwards | Data | 3.6 ms | 1.4 ms | 0.2 ms | 22 ms |
| stutter | Audio | 2.7 ms | 0.8 ms | 11 ms | 2.7 ms |
## 2. Masks and opacity (Full)
| Jam | Plain | Opacity 50% | Gradient mask | Brush mask |
|---|---:|---:|---:|---:|
| invert | 299 ms | 433 ms | 420 ms | 390 ms |
| echo | 331 ms | 910 ms | 449 ms | 412 ms |
## 3. Opening and exporting (Full)
| Step | Time | Size |
|---|---:|---:|
| Decode a 24 MP JPEG | 90 ms | 10.8 MB |
| Encode TIFF | 7.7 ms | 72.0 MB |
| Encode PNG | 97 ms | 55.4 MB |
| Encode JPEG q95 | 77 ms | 10.8 MB |
| Encode WebP q90 | 1.65 s | 6.7 MB |
| Encode WebP lossless | 6.50 s | 16.6 MB |
| Encode AVIF speed 6 | 6.51 s | 3.3 MB |
## 4. A 12-jam setlist, jam by jam
**12 jams**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 3.69 s | 262 ms |
| 2 | levels | 18 ms | 1.2 ms |
| 3 | curves | 18 ms | 1.3 ms |
| 4 | pixelsort | 265 ms | 16 ms |
| 5 | flanger | 2.66 s | 180 ms |
| 6 | echo | 333 ms | 24 ms |
| 7 | reverb (50%) | 1.26 s | 89 ms |
| 8 | phaser | 1.30 s | 92 ms |
| 9 | distort | 416 ms | 30 ms |
| 10 | hsl | 339 ms | 25 ms |
| 11 | lowpass (masked) | 933 ms | 61 ms |
| 12 | chorus | 8.12 s | 576 ms |
| | **All jams** | **19.35 s** | **1.36 s** |
| | canvas + finish (6000x4000) | 5.8 ms | |

## 5. Setlists from site/src/generated/gallery
**creek/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 89 ms | 191 ms |
| 2 | pixelsort | 15 ms | 36 ms |
| 3 | invert | 2.3 ms | 5.8 ms |
| 4 | levels | 0.5 ms | 1.3 ms |
| | **All jams** | **106 ms** | **234 ms** |
| | canvas + finish (1024x682) | 23 ms | |
**img-3275/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 18 ms | 1.2 ms |
| 2 | distort | 488 ms | 35 ms |
| 3 | pixelsort | 544 ms | 36 ms |
| 4 | basstreble | 1.15 s | 83 ms |
| | **All jams** | **2.20 s** | **155 ms** |
| | canvas + finish (6000x4000) | 6.0 ms | |
**night-6586/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | curves | 0.5 ms | 1.3 ms |
| 2 | levels | 0.5 ms | 1.3 ms |
| 3 | hsl | 8.6 ms | 21 ms |
| 4 | pixelsort | 14 ms | 31 ms |
| 5 | delay (masked) | 19 ms | 47 ms |
| 6 | levels (masked) | 1.8 ms | 5.3 ms |
| 7 | invert (masked) | 15 ms | 39 ms |
| 8 | backwards (masked) | 31 ms | 75 ms |
| | **All jams** | **91 ms** | **221 ms** |
| | canvas + finish (1024x682) | 21 ms | |
**night-8910/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 18 ms | 1.2 ms |
| 2 | distort | 436 ms | 31 ms |
| 3 | hsl | 390 ms | 28 ms |
| 4 | highpass (masked) (21%) | 734 ms | 40 ms |
| | **All jams** | **1.58 s** | **100 ms** |
| | canvas + finish (6000x4000) | 5.7 ms | |
**nyc-9611/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 3.72 s | 267 ms |
| 2 | levels | 18 ms | 1.3 ms |
| 3 | levels (masked) | 1.87 s | 124 ms |
| 4 | distort (75%) | 571 ms | 41 ms |
| 5 | invert | 18 ms | 1.3 ms |
| 6 | curves | 18 ms | 1.3 ms |
| 7 | pixelsort | 448 ms | 29 ms |
| 8 | flanger (25%) | 3.04 s | 216 ms |
| 9 | hsl | 498 ms | 36 ms |
| 10 | curves (masked) | 1.84 s | 123 ms |
| 11 | lowpass (masked) (39%) | 2.29 s | 156 ms |
| | **All jams** | **14.33 s** | **995 ms** |
| | canvas + finish (6000x4000) | 6.2 ms | |
**nyc-9611/2.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | chorus | 6.14 s | 939 ms |
| 2 | bandpass | 290 ms | 51 ms |
| | **All jams** | **6.43 s** | **990 ms** |
| | canvas + finish (4096x2730) | 79 ms | |
**penn-6384/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 1.73 s | 264 ms |
| 2 | levels | 8.6 ms | 1.3 ms |
| 3 | levels (masked) | 809 ms | 125 ms |
| 4 | distort (75%) | 273 ms | 40 ms |
| 5 | invert | 8.6 ms | 1.3 ms |
| 6 | curves | 8.6 ms | 1.3 ms |
| 7 | pixelsort | 202 ms | 24 ms |
| 8 | flanger (25%) | 1.44 s | 217 ms |
| 9 | hsl | 215 ms | 33 ms |
| 10 | curves (masked) | 810 ms | 125 ms |
| 11 | lowpass (masked) (39%) | 1.03 s | 157 ms |
| | **All jams** | **6.53 s** | **989 ms** |
| | canvas + finish (5813x3875) | 106 ms | |
**penn-6423/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 1.74 s | 262 ms |
| 2 | levels | 8.5 ms | 1.3 ms |
| 3 | invert | 8.8 ms | 1.3 ms |
| 4 | curves | 8.6 ms | 1.3 ms |
| 5 | pixelsort | 78 ms | 12 ms |
| 6 | pixelsort | 307 ms | 36 ms |
| 7 | flanger (25%) | 1.41 s | 214 ms |
| 8 | lowpass (masked) | 1.92 s | 295 ms |
| | **All jams** | **5.49 s** | **823 ms** |
| | canvas + finish (4096x2730) | 80 ms | |
**penn-6433/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 1.73 s | 261 ms |
| 2 | levels | 8.6 ms | 1.3 ms |
| 3 | levels (masked) | 545 ms | 84 ms |
| 4 | invert | 8.6 ms | 1.3 ms |
| 5 | curves | 8.6 ms | 1.3 ms |
| 6 | pixelsort | 224 ms | 34 ms |
| 7 | flanger (25%) | 1.40 s | 213 ms |
| 8 | reverb (masked) | 1.46 s | 228 ms |
| 9 | hsl | 139 ms | 22 ms |
| | **All jams** | **5.52 s** | **846 ms** |
| | canvas + finish (6000x4000) | 97 ms | |
**pennsylvania-2022/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 1.25 s | 191 ms |
| 2 | pixelsort | 331 ms | 39 ms |
| 3 | invert | 38 ms | 5.7 ms |
| 4 | levels | 8.6 ms | 1.3 ms |
| 5 | curves | 8.5 ms | 1.3 ms |
| 6 | hsl | 156 ms | 24 ms |
| 7 | hsl | 191 ms | 30 ms |
| | **All jams** | **1.98 s** | **292 ms** |
| | canvas + finish (6000x4000) | 97 ms | |
Took 171 s in all.
