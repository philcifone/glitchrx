//! How long glitchRx takes, piece by piece (0.4.2 phase 3a: measure before
//! changing anything). Not part of the gate, as it takes minutes:
//!
//! ```text
//! cargo test --release -p glitchrx-core --test speed -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Everything runs on a procedural 24 MP picture (6000 x 4000: smooth
//! gradients, edges and fine noise, so sorting thresholds and filters have
//! something to work on), the same on every run, so results compare
//! between machines and between versions. It prints Markdown tables:
//!
//! 1. every effect at its defaults (the whole picture), at Full, at a 4K
//!    work size and at a phone preview's size;
//! 2. what a mask and opacity add to a jam;
//! 3. decoding and each export format;
//! 4. a 12-jam setlist like the gallery's, jam by jam;
//! 5. with `GLITCHRX_SPEED_SETLISTS=DIR`, every `*.setlist.toml` under DIR
//!    (the site's gallery setlists, say, `site/src/generated/gallery`; a
//!    relative DIR is from the repository's top), jam by jam, at its own
//!    work size. `GLITCHRX_SPEED_ONLY_SETLISTS=1` skips 1 to 4.
//!
//! `GLITCHRX_SPEED_EFFECTS=chorus,flanger` times only those effects, in
//! table 1 alone: quick enough to run under a profiler (`perf record`).
//!
//! The FFT on its own (0.5.0): the whole 24 MP picture through the
//! short-time transform and back, changing nothing, at three frame sizes,
//! mono and RGB; the floor under every spectral effect:
//!
//! ```text
//! cargo test --release -p glitchrx-core --test speed fft -- --ignored --nocapture
//! ```
//!
//! Times are the median of three runs, or one run where a single run takes
//! over two seconds. The machine's other work shows in them: close what
//! you can, and compare runs on the same machine.

use std::path::Path;
use std::time::Instant;

use glitchrx_core::codec::{self, EncodeSettings, Format};
use glitchrx_core::effects::REGISTRY;
use glitchrx_core::recipe::NEVER;
use glitchrx_core::{Encoding, Raster, Recipe, Step, Units};

/// The full picture: 24 MP, as a 6000 x 4000 camera makes.
const FULL: (usize, usize) = (6000, 4000);

/// A deterministic test picture: a sky-to-ground gradient, a few hard
/// edges (stripes and a disc), and a little noise, so every effect has
/// smooth areas, edges and texture to work on.
fn picture(w: usize, h: usize) -> Raster {
    let mut bytes = vec![0u8; w * h * 3];
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for y in 0..h {
        for x in 0..w {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let noise = (seed % 24) as f64 - 12.0;
            let (fx, fy) = (x as f64 / w as f64, y as f64 / h as f64);
            let mut rgb = [40.0 + 160.0 * fy, 90.0 + 100.0 * fx, 220.0 - 150.0 * fy];
            // Stripes in the lower third, a bright disc up top.
            if fy > 0.66 && (x / (w / 40).max(1)).is_multiple_of(2) {
                rgb = [rgb[0] * 0.5, rgb[1] * 0.6, rgb[2] * 0.4];
            }
            let (dx, dy) = (fx - 0.7, (fy - 0.25) * h as f64 / w as f64);
            if dx * dx + dy * dy < 0.01 {
                rgb = [250.0, 230.0, 150.0];
            }
            let i = (y * w + x) * 3;
            for c in 0..3 {
                bytes[i + c] = (rgb[c] + noise).clamp(0.0, 255.0) as u8;
            }
        }
    }
    Raster::new(w, h, bytes)
}

