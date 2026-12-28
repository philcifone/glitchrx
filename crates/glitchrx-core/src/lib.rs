//! glitchrx-core: the engine behind the `glitchrx` CLI and web GUI.
//!
//! The pipeline in one paragraph: an image file is decoded to a [`Raster`]
//! of raw RGB bytes ([`codec`]). A [`Recipe`] is an ordered list of
//! [`effects`], each run in seeded windows ([`placement`]) that read the
//! bytes as audio samples in some encoding ([`samples`]), process them the
//! way Audacity would, and clip them back to bytes. The raster is then
//! encoded as TIFF, PNG, JPEG, WebP or AVIF. This is "databending": what Phil used to do
//! by importing TIFFs into Audacity as raw data.

pub mod avif;
pub mod bmp;
pub mod codec;
pub mod collage;
pub mod dpi;
pub mod dsp;
pub mod effects;
pub mod error;
pub mod exif;
pub mod fft;
pub mod fill;
pub mod group;
pub mod layout;
pub mod mask;
pub mod meta;
pub mod paper;
pub mod params;
pub mod picture;
pub mod placement;
pub mod project;
pub mod pull;
pub mod raster;
pub mod raw;
pub mod recipe;
pub mod rng;
pub mod samples;
pub mod scan;
pub mod shape;
pub mod smush;
pub mod sound;
pub mod text;
#[cfg(feature = "photo")]
pub mod tilt;
pub mod turbo;
pub mod webp;

#[cfg(feature = "fs")]
pub mod io;

pub use codec::{EncodeSettings, Format, Image};
pub use error::{Error, Result};
pub use params::Units;
pub use raster::Raster;
pub use recipe::{Recipe, Step};
pub use samples::Encoding;
