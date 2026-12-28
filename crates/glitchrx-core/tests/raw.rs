//! Raw photos (0.7.0, D-98): RAF, CR2 and DNG open as 16-bit pictures
//! through photoRx's rx-raw, setlists keep a raw's `[develop]` table, the
//! location comes out of raws without touching the picture, and DNG goes
//! out both ways.
//!
//! The raws themselves are downloaded by `just raw-fixtures` (three CC0
//! files from raw.pixls.us, `tests/raw/README.md`); the tests that need
//! them say "skipped" without them. The rest make their own DNGs.

#![cfg(feature = "raw")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use glitchrx_core::codec::{self, Format};
use glitchrx_core::raster::{Depth, Picture};
use glitchrx_core::raw::{self, Develop};
use glitchrx_core::{Raster, Recipe, Step, meta};

const RAF: &str = "DSCF0734.RAF";
const CR2: &str = "EOS_6D_RAW.CR2";
const DNG: &str = "IMG_20190918_164153.dng";

/// A raw fixture's bytes, or none (and a note) when it was not downloaded.
fn raw_fixture(name: &str) -> Option<Vec<u8>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/raw")
        .join(name);
    match std::fs::read(&path) {
        Ok(b) => Some(b),
        Err(_) => {
            eprintln!("skipped: {name} is missing (run `just raw-fixtures`)");
            None
        }
    }
}

fn hash16(samples: &[u16]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
    blake3::hash(&bytes).to_hex()[..16].to_string()
}

/// A small 16-bit picture with smooth ramps and fine detail.
fn ramp(w: usize, h: usize) -> Picture {
    let mut s = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            s.push((x * 65535 / (w - 1)) as u16);
            s.push((y * 65535 / (h - 1)) as u16);
            s.push(((x * 7919 + y * 104729) % 65536) as u16);
        }
    }
    Picture::Sixteen(Raster::from_samples(w, h, s))
}

#[test]
fn raws_open_at_16_bits_upright() {
    for (name, format) in [(RAF, Format::Raf), (CR2, Format::Cr2), (DNG, Format::Dng)] {
        let Some(bytes) = raw_fixture(name) else {
            continue;
        };
        assert_eq!(Format::sniff(&bytes), Some(format), "{name}");
        let img = codec::decode(&bytes).unwrap();
        assert_eq!(img.format, format);
        assert_eq!(img.depth(), Depth::Sixteen, "{name}");
        let wide = img.wide.as_ref().unwrap();
        let info = raw::probe(&bytes).unwrap();
        assert_eq!(
            (wide.width, wide.height),
            (info.width, info.height),
            "{name}"
        );
        // The 8-bit picture is the 16 bits rounded, as a 16-bit TIFF's is.
        assert_eq!(wide.to_8(), img.raster, "{name}");
        assert!(img.icc.is_none(), "a developed raw is sRGB");
    }
}

/// The promise rx-raw makes (the same bytes everywhere) holds through
/// glitchRx, a jam included. New hashes mean a new rx-raw developing or a
/// changed jam: both deliberate.
#[test]
fn golden_hashes_of_raws() {
    let mut hashes = BTreeMap::new();
    for name in [RAF, CR2, DNG] {
        let Some(bytes) = raw_fixture(name) else {
            return;
        };
        // The first look is every old project's, so its hashes never change;
        // the other is a raw opened today.
        for (look, settings) in [("", raw::unrecorded()), (" today", raw::as_shot())] {
            let img = codec::decode_developed(&bytes, &settings).unwrap();
            hashes.insert(
                format!("{name} developed{look}"),
                hash16(&img.wide.as_ref().unwrap().bytes),
            );
            let recipe = Recipe {
                depth: Depth::Sixteen,
                work_size: Some(1024),
                steps: vec![
                    Step::new("echo", "delay=2.5rows", 7).unwrap(),
                    Step::new("levels", "", 8).unwrap(),
                ],
                ..Recipe::default()
            };
            let Picture::Sixteen(out) = recipe.render_image(&img).unwrap() else {
                panic!("a raw renders at 16 bits");
            };
            hashes.insert(format!("{name} echo{look}"), hash16(&out.bytes));
        }
    }
    insta::assert_yaml_snapshot!(hashes);
}

