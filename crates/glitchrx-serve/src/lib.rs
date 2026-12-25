//! glitchrx-serve: the web GUI behind `glitchrx serve` (SPEC section 10).
//!
//! An axum server that wraps `glitchrx-core` and serves the Svelte frontend,
//! which is compiled ahead of time and embedded in the binary (`build.rs`).
//! Photos only ever travel between the browser and this server: an upload
//! from a phone goes to *your* machine, and no page asset comes from
//! anywhere else.
//!
//! Module map:
//! - [`api`]: routes, access token, error mapping
//! - [`docs`]: open photos and the per-step render cache
//! - [`downloads`]: download links for finished exports
//! - [`render`]: preview decode/re-encode and full-resolution export
//! - [`browse`]: listing photos under `--root`, confined to it
//! - [`dto`]: the JSON shapes the frontend uses
//! - [`logs`]: the log, and what never goes into it
//! - [`panics`]: staying up after one
//! - [`serving`]: the desktop app's secrets and how other devices reach it
//! - [`settings`]: the library and export folders, in `config.toml`

pub mod api;
mod assets;
pub mod browse;
pub mod docs;
pub mod downloads;
pub mod dto;
pub mod jobs;
pub mod logs;
pub mod machine;
mod notify;
pub mod panics;
pub mod peek;
pub mod pictures;
pub mod presets;
pub mod recent;
pub mod recipes;
pub mod render;
pub mod serving;
pub mod settings;
pub mod smushes;
pub mod sounds;
pub mod thumbs;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

pub use api::{AppState, Restart, router, token_cookie};

/// glitchRx's port unless `--port` says otherwise (D-105; Phil, 2026-12-07:
/// 2323, was 7878). Development runs on 7878, given by hand (`just serve`).
pub const DEFAULT_PORT: u16 = 2323;

/// Server settings from the command line.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where to listen. None: this computer only, or, with `desktop`, as
    /// Settings' Open to other devices says (D-106).
    pub host: Option<IpAddr>,
    pub port: u16,
    /// Directory the GUI may browse and save into.
    pub root: Option<PathBuf>,
    /// Shared access token, if required.
    pub token: Option<String>,
    /// Print the token in the startup URL. Only for a token generated at
    /// startup; one the operator supplied prints as `?token=...` so it does
    /// not end up in logs (the systemd journal keeps every line).
    pub reveal_token: bool,
    /// Where saved presets live; none turns presets off.
    pub presets: Option<PathBuf>,
    /// Where the setlists' pictures are kept; none keeps them in memory only.
    pub pictures: Option<PathBuf>,
    /// Where Open's thumbnails are kept; none makes them afresh each time.
    pub thumbs: Option<PathBuf>,
    /// The settings file (library and export folders); none turns the
    /// Settings sheet's folders off.
    pub settings: Option<PathBuf>,
    /// `glitchrx serve --desktop` (D-106): serving for the desktop app, as
    /// Keep running's service does. Its window's key, and the token's file
    /// for Settings' New token.
    pub desktop: Option<Desktop>,
}

/// What `--desktop` adds (see [`Config::desktop`]).
#[derive(Debug, Clone)]
pub struct Desktop {
    pub key: String,
    pub token_file: PathBuf,
}

/// True when the frontend was built into this binary (not the placeholder).
pub fn frontend_built() -> bool {
    assets::BUILT
}

