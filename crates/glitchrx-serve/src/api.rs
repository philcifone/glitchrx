//! HTTP routes.
//!
//! Everything under `/api` is JSON in, JSON or image bytes out. Image work
//! (decoding, bending, encoding) is CPU-bound, so it runs on tokio's
//! blocking pool and never stalls the async workers.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use glitchrx_core::codec;
use glitchrx_core::io::{
    WriteError, auto_output, base_stem, project_output, write_output, write_project,
};
use glitchrx_core::paper::Print;
use glitchrx_core::project::{self, Project};
use glitchrx_core::raster::{Picture, Sample};
use glitchrx_core::raw;
use glitchrx_core::scan;
use glitchrx_core::text::Text;
use glitchrx_core::{Error, Raster, Recipe};
use serde::{Deserialize, Serialize};
use tower_http::catch_panic::CatchPanicLayer;

use crate::browse::{self, BrowseError};
use crate::docs::{Doc, LastSave, MaskOf, Ran, Store, View, random_hex};
use crate::downloads::Downloads;
use crate::dto::{self, DocDto, RecipeDto};
use crate::jobs::{self, Job, JobGuard, Jobs};
use crate::logs::{self, BadToken, Why};
use crate::panics::{self, Hold, HoldRw};
use crate::presets::{PresetError, PresetInfo, Presets};
use crate::recipes;
use crate::render::{self, Format};
use crate::settings::{SaveFormat, Settings, SettingsStore};

/// Largest upload accepted: 1.5 GB. Full-frame camera JPEGs are 10-40 MB,
/// uncompressed TIFFs of the same photos 70-300 MB, and film scans 500 MB
/// and more; a project holds an original of up to 1 GB
/// (`project::MAX_ORIGINAL`) with its preview, pictures and sounds
/// beside it. An upload is held in memory while it is read.
const MAX_UPLOAD: usize = 3 << 29;
/// How many photos stay open at once (least recently used is closed).
const MAX_DOCS: usize = 4;
/// Largest file the page itself may put behind a download link (a recipe).
const MAX_STASH: usize = 4 << 20;
/// The token cookie's name before 0.9.0, still read so nobody is signed
/// out by the update. Browsers keep cookies per host, not per port, so two
/// glitchRx servers on one computer (the installed app and a development
/// server) shared it and signed each other out.
const OLD_TOKEN_COOKIE: &str = "glitchrx_token";

/// The token cookie's name for a server on `port` (D-106, photoRx's D-83).
pub fn token_cookie(port: u16) -> String {
    format!("glitchrx_token_{port}")
}

/// Start the server again with what changed (D-106): the app binds again,
/// `glitchrx serve --desktop` replaces itself. Called once the answer is
/// on its way.
pub type Restart = Arc<dyn Fn() + Send + Sync>;
/// The desktop app's own window carries its key in this cookie (D-101).
const DESKTOP_COOKIE: &str = "glitchrx_desktop";

/// Shared server state.
pub struct AppState {
    pub store: Store,
    /// The setlists' pictures (0.10.0), by fingerprint.
    pub pictures: crate::pictures::PictureStore,
    /// The setlists' sounds (0.10.0), by fingerprint.
    pub sounds: crate::sounds::SoundStore,
    /// The pictures smushes pressed their jams into (0.10.0).
    pub smushes: crate::smushes::Smushes,
    /// Open's thumbnails (0.10.1).
    pub thumbs: crate::thumbs::Thumbs,
    /// The canonical folder Open browses and Save next to original writes
    /// in: `--root`, else the library folder from Settings. None turns
    /// server browsing off.
    root: RwLock<Option<PathBuf>>,
    /// The root came from `--root` (or the desktop app), so Settings does
    /// not change it.
    root_fixed: bool,
    /// The library and export folders; off unless a settings file is given
    /// (tests never touch the user's real one).
    pub settings: Option<SettingsStore>,
    /// Shared access token, if one is required.
    pub token: Option<String>,
    /// Time limit for a live preview; an exact preview gets ten times this.
    pub preview_budget: Duration,
    /// The desktop app's own secret (D-101, from photoRx's D-76), kept in
    /// `~/.config/glitchrx/desktop-key` (D-106). Its window holds it as a
    /// cookie; a request with it comes from the person at this computer,
    /// who may open and save any file (chosen in the system's dialogs,
    /// which the window opens itself), choose any folder, change the
    /// folders other devices may browse, and the server's own switches.
    /// A phone or browser with only the token may not.
    desktop_key: Option<String>,
    /// The token cookie's name, which carries the port (D-106).
    cookie: String,
    /// The port, and whether it listens on the network (Open to other
    /// devices, D-106): for the desktop app's Settings.
    port: u16,
    open: bool,
    /// Where the token is kept (`serving::TOKEN_FILE`), for Settings' New.
    token_file: Option<PathBuf>,
    /// How to start again after Open to other devices or a new token.
    restart: Option<Restart>,
    /// Files the desktop app saved this session (D-102): the only ones
    /// Show in folder will open.
    saved: std::sync::Mutex<Vec<PathBuf>>,
    /// Saved presets; off unless a directory is given (tests never touch
    /// the user's real one).
    pub presets: Option<Presets>,
    /// Finished exports waiting behind a download link (see `downloads`).
    pub downloads: Downloads,
    /// Exports under way: their progress and cancel (see `jobs`, D-85).
    pub exports: Arc<Jobs>,
}

impl AppState {
    pub fn new(root: Option<PathBuf>, token: Option<String>) -> AppState {
        AppState {
            store: Store::new(MAX_DOCS),
            pictures: crate::pictures::PictureStore::new(),
            sounds: crate::sounds::SoundStore::new(),
            smushes: Default::default(),
            thumbs: Default::default(),
            root_fixed: root.is_some(),
            root: RwLock::new(root),
            settings: None,
            token,
            preview_budget: PREVIEW_BUDGET,
            desktop_key: None,
            cookie: token_cookie(crate::DEFAULT_PORT),
            port: crate::DEFAULT_PORT,
            open: false,
            token_file: None,
            restart: None,
            saved: std::sync::Mutex::new(Vec::new()),
            presets: None,
            downloads: Downloads::default(),
            exports: Arc::default(),
        }
    }

    /// Keep presets in `dir` (created on the first save).
    /// Keep the setlists' pictures in `dir`, so they outlast a restart,
    /// and their sounds in `sounds` beside it.
    pub fn with_picture_dir(mut self, dir: PathBuf) -> AppState {
        self.sounds = crate::sounds::SoundStore::in_dir(dir.with_file_name("sounds"));
        self.pictures = crate::pictures::PictureStore::in_dir(dir);
        self
    }

    /// Keep Open's thumbnails in `dir`, so a folder shown once comes back
    /// at once.
    pub fn with_thumb_dir(mut self, dir: PathBuf) -> AppState {
        self.thumbs = crate::thumbs::Thumbs::in_dir(dir);
        self
    }

    pub fn with_presets(mut self, dir: PathBuf) -> AppState {
        self.presets = Some(Presets::new(dir));
        self
    }

    /// Keep the library and export folders in `store`. Without a fixed
    /// root, its library becomes the root.
    pub fn with_settings(mut self, store: SettingsStore) -> AppState {
        if !self.root_fixed {
            self.set_root(store.get().library);
        }
        self.settings = Some(store);
        self
    }

    /// The folder Open browses, if any.
    pub fn current_root(&self) -> Option<PathBuf> {
        self.root.hold_read().clone()
    }

    fn set_root(&self, root: Option<PathBuf>) {
        *self.root.hold_write() = root;
    }

    /// The desktop app's server: its window proves itself with `key` (see
    /// `desktop_key`), which it gets as a cookie by opening
    /// `/?token=...&desktop=KEY` once.
    pub fn with_desktop(mut self, key: String) -> AppState {
        self.desktop_key = Some(key);
        self
    }

    /// Where it listens (D-106): the port names the token cookie, and both
    /// show in the desktop app's Settings.
    pub fn with_serving(mut self, port: u16, open: bool) -> AppState {
        self.cookie = token_cookie(port);
        self.port = port;
        self.open = open;
        self
    }

    /// Settings' New token writes `file` (the token's), then restarts.
    pub fn with_token_file(mut self, file: PathBuf) -> AppState {
        self.token_file = Some(file);
        self
    }

    /// How to start again with what changed (see [`Restart`]).
    pub fn with_restart(mut self, restart: Restart) -> AppState {
        self.restart = Some(restart);
        self
    }

    /// Without a fixed root or a library chosen, Open browses `dir` (the
    /// desktop app's home) until Settings chooses one.
    pub fn with_default_root(self, dir: Option<PathBuf>) -> AppState {
        if self.current_root().is_none() {
            self.set_root(dir);
        }
        self
    }

    /// A request's setlist as a core recipe, with the pictures it names
    /// that this server holds, ready to render.
    pub fn recipe(&self, dto: &RecipeDto) -> ApiResult<Recipe> {
        let mut r = dto.to_recipe()?;
        r.loaded = self.pictures.for_recipe(&r);
        r.loaded_sounds = self.sounds.for_recipe(&r);
        self.smushes.load(&mut r);
        Ok(r)
    }

    /// The files a project of `recipe` carries beside the original: its
    /// pictures as they came, its sounds as kept WAVs, by fingerprint.
    pub fn project_files(&self, recipe: &Recipe) -> Vec<(String, Arc<Vec<u8>>)> {
        let mut files = self.pictures.files_for(recipe);
        files.extend(self.sounds.files_for(recipe));
        // And its smushed picture as a PNG (0.10.0), made when it was.
        if let Some(s) = &recipe.smush
            && let Some(Ok(png)) = self.smushes.png(&s.picture)
        {
            files.push((s.picture.clone(), png));
        }
        files
    }

    /// Does this request come from the desktop app's own window (D-101)?
    pub fn from_app(&self, headers: &HeaderMap) -> bool {
        match (&self.desktop_key, cookie(headers, DESKTOP_COOKIE)) {
            (Some(key), Some(sent)) => same_secret(&sent, key),
            _ => false,
        }
    }
}

pub(crate) type Shared = Arc<AppState>;

/// Build the router (also used directly by the tests).
pub fn router(state: AppState) -> Router {
    let state = Arc::new(state);
    let api = Router::new()
        .route("/config", get(config))
        .route("/effects", get(effects))
        .route("/fonts", get(fonts))
        .route("/letters", post(letters))
        .route("/docs", post(upload))
        .route("/docs/open", post(open))
        .route("/docs/{id}", get(doc_info))
        .route("/docs/{id}/thumb", get(doc_thumb))
        .route("/docs/{id}/preview", post(preview))
        .route("/docs/{id}/mask", post(mask_view))
        .route("/tilt/upright", post(tilt_upright))
        .route("/docs/{id}/before", post(picture_before))
        .route("/docs/{id}/cutout", post(cutout))
        .route("/machine", get(crate::machine::machine))
        .route("/docs/{id}/histogram", post(histogram))
        .route("/docs/{id}/smush", post(smush))
        .route("/docs/{id}/export", post(export))
        .route("/docs/{id}/save", post(save))
        .route("/docs/{id}/save-as", post(save_as))
        .route("/docs/{id}/save-as/where", post(save_as_where))
        .route("/docs/{id}/save-to", post(save_to))
        .route("/docs/{id}/suggest", post(suggest_name))
        .route("/docs/{id}/last-save", get(last_save))
        .route("/docs/{id}/save-over", post(save_over))
        .route("/exports/{id}", get(export_progress))
        .route("/exports/{id}/cancel", post(export_cancel))
        .route("/downloads", post(stash_download))
        .route("/downloads/{id}/{name}", get(fetch_download))
        .route("/settings", get(get_settings).put(put_settings))
        .route("/settings/save-format", put(put_save_format))
        .route("/folders", get(folders).post(new_folder))
        .route("/desktop/open", post(desktop_open))
        .route("/desktop/folder", post(desktop_folder))
        .route("/places", put(put_places))
        .route("/desktop/downloads", put(desktop_downloads))
        .route("/desktop/other-devices", post(set_other_devices))
        .route("/desktop/token", post(new_token))
        .route("/desktop/qr", get(address_qr))
        .route("/desktop/save-download", post(save_download))
        .route("/desktop/reveal", post(reveal))
        .route("/presets", get(list_presets))
        .route(
            "/presets/{name}",
            get(get_preset).put(put_preset).delete(delete_preset),
        )
        .route("/recipe/from-toml", post(recipe_from_toml))
        .route("/recipes", get(list_recipes))
        .route("/recipe", get(read_recipe))
        .route("/recipe/to-toml", post(recipe_to_toml))
        .route("/browse", get(browse_dir))
        .route("/thumb", get(thumb))
        .route("/pictures", post(add_picture))
        .route("/pictures/open", post(open_picture))
        .route("/pictures/{id}", get(picture_info))
        .route("/pictures/{id}/thumb", get(picture_thumb))
        .route("/sounds", post(add_sound))
        .route("/sounds/{id}", get(sound_info))
        .fallback(|| async { ApiError::new(StatusCode::NOT_FOUND, "no such API route") });
    Router::new()
        .nest("/api", api)
        .fallback(crate::assets::serve)
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        // A handler that panics answers 500 instead of dropping the
        // connection.
        .layer(CatchPanicLayer::custom(panicked))
        // Outermost: every answer is logged, that one too.
        .layer(middleware::from_fn(logs::requests))
        .with_state(state)
}

/// What a page is told when something panicked. What broke is for the log.
const BROKE: &str = "something went wrong inside glitchRx";

/// The answer to a request whose handler panicked (the hook in `logs` has
/// logged where).
fn panicked(_: Box<dyn std::any::Any + Send>) -> Response {
    ApiError::internal(BROKE).into_response()
}

// ---------------------------------------------------------------------------
// Errors

/// An error answered as `{"error": "..."}` with a status code.
#[derive(Debug)]
pub struct ApiError(StatusCode, String);

impl ApiError {
    fn new(code: StatusCode, msg: impl Into<String>) -> ApiError {
        ApiError(code, msg.into())
    }
    pub(crate) fn bad(msg: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::BAD_REQUEST, msg)
    }
    pub(crate) fn internal(msg: impl Into<String>) -> ApiError {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: String,
        }
        let why = Why(self.1.clone());
        let mut res = (self.0, Json(Body { error: self.1 })).into_response();
        res.extensions_mut().insert(why);
        res
    }
}

