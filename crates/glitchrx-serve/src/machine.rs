//! What the machine is doing, for the opened bottom bar (SPEC 9.12): the
//! bytes a render's jams read and wrote, what is held in memory, and the
//! log's last lines. The page asks only while the bar is open.

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use glitchrx_core::recipe::Heard;

use crate::api::{self, Shared};
use crate::docs::Memory;

#[derive(Deserialize)]
pub struct Ask {
    /// The open photo, if any.
    doc: Option<String>,
    /// The render shown (`X-Render-Id`).
    render: Option<u64>,
}

#[derive(Serialize)]
pub struct Machine {
    /// None when that render is no longer kept.
    signal: Option<Signal>,
    /// None while a render is using the caches.
    memory: Option<Memory>,
    /// What the whole server takes, in bytes; none where it cannot tell.
    process: Option<u64>,
    log: Vec<String>,
}

#[derive(Serialize)]
struct Signal {
    width: usize,
    height: usize,
    /// Jams kept from before; `jams` starts after them.
    kept: usize,
    jams: Vec<Option<Jam>>,
}

/// A short stretch of the stream one jam ran on.
#[derive(Serialize)]
struct Jam {
    /// Whole pixels (R, G, B), not samples.
    pixels: bool,
    encoding: &'static str,
    channels: usize,
    layout: String,
    /// Bytes to a sample.
    width: usize,
    window: usize,
    windows: usize,
    /// The whole stream, and where this stretch starts, in bytes.
    stream: usize,
    at: usize,
    changed: bool,
    before: Side,
    after: Side,
    /// The wave drawn: samples across half a row of the picture.
    trace: Trace,
}

#[derive(Serialize)]
struct Trace {
    /// Frames from one to the next.
    step: usize,
    before: Vec<f64>,
    after: Vec<f64>,
}

/// Bytes, and the samples they are in the jam's encoding.
#[derive(Serialize)]
struct Side {
    bytes: Vec<u8>,
    samples: Vec<f64>,
}

fn samples(bytes: &[u8], h: &Heard) -> Vec<f64> {
    if h.pixels {
        return Vec::new();
    }
    bytes
        .chunks_exact(h.encoding.width())
        // Enough places to tell 16-bit samples apart.
        .map(|b| (h.encoding.read(b) * 1e5).round() / 1e5)
        .collect()
}

impl Side {
    fn of(bytes: &[u8], h: &Heard) -> Side {
        Side {
            bytes: bytes.to_vec(),
            samples: samples(bytes, h),
        }
    }
}

impl From<&Heard> for Jam {
    fn from(h: &Heard) -> Jam {
        Jam {
            pixels: h.pixels,
            encoding: h.encoding.name(),
            channels: h.channels,
            layout: h.layout.name(),
            width: h.encoding.width(),
            window: h.window.0 + 1,
            windows: h.window.1,
            stream: h.stream,
            at: h.at,
            changed: h.changed,
            before: Side::of(&h.before, h),
            after: Side::of(&h.after, h),
            trace: Trace {
                step: h.trace.step,
                before: samples(&h.trace.before, h),
                after: samples(&h.trace.after, h),
            },
        }
    }
}

pub async fn machine(State(st): State<Shared>, Query(q): Query<Ask>) -> Json<Machine> {
    let doc = q.doc.and_then(|id| api::find(&st, &id).ok());
    let signal = doc.as_ref().zip(q.render).and_then(|(d, id)| {
        d.ran(id, |r| Signal {
            width: r.size.0,
            height: r.size.1,
            kept: r.kept,
            jams: r.heard.iter().map(|h| h.as_ref().map(Jam::from)).collect(),
        })
    });
    Json(Machine {
        signal,
        memory: doc.and_then(|d| d.memory()),
        process: process(),
        log: crate::recent::lines(),
    })
}

/// This program's memory in RAM, from Linux's own account of it.
fn process() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kb * 1024)
}