/// Shrink to fit `side` on its longer side (nearest neighbour: only the
/// size matters here).
fn shrink(r: &Raster, side: usize) -> Raster {
    let s = side as f64 / r.width.max(r.height) as f64;
    let (w, h) = (
        (r.width as f64 * s).round() as usize,
        (r.height as f64 * s).round() as usize,
    );
    let mut bytes = vec![0u8; w * h * 3];
    for y in 0..h {
        let sy = (y * r.height / h).min(r.height - 1);
        for x in 0..w {
            let sx = (x * r.width / w).min(r.width - 1);
            let (i, j) = ((y * w + x) * 3, (sy * r.width + sx) * 3);
            bytes[i..i + 3].copy_from_slice(&r.bytes[j..j + 3]);
        }
    }
    Raster::new(w, h, bytes)
}

/// Milliseconds for `f`, each run on a fresh copy of `input` (the copy is
/// not timed): the median of three, or one run if it takes over 2 s.
fn time(input: &[u8], mut f: impl FnMut(&mut [u8])) -> f64 {
    let mut runs = Vec::new();
    for _ in 0..3 {
        let mut bytes = input.to_vec();
        let t = Instant::now();
        f(&mut bytes);
        runs.push(t.elapsed().as_secs_f64() * 1000.0);
        if runs[0] > 2000.0 {
            break;
        }
    }
    runs.sort_by(f64::total_cmp);
    runs[runs.len() / 2]
}

fn ms(v: f64) -> String {
    if v >= 1000.0 {
        format!("{:.2} s", v / 1000.0)
    } else if v >= 10.0 {
        format!("{v:.0} ms")
    } else {
        format!("{v:.1} ms")
    }
}

/// The three sizes a jam runs at: the export (Full), a 4K work size, and a
/// phone preview (1600 px, measured against the full picture, as the
/// server's previews are).
struct Sizes {
    full: Raster,
    k4: Raster,
    preview: Raster,
}

impl Sizes {
    fn new() -> Sizes {
        let full = picture(FULL.0, FULL.1);
        let k4 = shrink(&full, 3840);
        let preview = shrink(&full, 1600);
        Sizes { full, k4, preview }
    }

    fn units(&self) -> [(&Raster, Units); 3] {
        let preview = Units {
            full_width: self.full.width,
            full_height: self.full.height,
            width: self.preview.width,
            height: self.preview.height,
        };
        [
            (&self.full, Units::full(self.full.width, self.full.height)),
            (&self.k4, Units::full(self.k4.width, self.k4.height)),
            (&self.preview, preview),
        ]
    }

    /// One step at the three sizes, in ms.
    fn step(&self, step: &Step, encoding: Encoding, channels: usize) -> [f64; 3] {
        let prepared = step.prepare(encoding, channels).expect("prepare");
        self.units()
            .map(|(r, u)| time(&r.bytes, |b| prepared.apply(b, &u, NEVER).expect("apply")))
    }
}

#[test]
#[ignore]
fn speed() {
    let t0 = Instant::now();
    let sizes = Sizes::new();
    println!(
        "\n# glitchRx speed, {} threads\n",
        std::thread::available_parallelism().map_or(1, |n| n.get())
    );
    println!(
        "Picture: {}x{} (24 MP); 4K work size {}x{}; preview {}x{}.\n",
        sizes.full.width,
        sizes.full.height,
        sizes.k4.width,
        sizes.k4.height,
        sizes.preview.width,
        sizes.preview.height
    );

    let only_setlists = std::env::var_os("GLITCHRX_SPEED_ONLY_SETLISTS").is_some();
    if let Ok(list) = std::env::var("GLITCHRX_SPEED_EFFECTS") {
        effects_table(&sizes, |id| list.split(',').any(|e| e.trim() == id));
        return;
    }
    if !only_setlists {
        tables(&sizes);
    }

    // 5. Your own setlists, if given.
    if let Ok(dir) = std::env::var("GLITCHRX_SPEED_SETLISTS") {
        // Tests run in the crate's folder; a relative path means the repo's.
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = top.join(&dir);
        println!("\n## 5. Setlists from {}\n", dir.display());
        let mut files = Vec::new();
        find(&dir, &mut files);
        files.sort();
        for f in files {
            let text = std::fs::read_to_string(&f).expect("read");
            match Recipe::from_toml(&text) {
                Ok(r) if !r.steps.is_empty() => {
                    let name = f.strip_prefix(&dir).unwrap_or(&f).display().to_string();
                    run_setlist(&name, &r, &sizes);
                }
                Ok(_) => {}
                Err(e) => println!("{}: not read ({e})\n", f.display()),
            }
        }
    }
    println!("Took {:.0} s in all.", t0.elapsed().as_secs_f64());
}