impl From<Error> for ApiError {
    fn from(e: Error) -> ApiError {
        let code = match e {
            Error::UnknownFormat | Error::Unsupported(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Error::Malformed(_) | Error::Project(_) => StatusCode::UNPROCESSABLE_ENTITY,
            // nginx's "client closed request": the page asked to stop (an
            // export, D-85) and is not waiting for this answer.
            Error::Cancelled => StatusCode::from_u16(499).unwrap_or(StatusCode::CONFLICT),
            _ => StatusCode::BAD_REQUEST,
        };
        ApiError(code, e.to_string())
    }
}

impl From<BrowseError> for ApiError {
    fn from(e: BrowseError) -> ApiError {
        match e {
            BrowseError::NotFound => ApiError::new(StatusCode::NOT_FOUND, "not found"),
            BrowseError::Io(m) => ApiError::internal(m),
        }
    }
}

impl From<PresetError> for ApiError {
    fn from(e: PresetError) -> ApiError {
        let code = match e {
            PresetError::BadName(_) | PresetError::Invalid(_) => StatusCode::BAD_REQUEST,
            PresetError::NotFound(_) => StatusCode::NOT_FOUND,
            PresetError::Exists(_) => StatusCode::CONFLICT,
            PresetError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError::new(code, e.to_string())
    }
}

pub(crate) type ApiResult<T> = Result<T, ApiError>;

/// Run CPU-heavy work off the async workers.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| {
        if !e.is_panic() {
            return ApiError::internal(format!("worker failed: {e}"));
        }
        tracing::error!("a request's work: {}", panics::reason(&*e.into_panic()));
        ApiError::internal(BROKE)
    })?
}

pub(crate) fn find(st: &AppState, id: &str) -> ApiResult<Arc<Doc>> {
    st.store.get(id).ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "this photo is no longer open on the server; open it again",
        )
    })
}

/// The doc a request's setlist renders on (D-98): a raw whose setlist asks
/// for other `[develop]` settings than it was developed with is developed
/// anew (seconds, once) and takes the old doc's place under the same id.
/// A second request arriving meanwhile waits, then finds the new doc.
async fn developed(st: &Shared, doc: Arc<Doc>, recipe: &Recipe) -> ApiResult<Arc<Doc>> {
    if !doc.needs_developing(recipe) {
        return Ok(doc);
    }
    let st = st.clone();
    let recipe = recipe.clone();
    blocking(move || {
        let _turn = doc.developing();
        if let Some(now) = st.store.get(&doc.id)
            && !now.needs_developing(&recipe)
        {
            return Ok(now);
        }
        let new = doc.redeveloped(&recipe)?;
        Ok(st.store.replace(new))
    })
    .await
}

fn root(st: &AppState) -> ApiResult<PathBuf> {
    st.current_root().ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "server browsing is off (choose a library folder in Settings, or start with --root DIR)",
        )
    })
}

fn doc_dto(st: &AppState, doc: &Doc) -> DocDto {
    // Only a photo inside the current root can be saved next to.
    let path = match (st.current_root(), &doc.source) {
        (Some(r), Some(s)) if s.starts_with(&r) => Some(browse::relative(&r, s)),
        _ => None,
    };
    let mut dto = DocDto::new(&doc.id, &doc.name, path, doc.file_len, &doc.image);
    dto.developing = doc.opened_with;
    dto.project = doc.project.clone();
    // A project brings its own recipe: nothing to offer to continue from.
    if doc.project.is_none() {
        dto.recipes = recipes::scan(&recipe_roots(st))
            .into_iter()
            .filter(|f| recipes::matches(f, &doc.name))
            .collect();
    }
    dto
}

/// The folders recipes are looked for in: the library (or `--root`) and
/// the export folder, when they are set.
fn recipe_roots(st: &AppState) -> Vec<(recipes::Place, PathBuf)> {
    let mut roots = Vec::new();
    if let Some(r) = st.current_root() {
        roots.push((recipes::Place::Library, r));
    }
    if let Some(e) = st
        .settings
        .as_ref()
        .and_then(|s| s.get().export)
        .and_then(|p| p.canonicalize().ok())
    {
        roots.push((recipes::Place::Export, e));
    }
    roots
}

/// The recipes saved in the library and export folders, newest first.
async fn list_recipes(State(st): State<Shared>) -> ApiResult<Json<Vec<recipes::Found>>> {
    let roots = recipe_roots(&st);
    blocking(move || Ok(Json(recipes::scan(&roots)))).await
}

#[derive(Deserialize)]
struct RecipeQuery {
    place: recipes::Place,
    path: String,
}

/// One saved recipe, read for the GUI. Only `.setlist.toml` (or the older
/// `.recipe.toml`) files inside
/// the library or export folder.
async fn read_recipe(
    State(st): State<Shared>,
    Query(q): Query<RecipeQuery>,
) -> ApiResult<Json<RecipeDto>> {
    let root = recipe_roots(&st)
        .into_iter()
        .find(|(p, _)| *p == q.place)
        .map(|(_, r)| r)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "that folder is not set"))?;
    blocking(move || {
        let not_found = || ApiError::new(StatusCode::NOT_FOUND, "no such setlist");
        let path = browse::resolve(&root, &q.path).map_err(|_| not_found())?;
        let ok = path
            .file_name()
            .is_some_and(|n| recipes::strip(&n.to_string_lossy()).is_some());
        let meta = std::fs::metadata(&path).map_err(|_| not_found())?;
        if !ok || !meta.is_file() || meta.len() > recipes::MAX_BYTES {
            return Err(not_found());
        }
        let text = std::fs::read_to_string(&path).map_err(|_| not_found())?;
        let r = Recipe::from_toml(&text)?;
        Ok(Json(RecipeDto::from_recipe(&r)))
    })
    .await
}

// ---------------------------------------------------------------------------
// Access token

/// Constant-time comparison, so the token cannot be guessed byte by byte
/// from response timings.
pub(crate) fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// What the token cookie's name starts with when it is set over HTTPS. A
/// browser takes a name like this only with the `Secure` flag. The name
/// must differ from plain HTTP's: a page over HTTP may not replace a Secure
/// cookie, so one shared name would keep a host once used over HTTPS from
/// ever signing in at its LAN port.
const SECURE_PREFIX: &str = "__Secure-";

/// The tokens the request's cookies carry for this server: its own
/// cookie's (set over HTTPS or not), then the old shared name's.
fn cookie_tokens<'a>(headers: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a str> {
    let pairs = || {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|kv| kv.trim().split_once('='))
    };
    pairs()
        .filter(move |(k, _)| k.strip_prefix(SECURE_PREFIX).unwrap_or(k) == name)
        .chain(pairs().filter(|(k, _)| *k == OLD_TOKEN_COOKIE))
        .map(|(_, v)| v)
}

/// The value of the cookie called `name`.
fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

/// Whether the browser reached us over HTTPS: a proxy in front (Cloudflare
/// Tunnel, Caddy) ends the encryption and says so in `X-Forwarded-Proto`;
/// behind several, the first name is the browser's own side. Only the
/// cookies' `Secure` flag hangs on it, so a client that makes it up can
/// only lose its own cookie over plain HTTP.
fn over_https(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .is_some_and(|proto| proto.trim().eq_ignore_ascii_case("https"))
}

fn query_token(req: &Request) -> Option<String> {
    query_value(req, "token")
}

