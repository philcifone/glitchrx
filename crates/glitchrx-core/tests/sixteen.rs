//! 16-bit pictures (0.6.0, D-97): the glitches look exactly as they do at
//! 8 bits, the photo steps gain precision, and setlists say their depth.

use std::collections::BTreeMap;
use std::path::PathBuf;

use glitchrx_core::codec::{self, Format};
use glitchrx_core::effects::{Group, REGISTRY};
use glitchrx_core::raster::{Depth, Picture, Raster16};
use glitchrx_core::{Encoding, Raster, Recipe, Step};

fn read(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A real 16-bit picture and its 8-bit picture. The 16-bit fixtures
/// hold 8-bit values times 257, so fine detail is added below the 8th bit
/// (within half a level, so the 8-bit picture stays the photo's).
fn both() -> (Raster16, Raster) {
    let img = codec::decode(&read("rgb16.png")).unwrap();
    let mut wide = img.wide.expect("rgb16.png has 16 bits");
    for (i, v) in wide.bytes.iter_mut().enumerate() {
        let fine = (i * 7919 % 257) as i32 - 128;
        *v = (*v as i32 + fine).clamp(0, 65535) as u16;
    }
    let narrow = wide.to_8();
    assert_eq!(narrow, img.raster);
    (wide, narrow)
}

fn setlist(steps: &[(&str, &str)], encoding: Encoding, channels: usize) -> Recipe {
    Recipe {
        encoding,
        channels,
        steps: steps
            .iter()
            .enumerate()
            .map(|(i, (e, p))| Step::new(e, p, 0xC0FFEE + i as u64).unwrap())
            .collect(),
        ..Recipe::default()
    }
}

/// The promise of D-97: any setlist without photo steps, run at 16 bits
/// and rounded to 8, gives exactly its 8-bit picture. Every glitch effect
/// in every encoding, mono, stereo and RGB, plus pixel sort and every
/// color mode of invert.
#[test]
fn glitches_look_the_same_at_16_bits() {
    let (wide, narrow) = both();
    let mut checked = 0;
    for e in REGISTRY
        .iter()
        .filter(|e| !e.strokes && e.group != Group::Adjust)
    {
        let mut cases: Vec<(Encoding, usize)> = Encoding::ALL.iter().map(|&enc| (enc, 1)).collect();
        cases.extend([(Encoding::U8, 2), (Encoding::U8, 3)]);
        for (enc, ch) in cases {
            let r = setlist(&[(e.id, "")], enc, ch);
            let at16 = r.render(&wide).unwrap();
            let at8 = r.render(&narrow).unwrap();
            assert_eq!(at16.to_8(), at8, "{} {enc} {ch}", e.id);
            checked += 1;
        }
    }
    for mode in [
        "negative",
        "linear",
        "value",
        "hue",
        "saturation",
        "lightness",
        "solarize",
    ] {
        let r = setlist(
            &[("invert", &format!("mode={mode},threshold=100"))],
            Encoding::U8,
            1,
        );
        assert_eq!(
            r.render(&wide).unwrap().to_8(),
            r.render(&narrow).unwrap(),
            "{mode}"
        );
    }
    assert!(checked > 300, "{checked}");
}

/// Chains too, with opacity and a crop: blending a glitch happens on the
/// 8-bit picture, as part of the glitch.
#[test]
fn chains_of_glitches_look_the_same_at_16_bits() {
    let (wide, narrow) = both();
    let chains: &[&[(&str, &str)]] = &[
        &[("echo", ""), ("bitcrush", "opacity=0.6"), ("pixelsort", "")],
        &[
            ("invert", "mode=negative"),
            ("reverb", "opacity=0.3"),
            ("shift", ""),
        ],
        &[
            ("phaser", ""),
            ("pixelsort", "direction=vertical"),
            ("eq", ""),
        ],
    ];
    for steps in chains {
        let mut r = setlist(steps, Encoding::S16Le, 2);
        r.work_size = Some(200);
        r.crop = Some(glitchrx_core::recipe::Crop {
            x: 0.1,
            y: 0.0,
            w: 0.8,
            h: 0.9,
        });
        assert_eq!(
            r.render(&wide).unwrap().to_8(),
            r.render(&narrow).unwrap(),
            "{steps:?}"
        );
    }
}

/// Photo steps at 16 bits: on a promoted 8-bit picture they land within
/// one level of their 8-bit result, and on a real 16-bit one they use
/// values between the 8-bit levels (that is the point).
#[test]
fn photo_steps_gain_precision() {
    let (wide, narrow) = both();
    let promoted = narrow.to_16();
    for (e, p) in [
        ("levels", "black=12,white=240,gamma=1.4"),
        ("curves", "points=0:0/64:52/192:204/255:255"),
        ("hsl", "saturation=30,hue=40"),
        ("balance", "midtones_red=12,midtones_blue=-12"),
        ("lighting", "highlights=-40,shadows=30"),
        ("channelmixer", "blue_green=40,red_blue=-30"),
    ] {
        let r = setlist(&[(e, p)], Encoding::U8, 1);
        let at8 = r.render(&narrow).unwrap();
        let near = r.render(&promoted).unwrap().to_8();
        let worst = near
            .bytes
            .iter()
            .zip(&at8.bytes)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst <= 1, "{e}: off by {worst}");
        let fine = r.render(&wide).unwrap();
        assert!(
            fine.bytes.iter().any(|&v| v % 257 != 0),
            "{e} kept no fine values"
        );
    }
}