/// The short-time transform alone, at the sizes the spectral effects use.
#[test]
#[ignore]
fn fft_speed() {
    let full = picture(FULL.0, FULL.1);
    let keep = |_: usize, _: usize, _: &mut [glitchrx_core::fft::Complex]| {};
    println!(
        "\n# The STFT alone, 6000 x 4000, {} threads\n",
        std::thread::available_parallelism().map_or(1, |n| n.get())
    );
    println!("| Frame | Hop | Mono | RGB |\n|---|---|---|---|");
    for (n, hop) in [(1024, 256), (4096, 1024), (16384, 4096), (4096, 2048)] {
        let mut row = format!("| {n} | {hop} |");
        for channels in [1, 3] {
            let t = time(&full.bytes, |b| {
                glitchrx_core::fft::spectral(b, Encoding::U8, channels, n, hop, &|| false, &keep)
                    .unwrap()
            });
            row += &format!(" {} |", ms(t));
        }
        println!("{row}");
    }
}

/// 16 bits (0.6.0, D-97) beside 8: photo jams on their own 16-bit forms,
/// glitches through the 8-bit view (whose rounding and merging back is
/// the cost), the conversions, and 16-bit TIFF and PNG out:
///
/// ```text
/// cargo test --release -p glitchrx-core --test speed sixteen -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn sixteen_speed() {
    let full = picture(FULL.0, FULL.1);
    // Real 16-bit detail below the 8th bit.
    let mut wide = full.to_16();
    for (i, v) in wide.bytes.iter_mut().enumerate() {
        *v = (*v as i32 + (i * 7919 % 257) as i32 - 128).clamp(0, 65535) as u16;
    }
    let preview = shrink(&full, 1600);
    let wide_preview = wide.resize(preview.width, preview.height);
    let units = Units::full(FULL.0, FULL.1);
    let pu = Units {
        full_width: FULL.0,
        full_height: FULL.1,
        width: preview.width,
        height: preview.height,
    };
    println!(
        "\n# 8 and 16 bits, 6000 x 4000 and a 1600 px preview, {} threads\n",
        std::thread::available_parallelism().map_or(1, |n| n.get())
    );
    println!("| Jam | Full, 8 | Full, 16 | Preview, 8 | Preview, 16 |\n|---|---|---|---|---|");
    for (e, params) in [
        ("levels", "black=12,white=240"),
        ("curves", "points=0:0/64:52/192:204/255:255"),
        ("hsl", "saturation=30"),
        ("balance", "midtones_red=12,midtones_blue=-12"),
        ("invert", "mode=negative"),
        ("invert", "mode=lightness"),
        ("pixelsort", ""),
        ("echo", ""),
        ("bitcrush", ""),
        ("reverb", ""),
        ("eq", ""),
    ] {
        let step = Step::new(e, params, 7).unwrap();
        let prepared = step.prepare(Encoding::U8, 1).unwrap();
        let t8 = time(&full.bytes, |b| prepared.apply(b, &units, NEVER).unwrap());
        let t16 = time16(&wide.bytes, |b| prepared.apply(b, &units, NEVER).unwrap());
        let p8 = time(&preview.bytes, |b| prepared.apply(b, &pu, NEVER).unwrap());
        let p16 = time16(&wide_preview.bytes, |b| {
            prepared.apply(b, &pu, NEVER).unwrap()
        });
        let name = if params.starts_with("mode") {
            format!("{e} {params}")
        } else {
            e.into()
        };
        println!(
            "| {name} | {} | {} | {} | {} |",
            ms(t8),
            ms(t16),
            ms(p8),
            ms(p16)
        );
    }
    println!("\n| Step | Time |\n|---|---|");
    let t = Instant::now();
    let _ = full.to_16();
    println!(
        "| to 16 bits | {} |",
        ms(t.elapsed().as_secs_f64() * 1000.0)
    );
    let t = Instant::now();
    let _ = wide.to_8();
    println!("| to 8 bits | {} |", ms(t.elapsed().as_secs_f64() * 1000.0));
    let t = Instant::now();
    let _ = wide.resize(preview.width, preview.height);
    println!(
        "| shrink to the preview, 16 | {} |",
        ms(t.elapsed().as_secs_f64() * 1000.0)
    );
    let t = Instant::now();
    let _ = full.resize(preview.width, preview.height);
    println!(
        "| shrink to the preview, 8 | {} |",
        ms(t.elapsed().as_secs_f64() * 1000.0)
    );
    for f in [Format::Tiff, Format::Png] {
        let t = Instant::now();
        let n = codec::encode(&wide, f, None).unwrap().len();
        println!(
            "| {f}, 16 bits ({} MB) | {} |",
            n / 1_000_000,
            ms(t.elapsed().as_secs_f64() * 1000.0)
        );
    }
}