fn query_value(req: &Request, name: &str) -> Option<String> {
    req.uri()
        .query()?
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

/// Where download links live: `/api/downloads/{id}/{name}`.
const DOWNLOAD_PREFIX: &str = "/api/downloads/";

/// Files that need no token: the web app manifest and its icons. Browsers
/// fetch a manifest without cookies, and iOS fetches the home-screen icon
/// on its own, so these must be public. Also the heading font of the
/// sign-in page, which a browser without the token loads too (the app's
/// own copy sits under a hashed name in `/assets`, behind the token). They
/// are static and say nothing about the photos.
const PUBLIC: &[&str] = &[
    "/manifest.webmanifest",
    "/fonts/young-serif.woff2",
    "/favicon.svg",
    "/icon.svg",
    "/icon-192.png",
    "/icon-512.png",
    "/icon-maskable-512.png",
    "/apple-touch-icon.png",
];

/// The page a browser gets instead of the app when it has no token: one
/// field to paste it into. Submitting loads `?token=...`, which sets the
/// cookie like the printed URL. This matters for an app added to the iOS
/// home screen, which may start with its own, empty cookie jar. No script,
/// and `action=""` posts back to the same page, so nothing from the request
/// is echoed into the HTML.
const SIGN_IN: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="dark light">
<title>glitchRx: sign in</title>
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="preload" href="/fonts/young-serif.woff2" as="font" type="font/woff2" crossorigin>
<style>
@font-face{font-family:'Young Serif';font-style:normal;font-weight:400;font-display:swap;src:url(/fonts/young-serif.woff2) format('woff2')}
:root{--bg:#f4efe0;--card:#fbf7ec;--fg:#3c3836;--dim:#928374;--fill:rgb(60 56 54/.07);--accent:#79740e;--on:#fbf7ec}
@media (prefers-color-scheme:dark){:root{--bg:#1d2021;--card:#282828;--fg:#ebdbb2;--fill:rgb(235 219 178/.08);--accent:#b8bb26;--on:#1d2021}}
*{box-sizing:border-box}
body{margin:0;min-height:100dvh;display:grid;place-items:center;padding:24px;background:var(--bg);color:var(--fg);
font:15px/1.4 -apple-system,BlinkMacSystemFont,system-ui,'Segoe UI',Roboto,sans-serif;-webkit-font-smoothing:antialiased}
main{width:min(360px,100%);background:var(--card);border-radius:14px;padding:24px 20px;text-align:center}
img{width:64px;height:64px;border-radius:14px}
h1{font:400 1.4rem 'Young Serif',Georgia,serif;margin:12px 0 4px}
p{color:var(--dim);margin:0 0 18px;font-size:.9rem}
code{white-space:nowrap}
input,button{font:inherit;width:100%;min-height:44px;border:none;border-radius:10px}
input{background:var(--fill);color:var(--fg);padding:0 12px;font-size:16px}
button{margin-top:10px;background:var(--accent);color:var(--on);font-weight:600}
</style></head>
<body><main>
<img src="/apple-touch-icon.png" alt="">
<h1>glitchRx</h1>
<p>Paste the access token: the part after <code>?token=</code> in the address <code>glitchrx serve</code> printed.</p>
<form method="get" action="">
<input name="token" type="password" autocomplete="current-password" autocapitalize="off" spellcheck="false" placeholder="Access token" required autofocus>
<button type="submit">Open</button>
</form>
</main></body></html>
"#;

/// Whether the request is a browser loading a page (not a script call).
fn wants_html(req: &Request) -> bool {
    req.method() == axum::http::Method::GET
        && req
            .headers()
            .get(header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|a| a.contains("text/html"))
}

/// When a token is configured, every request needs it: either as the
/// cookie, or once as `?token=...` (the URL printed at startup), which sets
/// the cookie and redirects to the clean URL. The manifest and icons are
/// exempt (`PUBLIC`). Also adds security headers to every response.
async fn guard(State(st): State<Shared>, req: Request, next: Next) -> Response {
    let mut res = check_token(&st, req, next).await;
    let h = res.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // Everything the page needs comes from this server; the CSP makes that
    // a browser-enforced promise (no fonts, scripts or calls from elsewhere).
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; \
             object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
        ),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

async fn check_token(st: &Shared, req: Request, next: Next) -> Response {
    if let Some(token) = &st.token {
        let from_cookie = cookie_tokens(req.headers(), &st.cookie).any(|t| same_secret(t, token));
        // A download link carries its own secret (see `downloads`), so a
        // download manager that fetches it without the cookie still can.
        let link = req.method() == axum::http::Method::GET
            && req.uri().path().starts_with(DOWNLOAD_PREFIX);
        let public = link || PUBLIC.contains(&req.uri().path());
        if !from_cookie && !public {
            if query_token(&req).is_some_and(|t| same_secret(&t, token)) {
                // Over HTTPS the cookies never travel in the clear. Over
                // plain HTTP, as on the LAN, a browser would refuse the flag
                // and could not sign in.
                let (prefix, secure) = if over_https(req.headers()) {
                    (SECURE_PREFIX, "; Secure")
                } else {
                    ("", "")
                };
                let cookie = format!(
                    "{prefix}{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000{secure}",
                    st.cookie
                );
                let mut res = Response::new(Body::empty());
                *res.status_mut() = StatusCode::SEE_OTHER;
                let location = req.uri().path().to_string();
                res.headers_mut().insert(
                    header::LOCATION,
                    HeaderValue::from_str(&location).unwrap_or(HeaderValue::from_static("/")),
                );
                if let Ok(v) = HeaderValue::from_str(&cookie) {
                    res.headers_mut().insert(header::SET_COOKIE, v);
                }
                // The desktop app's window also takes its key (D-101): a
                // session cookie, gone when the app closes.
                if let (Some(key), Some(sent)) = (&st.desktop_key, query_value(&req, "desktop"))
                    && same_secret(&sent, key)
                    && let Ok(v) = HeaderValue::from_str(&format!(
                        "{DESKTOP_COOKIE}={key}; Path=/; HttpOnly; SameSite=Strict{secure}"
                    ))
                {
                    res.headers_mut().append(header::SET_COOKIE, v);
                }
                return res;
            }
            let mut res = if wants_html(&req) {
                (
                    StatusCode::UNAUTHORIZED,
                    [
                        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                        (header::CACHE_CONTROL, "no-store"),
                    ],
                    SIGN_IN,
                )
                    .into_response()
            } else {
                (
                    StatusCode::UNAUTHORIZED,
                    "glitchrx: access token required. Open the URL printed by `glitchrx serve` \
                     (it ends in ?token=...).\n",
                )
                    .into_response()
            };
            // A token was given, and it is not this one: worth a line.
            if query_token(&req).is_some() {
                res.extensions_mut().insert(BadToken);
            }
            return res;
        }
    }
    next.run(req).await
}

// ---------------------------------------------------------------------------
// Handlers

#[derive(Serialize)]
struct ConfigDto {
    version: &'static str,
    /// Whether server-side browsing (`--root`) is available.
    browse: bool,
    /// Name of the root directory, for display.
    root_name: Option<String>,
    max_preview_side: u32,
    /// Sample encodings for the encoding pickers.
    encodings: Vec<dto::EncodingDto>,
    /// This page is the desktop app's own window (D-101): it opens the
    /// system's Open, Save and folder dialogs itself (D-106) and sends the
    /// server what was chosen.
    desktop: bool,
    /// The desktop app's window only: where its dialogs start, in full
    /// (home, and Pictures if there is one, else home).
    #[serde(skip_serializing_if = "Option::is_none")]
    home: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pictures: Option<String>,
    /// Saved presets are available.
    presets: bool,
    /// The Settings sheet can choose library and export folders.
    settings: bool,
    /// The embedded page's build id (empty without one): a page that finds
    /// it changed since it loaded is out of date and asks for a reload
    /// before saving anything.
    build: &'static str,
}

async fn config(State(st): State<Shared>, headers: HeaderMap) -> Json<ConfigDto> {
    let root = st.current_root();
    Json(ConfigDto {
        version: env!("CARGO_PKG_VERSION"),
        build: crate::assets::BUILD,
        browse: root.is_some(),
        root_name: root.as_ref().map(|r| {
            r.file_name().map_or_else(
                || r.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        }),
        max_preview_side: render::MAX_PREVIEW_SIDE,
        encodings: dto::encodings(),
        desktop: st.from_app(&headers),
        home: st
            .from_app(&headers)
            .then(|| std::env::var("HOME").ok())
            .flatten(),
        pictures: st
            .from_app(&headers)
            .then(|| pictures_dir().map(|p| p.to_string_lossy().into_owned()))
            .flatten(),
        presets: st.presets.is_some(),
        settings: st.settings.is_some(),
    })
}

async fn effects() -> Json<Vec<dto::EffectDto>> {
    Json(dto::effects())
}

/// The fonts for text, by kind, each with its name drawn in it.
async fn fonts() -> Json<serde_json::Value> {
    let fonts = glitchrx_core::text::FONTS.iter().map(|f| {
        let name = Text::label(f.name, f.id);
        serde_json::json!({
            "id": f.id, "name": f.name, "kind": f.kind,
            "bold": f.has_bold(), "italic": f.has_italic(),
            "sketch": name.sketch(),
        })
    });
    Json(fonts.collect())
}

/// Texts as outlines, for the page to draw ([`Text::sketch`]), each with
/// the letters no font has.
async fn letters(Json(texts): Json<Vec<Text>>) -> ApiResult<Json<serde_json::Value>> {
    if texts.len() > glitchrx_core::paper::MAX_ITEMS {
        return Err(ApiError::bad("too many texts at once"));
    }
    blocking(move || {
        let drawn = texts.iter().map(|t| {
            t.validate()?;
            let missing: String = t.missing().into_iter().collect();
            Ok(serde_json::json!({ "sketch": t.sketch(), "missing": missing }))
        });
        Ok(Json(drawn.collect::<Result<_, glitchrx_core::Error>>()?))
    })
    .await
}

#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
}

/// Upload a photo as the raw request body (`?name=photo.jpg`).
async fn upload(
    State(st): State<Shared>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> ApiResult<Json<DocDto>> {
    let name = q
        .name
        .map(|n| sanitize_name(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "photo.jpg".into());
    let st2 = st.clone();
    blocking(move || Ok(Json(open_doc(&st2, name, None, &body)?))).await
}

/// Open a photo or a project and answer with its description; a project's
/// recipe comes along, for the GUI to load.
fn open_doc(
    st: &AppState,
    file_name: String,
    source: Option<PathBuf>,
    bytes: &[u8],
) -> ApiResult<DocDto> {
    let started = Instant::now();
    let name = file_name.clone();
    let opened = panics::survive(&format!("opening {name}"), || {
        Doc::open(random_hex(8), file_name, source, bytes)
    });
    let (doc, recipe, pictures, sounds, smushed) = opened
        .ok_or_else(|| ApiError::internal(BROKE))?
        .inspect_err(|e| tracing::warn!("could not open {name}: {e}"))?;
    let (w, h) = (doc.image.raster.width, doc.image.raster.height);
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(name, size = %format_args!("{w}x{h}"), ms, "opened");
    // A project's pictures, held under the names its setlist gives them.
    // One that does not decode stays missing; the jams using it say so.
    if let Some(r) = &recipe {
        for (id, file) in pictures {
            let name = r
                .pictures
                .get(&id)
                .cloned()
                .unwrap_or_else(|| "picture".into());
            let _ = st.pictures.add(&name, file);
        }
        // Its sounds the same way (kept as WAVs of their samples).
        for (id, wav) in sounds {
            let name = r.sounds.get(&id).cloned().unwrap_or_else(|| "sound".into());
            st.sounds.add_kept(&id, &name, wav);
        }
        // Its smushed picture, decoded on the way in.
        if let Some(s) = &r.smush
            && let Some(p) = &s.loaded.0
        {
            st.smushes
                .insert(s.picture.clone(), p.clone(), smushed.map(Arc::new));
        }
    }
    let doc = st.store.insert(doc);
    let mut dto = doc_dto(st, &doc);
    dto.recipe = recipe.as_ref().map(RecipeDto::from_recipe);
    Ok(dto)
}

/// Keep only the final path component and drop control characters, so a
/// name from the browser can only ever name a download, never a path.
fn sanitize_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    last.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

#[derive(Deserialize)]
struct OpenRequest {
    path: String,
}

/// Open a photo or a project from `--root`.
async fn open(State(st): State<Shared>, Json(req): Json<OpenRequest>) -> ApiResult<Json<DocDto>> {
    let path = browse::resolve(&root(&st)?, &req.path)?;
    if !path.is_file() || !browse::is_openable(&path) {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "not a photo"));
    }
    let st2 = st.clone();
    blocking(move || {
        tracing::debug!("opening {}", path.display());
        let bytes = std::fs::read(&path).map_err(|e| ApiError::internal(e.to_string()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Json(open_doc(&st2, name, Some(path), &bytes)?))
    })
    .await
}

async fn doc_info(State(st): State<Shared>, Path(id): Path<String>) -> ApiResult<Json<DocDto>> {
    let doc = find(&st, &id)?;
    Ok(Json(doc_dto(&st, &doc)))
}

#[derive(Deserialize)]
struct PreviewRequest {
    #[serde(default)]
    recipe: RecipeDto,
    /// Box to cover, in device pixels.
    max_w: u32,
    max_h: u32,
    /// Show the untouched original instead (before/after).
    #[serde(default)]
    original: bool,
    /// Bend at full resolution, then shrink: exactly the export, slower.
    #[serde(default)]
    exact: bool,
    /// Only this part of the picture (a zoomed view). Always exact: a crop
    /// is cut from the full-resolution render, since effects run along the
    /// whole raster and no part can be bent on its own.
    #[serde(default)]
    crop: Option<Crop>,
    /// The crop is the lens's, which competes with other lens requests alone:
    /// it stands beside a zoomed view, and neither may cancel the other.
    #[serde(default)]
    lens: bool,
}

/// Part of the picture, as fractions of its width and height.
#[derive(Deserialize, Clone, Copy, Debug)]
struct Crop {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Crop {
    /// The whole pixels covering it in a `width` x `height` picture, as
    /// `(x, y, w, h)`: at least one pixel, never past the edges.
    fn pixels(&self, width: usize, height: usize) -> ApiResult<(usize, usize, usize, usize)> {
        let finite = [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite());
        if !finite || self.w <= 0.0 || self.h <= 0.0 {
            return Err(ApiError::bad(
                "a crop needs a finite position and a positive size",
            ));
        }
        // Outward to whole pixels, so the crop covers everything asked for.
        let span = |start: f64, len: f64, n: usize| {
            let s = ((start.clamp(0.0, 1.0) * n as f64).floor() as usize).min(n - 1);
            let e = (((start + len).clamp(0.0, 1.0) * n as f64).ceil() as usize).clamp(s + 1, n);
            (s, e - s)
        };
        let (x, w) = span(self.x, self.w, width);
        let (y, h) = span(self.y, self.h, height);
        Ok((x, y, w, h))
    }
}

/// The part of a full-resolution canvas a preview shows: `frame` (a crop
/// of the result, or all of it), or `crop` within it (a zoomed view), with
/// `recipe`'s tilt of the result, rounded to 8 bits and shrunk to fit `max_w` x `max_h`. For the screen
/// only, so by `Raster::shrink_exact`: whatever the size, each thing in the
/// picture stays where it was.
fn show<S: Sample>(
    recipe: &Recipe,
    full: &Raster<S>,
    frame: (usize, usize, usize, usize),
    crop: Option<(usize, usize, usize, usize)>,
    max_w: usize,
    max_h: usize,
) -> Raster {
    let (fx, fy, fw, fh) = frame;
    let (x, y, w, h) = match crop {
        Some((x, y, w, h)) => (fx + x, fy + y, w, h),
        None => (fx, fy, fw, fh),
    };
    let cut;
    let full = if (w, h) == (full.width, full.height) && recipe.result_tilt().is_none() {
        full
    } else {
        cut = recipe.shown_part(full, (x, y, w, h));
        &cut
    };
    let (w, h) = full.fit(max_w, max_h);
    S::narrow(full).shrink_exact(w, h)
}

/// How long a live preview may run before it gives up (SPEC 9.2). Export
/// has no limit; an exact preview gets longer, since it was asked for.
pub const PREVIEW_BUDGET: Duration = Duration::from_secs(3);

/// Render a preview. Answers `image/jpeg` with timing in `X-Render-Ms` and,
/// jam by jam, in `X-Jams` (kept/total, then the ms of each that ran), or
/// 204 when a newer request for the same photo has arrived (latest wins):
/// a render in progress notices within a block of samples and stops. A
/// render over its time budget stops the same way and answers 503 with
/// `X-Too-Heavy: 1`, so the GUI can say so instead of showing an error.
async fn preview(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<PreviewRequest>,
) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    // The recipe comes with an original request too: its work size decides
    // the canvas, so before and after show the same pixels.
    let framing = st.recipe(&req.recipe)?;
    let doc = developed(&st, doc, &framing).await?;
    let (cw, ch) = doc.canvas(&framing).size();
    // The picture shown: the canvas, or the part a crop of the result
    // frames (D-69). A zoomed crop is a part of that.
    let frame = framing.result_rect(cw, ch).unwrap_or((0, 0, cw, ch));
    let crop = match req.crop {
        Some(c) => Some(c.pixels(frame.2, frame.3)?),
        None => None,
    };
    let recipe = (!req.original).then(|| framing.clone());
    // Pictures the jams use that this server does not hold: those jams
    // pass the picture through, and the GUI says so.
    let missing = framing.missing_pictures().join(" ");
    let missing_sounds = framing.missing_sounds().join(" ");
    // Only bend renders compete; an original (before/after) request must
    // not cancel the render it is being compared with. Crops compete only
    // with crops.
    let zoom = crop.is_some();
    let generation = recipe.as_ref().map(|_| match (zoom, req.lens) {
        (true, true) => doc.begin_lens(),
        (true, false) => doc.begin_zoom(),
        _ => doc.begin(),
    });
    let lens = req.lens;
    let current = move |doc: &Doc, g: u64| match (zoom, lens) {
        (true, true) => doc.is_current_lens(g),
        (true, false) => doc.is_current_zoom(g),
        _ => doc.is_current(g),
    };
    let max_w = req.max_w.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let max_h = req.max_h.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let exact = req.exact || zoom;
    let budget = st.preview_budget * if exact { 10 } else { 1 };
    // Cut the frame and the crop (if any) from a full-resolution canvas,
    // then shrink it, at its depth (rounded to 8 bits to be shown).
    let tilting = framing.clone();
    let shown = move |full: View<'_>| match full {
        View::Eight(r) => show(&tilting, r, frame, crop, max_w, max_h),
        View::Sixteen(r) => show(&tilting, r, frame, crop, max_w, max_h),
    };
    blocking(move || {
        let t0 = Instant::now();
        let mut ran = Ran::default();
        let raster = match (&recipe, generation) {
            (Some(r), Some(g)) => {
                let stop = || !current(&doc, g) || t0.elapsed() > budget;
                let result = if exact {
                    doc.render_full_ran(r, &stop, &|_, _| {}, &mut ran)
                        .map(|full| shown(View::of(&full)))
                } else {
                    doc.preview_framed(r, max_w, max_h, &stop, &mut ran)
                };
                match result {
                    Ok(raster) => raster,
                    Err(Error::Cancelled) if !current(&doc, g) => {
                        return Ok(StatusCode::NO_CONTENT.into_response());
                    }
                    Err(Error::Cancelled) => {
                        let mut res = ApiError::new(
                            StatusCode::SERVICE_UNAVAILABLE,
                            format!(
                                "too heavy to preview {}(over {} s); export still works",
                                if exact { "exactly " } else { "live " },
                                budget.as_secs()
                            ),
                        )
                        .into_response();
                        let h = res.headers_mut();
                        h.insert("x-too-heavy", HeaderValue::from_static("1"));
                        // Where the time went, and so which jam it stopped in.
                        let ms = t0.elapsed().as_millis() as u64;
                        h.insert("x-render-ms", HeaderValue::from(ms));
                        if let Ok(v) = HeaderValue::from_str(&ran.header()) {
                            h.insert("x-jams", v);
                        }
                        h.insert("x-render-id", HeaderValue::from(doc.keep_ran(ran)));
                        return Ok(res);
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            // Before: the photo, even with jams smushed.
            _ => shown(doc.canvas(&framing.unsmushed()).view()),
        };
        let jpeg = render::preview_jpeg(&raster, 88).map_err(ApiError::internal)?;
        let ms = t0.elapsed().as_millis();
        let mut res = (
            [
                (header::CONTENT_TYPE, "image/jpeg".to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            jpeg,
        )
            .into_response();
        let h = res.headers_mut();
        let mut set = |k: &'static str, v: String| {
            if let Ok(v) = HeaderValue::from_str(&v) {
                h.insert(k, v);
            }
        };
        set("x-render-ms", ms.to_string());
        if recipe.is_some() {
            set("x-jams", ran.header());
            set("x-render-id", doc.keep_ran(ran).to_string());
        }
        if !missing.is_empty() {
            set("x-missing-pictures", missing);
        }
        if !missing_sounds.is_empty() {
            set("x-missing-sounds", missing_sounds);
        }
        set("x-width", raster.width.to_string());
        set("x-height", raster.height.to_string());
        if let Some((x, y, w, h)) = crop {
            // The full-resolution pixels it shows, so the GUI can place it
            // (of the picture shown: within the frame of a cropped result).
            set("x-crop", format!("{x},{y},{w},{h}"));
        }
        Ok(res)
    })
    .await
}

/// Guided upright, from the crop screen's Perspective: the frame as its
/// sliders have it, the photo's size, and the lines drawn on it.
#[derive(Deserialize)]
struct TiltRequest {
    frame: glitchrx_core::recipe::Frame,
    width: usize,
    height: usize,
    /// As drawn on the tilted picture, in its pixels (x1, y1, x2, y2).
    lines: Vec<[f64; 4]>,
}

impl TiltRequest {
    fn check(&self) -> ApiResult<glitchrx_core::recipe::Tilt> {
        let size = 1..=100_000;
        if !size.contains(&self.width) || !size.contains(&self.height) {
            return Err(ApiError::bad("the photo's size is out of range"));
        }
        // The recipe's own check of the settings' ranges.
        Recipe {
            frame: Some(self.frame),
            ..Recipe::default()
        }
        .validate()?;
        Ok(self.frame.tilt().unwrap_or_default())
    }
}

/// Guided upright: the frame that makes the lines drawn on the picture
/// vertical or horizontal.
async fn tilt_upright(
    Json(req): Json<TiltRequest>,
) -> ApiResult<Json<glitchrx_core::recipe::Frame>> {
    let tilt = req.check()?;
    if !(1..=8).contains(&req.lines.len()) || req.lines.iter().flatten().any(|v| !v.is_finite()) {
        return Err(ApiError::bad("draw one to eight lines"));
    }
    blocking(move || {
        let found = tilt
            .upright(&req.lines, req.width, req.height)
            .ok_or_else(|| ApiError::bad("the tilt flattens the photo"))?;
        Ok(Json(glitchrx_core::recipe::Frame {
            angle: found.angle,
            vertical: found.vertical,
            horizontal: found.horizontal,
            ..req.frame
        }))
    })
    .await
}

#[derive(Deserialize)]
struct MaskRequest {
    recipe: RecipeDto,
    /// Which step's mask, from 0.
    step: usize,
    /// A group's mask instead (0.10.0): its number in the setlist, from
    /// 1. `step` is then ignored.
    #[serde(default)]
    group: Option<usize>,
    max_w: u32,
    max_h: u32,
    /// Overlay color; the GUI passes its theme's.
    #[serde(default = "mask_tint")]
    tint: [u8; 3],
}

fn mask_tint() -> [u8; 3] {
    [204, 36, 29]
}

/// Show a step's (or a group's) mask: an RGBA PNG at preview size, the tint with the
/// mask's coverage as alpha. It reuses the preview's cache for the picture
/// arriving at the step, but does not take part in the preview's
/// latest-wins rule: the GUI asks for both at once after each stroke, and
/// they must not cancel each other.
async fn mask_view(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<MaskRequest>,
) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let doc = developed(&st, doc, &recipe).await?;
    let max_w = req.max_w.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let max_h = req.max_h.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let budget = st.preview_budget;
    blocking(move || {
        let t0 = Instant::now();
        let stop = || t0.elapsed() > budget;
        let which = match req.group {
            Some(g) => MaskOf::Group(g),
            None => MaskOf::Step(req.step),
        };
        let (w, h, coverage) = match doc.mask(&recipe, which, max_w, max_h, &stop) {
            Ok(m) => m,
            Err(Error::Cancelled) => {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "too heavy to show the mask live".to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };
        let png = render::mask_png(w, h, &coverage, req.tint).map_err(ApiError::internal)?;
        Ok((
            [
                (header::CONTENT_TYPE, "image/png".to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            png,
        )
            .into_response())
    })
    .await
}

#[derive(Deserialize)]
struct BeforeRequest {
    recipe: RecipeDto,
    /// The picture as it reaches this jam, from 0.
    step: usize,
    max_w: u32,
    max_h: u32,
}

/// The picture as it reaches a jam, as a JPEG at preview size: what the color
/// and brightness parts of its mask read, so the page can draw them. The
/// whole canvas, also with a crop of the result, which comes after the jams.
/// Like the mask view, it leaves the preview's requests alone.
async fn picture_before(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<BeforeRequest>,
) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let doc = developed(&st, doc, &recipe).await?;
    let side = |n: u32| n.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let max = (side(req.max_w), side(req.max_h));
    let budget = st.preview_budget;
    blocking(move || {
        let t0 = Instant::now();
        let stop = || t0.elapsed() > budget;
        let raster = match doc.before(&recipe, req.step, max, &stop) {
            Ok(r) => r,
            Err(Error::Cancelled) => {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "too heavy to show the mask live".to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };
        let jpeg = render::preview_jpeg(&raster, 92).map_err(ApiError::internal)?;
        Ok((
            [
                (header::CONTENT_TYPE, "image/jpeg".to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            jpeg,
        )
            .into_response())
    })
    .await
}

#[derive(Deserialize)]
struct CutoutRequest {
    recipe: RecipeDto,
    /// The collage jam, from 0.
    step: usize,
    /// Which of its pieces, by its number in the setlist.
    piece: usize,
    max_w: u32,
    max_h: u32,
    /// No larger than on a photo this many pixels on its long edge.
    #[serde(default)]
    long: Option<u32>,
}

/// One of a collage jam's pieces as a PNG with transparency, for the page to
/// drag about while a copy is placed. Where it lies is in `x-place`: x, y,
/// width and height, as shares of the photo. 204 while its outline is empty.
/// Like the mask view, it leaves the preview's requests alone.
async fn cutout(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<CutoutRequest>,
) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let doc = developed(&st, doc, &recipe).await?;
    let side = |n: u32| n.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let max = (side(req.max_w), side(req.max_h));
    let long = req.long.map(side);
    let budget = st.preview_budget;
    blocking(move || {
        let t0 = Instant::now();
        let stop = || t0.elapsed() > budget;
        let cut = match doc.cutout(&recipe, req.step, req.piece, max, long, &stop) {
            Ok(Some(c)) => c,
            Ok(None) => return Ok(StatusCode::NO_CONTENT.into_response()),
            Err(Error::Cancelled) => {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "too heavy to cut the piece live".to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };
        let png =
            render::rgba_png(cut.size.0, cut.size.1, &cut.rgba).map_err(ApiError::internal)?;
        Ok((
            [
                (header::CONTENT_TYPE, "image/png".to_string()),
                (header::CACHE_CONTROL, "no-store".to_string()),
                (
                    header::HeaderName::from_static("x-place"),
                    cut.place.map(|v| v.to_string()).join(","),
                ),
            ],
            png,
        )
            .into_response())
    })
    .await
}

#[derive(Deserialize)]
struct HistogramRequest {
    recipe: RecipeDto,
    /// The step whose input is measured, from 0.
    step: usize,
    max_w: u32,
    max_h: u32,
}

#[derive(Serialize)]
struct Histogram {
    red: Vec<u32>,
    green: Vec<u32>,
    blue: Vec<u32>,
    luma: Vec<u32>,
}

/// The picture as it reaches a step, as histograms (for the curves editor).
async fn histogram(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<HistogramRequest>,
) -> ApiResult<Json<Histogram>> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let doc = developed(&st, doc, &recipe).await?;
    let max_w = req.max_w.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let max_h = req.max_h.clamp(16, render::MAX_PREVIEW_SIDE) as usize;
    let budget = st.preview_budget;
    blocking(move || {
        let t0 = Instant::now();
        let stop = || t0.elapsed() > budget;
        match doc.histogram(&recipe, req.step, max_w, max_h, &stop) {
            Ok([red, green, blue, luma]) => Ok(Json(Histogram {
                red,
                green,
                blue,
                luma,
            })),
            Err(Error::Cancelled) => Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "too heavy to measure live".to_string(),
            )),
            Err(e) => Err(e.into()),
        }
    })
    .await
}

#[derive(Deserialize)]
struct SmushRequest {
    recipe: RecipeDto,
    /// How many of the setlist's jams (`steps`) go into the picture: the
    /// first `through` of them, on top of any smush already there.
    through: usize,
}

#[derive(Serialize)]
struct Smushed {
    /// The picture's fingerprint, for the setlist's `[smush]`.
    picture: String,
    /// The size of its PNG, which a project holds.
    bytes: usize,
}

/// Smush (0.10.0): render the setlist through jam `through` at full size,
/// as an export does, and hold the picture for the setlists that name it
/// (see `glitchrx_core::smush`). The GUI then sends the setlist with its
/// `smush` and the jams below it.
async fn smush(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<SmushRequest>,
) -> ApiResult<Json<Smushed>> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    if req.through == 0 || req.through > recipe.steps.len() {
        return Err(ApiError::bad(format!(
            "cannot smush through jam {} of {}",
            req.through,
            recipe.steps.len()
        )));
    }
    let doc = developed(&st, doc, &recipe).await?;
    let st2 = st.clone();
    blocking(move || {
        let top = recipe.upto(req.through);
        let picture = doc.render_full(&top, &|| false)?;
        let png = Arc::new(glitchrx_core::smush::encode(&picture)?);
        let id = glitchrx_core::smush::fingerprint(&picture);
        let bytes = png.len();
        st2.smushes.insert(id.clone(), picture, Some(png));
        Ok(Json(Smushed { picture: id, bytes }))
    })
    .await
}

#[derive(Deserialize)]
struct ExportRequest {
    recipe: RecipeDto,
    format: Format,
    /// Save As in the desktop app: where, in full, as the system's Save
    /// dialog gave it (D-106).
    #[serde(default)]
    path: Option<String>,
    /// JPEG, lossy WebP and AVIF quality, 1..=100 (default per format).
    #[serde(default)]
    quality: Option<u8>,
    /// WebP: lossless.
    #[serde(default)]
    lossless: bool,
    /// AVIF: 1 (slowest, smallest) to 10 (fastest).
    #[serde(default)]
    speed: Option<u8>,
    /// Save modes only: also write the recipe as TOML next to the output.
    #[serde(default)]
    with_recipe: bool,
    /// A project file (`.glrx`, D-63) instead of a picture: the original,
    /// the recipe and a preview. `format` and the encoder settings are
    /// then unused.
    #[serde(default)]
    project: bool,
    /// Save next to the original: write the project over the one the photo
    /// was opened from. Save As into a folder: update the project already
    /// there under that name. The GUI asks first either way.
    #[serde(default)]
    replace: bool,
    /// Save next to original and Save As into a folder: what to do when
    /// the name is taken (D-93). Without it, a taken name answers 409 so
    /// the GUI can ask (see [`taken_answer`]).
    #[serde(default)]
    taken: Option<Taken>,
    /// Save next to original and Save As into a folder: only check the
    /// name (204 when it is free, else the 409 that asks), rendering
    /// nothing. The GUI asks before the export starts, not halfway.
    #[serde(default)]
    check: bool,
    /// Download and Save next to original: the name typed in the Export
    /// sheet, without folders (the extension is added). None keeps the
    /// automatic name.
    #[serde(default)]
    file_name: Option<String>,
    /// Download only: hold the file behind a download link and answer with
    /// the link, instead of the bytes (see `downloads`).
    #[serde(default)]
    link: bool,
    /// The page's id for this export, to ask its progress or cancel it
    /// (D-85); none for callers that only wait.
    #[serde(default)]
    job: Option<String>,
    /// Include location (D-109): the photo's GPS goes into the picture
    /// (JPEG, PNG, TIFF, DNG) or stays in a project's original. Off unless
    /// asked; the camera info goes in either way.
    #[serde(default)]
    location: bool,
    /// The size a picture prints at, for this file alone.
    #[serde(default)]
    print: Option<Print>,
}

/// The answer to "photo-glitch.tif already exists" (D-93).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Taken {
    /// Write over it, and over the setlist beside it.
    Replace,
    /// Save under the next free `-1`, `-2`, ... name instead.
    KeepBoth,
}

impl ExportRequest {
    /// Track this export's progress under the page's id, if it gave one.
    fn track(&self, st: &AppState) -> ApiResult<Option<JobGuard>> {
        match self.job.as_deref() {
            None => Ok(None),
            Some(id) if jobs::valid_id(id) => Ok(Some(st.exports.start(id))),
            Some(_) => Err(ApiError::bad("an export id is letters, digits, - and _")),
        }
    }

    /// The file extension of what is written.
    fn ext(&self) -> &'static str {
        if self.project {
            project::EXTENSION
        } else {
            codec::Format::from(self.format).extension()
        }
    }

    fn mime(&self) -> &'static str {
        if self.project {
            project::MIMETYPE
        } else {
            codec::Format::from(self.format).mime()
        }
    }
}

impl ExportRequest {
    /// This save, written to `path` (shown in `folder`), for Save over.
    fn saved_to(&self, path: PathBuf, folder: String) -> LastSave {
        LastSave {
            path,
            folder,
            format: self.format,
            quality: self.quality,
            lossless: self.lossless,
            speed: self.speed,
            project: self.project,
            with_recipe: self.with_recipe && !self.project,
            print: self.print,
        }
    }

    fn settings(&self) -> ApiResult<codec::EncodeSettings> {
        if self.quality.is_some_and(|q| !(1..=100).contains(&q)) {
            return Err(ApiError::bad("quality must be 1 to 100"));
        }
        if self.speed.is_some_and(|q| !(1..=10).contains(&q)) {
            return Err(ApiError::bad("speed must be 1 to 10"));
        }
        Ok(codec::EncodeSettings {
            quality: self.quality,
            lossless: self.lossless,
            speed: self.speed,
        })
    }
}

/// File name for a download: `photo.jpg` -> `photo-glitch.tif`.
/// The download name for an export of `doc`. A picture made from a
/// project takes the project's name (see [`project_output`]); everything
/// else gets the photo's `-glitch` name.
fn download_name(doc: &Doc, project: bool, ext: &str) -> String {
    match &doc.project {
        Some(p) if !project => {
            let stem = std::path::Path::new(p)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            format!("{stem}.{ext}")
        }
        _ => export_name(&doc.name, ext),
    }
}

fn export_name(doc_name: &str, ext: &str) -> String {
    let stem = std::path::Path::new(doc_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{}-glitch.{ext}", base_stem(&stem))
}

/// What an export writes: the picture, or a project holding the original,
/// the recipe and a preview of the same render. With a job, it reports
/// its progress there and stops when the job is cancelled (D-85).
fn output_bytes(
    doc: &Doc,
    recipe: &Recipe,
    files: &[(String, Arc<Vec<u8>>)],
    req: &ExportRequest,
    settings: &codec::EncodeSettings,
    job: Option<&Job>,
) -> ApiResult<Vec<u8>> {
    let started = Instant::now();
    let bytes = make_output(doc, recipe, files, req, settings, job)?;
    let (w, h) = (doc.image.raster.width, doc.image.raster.height);
    tracing::info!(
        name = doc.name,
        size = %format_args!("{w}x{h}"),
        jams = recipe.steps.len(),
        kind = req.ext(),
        bytes = bytes.len(),
        ms = started.elapsed().as_millis() as u64,
        "exported"
    );
    Ok(bytes)
}

/// [`output_bytes`]'s work.
fn make_output(
    doc: &Doc,
    recipe: &Recipe,
    files: &[(String, Arc<Vec<u8>>)],
    req: &ExportRequest,
    settings: &codec::EncodeSettings,
    job: Option<&Job>,
) -> ApiResult<Vec<u8>> {
    let cancel = || job.is_some_and(|j| j.cancelled());
    let sized = match req.print {
        Some(p) if !req.project => Some(recipe.printed(p)?),
        _ => None,
    };
    let recipe = sized.as_ref().unwrap_or(recipe);
    // Never a different picture: an export waits until every jam's
    // picture is here.
    if let Some(m) = recipe.missing_message() {
        return Err(ApiError::bad(m));
    }
    // A raw left as it is, as DNG, is a conversion of its sensor data: no
    // render (D-98, as photoRx's D-63).
    let dng = !req.project && req.format == crate::render::Format::Dng;
    if dng && doc.image.format.is_raw() && raw::leaves_as_is(recipe) {
        if let Some(j) = job {
            j.encoding();
        }
        return Ok(raw::raw_dng(&doc.file, &doc.name, req.location)?);
    }
    let progress = |done: usize, total: usize| {
        if let Some(j) = job {
            j.rendered(done, total);
        }
    };
    let bent = doc.render_full_with(recipe, &cancel, &progress)?;
    if let Some(j) = job {
        j.encoding();
    }
    let full = (doc.image.raster.width, doc.image.raster.height);
    // At the setlist's depth: TIFF and PNG keep 16 bits (D-97).
    let picture = match bent.as_ref() {
        Picture::Eight(r) => Picture::Eight(recipe.finish(r.clone(), full)),
        Picture::Sixteen(r) => Picture::Sixteen(recipe.finish(r.clone(), full)),
    };
    let bytes = if req.project {
        let preview = project::preview(&picture.to_8(), doc.image.icc.as_deref())?;
        let project = Project::with_location(
            recipe.clone(),
            &doc.name,
            &doc.file,
            Some(preview),
            req.location,
        )?
        // The setlist's pictures go inside, as files, and its sounds.
        .with_pictures(
            files
                .iter()
                .filter(|(id, _)| recipe.pictures.contains_key(id))
                .map(|(id, b)| (id.clone(), b.as_ref().clone())),
            req.location,
        )?
        .with_sounds(
            files
                .iter()
                .filter(|(id, _)| recipe.sounds.contains_key(id))
                .map(|(id, b)| (id.clone(), b.as_ref().clone())),
        )?;
        // The smushed picture's PNG, as the server keeps it (without it,
        // the project encodes the picture itself).
        let png = recipe
            .smush
            .as_ref()
            .and_then(|s| files.iter().find(|(id, _)| *id == s.picture));
        let project = match png {
            Some((_, png)) => project.with_smushed(png.as_ref().clone()),
            None => project,
        };
        project.to_bytes()?
    } else if dng {
        // The finished picture, with the photo's camera metadata; the
        // location only when asked (D-98, D-109).
        raw::linear_dng(
            &picture,
            doc.image.icc.as_deref(),
            Some(&doc.file),
            req.location,
        )?
    } else {
        // The camera info goes in, the location only when asked (D-109).
        let format = req.format.into();
        let encoded = picture.encode_with(format, doc.image.icc.as_deref(), settings)?;
        glitchrx_core::exif::carry(encoded, format, &doc.file, req.location)
    };
    // A paper says how large it prints (a project keeps it in its setlist).
    let bytes = match recipe.dpi(full.0, full.1) {
        Some(dpi) if !req.project => glitchrx_core::dpi::set(bytes, req.format.into(), dpi),
        _ => bytes,
    };
    // An encode cannot be stopped part way (AVIF's encoder has no way to):
    // one cancelled while it ran is thrown away here, unwritten.
    if cancel() {
        return Err(Error::Cancelled.into());
    }
    Ok(bytes)
}

/// `Content-Disposition` for a download named `name`. RFC 6266: an ASCII
/// fallback plus the exact UTF-8 name.
fn attachment(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{}",
        percent_encode(name)
    )
}

#[derive(Serialize)]
struct Link {
    /// Fetch this (a plain GET) to download the file.
    url: String,
    name: String,
}

/// Hold a finished file behind a download link.
fn link_to(st: &AppState, name: String, mime: String, bytes: Vec<u8>) -> Link {
    let id = st.downloads.put(name.clone(), mime, bytes);
    Link {
        url: format!("{DOWNLOAD_PREFIX}{id}/{}", percent_encode(&name)),
        name,
    }
}

/// Full-resolution export as a download. Runs the recipe on the full image
/// with [`Recipe::apply`], the same call the CLI makes. With `link`, the
/// answer is a download link (JSON) rather than the file.
async fn export(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<ExportRequest>,
) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let files = st.project_files(&recipe);
    let doc = developed(&st, doc, &recipe).await?;
    let settings = req.settings()?;
    let name = match &req.file_name {
        Some(n) => file_name(n, req.ext())?,
        None => download_name(&doc, req.project, req.ext()),
    };
    let job = req.track(&st)?;
    blocking(move || {
        let bytes = output_bytes(&doc, &recipe, &files, &req, &settings, job.as_deref())?;
        doc.remember_export(std::path::Path::new(&name));
        if req.link {
            let link = link_to(&st, name, req.mime().to_string(), bytes);
            return Ok(Json(link).into_response());
        }
        Ok((
            [
                (header::CONTENT_TYPE, req.mime().to_string()),
                (header::CONTENT_DISPOSITION, attachment(&name)),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            bytes,
        )
            .into_response())
    })
    .await
}

/// How far an export has got (D-85). Not found: it has not started yet,
/// or has ended (its own request then answers).
async fn export_progress(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<Json<jobs::Progress>> {
    st.exports
        .progress(&id)
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "no export under way by that id"))
}

/// Stop an export (D-85). Nothing it would have written is written.
async fn export_cancel(State(st): State<Shared>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    if !jobs::valid_id(&id) {
        return Err(ApiError::bad("an export id is letters, digits, - and _"));
    }
    st.exports.cancel(&id);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct StashQuery {
    name: String,
}

/// Small files made in the page (a recipe) get a download link too: the
/// body is the file, `?name=` its name, and its type is kept.
async fn stash_download(
    State(st): State<Shared>,
    Query(q): Query<StashQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Link>> {
    if body.len() > MAX_STASH {
        return Err(ApiError::bad("too large for a download link"));
    }
    let clean = sanitize_name(&q.name);
    if clean.is_empty() || clean.starts_with('.') || clean != q.name.trim() {
        return Err(ApiError::bad(
            "a file name, without folders, not starting with a dot",
        ));
    }
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    Ok(Json(link_to(&st, clean, mime, body.to_vec())))
}

/// Fetch a download link. Needs no token: the id is the secret.
async fn fetch_download(
    State(st): State<Shared>,
    Path((id, _name)): Path<(String, String)>,
) -> ApiResult<Response> {
    let Some(file) = st.downloads.get(&id) else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "this download link has expired; export again",
        ));
    };
    Ok((
        [
            (header::CONTENT_TYPE, file.mime),
            (header::CONTENT_DISPOSITION, attachment(&file.name)),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        file.bytes.as_ref().clone(),
    )
        .into_response())
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[derive(Serialize)]
struct Saved {
    /// Root-relative paths of the files written.
    saved: Vec<String>,
}

/// Save next to the original on the server (photos opened from `--root`
/// only), with the CLI's automatic naming. Never overwrites, never touches
/// the original.
async fn save(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<ExportRequest>,
) -> ApiResult<Response> {
    let root = root(&st)?;
    let doc = find(&st, &id)?;
    let Some(source) = doc.source.clone() else {
        return Err(ApiError::bad(
            "this photo was uploaded from the browser; use download instead",
        ));
    };
    let recipe = st.recipe(&req.recipe)?;
    let files = st.project_files(&recipe);
    let doc = developed(&st, doc, &recipe).await?;
    let settings = req.settings()?;
    if req.replace && (!req.project || doc.project.is_none()) {
        return Err(ApiError::bad(
            "only a project can be saved over the one it was opened from",
        ));
    }
    let with_recipe = req.with_recipe && !req.project;
    // A name typed in the sheet is checked now, before the long render:
    // taken, it is a question for the GUI unless the answer came with it
    // (D-93). Without one, a picture from a project is named after the
    // project, and anything else takes the next free -glitch name.
    let dest = match req.file_name.as_deref() {
        Some(n) if !req.replace => {
            let dir = source.parent().unwrap_or(std::path::Path::new("."));
            let out = dir.join(file_name(n, req.ext())?);
            match destination(&source, out, &req, with_recipe) {
                Ok(d) => Some(d),
                Err(c) => return Ok(taken_answer(&c, &|p| browse::relative(&root, p))),
            }
        }
        _ => None,
    };
    if req.check {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let job = req.track(&st)?;
    blocking(move || {
        let bytes = output_bytes(&doc, &recipe, &files, &req, &settings, job.as_deref())?;
        let shown = |p: &std::path::Path| browse::relative(&root, p);
        if req.replace {
            // Over the project itself (D-63); the GUI asked first.
            write_project(&source, &source, &bytes, true)
                .map_err(|e| ApiError::new(StatusCode::CONFLICT, e.to_string()))?;
            doc.remember_save(req.saved_to(source.clone(), folder_in_root(&root, &source)));
            return Ok(Json(Saved {
                saved: vec![shown(&source)],
            })
            .into_response());
        }
        let dest = match dest {
            Some(d) => d,
            None if doc.project.is_some() && !req.project => {
                Dest::New(project_output(&source, req.ext()))
            }
            None => Dest::New(
                auto_output(&source, req.ext()).map_err(|e| ApiError::internal(e.to_string()))?,
            ),
        };
        let setlist = with_recipe.then(|| recipe.unsmushed().to_toml());
        let paths = match write_save(
            &source,
            dest,
            &bytes,
            setlist.as_deref().map(str::as_bytes),
            req.project,
        ) {
            Ok(p) => p,
            Err(Refused::Taken(c)) => return Ok(taken_answer(&c, &shown)),
            Err(Refused::Failed(e)) => return Err(e),
        };
        doc.remember_save(req.saved_to(paths[0].clone(), folder_in_root(&root, &paths[0])));
        Ok(Json(Saved {
            saved: paths.iter().map(|p| shown(p)).collect(),
        })
        .into_response())
    })
    .await
}

/// The folder holding `file`, as the GUI shows a place under the root:
/// the root's own name, then the path inside it.
fn folder_in_root(root: &std::path::Path, file: &std::path::Path) -> String {
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.display().to_string());
    let rel = file
        .parent()
        .map(|d| browse::relative(root, d))
        .unwrap_or_default();
    if rel.is_empty() {
        name
    } else {
        format!("{name}/{rel}")
    }
}

#[derive(Serialize)]
struct LastSaveDto {
    /// The file's name, as on disk.
    file: String,
    /// Its folder, as shown.
    folder: String,
    format: Format,
    project: bool,
}

/// Where this photo was last saved on the server, for Save over (D-96);
/// null when it has not been, or only downloaded.
async fn last_save(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<Json<Option<LastSaveDto>>> {
    let doc = find(&st, &id)?;
    Ok(Json(doc.last_save().map(|l| {
        LastSaveDto {
            file: l
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folder: l.folder,
            format: l.format,
            project: l.project,
        }
    })))
}

#[derive(Deserialize)]
struct SaveOverRequest {
    recipe: RecipeDto,
    #[serde(default)]
    job: Option<String>,
    /// The Export sheet's Include location, as for every export (D-109):
    /// Save over follows the switch as it is now, not as it was.
    #[serde(default)]
    location: bool,
}

/// Save over the file this photo was last saved to (D-96): the same path,
/// format and settings, with the setlist beside it if it had one, and
/// without asking (the button names the file). The jams are the page's
/// current ones. Never the original: the write refuses the input file, as
/// every save does.
async fn save_over(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Json(body): Json<SaveOverRequest>,
) -> ApiResult<Json<Saved>> {
    let doc = find(&st, &id)?;
    let Some(last) = doc.last_save() else {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "nothing has been saved from this photo yet; save it first",
        ));
    };
    let req = ExportRequest {
        recipe: body.recipe,
        format: last.format,
        path: None,
        quality: last.quality,
        lossless: last.lossless,
        speed: last.speed,
        with_recipe: last.with_recipe,
        project: last.project,
        replace: false,
        taken: Some(Taken::Replace),
        check: false,
        file_name: None,
        link: false,
        job: body.job,
        location: body.location,
        print: last.print,
    };
    let recipe = st.recipe(&req.recipe)?;
    let files = st.project_files(&recipe);
    let doc = developed(&st, doc, &recipe).await?;
    let settings = req.settings()?;
    let job = req.track(&st)?;
    let source = doc.source.clone().unwrap_or_default();
    blocking(move || {
        let bytes = output_bytes(&doc, &recipe, &files, &req, &settings, job.as_deref())?;
        let setlist = last.with_recipe.then(|| recipe.unsmushed().to_toml());
        let paths = write_save(
            &source,
            Dest::Replace(last.path.clone()),
            &bytes,
            setlist.as_deref().map(str::as_bytes),
            last.project,
        )
        .map_err(|r| match r {
            Refused::Failed(e) => e,
            Refused::Taken(c) => ApiError::new(
                StatusCode::CONFLICT,
                format!("{} can't be replaced", c.file.display()),
            ),
        })?;
        let saved = paths
            .iter()
            .map(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                format!("{}/{name}", last.folder)
            })
            .collect();
        doc.remember_save(last);
        Ok(Json(Saved { saved }))
    })
    .await
}

// ---------------------------------------------------------------------------
// Desktop app: files and folders the window chose (D-106)
//
// The window opens the system's dialogs itself, through the app (Tauri's
// dialog plugin), and sends what was chosen here. So the same server works
// inside the app and as Keep running's service, which has no window of its
// own. Before 0.9.0 the server opened the dialogs (D-35, D-101).

/// For the desktop app's own window only (D-101): a phone or browser using
/// the same server (Open to other devices) may not open or write files
/// outside its places, or change the server's switches.
fn window_only(st: &AppState, headers: &HeaderMap) -> ApiResult<()> {
    if st.from_app(headers) {
        Ok(())
    } else {
        Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only the glitchRx app's own window can do this",
        ))
    }
}

/// Where dialogs start when there is no original to start next to.
fn pictures_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let pictures = home.join("Pictures");
    Some(if pictures.is_dir() { pictures } else { home })
}