#[test]
fn a_develop_table_changes_the_picture_and_as_shot_does_not() {
    let Some(bytes) = raw_fixture(CR2) else {
        return;
    };
    let plain = codec::decode(&bytes).unwrap();
    let same = codec::decode_developed(&bytes, &raw::as_shot()).unwrap();
    assert_eq!(plain.wide, same.wide);
    let brighter = Develop {
        exposure: 0.7,
        ..raw::as_shot()
    };
    let lit = codec::decode_developed(&bytes, &brighter).unwrap();
    assert_ne!(plain.wide, lit.wide);
    let mean = |img: &codec::Image| {
        let w = img.wide.as_ref().unwrap();
        w.bytes.iter().map(|&v| v as u64).sum::<u64>() / w.bytes.len() as u64
    };
    assert!(mean(&lit) > mean(&plain));
    // A JPEG ignores them.
    let jpg = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/baseline-420.jpg"),
    )
    .unwrap();
    assert_eq!(
        codec::decode_developed(&jpg, &brighter).unwrap().raster,
        codec::decode(&jpg).unwrap().raster
    );
}

#[test]
fn location_comes_out_of_raws_and_the_picture_stays() {
    for name in [RAF, CR2, DNG] {
        let Some(bytes) = raw_fixture(name) else {
            continue;
        };
        let clean = meta::remove_location(&bytes).unwrap();
        assert_eq!(clean.len(), bytes.len(), "{name}: nothing moves");
        assert_eq!(
            codec::decode(&clean).unwrap().wide,
            codec::decode(&bytes).unwrap().wide,
            "{name}"
        );
    }
}

#[test]
fn thumbnails_of_raws_are_small() {
    for name in [RAF, CR2, DNG] {
        let Some(bytes) = raw_fixture(name) else {
            continue;
        };
        let t = codec::decode_scaled(&bytes, Some((240, 240))).unwrap();
        assert!(t.raster.width <= 240 && t.raster.height <= 240, "{name}");
        assert!(t.raster.width.max(t.raster.height) >= 200, "{name}");
        assert!(t.wide.is_none());
    }
}

/// A linear DNG glitchRx writes opens again as the picture written: rx-raw
/// knows its own linear DNGs and develops them with no look.
#[test]
fn linear_dngs_come_back_as_they_went_out() {
    let picture = ramp(96, 64);
    let dng = raw::linear_dng(&picture, None, None, false).unwrap();
    assert_eq!(Format::sniff(&dng), Some(Format::Dng));
    let back = codec::decode(&dng).unwrap();
    let Picture::Sixteen(sent) = &picture else {
        unreachable!()
    };
    let got = back.wide.unwrap();
    assert_eq!((got.width, got.height), (96, 64));
    let worst = sent
        .bytes
        .iter()
        .zip(&got.bytes)
        .map(|(&a, &b)| (a as i32 - b as i32).abs())
        .max()
        .unwrap();
    // The sRGB curve is undone and redone in floating point: within half
    // an 8-bit level (128 of 65535; measured 78, in the darkest tones).
    assert!(worst <= 128, "worst difference {worst}");
    let off8 = back
        .raster
        .bytes
        .iter()
        .zip(&sent.to_8().bytes)
        .map(|(&a, &b)| (a as i32 - b as i32).abs())
        .max()
        .unwrap();
    assert!(off8 <= 1, "8-bit difference {off8}");
    // The encoder's DNG is the same file, an 8-bit picture widened.
    let eight = Picture::Eight(sent.to_8());
    let via_codec = eight
        .encode_with(Format::Dng, None, &Default::default())
        .unwrap();
    assert_eq!(
        via_codec,
        raw::linear_dng(&eight, None, None, false).unwrap()
    );
    assert_eq!(codec::decode(&via_codec).unwrap().raster, sent.to_8());
}

/// A DNG of a raw: the camera's metadata comes along, never its location.
#[test]
fn dngs_of_raws_keep_the_camera_and_lose_the_location() {
    for name in [RAF, CR2] {
        let Some(bytes) = raw_fixture(name) else {
            continue;
        };
        let img = codec::decode(&bytes).unwrap();
        let picture = Picture::Sixteen(img.wide.clone().unwrap());
        let linear = raw::linear_dng(&picture, None, Some(&bytes), false).unwrap();
        let converted = raw::raw_dng(&bytes, name, false).unwrap();
        // The same bytes every time, across a change of second (rawler
        // stamps the time of a conversion; glitchRx blanks it).
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(
            raw::raw_dng(&bytes, name, false).unwrap(),
            converted,
            "{name}"
        );
        assert_eq!(
            raw::linear_dng(&picture, None, Some(&bytes), false).unwrap(),
            linear,
            "{name}"
        );
        for dng in [&linear, &converted] {
            assert_eq!(Format::sniff(dng), Some(Format::Dng), "{name}");
            // Already clean: removing the location again changes nothing.
            assert_eq!(&meta::remove_location(dng).unwrap(), dng, "{name}");
            let info = raw::probe(dng).unwrap();
            assert_eq!(info.model, raw::probe(&bytes).unwrap().model, "{name}");
        }
        // The raw DNG holds the sensor's data: it develops as the raw does.
        let again = codec::decode(&converted).unwrap();
        assert_eq!(
            (again.raster.width, again.raster.height),
            (img.raster.width, img.raster.height),
            "{name}"
        );
    }
    // A DNG goes out as itself (less any location).
    if let Some(bytes) = raw_fixture(DNG) {
        assert_eq!(
            raw::raw_dng(&bytes, DNG, false).unwrap(),
            meta::remove_location(&bytes).unwrap()
        );
    }
    // A JPEG has no sensor data to convert.
    assert!(raw::raw_dng(b"\xFF\xD8\xFF\xE0", "a.jpg", false).is_err());
}

