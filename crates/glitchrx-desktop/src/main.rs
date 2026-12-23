//! glitchrx desktop: the web GUI in a native window (SPEC phase 2e).
//!
//! The window shows the same server as `glitchrx serve`, so the desktop
//! app and the LAN GUI are one code path: previews, export and undo behave
//! identically. Since 0.9.0 (D-106, from photoRx's D-83) that server is on
//! glitchRx's port (2323), with the token and the window's key kept in
//! `~/.config/glitchrx` (`token`, `desktop-key`), so a phone stays signed
//! in from one start to the next. It is either:
//!
//! - **in-process**: started inside this app on tokio, listening on
//!   127.0.0.1, or on every address when Settings' Open to other devices
//!   is on. Changing that (or making a new token) stops it and binds again
//!   with what changed; or
//! - **joined**: with Settings' Keep running on, the systemd user service
//!   (`service.rs`, `glitchrx serve --desktop`) is the server, serving with
//!   the window closed and from login, and the window joins it. The app
//!   also joins any server on 2323 that answers to its secrets.
//!
//! If something else holds 2323, the app serves in-process on a free port,
//! this computer only, and Keep running is not offered.
//!
//! The page talks HTTP to its server, and asks the app (Tauri's IPC) for
//! the system's Open, Save and folder dialogs, then sends the server what
//! was chosen. That way the joined service, which has no window, works as
//! the in-process server does. Pages from the server's address may call
//! the dialog plugin's `open` and `save` and this app's three commands,
//! and nothing else.
//!
//! Started with a file (`glitchrx-desktop edit.glrx`, which is what a file
//! manager runs on a double click once `.glrx` is registered), the page
//! opens that file first (`launch_file`). macOS passes no argument: it
//! sends the app an "open these files" event instead, at startup or while
//! it runs (`RunEvent::Opened`), which lands in the same place.
//!
//! One app at a time (`second_start`): started again, the running app
//! opens the file it was given and comes forward.

// Release builds on Windows should not open a console; harmless elsewhere.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod service;

use glitchrx_serve::panics::Hold;
use glitchrx_serve::serving::{self, DESKTOP_KEY_FILE, TOKEN_FILE};
use glitchrx_serve::{AppState, DEFAULT_PORT, router, token_cookie};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Label of the one window.
const MAIN: &str = "main";
/// How long a joined server may take to answer before the app gives up.
const READY_WITHIN: Duration = Duration::from_secs(30);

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

/// Where the window's server comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    /// Inside this app.
    InProcess,
    /// A server already answers (the Keep running service); the window
    /// joins it.
    Join,
}

/// The address and secrets, settled before the window opens: the window's
/// permission names the address. Kept in the app's state for the commands.
#[derive(Clone)]
struct Session {
    port: u16,
    token: String,
    key: String,
    /// Where the token is kept, read again at each in-process start.
    token_file: PathBuf,
    source: Source,
    /// Keep running can be offered: on Linux with systemd, and glitchRx's
    /// own port (the unit's).
    keep_running: bool,
}

impl Session {
    fn new() -> Result<Session, String> {
        let dir = serving::dir().ok_or("no home folder for glitchRx's settings")?;
        let token_file = dir.join(TOKEN_FILE);
        let token = serving::secret_file(&token_file).map_err(|e| e.to_string())?;
        let key = serving::secret_file(&dir.join(DESKTOP_KEY_FILE)).map_err(|e| e.to_string())?;
        let systemd = cfg!(target_os = "linux") && service::available();
        let session = |port, source, keep_running| Session {
            port,
            token: token.clone(),
            key: key.clone(),
            token_file: token_file.clone(),
            source,
            keep_running,
        };
        // With Keep running on, the service is the server: start it if it
        // is not running yet, and join it.
        if systemd && service::enabled() {
            service::start()?;
            return Ok(session(DEFAULT_PORT, Source::Join, true));
        }
        // Otherwise glitchRx's port: joined if a server with these secrets
        // already answers there, else served here, unless something else
        // holds it.
        if answers(DEFAULT_PORT, &token, &key) {
            return Ok(session(DEFAULT_PORT, Source::Join, systemd));
        }
        if TcpStream::connect((Ipv4Addr::LOCALHOST, DEFAULT_PORT)).is_err() {
            return Ok(session(DEFAULT_PORT, Source::InProcess, systemd));
        }
        let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no free port: {e}"))?
            .port();
        Ok(session(free, Source::InProcess, false))
    }

    fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// Does a glitchRx server holding these secrets answer on `port`? Asks
/// for Settings as the window would, by plain HTTP/1.0, and looks for the
/// part only the window gets.
fn answers(port: u16, token: &str, key: &str) -> bool {
    use std::io::Write;
    let Ok(mut s) = TcpStream::connect_timeout(
        &(Ipv4Addr::LOCALHOST, port).into(),
        Duration::from_millis(300),
    ) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let ask = format!(
        "GET /api/settings HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\
         Cookie: {}={token}; glitchrx_desktop={key}\r\n\r\n",
        token_cookie(port)
    );
    if s.write_all(ask.as_bytes()).is_err() {
        return false;
    }
    let mut reply = String::new();
    let _ = s.take(1 << 20).read_to_string(&mut reply);
    reply.split_whitespace().nth(1) == Some("200") && reply.contains("\"serving\"")
}

/// The in-process server, while it runs: a signal that stops it, and its
/// task.
#[derive(Default)]
struct Server(Mutex<Option<Running>>);

struct Running {
    stop: tokio::sync::oneshot::Sender<()>,
    task: tauri::async_runtime::JoinHandle<()>,
}

impl Server {
    /// Start serving on the session's port: on every address when Open to
    /// other devices is on, else this computer only. Bound before it
    /// returns, so a page load after it queues instead of failing.
    fn start(&self, app: &AppHandle, session: &Session) -> Result<(), String> {
        let store = match (
            glitchrx_serve::settings::default_file(),
            glitchrx_serve::settings::home_dir(),
        ) {
            (Some(file), Some(home)) => Some(
                glitchrx_serve::settings::SettingsStore::open(file, &home)
                    .map_err(|e| format!("cannot read the settings: {e}"))?,
            ),
            _ => None,
        };
        // A free port the app fell back to stays on this computer.
        let open = session.port == DEFAULT_PORT
            && store
                .as_ref()
                .is_some_and(|s| s.get().open_to_other_devices);
        let host = if open {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        };
        let addr = SocketAddr::new(host, session.port);
        let listener =
            TcpListener::bind(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("cannot set up the listener: {e}"))?;
        // The token as its file has it now (Settings' New token wrote it).
        let token = serving::secret_file(&session.token_file).map_err(|e| e.to_string())?;
        let restart = {
            let app = app.clone();
            Arc::new(move || {
                // Off the server's own task, which the stop waits for.
                let app = app.clone();
                std::thread::spawn(move || {
                    let session = app.state::<Session>().inner().clone();
                    let server = app.state::<Server>();
                    server.stop();
                    if let Err(e) = server.start(&app, &session) {
                        fail(&app, format!("glitchRx could not start again: {e}"));
                    }
                });
            })
        };
        let mut state = AppState::new(None, Some(token))
            .with_desktop(session.key.clone())
            .with_serving(session.port, open)
            .with_token_file(session.token_file.clone())
            .with_restart(restart);
        // The same settings as `glitchrx serve` (library, export folder, and
        // the folders other devices may browse, D-101), so both see them.
        // Open browses home until a library is chosen.
        if let Some(store) = store {
            state = state.with_settings(store);
        }
        state = state.with_default_root(home());
        // The same presets as `glitchrx serve`, so both see them.
        if let Some(dir) = glitchrx_serve::presets::default_dir() {
            state = state.with_presets(dir);
        }
        // And the same pictures.
        if let Some(dir) = glitchrx_serve::pictures::default_dir() {
            state = state.with_picture_dir(dir);
        }
        // And the same kept thumbnails.
        if let Some(dir) = glitchrx_serve::thumbs::default_dir() {
            state = state.with_thumb_dir(dir);
        }
        glitchrx_serve::started(&addr.to_string(), state.current_root().as_deref(), true);
        // With the address each request comes from, for the log.
        let service = router(state).into_make_service_with_connect_info::<SocketAddr>();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        // Tauri runs on tokio, so the server shares its runtime.
        let task = tauri::async_runtime::spawn(async move {
            match tokio::net::TcpListener::from_std(listener) {
                Ok(l) => {
                    let served = axum::serve(l, service)
                        .with_graceful_shutdown(async {
                            let _ = stopped.await;
                        })
                        .await;
                    if let Err(e) = served {
                        tracing::error!("server stopped: {e}");
                    }
                }
                Err(e) => tracing::error!("cannot start the server: {e}"),
            }
        });
        *self.0.hold() = Some(Running { stop, task });
        Ok(())
    }