#[derive(Deserialize)]
struct PathRequest {
    /// In full, as the system's dialog gave it.
    path: String,
}

/// A full path from the window: absolute, or refused.
fn chosen_path(path: &str) -> ApiResult<PathBuf> {
    let p = PathBuf::from(path);
    if p.is_absolute() {
        Ok(p)
    } else {
        Err(ApiError::bad("not a full path"))
    }
}

/// Open the photo or project at `path`, chosen in the system's Open
/// dialog, or the file the app was started with (a double click on a
/// `.glrx`). Unlike `/docs/open`, the path is not confined to `--root`:
/// the person chose it on their own computer.
async fn desktop_open(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<PathRequest>,
) -> ApiResult<Response> {
    window_only(&st, &headers)?;
    let path = chosen_path(&req.path)?;
    let st2 = st.clone();
    blocking(move || {
        let bytes =
            std::fs::read(&path).map_err(|e| ApiError::bad(format!("{}: {e}", path.display())))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Json(open_doc(&st2, name, Some(path), &bytes)?).into_response())
    })
    .await
}

#[derive(Serialize)]
struct FolderChosen {
    /// The folder chosen, as the browser has it (relative to home, or in
    /// full).
    path: String,
}

/// A folder chosen in the system's folder dialog (D-101), which goes
/// anywhere, as the browser has folders: for the library, export and
/// Downloads folders, and the folders other devices may browse.
async fn desktop_folder(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<PathRequest>,
) -> ApiResult<Json<FolderChosen>> {
    window_only(&st, &headers)?;
    let store = settings(&st)?;
    let dir = chosen_path(&req.path)?
        .canonicalize()
        .ok()
        .filter(|p| p.is_dir())
        .ok_or_else(|| ApiError::bad("not a folder"))?;
    Ok(Json(FolderChosen {
        path: store.wire(&dir),
    }))
}

