//! A setlist from any text (setlists are shared files too), and written
//! back out, as saving it would. photoRx's edits are read by the same code.
#![no_main]

use glitchrx_core::Recipe;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Ok(r) = Recipe::from_toml(text) {
        let _ = r.to_toml();
        // What opening one does before any render.
        let _ = r.prepare_for((640, 480));
    }
});
