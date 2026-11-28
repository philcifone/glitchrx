//! Export progress and cancel (D-85).
//!
//! An export is one long request: render every jam at full resolution,
//! then encode. The page names it with an id of its own (`job` in the
//! request), and while it waits for the answer it asks
//! `GET /api/exports/{id}` how far along it is, every quarter second, or
//! cancels it with `POST /api/exports/{id}/cancel`.
//!
//! Why polling rather than a stream? A short JSON answer works through
//! every proxy and tunnel (Cloudflare buffers streamed responses), and the
//! render does not wait for anyone: it only writes two counters.
//!
//! Cancel is a flag the render checks between pieces of work (the same
//! hook a live preview uses), so a render stops within moments. An encode
//! cannot be interrupted (the AVIF encoder offers no way to), so a cancel
//! that lands while encoding lets it finish and then throws the result
//! away: nothing is written and no link is made.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

/// A job id from the page: short, and plain enough to sit in a URL.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// How long an entry may linger: a cancel for an export that never
/// arrived, say. Exports themselves remove their entry when they end.
const STALE: Duration = Duration::from_secs(60 * 60);

/// What an export is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Running the jams; `done` of `total` finished.
    Render,
    /// Encoding the picture, or packing the project.
    Encode,
}

/// One export's progress, shared between its render and the page's polls.
pub struct Job {
    cancel: AtomicBool,
    stage: AtomicU8,
    done: AtomicUsize,
    total: AtomicUsize,
    made: Instant,
}

impl Job {
    fn new() -> Job {
        Job {
            cancel: AtomicBool::new(false),
            stage: AtomicU8::new(0),
            done: AtomicUsize::new(0),
            total: AtomicUsize::new(0),
            made: Instant::now(),
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// `done` of `total` jams are finished.
    pub fn rendered(&self, done: usize, total: usize) {
        self.total.store(total, Ordering::Relaxed);
        self.done.store(done, Ordering::Relaxed);
    }

    pub fn encoding(&self) {
        self.stage.store(1, Ordering::Relaxed);
    }

    pub fn progress(&self) -> Progress {
        Progress {
            stage: if self.stage.load(Ordering::Relaxed) == 0 {
                Stage::Render
            } else {
                Stage::Encode
            },
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }
}

/// What `GET /api/exports/{id}` answers.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Progress {
    pub stage: Stage,
    pub done: usize,
    pub total: usize,
}

/// The exports under way, by the page's id.
#[derive(Default)]
pub struct Jobs {
    items: Mutex<HashMap<String, Arc<Job>>>,
}

impl Jobs {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Job>>> {
        self.items.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Track an export under `id` until the guard is dropped. A cancel
    /// that arrived first (the page gave up before the request got here)
    /// is kept, so the export stops at once.
    pub fn start(self: &Arc<Self>, id: &str) -> JobGuard {
        let mut items = self.lock();
        items.retain(|_, j| j.made.elapsed() < STALE);
        let job = items
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Job::new()))
            .clone();
        JobGuard {
            jobs: self.clone(),
            id: id.to_string(),
            job,
        }
    }

    pub fn progress(&self, id: &str) -> Option<Progress> {
        self.lock().get(id).map(|j| j.progress())
    }

    /// Ask the export to stop; remembered if it has not started yet.
    pub fn cancel(&self, id: &str) {
        let mut items = self.lock();
        items.retain(|_, j| j.made.elapsed() < STALE);
        items
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Job::new()))
            .cancel
            .store(true, Ordering::Relaxed);
    }
}

/// An export being tracked; it stops being tracked when this is dropped,
/// whether the export finished, failed or was cancelled.
pub struct JobGuard {
    jobs: Arc<Jobs>,
    id: String,
    job: Arc<Job>,
}

impl std::ops::Deref for JobGuard {
    type Target = Job;
    fn deref(&self) -> &Job {
        &self.job
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        let mut items = self.jobs.lock();
        // Only this export's entry: a later export may reuse the id.
        if items
            .get(&self.id)
            .is_some_and(|j| Arc::ptr_eq(j, &self.job))
        {
            items.remove(&self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_while_running_and_gone_after() {
        let jobs = Arc::new(Jobs::default());
        let g = jobs.start("a1");
        g.rendered(2, 5);
        assert_eq!(
            jobs.progress("a1"),
            Some(Progress {
                stage: Stage::Render,
                done: 2,
                total: 5
            })
        );
        g.encoding();
        assert_eq!(jobs.progress("a1").unwrap().stage, Stage::Encode);
        drop(g);
        assert_eq!(jobs.progress("a1"), None);
    }

    #[test]
    fn a_cancel_reaches_the_export_even_before_it_starts() {
        let jobs = Arc::new(Jobs::default());
        let g = jobs.start("b");
        assert!(!g.cancelled());
        jobs.cancel("b");
        assert!(g.cancelled());
        drop(g);
        // The page gave up before its request arrived.
        jobs.cancel("c");
        assert!(jobs.start("c").cancelled());
    }

    #[test]
    fn ids_are_plain() {
        assert!(valid_id("x-1_Z"));
        assert!(!valid_id(""));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(&"a".repeat(65)));
    }
}