#[derive(Deserialize)]
struct DownloadsRequest {
    /// A folder from the folder dialog; null: the system's again.
    folder: Option<String>,
}

/// Choose the desktop app's Downloads folder (D-102).
async fn desktop_downloads(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<DownloadsRequest>,
) -> ApiResult<Json<SettingsDto>> {
    window_only(&st, &headers)?;
    let store = settings(&st)?;
    let downloads = req
        .folder
        .as_deref()
        .map(|f| store.folder(f, true))
        .transpose()
        .map_err(|_| ApiError::bad("not a folder"))?;
    store
        .set(Settings {
            downloads,
            ..store.get()
        })
        .map_err(|e| ApiError::internal(format!("could not save the settings: {e}")))?;
    Ok(Json(settings_dto(&st, store, &headers)))
}

#[derive(Deserialize)]
struct SaveDownload {
    /// The link's url, as the page has it (`/api/downloads/ID/NAME`).
    url: String,
}

#[derive(Serialize)]
struct SavedFile {
    path: String,
    /// Its folder, as a person reads it.
    dir: String,
    name: String,
}

/// The desktop app's download (D-102, from photoRx's D-74): the web view
/// has no download bar, so the file behind a link is saved into the
/// Downloads folder under a free name, never replacing one.
async fn save_download(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<SaveDownload>,
) -> ApiResult<Json<SavedFile>> {
    window_only(&st, &headers)?;
    let store = settings(&st)?;
    let id = req
        .url
        .strip_prefix(DOWNLOAD_PREFIX)
        .and_then(|rest| rest.split('/').next())
        .ok_or_else(|| ApiError::bad("not a download link"))?;
    let file = st
        .downloads
        .get(id)
        .ok_or_else(|| ApiError::bad("the download has expired; export it again"))?;
    let dir = store.downloads();
    let chosen = store.get().downloads.is_some();
    let places = store.places();
    let st2 = st.clone();
    blocking(move || {
        // The system's folder may not exist yet; a chosen one must.
        if !chosen {
            std::fs::create_dir_all(&dir)
                .map_err(|e| ApiError::internal(format!("cannot make {}: {e}", dir.display())))?;
        }
        // The link's name, kept to one plain file name.
        let name = Some(sanitize_name(&file.name))
            .filter(|n| !n.is_empty() && !n.starts_with('.'))
            .unwrap_or_else(|| "download".into());
        // Two saves at once could pick the same free name: the one that
        // loses the race (AlreadyExists) tries the next.
        let mut n = 0;
        let path = loop {
            let path = dir.join(numbered(&name, n));
            n += 1;
            let made = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut f| std::io::Write::write_all(&mut f, &file.bytes));
            match made {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => continue,
                Err(e) => {
                    return Err(ApiError::internal(format!(
                        "cannot save into {}: {e}",
                        dir.display()
                    )));
                }
            }
        };
        {
            let mut saved = st2.saved.hold();
            saved.push(path.clone());
            let over = saved.len().saturating_sub(64);
            saved.drain(..over);
        }
        Ok(Json(SavedFile {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            dir: path.parent().map(|d| places.shown(d)).unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
        }))
    })
    .await
}

