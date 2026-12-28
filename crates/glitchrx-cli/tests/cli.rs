//! End-to-end tests of the `glitchrx` binary: naming, formats, file
//! safety, recipes, encodings, exit codes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use glitchrx_core::codec::{self, Format};
use tempfile::TempDir;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/baseline-420.jpg")
}

/// Temp dir containing `photo.jpg` (a copy of a fixture).
fn workdir() -> TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::copy(fixture(), d.path().join("photo.jpg")).unwrap();
    d
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_glitchrx"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn auto_names_increment_and_input_is_untouched() {
    let d = workdir();
    let original = fs::read(d.path().join("photo.jpg")).unwrap();
    for _ in 0..3 {
        let o = run(d.path(), &["--echo", "photo.jpg"]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
    }
    // TIFF by default.
    for name in [
        "photo-glitch.tif",
        "photo-glitch-1.tif",
        "photo-glitch-2.tif",
    ] {
        assert!(d.path().join(name).exists(), "{name} missing");
    }
    // Bending a bent file continues the sequence, across formats.
    let o = run(
        d.path(),
        &["--shift", "--format", "png", "photo-glitch-1.tif"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(d.path().join("photo-glitch-3.png").exists());
    assert!(!d.path().join("photo-glitch-1-glitch.png").exists());
    assert_eq!(fs::read(d.path().join("photo.jpg")).unwrap(), original);
}

#[test]
fn second_positional_is_the_output() {
    let d = workdir();
    let o = run(d.path(), &["--echo", "photo.jpg", "mine.jpg"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(d.path().join("mine.jpg").exists());
    assert!(!d.path().join("photo-glitch.tif").exists());
}

#[test]
fn output_extension_decides_the_format() {
    let d = workdir();
    for (name, f) in [
        ("a.tif", Format::Tiff),
        ("b.png", Format::Png),
        ("c.jpeg", Format::Jpeg),
    ] {
        let o = run(d.path(), &["--echo", "photo.jpg", name]);
        assert_eq!(code(&o), 0, "{name}: {}", stderr(&o));
        let bytes = fs::read(d.path().join(name)).unwrap();
        assert_eq!(Format::sniff(&bytes), Some(f), "{name}");
        let img = codec::decode(&bytes).unwrap();
        assert_eq!((img.raster.width, img.raster.height), (480, 320));
    }
    // A contradicting --format and an unknown extension are usage errors.
    assert_eq!(
        code(&run(
            d.path(),
            &["--echo", "--format", "png", "photo.jpg", "x.tif"]
        )),
        2
    );
    assert_eq!(code(&run(d.path(), &["--echo", "photo.jpg", "x.gif"])), 2);

    // WebP and AVIF are written (not read), with their settings.
    let webp = |name: &str, extra: &[&str]| {
        let mut args = vec!["--echo", "--seed", "7", "photo.jpg", name];
        args.extend_from_slice(extra);
        let o = run(d.path(), &args);
        assert_eq!(code(&o), 0, "{name}: {}", stderr(&o));
        fs::read(d.path().join(name)).unwrap()
    };
    let lossy = webp("d.webp", &["--quality", "20"]);
    let lossless = webp("e.webp", &["--lossless"]);
    assert_eq!(&lossy[8..12], b"WEBP");
    assert!(lossy.len() < lossless.len());
    assert_eq!(webp("f.webp", &["--lossless"]), lossless, "deterministic");
    let avif = webp("g.avif", &["--avif-speed", "10"]);
    assert_eq!(&avif[4..12], b"ftypavif");
    // Out of range settings are usage errors.
    for bad in [["--quality", "0"], ["--avif-speed", "11"]] {
        let o = run(d.path(), &["--echo", "photo.jpg", "h.avif", bad[0], bad[1]]);
        assert_eq!(code(&o), 2, "{bad:?}");
    }
}

#[test]
fn every_input_format_is_read() {
    let d = workdir();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    for name in ["rgb16.png", "lzw.tif", "cmyk.jpg", "orient-6.jpg"] {
        fs::copy(fixtures.join(name), d.path().join(name)).unwrap();
        let o = run(d.path(), &["--invert", "hits=0", "--format", "png", name]);
        assert_eq!(code(&o), 0, "{name}: {}", stderr(&o));
    }
}

/// 16 bits (D-97): a 16-bit TIFF stays 16-bit through effect flags, the
/// saved setlist says so, `--depth 8` gives an 8-bit file, and an 8-bit
/// JPEG stays 8 unless asked.
#[test]
fn sixteen_bit_photos_stay_sixteen_bits() {
    let d = workdir();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    fs::copy(fixtures.join("rgb16.tif"), d.path().join("wide.tif")).unwrap();
    let wide = |name: &str| {
        codec::decode(&fs::read(d.path().join(name)).unwrap())
            .unwrap()
            .wide
            .is_some()
    };
    let o = run(
        d.path(),
        &[
            "--levels",
            "black=20",
            "wide.tif",
            "-o",
            "a.tif",
            "--save-setlist",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(wide("a.tif"));
    let setlist = fs::read_to_string(d.path().join("a.setlist.toml")).unwrap();
    assert!(setlist.contains("depth = 16"), "{setlist}");
    let o = run(
        d.path(),
        &["--setlist", "a.setlist.toml", "wide.tif", "-o", "b.png"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(wide("b.png"));
    let o = run(
        d.path(),
        &["--levels", "--depth", "8", "wide.tif", "-o", "c.tif"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(!wide("c.tif"));
    let o = run(d.path(), &["--levels", "photo.jpg", "-o", "d.png"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(!wide("d.png"));
    let o = run(
        d.path(),
        &["--levels", "--depth", "16", "photo.jpg", "-o", "e.png"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(wide("e.png"));
    let o = run(d.path(), &["--levels", "--depth", "12", "photo.jpg"]);
    assert_eq!(code(&o), 2);
}

#[test]
fn existing_output_is_refused_without_force() {
    let d = workdir();
    fs::write(d.path().join("taken.jpg"), b"keep me").unwrap();
    let o = run(d.path(), &["--echo", "photo.jpg", "-o", "taken.jpg"]);
    assert_eq!(code(&o), 3);
    assert_eq!(fs::read(d.path().join("taken.jpg")).unwrap(), b"keep me");
    let o = run(
        d.path(),
        &["--echo", "photo.jpg", "-o", "taken.jpg", "--force"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_ne!(fs::read(d.path().join("taken.jpg")).unwrap(), b"keep me");
}

#[test]
fn input_is_refused_even_with_force() {
    let d = workdir();
    let original = fs::read(d.path().join("photo.jpg")).unwrap();
    let o = run(d.path(), &["--echo", "photo.jpg", "photo.jpg", "--force"]);
    assert_eq!(code(&o), 3, "{}", stderr(&o));
    assert!(stderr(&o).contains("input"));

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("photo.jpg", d.path().join("link.jpg")).unwrap();
        fs::hard_link(d.path().join("photo.jpg"), d.path().join("hard.jpg")).unwrap();
        for target in ["link.jpg", "hard.jpg"] {
            let o = run(d.path(), &["--echo", "photo.jpg", "-o", target, "--force"]);
            assert_eq!(code(&o), 3, "{target}: {}", stderr(&o));
        }
    }
    assert_eq!(fs::read(d.path().join("photo.jpg")).unwrap(), original);
}

#[test]
fn recipe_save_and_replay_is_identical() {
    let d = workdir();
    let o = run(
        d.path(),
        &[
            "--reverb",
            "--stutter",
            "chunk=32,encoding=s16be,hits=3",
            "--encoding",
            "ulaw",
            "--save-recipe",
            "photo.jpg",
            "-o",
            "a.tif",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let recipe = fs::read_to_string(d.path().join("a.setlist.toml")).unwrap();
    assert!(recipe.contains("encoding = \"ulaw\""), "{recipe}");
    assert!(recipe.contains("encoding = \"s16be\""), "{recipe}");
    let o = run(
        d.path(),
        &["--recipe", "a.setlist.toml", "photo.jpg", "-o", "b.tif"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        fs::read(d.path().join("a.tif")).unwrap(),
        fs::read(d.path().join("b.tif")).unwrap()
    );
    // --encoding on replay changes the recipe-wide encoding (not the
    // step's own override), so the result differs.
    let o = run(
        d.path(),
        &[
            "--recipe",
            "a.setlist.toml",
            "--encoding",
            "u8",
            "photo.jpg",
            "-o",
            "c.tif",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_ne!(
        fs::read(d.path().join("a.tif")).unwrap(),
        fs::read(d.path().join("c.tif")).unwrap()
    );
}

#[test]
fn same_seed_same_output() {
    let d = workdir();
    for out in ["a.png", "b.png"] {
        let o = run(
            d.path(),
            &["--shuffle", "--echo", "--seed", "77", "photo.jpg", out],
        );
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert!(stdout(&o).contains("seed 77"));
    }
    assert_eq!(
        fs::read(d.path().join("a.png")).unwrap(),
        fs::read(d.path().join("b.png")).unwrap()
    );
}

#[test]
fn version_1_recipes_are_refused_with_a_pointer() {
    let d = workdir();
    fs::write(
        d.path().join("old.toml"),
        "format = \"glitcharaxia-recipe\"\nversion = 1\nmode = \"safe\"\n",
    )
    .unwrap();
    let o = run(d.path(), &["--recipe", "old.toml", "photo.jpg"]);
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("archive/jpeg-bytes"), "{}", stderr(&o));
}

#[test]
fn batch_mode() {
    let d = workdir();
    fs::copy(fixture(), d.path().join("two.jpg")).unwrap();
    let o = run(
        d.path(),
        &["--backwards", "--batch", "photo.jpg", "two.jpg"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(d.path().join("photo-glitch.tif").exists());
    assert!(d.path().join("two-glitch.tif").exists());
}

#[test]
fn usage_errors() {
    let d = workdir();
    assert_eq!(code(&run(d.path(), &["photo.jpg"])), 2, "no effect");
    assert_eq!(code(&run(d.path(), &["--echo", "decay=5", "photo.jpg"])), 2);
    assert_eq!(
        code(&run(d.path(), &["--echo", "encoding=mp3", "photo.jpg"])),
        2
    );
    assert_eq!(
        code(&run(d.path(), &["--echo", "--channels", "4", "photo.jpg"])),
        2
    );
    assert_eq!(
        code(&run(
            d.path(),
            &["--echo", "--encoding", "mp3", "photo.jpg"]
        )),
        2
    );
    // Retired 2a options.
    assert_eq!(
        code(&run(d.path(), &["--echo", "--reverse", "photo.jpg"])),
        2
    );
    assert_eq!(
        code(&run(d.path(), &["--echo", "--restart", "10%", "photo.jpg"])),
        2
    );
    assert_eq!(code(&run(d.path(), &["--echo", "bogus=1", "photo.jpg"])), 2);
    assert_eq!(code(&run(d.path(), &["--nosuch", "photo.jpg"])), 2);
}

#[test]
fn unknown_and_broken_inputs() {
    let d = workdir();
    fs::write(d.path().join("x.gif"), b"GIF89a....").unwrap();
    assert_eq!(code(&run(d.path(), &["--echo", "x.gif"])), 4);
    fs::write(d.path().join("x.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    assert_eq!(code(&run(d.path(), &["--echo", "x.png"])), 1);
}

#[test]
fn info_and_list() {
    let d = workdir();
    let o = run(d.path(), &["--info", "photo.jpg"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("480 x 320"));
    assert!(stdout(&o).contains("jpeg"));
    let o = run(d.path(), &["--list"]);
    assert_eq!(code(&o), 0);
    for e in [
        "echo",
        "delay",
        "reverb",
        "amplify",
        "invert",
        "bitcrush",
        "backwards",
        "shift",
        "shuffle",
        "stutter",
    ] {
        assert!(
            stdout(&o).contains(&format!("--{e}")),
            "{e} missing from --list"
        );
    }
}

#[test]
fn work_size_shrinks_or_scales_back_and_is_saved_in_the_recipe() {
    let d = workdir();
    let size = |name: &str| {
        let img = codec::decode(&fs::read(d.path().join(name)).unwrap()).unwrap();
        (img.raster.width, img.raster.height)
    };
    let o = run(
        d.path(),
        &[
            "--invert",
            "--work-size",
            "120",
            "--save-recipe",
            "photo.jpg",
            "small.png",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(size("small.png"), (120, 80));
    let recipe = fs::read_to_string(d.path().join("small.setlist.toml")).unwrap();
    assert!(recipe.contains("work_size = 120"), "{recipe}");

    let o = run(
        d.path(),
        &[
            "--invert",
            "--work-size",
            "120",
            "--scale-back",
            "photo.jpg",
            "big.png",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(size("big.png"), (480, 320));

    // Replaying the recipe gives the same file.
    let o = run(
        d.path(),
        &["--recipe", "small.setlist.toml", "photo.jpg", "again.png"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        fs::read(d.path().join("again.png")).unwrap(),
        fs::read(d.path().join("small.png")).unwrap()
    );
    assert_eq!(
        code(&run(
            d.path(),
            &["--invert", "--work-size", "10", "photo.jpg"]
        )),
        2
    );
}

#[test]
fn crop_keeps_part_of_the_photo_and_is_saved_in_the_recipe() {
    let d = workdir();
    let o = run(
        d.path(),
        &[
            "--invert",
            "--crop",
            "0.25,0,0.5,0.5",
            "--save-recipe",
            "photo.jpg",
            "crop.png",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let img = codec::decode(&fs::read(d.path().join("crop.png")).unwrap()).unwrap();
    assert_eq!((img.raster.width, img.raster.height), (240, 160));
    let recipe = fs::read_to_string(d.path().join("crop.setlist.toml")).unwrap();
    assert!(recipe.contains("[crop]"), "{recipe}");
    let o = run(
        d.path(),
        &["--invert", "--crop", "0.75,0,0.5,1", "photo.jpg", "bad.png"],
    );
    assert_ne!(code(&o), 0);
    assert!(stderr(&o).contains("crop"), "{}", stderr(&o));
}

/// `--crop-result` frames the finished picture: the whole photo's glitch,
/// cut afterwards (D-69). It needs `--crop`.
#[test]
fn crop_result_frames_the_finished_picture() {
    let d = workdir();
    let echo = ["--echo", "delay=0.4rows", "--seed", "5"];
    let o = run(d.path(), &[&echo[..], &["photo.jpg", "whole.png"]].concat());
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let args = [
        &echo[..],
        &[
            "--crop",
            "0.25,0,0.5,0.5",
            "--crop-result",
            "--save-recipe",
            "photo.jpg",
            "framed.png",
        ],
    ]
    .concat();
    let o = run(d.path(), &args);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let whole = codec::decode(&fs::read(d.path().join("whole.png")).unwrap()).unwrap();
    let framed = codec::decode(&fs::read(d.path().join("framed.png")).unwrap()).unwrap();
    assert_eq!(framed.raster, whole.raster.crop(120, 0, 240, 160));
    let recipe = fs::read_to_string(d.path().join("framed.setlist.toml")).unwrap();
    assert!(recipe.contains("crop_result = true"), "{recipe}");
    let o = run(
        d.path(),
        &["--invert", "--crop-result", "photo.jpg", "x.png"],
    );
    assert_eq!(code(&o), 2, "{}", stderr(&o));
}

/// `--straighten` and `--perspective` tilt the photo, or with
/// `--crop-result` the finished picture, and are saved in the setlist.
#[test]
fn straighten_and_perspective_tilt_the_photo_or_the_result() {
    let d = workdir();
    let tilts = ["--straighten", "-4.5", "--perspective", "-20,10"];
    let run_to = |more: &[&str], out: &str| {
        let args = [
            &["--echo", "delay=0.4rows", "--seed", "5"],
            more,
            &["photo.jpg", out],
        ];
        let o = run(d.path(), &args.concat());
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        codec::decode(&fs::read(d.path().join(out)).unwrap())
            .unwrap()
            .raster
    };
    let whole = run_to(&[], "whole.png");
    let photo = run_to(&[&tilts[..], &["--save-recipe"]].concat(), "photo.png");
    let result = run_to(&[&tilts[..], &["--crop-result"]].concat(), "result.png");
    let tilt = glitchrx_core::recipe::Tilt {
        angle: -4.5,
        vertical: -20.0,
        horizontal: 10.0,
    };
    assert_eq!(result, tilt.apply(&whole));
    assert_ne!(photo, result);
    let recipe = fs::read_to_string(d.path().join("photo.setlist.toml")).unwrap();
    assert!(
        recipe.contains("angle = -4.5") && recipe.contains("on = \"photo\""),
        "{recipe}"
    );
    let o = run(d.path(), &["--straighten", "60", "photo.jpg", "x.png"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
}

#[test]
fn a_project_replays_to_the_same_picture_and_carries_the_original() {
    let d = workdir();
    let o = run(
        d.path(),
        &[
            "--echo",
            "--bitcrush",
            "--seed",
            "9",
            "--project",
            "photo.jpg",
            "-o",
            "a.png",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("project a.glrx"), "{}", stdout(&o));
    let o = run(d.path(), &["a.glrx", "b.png"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        fs::read(d.path().join("a.png")).unwrap(),
        fs::read(d.path().join("b.png")).unwrap(),
        "the project's own recipe, on its own original"
    );
    let o = run(d.path(), &["--info", "a.glrx"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let info = stdout(&o);
    assert!(info.contains("original     photo.jpg"), "{info}");
    assert!(info.contains("2 jams: echo, bitcrush"), "{info}");
    assert!(info.contains("preview"), "{info}");
}

#[test]
fn pictures_from_a_project_take_its_name() {
    let d = workdir();
    let o = run(
        d.path(),
        &["--echo", "--project=edit-glitch-2.glrx", "photo.jpg"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // The picture is named after the project, not the photo inside it.
    let o = run(d.path(), &["edit-glitch-2.glrx", "--format", "png"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        d.path().join("edit-glitch-2.png").exists(),
        "{}",
        stdout(&o)
    );
    let o = run(d.path(), &["edit-glitch-2.glrx", "--format", "png"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        d.path().join("edit-glitch-2-1.png").exists(),
        "{}",
        stdout(&o)
    );
    // A new project from one is a new version, never the input itself.
    let o = run(
        d.path(),
        &["edit-glitch-2.glrx", "--format", "png", "--project"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        d.path().join("edit-glitch-3.glrx").exists(),
        "{}",
        stdout(&o)
    );
}

#[test]
fn a_project_takes_no_other_recipe() {
    let d = workdir();
    let o = run(d.path(), &["--echo", "--project", "photo.jpg"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(d.path(), &["--echo", "photo-glitch.glrx"]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("its own setlist"), "{}", stderr(&o));
    // Named like a project but not one.
    fs::write(d.path().join("fake.glrx"), b"hello").unwrap();
    let o = run(d.path(), &["fake.glrx"]);
    assert_eq!(code(&o), 1);
    assert!(
        stderr(&o).contains("not a glitchRx project"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn a_project_may_be_saved_over_with_force_but_a_photo_never() {
    let d = workdir();
    let o = run(d.path(), &["--echo", "--project=edit.glrx", "photo.jpg"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    // Over itself: refused without --force, done with it.
    let o = run(
        d.path(),
        &["edit.glrx", "--project=edit.glrx", "-o", "x.png"],
    );
    assert_eq!(code(&o), 3, "{}", stderr(&o));
    assert!(stderr(&o).contains("already exists"), "{}", stderr(&o));
    let o = run(
        d.path(),
        &[
            "edit.glrx",
            "--project=edit.glrx",
            "-o",
            "y.png",
            "--force",
            "--work-size",
            "120",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let o = run(d.path(), &["--info", "edit.glrx"]);
    assert!(stdout(&o).contains("work size 120"), "{}", stdout(&o));
    // A photo stays protected, even with --force.
    let before = fs::read(d.path().join("photo.jpg")).unwrap();
    let o = run(
        d.path(),
        &[
            "--echo",
            "--project=photo.jpg",
            "--force",
            "photo.jpg",
            "-o",
            "z.png",
        ],
    );
    assert_eq!(code(&o), 3, "{}", stderr(&o));
    assert_eq!(fs::read(d.path().join("photo.jpg")).unwrap(), before);
}

/// A raw fixture copied into `dir`, or none when `just raw-fixtures` has
/// not downloaded it.
fn raw_fixture(dir: &Path, name: &str) -> bool {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/raw")
        .join(name);
    if !from.exists() {
        eprintln!("skipped: {name} is missing (run `just raw-fixtures`)");
        return false;
    }
    fs::copy(from, dir.join(name)).unwrap();
    true
}

/// DNG out of any photo (D-98), and RAF or CR2 refused as outputs.
#[test]
fn dng_is_an_output_and_raws_are_not() {
    let d = workdir();
    let o = run(d.path(), &["--echo", "photo.jpg", "-o", "a.dng"]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let dng = fs::read(d.path().join("a.dng")).unwrap();
    assert_eq!(Format::sniff(&dng), Some(Format::Dng));
    // An 8-bit photo widened: it opens again as the picture written.
    let tif = run(
        d.path(),
        &["--echo", "--seed", "1", "photo.jpg", "-o", "b.tif"],
    );
    assert_eq!(code(&tif), 0);
    let o = run(
        d.path(),
        &["--echo", "--seed", "1", "photo.jpg", "-o", "b.dng"],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let back = |n: &str| {
        codec::decode(&fs::read(d.path().join(n)).unwrap())
            .unwrap()
            .raster
    };
    assert_eq!(back("b.dng"), back("b.tif"));
    for name in ["c.raf", "c.CR2"] {
        let o = run(d.path(), &["--echo", "photo.jpg", "-o", name]);
        assert_eq!(code(&o), 2, "{name}");
        assert!(stderr(&o).contains("cannot write them"), "{}", stderr(&o));
    }
}

/// A raw opens at 16 bits, a `[develop]` table shapes it and is kept in
/// what is written, and a project carries the raw (D-98).
#[test]
fn raws_in_dngs_and_projects_out() {
    let d = workdir();
    if !raw_fixture(d.path(), "EOS_6D_RAW.CR2") {
        return;
    }
    let o = run(
        d.path(),
        &[
            "--levels",
            "EOS_6D_RAW.CR2",
            "-o",
            "a.dng",
            "--save-setlist",
            "--project",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let a = codec::decode(&fs::read(d.path().join("a.dng")).unwrap()).unwrap();
    assert!(a.wide.is_some());
    let setlist = fs::read_to_string(d.path().join("a.setlist.toml")).unwrap();
    assert!(
        setlist.contains("depth = 16") && setlist.contains("[develop]\nversion = 4"),
        "{setlist}"
    );
    let info = stdout(&run(d.path(), &["a.glrx", "--info"]));
    assert!(
        info.contains("EOS_6D_RAW.CR2") && info.contains("Canon"),
        "{info}"
    );

    // The look it was made with is recorded, so it opens the same later.
    // Brighter, through the setlist's [develop] table.
    let lit = setlist.replace("[develop]\n", "[develop]\nexposure = 1.0\n");
    fs::write(d.path().join("lit.setlist.toml"), lit).unwrap();
    let o = run(
        d.path(),
        &[
            "--setlist",
            "lit.setlist.toml",
            "EOS_6D_RAW.CR2",
            "-o",
            "b.tif",
            "--save-setlist",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let plain = run(
        d.path(),
        &[
            "--setlist",
            "a.setlist.toml",
            "EOS_6D_RAW.CR2",
            "-o",
            "c.tif",
        ],
    );
    assert_eq!(code(&plain), 0, "{}", stderr(&plain));
    let read = |n: &str| fs::read(d.path().join(n)).unwrap();
    assert_ne!(read("b.tif"), read("c.tif"));
    assert!(
        String::from_utf8(read("b.setlist.toml"))
            .unwrap()
            .contains("exposure = 1.0")
    );
    // A JPEG has no use for it: its setlist drops the table.
    let o = run(
        d.path(),
        &[
            "--setlist",
            "lit.setlist.toml",
            "photo.jpg",
            "-o",
            "d.tif",
            "--save-setlist",
        ],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        !String::from_utf8(read("d.setlist.toml"))
            .unwrap()
            .contains("[develop]")
    );
}
