//! Groups of jams (0.10.0, setlist version 13): jams that sit together
//! under a name and blend as one over the picture they get.
//!
//! In a setlist, a group is a `[[group]]` table, and each jam in it says
//! which one with `group = N` (counted from 1, in the order the tables
//! come). A group's jams are always next to each other:
//!
//! ```toml
//! [[group]]
//! name = "Wash"
//! opacity = 0.6
//!
//! [[jam]]
//! effect = "reverb"
//! group = 1
//! ```
//!
//! A group changes nothing in the picture unless it blends: with an
//! opacity under 1 or a mask, the picture coming out of its last jam is
//! blended over the picture going into its first, exactly as one jam's own
//! opacity and mask blend its result over its input. So the jams inside
//! still run one after another, each on what the one before left, and a
//! cache of the picture after each jam stays valid; only the picture after
//! the group's last jam includes the blend.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use std::sync::Arc;

use crate::mask::{self, Mask, Original};
use crate::params::Units;
use crate::raster::Sample;
use crate::recipe::Cancel;

/// One group: its name, and how it blends (`[[group]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// What the app shows on the group's panel. Changes nothing in the
    /// picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// How much of the group's result shows over its input (1 = all).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// Where the group's result shows; none means everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Mask>,
}

fn one() -> f64 {
    1.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

impl Default for Group {
    fn default() -> Self {
        Group {
            name: None,
            opacity: 1.0,
            mask: None,
        }
    }
}

impl Group {
    /// True if the group's result is blended over its input rather than
    /// kept whole.
    pub fn blends(&self) -> bool {
        self.mask.is_some() || self.opacity < 1.0
    }

    /// Check the settings a file might get wrong.
    pub fn check(&self) -> Result<()> {
        if !(0.0..=1.0).contains(&self.opacity) {
            return Err(Error::Recipe(format!(
                "[[group]]: opacity must be from 0 to 1, not {}",
                self.opacity
            )));
        }
        Ok(())
    }
}

/// A group that blends, placed among the jams that run: jams
/// `start..end` (indexes into the prepared steps), and its blend.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub opacity: f64,
    /// Already moved onto the canvas, as a jam's mask is.
    pub mask: Option<Mask>,
    /// The original photo, if the mask reads it (see
    /// [`crate::recipe::give_original`]).
    pub original: Option<Arc<Original>>,
}

impl Span {
    /// Blend `after` (the picture out of the group's last jam) over
    /// `before` (the picture into its first), as a jam's own blend does
    /// (see `Prepared::apply`). A mask reads the picture at 8 bits, so it
    /// is the same at both depths.
    pub fn composite<S: Sample>(
        &self,
        before: &[S],
        after: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        let coverage = match &self.mask {
            Some(m) => Some(m.for_step(
                units.width,
                units.height,
                before,
                self.original.as_deref(),
                cancel,
            )?),
            None => None,
        };
        mask::composite_at(
            before,
            after,
            coverage.as_deref().map(|m| m.as_slice()),
            self.opacity,
        );
        Ok(())
    }
}

/// The blending group whose first jam is jam `i`, if any.
pub fn starting(spans: &[Span], i: usize) -> Option<&Span> {
    spans.iter().find(|s| s.start == i)
}

/// The blending group whose last jam is jam `i`, if any: its blend comes
/// right after that jam.
pub fn ending(spans: &[Span], i: usize) -> Option<&Span> {
    spans.iter().find(|s| s.end == i + 1)
}

/// The blending group a run starting at jam `i` would begin inside of (it
/// started before jam `i` and has jams from `i` on): such a run needs the
/// picture going into that group, for the blend at its end.
pub fn inside(spans: &[Span], i: usize) -> Option<&Span> {
    spans.iter().find(|s| s.start < i && i < s.end)
}

/// Runs prepared jams from the first with their groups' blends:
/// [`Runner::before`] ahead of each jam and [`Runner::after`] behind it.
/// It keeps the picture going into the group being run, which the blend
/// at the group's end needs.
pub struct Runner<'a, S: Sample> {
    spans: &'a [Span],
    held: Option<Vec<S>>,
}

impl<'a, S: Sample> Runner<'a, S> {
    pub fn new(spans: &'a [Span]) -> Self {
        Runner { spans, held: None }
    }

    /// Call before jam `i` runs on `bytes`.
    pub fn before(&mut self, i: usize, bytes: &[S]) {
        if starting(self.spans, i).is_some() {
            self.held = Some(bytes.to_vec());
        }
    }

    /// Call after jam `i` ran: at a group's last jam, the blend.
    pub fn after(
        &mut self,
        i: usize,
        bytes: &mut [S],
        units: &Units,
        cancel: Cancel<'_>,
    ) -> Result<()> {
        if let Some(s) = ending(self.spans, i)
            && let Some(before) = self.held.take()
        {
            s.composite(&before, bytes, units, cancel)?;
        }
        Ok(())
    }
}