#[derive(Deserialize)]
struct Reveal {
    path: String,
}

/// Show in folder (D-102, photoRx's D-74): the file manager on a file the
/// desktop app just saved, with the file selected where the file manager
/// can (freedesktop's `FileManager1.ShowItems`, which Dolphin, Nautilus
/// and Nemo answer), else the folder. Only files saved this session.
async fn reveal(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<Reveal>,
) -> ApiResult<Response> {
    window_only(&st, &headers)?;
    let path = PathBuf::from(&req.path);
    if !st.saved.hold().contains(&path) {
        return Err(ApiError::bad("only a file glitchRx just saved"));
    }
    blocking(move || {
        use std::process::{Command, Stdio};
        // A Mac's Finder selects the file itself (`open -R`).
        if cfg!(target_os = "macos") {
            let _ = Command::new("open")
                .arg("-R")
                .arg(&path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let uri = format!("file://{}", percent_encode_path(&path));
        let shown = Command::new("dbus-send")
            .args([
                "--session",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("array:string:{uri}"),
                "string:",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !shown && let Some(dir) = path.parent() {
            let _ = Command::new("xdg-open")
                .arg(dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        Ok(StatusCode::NO_CONTENT.into_response())
    })
    .await
}

/// `name` with `-n` before its extension (none for 0), keeping a recipe's
/// two-part one whole: `a.setlist.toml` becomes `a-1.setlist.toml`.
fn numbered(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_owned();
    }
    let split = name
        .strip_suffix(".setlist.toml")
        .map(|stem| (stem, ".setlist.toml"))
        .or_else(|| name.rfind('.').filter(|&i| i > 0).map(|i| name.split_at(i)))
        .unwrap_or((name, ""));
    format!("{}-{n}{}", split.0, split.1)
}

/// A path as a `file://` URI's path: each byte outside the unreserved set
/// and `/` written as `%XX`.
fn percent_encode_path(p: &std::path::Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::new();
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[derive(Serialize)]
struct SavedAs {
    /// Full paths of the files written.
    saved: Vec<String>,
    /// Files not written, with the reason (a recipe file that exists).
    skipped: Vec<String>,
}

/// Where the system's Save dialog starts, and the name it suggests: the
/// next free `-glitch` name next to the original (or the name it was last
/// exported under, D-93), else in Pictures.
fn save_as_start(doc: &Doc, project: bool, ext: &str) -> (Option<PathBuf>, String) {
    match &doc.source {
        Some(src) => {
            let next = if doc.project.is_some() && !project {
                Some(project_output(src, ext))
            } else {
                auto_output(src, ext).ok()
            };
            let suggested = doc
                .export_name()
                .map(|n| format!("{n}.{ext}"))
                .or_else(|| {
                    next.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                })
                .unwrap_or_else(|| download_name(doc, project, ext));
            (src.parent().map(|p| p.to_path_buf()), suggested)
        }
        None => (
            pictures_dir(),
            doc.export_name()
                .map(|n| format!("{n}.{ext}"))
                .unwrap_or_else(|| download_name(doc, project, ext)),
        ),
    }
}

#[derive(Serialize)]
struct SaveAsStart {
    /// The folder, in full, if there is one to start in.
    dir: Option<String>,
    name: String,
}

/// Where the window's Save dialog should start (D-106), for Save As in
/// the desktop app.
async fn save_as_where(
    State(st): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SuggestRequest>,
) -> ApiResult<Json<SaveAsStart>> {
    window_only(&st, &headers)?;
    let doc = find(&st, &id)?;
    let ext = if req.project {
        project::EXTENSION
    } else {
        codec::Format::from(req.format).extension()
    };
    let (dir, name) = save_as_start(&doc, req.project, ext);
    Ok(Json(SaveAsStart {
        dir: dir.map(|d| d.to_string_lossy().into_owned()),
        name,
    }))
}

/// Save As in the desktop app: render and write to `path`, which the
/// person chose in the system's Save dialog (D-106). Replacing a file is
/// allowed only because that dialog asked first; the original is never
/// written. The recipe, if wanted, goes beside the image and is never
/// replaced, since the dialog asked about the image only.
async fn save_as(
    State(st): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ExportRequest>,
) -> ApiResult<Response> {
    window_only(&st, &headers)?;
    let out = chosen_path(
        req.path
            .as_deref()
            .ok_or_else(|| ApiError::bad("no path chosen"))?,
    )?;
    let doc = find(&st, &id)?;
    let recipe = st.recipe(&req.recipe)?;
    let files = st.project_files(&recipe);
    let doc = developed(&st, doc, &recipe).await?;
    let settings = req.settings()?;
    let job = req.track(&st)?;
    blocking(move || {
        // An uploaded photo has no file on disk; an empty path matches
        // nothing, so only the "never the input" check is skipped.
        let source = doc.source.clone().unwrap_or_default();
        let bytes = output_bytes(&doc, &recipe, &files, &req, &settings, job.as_deref())?;
        // The dialog asked before replacing; a project may even replace
        // the one it came from (D-63), a photo never.
        let written = if req.project {
            write_project(&source, &out, &bytes, true)
        } else {
            write_output(&source, &out, &bytes, true)
        };
        written.map_err(|e| ApiError::new(StatusCode::CONFLICT, e.to_string()))?;
        let folder = out
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        doc.remember_save(req.saved_to(out.clone(), folder));
        let mut saved = vec![out.display().to_string()];
        let mut skipped = Vec::new();
        if req.with_recipe && !req.project {
            let rpath = out.with_extension("setlist.toml");
            match write_output(
                &source,
                &rpath,
                recipe.unsmushed().to_toml().as_bytes(),
                false,
            ) {
                Ok(()) => saved.push(rpath.display().to_string()),
                Err(e) => skipped.push(e.to_string()),
            }
        }
        Ok(Json(SavedAs { saved, skipped }).into_response())
    })
    .await
}

// ---------------------------------------------------------------------------
// Desktop app: the server's own switches (D-106, photoRx's D-83)

/// Answer, then start again with what changed. Without a way to (a plain
/// `glitchrx serve`), the change waits for the next start.
fn restart_soon(st: &AppState, why: &str) -> bool {
    let Some(restart) = st.restart.clone() else {
        tracing::info!("{why}; applies at the next start");
        return false;
    };
    tracing::info!("{why}; starting again");
    tokio::spawn(async move {
        // Let the answer leave first.
        tokio::time::sleep(Duration::from_millis(300)).await;
        restart();
    });
    true
}

#[derive(Deserialize)]
struct SetOpen {
    open: bool,
}

/// Settings' Open to other devices: listen on the network, or on this
/// computer only. Saved, then the server starts again on the same port.
async fn set_other_devices(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<SetOpen>,
) -> ApiResult<Json<serde_json::Value>> {
    window_only(&st, &headers)?;
    let store = settings(&st)?;
    store
        .set(Settings {
            open_to_other_devices: req.open,
            ..store.get()
        })
        .map_err(|e| ApiError::internal(format!("could not save the settings: {e}")))?;
    let restarting = req.open != st.open
        && restart_soon(
            &st,
            if req.open {
                "open to other devices"
            } else {
                "this computer only"
            },
        );
    Ok(Json(serde_json::json!({ "restarting": restarting })))
}

/// A new token: every other device signs in again. The window gets it in
/// the answer, to sign itself back in after the restart.
async fn new_token(
    State(st): State<Shared>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    window_only(&st, &headers)?;
    let (Some(file), Some(_)) = (&st.token_file, &st.restart) else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "this server's token is not kept in a file",
        ));
    };
    let token = crate::serving::write_secret(file)
        .map_err(|e| ApiError::internal(format!("could not write the token: {e}")))?;
    restart_soon(&st, "a new token");
    Ok(Json(serde_json::json!({ "token": token })))
}

#[derive(Deserialize)]
struct QrQuery {
    address: String,
}

/// A QR code of the address that signs a phone in (`?token=`), as SVG,
/// for one of this computer's addresses.
async fn address_qr(
    State(st): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<QrQuery>,
) -> ApiResult<Response> {
    window_only(&st, &headers)?;
    if !serving_view(&st).addresses.contains(&q.address) {
        return Err(ApiError::bad("not one of this computer's addresses"));
    }
    let mut url = format!("http://{}:{}/", q.address, st.port);
    if let Some(t) = &st.token {
        url.push_str(&format!("?token={t}"));
    }
    let svg = crate::serving::qr_svg(&url).map_err(ApiError::internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        svg,
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Settings (SPEC 4c): the library and export folders, and Save As into a
// folder. Folders travel as paths relative to the home directory.

fn settings(st: &AppState) -> ApiResult<&SettingsStore> {
    st.settings
        .as_ref()
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "settings are off on this server"))
}

#[derive(Serialize, Deserialize)]
struct SettingsDto {
    /// Relative to home ("" is home itself); null when not chosen.
    library: Option<String>,
    export: Option<String>,
    /// What Export saves as; null until chosen. Set by `put_save_format`.
    #[serde(default, skip_deserializing)]
    save_format: Option<SaveFormat>,
    /// When `--root` decides what Open browses: its name, for display.
    #[serde(default, skip_deserializing)]
    fixed_root: Option<String>,
    /// The desktop app's window only: the folders beyond home other
    /// devices may browse (D-101), in full.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    browse: Option<Vec<String>>,
    /// The desktop app's window only: where downloads are saved (D-102).
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    downloads: Option<DownloadsView>,
    /// The desktop app's window only: how other devices reach this server
    /// (D-106).
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    serving: Option<ServingView>,
}

#[derive(Serialize, Deserialize)]
struct ServingView {
    /// Listening on the network (Open to other devices).
    open: bool,
    port: u16,
    /// This computer's addresses other devices can use (LAN, VPN), IPv4,
    /// the LAN's first; empty while not open.
    addresses: Vec<String>,
    /// The token, for the window to show and copy (it is the person at
    /// this computer asking).
    token: Option<String>,
}

fn serving_view(st: &AppState) -> ServingView {
    ServingView {
        open: st.open,
        port: st.port,
        addresses: if st.open {
            crate::serving::reachable_addresses()
        } else {
            Vec::new()
        },
        token: st.token.clone(),
    }
}

#[derive(Serialize, Deserialize)]
struct DownloadsView {
    /// The folder, as the browser has folders.
    dir: String,
    /// The system's Downloads folder, not one chosen.
    default: bool,
}

fn settings_dto(st: &AppState, store: &SettingsStore, headers: &HeaderMap) -> SettingsDto {
    let v = store.get();
    SettingsDto {
        library: v.library.as_deref().map(|p| store.wire(p)),
        export: v.export.as_deref().map(|p| store.wire(p)),
        save_format: v.save_format,
        fixed_root: st
            .root_fixed
            .then(|| st.current_root().map(|r| r.display().to_string()))
            .flatten(),
        browse: st.from_app(headers).then(|| {
            v.browse
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        }),
        downloads: st.from_app(headers).then(|| DownloadsView {
            dir: store.wire(&store.downloads()),
            default: v.downloads.is_none(),
        }),
        serving: st.from_app(headers).then(|| serving_view(st)),
    }
}

async fn get_settings(
    State(st): State<Shared>,
    headers: HeaderMap,
) -> ApiResult<Json<SettingsDto>> {
    Ok(Json(settings_dto(&st, settings(&st)?, &headers)))
}

#[derive(Deserialize)]
struct SaveFormatRequest {
    /// Null for not chosen.
    save_format: Option<SaveFormat>,
}

/// Set what Export saves as, alone: a page that sets it from the Export sheet
/// has nothing to say about the folders.
async fn put_save_format(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<SaveFormatRequest>,
) -> ApiResult<Json<SettingsDto>> {
    let store = settings(&st)?;
    store
        .set(Settings {
            save_format: req.save_format,
            ..store.get()
        })
        .map_err(|e| ApiError::internal(format!("could not save the settings: {e}")))?;
    Ok(Json(settings_dto(&st, store, &headers)))
}

#[derive(Deserialize)]
struct PlacesRequest {
    /// In full.
    folders: Vec<String>,
}

/// Set the folders beyond home that the folder picker may open (config's
/// `browse`, D-101). Only from the desktop app's own window: a page with
/// the token alone may not widen its own reach.
async fn put_places(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<PlacesRequest>,
) -> ApiResult<Json<SettingsDto>> {
    if !st.from_app(&headers) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only the desktop app, or config.toml on the server, can change this",
        ));
    }
    let store = settings(&st)?;
    let mut browse: Vec<PathBuf> = Vec::new();
    for f in &req.folders {
        let p = store
            .folder(f, true)
            .map_err(|_| ApiError::bad(format!("{f}: not a folder")))?;
        // The whole disk is not a place.
        if p.parent().is_none() {
            return Err(ApiError::bad("not the whole disk"));
        }
        if !browse.contains(&p) {
            browse.push(p);
        }
    }
    store
        .set(Settings {
            browse,
            ..store.get()
        })
        .map_err(|e| ApiError::internal(format!("could not save the settings: {e}")))?;
    Ok(Json(settings_dto(&st, store, &headers)))
}

