//! The log's last lines, held in memory for the opened bottom bar (SPEC
//! 9.12). The same lines as the log's own (`logs.rs`), and so without the
//! token or any other secret; but for the routine requests, which would
//! bury the rest.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Mutex;

use tracing::{Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::registry::LookupSpan;

use crate::panics::Hold;

/// How many lines are held.
const KEEP: usize = 60;

/// How a finished render's line reads (`Timings::log`).
const RENDER: &str = " rendered what=";

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// The lines held, the oldest first.
pub fn lines() -> Vec<String> {
    LINES.hold().iter().cloned().collect()
}

/// Collects one event's line, and keeps it when the event is done.
struct Line(Vec<u8>);

impl Write for Line {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let text = String::from_utf8_lossy(&self.0);
        let mut lines = LINES.hold();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            if lines.len() == KEEP {
                // A long drag's renders make way first: they must not push
                // out a warning.
                let old = lines.iter().position(|l| l.contains(RENDER)).unwrap_or(0);
                lines.remove(old);
            }
            lines.push_back(line.to_string());
        }
    }
}

/// Keeps each line that is logged.
pub fn layer<S>() -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    tracing_subscriber::fmt::layer()
        .with_writer(|| Line(Vec::new()))
        .with_ansi(false)
        .with_target(false)
        .with_filter(filter_fn(|m| {
            m.target() != crate::logs::REQUESTS || *m.level() < Level::INFO
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn keeps_the_last_lines_but_not_routine_requests() {
        let sub = tracing_subscriber::registry().with(layer());
        tracing::subscriber::with_default(sub, || {
            tracing::info!(target: crate::logs::REQUESTS, "recent-test routine");
            tracing::error!(target: crate::logs::REQUESTS, "recent-test failed");
            for i in 0..KEEP + 5 {
                tracing::info!("recent-test {i}");
            }
        });
        let got = lines();
        // Renders are the first to go.
        let sub = tracing_subscriber::registry().with(layer());
        tracing::subscriber::with_default(sub, || {
            tracing::warn!("recent-test kept");
            for _ in 0..KEEP * 2 {
                tracing::info!(what = "preview", "rendered");
            }
        });
        assert!(lines().iter().any(|l| l.contains("recent-test kept")));
        assert!(lines().len() <= KEEP);
        assert!(got.len() <= KEEP);
        assert!(
            got.last()
                .unwrap()
                .ends_with(&format!("recent-test {}", KEEP + 4))
        );
        assert!(!got.iter().any(|l| l.contains("routine")));
    }
}