    /// Stop it and wait until its port is free: requests under way finish
    /// first, for at most two seconds.
    fn stop(&self) {
        let Some(Running { stop, task }) = self.0.hold().take() else {
            return;
        };
        let _ = stop.send(());
        let until = Instant::now() + Duration::from_secs(2);
        while !task.inner().is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        task.abort();
        // An aborted task lets its listener go once it is dropped.
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The home folder, for the in-app browser (the "server's folders" tab).
fn home() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    home.canonicalize().ok().filter(|p| p.is_dir())
}

/// The `glitchrx` program Keep running's service runs: beside this one
/// (where the install script and the package put both), else on the
/// `PATH`; `GLITCHRX_BIN` overrides.
fn glitchrx_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("GLITCHRX_BIN") {
        return p.into();
    }
    std::env::current_exe()
        .ok()
        .and_then(|me| Some(me.parent()?.join("glitchrx")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("glitchrx"))
}

/// Wait until a server with the session's secrets answers on its port
/// (the service just started).
fn wait_joined(session: &Session) -> Result<(), String> {
    let until = Instant::now() + READY_WITHIN;
    while Instant::now() < until {
        if answers(session.port, &session.token, &session.key) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "glitchRx's service did not answer on port {}. What it said: \
         journalctl --user -u {}",
        session.port,
        service::UNIT
    ))
}

/// The window, at once, on the opening page bundled in the app
/// (`loading/index.html`), whose icon assembles while the server starts
/// (from photoRx 0.14.0, D-80).
fn open_window(app: &AppHandle, session: &Session) -> tauri::Result<()> {
    let origin = session.origin();
    // The pages from this server, in this window, may open the system's
    // file dialogs and call the app's own commands (and nothing else).
    app.add_capability(
        tauri::ipc::CapabilityBuilder::new("server-pages")
            .remote(format!("{origin}/*"))
            .window(MAIN)
            .permission("dialog:allow-open")
            .permission("dialog:allow-save")
            .permission("allow-keep-running")
            .permission("allow-set-keep-running")
            .permission("allow-launch-file"),
    )?;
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
            let from_server = load.url().as_str().starts_with(&format!("{origin}/"));
            if !from_server {
                // The opening page is up.
                let opening = w.state::<Opening>();
                opening.0.hold().get_or_insert_with(Instant::now);
            } else if AGAIN.swap(false, Ordering::SeqCst)
                && let Ok(url) = format!("{origin}/").parse()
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
    tracing::error!("{message}");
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

/// Get the server going and send the window to it, off the UI thread: the
/// waits would freeze it.
fn launch(app: AppHandle, session: Session, opened: Instant) {
    std::thread::spawn(move || {
        let ready = match session.source {
            Source::InProcess => app.state::<Server>().start(&app, &session),
            Source::Join => wait_joined(&session),
        };
        if let Err(e) = ready {
            return fail(&app, e);
        }
        // Let the icon assemble: from when the page showed, or, if it never
        // says, from when the window opened.
        let mut shown = None;
        while shown.is_none() && opened.elapsed() < OPENING_WAIT_AT_MOST {
            shown = *app.state::<Opening>().0.hold();
            if shown.is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let since = shown.unwrap_or(opened);
        std::thread::sleep(OPENING_AT_LEAST.saturating_sub(since.elapsed()));
        // `?token=` sets the cookie, `&desktop=` the window's key, and the
        // server redirects to the clean URL.
        let url = format!(
            "{}/?token={}&desktop={}",
            session.origin(),
            session.token,
            session.key
        );
        // Debug builds say where, so the same session can be opened in a
        // browser with its developer tools. On the terminal only, never in
        // the log: it has the token in it.
        if cfg!(debug_assertions) {
            eprintln!("glitchrx desktop: serving {url}");
        }
        let sent = url
            .parse()
            .map_err(|e| format!("bad address: {e}"))
            .and_then(|u| {
                app.get_webview_window(MAIN)
                    .ok_or_else(|| "the window is gone".to_owned())?
                    .navigate(u)
                    .map_err(|e| format!("cannot open glitchRx: {e}"))
            });
        if let Err(e) = sent {
            fail(&app, e);
        }
    });
}

/// The file the app was started with, if any.
#[derive(Default)]
struct LaunchFile(Mutex<Option<PathBuf>>);

/// The file the app was started with, in full, once: a reload starts as
/// usual.
#[tauri::command]
fn launch_file(launch: tauri::State<'_, LaunchFile>) -> Option<String> {
    launch
        .0
        .hold()
        .take()
        .map(|p| p.to_string_lossy().into_owned())
}

/// The file named on the command line (a file manager's `%f`), in full.
fn launch_arg() -> Option<PathBuf> {
    file_arg(std::env::args_os().skip(1), Path::new("."))
}

/// The first of `args`, if it is a file; a relative one is taken from
/// `cwd`.
fn file_arg(mut args: impl Iterator<Item = OsString>, cwd: &Path) -> Option<PathBuf> {
    let p = cwd.join(args.next()?);
    p.is_file().then(|| p.canonicalize().unwrap_or(p))
}

/// glitchRx started again while it runs (a `.glrx` double-clicked, or the
/// launcher): the running app takes it instead, and that copy quits
/// (tauri-plugin-single-instance; as ScanRx's). The file opens in this
/// window and the window comes forward. One window: two would share one
/// server, and closing the first stopped it under the second.
fn second_start(app: &AppHandle, argv: Vec<String>, cwd: String) {
    let args = argv.into_iter().skip(1).map(OsString::from);
    if let Some(path) = file_arg(args, Path::new(&cwd)) {
        open_file(app, path);
    }
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The name the running app is found by (on D-Bus, on Linux): the app's
/// own, or, with `$XDG_CONFIG_HOME` somewhere unusual, one of that
/// folder's. So a development copy with its own settings runs beside the
/// installed app instead of handing its file to it.
fn instance_name(settings: Option<&Path>, home: Option<&Path>) -> String {
    const APP: &str = "app.glitchrx";
    match (settings, home) {
        (Some(s), Some(h)) if s != h.join(".config/glitchrx") => {
            // FNV-1a, 64 bits: a few lines, and the same in every build,
            // which the standard library's hasher does not promise.
            let hash = s
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                });
            format!("{APP}.at{hash:016x}")
        }
        _ => APP.to_string(),
    }
}

/// Open `path` in the running app: it becomes the launch file, and a page
/// already open is told to ask for it. A page still on its way asks anyway
/// as it starts (`launch_file` hands it out only once, so the two cannot
/// both open it).
fn open_file(app: &AppHandle, path: PathBuf) {
    *app.state::<LaunchFile>().0.hold() = Some(path);
    if let Some(w) = app.get_webview_window(MAIN) {
        // Only the app's page listens; on the opening page this does nothing.
        let _ = w.eval("window.dispatchEvent(new Event('glitchrx-launch'))");
    }
}

/// What Settings shows for Keep running (D-106).
#[derive(serde::Serialize)]
struct KeepRunning {
    /// Offered here at all.
    available: bool,
    /// The service is enabled: it starts at login and runs with the window
    /// closed.
    on: bool,
}

/// Keep running's state, for the window's Settings.
#[tauri::command]
fn keep_running(session: tauri::State<'_, Session>) -> KeepRunning {
    KeepRunning {
        available: session.keep_running,
        on: session.keep_running && service::enabled(),
    }
}

/// Turn Keep running on or off (D-106). On: the app's own server stops and
/// the service takes over, on the same port with the same secrets. Off:
/// the service stops and the app serves again. The window reloads after.
#[tauri::command]
async fn set_keep_running(app: AppHandle, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let session = app.state::<Session>().inner().clone();
        if !session.keep_running {
            return Err("Keep running is not available here".to_string());
        }
        let server = app.state::<Server>();
        if on {
            server.stop();
            let joined = service::enable(&glitchrx_bin()).and_then(|()| wait_joined(&session));
            if let Err(e) = joined {
                // The service did not take over: take it back out of login
                // and serve from the app again, so the window keeps working.
                let _ = service::disable();
                let _ = server.start(&app, &session);
                return Err(e);
            }
            Ok(())
        } else {
            service::disable()?;
            // The service lets the port go as it stops.
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                match server.start(&app, &session) {
                    Ok(()) => return Ok(()),
                    Err(_) if Instant::now() < until => {
                        std::thread::sleep(Duration::from_millis(100))
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn main() {
    // No terminal to say things on: the log has a file too.
    glitchrx_serve::logs::init(true);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let one = instance_name(serving::dir().as_deref(), home.as_deref());
    tauri::Builder::default()
        // First, as the plugin asks: a second start must get no further.
        .plugin(
            tauri_plugin_single_instance::Builder::new()
                .callback(second_start)
                .dbus_id(one)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            keep_running,
            set_keep_running,
            launch_file
        ])
        .manage(Server::default())
        .manage(Opening::default())
        .manage(LaunchFile(Mutex::new(launch_arg())))
        .setup(move |app| {
            let handle = app.handle().clone();
            let session = match Session::new() {
                Ok(s) => s,
                Err(e) => {
                    fail(&handle, e);
                    return Ok(());
                }
            };
            handle.manage(session.clone());
            // The window first, at once: everything after happens in it.
            open_window(&handle, &session)?;
            launch(handle, session, Instant::now());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("glitchrx desktop failed to start")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                opened(_app, urls);
            }
        });
}

/// macOS: a `.glrx` double-clicked in Finder (or dropped on the Dock
/// icon). The first file opens, as an argument would on Linux.
#[cfg(target_os = "macos")]
fn opened(app: &AppHandle, urls: Vec<tauri::Url>) {
    let Some(path) = urls
        .iter()
        .filter_map(|u| u.to_file_path().ok())
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
    else {
        return;
    };
    open_file(app, path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_names_its_file_from_its_own_folder() {
        let dir = std::env::temp_dir().join(format!("glitchrx-second-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lake.glrx"), "").unwrap();
        let args = |a: &[&str]| a.iter().map(OsString::from).collect::<Vec<_>>().into_iter();
        let want = dir.join("lake.glrx").canonicalize().unwrap();
        // Relative to where it was started.
        assert_eq!(file_arg(args(&["lake.glrx"]), &dir), Some(want.clone()));
        // A full path stays as it is; nothing, or no such file, is none.
        assert_eq!(
            file_arg(args(&[want.to_str().unwrap()]), Path::new("/")),
            Some(want)
        );
        assert_eq!(file_arg(args(&[]), &dir), None);
        assert_eq!(file_arg(args(&["gone.glrx"]), &dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_copy_with_its_own_settings_is_another_app() {
        let home = Path::new("/home/me");
        let name = |s: &str| instance_name(Some(Path::new(s)), Some(home));
        assert_eq!(name("/home/me/.config/glitchrx"), "app.glitchrx");
        assert_eq!(instance_name(None, None), "app.glitchrx");
        let dev = name("/tmp/dev/glitchrx");
        assert!(dev.starts_with("app.glitchrx.at"), "{dev}");
        assert_ne!(dev, name("/tmp/other/glitchrx"));
    }

    #[test]
    fn an_error_is_a_safe_javascript_string() {
        assert_eq!(js_string("a \"b\"\n\\c"), r#""a \"b\"\n\\c""#);
        assert_eq!(js_string("</script>"), r#""\u003c/script>""#);
        assert_eq!(js_string("\t\u{2028}"), r#""\u0009\u2028""#);
    }
}