/// Run the server until Ctrl-C. Prints the URL(s) to open.
pub fn serve(config: Config) -> io::Result<()> {
    let root = match &config.root {
        Some(r) => {
            let c = r
                .canonicalize()
                .map_err(|e| io::Error::new(e.kind(), format!("--root {}: {e}", r.display())))?;
            if !c.is_dir() {
                return Err(io::Error::other(format!(
                    "--root {} is not a directory",
                    r.display()
                )));
            }
            Some(c)
        }
        None => None,
    };

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let store = match (&config.settings, settings::home_dir()) {
        (Some(file), Some(home)) => Some(settings::SettingsStore::open(file.clone(), &home)?),
        _ => None,
    };
    // Where to listen: as given; else, for the desktop app, as Settings
    // says; else this computer only.
    let open = config.desktop.is_some()
        && store
            .as_ref()
            .is_some_and(|s| s.get().open_to_other_devices);
    let host = config.host.unwrap_or(if open {
        IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)
    } else {
        IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    });
    runtime.block_on(async move {
        let addr = SocketAddr::new(host, config.port);
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| io::Error::new(e.kind(), format!("cannot listen on {addr}: {e}")))?;
        let port = listener.local_addr()?.port();
        announce(&config, host, root.as_deref(), port);
        let mut state = AppState::new(root.clone(), config.token.clone())
            .with_serving(port, !host.is_loopback());
        if let Some(dir) = &config.presets {
            state = state.with_presets(dir.clone());
        }
        if let Some(dir) = &config.pictures {
            state = state.with_picture_dir(dir.clone());
        }
        if let Some(dir) = &config.thumbs {
            state = state.with_thumb_dir(dir.clone());
        }
        if let Some(store) = store {
            state = state.with_settings(store);
        }
        if let Some(d) = &config.desktop {
            state = state
                .with_desktop(d.key.clone())
                .with_token_file(d.token_file.clone());
            // Start again in place: this same program, with the same
            // arguments, reading the changed settings and token.
            #[cfg(unix)]
            {
                state = state.with_restart(std::sync::Arc::new(|| {
                    let e = exec_self();
                    tracing::error!(
                        "could not start again ({e}); the change applies at the next start"
                    );
                }));
            }
        }
        if root.is_none()
            && let Some(lib) = state.current_root()
        {
            eprintln!(
                "  browsing and saving in {} (the library folder from Settings)",
                lib.display()
            );
        }
        logs_start(&config, addr.ip(), port, state.current_root().as_deref());
        // Listening: tell systemd, when it started us (the Status: line).
        notify::ready(state.current_root().as_deref());
        let app = router(state);
        // With the address each request comes from, for the log.
        let app = app.into_make_service_with_connect_info::<SocketAddr>();
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
                tracing::info!("stopping");
            })
            .await
    })
}

/// Replace this process with a fresh one, same program and arguments
/// (D-106): Keep running's service after Open to other devices or a new
/// token. Its listening socket closes on exec (Rust opens it so), so the
/// new one can bind the same port. Returns only on failure.
#[cfg(unix)]
fn exec_self() -> io::Error {
    use std::os::unix::process::CommandExt;
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return e,
    };
    std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .exec()
}

/// The first line of the log. The banner below it is for a person at a
/// terminal, and stays plain text.
fn logs_start(config: &Config, host: IpAddr, port: u16, library: Option<&std::path::Path>) {
    started(
        &SocketAddr::new(host, port).to_string(),
        library,
        config.token.is_some(),
    );
}

/// Log that a server started: also the desktop app's own.
pub fn started(address: &str, library: Option<&std::path::Path>, token: bool) {
    let shown = |p: Option<PathBuf>| p.map_or("none".into(), |p| p.display().to_string());
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        address,
        library = shown(library.map(Into::into)),
        cache = shown(thumbs::default_dir()),
        token,
        "started"
    );
}

/// Print where to point a browser, plus warnings about exposure.
fn announce(config: &Config, host: IpAddr, root: Option<&std::path::Path>, port: u16) {
    let suffix = match &config.token {
        None => String::new(),
        Some(t) if config.reveal_token => format!("/?token={t}"),
        Some(_) => "/?token=...".to_string(),
    };
    let url = |ip: IpAddr| match ip {
        IpAddr::V6(v6) => format!("http://[{v6}]:{port}{suffix}"),
        IpAddr::V4(v4) => format!("http://{v4}:{port}{suffix}"),
    };

    eprintln!("glitchrx serve {}", env!("CARGO_PKG_VERSION"));
    if host.is_unspecified() {
        // Listening everywhere: list this machine's addresses (LAN, VPN).
        let mut addrs: Vec<IpAddr> = if_addrs::get_if_addrs()
            .map(|v| v.into_iter().map(|i| i.ip()).collect())
            .unwrap_or_default();
        addrs.retain(|ip| ip.is_ipv4() || host.is_ipv6());
        addrs.sort_by_key(|ip| (ip.is_loopback(), *ip));
        addrs.dedup();
        for ip in addrs {
            eprintln!("  open {}", url(ip));
        }
    } else {
        eprintln!("  open {}", url(host));
    }
    match root {
        Some(r) => eprintln!("  browsing and saving in {}", r.display()),
        None => {
            eprintln!("  no --root: Open browses the library folder chosen in Settings, if any")
        }
    }
    if config.token.is_some() && !config.reveal_token {
        eprintln!("  (the token is the one you supplied; it is not printed)");
    }
    if !host.is_loopback() && config.token.is_none() {
        eprintln!(
            "  warning: reachable from other machines with no access token; \
             anyone who can reach this port can use it (set GLITCHRX_TOKEN or add --token)"
        );
    }
    if !frontend_built() {
        eprintln!("  note: built without the web UI; run `just web` and rebuild");
    }
    eprintln!("  Ctrl-C to stop");
}