/// Choose the folders. Each must exist inside home; the file is written
/// and, unless `--root` is fixed, Open browses the new library at once.
async fn put_settings(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<SettingsDto>,
) -> ApiResult<Json<SettingsDto>> {
    let store = settings(&st)?;
    let anywhere = st.from_app(&headers);
    let current = store.get();
    // A folder already chosen may stay, even outside the places (the
    // desktop app may have chosen it); a new one must be allowed here.
    let pick = |rel: &Option<String>, now: &Option<PathBuf>| -> ApiResult<Option<PathBuf>> {
        rel.as_deref()
            .map(|r| {
                if let Some(p) = now.as_ref().filter(|p| store.wire(p) == r) {
                    return Ok(p.clone());
                }
                store
                    .folder(r, anywhere)
                    .map_err(|_| ApiError::bad(format!("{r}: not a folder this server may open")))
            })
            .transpose()
    };
    let values = Settings {
        library: pick(&req.library, &current.library)?,
        export: pick(&req.export, &current.export)?,
        downloads: current.downloads.clone(),
        ..current.clone()
    };
    store
        .set(values.clone())
        .map_err(|e| ApiError::internal(format!("could not save the settings: {e}")))?;
    if !st.root_fixed {
        st.set_root(values.library);
    }
    Ok(Json(settings_dto(&st, store, &headers)))
}

/// The folders inside a folder in a place (home, or one in config's
/// `browse`, D-101), for picking the library and export folders. Folders
/// only; hidden ones are left out.
async fn folders(
    State(st): State<Shared>,
    Query(q): Query<PathQuery>,
) -> ApiResult<Json<browse::FolderListing>> {
    let places = settings(&st)?.places();
    blocking(move || Ok(Json(places.list(&q.path)?))).await
}

#[derive(Deserialize)]
struct NewFolderRequest {
    /// The folder to make it in: relative to home ("" is home itself), or
    /// in full in another place.
    path: String,
    /// The new folder's name: one path component, not hidden.
    name: String,
}

/// Make a folder inside a folder under home (D-65), and list it, so the
/// browser can open it at once. Only ever one new, empty folder: a taken
/// name is refused (409) rather than reused, and nothing else changes.
async fn new_folder(
    State(st): State<Shared>,
    Json(req): Json<NewFolderRequest>,
) -> ApiResult<Json<browse::FolderListing>> {
    let places = settings(&st)?.places();
    // The same rule as a Save As file name: what was typed must already be
    // a single, plain name, so nothing is quietly changed or escaped.
    let name = req.name.trim();
    if sanitize_name(name) != name || name.is_empty() || name.starts_with('.') || name.len() > 200 {
        return Err(ApiError::bad(
            "a folder name, without slashes, not starting with a dot",
        ));
    }
    let name = name.to_owned();
    blocking(move || {
        // `resolve` canonicalizes, so `..` and symlinks leading out of
        // the places are refused before anything is made.
        let parent = places.resolve(&req.path)?;
        let dir = parent.join(&name);
        std::fs::create_dir(&dir).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                ApiError::new(StatusCode::CONFLICT, format!("{name} is already there"))
            }
            std::io::ErrorKind::PermissionDenied => ApiError::new(
                StatusCode::FORBIDDEN,
                format!(
                    "no permission to make a folder in {}",
                    places.shown(&parent)
                ),
            ),
            _ => ApiError::internal(format!("cannot make {name}: {e}")),
        })?;
        let wire = places.wire(&dir).ok_or(BrowseError::NotFound)?;
        Ok(Json(places.list(&wire)?))
    })
    .await
}

#[derive(Deserialize)]
struct SaveToRequest {
    #[serde(flatten)]
    export: ExportRequest,
    /// Relative to home.
    folder: String,
    /// The file name; the format's extension is added unless it is there.
    name: String,
}

/// A file name typed in the browser, made safe: one path component, no
/// hidden files, with the format's extension.
fn file_name(name: &str, ext: &str) -> ApiResult<String> {
    let clean = sanitize_name(name);
    if clean.is_empty() || clean.starts_with('.') || clean != name.trim() || clean.len() > 200 {
        return Err(ApiError::bad(
            "a file name, without folders, not starting with a dot",
        ));
    }
    // The extension itself, or another spelling of the same format (`.jpeg`).
    let has_ext = std::path::Path::new(&clean).extension().is_some_and(|e| {
        let e = e.to_string_lossy();
        e.eq_ignore_ascii_case(ext)
            || codec::Format::parse(&e).is_some_and(|f| codec::Format::parse(ext) == Some(f))
    });
    Ok(if has_ext {
        clean
    } else {
        format!("{clean}.{ext}")
    })
}

/// A save's name, taken: the file in the way (the picture, or the setlist
/// beside it), and whether Replace may be offered for it.
struct Clash {
    file: PathBuf,
    replaceable: bool,
}

/// Whether saving to `out` (with its setlist beside it, `with_recipe`)
/// would meet an existing file (D-93). Replace is never offered over the
/// open photo's own file (inputs are never written; a project is the one
/// exception, D-63), over a folder or anything else that is not a plain
/// file, or as a project over a file that is not one.
fn clash(
    source: &std::path::Path,
    out: &std::path::Path,
    with_recipe: bool,
    project: bool,
) -> Option<Clash> {
    use glitchrx_core::io::{is_project_file, same_file};
    let exists = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok();
    let setlist = out.with_extension("setlist.toml");
    let file = if exists(out) {
        out.to_path_buf()
    } else if with_recipe && exists(&setlist) {
        setlist.clone()
    } else {
        return None;
    };
    // A plain file (a symlink to one counts), or nothing there at all.
    let plain = |p: &std::path::Path| std::fs::metadata(p).map_or(!exists(p), |m| m.is_file());
    let own = same_file(source, out) && !(project && is_project_file(source));
    let wrong_kind = project && exists(out) && !is_project_file(out);
    let replaceable = !own && !wrong_kind && plain(out) && (!with_recipe || plain(&setlist));
    Some(Clash { file, replaceable })
}

/// The 409 that asks what to do about a taken name (D-93): `X-Taken`
/// marks it as a question rather than a failure, and the body names the
/// file in the way (`file`, exactly the file Replace would write over) and
/// whether Replace may be offered (`replaceable`). The page shows that
/// name as it is; it never builds one itself.
///
/// No `X-Replaceable` header: before D-93 it meant "a project of this
/// name, update it?", and a page loaded from an older build, still open in
/// a browser, read it that way for a taken picture and asked about a
/// `.glrx` that was really a `.jpg` (Phil, 2026-12-01). Without it, such a
/// page only shows "already exists".
fn taken_answer(clash: &Clash, shown: &dyn Fn(&std::path::Path) -> String) -> Response {
    let name = clash
        .file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let body = serde_json::json!({
        "error": format!("{} already exists", shown(&clash.file)),
        "file": name,
        "replaceable": clash.replaceable,
    });
    let mut res = (StatusCode::CONFLICT, Json(body)).into_response();
    res.headers_mut()
        .insert("x-taken", HeaderValue::from_static("1"));
    res
}

/// Where a save goes once its name has been checked (D-93).
enum Dest {
    /// Free when checked: written without replacing anything.
    New(PathBuf),
    /// Taken, and the user chose Replace.
    Replace(PathBuf),
    /// Taken, and the user chose Keep both: the next free `-N` name,
    /// found when writing.
    KeepBoth(PathBuf),
}

/// Decide where a save to `out` goes, or the clash to ask about.
fn destination(
    source: &std::path::Path,
    out: PathBuf,
    req: &ExportRequest,
    with_recipe: bool,
) -> Result<Dest, Clash> {
    match (clash(source, &out, with_recipe, req.project), req.taken) {
        (None, _) => Ok(Dest::New(out)),
        (Some(_), Some(Taken::KeepBoth)) => Ok(Dest::KeepBoth(out)),
        (Some(c), Some(Taken::Replace)) if c.replaceable => Ok(Dest::Replace(out)),
        (Some(c), _) => Err(c),
    }
}

/// Why a save was not written: a name taken since it was checked (asked
/// about again), or a failure.
enum Refused {
    Taken(Clash),
    Failed(ApiError),
}

/// Write a save: the picture or project, and the setlist beside it when
/// one is given. Returns the paths written. A file that appeared since the
/// name was checked is asked about again, never replaced.
fn write_save(
    source: &std::path::Path,
    dest: Dest,
    bytes: &[u8],
    setlist: Option<&[u8]>,
    project: bool,
) -> Result<Vec<PathBuf>, Refused> {
    let (out, force) = match dest {
        Dest::New(p) => (p, false),
        Dest::Replace(p) => (p, true),
        Dest::KeepBoth(p) => {
            let dir = p.parent().unwrap_or(std::path::Path::new("."));
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            (free_name(dir, &name, setlist.is_some()), false)
        }
    };
    let failed = |e: WriteError| match (&e, clash(source, &out, setlist.is_some(), project)) {
        (WriteError::Exists(_), Some(c)) => Refused::Taken(c),
        _ => Refused::Failed(ApiError::new(StatusCode::CONFLICT, e.to_string())),
    };
    if project {
        write_project(source, &out, bytes, force).map_err(failed)?;
    } else {
        write_output(source, &out, bytes, force).map_err(failed)?;
    }
    let mut paths = vec![out.clone()];
    if let Some(toml) = setlist {
        let rpath = out.with_extension("setlist.toml");
        write_output(source, &rpath, toml, force).map_err(failed)?;
        paths.push(rpath);
    }
    Ok(paths)
}

