//! Whole-image tests over the committed fixtures: decoders, orientation,
//! color profiles, robustness, golden hashes and preview fidelity.

use std::collections::BTreeMap;
use std::path::PathBuf;

use glitchrx_core::codec::{self, Format};
use glitchrx_core::effects::{Group, REGISTRY};
use glitchrx_core::mask::{Mask, MaskOp, Mode, Shape, Stroke};
use glitchrx_core::pull::Stroke as PullStroke;
use glitchrx_core::{Encoding, Raster, Recipe, Step, Units};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(fixture_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn decode(name: &str) -> codec::Image {
    codec::decode(&read(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Every image fixture as `(name, bytes)`.
fn fixtures() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(fixture_dir())
        .expect("tests/fixtures missing; run `just fixtures`")
        .filter_map(|e| {
            let p = e.ok()?.path();
            let ext = p.extension()?.to_str()?;
            Format::parse(ext)?;
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            Some((name, std::fs::read(&p).unwrap()))
        })
        .collect();
    v.sort();
    assert!(
        v.len() >= 25,
        "expected the full fixture set, got {}",
        v.len()
    );
    v
}

/// Mean absolute difference per byte between two same-sized rasters.
fn mean_diff(a: &Raster, b: &Raster) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let sum: u64 = a
        .bytes
        .iter()
        .zip(&b.bytes)
        .map(|(x, y)| x.abs_diff(*y) as u64)
        .sum();
    sum as f64 / a.bytes.len() as f64
}

/// A mask that uses every kind of component, every mode, invert, and
/// component feather and opacity.
fn busy_mask() -> Mask {
    Mask {
        invert: true,
        off: false,
        ops: vec![
            // Feathered: a brightness range follows pixel-level detail,
            // which a preview-sized picture cannot have, and the blur keeps
            // that speckle from swamping the placement check below.
            MaskOp {
                feather: 0.01,
                ..MaskOp::new(
                    Shape::Brightness {
                        low: 0.4,
                        high: 0.9,
                        soft: 0.1,
                        original: false,
                    },
                    Mode::Add,
                )
            },
            MaskOp {
                feather: 0.01,
                ..MaskOp::new(
                    Shape::Brush {
                        strokes: vec![
                            Stroke {
                                erase: false,
                                size: 0.08,
                                hardness: 0.4,
                                points: vec![0.1, 0.1, 0.4, 0.5, 0.9, 0.6],
                                ..Stroke::default()
                            },
                            Stroke {
                                erase: true,
                                size: 0.03,
                                hardness: 0.7,
                                points: vec![0.35, 0.45, 0.45, 0.55],
                                ..Stroke::default()
                            },
                        ],
                    },
                    Mode::Add,
                )
            },
            MaskOp {
                opacity: 0.6,
                ..MaskOp::new(
                    Shape::Linear {
                        from: [0.0, 0.2],
                        to: [0.0, 1.0],
                    },
                    Mode::Intersect,
                )
            },
            MaskOp {
                feather: 0.02,
                opacity: 0.8,
                ..MaskOp::new(
                    Shape::Radial {
                        from: [0.6, 0.5],
                        to: [0.75, 0.5],
                        hardness: 1.0,
                    },
                    Mode::Subtract,
                )
            },
        ],
    }
}

/// A turned rectangle and a pen path with corners, curves, and a point past
/// the edge, one feathered.
fn shapes_mask() -> Mask {
    Mask {
        invert: false,
        off: false,
        ops: vec![
            MaskOp::new(
                Shape::Rect {
                    center: [0.35, 0.4],
                    size: [0.4, 0.25],
                    angle: 27.5,
                },
                Mode::Add,
            ),
            MaskOp {
                feather: 0.01,
                ..MaskOp::new(
                    Shape::Path {
                        points: vec![
                            vec![0.55, 0.2],
                            vec![1.1, 0.35, 1.15, 0.6],
                            vec![0.8, 0.9],
                            vec![0.5, 0.7, 0.4, 0.6],
                        ],
                        looped: false,
                    },
                    Mode::Add,
                )
            },
        ],
    }
}

/// Adjustments start neutral (D-58), so their defaults change nothing. The
/// tests give them their old, visible defaults instead, which also keeps
/// their golden hashes: a recipe relying on the old defaults replays
/// exactly once upgraded.
fn lively(effect: &str) -> &'static str {
    match effect {
        "levels" => "black=12,white=240",
        "curves" => "points=0:0/64:52/192:204/255:255",
        "hsl" => "saturation=30",
        "balance" => "midtones_red=12,midtones_blue=-12",
        "lighting" => "highlights=-40,shadows=30,whites=12,blacks=-8",
        "channelmixer" => "blue_green=40,red_blue=-30",
        _ => "",
    }
}

fn recipe(effect: &str, params: &str, seed: u64, encoding: Encoding) -> Recipe {
    // Effects with a second picture get one: another fixture, which the
    // fit makes the canvas's size whatever the photo.
    let mut loaded = glitchrx_core::picture::Pictures::new();
    let picture = REGISTRY
        .iter()
        .find(|e| e.id == effect)
        .and_then(|e| {
            e.params
                .iter()
                .find(|p| matches!(p.kind, glitchrx_core::params::Kind::Picture))
        })
        .map(|p| {
            let id = loaded.add(decode("rgb8.png").raster);
            format!("{}={id}", p.name)
        })
        .unwrap_or_default();
    let params = [lively(effect), &picture, params]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    Recipe {
        encoding,
        steps: vec![Step::new(effect, &params, seed).unwrap()],
        loaded,
        ..Recipe::default()
    }
}

#[test]
fn every_fixture_decodes_at_its_size() {
    for (name, bytes) in fixtures() {
        let img = codec::decode(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let want = if name.ends_with(".tif") {
            (240, 160)
        } else {
            (480, 320)
        };
        assert_eq!((img.raster.width, img.raster.height), want, "{name}");
        assert_eq!(img.raster.bytes.len(), want.0 * want.1 * 3, "{name}");
    }
}

#[test]
fn orientations_come_out_upright() {
    let upright = decode("orient-1.jpg").raster;
    for o in 2..=8 {
        let name = format!("orient-{o}.jpg");
        let img = decode(&name);
        assert_eq!(img.orientation, o, "{name}");
        // JPEG blocks fall differently once turned, so allow a little noise.
        let d = mean_diff(&upright, &img.raster);
        assert!(d < 2.0, "{name}: mean difference {d:.2}");
    }
    // TIFF is lossless, so its turned copy must match exactly.
    let tif = decode("orient-6.tif");
    assert_eq!(tif.orientation, 6);
    assert_eq!(tif.raster, decode("rgb8.tif").raster);
}

#[test]
fn lossless_variants_agree_exactly() {
    let png = decode("rgb8.png").raster;
    // 16-bit values v * 257 round back to v.
    assert_eq!(decode("rgb16.png").raster, png);
    // Alpha is dropped, color kept.
    assert_eq!(decode("rgba8.png").raster, png);
    let tif = decode("rgb8.tif").raster;
    assert_eq!(decode("lzw.tif").raster, tif);
    assert_eq!(decode("rgb16.tif").raster, tif);
    // Grayscale and palette images come out as RGB.
    let g = decode("gray8.png").raster;
    assert!(
        g.bytes
            .chunks_exact(3)
            .all(|p| p[0] == p[1] && p[1] == p[2])
    );
    assert!(mean_diff(&decode("palette.png").raster, &png) < 40.0);
}

#[test]
fn color_profiles_are_read() {
    let icc = b"glitcharaxia test profile; not a real ICC profile.";
    for name in ["icc-profile.jpg", "rgb8.png", "rgb8.tif"] {
        assert_eq!(decode(name).icc.as_deref(), Some(&icc[..]), "{name}");
    }
    assert!(decode("baseline-420.jpg").icc.is_none());
}

#[test]
fn cmyk_and_grayscale_jpegs_look_right() {
    let reference = decode("baseline-444.jpg").raster;
    let cmyk = decode("cmyk.jpg").raster;
    let d = mean_diff(&reference, &cmyk);
    assert!(d < 3.0, "cmyk differs by {d:.2}");
    let g = decode("grayscale.jpg").raster;
    assert!(
        g.bytes
            .chunks_exact(3)
            .all(|p| p[0] == p[1] && p[1] == p[2])
    );
}

/// Damaged files either decode (viewers would show them) or fail with an
/// error. They must never panic.
#[test]
fn damaged_files_never_panic() {
    for (name, bytes) in fixtures() {
        for cut in [8, 64, bytes.len() / 3, bytes.len() * 9 / 10] {
            let _ = codec::decode(&bytes[..cut.min(bytes.len())]);
        }
        let mut flipped = bytes.clone();
        for i in (20..flipped.len()).step_by(97) {
            flipped[i] ^= 0x5A;
        }
        let _ = codec::decode(&flipped);
        let _ = name;
    }
}

/// A header claiming a huge picture is refused before decoding, instead of
/// spending gigabytes on it (a decompression bomb).
#[test]
fn pictures_over_the_pixel_limit_are_refused_from_the_header() {
    // A real JPEG whose frame header now says 60000 x 60000.
    let mut jpeg = read("baseline-420.jpg");
    let sof = jpeg
        .windows(2)
        .position(|w| w == [0xFF, 0xC0])
        .expect("a baseline frame header");
    jpeg[sof + 5..sof + 7].copy_from_slice(&60000u16.to_be_bytes());
    jpeg[sof + 7..sof + 9].copy_from_slice(&60000u16.to_be_bytes());
    let e = codec::decode(&jpeg).unwrap_err().to_string();
    assert!(e.contains("megapixels"), "{e}");

    // A PNG header for 30000 x 30000 and the start of its data: a bomb's
    // shape, all header and a little compressed nothing.
    let e = codec::decode(&png_claiming(30000, 30000))
        .unwrap_err()
        .to_string();
    assert!(e.contains("megapixels"), "{e}");

    // Under the limit, the same file is not refused for its size: it fails
    // later, for its missing pixels.
    let e = codec::decode(&png_claiming(100, 100))
        .unwrap_err()
        .to_string();
    assert!(!e.contains("megapixels"), "{e}");
}

/// A PNG that claims `w` x `h` RGB pixels but holds only a few bytes of
/// data: the signature, IHDR, one short IDAT and IEND.
fn png_claiming(w: u32, h: u32) -> Vec<u8> {
    // CRC-32 (IEEE), bit by bit: slow, but these chunks are tiny.
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let c = crc(&out[start..]);
        out.extend(c.to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]); // 8-bit RGB, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    // A zlib stream's header and a stored, empty, unfinished block.
    chunk(
        &mut out,
        b"IDAT",
        &[0x78, 0x01, 0x00, 0x00, 0x00, 0xFF, 0xFF],
    );
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn every_effect_keeps_dimensions_and_stays_in_its_windows() {
    let base = decode("baseline-444.jpg").raster;
    let units = Units::full(base.width, base.height);
    // A pull has no windows: its strokes say where it goes (tested below).
    for e in REGISTRY.iter().filter(|e| !e.strokes) {
        // Masked runs too: a mask and opacity only soften a step's own
        // change, so they never write outside its windows either.
        for (enc, masked) in [
            (Encoding::U8, false),
            (Encoding::S16Be, false),
            (Encoding::S24Le, false),
            (Encoding::U8, true),
        ] {
            let mut r = recipe(
                e.id,
                if masked {
                    "hits=5,len=3%,opacity=0.8"
                } else {
                    "hits=5,len=3%"
                },
                7,
                enc,
            );
            if masked {
                r.steps[0].mask = Some(busy_mask());
            }
            let step = &r.prepare_all().unwrap()[0];
            let mut out = base.clone();
            r.apply(&mut out).unwrap();
            assert_eq!(out.bytes.len(), base.bytes.len());
            let mut inside = vec![false; base.bytes.len()];
            for w in step.placement.windows(&units, step.frame(), step.seed) {
                inside[w].iter_mut().for_each(|b| *b = true);
            }
            for (i, (a, b)) in base.bytes.iter().zip(&out.bytes).enumerate() {
                assert!(
                    inside[i] || a == b,
                    "{} ({enc}, masked {masked}) wrote byte {i} outside its windows",
                    e.id
                );
            }
            assert_ne!(
                out, base,
                "{} ({enc}, masked {masked}) changed nothing",
                e.id
            );
        }
    }
}

/// Adjustments open neutral (D-58): added with their defaults, they leave
/// the picture as it was, and the person moves a slider from there.
#[test]
fn adjustments_start_neutral() {
    let base = decode("baseline-444.jpg").raster;
    for e in REGISTRY.iter().filter(|e| e.group == Group::Adjust) {
        let mut out = base.clone();
        Recipe {
            steps: vec![Step::new(e.id, "", 7).unwrap()],
            ..Recipe::default()
        }
        .apply(&mut out)
        .unwrap();
        assert_eq!(out, base, "{} changed the picture at its defaults", e.id);
    }
}

/// A new seed changes the result exactly when there is something random:
/// scattered hits, or an effect that draws inside its windows (shuffle).
/// With `hits=0` the GUI's dice button is disabled, so this must hold.
#[test]
fn seeds_matter_exactly_when_something_is_random() {
    let base = decode("baseline-444.jpg").raster;
    let render = |id: &str, params: &str, seed: u64| {
        let mut out = base.clone();
        recipe(id, params, seed, Encoding::U8)
            .apply(&mut out)
            .unwrap();
        out
    };
    // A pull has no seed and no placement (tested below).
    for e in REGISTRY.iter().filter(|e| !e.strokes) {
        for params in ["hits=0", "hits=4,len=5%"] {
            let random = e.random_within || params != "hits=0";
            let differs = render(e.id, params, 1) != render(e.id, params, 2);
            assert_eq!(differs, random, "{} with {params}", e.id);
        }
    }
}

/// BLAKE3 of decode-then-bend for every effect at its defaults in every
/// encoding (and `u8` in stereo and in three channels). Any change here means the output for an
/// existing recipe changed: bump that effect's `version`.
/// Invert's color modes work on whole pixels: the encoding and channels
/// change nothing, and their bands start on pixel boundaries (D-84).
#[test]
fn invert_color_modes_ignore_the_encoding() {
    let base = decode("baseline-420.jpg").raster;
    for mode in ["negative", "hue", "lightness"] {
        let list = format!("mode={mode},hits=9,len=3%");
        let mut want = base.clone();
        recipe("invert", &list, 7, Encoding::U8)
            .apply(&mut want)
            .unwrap();
        for enc in [Encoding::S16Le, Encoding::S24Be, Encoding::ULaw] {
            let mut out = base.clone();
            let mut r = recipe("invert", &list, 7, enc);
            r.channels = 2;
            r.apply(&mut out).unwrap();
            assert!(out.bytes == want.bytes, "{mode} in {enc}");
        }
        assert!(want.bytes != base.bytes, "{mode} changed nothing");
    }
}

#[test]
fn golden_hashes() {
    let base = decode("baseline-420.jpg").raster;
    let mut hashes = BTreeMap::new();
    hashes.insert(
        "decoded".to_string(),
        blake3::hash(&base.bytes).to_hex().to_string(),
    );
    // A pull without strokes is the picture itself; its strokes are below.
    for e in REGISTRY.iter().filter(|e| !e.strokes) {
        for enc in Encoding::ALL {
            let mut out = base.clone();
            recipe(e.id, "", 0xC0FFEE, enc).apply(&mut out).unwrap();
            hashes.insert(
                format!("{}/{enc}", e.id),
                blake3::hash(&out.bytes).to_hex().to_string(),
            );
        }
        let mut out = base.clone();
        let mut r = recipe(e.id, "", 0xC0FFEE, Encoding::U8);
        r.channels = 2;
        r.apply(&mut out).unwrap();
        hashes.insert(
            format!("{}/u8-stereo", e.id),
            blake3::hash(&out.bytes).to_hex().to_string(),
        );
        let mut out = base.clone();
        let mut r = recipe(e.id, "", 0xC0FFEE, Encoding::U8);
        r.channels = 3;
        r.apply(&mut out).unwrap();
        hashes.insert(
            format!("{}/u8-rgb", e.id),
            blake3::hash(&out.bytes).to_hex().to_string(),
        );
    }
    // Invert's color modes (D-84), in seeded bands, which start on whole
    // pixels. The encoding does not matter to them (tested below); s16le,
    // whose frames are 2 bytes, would tear pixels if it did.
    for mode in [
        "negative",
        "linear",
        "value",
        "hue",
        "saturation",
        "lightness",
        "solarize",
    ] {
        let mut out = base.clone();
        recipe(
            "invert",
            &format!("mode={mode},hits=6,len=5%"),
            0xC0FFEE,
            Encoding::S16Le,
        )
        .apply(&mut out)
        .unwrap();
        hashes.insert(
            format!("invert-{mode}/hits"),
            blake3::hash(&out.bytes).to_hex().to_string(),
        );
    }
    // Pull strokes, both samplings, and on a crop.
    for sampling in ["pixels", "smooth"] {
        let mut out = base.clone();
        let r = pulled(&format!("sampling={sampling}"));
        r.apply(&mut out).unwrap();
        hashes.insert(
            format!("pull-strokes/{sampling}"),
            blake3::hash(&out.bytes).to_hex().to_string(),
        );
    }
    let mut r = pulled("");
    r.crop = Some(glitchrx_core::recipe::Crop {
        x: 0.2,
        y: 0.1,
        w: 0.6,
        h: 0.7,
    });
    hashes.insert(
        "pull-strokes/cropped".to_string(),
        blake3::hash(&r.render(&base).unwrap().bytes)
            .to_hex()
            .to_string(),
    );
    // Masks and opacity are part of the determinism contract too.
    let mut out = base.clone();
    let mut r = recipe("bitcrush", "opacity=0.7", 0xC0FFEE, Encoding::U8);
    r.steps[0].mask = Some(busy_mask());
    r.apply(&mut out).unwrap();
    hashes.insert(
        "mask/bitcrush".to_string(),
        blake3::hash(&out.bytes).to_hex().to_string(),
    );
    // Rectangles and pen paths: turned, curved, and partly off the picture.
    let mut out = base.clone();
    let mut r = recipe("bitcrush", "", 0xC0FFEE, Encoding::U8);
    r.steps[0].mask = Some(shapes_mask());
    r.apply(&mut out).unwrap();
    hashes.insert(
        "mask-shapes/bitcrush".to_string(),
        blake3::hash(&out.bytes).to_hex().to_string(),
    );
    // Version 15: named masks, color, ellipse, grow, refine, flow and
    // pressure, and a collage with a jam on its copies.
    hashes.insert(
        "collage/bitcrush".to_string(),
        blake3::hash(&collage().render(&base).unwrap().bytes)
            .to_hex()
            .to_string(),
    );
    // Version 18: words as a jam and as a mask, and a paper with everything
    // on it.
    let words = Recipe::from_toml(include_str!("words.toml")).unwrap();
    hashes.insert(
        "words/paper".to_string(),
        blake3::hash(&words.render(&base).unwrap().bytes)
            .to_hex()
            .to_string(),
    );
    insta::assert_yaml_snapshot!(hashes);
}

/// A setlist that uses everything version 15 added.
fn collage() -> Recipe {
    Recipe::from_toml(include_str!("collage.toml")).unwrap()
}

/// A mask is drawn in picture coordinates, so a preview-sized mask lands
/// where the full-size one does. Invert at full strength makes any
/// misplacement show up as a large error.
#[test]
fn masked_previews_resemble_the_export() {
    let full = decode("baseline-444.jpg").raster;
    let (pw, ph) = (full.width / 4, full.height / 4);
    let small = full.downscale(pw, ph);
    let units = Units {
        full_width: full.width,
        full_height: full.height,
        width: small.width,
        height: small.height,
    };
    let mut r = recipe("invert", "hits=0", 1, Encoding::U8);
    r.steps[0].mask = Some(busy_mask());
    let mut export = full.clone();
    r.apply(&mut export).unwrap();
    let export = export.downscale(pw, ph);
    let mut preview = small.clone();
    r.apply_with(&mut preview.bytes, &units, glitchrx_core::recipe::NEVER)
        .unwrap();
    let strength = mean_diff(&small, &export);
    let error = mean_diff(&preview, &export);
    println!("masked invert: strength {strength:6.2}  preview error {error:6.2}");
    assert!(
        strength > 20.0,
        "the mask hid too much to test: {strength:.2}"
    );
    assert!(
        error < 4.0,
        "preview error {error:.2} vs strength {strength:.2}"
    );
}

/// A step run on a quarter-size preview should look like the full-size
/// result scaled down (SPEC D-26). The bound is loose on purpose: previews
/// are "close, not identical". The measured differences are printed so the
/// threshold can be tightened (`cargo test -- --nocapture`).
///
/// Two limits are inherent to scaled previews. A delay that wraps past the
/// end of a row moves its ghost down one row, and a preview row stands for
/// several full rows, so long feedback chains (`reverb`) drift. And sizes
/// below a preview row (`shuffle` blocks of half a row) leave fewer pieces
/// in the preview, so a seeded permutation of them cannot match. Effects
/// that cannot be previewed at scale at all set `exact_preview`.
#[test]
fn previews_resemble_the_export() {
    let full = decode("baseline-444.jpg").raster;
    let (pw, ph) = (full.width / 4, full.height / 4);
    let small = full.downscale(pw, ph);
    let units = Units {
        full_width: full.width,
        full_height: full.height,
        width: small.width,
        height: small.height,
    };
    for e in REGISTRY {
        // Two effects cannot be previewed at scale over the whole picture,
        // so they are measured with the bands they used to start with
        // (D-56); their live previews settle to the exact render once the
        // user pauses (D-40). Shuffle permutes blocks the preview has fewer
        // of (see above). Stutter copies the first row down the picture,
        // and a preview's first row is the average of several.
        let params = match e.id {
            "shuffle" => "hits=4",
            "stutter" => "hits=3",
            _ => "",
        };
        let r = recipe(e.id, params, 11, Encoding::U8);
        let mut export = full.clone();
        r.apply(&mut export).unwrap();
        let export = export.downscale(pw, ph);
        let mut preview = small.clone();
        r.apply_with(&mut preview.bytes, &units, glitchrx_core::recipe::NEVER)
            .unwrap();
        // How far the effect moves the picture, and how far the preview is
        // from the truth. A useful preview is much closer than the effect
        // is strong.
        let strength = mean_diff(&small, &export);
        let error = mean_diff(&preview, &export);
        println!(
            "{:>10}: strength {strength:6.2}  preview error {error:6.2}{}",
            e.id,
            if e.exact_preview {
                "  (previewed exactly)"
            } else {
                ""
            }
        );
        if e.exact_preview {
            // Flagged effects are rendered at full resolution by the GUI
            // once the user pauses; see `EffectInfo::exact_preview`.
            continue;
        }
        assert!(
            error < 12.0,
            "{}: preview error {error:.2} vs strength {strength:.2}",
            e.id
        );
    }
}

/// The filters' live previews in Mono look like the export even when
/// pushed (0.5.0, the matched preview): before, a preview's shrunk sizes
/// moved them against the R, G, B alternation and swung the colors.
/// Previews at two scales, in Mono and Stereo; printed with `--nocapture`.
#[test]
fn filter_previews_look_like_the_export() {
    let full = decode("baseline-444.jpg").raster;
    for (div, id, list, channels) in [
        (4, "basstreble", "bass=1,treble=18", 1),
        (2, "basstreble", "bass=1,treble=18", 1),
        (4, "basstreble", "bass=-6,treble=12,high=2px", 1),
        (4, "basstreble", "bass=12,treble=-12", 1),
        (4, "basstreble", "bass=1,treble=18", 2),
        (4, "highpass", "size=3px", 1),
        (2, "highpass", "size=6px", 2),
        (4, "lowpass", "size=2px", 1),
        (4, "bandpass", "size=4px", 1),
        (4, "notch", "size=3px", 1),
        (4, "eq", "points=0:128/170:128/200:250/230:250/255:128", 1),
        (2, "eq", "points=0:60/120:128/255:230", 1),
        (4, "eq", "points=0:128/190:128/215:250/255:250", 2),
    ] {
        let (pw, ph) = (full.width / div, full.height / div);
        let small = full.downscale(pw, ph);
        let units = Units {
            full_width: full.width,
            full_height: full.height,
            width: small.width,
            height: small.height,
        };
        let mut r = recipe(id, list, 3, Encoding::U8);
        r.channels = channels;
        let mut export = full.clone();
        r.apply(&mut export).unwrap();
        let export = export.downscale(pw, ph);
        let mut preview = small.clone();
        r.apply_with(&mut preview.bytes, &units, glitchrx_core::recipe::NEVER)
            .unwrap();
        let strength = mean_diff(&small, &export);
        let error = mean_diff(&preview, &export);
        println!(
            "1/{div} {id} {list} x{channels}: strength {strength:6.2}  preview error {error:6.2}"
        );
        assert!(
            error < 6.0,
            "1/{div} {id} {list} x{channels}: preview error {error:.2} vs strength {strength:.2}"
        );
    }
}

/// A recipe with one pull step: three strokes, one curving, one large and
/// gentle, one running off the picture.
fn pulled(params: &str) -> Recipe {
    let mut step = Step::new("pull", params, 0).unwrap();
    step.pull = vec![
        PullStroke {
            size: 0.15,
            strength: 0.8,
            points: vec![0.3, 0.4, 0.38, 0.42, 0.45, 0.5, 0.5, 0.6],
        }
        .into(),
        PullStroke {
            size: 0.5,
            strength: 0.3,
            points: vec![0.6, 0.3, 0.7, 0.32],
        }
        .into(),
        PullStroke {
            size: 0.1,
            strength: 1.0,
            points: vec![0.9, 0.8, 1.05, 0.85],
        }
        .into(),
    ];
    Recipe {
        steps: vec![step],
        ..Recipe::default()
    }
}

/// A pull moves pixels, keeps the size, leaves what is far from every
/// stroke alone, and with `pixels` only ever copies pixels of its input.
/// It has no seed.
#[test]
fn pulls_move_pixels_only_near_their_strokes() {
    let base = decode("baseline-444.jpg").raster;
    let r = pulled("");
    let mut out = base.clone();
    r.apply(&mut out).unwrap();
    assert_eq!(out.bytes.len(), base.bytes.len());
    assert_ne!(out, base);
    // The top left corner is far from every stroke.
    let (w, h) = (base.width, base.height);
    for y in 0..h / 8 {
        for x in 0..w / 8 {
            let i = (y * w + x) * 3;
            assert_eq!(out.bytes[i..i + 3], base.bytes[i..i + 3], "({x}, {y})");
        }
    }
    let pixels: std::collections::HashSet<_> = base.bytes.chunks(3).collect();
    assert!(out.bytes.chunks(3).all(|p| pixels.contains(p)));
    let mut other = pulled("");
    other.steps[0].seed = 99;
    let mut again = base.clone();
    other.apply(&mut again).unwrap();
    assert_eq!(again, out);
}

/// The map has the same size for a preview and an export (SPEC 8.2), so
/// a quarter-size preview of a pull is close to the export scaled down.
#[test]
fn pull_previews_resemble_the_export() {
    let full = decode("baseline-444.jpg").raster;
    let (pw, ph) = (full.width / 4, full.height / 4);
    let small = full.downscale(pw, ph);
    let units = Units {
        full_width: full.width,
        full_height: full.height,
        width: small.width,
        height: small.height,
    };
    for sampling in ["pixels", "smooth"] {
        let r = pulled(&format!("sampling={sampling}"));
        let mut export = full.clone();
        r.apply(&mut export).unwrap();
        let export = export.downscale(pw, ph);
        let mut preview = small.clone();
        r.apply_with(&mut preview.bytes, &units, glitchrx_core::recipe::NEVER)
            .unwrap();
        let strength = mean_diff(&small, &export);
        let error = mean_diff(&preview, &export);
        println!("pull ({sampling}): strength {strength:6.2}  preview error {error:6.2}");
        assert!(
            strength > 1.0,
            "the pull moved too little to test: {strength:.2}"
        );
        assert!(
            error < strength / 3.0,
            "preview error {error:.2} vs strength {strength:.2}"
        );
    }
}

/// Threads change nothing (0.4.2 phase 3c): every effect, and every invert
/// mode, gives the same bytes on one core as on all of them. The picture
/// is big enough for many blocks, so the work is really shared out.
#[test]
fn threads_give_the_same_bytes_as_one_core() {
    let (w, h) = (1000, 700);
    let mut seed = 0x1234_5678_9ABC_DEF1u64;
    let bytes: Vec<u8> = (0..w * h * 3)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            ((i / 3 % w) as u64 / 4 + seed % 40) as u8
        })
        .collect();
    let base = Raster::new(w, h, bytes);
    let one = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let mut cases: Vec<(String, String)> = REGISTRY
        .iter()
        .filter(|e| !e.strokes)
        .map(|e| (e.id.to_string(), String::new()))
        .collect();
    for mode in [
        "negative",
        "linear",
        "value",
        "hue",
        "saturation",
        "lightness",
        "solarize",
    ] {
        cases.push(("invert".into(), format!("mode={mode}")));
    }
    // Pixelsort's rows, and windows that start and end mid-row.
    for params in [
        "direction=horizontal",
        "hits=5,len=7%",
        "direction=horizontal,hits=5,len=7%",
    ] {
        cases.push(("pixelsort".into(), params.into()));
    }
    for (effect, params) in cases {
        for channels in [1, 2, 3] {
            let mut r = recipe(&effect, &params, 0xC0FFEE, Encoding::U8);
            r.channels = channels;
            let mut alone = base.clone();
            one.install(|| r.apply(&mut alone)).unwrap();
            let mut shared = base.clone();
            r.apply(&mut shared).unwrap();
            assert!(
                alone.bytes == shared.bytes,
                "{effect} {params} ({channels} channels)"
            );
        }
    } // Masks (every kind of component, feathered) and opacity.
    for (name, mask) in [("busy", busy_mask()), ("shapes", shapes_mask())] {
        for opacity in [1.0, 0.6] {
            let mut r = recipe("echo", "", 0xC0FFEE, Encoding::U8);
            r.steps[0].mask = Some(mask.clone());
            r.steps[0]
                .params
                .insert("opacity".into(), opacity.to_string());
            let mut alone = base.clone();
            one.install(|| r.apply(&mut alone)).unwrap();
            let mut shared = base.clone();
            r.apply(&mut shared).unwrap();
            assert!(alone.bytes == shared.bytes, "{name} mask at {opacity}");
            let m = r.steps[0].mask.as_ref().unwrap();
            let one_core = one
                .install(|| m.render(w, h, &base.bytes, glitchrx_core::recipe::NEVER))
                .unwrap();
            assert_eq!(
                one_core,
                m.render(w, h, &base.bytes, glitchrx_core::recipe::NEVER)
                    .unwrap(),
                "{name}"
            );
        }
    }
}
