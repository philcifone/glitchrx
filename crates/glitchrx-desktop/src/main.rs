//! glitchrx desktop: the web GUI in a native window (SPEC phase 2e).
//!
//! The app is the same server as `glitchrx serve`, started inside this
//! process on `127.0.0.1` at a free port with a fresh random token, and a
//! native window (Tauri, on the system's web view) pointed at it. So the
//! desktop app and the LAN GUI are one code path: previews, export and
//! undo behave identically.
//!
//! What the desktop adds is native file dialogs. The server calls them
//! through [`Dialogs`] from its blocking pool; the page itself gets no
//! access to Tauri (no IPC), it only talks HTTP to its own server.
//!
//! Started with a file (`glitchrx-desktop edit.glrx`, which is what a file
//! manager runs on a double click once `.glrx` is registered), the page
//! opens that file first.

// Release builds on Windows should not open a console; harmless elsewhere.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glitchrx_serve::dialogs::{Dialogs, PHOTO_EXTENSIONS};
use glitchrx_serve::docs::random_hex;
use glitchrx_serve::{AppState, router};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Label of the one window.
const MAIN: &str = "main";

/// The system's Open and Save dialogs, via Tauri's dialog plugin. The
/// `blocking_*` calls hop to the UI thread and wait; the server calls them
/// from its blocking pool, never from the UI thread itself.
struct NativeDialogs(AppHandle);

impl NativeDialogs {
    /// A file dialog attached to the main window (so it is modal to it).
    fn builder(&self, dir: Option<&Path>) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
        let mut d = self.0.dialog().file();
        if let Some(w) = self.0.get_webview_window(MAIN) {
            d = d.set_parent(&w);
        }
        if let Some(dir) = dir {
            d = d.set_directory(dir);
        }
        d
    }
}

impl Dialogs for NativeDialogs {
    fn pick_photo(&self, dir: Option<&Path>) -> Option<PathBuf> {
        self.builder(dir)
            .set_title("Open a photo or project")
            .add_filter("Photos and projects", PHOTO_EXTENSIONS)
            .blocking_pick_file()?
            .into_path()
            .ok()
    }

    fn save_as(&self, dir: Option<&Path>, name: &str) -> Option<PathBuf> {
        // The system dialog asks before replacing a file (see `Dialogs`).
        self.builder(dir)
            .set_title("Save the bent photo")
            .set_file_name(name)
            .blocking_save_file()?
            .into_path()
            .ok()
    }

    fn pick_folder(&self, title: &str, dir: Option<&Path>) -> Option<PathBuf> {
        self.builder(dir)
            .set_title(title)
            .set_can_create_directories(true)
            .blocking_pick_folder()?
            .into_path()
            .ok()
    }
}

/// The home folder, for the in-app browser (the "server's folders" tab).
fn home() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    home.canonicalize().ok().filter(|p| p.is_dir())
}

/// The least time the opening page shows once it is on screen, so its
/// icon has assembled before the app replaces it (it takes 0.9 s; the
/// server is far quicker). Timed from the page's load, not the window's
/// creation: a web view can take most of a second to draw its first
/// frame. photoRx's value (its D-80).
const OPENING_AT_LEAST: Duration = Duration::from_millis(1300);
/// The longest the app waits for the opening page to say it is showing.
const OPENING_WAIT_AT_MOST: Duration = Duration::from_secs(3);

/// When the opening page finished loading, once it has.
#[derive(Default)]
struct Opening(Mutex<Option<Instant>>);

/// The server, listening on `127.0.0.1` at a free port: its address.
/// `key` is the window's own secret (D-101; see `AppState::with_desktop`).
fn start_server(
    app: &AppHandle,
    token: &str,
    key: &str,
    launch: Option<PathBuf>,
) -> Result<String, String> {
    // Bound before the window leaves the opening page: the socket listens
    // from here on, so the first page load queues instead of failing.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| format!("cannot listen on 127.0.0.1: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("cannot set up the listener: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("no local address: {e}"))?
        .port();
    let dialogs = Arc::new(NativeDialogs(app.clone()));
    let mut state =
        AppState::new(None, Some(token.to_owned())).with_desktop(dialogs, key.to_owned());
    // The same settings as `glitchrx serve` (library, export folder, and
    // the folders other devices may browse, D-101), so both see them. Open
    // browses home until a library is chosen.
    if let (Some(file), Some(home)) = (
        glitchrx_serve::settings::default_file(),
        glitchrx_serve::settings::home_dir(),
    ) {
        let store = glitchrx_serve::settings::SettingsStore::open(file, &home)
            .map_err(|e| format!("cannot read the settings: {e}"))?;
        state = state.with_settings(store);
    }
    state = state.with_default_root(home());
    if let Some(path) = launch {
        state = state.with_launch_file(path);
    }
    // The same presets as `glitchrx serve`, so both see them.
    if let Some(dir) = glitchrx_serve::presets::default_dir() {
        state = state.with_presets(dir);
    }
    let service = router(state);
    // Tauri runs on tokio, so the server shares its runtime.
    tauri::async_runtime::spawn(async move {
        match tokio::net::TcpListener::from_std(listener) {
            Ok(l) => {
                if let Err(e) = axum::serve(l, service).await {
                    eprintln!("glitchrx: server stopped: {e}");
                }
            }
            Err(e) => eprintln!("glitchrx: cannot start the server: {e}"),
        }
    });
    Ok(format!("http://127.0.0.1:{port}"))
}

