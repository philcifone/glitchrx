//! The server's log: what it did, how long it took and why anything
//! failed. Local only: it goes to this terminal, this machine's journal or
//! a file in the user's own folders, and nowhere else.
//!
//! - **Where.** `glitchrx serve` writes to stderr, which systemd keeps in
//!   the journal under Keep running (`journalctl --user -u glitchrx`). The
//!   desktop app has no terminal, so it also writes a file, a new one each
//!   day with the last [`KEEP`] kept ([`dir`]).
//! - **How much.** Info, unless [`LEVEL_ENV`] says otherwise.
//! - **Never in it:** the token, cookies, a URL's query string (the token
//!   can ride in it), a download link's id (it is a secret of its own), a
//!   photo's contents. `tests/logs.rs` checks.
//!
//! Kept the same as photoRx's; only the names at the top differ.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Instant;

use axum::extract::{ConnectInfo, Request};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use tracing::{Level, Subscriber};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, Registry};

/// How much to log: `debug`, or a part of the program at a level of its
/// own (`glitchrx_serve::thumbs=debug`), as `RUST_LOG` is written.
pub const LEVEL_ENV: &str = "GLITCHRX_LOG";
/// The folder and file the log is kept in.
const NAME: &str = "glitchrx";
/// The same on macOS, whose folders are named as the app is.
const MAC_NAME: &str = "glitchRx";
/// Our own crates; other people's only warn, unless named in [`LEVEL_ENV`].
const OURS: [&str; 4] = [
    "glitchrx",
    "glitchrx_core",
    "glitchrx_serve",
    "glitchrx_desktop",
];
/// Where a request's line says it is from: `glitchrx_serve::requests=warn`
/// quiets the routine ones.
pub(crate) const REQUESTS: &str = "glitchrx_serve::requests";
/// The days of log files kept.
const KEEP: usize = 7;

/// Start logging to stderr, and with `file` to the day's file too. Once,
/// as the program starts. Panics are logged from here on, wherever they
/// happen.
pub fn init(file: bool) {
    let asked = std::env::var(LEVEL_ENV).unwrap_or_default();
    let (filter, bad) = match filter(&asked) {
        Ok(f) => (f, None),
        Err(e) => (filter("").expect("the default is valid"), Some(e)),
    };
    // The journal stamps each line itself; systemd names its socket here.
    let journal = std::env::var_os("JOURNAL_STREAM").is_some();
    let color = std::io::IsTerminal::is_terminal(&std::io::stderr());
    let stderr = lines(std::io::stderr, color, !journal);
    let (day, no_file) = match file.then(day_file) {
        Some(Ok(w)) => (Some(lines(w, false, true)), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    // Already set (a test): the first one stays.
    let _ = tracing_subscriber::registry()
        .with(day)
        .with(stderr)
        // glitchRx only: the last lines, for the opened bottom bar.
        .with(crate::recent::layer())
        .with(filter)
        .try_init();
    log_panics();
    if let Some(e) = bad {
        tracing::warn!("{LEVEL_ENV} is not understood ({e}); logging at info");
    }
    if let Some(e) = no_file {
        tracing::warn!("no log file: {e}");
    }
}

/// The filter `asked` for. A level alone (`debug`) is for our own crates:
/// the libraries' chatter would bury them.
pub fn filter(asked: &str) -> Result<EnvFilter, String> {
    let asked = asked.trim();
    let level: Option<Level> = asked.parse().ok();
    let ours = level.unwrap_or(Level::INFO).to_string().to_lowercase();
    let mut all = String::from("warn");
    for name in OURS {
        all.push_str(&format!(",{name}={ours}"));
    }
    if asked == "off" {
        all = asked.into();
    } else if level.is_none() && !asked.is_empty() {
        all.push_str(&format!(",{asked}"));
    }
    EnvFilter::try_new(all).map_err(|e| e.to_string())
}

/// One line an event: the time (unless something else stamps it), the
/// level, where from, what, and its fields.
fn lines<S, W>(writer: W, color: bool, time: bool) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let layer = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(color);
    if time {
        layer.boxed()
    } else {
        layer.without_time().boxed()
    }
}

/// A subscriber writing to `writer`, for tests.
pub fn to_writer<W>(writer: W, asked: &str) -> impl Subscriber + Send + Sync
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    Registry::default()
        .with(lines(writer, false, true))
        .with(filter(asked).expect("a valid filter"))
}

