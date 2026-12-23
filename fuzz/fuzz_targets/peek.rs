//! The readers behind Open's thumbnails, which seek to the few bytes they
//! need: the previews inside a RAF, CR2 and DNG, and an uncompressed TIFF
//! read a row at a time. Each refuses the others' files within a few bytes,
//! so all four get every input.
#![no_main]

use std::io::Cursor;

use glitchrx_serve::peek;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = peek::raf_preview_from(Cursor::new(data));
    let _ = peek::cr2_preview_from(Cursor::new(data));
    let _ = peek::dng_preview_from(Cursor::new(data), 240);
    let _ = peek::sampled_tiff_from(Cursor::new(data), 240);
});
