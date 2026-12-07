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
//! - [`dialogs`]: native file dialogs, supplied by the desktop app
//! - [`settings`]: the library and export folders, in `config.toml`

pub mod api;
mod assets;
pub mod browse;
pub mod dialogs;
pub mod docs;
pub mod downloads;
pub mod dto;
pub mod jobs;
pub mod presets;
pub mod recipes;
pub mod render;
pub mod settings;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

pub use api::{AppState, router};

/// glitchRx's port unless `--port` says otherwise (D-105; Phil, 2026-12-07:
/// 2323, was 7878). Development runs on 7878, given by hand (`just serve`).
pub const DEFAULT_PORT: u16 = 2323;

/// Server settings from the command line.
#[derive(Debug, Clone)]
pub struct Config {
    pub host: IpAddr,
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
    /// The settings file (library and export folders); none turns the
    /// Settings sheet's folders off.
    pub settings: Option<PathBuf>,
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
    runtime.block_on(async move {
        let addr = SocketAddr::new(config.host, config.port);
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| io::Error::new(e.kind(), format!("cannot listen on {addr}: {e}")))?;
        let port = listener.local_addr()?.port();
        announce(&config, root.as_deref(), port);
        let mut state = AppState::new(root.clone(), config.token.clone());
        if let Some(dir) = &config.presets {
            state = state.with_presets(dir.clone());
        }
        if let (Some(file), Some(home)) = (&config.settings, settings::home_dir()) {
            state = state.with_settings(settings::SettingsStore::open(file.clone(), &home)?);
        }
        if root.is_none()
            && let Some(lib) = state.current_root()
        {
            eprintln!(
                "  browsing and saving in {} (the library folder from Settings)",
                lib.display()
            );
        }
        let app = router(state);
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
                eprintln!("\nglitchrx: stopped");
            })
            .await
    })
}

/// Print where to point a browser, plus warnings about exposure.
fn announce(config: &Config, root: Option<&std::path::Path>, port: u16) {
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
    if config.host.is_unspecified() {
        // Listening everywhere: list this machine's addresses (LAN, VPN).
        let mut addrs: Vec<IpAddr> = if_addrs::get_if_addrs()
            .map(|v| v.into_iter().map(|i| i.ip()).collect())
            .unwrap_or_default();
        addrs.retain(|ip| ip.is_ipv4() || config.host.is_ipv6());
        addrs.sort_by_key(|ip| (ip.is_loopback(), *ip));
        addrs.dedup();
        for ip in addrs {
            eprintln!("  open {}", url(ip));
        }
    } else {
        eprintln!("  open {}", url(config.host));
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
    if !config.host.is_loopback() && config.token.is_none() {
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
