//! A project (`.glrx`) from any bytes: opened whole, and its preview alone
//! as Open's thumbnails read it. photoRx's grid reads `.glrx` files too.
#![no_main]

use std::io::Cursor;

use glitchrx_core::project::{self, Project};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = project::preview_of(Cursor::new(data));
    let _ = Project::from_bytes(data);
});