/// [`time`] for 16-bit samples.
fn time16(input: &[u16], mut f: impl FnMut(&mut [u16])) -> f64 {
    let mut runs = Vec::new();
    for _ in 0..3 {
        let mut samples = input.to_vec();
        let t = Instant::now();
        f(&mut samples);
        runs.push(t.elapsed().as_secs_f64() * 1000.0);
        if runs[0] > 2000.0 {
            break;
        }
    }
    runs.sort_by(f64::total_cmp);
    runs[runs.len() / 2]
}

/// Sections 1 to 4.
fn tables(sizes: &Sizes) {
    effects_table(sizes, |_| true);
    rest(sizes);
}

/// Section 1, for the effects `wanted` picks.
fn effects_table(sizes: &Sizes, wanted: impl Fn(&str) -> bool) {
    // 1. Every effect at its defaults: the whole picture, mono u8 (the
    //    app's defaults), and RGB for the sample effects too, since RGB
    //    mode runs three streams instead of one.
    println!("## 1. Every effect at its defaults\n");
    println!("| Effect | Group | Full | 4K | Preview | Full, RGB |");
    println!("|---|---|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for info in REGISTRY {
        if info.strokes || !wanted(info.id) {
            continue; // pull: its own speed test, in pull.rs
        }
        let step = Step::new(info.id, "", 7).expect("defaults");
        let [full, k4, preview] = sizes.step(&step, Encoding::U8, 1);
        let rgb = if info.group.on_pixels() {
            None
        } else {
            let prepared = step.prepare(Encoding::U8, 3).expect("prepare");
            let u = Units::full(sizes.full.width, sizes.full.height);
            Some(time(&sizes.full.bytes, |b| {
                prepared.apply(b, &u, NEVER).expect("apply")
            }))
        };
        rows.push((full, info.id, format!("{:?}", info.group), k4, preview, rgb));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (full, id, group, k4, preview, rgb) in &rows {
        println!(
            "| {id} | {group} | {} | {} | {} | {} |",
            ms(*full),
            ms(*k4),
            ms(*preview),
            rgb.map_or("same".into(), ms)
        );
    }
}

/// Sections 2 to 4.
fn rest(sizes: &Sizes) {
    // 2. What a mask and opacity add, on one cheap and one dear jam.
    println!("\n## 2. Masks and opacity (Full)\n");
    println!("| Jam | Plain | Opacity 50% | Gradient mask | Brush mask |");
    println!("|---|---:|---:|---:|---:|");
    for effect in ["invert", "echo"] {
        let toml = |extra: &str| {
            format!(
                "format = \"glitchrx-setlist\"\nversion = 10\n\n[[jam]]\neffect = \"{effect}\"\nseed = 7\n{extra}"
            )
        };
        let one = |extra: &str| {
            let r = Recipe::from_toml(&versioned(&toml(extra))).expect("setlist");
            let p = r.prepare_all().expect("prepare").remove(0);
            let u = Units::full(sizes.full.width, sizes.full.height);
            time(&sizes.full.bytes, |b| p.apply(b, &u, NEVER).expect("apply"))
        };
        let plain = one("");
        let opacity = one("opacity = 0.5\n");
        let linear = one(
            "\n[[jam.mask.op]]\nshape = \"linear\"\nfrom = [0.5, 0.3]\nto = [0.5, 0.6]\nmode = \"add\"\n",
        );
        let points: Vec<String> = (0..60)
            .map(|k| {
                let f = k as f64 / 59.0;
                format!("{:.4}, {:.4}", 0.2 + 0.6 * f, 0.3 + 0.2 * (f * 6.0).sin())
            })
            .collect();
        let brush = one(&format!(
            "\n[[jam.mask.op]]\nshape = \"brush\"\nmode = \"add\"\n\n[[jam.mask.op.stroke]]\nsize = 0.06\nhardness = 0.8\npoints = [{}]\n",
            points.join(", ")
        ));
        println!(
            "| {effect} | {} | {} | {} | {} |",
            ms(plain),
            ms(opacity),
            ms(linear),
            ms(brush)
        );
    }

    // 3. Decoding and encoding the full picture.
    println!("\n## 3. Opening and exporting (Full)\n");
    println!("| Step | Time | Size |");
    println!("|---|---:|---:|");
    let jpeg = codec::encode(&sizes.full, Format::Jpeg, None).expect("jpeg");
    let t = Instant::now();
    let _ = codec::decode(&jpeg).expect("decode");
    println!(
        "| Decode a 24 MP JPEG | {} | {:.1} MB |",
        ms(t.elapsed().as_secs_f64() * 1000.0),
        jpeg.len() as f64 / 1e6
    );
    let encodes: [(&str, Format, EncodeSettings); 6] = [
        ("TIFF", Format::Tiff, EncodeSettings::default()),
        ("PNG", Format::Png, EncodeSettings::default()),
        (
            "JPEG q95",
            Format::Jpeg,
            EncodeSettings {
                quality: Some(95),
                ..Default::default()
            },
        ),
        (
            "WebP q90",
            Format::Webp,
            EncodeSettings {
                quality: Some(90),
                ..Default::default()
            },
        ),
        (
            "WebP lossless",
            Format::Webp,
            EncodeSettings {
                lossless: true,
                ..Default::default()
            },
        ),
        (
            "AVIF speed 6",
            Format::Avif,
            EncodeSettings {
                speed: Some(6),
                ..Default::default()
            },
        ),
    ];
    for (name, format, settings) in encodes {
        // WebP holds at most 16383 px a side: fine at 6000.
        let t = Instant::now();
        let out = codec::encode_with(&sizes.full, format, None, &settings).expect("encode");
        println!(
            "| Encode {name} | {} | {:.1} MB |",
            ms(t.elapsed().as_secs_f64() * 1000.0),
            out.len() as f64 / 1e6
        );
    }

    // 4. A setlist like the gallery's: twelve jams, the dear ones and the
    //    cheap ones mixed, two with masks.
    println!("\n## 4. A 12-jam setlist, jam by jam\n");
    let setlist = Recipe::from_toml(&versioned(TWELVE)).expect("the 12-jam setlist");
    run_setlist("12 jams", &setlist, sizes);
}

/// A setlist written here, with each jam's `effect_version` filled in from
/// this build, as a saved setlist carries it.
fn versioned(toml: &str) -> String {
    toml.lines()
        .map(|line| {
            match line
                .strip_prefix("effect = \"")
                .and_then(|r| r.strip_suffix('"'))
            {
                Some(id) => {
                    let v = glitchrx_core::effects::lookup(id)
                        .expect("an effect")
                        .version;
                    format!("{line}\neffect_version = {v}")
                }
                None => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `*.setlist.toml` under `dir`.
fn find(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            find(&p, out);
        } else if p.to_string_lossy().ends_with(".setlist.toml") {
            out.push(p);
        }
    }
}

/// A setlist jam by jam: at its own work size (or Full) for an export,
/// and at the preview size, with the canvas and finish as the export does.
fn run_setlist(name: &str, r: &Recipe, sizes: &Sizes) {
    let original = &sizes.full;
    let t = Instant::now();
    let canvas = r.canvas(original);
    let canvas_ms = t.elapsed().as_secs_f64() * 1000.0;
    let steps = r
        .prepare_for((original.width, original.height))
        .expect("prepare");
    let units = Units::full(canvas.width, canvas.height);
    // A preview never enlarges: a small canvas is its own preview.
    let preview = if canvas.width.max(canvas.height) > 1600 {
        shrink(&canvas, 1600)
    } else {
        canvas.clone()
    };
    let preview_units = Units {
        full_width: canvas.width,
        full_height: canvas.height,
        width: preview.width,
        height: preview.height,
    };
    println!(
        "**{name}**: canvas {}x{}{}\n",
        canvas.width,
        canvas.height,
        r.work_size
            .map_or(String::new(), |w| format!(" (work size {w})"))
    );
    println!("| # | Jam | Export | Preview |");
    println!("|---:|---|---:|---:|");
    // Each jam on the result of the ones before, as in a real run.
    let mut bytes = canvas.bytes.clone();
    let mut small = preview.bytes.clone();
    let (mut total, mut total_preview) = (0.0, 0.0);
    for (i, (s, p)) in r.steps.iter().zip(&steps).enumerate() {
        let a = time(&bytes, |b| p.apply(b, &units, NEVER).expect("apply"));
        let b = time(&small, |b| {
            p.apply(b, &preview_units, NEVER).expect("apply")
        });
        p.apply(&mut bytes, &units, NEVER).expect("apply");
        p.apply(&mut small, &preview_units, NEVER).expect("apply");
        total += a;
        total_preview += b;
        let mut what = s.effect.clone();
        if p.mask.is_some() {
            what.push_str(" (masked)");
        }
        if p.opacity < 1.0 {
            what.push_str(&format!(" ({:.0}%)", p.opacity * 100.0));
        }
        println!("| {} | {what} | {} | {} |", i + 1, ms(a), ms(b));
    }
    let t = Instant::now();
    let finished = r.finish(
        Raster::new(canvas.width, canvas.height, bytes),
        (original.width, original.height),
    );
    let finish_ms = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "| | **All jams** | **{}** | **{}** |\n| | canvas + finish ({}x{}) | {} | |\n",
        ms(total),
        ms(total_preview),
        finished.width,
        finished.height,
        ms(canvas_ms + finish_ms)
    );
}

/// Twelve jams in the gallery's manner: adjustments around a sort, the
/// swept and echoing effects that cost the most, one masked, one at half
/// opacity.
const TWELVE: &str = r#"
format = "glitchrx-setlist"
version = 10
encoding = "u8"
channels = 3

[[jam]]
effect = "invert"
seed = 1
mode = "lightness"

[[jam]]
effect = "levels"
seed = 2
black = 24
gamma = 0.6
white = 230

[[jam]]
effect = "curves"
seed = 3

[[jam]]
effect = "pixelsort"
seed = 4

[[jam]]
effect = "flanger"
seed = 5

[[jam]]
effect = "echo"
seed = 6

[[jam]]
effect = "reverb"
seed = 7
opacity = 0.5

[[jam]]
effect = "phaser"
seed = 8

[[jam]]
effect = "distort"
seed = 9

[[jam]]
effect = "hsl"
seed = 10

[[jam]]
effect = "lowpass"
seed = 11

[[jam.mask.op]]
shape = "linear"
from = [0.5, 0.3]
to = [0.5, 0.6]
mode = "add"

[[jam]]
effect = "chorus"
seed = 12
"#;

/// The setlists written here still read (in the gate, unlike the run
/// itself), so a change to the format cannot break the benchmark unseen.
#[test]
fn the_benchmark_setlists_read() {
    let r = Recipe::from_toml(&versioned(TWELVE)).expect("the 12-jam setlist");
    assert_eq!(r.steps.len(), 12);
    r.prepare_all().expect("every jam builds");
    for info in REGISTRY.iter().filter(|i| !i.strokes) {
        Step::new(info.id, "", 7)
            .expect("defaults")
            .prepare(Encoding::U8, 1)
            .expect("builds");
    }
}

/// What the mask engine costs at 26 MP, whole and for the part a zoomed
/// view shows (2000 x 1300 pixels):
///
/// ```text
/// cargo test --release -p glitchrx-core --test speed masks -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement, not a check"]
fn masks_at_full_size() {
    use glitchrx_core::mask::{Area, Mask, Original, Pixels, Reads};
    let (w, h) = (6240, 4160);
    let photo: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            [(x / 16) as u8, (y / 9) as u8, ((x * y) >> 14) as u8]
        })
        .collect();
    let whole = Area::whole(w, h);
    let original = Original::new(whole, photo.clone());
    let part = Area::part((w, h), (2100, 1400, 2000, 1300));
    let ellipse = "shape = \"ellipse\"\ncenter = [0.5, 0.5]\nsize = [0.5, 0.4]\nangle = 20.0\n";
    let stroke: Vec<String> = (0..400)
        .map(|i| {
            let t = i as f64 / 400.0;
            format!("{:.4}, {:.4}", 0.1 + 0.8 * t, 0.5 + 0.3 * (t * 25.0).sin())
        })
        .collect();
    let brush = format!(
        "shape = \"brush\"\n[[op.stroke]]\nsize = 0.06\npoints = [{}]\n",
        stroke.join(", ")
    );
    let color = "shape = \"color\"\noriginal = true\n[[op.color]]\nrgb = [120, 90, 60]\n\
                 at = [0.5, 0.5]\nhue = [0.15, 0.1]\nlight = [0.5, 0.3]\n";
    let cases = [
        ("ellipse", ellipse.to_string()),
        ("feather 1%", format!("{ellipse}feather = 0.01\n")),
        ("grow 1%", format!("{ellipse}grow = 0.01\n")),
        ("grow 5%", format!("{ellipse}grow = 0.05\n")),
        ("refine 2%", format!("{ellipse}refine = 0.02\n")),
        ("refine 6%", format!("{ellipse}refine = 0.06\n")),
        ("brush", brush),
        ("color", color.to_string()),
    ];
    println!("| Mask | Whole, ms | Part, ms |\n| --- | --- | --- |");
    for (name, text) in cases {
        let mask: Mask = toml::from_str(&format!("[[op]]\n{text}")).unwrap();
        let time = |area| {
            let reads = Reads {
                step: Some(Pixels::new(whole, &photo)),
                original: Some(&original),
            };
            let t = std::time::Instant::now();
            mask.render_area(area, reads, glitchrx_core::recipe::NEVER)
                .unwrap();
            t.elapsed().as_secs_f64() * 1000.0
        };
        println!("| {name} | {:.0} | {:.0} |", time(whole), time(part));
    }
}