/// `name` in `dir`, or `stem-1.ext`, `stem-2.ext`, ... if it is taken. With
/// a recipe beside it, its `.setlist.toml` must be free too.
fn free_name(dir: &std::path::Path, name: &str, with_recipe: bool) -> PathBuf {
    let path = std::path::Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let taken = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok();
    (0..)
        .map(|n| {
            let s = if n == 0 {
                stem.to_string()
            } else {
                format!("{stem}-{n}")
            };
            dir.join(format!("{s}.{ext}"))
        })
        .find(|p| !(taken(p) || (with_recipe && taken(&p.with_extension("setlist.toml")))))
        .expect("an unbounded search finds a free name")
}

/// A folder to save into, from the browser: one in a place; the export
/// folder in Settings, wherever it is (whoever chose it could); or, from
/// the desktop app's own window, any folder (D-101).
fn save_folder(
    st: &AppState,
    store: &SettingsStore,
    headers: &HeaderMap,
    path: &str,
) -> ApiResult<PathBuf> {
    if let Some(p) = store.get().export.filter(|p| store.wire(p) == path) {
        return Ok(p);
    }
    store
        .folder(path, st.from_app(headers))
        .map_err(|_| ApiError::bad(format!("{path}: not a folder this server may open")))
}

/// Save As into a folder in a place, with a name chosen in the browser.
/// A taken name is asked about (D-93): the 409 offers Replace and Keep
/// both, or Keep both alone where Replace is never allowed (see
/// [`clash`]). The original is never written.
async fn save_to(
    State(st): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SaveToRequest>,
) -> ApiResult<Response> {
    let store = settings(&st)?;
    let places = store.places();
    let doc = find(&st, &id)?;
    let folder = save_folder(&st, store, &headers, &req.folder)?;
    let mut export = req.export;
    let out = folder.join(file_name(&req.name, export.ext())?);
    let recipe = st.recipe(&export.recipe)?;
    let files = st.project_files(&recipe);
    let doc = developed(&st, doc, &recipe).await?;
    let encode = export.settings()?;
    let with_recipe = export.with_recipe && !export.project;
    // Before D-93, `replace` was this request's word for Replace (for a
    // project only); it still means that.
    if export.replace {
        export.taken = Some(Taken::Replace);
    }
    let source = doc.source.clone().unwrap_or_default();
    let shown = move |p: &std::path::Path| places.shown(p);
    // Checked before the long render.
    let dest = match destination(&source, out, &export, with_recipe) {
        Ok(d) => d,
        Err(c) => return Ok(taken_answer(&c, &shown)),
    };
    if export.check {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let job = export.track(&st)?;
    blocking(move || {
        let bytes = output_bytes(&doc, &recipe, &files, &export, &encode, job.as_deref())?;
        let setlist = with_recipe.then(|| recipe.unsmushed().to_toml());
        let paths = match write_save(
            &source,
            dest,
            &bytes,
            setlist.as_deref().map(str::as_bytes),
            export.project,
        ) {
            Ok(p) => p,
            Err(Refused::Taken(c)) => return Ok(taken_answer(&c, &shown)),
            Err(Refused::Failed(e)) => return Err(e),
        };
        let folder = paths[0].parent().map(&shown).unwrap_or_default();
        doc.remember_save(export.saved_to(paths[0].clone(), folder));
        Ok(Json(Saved {
            saved: paths.iter().map(|p| shown(p)).collect(),
        })
        .into_response())
    })
    .await
}

#[derive(Deserialize)]
struct SuggestRequest {
    /// Relative to home. None: the name a download would get.
    #[serde(default)]
    folder: Option<String>,
    format: Format,
    /// A project file's name rather than a picture's.
    #[serde(default)]
    project: bool,
}

#[derive(Serialize)]
struct Suggested {
    /// The name to suggest, without the extension (see [`suggest_name`]).
    name: String,
}

/// The name Export suggests (D-93): the one the photo was last exported
/// under, or with none yet the download's (`NAME-glitch`, or a project's
/// own name for a picture made from it). Never the open photo's own file:
/// where that is the name in the folder, the next free `-N` instead.
async fn suggest_name(
    State(st): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SuggestRequest>,
) -> ApiResult<Json<Suggested>> {
    let doc = find(&st, &id)?;
    let ext = if req.project {
        project::EXTENSION
    } else {
        codec::Format::from(req.format).extension()
    };
    let name = doc
        .export_name()
        .map(|n| format!("{n}.{ext}"))
        .unwrap_or_else(|| download_name(&doc, req.project, ext));
    // The folder it would be saved in: the one asked about, or next to
    // the original.
    let dir = match &req.folder {
        Some(f) => Some(save_folder(&st, settings(&st)?, &headers, f)?),
        None => doc
            .source
            .as_deref()
            .and_then(|s| s.parent())
            .map(|d| d.to_path_buf()),
    };
    let name = match (&dir, &doc.source) {
        (Some(dir), Some(src)) if glitchrx_core::io::same_file(src, &dir.join(&name)) => {
            free_name(dir, &name, false)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(name)
        }
        _ => name,
    };
    let stem = std::path::Path::new(&name)
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Json(Suggested { name: stem }))
}

// ---------------------------------------------------------------------------
// Presets: the user's saved recipes (see `presets`).

fn presets(st: &Shared) -> ApiResult<&Presets> {
    st.presets.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "saved setlists are off on this server",
        )
    })
}

async fn list_presets(State(st): State<Shared>) -> ApiResult<Json<Vec<PresetInfo>>> {
    Ok(Json(presets(&st)?.list()?))
}

async fn get_preset(
    State(st): State<Shared>,
    Path(name): Path<String>,
) -> ApiResult<Json<RecipeDto>> {
    Ok(Json(RecipeDto::from_recipe(&presets(&st)?.get(&name)?)))
}

#[derive(Deserialize)]
struct PresetRequest {
    recipe: RecipeDto,
    /// Replace a preset of the same name (after the user said so).
    #[serde(default)]
    replace: bool,
}

/// Save a preset: 200 with its name, or 409 if the name is taken and
/// `replace` was not given.
async fn put_preset(
    State(st): State<Shared>,
    Path(name): Path<String>,
    Json(req): Json<PresetRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let recipe = req.recipe.to_recipe()?;
    if recipe.steps.is_empty() {
        return Err(ApiError::bad("a setlist needs at least one jam"));
    }
    let saved = presets(&st)?.put(&name, &recipe, req.replace)?;
    Ok(Json(serde_json::json!({ "name": saved })))
}

async fn delete_preset(
    State(st): State<Shared>,
    Path(name): Path<String>,
) -> ApiResult<StatusCode> {
    presets(&st)?.delete(&name)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Parse a recipe file into the GUI's JSON form.
async fn recipe_from_toml(body: String) -> ApiResult<Json<RecipeDto>> {
    let r = Recipe::from_toml(&body)?;
    Ok(Json(RecipeDto::from_recipe(&r)))
}

/// Write the GUI's recipe as a TOML file (validated first).
async fn recipe_to_toml(Json(dto): Json<RecipeDto>) -> ApiResult<Response> {
    let r = dto.to_recipe()?;
    Ok((
        [(header::CONTENT_TYPE, "application/toml; charset=utf-8")],
        // A setlist file cannot hold a smushed picture: the kept jams go
        // back on top (see `Recipe::unsmushed`).
        r.unsmushed().to_toml(),
    )
        .into_response())
}

#[derive(Deserialize)]
struct PathQuery {
    #[serde(default)]
    path: String,
}

async fn browse_dir(
    State(st): State<Shared>,
    Query(q): Query<PathQuery>,
) -> ApiResult<Json<browse::Listing>> {
    let root = root(&st)?;
    blocking(move || Ok(Json(browse::list(&root, &q.path)?))).await
}

#[derive(Deserialize)]
struct ThumbQuery {
    #[serde(default)]
    path: String,
    /// The file's modification time as the listing gave it (`Entry::v`).
    /// It only makes the address change with the file, so the browser may
    /// keep the thumbnail for as long as the address stands.
    v: Option<String>,
}

/// A small JPEG thumbnail of a photo under `--root`, or of a project's
/// preview (its original, if it has none). Made and kept by `thumbs`.
async fn thumb(State(st): State<Shared>, Query(q): Query<ThumbQuery>) -> ApiResult<Response> {
    let path = browse::resolve(&root(&st)?, &q.path)?;
    if !path.is_file() || !browse::is_openable(&path) {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "not a photo"));
    }
    let jpeg = st
        .thumbs
        .get(path)
        .await
        .map_err(|e| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, e))?;
    // Versioned addresses never change their answer; others are kept a while.
    let cache = if q.v.is_some() {
        "private, max-age=31536000, immutable"
    } else {
        "private, max-age=600"
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, cache),
        ],
        jpeg,
    )
        .into_response())
}

/// Add a picture to the setlists' pictures (0.10.0), as the raw request
/// body (`?name=texture.jpg`); answers with what it is.
async fn add_picture(
    State(st): State<Shared>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> ApiResult<Json<crate::pictures::PictureInfo>> {
    let name = q
        .name
        .map(|n| sanitize_name(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "picture.jpg".into());
    blocking(move || Ok(Json(st.pictures.add(&name, body.to_vec())?))).await
}

/// Add a picture from the library, as Open opens a photo from it.
async fn open_picture(
    State(st): State<Shared>,
    Json(req): Json<OpenRequest>,
) -> ApiResult<Json<crate::pictures::PictureInfo>> {
    let path = browse::resolve(&root(&st)?, &req.path)?;
    if !path.is_file() || !browse::is_openable(&path) {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "not a photo"));
    }
    blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| ApiError::internal(e.to_string()))?;
        if project::is_project(&bytes) {
            return Err(ApiError::bad("a project cannot be a picture"));
        }
        let bytes = match scan::is_scan(&bytes) {
            true => scan::read(std::io::Cursor::new(&bytes))?.positive,
            false => bytes,
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Json(st.pictures.add(&name, bytes)?))
    })
    .await
}

/// Add a sound to the setlists' sounds (0.10.0), as the raw request body
/// (`?name=song.mp3`); answers with what it is, its waveform's peaks too.
async fn add_sound(
    State(st): State<Shared>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> ApiResult<Json<crate::sounds::SoundInfo>> {
    let name = q
        .name
        .map(|n| sanitize_name(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "sound".into());
    blocking(move || Ok(Json(st.sounds.add(&name, &body)?))).await
}

/// What the server holds of a sound: 404 when it is missing.
async fn sound_info(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<Json<crate::sounds::SoundInfo>> {
    blocking(move || {
        st.sounds
            .info(&id)
            .map(Json)
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "sound missing"))
    })
    .await
}

/// A small JPEG of an open photo, untouched: the vocoder card shows it
/// beside its picture.
async fn doc_thumb(State(st): State<Shared>, Path(id): Path<String>) -> ApiResult<Response> {
    let doc = find(&st, &id)?;
    blocking(move || {
        let small = doc.original(192, 192);
        let jpeg = render::preview_jpeg(&small, 80).map_err(ApiError::internal)?;
        Ok((
            [
                (header::CONTENT_TYPE, "image/jpeg"),
                (header::CACHE_CONTROL, "private, max-age=3600"),
            ],
            jpeg,
        )
            .into_response())
    })
    .await
}

/// What the server holds of a picture: 404 when it is missing.
async fn picture_info(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<Json<crate::pictures::PictureInfo>> {
    st.pictures
        .info(&id)
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "picture missing"))
}

/// A picture's thumbnail, for the Pictures card and the vocoder's picker.
async fn picture_thumb(State(st): State<Shared>, Path(id): Path<String>) -> ApiResult<Response> {
    let jpeg = st
        .pictures
        .thumb(&id)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "picture missing"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            // A fingerprint always stands for the same pixels.
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
        ],
        jpeg.as_ref().clone(),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(sanitize_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_name("C:\\x\\photo.JPG"), "photo.JPG");
        assert_eq!(export_name("photo.JPG", "tif"), "photo-glitch.tif");
        assert_eq!(export_name("photo-glitch-3.jpg", "png"), "photo-glitch.png");
        assert_eq!(export_name("a b.tiff", "jpg"), "a b-glitch.jpg");
        assert_eq!(export_name("IMG_1.jpg", "glrx"), "IMG_1-glitch.glrx");
        // A typed name keeps its own spelling of the format, and gets the
        // extension otherwise.
        assert_eq!(file_name("x.jpeg", "jpg").unwrap(), "x.jpeg");
        assert_eq!(file_name("x", "glrx").unwrap(), "x.glrx");
        assert_eq!(file_name("x.GLRX", "glrx").unwrap(), "x.GLRX");
        assert_eq!(file_name("x.bar", "glrx").unwrap(), "x.bar.glrx");
        assert_eq!(percent_encode("a b.jpg"), "a%20b.jpg");
    }

    #[test]
    fn secret_comparison() {
        assert!(same_secret("abc", "abc"));
        assert!(!same_secret("abc", "abd"));
        assert!(!same_secret("abc", "ab"));
    }

    #[tokio::test]
    async fn work_that_panics_answers_500_and_the_next_request_is_served() {
        use http_body_util::BodyExt;
        use tower::ServiceExt;
        async fn breaks() -> &'static str {
            panic!("a mangled file")
        }
        async fn breaks_in_a_worker() -> ApiResult<&'static str> {
            blocking(|| panic!("a mangled file")).await
        }
        let app: Router = Router::new()
            .route("/breaks", get(breaks))
            .route("/worker", get(breaks_in_a_worker))
            .route("/works", get(|| async { "fine" }))
            .layer(CatchPanicLayer::custom(panicked));
        let ask = |path: &'static str| {
            let app = app.clone();
            async move {
                let req = axum::http::Request::get(path).body(Body::empty()).unwrap();
                let res = app.oneshot(req).await.unwrap();
                let status = res.status();
                let body = res.into_body().collect().await.unwrap().to_bytes();
                (status, String::from_utf8_lossy(&body).into_owned())
            }
        };
        for path in ["/breaks", "/worker"] {
            let (status, body) = ask(path).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
            // What broke is for the log, not the page.
            assert!(body.contains(BROKE) && !body.contains("mangled"), "{body}");
        }
        assert_eq!(ask("/works").await, (StatusCode::OK, "fine".into()));
    }
}