/// The window, at once, on the opening page bundled in the app
/// (`loading/index.html`), whose icon assembles while the server starts
/// (from photoRx 0.14.0, D-80).
fn open_window(app: &AppHandle, origin: Option<String>) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("glitchrx")
        .inner_size(1280.0, 840.0)
        .min_inner_size(640.0, 480.0)
        // The page color, so nothing flashes white between the two pages.
        .background_color(tauri::window::Color(0x1d, 0x20, 0x21, 0xff))
        // Let the page handle dropped files (it accepts photos) instead
        // of Tauri swallowing the drop.
        .disable_drag_drop_handler()
        // The token's cookie is SameSite=Strict, and the first trip to the
        // server starts from the opening page, another site: the browser
        // stores the cookie but leaves it off that trip's redirect, which
        // then asks for the token. So once that first server page has
        // loaded, the app opens it again from the server's own page, with
        // the cookie. Once only. (photoRx found and solved this, D-80.)
        .on_page_load(move |w, load| {
            use std::sync::atomic::Ordering;
            static AGAIN: AtomicBool = AtomicBool::new(true);
            if load.event() != tauri::webview::PageLoadEvent::Finished {
                return;
            }
            let from_server = origin
                .as_ref()
                .is_some_and(|o| load.url().as_str().starts_with(&format!("{o}/")));
            if !from_server {
                // The opening page is up.
                let opening = w.state::<Opening>();
                opening.0.lock().unwrap().get_or_insert_with(Instant::now);
            } else if AGAIN.swap(false, Ordering::SeqCst)
                && let Some(o) = &origin
                && let Ok(url) = format!("{o}/").parse()
            {
                let _ = w.navigate(url);
            }
        })
        .build()?;
    Ok(())
}

/// `text` as a JavaScript string literal (photoRx's, copied).
fn js_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            // `<` too, so the text can never close a script.
            '<' => out.push_str("\\u003c"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Say on the opening page why glitchRx could not start; closing the
/// window quits. Without the page, a dialog says it, then the app quits.
fn fail(app: &AppHandle, message: String) {
    eprintln!("glitchrx desktop: {message}");
    let said = app.get_webview_window(MAIN).is_some_and(|w| {
        w.eval(format!("window.glitchrxFailed({})", js_string(&message)))
            .is_ok()
    });
    if !said {
        let handle = app.clone();
        app.dialog()
            .message(message)
            .title("glitchRx could not start")
            .kind(MessageDialogKind::Error)
            .show(move |_| handle.exit(1));
    }
}

fn main() {
    // Other users on this machine can reach 127.0.0.1 too; the token keeps
    // them out. A new one each launch, so nothing to store or leak.
    let token = random_hex(16);
    // The window's own key (D-101): with it, the server knows a request
    // comes from this window rather than a page with only the token.
    let key = random_hex(16);
    // The file to open, if the app was started with one.
    let launch = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Opening::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            let started = start_server(&handle, &token, &key, launch.clone());
            // The window first, at once: everything after happens in it.
            open_window(&handle, started.as_ref().ok().cloned())?;
            let opened = Instant::now();
            let token = token.clone();
            let key = key.clone();
            // Off the UI thread, which the waits would freeze.
            std::thread::spawn(move || {
                // Let the icon assemble: from when the page showed, or, if
                // it never says, from when the window opened.
                let mut shown = None;
                while shown.is_none() && opened.elapsed() < OPENING_WAIT_AT_MOST {
                    shown = *handle.state::<Opening>().0.lock().unwrap();
                    if shown.is_none() {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                let origin = match started {
                    Ok(o) => o,
                    Err(e) => return fail(&handle, e),
                };
                let since = shown.unwrap_or(opened);
                std::thread::sleep(OPENING_AT_LEAST.saturating_sub(since.elapsed()));
                // `?token=` sets the cookie, `&desktop=` the window's key,
                // and the server redirects to the clean URL.
                let url = format!("{origin}/?token={token}&desktop={key}");
                // Debug builds say where, so the same session can be
                // opened in a browser with its developer tools.
                if cfg!(debug_assertions) {
                    eprintln!("glitchrx desktop: serving {url}");
                }
                let sent = url
                    .parse()
                    .map_err(|e| format!("bad address: {e}"))
                    .and_then(|u| {
                        handle
                            .get_webview_window(MAIN)
                            .ok_or_else(|| "the window is gone".to_owned())?
                            .navigate(u)
                            .map_err(|e| format!("cannot open glitchRx: {e}"))
                    });
                if let Err(e) = sent {
                    fail(&handle, e);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("glitchrx desktop failed to start");
}