/// The 16-bit golden hashes: any change to what a step does at 16 bits
/// shows here (the 8-bit ones are in `fixtures.rs`, unchanged by 0.6.0).
#[test]
fn golden_hashes_at_16_bits() {
    let (wide, _) = both();
    let mut hashes = BTreeMap::new();
    let lively = |id: &str| match id {
        "levels" => "black=12,white=240",
        "curves" => "points=0:0/64:52/192:204/255:255",
        "hsl" => "saturation=30",
        "balance" => "midtones_red=12,midtones_blue=-12",
        "lighting" => "highlights=-40,shadows=30,whites=12,blacks=-8",
        "channelmixer" => "blue_green=40,red_blue=-30",
        _ => "",
    };
    for e in REGISTRY.iter().filter(|e| !e.strokes) {
        let out = setlist(&[(e.id, lively(e.id))], Encoding::U8, 1)
            .render(&wide)
            .unwrap();
        let bytes: Vec<u8> = out.bytes.iter().flat_map(|v| v.to_le_bytes()).collect();
        hashes.insert(e.id.to_string(), blake3::hash(&bytes).to_hex().to_string());
    }
    insta::assert_yaml_snapshot!(hashes);
}

/// A setlist says its depth only when it is 16 (and only then needs
/// version 11); old setlists are 8-bit.
#[test]
fn setlists_record_their_depth() {
    let old = "format = \"glitchrx-setlist\"\nversion = 10\n\n[[jam]]\n\
               effect = \"invert\"\neffect_version = 1\nseed = 3\n";
    let r = Recipe::from_toml(old).unwrap();
    assert_eq!(r.depth, Depth::Eight);
    let text = r.to_toml();
    assert!(!text.contains("depth"), "{text}");
    assert!(text.contains("version = 7"), "{text}");

    let wide = Recipe {
        depth: Depth::Sixteen,
        ..r
    };
    let text = wide.to_toml();
    assert!(
        text.contains("depth = 16") && text.contains("version = 11"),
        "{text}"
    );
    assert_eq!(Recipe::from_toml(&text).unwrap().depth, Depth::Sixteen);
    assert!(Recipe::from_toml(&text.replace("depth = 16", "depth = 12")).is_err());
}

/// From a file to a file: a 16-bit TIFF through a 16-bit setlist comes
/// out a 16-bit TIFF and PNG; an 8-bit setlist on it gives what earlier
/// versions gave; an 8-bit photo in a 16-bit setlist is promoted.
#[test]
fn files_in_and_out_at_16_bits() {
    let img = codec::decode(&read("rgb16.tif")).unwrap();
    assert_eq!(img.depth(), Depth::Sixteen);
    let mut r = setlist(&[("levels", "black=20"), ("echo", "")], Encoding::U8, 1);
    let eight = r.render_image(&img).unwrap();
    assert_eq!(eight, Picture::Eight(r.render(&img.raster).unwrap()));
    r.depth = Depth::Sixteen;
    let pic = r.render_image(&img).unwrap();
    let Picture::Sixteen(ref out) = pic else {
        panic!("a 16-bit setlist renders 16 bits");
    };
    for f in [Format::Tiff, Format::Png] {
        let file = pic.encode_with(f, None, &Default::default()).unwrap();
        assert_eq!(
            codec::decode(&file).unwrap().wide.as_ref(),
            Some(out),
            "{f}"
        );
    }
    let jpeg = pic
        .encode_with(Format::Jpeg, None, &Default::default())
        .unwrap();
    assert!(codec::decode(&jpeg).unwrap().wide.is_none());

    let photo = codec::decode(&read("baseline-444.jpg")).unwrap();
    assert_eq!(photo.depth(), Depth::Eight);
    assert_eq!(r.render_image(&photo).unwrap().depth(), Depth::Sixteen);
}

/// A 16-bit TIFF over 256 MB decoded opens (the tiff crate refused one by
/// default: about 44 megapixels, below many cameras and film scans). This
/// one is 7600 x 6000, 45.6 megapixels, 274 MB of samples, as a Nikon Z7
/// or Sony A7R makes.
#[test]
fn a_large_16_bit_tiff_opens() {
    let (w, h) = (7600, 6000);
    let samples: Vec<u16> = (0..w * h * 3).map(|i| (i % 65_521) as u16).collect();
    let tiff = codec::encode(&Raster16::new16(w, h, samples), Format::Tiff, None).unwrap();
    assert!(tiff.len() > 256 << 20, "over the old limit");
    let img = codec::decode(&tiff).unwrap();
    assert_eq!((img.raster.width, img.raster.height), (w, h));
    let wide = img.wide.expect("kept at 16 bits");
    assert_eq!(wide.bytes[w * h * 3 - 1], ((w * h * 3 - 1) % 65_521) as u16);
}