/// Where the desktop app's log files are: `~/.local/state/glitchrx`
/// (`$XDG_STATE_HOME`), or `~/Library/Logs/glitchRx` on macOS.
pub fn dir() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return Some(home()?.join("Library/Logs").join(MAC_NAME));
    }
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(home()?.join(".local/state")))?;
    Some(base.join(NAME))
}

/// Today's file in [`dir`], `glitchrx.YYYY-MM-DD.log`; days are UTC's.
/// The folder is its owner's alone: the log names files and folders.
fn day_file() -> Result<RollingFileAppender, String> {
    let dir = dir().ok_or("no home folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(NAME)
        .filename_suffix("log")
        .max_log_files(KEEP)
        .build(dir)
        .map_err(|e| e.to_string())
}

/// Every panic is an error in the log, with where it happened, in place of
/// Rust's own message on stderr. (`panics::survive` adds what was being
/// done at the time.)
pub fn log_panics() {
    std::panic::set_hook(Box::new(|info| {
        let at = info.location().map(ToString::to_string);
        let said = crate::panics::reason(info.payload());
        tracing::error!(at = at.as_deref().unwrap_or("?"), "panic: {said}");
    }));
}

/// Why a request failed: an error answer carries it here, for the log.
#[derive(Clone)]
pub struct Why(pub String);

/// A sign-in with the wrong token: said louder than other refusals.
#[derive(Clone)]
pub struct BadToken;

/// Log each request: method, path, status and time, and why it failed.
/// The outermost layer, so it sees every answer.
pub async fn requests(req: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let path = SafePath(req.uri().path().to_string());
    let from = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    let from = from.as_deref().unwrap_or("?");
    let res = next.run(req).await;
    let status = res.status();
    let ms = started.elapsed().as_millis() as u64;
    let why = res.extensions().get::<Why>().map(|w| w.0.as_str());
    let code = status.as_u16();
    if res.extensions().get::<BadToken>().is_some() {
        tracing::warn!(from, "sign-in refused: wrong token");
    }
    // The level is fixed where an event is written, hence the arms.
    match level(status) {
        Level::ERROR => {
            tracing::error!(target: REQUESTS, %method, %path, status = code, ms, why, "request")
        }
        Level::WARN => {
            tracing::warn!(target: REQUESTS, %method, %path, status = code, ms, why, "request")
        }
        _ => tracing::info!(target: REQUESTS, %method, %path, status = code, ms, why, "request"),
    }
    res
}

/// How loud a request is. A photo that cannot be read is worth a warning;
/// "not found" is routine (the page asks after exports not yet begun).
fn level(status: StatusCode) -> Level {
    match status {
        s if s.is_server_error() => Level::ERROR,
        StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::UNPROCESSABLE_ENTITY => Level::WARN,
        _ => Level::INFO,
    }
}

/// A request's path without its secrets: never the query (not kept at
/// all), nor a download link's id, which opens the file with no token.
struct SafePath(String);

impl fmt::Display for SafePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const LINKS: &str = "/api/downloads/";
        if self.0.starts_with(LINKS) {
            write!(f, "{LINKS}...")
        } else {
            f.write_str(&self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_alone_is_for_our_own_crates() {
        let f = |s: &str| filter(s).unwrap().to_string();
        assert!(f("").contains("glitchrx_serve=info"));
        assert!(f("debug").contains("glitchrx_serve=debug"));
        assert!(f("debug").contains("warn"), "others stay quiet");
        // A part of its own, beside the usual.
        let one = f("glitchrx_serve::thumbs=debug");
        assert!(one.contains("glitchrx_serve::thumbs=debug"), "{one}");
        assert!(one.contains("glitchrx_serve=info"), "{one}");
        assert_eq!(f("off"), "off");
        assert!(filter("glitchrx=loud").is_err());
    }

    #[test]
    fn a_download_links_id_is_not_shown() {
        let p = |s: &str| SafePath(s.into()).to_string();
        assert_eq!(p("/api/downloads/5ec2e7/a.jpg"), "/api/downloads/...");
        assert_eq!(p("/api/docs/1/preview"), "/api/docs/1/preview");
    }
}
