//! `codec::decode` on any bytes: JPEG, PNG, TIFF and BMP, as sniffed.
//!
//! Raws are left out: photoRx's `raw` target feeds rx-raw, which reads
//! them for both apps, and developing one takes seconds. (WebP and AVIF
//! are only written, never read.)
#![no_main]

use glitchrx_core::codec::{self, Format};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if Format::sniff(data).is_some_and(Format::is_raw) {
        return;
    }
    let _ = codec::decode(data);
    // Open's thumbnails: a JPEG is shrunk inside its decoder, another path.
    let _ = codec::decode_scaled(data, Some((240, 240)));
});
