# glitchRx speed, 16 threads, all used (after the oscillator table and the first threads)
Picture: 6000x4000 (24 MP); 4K work size 3840x2560; preview 1600x1067.
## 1. Every effect at its defaults
| Effect | Group | Full | 4K | Preview | Full, RGB |
|---|---|---:|---:|---:|---:|
| chorus | Audio | 1.56 s | 645 ms | 110 ms | 1.53 s |
| phaser | Audio | 1.36 s | 554 ms | 96 ms | 1.36 s |
| wahwah | Audio | 1.12 s | 458 ms | 80 ms | 1.12 s |
| reverb | Audio | 1.04 s | 420 ms | 73 ms | 1.01 s |
| highpass | Filter | 807 ms | 338 ms | 57 ms | 814 ms |
| basstreble | Filter | 797 ms | 326 ms | 56 ms | 799 ms |
| lowpass | Filter | 793 ms | 325 ms | 56 ms | 795 ms |
| flanger | Audio | 748 ms | 307 ms | 53 ms | 743 ms |
| delay | Audio | 684 ms | 280 ms | 48 ms | 672 ms |
| speed | Audio | 675 ms | 281 ms | 48 ms | 675 ms |
| noise | Data | 470 ms | 192 ms | 33 ms | 467 ms |
| bandpass | Filter | 449 ms | 264 ms | 52 ms | 462 ms |
| notch | Filter | 446 ms | 182 ms | 32 ms | 445 ms |
| tone | Data | 396 ms | 161 ms | 29 ms | 414 ms |
| ringmod | Audio | 393 ms | 161 ms | 28 ms | 390 ms |
| tremolo | Audio | 390 ms | 165 ms | 29 ms | 399 ms |
| echo | Audio | 387 ms | 158 ms | 28 ms | 394 ms |
| pixelsort | Pixel | 62 ms | 25 ms | 4.4 ms | same |
| distort | Audio | 60 ms | 27 ms | 4.6 ms | 62 ms |
| bitcrush | Data | 54 ms | 22 ms | 4.0 ms | 55 ms |
| hsl | Adjust | 42 ms | 17 ms | 3.4 ms | same |
| invert | Data | 37 ms | 15 ms | 2.6 ms | 37 ms |
| amplify | Audio | 36 ms | 15 ms | 2.6 ms | 38 ms |
| balance | Adjust | 25 ms | 10 ms | 2.2 ms | same |
| shuffle | Data | 20 ms | 7.9 ms | 1.2 ms | 20 ms |
| shift | Data | 5.8 ms | 2.9 ms | 0.2 ms | 5.8 ms |
| backwards | Data | 3.6 ms | 1.5 ms | 0.3 ms | 20 ms |
| stutter | Audio | 2.7 ms | 1.2 ms | 12 ms | 3.0 ms |
| levels | Adjust | 2.6 ms | 1.2 ms | 0.2 ms | same |
| curves | Adjust | 2.5 ms | 1.2 ms | 0.2 ms | same |
## 2. Masks and opacity (Full)
| Jam | Plain | Opacity 50% | Gradient mask | Brush mask |
|---|---:|---:|---:|---:|
| invert | 37 ms | 69 ms | 81 ms | 77 ms |
| echo | 378 ms | 426 ms | 434 ms | 426 ms |
## 3. Opening and exporting (Full)
| Step | Time | Size |
|---|---:|---:|
| Decode a 24 MP JPEG | 92 ms | 10.8 MB |
| Encode TIFF | 8.5 ms | 72.0 MB |
| Encode PNG | 101 ms | 55.4 MB |
| Encode JPEG q95 | 77 ms | 10.8 MB |
| Encode WebP q90 | 1.65 s | 6.7 MB |
| Encode WebP lossless | 6.48 s | 16.6 MB |
| Encode AVIF speed 6 | 6.57 s | 3.3 MB |
## 4. A 12-jam setlist, jam by jam
**12 jams**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 311 ms | 27 ms |
| 2 | levels | 2.5 ms | 0.3 ms |
| 3 | curves | 2.5 ms | 0.3 ms |
| 4 | pixelsort | 34 ms | 2.4 ms |
| 5 | flanger | 752 ms | 49 ms |
| 6 | echo | 377 ms | 27 ms |
| 7 | reverb (50%) | 1.06 s | 75 ms |
| 8 | phaser | 1.37 s | 96 ms |
| 9 | distort | 59 ms | 5.3 ms |
| 10 | hsl | 38 ms | 3.3 ms |
| 11 | lowpass (masked) | 883 ms | 60 ms |
| 12 | chorus | 1.54 s | 109 ms |
| | **All jams** | **6.42 s** | **455 ms** |
| | canvas + finish (6000x4000) | 5.8 ms | |
## 5. Setlists from site/src/generated/gallery
**creek/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 22 ms | 22 ms |
| 2 | pixelsort | 1.7 ms | 1.7 ms |
| 3 | invert | 0.5 ms | 0.5 ms |
| 4 | levels | 0.1 ms | 0.1 ms |
| | **All jams** | **24 ms** | **24 ms** |
| | canvas + finish (1024x682) | 22 ms | |
**img-3275/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 2.6 ms | 0.3 ms |
| 2 | distort | 80 ms | 7.0 ms |
| 3 | pixelsort | 65 ms | 4.2 ms |
| 4 | basstreble | 1.18 s | 86 ms |
| | **All jams** | **1.33 s** | **97 ms** |
| | canvas + finish (6000x4000) | 5.6 ms | |
**night-6586/1.setlist.toml**: canvas 1024x682 (work size 1024)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | curves | 0.2 ms | 0.1 ms |
| 2 | levels | 0.1 ms | 0.1 ms |
| 3 | hsl | 1.8 ms | 1.8 ms |
| 4 | pixelsort | 1.7 ms | 1.7 ms |
| 5 | delay (masked) | 21 ms | 21 ms |
| 6 | levels (masked) | 1.2 ms | 1.2 ms |
| 7 | invert (masked) | 8.1 ms | 7.8 ms |
| 8 | backwards (masked) | 8.5 ms | 8.6 ms |
| | **All jams** | **42 ms** | **42 ms** |
| | canvas + finish (1024x682) | 22 ms | |
**night-8910/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | levels | 2.7 ms | 0.3 ms |
| 2 | distort | 60 ms | 5.3 ms |
| 3 | hsl | 43 ms | 4.3 ms |
| 4 | highpass (masked) (21%) | 542 ms | 27 ms |
| | **All jams** | **648 ms** | **37 ms** |
| | canvas + finish (6000x4000) | 5.9 ms | |
**nyc-9611/1.setlist.toml**: canvas 6000x4000
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 312 ms | 27 ms |
| 2 | levels | 2.5 ms | 0.3 ms |
| 3 | levels (masked) | 582 ms | 31 ms |
| 4 | distort (75%) | 73 ms | 5.5 ms |
| 5 | invert | 2.6 ms | 0.3 ms |
| 6 | curves | 2.5 ms | 0.3 ms |
| 7 | pixelsort | 56 ms | 4.3 ms |
| 8 | flanger (25%) | 770 ms | 55 ms |
| 9 | hsl | 48 ms | 4.3 ms |
| 10 | curves (masked) | 573 ms | 30 ms |
| 11 | lowpass (masked) (39%) | 1.31 s | 82 ms |
| | **All jams** | **3.73 s** | **240 ms** |
| | canvas + finish (6000x4000) | 5.8 ms | |
**nyc-9611/2.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | chorus | 1.11 s | 169 ms |
| 2 | bandpass | 305 ms | 53 ms |
| | **All jams** | **1.41 s** | **222 ms** |
| | canvas + finish (4096x2730) | 82 ms | |
**penn-6384/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 146 ms | 27 ms |
| 2 | levels | 1.4 ms | 0.2 ms |
| 3 | levels (masked) | 218 ms | 31 ms |
| 4 | distort (75%) | 40 ms | 5.5 ms |
| 5 | invert | 1.2 ms | 0.2 ms |
| 6 | curves | 1.3 ms | 0.2 ms |
| 7 | pixelsort | 23 ms | 3.1 ms |
| 8 | flanger (25%) | 377 ms | 57 ms |
| 9 | hsl | 23 ms | 4.1 ms |
| 10 | curves (masked) | 220 ms | 31 ms |
| 11 | lowpass (masked) (39%) | 566 ms | 84 ms |
| | **All jams** | **1.62 s** | **242 ms** |
| | canvas + finish (5813x3875) | 105 ms | |
**penn-6423/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 146 ms | 27 ms |
| 2 | levels | 1.3 ms | 0.3 ms |
| 3 | invert | 1.3 ms | 0.3 ms |
| 4 | curves | 1.3 ms | 0.3 ms |
| 5 | pixelsort | 7.9 ms | 1.2 ms |
| 6 | pixelsort | 32 ms | 4.4 ms |
| 7 | flanger (25%) | 380 ms | 57 ms |
| 8 | lowpass (masked) | 815 ms | 124 ms |
| | **All jams** | **1.39 s** | **214 ms** |
| | canvas + finish (4096x2730) | 82 ms | |
**penn-6433/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | invert | 147 ms | 27 ms |
| 2 | levels | 1.3 ms | 0.2 ms |
| 3 | levels (masked) | 139 ms | 21 ms |
| 4 | invert | 1.3 ms | 0.2 ms |
| 5 | curves | 1.3 ms | 0.3 ms |
| 6 | pixelsort | 24 ms | 3.6 ms |
| 7 | flanger (25%) | 378 ms | 57 ms |
| 8 | reverb (masked) | 777 ms | 118 ms |
| 9 | hsl | 17 ms | 3.3 ms |
| | **All jams** | **1.48 s** | **230 ms** |
| | canvas + finish (6000x4000) | 100 ms | |
**pennsylvania-2022/1.setlist.toml**: canvas 4096x2730 (work size 4096)
| # | Jam | Export | Preview |
|---:|---|---:|---:|
| 1 | flanger | 354 ms | 55 ms |
| 2 | pixelsort | 33 ms | 4.5 ms |
| 3 | invert | 5.9 ms | 1.0 ms |
| 4 | levels | 1.2 ms | 0.2 ms |
| 5 | curves | 1.2 ms | 0.2 ms |
| 6 | hsl | 18 ms | 3.5 ms |
| 7 | hsl | 21 ms | 3.9 ms |
| | **All jams** | **433 ms** | **68 ms** |
| | canvas + finish (6000x4000) | 100 ms | |
Took 202 s in all.