#[test]
fn setlists_keep_a_raws_settings() {
    let mut r = Recipe {
        depth: Depth::Sixteen,
        ..Recipe::default()
    };
    // The first look as shot writes nothing: still version 11 for a 16-bit
    // setlist.
    r.develop = raw::kept(raw::unrecorded());
    assert!(!r.to_toml().contains("[develop]"));
    assert_eq!(r.needed_version(), 11);
    // Today's look says so, or the setlist would come back as the first one.
    r.develop = raw::kept(raw::as_shot());
    let text = r.to_toml();
    assert!(text.contains("[develop]"), "{text}");
    assert_eq!(Recipe::from_toml(&text).unwrap().develop, r.develop);
    r.develop = Some(Develop {
        temperature: Some(4800.0),
        exposure: 0.7,
        ..raw::as_shot()
    });
    let text = r.to_toml();
    assert!(text.contains("version = 12"), "{text}");
    assert!(text.contains("[develop]"), "{text}");
    let back = Recipe::from_toml(&text).unwrap();
    assert_eq!(back.develop, r.develop);
    // A version 1 table (photoRx 0.7.0 to 0.9.0) reads as version 2, its
    // Highlights' sign changed; an as-shot table as none.
    let head = "format = \"glitchrx-setlist\"\nversion = 11\ndepth = 16\n";
    let photorx = format!("{head}\n[develop]\nversion = 1\nexposure = 0.7\nhighlights = 60.0\n");
    let d = Recipe::from_toml(&photorx).unwrap().develop.unwrap();
    assert_eq!((d.version, d.exposure, d.highlights), (2, 0.7, -60.0));
    let empty = format!("{head}\n[develop]\nversion = 1\n");
    assert_eq!(Recipe::from_toml(&empty).unwrap().develop, None);
    // photoRx 0.10.0's new keys read, and are written back as they were.
    let new = format!(
        "{head}\n[develop]\nversion = 2\nwhites = 10.0\ncurve = \"0:0/64:52/192:204/255:255\"\n\
         rebuild_highlights = true\nnoise = 30.0\ndehaze = 40.0\nvibrance = 30.0\nsharpen = 40.0\n"
    );
    let r = Recipe::from_toml(&new).unwrap();
    let d = r.develop.unwrap();
    assert!(d.rebuild_highlights && d.curve.is_some() && d.sharpen == 40.0);
    assert_eq!(Recipe::from_toml(&r.to_toml()).unwrap().develop, r.develop);
    // Out of range, a newer developing, or an unknown field: refused.
    for bad in ["exposure = 9", "version = 7", "sharpness = 2", "noise = -5"] {
        let text = format!("{head}\n[develop]\n{bad}\n");
        assert!(Recipe::from_toml(&text).is_err(), "{bad}");
    }
}

#[test]
fn leaving_a_raw_as_it_is_means_nothing_changes_it() {
    let mut r = Recipe::default();
    assert!(raw::leaves_as_is(&r));
    r.develop = Some(Develop {
        exposure: 0.3,
        ..raw::as_shot()
    });
    assert!(!raw::leaves_as_is(&r));
    // A border alone is a change too.
    let bordered = "format = \"glitchrx-setlist\"\nversion = 18\n[paper]\nborder = [0.1, 0.1, 0.1, 0.1]\ncolor = \"#ffffff\"\n";
    let bordered = glitchrx_core::Recipe::from_toml(bordered).unwrap();
    assert!(!raw::leaves_as_is(&bordered));
    r.develop = None;
    r.work_size = Some(800);
    assert!(!raw::leaves_as_is(&r));
    r.work_size = None;
    r.steps.push(Step::new("echo", "", 1).unwrap());
    assert!(!raw::leaves_as_is(&r));
}

#[test]
fn raws_cannot_be_written_and_dng_can() {
    assert!(Format::Dng.writable() && Format::Dng.readable());
    assert!(!Format::Raf.writable() && Format::Raf.readable());
    assert!(!Format::Cr2.writable());
    let r = Raster::new(2, 2, vec![9; 12]);
    assert!(codec::encode(&r, Format::Raf, None).is_err());
    assert_eq!(Format::parse("DNG"), Some(Format::Dng));
    assert_eq!(Format::parse("raf"), Some(Format::Raf));
}
