//! End-to-end tests of the HTTP API, driven in-process through the router
//! (no sockets): upload, preview, export, save, browsing and the token.

use std::fs;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use glitchrx_core::codec::{self, Format};
use glitchrx_core::project::Project;
use glitchrx_core::{Encoding, Recipe, Step};
use glitchrx_serve::{AppState, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name),
    )
    .unwrap()
}

fn app(root: Option<PathBuf>, token: Option<&str>) -> Router {
    router(AppState::new(root, token.map(str::to_string)))
}

/// Send a request; return status, headers and body bytes.
async fn send(app: &Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, headers, body)
}

fn post_json(uri: &str, v: Value) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(v.to_string()))
        .unwrap()
}

fn json_of(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(body)))
}

async fn upload(app: &Router, name: &str, bytes: Vec<u8>) -> Value {
    let (s, _, b) = send(
        app,
        Request::post(format!("/api/docs?name={name}"))
            .body(Body::from(bytes))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    json_of(&b)
}

fn sample_recipe() -> Value {
    json!({
        "encoding": "ulaw",
        "steps": [
            {"effect": "echo", "seed": "9223372036854775000", "params": {"decay": "0.7"}},
            {"effect": "shift", "seed": "42", "params": {"encoding": "s16le"}}
        ]
    })
}

/// The same recipe built directly with the core, as the CLI would.
fn core_recipe() -> Recipe {
    Recipe {
        encoding: Encoding::ULaw,
        steps: vec![
            Step::new("echo", "decay=0.7", 9223372036854775000).unwrap(),
            Step::new("shift", "encoding=s16le", 42).unwrap(),
        ],
        ..Recipe::default()
    }
}

/// What the CLI writes for `bytes` with [`core_recipe`] in `format`.
fn cli_output(bytes: &[u8], format: Format) -> Vec<u8> {
    let mut img = codec::decode(bytes).unwrap();
    core_recipe().apply(&mut img.raster).unwrap();
    codec::encode(&img.raster, format, img.icc.as_deref()).unwrap()
}

#[tokio::test]
async fn fonts_and_letters() {
    let app = app(None, None);
    let get = Request::get("/api/fonts").body(Body::empty()).unwrap();
    let (s, _, b) = send(&app, get).await;
    assert_eq!(s, StatusCode::OK);
    let fonts = json_of(&b);
    assert_eq!(fonts.as_array().unwrap().len(), 22);
    assert_eq!(fonts[0]["kind"], "Serif");
    assert!(fonts[0]["sketch"]["width"].as_f64().unwrap() > 1.0);

    let ask = |font: &str| {
        let text = json!([{ "words": "A word \u{4e00}", "font": font, "size": 0.1,
            "at": [0.1, 0.1], "width": 0.5 }]);
        Request::post("/api/letters")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(text.to_string()))
            .unwrap()
    };
    let (s, _, b) = send(&app, ask("anton")).await;
    assert_eq!(s, StatusCode::OK);
    let drawn = json_of(&b);
    assert!(
        drawn[0]["sketch"]["path"]
            .as_str()
            .unwrap()
            .starts_with('M')
    );
    assert_eq!(drawn[0]["missing"], "\u{4e00}");
    let (s, _, b) = send(&app, ask("no-such")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(json_of(&b)["error"].as_str().unwrap().contains("no-such"));
}

#[tokio::test]
async fn effects_and_config() {
    let app = app(None, None);
    let (s, h, b) = send(
        &app,
        Request::get("/api/effects").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(h.contains_key(header::CONTENT_SECURITY_POLICY));
    let effects = json_of(&b);
    assert_eq!(effects.as_array().unwrap().len(), 50);
    assert_eq!(effects[0]["id"], "echo");
    // The filters (D-71) come in their own picker section.
    let high = effects
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "highpass")
        .unwrap();
    assert_eq!(high["group"], "filter");
    // The curve kind reaches the GUI, which draws an editor for it.
    let curves = effects
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "curves")
        .unwrap();
    assert_eq!(curves["group"], "adjust");
    assert!(
        curves["params"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["kind"] == "curve")
    );

    let (_, _, b) = send(
        &app,
        Request::get("/api/config").body(Body::empty()).unwrap(),
    )
    .await;
    let config = json_of(&b);
    assert_eq!(config["browse"], false);
    assert_eq!(config["encodings"].as_array().unwrap().len(), 8);
}

#[tokio::test]
async fn upload_preview_export() {
    let app = app(None, None);
    let bytes = fixture("baseline-420.jpg");
    let doc = upload(&app, "baseline-420.jpg", bytes.clone()).await;
    let id = doc["id"].as_str().unwrap().to_string();
    assert!(doc["width"].as_u64().unwrap() > 0);

    // Preview: a JPEG of the bent preview raster.
    let (s, h, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": sample_recipe(), "max_w": 200, "max_h": 200}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");
    assert!(h.contains_key("x-render-ms"));
    assert!(h["x-width"].to_str().unwrap().parse::<u32>().unwrap() <= 200);
    assert!(b.starts_with(&[0xFF, 0xD8]));

    // Original (before/after).
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"original": true, "max_w": 200, "max_h": 200}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Every export format equals what the CLI writes.
    for (format, f, name, mime) in [
        (
            "tiff",
            Format::Tiff,
            "baseline-420-glitch.tif",
            "image/tiff",
        ),
        ("png", Format::Png, "baseline-420-glitch.png", "image/png"),
        (
            "jpeg",
            Format::Jpeg,
            "baseline-420-glitch.jpg",
            "image/jpeg",
        ),
        // The 2a name, still accepted.
        (
            "jpeg-baked",
            Format::Jpeg,
            "baseline-420-glitch.jpg",
            "image/jpeg",
        ),
    ] {
        let (s, h, b) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/export"),
                json!({"recipe": sample_recipe(), "format": format}),
            ),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{format}");
        assert_eq!(h[header::CONTENT_TYPE], mime);
        assert!(
            h[header::CONTENT_DISPOSITION]
                .to_str()
                .unwrap()
                .contains(name)
        );
        assert_eq!(b, cli_output(&bytes, f), "{format}");
    }
}

/// A zoomed view asks for part of the picture: cut from the full-resolution
/// render (or the original), shrunk only if it is bigger than the box, with
/// its pixel rectangle in `X-Crop`.
#[tokio::test]
async fn zoomed_crops() {
    let bytes = fixture("baseline-420.jpg"); // 480 x 320
    let app = app(None, None);
    let id = upload(&app, "a.jpg", bytes.clone()).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let crop = json!({"x": 0.25, "y": 0.5, "w": 0.5, "h": 0.25});
    let mut want = codec::decode(&bytes).unwrap().raster;
    let original = want.crop(120, 160, 240, 80);
    core_recipe().apply(&mut want).unwrap();
    let bent = want.crop(120, 160, 240, 80);
    let mean_error = |got: &[u8], want: &[u8]| {
        got.iter()
            .zip(want)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum::<u64>()
            / got.len() as u64
    };
    for (body, want) in [
        (
            json!({"recipe": sample_recipe(), "max_w": 4096, "max_h": 4096, "crop": crop}),
            &bent,
        ),
        // The lens's, which has a queue of its own.
        (
            json!({"recipe": sample_recipe(), "max_w": 4096, "max_h": 4096, "crop": crop, "lens": true}),
            &bent,
        ),
        (
            json!({"original": true, "max_w": 4096, "max_h": 4096, "crop": crop}),
            &original,
        ),
    ] {
        let (s, h, b) = send(&app, post_json(&format!("/api/docs/{id}/preview"), body)).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h["x-crop"], "120,160,240,80");
        assert_eq!(
            (&h["x-width"], &h["x-height"]),
            (&"240".parse().unwrap(), &"80".parse().unwrap())
        );
        let got = codec::decode(&b).unwrap().raster;
        // After the preview's own JPEG encoding, so only roughly. A busy patch suffers more from JPEG than a whole picture: the
        // right crop measures about 5, one 2 px off about 31.
        let err = mean_error(&got.bytes, &want.bytes);
        assert!(err < 8, "mean error {err}");
    }

    // Bigger than the box: shrunk to fit, same rectangle.
    let small = json!({"recipe": sample_recipe(), "max_w": 60, "max_h": 60, "crop": crop});
    let (s, h, _) = send(&app, post_json(&format!("/api/docs/{id}/preview"), small)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (
            h["x-width"].to_str().unwrap(),
            h["x-height"].to_str().unwrap()
        ),
        ("60", "20")
    );
    assert_eq!(h["x-crop"], "120,160,240,80");

    // Partial pixels round outward; nonsense is refused.
    let edge = json!({"original": true, "max_w": 4096, "max_h": 4096,
        "crop": {"x": 0.001, "y": 0.0, "w": 0.002, "h": 2.0}});
    let (_, h, _) = send(&app, post_json(&format!("/api/docs/{id}/preview"), edge)).await;
    assert_eq!(h["x-crop"], "0,0,2,320");
    let bad = json!({"original": true, "max_w": 99, "max_h": 99, "crop": {"x": 0, "y": 0, "w": 0, "h": 1}});
    let (s, _, _) = send(&app, post_json(&format!("/api/docs/{id}/preview"), bad)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn exact_preview_and_budget() {
    let bytes = fixture("baseline-420.jpg");
    let req = |exact: bool, id: &str| {
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": sample_recipe(), "max_w": 4096, "max_h": 4096, "exact": exact}),
        )
    };

    // An exact preview at (at least) full size is the export itself.
    let app = app(None, None);
    let id = upload(&app, "a.jpg", bytes.clone()).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (s, h, b) = send(&app, req(true, &id)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h["x-width"], "480");
    // Both jams ran, each with its time.
    let jams = h["x-jams"].to_str().unwrap();
    let times = jams.strip_prefix("0/2 ").unwrap();
    assert_eq!(times.split(',').count(), 2, "{jams}");
    let mut want = codec::decode(&bytes).unwrap();
    core_recipe().apply(&mut want.raster).unwrap();
    let got = codec::decode(&b).unwrap().raster;
    // Compared after the preview's own JPEG encoding, so only roughly.
    let err: u64 = got
        .bytes
        .iter()
        .zip(&want.raster.bytes)
        .map(|(a, b)| a.abs_diff(*b) as u64)
        .sum::<u64>()
        / got.bytes.len() as u64;
    assert!(err < 4, "mean error {err}");

    // Over budget: 503 with X-Too-Heavy, a readable message, and the
    // photo still works afterwards.
    let mut state = AppState::new(None, None);
    state.preview_budget = std::time::Duration::ZERO;
    let app = router(state);
    let id = upload(&app, "a.jpg", bytes).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    for exact in [false, true] {
        let (s, h, b) = send(&app, req(exact, &id)).await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(h["x-too-heavy"], "1");
        // It says where it stopped: in the first jam of two.
        assert_eq!(h["x-jams"], "0/2 ");
        assert!(h.contains_key("x-render-ms"));
        assert!(
            json_of(&b)["error"]
                .as_str()
                .unwrap()
                .contains("export still works")
        );
    }
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "png"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn errors_are_json_with_useful_codes() {
    let app = app(None, None);
    // Not an image we read.
    let (s, _, b) = send(
        &app,
        Request::post("/api/docs?name=x.gif")
            .body(Body::from(&b"GIF89a...."[..]))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(
        json_of(&b)["error"]
            .as_str()
            .unwrap()
            .contains("JPEG, PNG, TIFF")
    );

    // A broken PNG.
    let (s, _, _) = send(
        &app,
        Request::post("/api/docs?name=x.png")
            .body(Body::from(&b"\x89PNG\r\n\x1a\n...."[..]))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // Bad parameter names the effect.
    let doc = upload(&app, "g.jpg", fixture("grayscale.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": {"steps": [{"effect": "echo", "seed": "1", "params": {"decay": "9"}}]},
                   "max_w": 100, "max_h": 100}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(json_of(&b)["error"].as_str().unwrap().starts_with("echo"));

    // Unknown document.
    let (s, _, _) = send(
        &app,
        Request::get("/api/docs/nope").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn recipe_toml_round_trip() {
    let app = app(None, None);
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", sample_recipe())).await;
    assert_eq!(s, StatusCode::OK);
    let text = String::from_utf8(toml).unwrap();
    assert!(text.contains("glitchrx-setlist"), "{text}");
    assert_eq!(Recipe::from_toml(&text).unwrap(), core_recipe());

    let (s, _, b) = send(
        &app,
        Request::post("/api/recipe/from-toml")
            .body(Body::from(text))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let back = json_of(&b);
    assert_eq!(back["steps"][0]["seed"], "9223372036854775000");
    assert_eq!(back["encoding"], "ulaw");
}

#[tokio::test]
async fn browse_open_and_save_never_overwrite() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("pics");
    fs::create_dir_all(root.join("trip")).unwrap();
    let original = fixture("baseline-444.jpg");
    fs::write(root.join("trip/photo.jpg"), &original).unwrap();
    fs::write(tmp.path().join("secret.jpg"), &original).unwrap();
    let app = app(Some(root.canonicalize().unwrap()), None);

    let (s, _, b) = send(
        &app,
        Request::get("/api/browse?path=trip")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["files"][0]["path"], "trip/photo.jpg");

    // Outside the root: refused, and indistinguishable from missing.
    for p in ["../secret.jpg", "trip/../../secret.jpg"] {
        let (s, _, _) = send(&app, post_json("/api/docs/open", json!({"path": p}))).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{p}");
        let (s, _, _) = send(
            &app,
            Request::get(format!("/api/thumb?path={p}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{p}");
    }

    let (s, _, b) = send(
        &app,
        Request::get("/api/thumb?path=trip/photo.jpg")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(b.starts_with(&[0xFF, 0xD8]));

    let (s, _, b) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "trip/photo.jpg"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let doc = json_of(&b);
    assert_eq!(doc["path"], "trip/photo.jpg");
    let id = doc["id"].as_str().unwrap();

    // Two saves: auto-numbered, the second does not overwrite the first.
    let save = json!({"recipe": sample_recipe(), "format": "tiff", "with_recipe": true});
    let (s, _, b) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save"), save.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        json_of(&b)["saved"],
        json!(["trip/photo-glitch.tif", "trip/photo-glitch.setlist.toml"])
    );
    let (_, _, b) = send(&app, post_json(&format!("/api/docs/{id}/save"), save)).await;
    assert_eq!(json_of(&b)["saved"][0], "trip/photo-glitch-1.tif");
    let (_, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": sample_recipe(), "format": "png"}),
        ),
    )
    .await;
    assert_eq!(json_of(&b)["saved"][0], "trip/photo-glitch-2.png");

    // The original is untouched; the saved file is the CLI's output.
    assert_eq!(fs::read(root.join("trip/photo.jpg")).unwrap(), original);
    assert_eq!(
        fs::read(root.join("trip/photo-glitch.tif")).unwrap(),
        cli_output(&original, Format::Tiff)
    );
}

/// An export cancelled by the page (D-85) answers 499 and writes nothing,
/// even when the cancel came before the export did.
#[tokio::test]
async fn a_cancelled_export_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::write(root.join("photo.jpg"), fixture("baseline-444.jpg")).unwrap();
    let app = app(Some(root.clone()), None);
    let (_, _, b) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "photo.jpg"})),
    )
    .await;
    let id = json_of(&b)["id"].as_str().unwrap().to_string();

    // Nothing under way by that id yet; ids are plain.
    let (s, _, _) = send(
        &app,
        Request::get("/api/exports/j1").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&app, post_json("/api/exports/a.b/cancel", json!({}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    for (n, route) in ["save", "export"].iter().enumerate() {
        let job = format!("j{n}");
        let (s, _, _) = send(
            &app,
            post_json(&format!("/api/exports/{job}/cancel"), json!({})),
        )
        .await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (s, _, b) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/{route}"),
                json!({"recipe": sample_recipe(), "format": "jpeg", "job": job, "link": true, "with_recipe": true}),
            ),
        )
        .await;
        assert_eq!(s.as_u16(), 499, "{route}: {}", String::from_utf8_lossy(&b));
        // Ended, so no longer tracked.
        let (s, _, _) = send(
            &app,
            Request::get(format!("/api/exports/{job}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }
    let left: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["photo.jpg"]);

    // The same export with an id nobody cancelled goes through.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": sample_recipe(), "format": "jpeg", "job": "j9"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": sample_recipe(), "format": "jpeg", "job": "no/slash"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn save_needs_root_and_a_server_file() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app(Some(tmp.path().canonicalize().unwrap()), None);
    let doc = upload(&app, "up.jpg", fixture("grayscale.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": sample_recipe(), "format": "jpeg"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let no_root = self::app(None, None);
    let (s, _, _) = send(
        &no_root,
        Request::get("/api/browse").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn token_gates_everything() {
    let app = app(None, Some("s3cret"));
    let (s, _, _) = send(&app, Request::get("/").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(
        &app,
        Request::get("/api/effects").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(
        &app,
        Request::get("/?token=wrong").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // The printed URL sets the cookie and redirects to the clean path.
    let (s, h, _) = send(
        &app,
        Request::get("/?token=s3cret").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    assert_eq!(h[header::LOCATION], "/");
    let cookie = h[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));

    let (s, _, _) = send(
        &app,
        Request::get("/api/effects")
            .header(header::COOKIE, "other=1; glitchrx_token=s3cret")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

/// The sign-in cookies are Secure when the browser came over HTTPS, as a
/// proxy in front says; over plain HTTP they are not, or a browser would
/// refuse them and nobody on the LAN could sign in.
#[tokio::test]
async fn sign_in_cookies_are_secure_over_https() {
    let app = router(AppState::new(None, Some("s3cret".into())).with_desktop(KEY.into()));
    let cases: &[(Option<&str>, bool)] = &[
        (None, false),
        (Some("http"), false),
        (Some("https"), true),
        (Some("HTTPS"), true),
        // Through several proxies: the browser's own side comes first.
        (Some("https, http"), true),
        (Some("http, https"), false),
        (Some(""), false),
    ];
    for (proto, secure) in cases {
        let mut req = Request::get(format!("/?token=s3cret&desktop={KEY}"));
        if let Some(p) = proto {
            req = req.header("x-forwarded-proto", *p);
        }
        let (s, h, _) = send(&app, req.body(Body::empty()).unwrap()).await;
        assert_eq!(s, StatusCode::SEE_OTHER);
        let cookies: Vec<_> = h
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap())
            .collect();
        // The token's and the desktop window's.
        assert_eq!(cookies.len(), 2);
        for c in &cookies {
            assert_eq!(c.ends_with("; Secure"), *secure, "{proto:?}: {c}");
        }
        // Its own name over HTTPS, and the server takes it back.
        let token = cookies[0].split(';').next().unwrap();
        assert_eq!(token.starts_with("__Secure-"), *secure, "{token}");
        let back = Request::get("/api/effects").header(header::COOKIE, token);
        let (s, _, _) = send(&app, back.body(Body::empty()).unwrap()).await;
        assert_eq!(s, StatusCode::OK);
    }
}

/// A browser without the token gets a sign-in page (an app on the iOS home
/// screen may start without the cookie); the manifest and icons are public,
/// since browsers fetch them without cookies.
#[tokio::test]
async fn sign_in_page_and_public_icons() {
    let app = app(None, Some("s3cret"));
    let page = Request::get("/")
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .body(Body::empty())
        .unwrap();
    let (s, h, b) = send(&app, page).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(
        h[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    assert!(h.contains_key(header::CONTENT_SECURITY_POLICY));
    let html = String::from_utf8_lossy(&b);
    assert!(html.contains(r#"name="token""#) && !html.contains("s3cret"));

    for path in [
        "/manifest.webmanifest",
        "/apple-touch-icon.png",
        "/icon-512.png",
        "/fonts/young-serif.woff2",
    ] {
        let (s, _, _) = send(&app, Request::get(path).body(Body::empty()).unwrap()).await;
        // 404 when the frontend is not built (placeholder only), never 401.
        assert!(
            s == StatusCode::OK || s == StatusCode::NOT_FOUND,
            "{path}: {s}"
        );
    }
    // Lookalike paths are still guarded.
    let (s, _, _) = send(
        &app,
        Request::get("/manifest.webmanifest/../api/effects")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn index_is_served() {
    let app = app(None, None);
    let (s, h, b) = send(&app, Request::get("/").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        h[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    assert!(String::from_utf8_lossy(&b).contains("<html"));
    let (s, _, _) = send(&app, Request::get("/nope.js").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

/// The desktop app's key in these tests, and a request carrying it as the
/// desktop window's cookie does (D-101).
const KEY: &str = "0123456789abcdef0123456789abcdef";

fn as_app(mut req: Request<Body>) -> Request<Body> {
    req.headers_mut().append(
        header::COOKIE,
        format!("glitchrx_desktop={KEY}").parse().unwrap(),
    );
    req
}

#[tokio::test]
async fn desktop_open_and_save_as_take_the_windows_choice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let original = fixture("baseline-444.jpg");
    let photo = dir.join("photo.jpg");
    fs::write(&photo, &original).unwrap();
    fs::write(dir.join("photo-glitch.tif"), b"earlier").unwrap();
    let taken = dir.join("taken.tif");
    fs::write(&taken, b"replace me").unwrap();

    let app = router(AppState::new(None, None).with_desktop(KEY.into()));

    let (_, _, b) = send(&app, as_app(get("/api/config"))).await;
    assert_eq!(json_of(&b)["desktop"], true);
    // Without the window's key (another device, D-101), none of it.
    let (_, _, b) = send(&app, get("/api/config")).await;
    assert_eq!(json_of(&b)["desktop"], false);
    let open = json!({"path": photo.to_str().unwrap()});
    let (s, _, _) = send(&app, post_json("/api/desktop/open", open.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    // A path that is not in full is refused.
    let (s, _, _) = send(
        &app,
        as_app(post_json("/api/desktop/open", json!({"path": "photo.jpg"}))),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, _, b) = send(&app, as_app(post_json("/api/desktop/open", open))).await;
    assert_eq!(s, StatusCode::OK);
    let id = json_of(&b)["id"].as_str().unwrap().to_string();

    // The Save dialog starts next to the original with the next free name.
    let (s, _, b) = send(
        &app,
        as_app(post_json(
            &format!("/api/docs/{id}/save-as/where"),
            json!({"format": "tiff"}),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["dir"], dir.to_str().unwrap());
    assert_eq!(json_of(&b)["name"], "photo-glitch-1.tif");

    // A file the user confirmed replacing in the dialog is replaced, with
    // exactly the CLI's bytes, and the recipe lands beside it.
    let uri = format!("/api/docs/{id}/save-as");
    let to = |p: &Path| {
        json!({"recipe": sample_recipe(), "format": "tiff", "with_recipe": true,
               "path": p.to_str().unwrap()})
    };
    let (s, _, _) = send(&app, post_json(&uri, to(&taken))).await;
    assert_eq!(
        s,
        StatusCode::FORBIDDEN,
        "only the window may write anywhere"
    );
    let (s, _, b) = send(&app, as_app(post_json(&uri, to(&taken)))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        fs::read(&taken).unwrap(),
        cli_output(&original, Format::Tiff)
    );
    assert!(dir.join("taken.setlist.toml").exists());
    assert_eq!(json_of(&b)["saved"].as_array().unwrap().len(), 2);

    // The original is never written, whatever the dialog says.
    let (s, _, _) = send(&app, as_app(post_json(&uri, to(&photo)))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(fs::read(&photo).unwrap(), original);
}

#[tokio::test]
async fn desktop_routes_are_refused_in_the_browser_server() {
    let app = app(None, None);
    let (_, _, b) = send(
        &app,
        Request::get("/api/config").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(json_of(&b)["desktop"], false);
    let (s, _, _) = send(&app, post_json("/api/desktop/open", json!({"path": "/x"}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

/// Decode an RGBA PNG into (width, height, pixels).
fn rgba(png_bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = dec.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    buf.truncate(info.buffer_size());
    (info.width as usize, info.height as usize, buf)
}

#[tokio::test]
async fn masks_travel_and_show() {
    let app = app(None, None);
    let doc = upload(&app, "baseline-420.jpg", fixture("baseline-420.jpg")).await;
    let id = doc["id"].as_str().unwrap().to_string();
    // A left-to-right gradient on the second step, at half opacity.
    let recipe = json!({"steps": [
        {"effect": "invert", "seed": "1", "params": {"hits": "0"}},
        {"effect": "bitcrush", "seed": "2", "params": {"opacity": "0.5"},
         "mask": {"op": [
            {"shape": "linear", "from": [0.0, 0.5], "to": [1.0, 0.5], "feather": 0.01}]}}]});

    // The mask survives TOML both ways.
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", recipe.clone())).await;
    assert_eq!(s, StatusCode::OK);
    let toml = String::from_utf8(toml).unwrap();
    assert!(
        toml.contains("[[jam.mask.op]]") && toml.contains("version = 7"),
        "{toml}"
    );
    let req = Request::post("/api/recipe/from-toml")
        .body(Body::from(toml))
        .unwrap();
    let (s, _, back) = send(&app, req).await;
    assert_eq!(s, StatusCode::OK);
    // Defaults come back written out (`mode = "add"`), so they read clearly.
    let mut expected = recipe["steps"][1]["mask"].clone();
    expected["op"][0]["mode"] = json!("add");
    assert_eq!(json_of(&back)["steps"][1]["mask"], expected);

    // Preview renders with it.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": recipe, "max_w": 200, "max_h": 200}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));

    // The mask view: tinted, opaque on the left, clear on the right.
    let ask = |step: usize| {
        post_json(
            &format!("/api/docs/{id}/mask"),
            json!({"recipe": recipe, "step": step, "max_w": 200, "max_h": 200,
                   "tint": [10, 20, 30]}),
        )
    };
    let (s, h, b) = send(&app, ask(1)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(h[header::CONTENT_TYPE], "image/png");
    let (w, hgt, px) = rgba(&b);
    assert!(w <= 200 && hgt <= 200);
    let alpha = |x: usize| px[((hgt / 2) * w + x) * 4 + 3];
    assert_eq!(&px[..3], &[10, 20, 30]);
    assert!(
        alpha(2) > 230 && alpha(w - 3) < 25,
        "{} {}",
        alpha(2),
        alpha(w - 3)
    );

    // Switched off, the mask and its parts still show as drawn: the
    // switches change the render, not the overlay.
    let mut off = recipe.clone();
    off["steps"][1]["mask"]["off"] = json!(true);
    off["steps"][1]["mask"]["op"][0]["off"] = json!(true);
    let (s, _, b2) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/mask"),
            json!({"recipe": off, "step": 1, "max_w": 200, "max_h": 200,
                   "tint": [10, 20, 30]}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(rgba(&b2).2, px);

    // A step without a mask shows everywhere; a missing step is an error.
    let (_, _, b) = send(&app, ask(0)).await;
    assert!(rgba(&b).2.chunks(4).all(|p| p[3] == 255));
    let (s, _, _) = send(&app, ask(5)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// The picture as it reaches a jam: what the color and brightness parts of its
/// mask read, drawn by the page.
#[tokio::test]
async fn the_picture_before_a_jam() {
    let app = app(None, None);
    let doc = upload(&app, "baseline-420.jpg", fixture("baseline-420.jpg")).await;
    let id = doc["id"].as_str().unwrap().to_string();
    let recipe = json!({"steps": [
        {"effect": "invert", "seed": "1", "params": {"hits": "0"}},
        {"effect": "invert", "seed": "2", "params": {"hits": "0"}}]});
    let ask = |step: usize| {
        post_json(
            &format!("/api/docs/{id}/before"),
            json!({"recipe": recipe, "step": step, "max_w": 200, "max_h": 200}),
        )
    };
    let mean = |b: &[u8]| {
        let raster = codec::decode(b).unwrap().raster;
        assert!(raster.width <= 200 && raster.height <= 200);
        let data = &raster.bytes;
        data.iter().map(|&v| f64::from(v)).sum::<f64>() / data.len() as f64
    };
    let mut means = Vec::new();
    for step in 0..=2 {
        let (s, h, b) = send(&app, ask(step)).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");
        means.push(mean(&b));
    }
    // The photo, then inverted, then the photo again.
    assert!((means[0] + means[1] - 255.0).abs() < 3.0, "{means:?}");
    assert!((means[0] - means[2]).abs() < 1.0, "{means:?}");
    let (s, _, _) = send(&app, ask(3)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

fn put_json(uri: &str, v: Value) -> Request<Body> {
    Request::put(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(v.to_string()))
        .unwrap()
}

#[tokio::test]
async fn presets_save_list_replace_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("presets");
    let app = router(AppState::new(None, None).with_presets(dir.clone()));
    let get = |uri: &str| Request::get(uri).body(Body::empty()).unwrap();

    let (_, _, b) = send(&app, get("/api/config")).await;
    assert_eq!(json_of(&b)["presets"], true);
    let (s, _, b) = send(&app, get("/api/presets")).await;
    assert_eq!((s, json_of(&b)), (StatusCode::OK, json!([])));

    // Save; names may have spaces (URL-encoded in the path).
    let uri = "/api/presets/Melt%20down";
    let body = json!({"recipe": sample_recipe()});
    let (s, _, b) = send(&app, put_json(uri, body.clone())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["name"], "Melt down");
    // It is an ordinary recipe file the CLI can replay.
    let text = fs::read_to_string(dir.join("Melt down.toml")).unwrap();
    assert!(Recipe::from_toml(&text).is_ok(), "{text}");

    // Taken names need `replace`.
    let (s, _, _) = send(&app, put_json(uri, body.clone())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let one = json!({"recipe": {"steps": [{"effect": "invert", "seed": "3"}]}, "replace": true});
    let (s, _, _) = send(&app, put_json(uri, one)).await;
    assert_eq!(s, StatusCode::OK);

    let (_, _, b) = send(&app, get("/api/presets")).await;
    let list = json_of(&b);
    assert_eq!(list[0]["name"], "Melt down");
    assert_eq!(list[0]["effects"], json!(["invert"]));
    let (s, _, b) = send(&app, get(uri)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["steps"][0]["seed"], "3");

    // Bad names and empty recipes are refused; nothing leaves the directory.
    for bad in ["/api/presets/..%2Fescape", "/api/presets/.hidden"] {
        let (s, _, _) = send(&app, put_json(bad, body.clone())).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    }
    assert!(!tmp.path().join("escape.toml").exists());
    let (s, _, _) = send(&app, put_json("/api/presets/empty", json!({"recipe": {}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let del = || Request::delete(uri).body(Body::empty()).unwrap();
    assert_eq!(send(&app, del()).await.0, StatusCode::NO_CONTENT);
    assert_eq!(send(&app, del()).await.0, StatusCode::NOT_FOUND);

    // A server without a presets directory says so.
    let plain = app_without_presets();
    let (_, _, b) = send(&plain, get("/api/config")).await;
    assert_eq!(json_of(&b)["presets"], false);
    assert_eq!(
        send(&plain, get("/api/presets")).await.0,
        StatusCode::NOT_FOUND
    );
}

fn app_without_presets() -> Router {
    app(None, None)
}

/// A server with settings kept in a temporary home, never the real one.
fn app_with_settings(home: &Path, root: Option<PathBuf>) -> Router {
    let store = glitchrx_serve::settings::SettingsStore::open(
        home.join(".config/glitchrx/config.toml"),
        home,
    )
    .unwrap();
    router(AppState::new(root, None).with_settings(store))
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

#[tokio::test]
async fn settings_choose_the_library_and_export_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("Pictures/trips")).unwrap();
    fs::create_dir_all(home.join("Pictures/glitched")).unwrap();
    fs::create_dir_all(home.join(".hidden")).unwrap();
    fs::create_dir_all(tmp.path().join("outside")).unwrap();
    fs::write(
        home.join("Pictures/trips/a.jpg"),
        fixture("baseline-444.jpg"),
    )
    .unwrap();
    let app = app_with_settings(&home, None);

    // Nothing chosen yet: no browsing.
    let (_, _, b) = send(&app, get("/api/config")).await;
    assert_eq!(json_of(&b)["browse"], false);
    assert_eq!(json_of(&b)["settings"], true);
    let (_, _, b) = send(&app, get("/api/settings")).await;
    assert_eq!(
        json_of(&b),
        json!({"library": null, "export": null, "save_format": null, "fixed_root": null})
    );

    // The folder picker lists folders under home, no hidden ones, and
    // never leaves home.
    let (s, _, b) = send(&app, get("/api/folders?path=")).await;
    assert_eq!(s, StatusCode::OK);
    let names: Vec<_> = json_of(&b)["dirs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].clone())
        .collect();
    assert_eq!(names, vec![json!("Pictures")]);
    let (_, _, b) = send(&app, get("/api/folders?path=Pictures")).await;
    assert_eq!(json_of(&b)["dirs"].as_array().unwrap().len(), 2);
    let (s, _, _) = send(&app, get("/api/folders?path=../outside")).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Choose the folders: Open now browses the library.
    let (s, _, b) = send(
        &app,
        put_json(
            "/api/settings",
            json!({"library": "Pictures", "export": "Pictures/glitched"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["library"], "Pictures");
    let (_, _, b) = send(&app, get("/api/browse?path=trips")).await;
    assert_eq!(json_of(&b)["files"][0]["path"], "trips/a.jpg");
    let file = fs::read_to_string(home.join(".config/glitchrx/config.toml")).unwrap();
    assert!(file.contains("glitched"), "{file}");

    // What Export saves as is set alone, and the folders leave it be.
    let put = |f: &str| put_json("/api/settings/save-format", json!({ "save_format": f }));
    let (s, _, b) = send(&app, put("glrx")).await;
    assert_eq!(
        (s, &json_of(&b)["library"]),
        (StatusCode::OK, &json!("Pictures"))
    );
    let (s, _, _) = send(&app, put("gif")).await;
    assert!(s.is_client_error());
    let same = json!({"library": "Pictures", "export": "Pictures/glitched"});
    let (_, _, b) = send(&app, put_json("/api/settings", same)).await;
    assert_eq!(json_of(&b)["save_format"], "glrx");

    // Outside home, or not a folder: refused, nothing changed.
    for bad in ["../outside", "Pictures/trips/a.jpg", "missing"] {
        let (s, _, _) = send(
            &app,
            put_json("/api/settings", json!({"library": bad, "export": null})),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (_, _, b) = send(&app, get("/api/settings")).await;
    assert_eq!(json_of(&b)["export"], "Pictures/glitched");

    // --root wins over the library.
    let fixed = tmp.path().join("fixed");
    fs::create_dir_all(&fixed).unwrap();
    let app = app_with_settings(&home, Some(fixed.canonicalize().unwrap()));
    let (_, _, b) = send(&app, get("/api/settings")).await;
    assert!(
        json_of(&b)["fixed_root"]
            .as_str()
            .unwrap()
            .ends_with("fixed")
    );
    send(
        &app,
        put_json(
            "/api/settings",
            json!({"library": "Pictures", "export": null}),
        ),
    )
    .await;
    let (_, _, b) = send(&app, get("/api/browse?path=")).await;
    assert_eq!(
        json_of(&b)["dirs"].as_array().unwrap().len(),
        0,
        "still the fixed root"
    );
}

#[tokio::test]
async fn save_as_into_a_folder_never_overwrites() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("out")).unwrap();
    let app = app_with_settings(&home, None);
    let original = fixture("baseline-444.jpg");
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();

    let (_, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/suggest"),
            json!({"folder": "out", "format": "webp"}),
        ),
    )
    .await;
    assert_eq!(json_of(&b)["name"], "photo-glitch");

    let req = |name: &str| {
        json!({"recipe": sample_recipe(), "format": "webp", "lossless": true,
               "folder": "out", "name": name, "with_recipe": true})
    };
    let (s, _, b) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save-to"), req("mine")),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        json_of(&b)["saved"],
        json!(["~/out/mine.webp", "~/out/mine.setlist.toml"])
    );
    let written = fs::read(home.join("out/mine.webp")).unwrap();
    assert_eq!(&written[8..12], b"WEBP");
    // Lossless: exactly the CLI's result, decoded.
    let mut expect = codec::decode(&original).unwrap();
    core_recipe().apply(&mut expect.raster).unwrap();
    let settings = codec::EncodeSettings {
        lossless: true,
        ..Default::default()
    };
    assert_eq!(
        written,
        codec::encode_with(
            &expect.raster,
            Format::Webp,
            expect.icc.as_deref(),
            &settings
        )
        .unwrap()
    );

    // The same name again: refused, file unchanged; the suggestion moves on.
    let (s, _, b) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save-to"), req("mine.webp")),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT, "{}", String::from_utf8_lossy(&b));
    assert_eq!(fs::read(home.join("out/mine.webp")).unwrap(), written);

    // Names cannot reach other folders or hide.
    for bad in ["../escape", "sub/x", ".hidden", ""] {
        let (s, _, _) = send(
            &app,
            post_json(&format!("/api/docs/{id}/save-to"), req(bad)),
        )
        .await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad:?}");
    }
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save-to"),
            json!({"recipe": sample_recipe(), "format": "png", "folder": "..", "name": "x"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(!tmp.path().join("x.png").exists());
}

#[tokio::test]
async fn webp_and_avif_exports_take_their_settings() {
    let app = app(None, None);
    let doc = upload(&app, "photo.jpg", fixture("baseline-444.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    assert_eq!(doc["avif_keeps_profile"], true);
    let export = |v: Value| post_json(&format!("/api/docs/{id}/export"), v);
    let size = |q: u8| export(json!({"recipe": sample_recipe(), "format": "webp", "quality": q}));
    let (s, h, small) = send(&app, size(10)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/webp");
    let (_, _, big) = send(&app, size(95)).await;
    assert!(small.len() < big.len());
    let (s, h, avif) = send(
        &app,
        export(json!({"recipe": sample_recipe(), "format": "avif", "quality": 60, "speed": 10})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/avif");
    assert!(
        h[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("photo-glitch.avif")
    );
    assert_eq!(&avif[4..12], b"ftypavif");
    let (s, _, _) = send(
        &app,
        export(json!({"recipe": sample_recipe(), "format": "avif", "speed": 11})),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _, _) = send(
        &app,
        export(json!({"recipe": sample_recipe(), "format": "jpeg", "quality": 0})),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn work_size_runs_the_steps_on_a_smaller_canvas() {
    let app = app(None, None);
    let original = fixture("baseline-444.jpg");
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    let mut recipe = sample_recipe();
    recipe["work_size"] = json!(200);
    let export = |r: Value| {
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": r, "format": "png"}),
        )
    };

    // Exactly the CLI's run: shrink, bend, write at the work size.
    let (s, _, b) = send(&app, export(recipe.clone())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let img = codec::decode(&original).unwrap();
    let core = Recipe {
        work_size: Some(200),
        ..core_recipe()
    };
    let want = core.render(&img.raster).unwrap();
    let got = codec::decode(&b).unwrap().raster;
    assert_eq!((got.width, got.height), (want.width, want.height));
    assert_eq!(got.bytes, want.bytes);
    assert_eq!(want.width.max(want.height), 200);

    // Scaled back: the full size again, in blocks.
    recipe["scale_back"] = json!(true);
    let (_, _, b) = send(&app, export(recipe.clone())).await;
    let big = codec::decode(&b).unwrap().raster;
    assert_eq!(
        (big.width, big.height),
        (img.raster.width, img.raster.height)
    );

    // The original view shows the canvas too, so before and after match.
    let (s, h, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"original": true, "recipe": recipe, "max_w": 4000, "max_h": 4000}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h["x-width"].to_str().unwrap(), want.width.to_string());

    // Too small is refused with a message.
    recipe["work_size"] = json!(8);
    let (s, _, b) = send(&app, export(recipe)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&b).contains("work_size"));
}

#[tokio::test]
async fn crop_comes_before_the_steps() {
    let app = app(None, None);
    let original = fixture("baseline-444.jpg");
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    let mut recipe = sample_recipe();
    recipe["crop"] = json!({"x": 0.25, "y": 0.0, "w": 0.5, "h": 0.75});
    let export = |r: Value| {
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": r, "format": "png"}),
        )
    };

    // The same bytes as the CLI's run.
    let (s, _, b) = send(&app, export(recipe.clone())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let img = codec::decode(&original).unwrap();
    let core = Recipe {
        crop: Some(glitchrx_core::recipe::Crop {
            x: 0.25,
            y: 0.0,
            w: 0.5,
            h: 0.75,
        }),
        ..core_recipe()
    };
    let want = core.render(&img.raster).unwrap();
    let got = codec::decode(&b).unwrap().raster;
    assert_eq!(
        (got.width, got.height),
        (img.raster.width / 2, img.raster.height * 3 / 4)
    );
    assert_eq!(got.bytes, want.bytes);

    // A crop outside the photo is refused with a message.
    recipe["crop"] = json!({"x": 0.75, "y": 0.0, "w": 0.5, "h": 1.0});
    let (s, _, b) = send(&app, export(recipe)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&b).contains("crop"));
}

/// D-69: a crop of the result. The export is the whole render, framed;
/// previews, zoomed views and the mask view all show just the frame, and
/// a zoomed view is measured within it.
#[tokio::test]
async fn a_crop_of_the_result_frames_the_render() {
    let app = app(None, None);
    let original = fixture("baseline-420.jpg"); // 480 x 320
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    let mut recipe = sample_recipe();
    recipe["crop"] = json!({"x": 0.25, "y": 0.0, "w": 0.5, "h": 0.5});
    recipe["crop_result"] = json!(true);

    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": recipe, "format": "png"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let mut whole = codec::decode(&original).unwrap().raster;
    core_recipe().apply(&mut whole).unwrap();
    let framed = whole.crop(120, 0, 240, 160);
    assert_eq!(codec::decode(&b).unwrap().raster, framed);

    // A live preview shows the frame, filling the box.
    let (s, h, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": recipe, "max_w": 120, "max_h": 120}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (&h["x-width"], &h["x-height"]),
        (&"120".parse().unwrap(), &"80".parse().unwrap())
    );

    // A zoomed view: its shares and X-Crop are of the frame.
    let (s, h, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": recipe, "max_w": 4096, "max_h": 4096,
                   "crop": {"x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5}}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h["x-crop"], "120,80,120,80");
    let got = codec::decode(&b).unwrap().raster;
    let want = framed.crop(120, 80, 120, 80);
    let err = got
        .bytes
        .iter()
        .zip(&want.bytes)
        .map(|(a, b)| a.abs_diff(*b) as u64)
        .sum::<u64>()
        / got.bytes.len() as u64;
    assert!(err < 8, "mean error {err}");

    // The mask view lies on the preview: the same size.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/mask"),
            json!({"recipe": recipe, "step": 0, "max_w": 120, "max_h": 120}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let png = codec::decode(&b).unwrap().raster;
    assert_eq!((png.width, png.height), (120, 80));
}

/// Straighten and perspective on the result and on the photo: the export,
/// the live preview and a zoomed part all show the same tilted picture.
#[tokio::test]
async fn tilts_show_in_previews_zooms_and_exports() {
    let app = app(None, None);
    let original = fixture("baseline-420.jpg"); // 480 x 320
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    let photo = codec::decode(&original).unwrap().raster;
    for on in ["result", "photo"] {
        let frame = json!({"angle": 5.0, "vertical": 20.0, "on": on});
        let mut recipe = sample_recipe();
        recipe["frame"] = frame.clone();
        recipe["crop"] = json!({"x": 0.25, "y": 0.0, "w": 0.5, "h": 0.5});
        recipe["crop_result"] = json!(on == "result");
        let core = Recipe {
            frame: Some(serde_json::from_value(frame).unwrap()),
            crop: Some(serde_json::from_value(recipe["crop"].clone()).unwrap()),
            crop_result: on == "result",
            ..core_recipe()
        };
        let want = core.render(&photo).unwrap();

        let (s, _, b) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/export"),
                json!({"recipe": recipe, "format": "png"}),
            ),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        assert_eq!(codec::decode(&b).unwrap().raster, want, "{on}");

        let far = |a: &glitchrx_core::Raster, b: &glitchrx_core::Raster| {
            assert_eq!((a.width, a.height), (b.width, b.height));
            let sum: u64 = a
                .bytes
                .iter()
                .zip(&b.bytes)
                .map(|(x, y)| x.abs_diff(*y) as u64)
                .sum();
            sum as f64 / a.bytes.len() as f64
        };
        // The zoomed part, off by the JPEG only.
        let zoom = json!({"recipe": recipe, "max_w": 4096, "max_h": 4096,
                          "crop": {"x": 0.5, "y": 0.5, "w": 0.5, "h": 0.5}});
        let (s, _, b) = send(&app, post_json(&format!("/api/docs/{id}/preview"), zoom)).await;
        assert_eq!(s, StatusCode::OK);
        let part = codec::decode(&b).unwrap().raster;
        let err = far(&part, &want.crop(120, 80, 120, 80));
        assert!(err < 6.0, "{on}: {err}");
        // Before and after lie on each other: the original is tilted too.
        let before = json!({"recipe": recipe, "original": true, "max_w": 240, "max_h": 160});
        let (s, _, b) = send(&app, post_json(&format!("/api/docs/{id}/preview"), before)).await;
        assert_eq!(s, StatusCode::OK);
        let level = Recipe {
            steps: vec![],
            ..core
        };
        let err = far(
            &codec::decode(&b).unwrap().raster,
            &level.render(&photo).unwrap(),
        );
        assert!(err < 6.0, "{on}: {err}");
    }
}

#[tokio::test]
async fn guided_lines_answer_with_the_frame_that_stands_them_up() {
    let app = app(None, None);
    let ask = |what: &str, v: Value| {
        let app = app.clone();
        let uri = format!("/api/tilt/{what}");
        async move { send(&app, post_json(&uri, v)).await }
    };
    // A line leaning right at its foot is stood up; the turns are kept.
    let (s, _, b) = ask(
        "upright",
        json!({"frame": {"turns": 1, "on": "photo"}, "width": 300, "height": 200,
               "lines": [[150.0, 20.0, 160.0, 180.0]]}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let f = json_of(&b);
    assert_eq!((&f["turns"], &f["on"]), (&json!(1), &json!("photo")));
    assert!(f["angle"].as_f64().is_some_and(|a| a > 0.5), "{f}");
    for bad in [
        json!({"frame": {}, "width": 300, "height": 200, "lines": []}),
        json!({"frame": {"angle": 50}, "width": 300, "height": 200, "lines": [[0, 0, 1, 9]]}),
        json!({"frame": {}, "width": 0, "height": 200, "lines": [[0, 0, 1, 9]]}),
    ] {
        assert_eq!(ask("upright", bad).await.0, StatusCode::BAD_REQUEST);
    }
}

/// Save As may update a project of the same name, once asked (Phil,
/// 2026-11-25): the first try answers 409 with `X-Replaceable`, the second
/// with `replace` writes over it. Pictures and non-projects are never
/// replaced.
#[tokio::test]
async fn save_as_updates_a_project_once_asked() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("out")).unwrap();
    let app = app_with_settings(&home, None);
    let doc = upload(&app, "photo.jpg", fixture("baseline-444.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    let save = |name: &str, project: bool, replace: bool, recipe: Value| {
        post_json(
            &format!("/api/docs/{id}/save-to"),
            json!({"recipe": recipe, "format": "png", "project": project,
                   "replace": replace, "folder": "out", "name": name}),
        )
    };
    let (s, _, b) = send(&app, save("edit", true, false, sample_recipe())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let first = fs::read(home.join("out/edit.glrx")).unwrap();

    // Taken: asked about, not written.
    let mut changed = sample_recipe();
    changed["steps"][0]["params"]["decay"] = json!("0.3");
    let (s, _, b) = send(&app, save("edit", true, false, changed.clone())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(json_of(&b)["replaceable"], true);
    assert_eq!(json_of(&b)["file"], "edit.glrx");
    assert_eq!(fs::read(home.join("out/edit.glrx")).unwrap(), first);

    // Asked: updated, and it opens with the new steps.
    let (s, _, b) = send(&app, save("edit", true, true, changed)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let now = fs::read(home.join("out/edit.glrx")).unwrap();
    assert_ne!(now, first);
    let p = glitchrx_core::project::Project::from_bytes(&now).unwrap();
    assert_eq!(p.recipe.steps[0].params["decay"], "0.3");

    // A picture is replaced too, once asked (D-93); a project never
    // replaces a file that is not one, whatever its name.
    let (s, _, _) = send(&app, save("pic", false, false, sample_recipe())).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _, b) = send(&app, save("pic", false, false, sample_recipe())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(json_of(&b)["replaceable"], true);
    assert_eq!(json_of(&b)["file"], "pic.png");
    let (s, _, _) = send(&app, save("pic", false, true, sample_recipe())).await;
    assert_eq!(s, StatusCode::OK);
    fs::write(home.join("out/fake.glrx"), b"not a project").unwrap();
    let (s, _, b) = send(&app, save("fake", true, true, sample_recipe())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(json_of(&b)["replaceable"], false);
    assert_eq!(
        fs::read(home.join("out/fake.glrx")).unwrap(),
        b"not a project"
    );
}

#[tokio::test]
async fn saved_recipes_are_listed_read_and_offered_for_their_photo() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("out")).unwrap();
    let app = app_with_settings(&home, None);
    let (s, _, _) = send(
        &app,
        put_json("/api/settings", json!({"library": null, "export": "out"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let original = fixture("baseline-444.jpg");
    let doc = upload(&app, "IMG_7.jpg", original.clone()).await;
    assert_eq!(doc["recipes"], json!([]));
    let id = doc["id"].as_str().unwrap();

    // Saved under a name of its own: the recipe names the photo.
    let mut recipe = sample_recipe();
    recipe["source"] = json!("../../somewhere/IMG_7.jpg");
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save-to"),
            json!({"recipe": recipe, "format": "png", "folder": "out",
                   "name": "beach", "with_recipe": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let text = fs::read_to_string(home.join("out/beach.setlist.toml")).unwrap();
    assert!(text.contains("source = \"IMG_7.jpg\""), "{text}");
    // An older recipe (from before 0.4.0, so `.recipe.toml`), matched by
    // its export name; and one for another photo.
    fs::write(
        home.join("out/IMG_7-glitch-2.recipe.toml"),
        text.replace("source = \"IMG_7.jpg\"\n", ""),
    )
    .unwrap();
    fs::write(
        home.join("out/other.setlist.toml"),
        text.replace("IMG_7.jpg", "IMG_8.jpg"),
    )
    .unwrap();

    // The same photo opened again: both of its recipes are offered.
    let again = upload(&app, "IMG_7.jpg", original).await;
    let mut names: Vec<_> = again["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["IMG_7-glitch-2.recipe.toml", "beach.setlist.toml"]);

    // All three are listed, and one reads back as the GUI's recipe.
    let (_, _, b) = send(&app, get("/api/recipes")).await;
    assert_eq!(json_of(&b).as_array().unwrap().len(), 3);
    let (s, _, b) = send(
        &app,
        get("/api/recipe?place=export&path=beach.setlist.toml"),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["steps"][1]["effect"], "shift");
    assert_eq!(json_of(&b)["steps"][1]["seed"], "42");
    assert_eq!(json_of(&b)["source"], "IMG_7.jpg");

    // Nothing else is read: other files, other folders, unset folders.
    fs::write(home.join("out/notes.txt"), "secret").unwrap();
    for bad in [
        "place=export&path=notes.txt",
        "place=export&path=../.config/glitchrx/config.toml",
        "place=library&path=beach.setlist.toml",
    ] {
        let (s, _, _) = send(&app, get(&format!("/api/recipe?{bad}"))).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{bad}");
    }
}

#[tokio::test]
async fn histogram_of_the_picture_reaching_a_step() {
    let app = app(None, None);
    let doc = upload(&app, "photo.jpg", fixture("baseline-444.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    let ask = |step: usize| {
        post_json(
            &format!("/api/docs/{id}/histogram"),
            json!({"recipe": sample_recipe(), "step": step, "max_w": 120, "max_h": 120}),
        )
    };
    let (s, _, b) = send(&app, ask(0)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let h0 = json_of(&b);
    // 480 x 320 fitted into 120 x 120.
    let pixels = 120 * 80;
    for ch in ["red", "green", "blue", "luma"] {
        let counts = h0[ch].as_array().unwrap();
        assert_eq!(counts.len(), 256);
        assert_eq!(
            counts.iter().map(|v| v.as_u64().unwrap()).sum::<u64>(),
            pixels
        );
    }
    // After the first step the picture differs; past the last step is refused.
    let (_, _, b) = send(&app, ask(2)).await;
    assert_ne!(json_of(&b)["red"], h0["red"]);
    let (s, _, _) = send(&app, ask(3)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn projects_download_open_and_save_over_themselves() {
    use glitchrx_core::project::{self, Project};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("pics");
    fs::create_dir_all(&root).unwrap();
    let original = fixture("orient-6.jpg");
    fs::write(root.join("photo.jpg"), &original).unwrap();
    let app = app(Some(root.canonicalize().unwrap()), None);

    // A project downloaded from an uploaded photo carries it and the recipe.
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    assert!(doc["project"].is_null());
    let (s, h, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "tiff", "project": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(h[header::CONTENT_TYPE], project::MIMETYPE);
    assert!(
        h[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("photo-glitch.glrx")
    );
    let p = Project::from_bytes(&b).unwrap();
    assert_eq!(p.name, "photo.jpg");
    assert_eq!(p.recipe.steps.len(), 2);
    assert!(p.preview.is_some());
    assert_eq!(
        codec::decode(&p.original).unwrap().raster,
        codec::decode(&original).unwrap().raster
    );

    // Uploaded back, it opens as its original with its recipe.
    let opened = upload(&app, "edit.glrx", b.clone()).await;
    assert_eq!(opened["name"], "photo.jpg");
    assert_eq!(opened["project"], "edit.glrx");
    assert_eq!(opened["recipe"]["steps"].as_array().unwrap().len(), 2);
    assert_eq!(opened["recipe"]["steps"][0]["effect"], "echo");

    // In the library: listed, with the preview as its thumbnail.
    fs::write(root.join("edit.glrx"), &b).unwrap();
    let (_, _, l) = send(
        &app,
        Request::get("/api/browse?path=")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let names: Vec<_> = json_of(&l)["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["edit.glrx", "photo.jpg"]);
    let (s, _, t) = send(
        &app,
        Request::get("/api/thumb?path=edit.glrx")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(t.starts_with(&[0xFF, 0xD8]));

    // Opened from the library, saved next to it as a new project, then
    // over itself when asked.
    let (_, _, o) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "edit.glrx"})),
    )
    .await;
    let o = json_of(&o);
    let id = o["id"].as_str().unwrap();
    assert_eq!(o["path"], "edit.glrx");
    assert_eq!(o["recipes"], json!([]), "no continue-from for a project");
    let one_step = json!({"steps": [{"effect": "invert", "seed": "1", "params": {}}]});
    let (s, _, r) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": one_step, "format": "tiff", "project": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&r));
    assert_eq!(json_of(&r)["saved"], json!(["edit-glitch.glrx"]));
    assert_eq!(
        fs::read(root.join("edit.glrx")).unwrap(),
        b,
        "not replaced unasked"
    );
    let (s, _, r) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": one_step, "format": "tiff", "project": true, "replace": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&r));
    assert_eq!(json_of(&r)["saved"], json!(["edit.glrx"]));
    let replaced = Project::from_bytes(&fs::read(root.join("edit.glrx")).unwrap()).unwrap();
    assert_eq!(replaced.recipe.steps[0].effect, "invert");
    assert_eq!(
        replaced.original, p.original,
        "the photo inside is carried over"
    );

    // A photo is never replaced, and a picture never replaces a project.
    let (_, _, ph) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "photo.jpg"})),
    )
    .await;
    let pid = json_of(&ph)["id"].as_str().unwrap().to_string();
    for (doc, body) in [
        (
            &pid,
            json!({"recipe": one_step, "format": "tiff", "project": true, "replace": true}),
        ),
        (
            &id.to_string(),
            json!({"recipe": one_step, "format": "tiff", "replace": true}),
        ),
    ] {
        let (s, _, _) = send(&app, post_json(&format!("/api/docs/{doc}/save"), body)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
    }
    assert_eq!(fs::read(root.join("photo.jpg")).unwrap(), original);

    // Not a project, though named like one.
    let (s, _, _) = send(
        &app,
        Request::post("/api/docs?name=x.glrx")
            .body(Body::from(&b"PK\x03\x04junk"[..]))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn the_launch_file_opens_by_its_path() {
    // The app passes the file it was started with to its window, which
    // opens it as it would a file chosen in the Open dialog (D-106).
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("edit.glrx");
    fs::write(&path, fixture("project-v1.glrx")).unwrap();
    let app = router(AppState::new(None, None).with_desktop(KEY.into()));
    let open = json!({"path": path.to_str().unwrap()});
    let (s, _, b) = send(&app, as_app(post_json("/api/desktop/open", open))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let doc = json_of(&b);
    assert_eq!(doc["project"], "edit.glrx");
    assert_eq!(doc["name"], "orient-6.jpg");
    assert_eq!(doc["recipe"]["steps"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn new_folders_are_made_only_under_home_and_never_reused() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("Pictures")).unwrap();
    fs::create_dir_all(tmp.path().join("outside")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path().join("outside"), home.join("out")).unwrap();
    let home = home.canonicalize().unwrap();
    let app = app_with_settings(&home, None);
    let make =
        |path: &str, name: &str| post_json("/api/folders", json!({ "path": path, "name": name }));

    // Made, and listed so the browser can open it.
    let (s, _, b) = send(&app, make("Pictures", "projects")).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["path"], "Pictures/projects");
    assert!(home.join("Pictures/projects").is_dir());

    // A taken name is refused, not reused.
    let (s, _, _) = send(&app, make("Pictures", "projects")).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Names that are not one plain name.
    for bad in ["", "  ", "a/b", "../escape", ".hidden", "a\\b"] {
        let (s, _, _) = send(&app, make("Pictures", bad)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad:?}");
    }
    // Places outside home, directly or through a symlink.
    for path in ["..", "../outside", "out", "missing"] {
        let (s, _, _) = send(&app, make(path, "x")).await;
        assert_ne!(s, StatusCode::OK, "{path:?}");
    }
    assert!(!tmp.path().join("outside/x").exists());
    assert!(!tmp.path().join("x").exists());
}

/// Named masks and pieces (0.12.0) reach the page and come back whole.
#[tokio::test]
async fn named_masks_and_pieces_travel_through_json_and_toml() {
    let app = app_without_presets();
    let text = include_str!("../../glitchrx-core/tests/collage.toml");
    let text = text.replace("pieces = [1]", "pieces = [1]\norder = [[1, 2], [1, 1]]");
    let from_toml = |text: String| {
        Request::post("/api/recipe/from-toml")
            .body(Body::from(text))
            .unwrap()
    };
    let (s, _, page) = send(&app, from_toml(text.to_string())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&page));
    let page = json_of(&page);
    assert_eq!(page["masks"][0]["name"], "Figure");
    assert_eq!(page["pieces"][0]["copy"].as_array().unwrap().len(), 2);
    assert_eq!(page["steps"][0]["pieces"], json!([1]));
    assert_eq!(page["steps"][0]["order"], json!([[1, 2], [1, 1]]));
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", page.clone())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&toml));
    let toml = String::from_utf8(toml).unwrap();
    assert!(toml.contains("version = 15"), "{toml}");
    let (_, _, back) = send(&app, from_toml(toml)).await;
    assert_eq!(json_of(&back), page);
}

/// A collage's piece, cut out for the page to drag: placed on the photo, with
/// a crop or without, and nothing for an outline that covers nothing.
#[tokio::test]
async fn a_piece_is_cut_out_where_it_lies_on_the_photo() {
    let app = app_without_presets();
    let jpeg = fixture("baseline-420.jpg");
    let doc = upload(&app, "photo.jpg", jpeg).await;
    let url = format!("/api/docs/{}/cutout", doc["id"].as_str().unwrap());
    let ask = |crop: Value, center: Value, step: usize, piece: usize| {
        let mut recipe = json!({
            "encoding": "u8",
            "masks": [{"name": "Cut", "op": [
                {"shape": "rect", "center": center, "size": [0.25, 0.25]}]}],
            "pieces": [{"mask": 1, "center": center, "copy": [{"offset": [0.1, 0.1]}]}],
            "steps": [{"effect": "collage", "seed": "1", "params": {}, "pieces": [1]}]});
        if !crop.is_null() {
            recipe["crop"] = crop;
        }
        json!({"recipe": recipe, "step": step, "piece": piece, "max_w": 400, "max_h": 400})
    };
    let place = |h: &axum::http::HeaderMap| -> Vec<f64> {
        let v = h["x-place"].to_str().unwrap();
        v.split(',').map(|n| n.parse().unwrap()).collect()
    };
    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02);
    let whole = ask(Value::Null, json!([0.5, 0.5]), 0, 1);
    let (s, h, png) = send(&app, post_json(&url, whole)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&png));
    assert!(png.starts_with(b"\x89PNG"));
    let at = place(&h);
    assert!((at[0] + at[2] / 2.0 - 0.5).abs() < 0.02, "{at:?}");
    assert!((at[1] + at[3] / 2.0 - 0.5).abs() < 0.02, "{at:?}");
    // Asked for smaller, it lies in the same place, and the photo is gone from
    // what is clear, as beside an ellipse in its box.
    let (w, _, _) = rgba(&png);
    let mut small = ask(Value::Null, json!([0.5, 0.5]), 0, 1);
    small["long"] = json!(100);
    small["recipe"]["masks"][0]["op"][0]["shape"] = json!("ellipse");
    let (s, h, png) = send(&app, post_json(&url, small)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&png));
    assert!(near(&place(&h), &at), "{:?} {at:?}", place(&h));
    let (less, _, pixels) = rgba(&png);
    assert!(less.abs_diff(w / 4) <= 1, "{less} of {w}");
    assert_eq!(pixels[..4], [0; 4]);
    assert!(pixels.chunks_exact(4).any(|p| p[3] == 255));
    // Cropped around it, it lies on the same part of the photo.
    let crop = json!({"x": 0.25, "y": 0.2, "w": 0.6, "h": 0.65});
    let (s, h, _) = send(&app, post_json(&url, ask(crop, json!([0.5, 0.5]), 0, 1))).await;
    assert_eq!(s, StatusCode::OK);
    assert!(near(&place(&h), &at), "{:?} {at:?}", place(&h));
    // Cropped away, there is nothing to drag.
    let crop = json!({"x": 0.7, "y": 0.7, "w": 0.3, "h": 0.3});
    let (s, _, _) = send(&app, post_json(&url, ask(crop, json!([0.2, 0.2]), 0, 1))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    for (step, piece) in [(0, 2), (3, 1)] {
        let bad = ask(Value::Null, json!([0.5, 0.5]), step, piece);
        let (s, _, _) = send(&app, post_json(&url, bad)).await;
        assert!(s.is_client_error(), "{s}");
    }
}

#[tokio::test]
async fn pull_strokes_travel_through_json_and_toml() {
    let app = app_without_presets();
    let recipe = json!({
        "encoding": "u8",
        "channels": 1,
        "steps": [{
            "effect": "pull",
            "seed": "0",
            "params": { "sampling": "smooth" },
            "pull": [
                { "size": 0.2, "strength": 0.7, "points": [0.3, 0.5, 0.6, 0.5], "brush": 1 },
                { "size": 0.1, "from": [0.4, 0.4], "to": [0.45, 0.4] },
                { "size": 0.3, "strength": 0.5, "points": [0.2, 0.2] }
            ]
        }]
    });
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", recipe.clone())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&toml));
    let toml = String::from_utf8(toml).unwrap();
    assert!(
        toml.contains("[[jam.pull]]") && toml.contains("version = 7"),
        "{toml}"
    );
    let (s, _, back) = send(
        &app,
        Request::post("/api/recipe/from-toml")
            .body(Body::from(toml))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let back = json_of(&back);
    assert_eq!(back["steps"][0]["pull"], recipe["steps"][0]["pull"]);
    // A page from before D-68 sends its pins apart; they run last.
    let mut old = recipe.clone();
    old["steps"][0]["pull"] = json!([recipe["steps"][0]["pull"][0]]);
    old["steps"][0]["pin"] = json!([recipe["steps"][0]["pull"][1]]);
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", old)).await;
    assert_eq!(s, StatusCode::OK);
    let toml = String::from_utf8(toml).unwrap();
    assert_eq!(toml.matches("[[jam.pull]]").count(), 2, "{toml}");
    assert!(toml.find("from = ").unwrap() > toml.find("points = ").unwrap());
    // Strokes on another effect, or placement on a pull, are refused.
    let mut bad = recipe.clone();
    bad["steps"][0]["effect"] = json!("echo");
    bad["steps"][0]["params"] = json!({});
    let (s, _, _) = send(&app, post_json("/api/recipe/to-toml", bad)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// A picture made from a project is named after the project (as an editor
/// exports poster.psd to poster.jpg), wherever it goes; a new project from
/// it takes the photo's -glitch name. A taken name is still suggested: the
/// save asks about it (D-93).
#[tokio::test]
async fn pictures_from_a_project_take_its_name() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("jpeg")).unwrap();
    let app = app_with_settings(&home, None);
    let photo = upload(&app, "IMG_1.jpg", fixture("baseline-444.jpg")).await;
    let pid = photo["id"].as_str().unwrap();
    let (_, _, proj) = send(
        &app,
        post_json(
            &format!("/api/docs/{pid}/export"),
            json!({"recipe": sample_recipe(), "format": "tiff", "project": true}),
        ),
    )
    .await;
    let doc = upload(&app, "IMG_1-glitch-2.glrx", proj.to_vec()).await;
    let id = doc["id"].as_str().unwrap();
    let suggest = |body: serde_json::Value| {
        let app = app.clone();
        async move {
            let (_, _, b) = send(&app, post_json(&format!("/api/docs/{id}/suggest"), body)).await;
            json_of(&b)["name"].as_str().unwrap().to_string()
        }
    };
    assert_eq!(
        suggest(json!({"folder": "jpeg", "format": "jpeg"})).await,
        "IMG_1-glitch-2"
    );
    fs::write(home.join("jpeg/IMG_1-glitch-2.jpg"), b"x").unwrap();
    assert_eq!(
        suggest(json!({"folder": "jpeg", "format": "jpeg"})).await,
        "IMG_1-glitch-2"
    );
    assert_eq!(
        suggest(json!({"folder": "jpeg", "format": "jpeg", "project": true})).await,
        "IMG_1-glitch",
        "a new project: the photo's -glitch name"
    );
    // Download: the project's name too.
    let (s, h, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "png"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        h[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("IMG_1-glitch-2.png")
    );
}

/// Download links: the export waits behind `/api/downloads/{id}/{name}`,
/// named as typed, and the link needs no cookie (Firefox on iOS fetches
/// it outside the page). Everything else still needs the token.
#[tokio::test]
async fn download_links_carry_the_name_and_their_own_secret() {
    let app = app(None, Some("s3cret"));
    let cookie = "glitchrx_token=s3cret";
    let with_cookie = |mut r: Request<Body>| {
        r.headers_mut()
            .insert(header::COOKIE, cookie.parse().unwrap());
        r
    };
    let (s, _, b) = send(
        &app,
        with_cookie(
            Request::post("/api/docs?name=photo.jpg")
                .body(Body::from(fixture("baseline-444.jpg")))
                .unwrap(),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let id = json_of(&b)["id"].as_str().unwrap().to_string();
    let export = |body: Value| {
        let app = app.clone();
        let req = with_cookie(post_json(&format!("/api/docs/{id}/export"), body));
        async move { send(&app, req).await }
    };

    // The typed name, with the format's extension added.
    let (s, _, b) = export(json!({"recipe": sample_recipe(), "format": "png",
        "file_name": "my shot", "link": true}))
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let link = json_of(&b);
    assert_eq!(link["name"], "my shot.png");
    let url = link["url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/api/downloads/") && url.ends_with("/my%20shot.png"));

    // Fetched without the cookie, twice.
    for _ in 0..2 {
        let (s, h, body) = send(&app, get(&url)).await;
        assert_eq!(s, StatusCode::OK);
        let cd = h[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(cd.contains("filename*=UTF-8''my%20shot.png"), "{cd}");
        assert_eq!(h[header::CONTENT_TYPE], "image/png");
        assert!(body.starts_with(b"\x89PNG"));
    }
    // A made-up id is not found; the bare prefix gives nothing away.
    let (s, _, _) = send(
        &app,
        get("/api/downloads/0123456789abcdef0123456789abcdef/x.png"),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Making a link needs the token.
    let (s, _, _) = send(
        &app,
        Request::post("/api/downloads?name=r.setlist.toml")
            .body(Body::from("x"))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // No name typed: the automatic one. A name with folders: refused.
    let (_, _, b) =
        export(json!({"recipe": sample_recipe(), "format": "jpeg", "link": true})).await;
    assert_eq!(json_of(&b)["name"], "photo-glitch.jpg");
    let (s, _, _) = export(json!({"recipe": sample_recipe(), "format": "png",
        "file_name": "../up", "link": true}))
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Suggested for a download (no folder): the same automatic name.
    let (s, _, b) = send(
        &app,
        with_cookie(post_json(
            &format!("/api/docs/{id}/suggest"),
            json!({"format": "png"}),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["name"], "photo-glitch");

    // A file made in the page (the recipe) gets a link of its own.
    let (s, _, b) = send(
        &app,
        with_cookie(
            Request::post("/api/downloads?name=photo-glitch.setlist.toml")
                .header(header::CONTENT_TYPE, "application/toml")
                .body(Body::from("version = 5\n"))
                .unwrap(),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let url = json_of(&b)["url"].as_str().unwrap().to_string();
    let (s, h, body) = send(&app, get(&url)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "application/toml");
    assert_eq!(body, b"version = 5\n");
}

/// Save next to original with a typed name: that name, then -1, -2, ...;
/// a recipe beside it must be free too. Nothing is overwritten.
#[tokio::test]
async fn save_next_to_original_takes_a_typed_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("pics");
    fs::create_dir_all(root.join("trip")).unwrap();
    fs::write(root.join("trip/photo.jpg"), fixture("baseline-444.jpg")).unwrap();
    // Taken by a recipe alone: the picture name is free but its recipe is not.
    fs::write(root.join("trip/mine-1.setlist.toml"), "x").unwrap();
    let app = app(Some(root.canonicalize().unwrap()), None);
    let (_, _, b) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "trip/photo.jpg"})),
    )
    .await;
    let id = json_of(&b)["id"].as_str().unwrap().to_string();
    let save = json!({"recipe": sample_recipe(), "format": "png",
        "with_recipe": true, "file_name": "mine"});
    let (s, _, b) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save"), save.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["saved"][0], "trip/mine.png");
    // Again: asked about (D-93), and Keep both takes the next free name.
    let (s, h, _) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save"), save.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(h["x-taken"], "1");
    let mut keep = save.clone();
    keep["taken"] = json!("keep_both");
    let (s, _, b) = send(&app, post_json(&format!("/api/docs/{id}/save"), keep)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["saved"][0], "trip/mine-2.png");
    assert_eq!(
        fs::read_to_string(root.join("trip/mine-1.setlist.toml")).unwrap(),
        "x"
    );
}

/// D-93: saving again suggests the same name and asks; Replace writes over
/// the export and its setlist, Keep both takes `-1`, a check renders
/// nothing, and the open photo's own file is never offered or replaced,
/// even through a symlink or a hard link.
#[tokio::test]
async fn saving_again_keeps_the_name_and_asks() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("pics");
    fs::create_dir_all(&root).unwrap();
    let original = fixture("baseline-444.jpg");
    fs::write(root.join("photo.jpg"), &original).unwrap();
    let app = app(Some(root.canonicalize().unwrap()), None);
    let open = |path: &'static str| {
        let app = app.clone();
        async move {
            let (_, _, b) = send(&app, post_json("/api/docs/open", json!({"path": path}))).await;
            json_of(&b)["id"].as_str().unwrap().to_string()
        }
    };
    let id = open("photo.jpg").await;
    let suggest = || {
        let app = app.clone();
        let id = id.clone();
        async move {
            let (_, _, b) = send(
                &app,
                post_json(&format!("/api/docs/{id}/suggest"), json!({"format": "png"})),
            )
            .await;
            json_of(&b)["name"].as_str().unwrap().to_string()
        }
    };
    let save = |name: &str, taken: Option<&str>, recipe: Value| {
        let mut v =
            json!({"recipe": recipe, "format": "png", "with_recipe": true, "file_name": name});
        if let Some(t) = taken {
            v["taken"] = json!(t);
        }
        post_json(&format!("/api/docs/{id}/save"), v)
    };

    // First: NAME-glitch, written, then remembered.
    assert_eq!(suggest().await, "photo-glitch");
    let (s, _, b) = send(&app, save("mine", None, sample_recipe())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(suggest().await, "mine");
    let first = fs::read(root.join("mine.png")).unwrap();

    // Again, changed: asked, nothing written; a check renders nothing.
    let mut changed = sample_recipe();
    changed["steps"][0]["params"]["decay"] = json!("0.3");
    let (s, _, b) = send(&app, save("mine", None, changed.clone())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(json_of(&b)["replaceable"], true);
    assert_eq!(json_of(&b)["file"], "mine.png");
    assert_eq!(fs::read(root.join("mine.png")).unwrap(), first);
    let mut check =
        json!({"recipe": changed, "format": "png", "file_name": "fresh", "check": true});
    let (s, _, _) = send(
        &app,
        post_json(&format!("/api/docs/{id}/save"), check.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert!(!root.join("fresh.png").exists());
    check["file_name"] = json!("mine");
    let (s, _, _) = send(&app, post_json(&format!("/api/docs/{id}/save"), check)).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Replace: the picture and its setlist, both new.
    let (s, _, _) = send(&app, save("mine", Some("replace"), changed.clone())).await;
    assert_eq!(s, StatusCode::OK);
    assert_ne!(fs::read(root.join("mine.png")).unwrap(), first);
    assert!(
        fs::read_to_string(root.join("mine.setlist.toml"))
            .unwrap()
            .contains("0.3")
    );

    // Keep both: -1, remembered.
    let (s, _, b) = send(&app, save("mine", Some("keep_both"), changed.clone())).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["saved"][0], "mine-1.png");
    assert_eq!(suggest().await, "mine-1");

    // The open photo's own file: asked about, but never replaceable,
    // directly or through links; Keep both still works.
    let png = codec::encode(&codec::decode(&original).unwrap().raster, Format::Png, None).unwrap();
    fs::write(root.join("own.png"), &png).unwrap();
    let own = open("own.png").await;
    // Its own name is not suggested for it (nor would it be offered).
    let (_, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{own}/suggest"),
            json!({"format": "png"}),
        ),
    )
    .await;
    assert_eq!(json_of(&b)["name"], "own-glitch");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("own.png"), root.join("link.png")).unwrap();
    fs::hard_link(root.join("own.png"), root.join("hard.png")).unwrap();
    let mut names = vec!["own", "hard"];
    if cfg!(unix) {
        names.push("link");
    }
    for name in names {
        let body = |taken: &str| {
            post_json(
                &format!("/api/docs/{own}/save"),
                json!({"recipe": sample_recipe(), "format": "png", "file_name": name, "taken": taken}),
            )
        };
        let (s, _, b) = send(&app, body("replace")).await;
        assert_eq!(s, StatusCode::CONFLICT, "{name}");
        assert_eq!(json_of(&b)["replaceable"], false, "{name}");
        let (s, _, b) = send(&app, body("keep_both")).await;
        assert_eq!(s, StatusCode::OK, "{name}");
        assert_eq!(json_of(&b)["saved"][0], format!("{name}-1.png"));
    }
    assert_eq!(fs::read(root.join("own.png")).unwrap(), png);
    // A photo that is itself an export: its own name would be the
    // suggestion, so the next free one is.
    fs::write(root.join("x-glitch.png"), &png).unwrap();
    let x = open("x-glitch.png").await;
    let (_, _, b) = send(
        &app,
        post_json(&format!("/api/docs/{x}/suggest"), json!({"format": "png"})),
    )
    .await;
    assert_eq!(json_of(&b)["name"], "x-glitch-1");
    assert_eq!(fs::read(root.join("photo.jpg")).unwrap(), original);
}

/// The remembered name belongs to its photo: switching photos and back
/// keeps each one's.
#[tokio::test]
async fn each_photo_remembers_its_own_export_name() {
    let app = app(None, None);
    let a = upload(&app, "a.jpg", fixture("baseline-444.jpg")).await;
    let b = upload(&app, "b.jpg", fixture("baseline-444.jpg")).await;
    let (a, b) = (a["id"].as_str().unwrap(), b["id"].as_str().unwrap());
    for (id, name) in [(a, "first"), (b, "second")] {
        let (s, _, _) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/export"),
                json!({"recipe": sample_recipe(), "format": "png", "file_name": name}),
            ),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
    }
    for (id, name) in [(a, "first"), (b, "second")] {
        let (_, _, body) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/suggest"),
                json!({"format": "jpeg"}),
            ),
        )
        .await;
        assert_eq!(json_of(&body)["name"], name);
    }
}

/// What the question names is exactly what Replace writes over (Phil,
/// 2026-12-01: a page asked about `IMG-glitch.glrx` while the file at risk
/// was `IMG-glitch.jpg`). For every picture format and a project, through
/// Save As and Save next to original: the 409 names the file, with the
/// extension that is on disk; Replace then writes that very file, in the
/// format asked for, and nothing else. A name spelled `.jpeg` stays
/// `.jpeg`. A clash on the setlist alone names the setlist. And the answer
/// never carries the old `X-Replaceable` header, which pages from before
/// D-93 read as "a project of this name".
#[tokio::test]
async fn the_question_names_the_file_replace_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("out")).unwrap();
    fs::write(home.join("photo.jpg"), fixture("baseline-444.jpg")).unwrap();
    let app = app_with_settings(&home, Some(home.canonicalize().unwrap()));
    let (_, _, b) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "photo.jpg"})),
    )
    .await;
    let id = json_of(&b)["id"].as_str().unwrap().to_string();

    // (format, project, typed name, file on disk, its first bytes)
    let cases: [(&str, bool, &str, &str, &[u8]); 6] = [
        ("jpeg", false, "a-glitch", "a-glitch.jpg", &[0xFF, 0xD8]),
        ("jpeg", false, "spelled.jpeg", "spelled.jpeg", &[0xFF, 0xD8]),
        ("png", false, "b-glitch", "b-glitch.png", b"\x89PNG"),
        ("tiff", false, "c-glitch", "c-glitch.tif", b"II*\0"),
        ("webp", false, "d-glitch", "d-glitch.webp", b"RIFF"),
        ("png", true, "e-glitch", "e-glitch.glrx", b"PK"),
    ];
    // Save As into a folder, and Save next to original (the home folder).
    for (route, dir) in [("save-to", home.join("out")), ("save", home.clone())] {
        for (format, project, typed, file, magic) in cases {
            let body = |taken: Option<&str>| {
                // Replace sends changed jams, so its file differs.
                let mut recipe = sample_recipe();
                if taken.is_some() {
                    recipe["steps"][0]["params"]["decay"] = json!("0.3");
                }
                let mut v = json!({"recipe": recipe, "format": format, "project": project,
                    "with_recipe": true});
                if route == "save-to" {
                    v["folder"] = json!("out");
                    v["name"] = json!(typed);
                } else {
                    v["file_name"] = json!(typed);
                }
                if let Some(t) = taken {
                    v["taken"] = json!(t);
                }
                post_json(&format!("/api/docs/{id}/{route}"), v)
            };
            let what = format!("{route} {format} project={project} {typed}");
            let (s, _, b) = send(&app, body(None)).await;
            assert_eq!(s, StatusCode::OK, "{what}: {}", String::from_utf8_lossy(&b));
            let written = dir.join(file);
            assert!(written.is_file(), "{what}: {file} written");
            let first = fs::read(&written).unwrap();
            assert!(first.starts_with(magic), "{what}: {file} is {format}");

            // Again: the question names that file, by its name on disk.
            let (s, h, b) = send(&app, body(None)).await;
            assert_eq!(s, StatusCode::CONFLICT, "{what}");
            assert_eq!(h["x-taken"], "1", "{what}");
            assert!(h.get("x-replaceable").is_none(), "{what}: no old header");
            let asked = json_of(&b);
            assert_eq!(asked["file"], file, "{what}: the name asked about");
            assert_eq!(asked["replaceable"], true, "{what}");
            assert!(asked["error"].as_str().unwrap().contains(file), "{what}");

            // Replace: that file, and only it, changes; same format.
            let before: Vec<_> = fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            let (s, _, b) = send(&app, body(Some("replace"))).await;
            assert_eq!(s, StatusCode::OK, "{what}: {}", String::from_utf8_lossy(&b));
            let saved = json_of(&b)["saved"][0].as_str().unwrap().to_string();
            assert!(
                saved.ends_with(&format!("/{file}")) || saved == file,
                "{what}: wrote {saved}"
            );
            let now = fs::read(&written).unwrap();
            assert_ne!(now, first, "{what}: rewritten");
            assert!(now.starts_with(magic), "{what}: still {format}");
            let after: Vec<_> = fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(before.len(), after.len(), "{what}: no new files");
        }
    }

    // Only the setlist is in the way: the question names the setlist.
    fs::write(home.join("out/lonely.setlist.toml"), "x").unwrap();
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save-to"),
            json!({"recipe": sample_recipe(), "format": "png", "with_recipe": true,
                   "folder": "out", "name": "lonely"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(json_of(&b)["file"], "lonely.setlist.toml");
}

/// Save over (D-96): after a save on the server, Export can save over that
/// file with the page's current jams, in the format and settings it was
/// saved with (whatever the sheet shows now), setlist and all, without
/// asking. A download is not a place to save over, and before any save
/// there is nothing to save over.
#[tokio::test]
async fn save_over_writes_the_last_saved_file_the_same_way() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("out")).unwrap();
    fs::write(home.join("photo.jpg"), fixture("baseline-444.jpg")).unwrap();
    let app = app_with_settings(&home, Some(home.canonicalize().unwrap()));
    let (_, _, b) = send(
        &app,
        post_json("/api/docs/open", json!({"path": "photo.jpg"})),
    )
    .await;
    let id = json_of(&b)["id"].as_str().unwrap().to_string();
    let last = || {
        let app = app.clone();
        let id = id.clone();
        async move {
            let (s, _, b) = send(
                &app,
                Request::get(format!("/api/docs/{id}/last-save"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            json_of(&b)
        }
    };
    let over = |recipe: Value| {
        post_json(
            &format!("/api/docs/{id}/save-over"),
            json!({"recipe": recipe}),
        )
    };

    // Nothing yet; a download does not count.
    assert_eq!(last().await, Value::Null);
    let (s, _, _) = send(&app, over(sample_recipe())).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "png", "file_name": "down"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(last().await, Value::Null);

    // Save As: JPEG at quality 40, 20 pixels long, with its setlist.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save-to"),
            json!({"recipe": sample_recipe(), "format": "jpeg", "quality": 40,
                   "with_recipe": true, "folder": "out", "name": "mine",
                   "print": {"inches": 2.0, "dpi": 10.0}}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        last().await,
        json!({"file": "mine.jpg", "folder": "~/out", "format": "jpeg", "project": false})
    );
    let first = fs::read(home.join("out/mine.jpg")).unwrap();
    // The size is the file's alone: the setlist has no paper.
    let long = |bytes: &[u8]| {
        let r = glitchrx_core::codec::decode(bytes).unwrap().raster;
        r.width.max(r.height)
    };
    assert_eq!(long(&first), 20);
    let setlist = fs::read_to_string(home.join("out/mine.setlist.toml")).unwrap();
    assert!(!setlist.contains("[paper]"), "{setlist}");

    // Save over with changed jams: the same file, still a JPEG at the same
    // quality (the same jams give the same bytes as the first save).
    let mut changed = sample_recipe();
    changed["steps"][0]["params"]["decay"] = json!("0.3");
    let (s, _, b) = send(&app, over(changed)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        json_of(&b)["saved"],
        json!(["~/out/mine.jpg", "~/out/mine.setlist.toml"])
    );
    let now = fs::read(home.join("out/mine.jpg")).unwrap();
    assert!(now.starts_with(&[0xFF, 0xD8]));
    assert_eq!(long(&now), 20);
    assert_ne!(now, first);
    assert!(
        fs::read_to_string(home.join("out/mine.setlist.toml"))
            .unwrap()
            .contains("0.3")
    );
    let (s, _, _) = send(&app, over(sample_recipe())).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        fs::read(home.join("out/mine.jpg")).unwrap(),
        first,
        "same jams, same settings"
    );
    let files = fs::read_dir(home.join("out")).unwrap().count();
    assert_eq!(files, 2, "nothing new beside it");

    // Next to the original, as a project: the place moves with it.
    let (s, _, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/save"),
            json!({"recipe": sample_recipe(), "format": "png", "project": true, "file_name": "work"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let l = last().await;
    assert_eq!(l["file"], "work.glrx");
    assert_eq!(l["project"], true);
    let (s, _, b) = send(&app, over(sample_recipe())).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert!(glitchrx_core::io::is_project_file(&home.join("work.glrx")));
}

/// 16 bits (D-97): a 16-bit TIFF says so, a setlist with `depth: 16`
/// exports TIFF and PNG at 16 bits, exactly as the CLI renders it, and
/// JPEG at 8; without it, the export is 8-bit as before.
#[tokio::test]
async fn sixteen_bit_photos_export_at_sixteen_bits() {
    let app = app(None, None);
    let original = fixture("rgb16.tif");
    let doc = upload(&app, "wide.tif", original.clone()).await;
    assert_eq!(doc["depth"], 16);
    let id = doc["id"].as_str().unwrap();
    let mut recipe = json!({
        "encoding": "u8",
        "depth": 16,
        "steps": [
            {"effect": "levels", "seed": "1", "params": {"black": "20", "gamma": "1.3"}},
            {"effect": "echo", "seed": "2", "params": {}}
        ]
    });
    let export = |r: &Value, format: &str| {
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": r, "format": format}),
        )
    };
    let img = codec::decode(&original).unwrap();
    let core = Recipe {
        depth: glitchrx_core::raster::Depth::Sixteen,
        steps: vec![
            Step::new("levels", "black=20,gamma=1.3", 1).unwrap(),
            Step::new("echo", "", 2).unwrap(),
        ],
        ..Recipe::default()
    };
    let want = core.render_image(&img).unwrap();
    let glitchrx_core::raster::Picture::Sixteen(want) = want else {
        panic!("a 16-bit render");
    };
    for format in ["tiff", "png"] {
        let (s, _, b) = send(&app, export(&recipe, format)).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        assert_eq!(
            codec::decode(&b).unwrap().wide.as_ref(),
            Some(&want),
            "{format}"
        );
    }
    let (_, _, b) = send(&app, export(&recipe, "jpeg")).await;
    assert!(codec::decode(&b).unwrap().wide.is_none());
    // The preview is shown at 8 bits, whatever the depth.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": recipe, "max_w": 100, "max_h": 100}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    recipe.as_object_mut().unwrap().remove("depth");
    let (_, _, b) = send(&app, export(&recipe, "tiff")).await;
    assert!(codec::decode(&b).unwrap().wide.is_none());
}

/// A raw fixture (`just raw-fixtures`), or none, with a note.
fn raw_fixture(name: &str) -> Option<Vec<u8>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/raw")
        .join(name);
    let b = fs::read(&path).ok();
    if b.is_none() {
        eprintln!("skipped: {name} is missing (run `just raw-fixtures`)");
    }
    b
}

/// A raw opens at 16 bits (D-98); a setlist's `[develop]` table develops
/// it anew under the same id; DNG goes out as a raw DNG when nothing
/// changes it and as a linear DNG otherwise, and a project carries it.
#[tokio::test]
async fn raws_open_develop_and_export_as_dng() {
    let Some(original) = raw_fixture("EOS_6D_RAW.CR2") else {
        return;
    };
    let app = app(None, None);
    let doc = upload(&app, "IMG_1.CR2", original.clone()).await;
    assert_eq!(doc["format"], "cr2");
    assert_eq!(doc["depth"], 16);
    let id = doc["id"].as_str().unwrap();
    let export = |r: &Value, format: &str| {
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": r, "format": format}),
        )
    };
    // Fresh, it says today's developing; a recipe that does not say has the
    // first look, as every setlist from before versions were recorded.
    let today = glitchrx_core::raw::as_shot();
    assert_eq!(doc["developing"], today.version);
    let first = glitchrx_core::raw::unrecorded();
    let as_shot = codec::decode_developed(&original, &first).unwrap();

    // Nothing changes it: the sensor's data, as a raw DNG.
    let plain = json!({"encoding": "u8", "depth": 16, "steps": []});
    let (s, _, b) = send(&app, export(&plain, "dng")).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        b,
        glitchrx_core::raw::raw_dng(&original, "IMG_1.CR2", false).unwrap()
    );

    // Brighter through [develop]: the doc is developed anew, and a TIFF
    // shows it.
    let lit = json!({"encoding": "u8", "depth": 16, "develop": {"exposure": 1.0}, "steps": []});
    let (s, _, b) = send(&app, export(&lit, "tiff")).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let brighter = glitchrx_core::raw::Develop {
        exposure: 1.0,
        ..first
    };
    let want = codec::decode_developed(&original, &brighter).unwrap();
    assert_eq!(codec::decode(&b).unwrap().wide, want.wide);
    // And back as shot.
    let (_, _, b) = send(&app, export(&plain, "tiff")).await;
    assert_eq!(codec::decode(&b).unwrap().wide, as_shot.wide);
    // As the page asks for one opened fresh, and the doc still says so.
    let fresh =
        json!({"encoding": "u8", "depth": 16, "develop": {"version": today.version}, "steps": []});
    let (_, _, b) = send(&app, export(&fresh, "tiff")).await;
    assert_eq!(
        codec::decode(&b).unwrap().wide,
        codec::decode(&original).unwrap().wide
    );
    let (_, _, b) = send(&app, get(&format!("/api/docs/{id}"))).await;
    let info: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(info["developing"], today.version);

    // With a jam: a linear DNG of the render, the camera named.
    let jam = json!({"encoding": "u8", "depth": 16, "work_size": 800,
        "steps": [{"effect": "echo", "seed": "2", "params": {}}]});
    let (s, _, b) = send(&app, export(&jam, "dng")).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(Format::sniff(&b), Some(Format::Dng));
    assert_eq!(glitchrx_core::raw::probe(&b).unwrap().model, "EOS 6D");
    let back = codec::decode(&b).unwrap();
    assert_eq!(back.raster.width.max(back.raster.height), 800);

    // A project carries the raw.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": lit, "format": "tiff", "project": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let p = glitchrx_core::project::Project::from_bytes(&b).unwrap();
    assert_eq!(p.recipe.develop, Some(brighter));
    assert_eq!(Format::sniff(&p.original), Some(Format::Cr2));

    // A fresh raw's project records the look it was made with. An old one
    // says nothing, and opens with its own.
    for (recipe, version) in [(&fresh, today.version), (&plain, first.version)] {
        let (_, _, b) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/export"),
                json!({"recipe": recipe, "format": "tiff", "project": true}),
            ),
        )
        .await;
        let p = glitchrx_core::project::Project::from_bytes(&b).unwrap();
        assert_eq!(p.recipe.develop_settings().version, version);
        assert_eq!(upload(&app, "x.glrx", b).await["developing"], version);
    }
}

/// Any photo exports as DNG, an 8-bit one widened.
#[tokio::test]
async fn any_photo_exports_as_dng() {
    let app = app(None, None);
    let doc = upload(&app, "photo.jpg", fixture("baseline-420.jpg")).await;
    let id = doc["id"].as_str().unwrap();
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "dng"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(Format::sniff(&b), Some(Format::Dng));
    let (_, _, tif) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": sample_recipe(), "format": "tiff"}),
        ),
    )
    .await;
    assert_eq!(
        codec::decode(&b).unwrap().raster,
        codec::decode(&tif).unwrap().raster
    );
}

/// D-101 (from photoRx's D-76): the folder picker reaches home and the
/// folders in config's `browse`; only the desktop app's own window, with
/// its key, may widen that list or choose a folder outside it.
#[tokio::test]
async fn places_and_the_desktop_key() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let home = base.join("home");
    let photos = base.join("srv/photos");
    let other = base.join("other");
    fs::create_dir_all(home.join("Pictures")).unwrap();
    fs::create_dir_all(photos.join("2024")).unwrap();
    fs::create_dir_all(&other).unwrap();
    let full = |p: &Path| p.display().to_string();
    let store = glitchrx_serve::settings::SettingsStore::open(
        home.join(".config/glitchrx/config.toml"),
        &home,
    )
    .unwrap();
    let app = router(
        AppState::new(None, Some("tok".into()))
            .with_settings(store)
            .with_desktop(KEY.into()),
    );
    let tok = |mut r: Request<Body>| {
        r.headers_mut()
            .append(header::COOKIE, "glitchrx_token=tok".parse().unwrap());
        r
    };

    // The window takes its key with the token, as a second cookie; a
    // wrong key gets none.
    let (s, h, _) = send(&app, get(&format!("/?token=tok&desktop={KEY}"))).await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    let cookies: Vec<_> = h.get_all(header::SET_COOKIE).iter().collect();
    assert_eq!(cookies.len(), 2);
    assert!(
        cookies[1]
            .to_str()
            .unwrap()
            .starts_with(&format!("glitchrx_desktop={KEY};"))
    );
    let (_, h, _) = send(&app, get("/?token=tok&desktop=nope")).await;
    assert_eq!(h.get_all(header::SET_COOKIE).iter().count(), 1);

    // Home only, at first; a page with the token alone cannot add a place,
    // nor sees the list.
    let (_, _, b) = send(&app, tok(get("/api/folders?path="))).await;
    assert_eq!(json_of(&b)["places"].as_array().unwrap().len(), 1);
    let (s, _, _) = send(
        &app,
        tok(get(&format!("/api/folders?path={}", full(&photos)))),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, _, b) = send(&app, tok(get("/api/settings"))).await;
    assert!(json_of(&b).get("browse").is_none());
    let places = json!({ "folders": [full(&photos)] });
    let (s, _, _) = send(&app, tok(put_json("/api/places", places.clone()))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // The window can; then every device may browse it.
    let (s, _, b) = send(&app, as_app(tok(put_json("/api/places", places)))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(json_of(&b)["browse"], json!([full(&photos)]));
    let (s, _, _) = send(
        &app,
        as_app(tok(put_json("/api/places", json!({"folders": ["/"]})))),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, _, b) = send(
        &app,
        tok(get(&format!("/api/folders?path={}", full(&photos)))),
    )
    .await;
    let l = json_of(&b);
    assert_eq!(l["root"], full(&photos));
    assert_eq!(l["dirs"][0]["path"], full(&photos.join("2024")));
    assert_eq!(l["places"].as_array().unwrap().len(), 2);
    let lib = json!({"library": full(&photos.join("2024")), "export": null});
    let (s, _, _) = send(&app, tok(put_json("/api/settings", lib))).await;
    assert_eq!(s, StatusCode::OK);

    // A folder outside every place: the window only.
    let out = json!({"library": null, "export": full(&other)});
    let (s, _, _) = send(&app, tok(put_json("/api/settings", out.clone()))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _, b) = send(&app, as_app(tok(put_json("/api/settings", out)))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["export"], full(&other));
    // Once chosen, a phone may still save there and keep it.
    let keep = json!({"library": "Pictures", "export": full(&other)});
    let (s, _, _) = send(&app, tok(put_json("/api/settings", keep))).await;
    assert_eq!(s, StatusCode::OK);

    // A folder from the system's folder dialog, as the browser has
    // folders: the window only; in full outside home, relative inside.
    let chose = |p: &Path| json!({ "path": full(p) });
    let (s, _, _) = send(&app, tok(post_json("/api/desktop/folder", chose(&other)))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (_, _, b) = send(
        &app,
        as_app(tok(post_json("/api/desktop/folder", chose(&other)))),
    )
    .await;
    assert_eq!(json_of(&b)["path"], full(&other));
    let (_, _, b) = send(
        &app,
        as_app(tok(post_json(
            "/api/desktop/folder",
            chose(&home.join("Pictures")),
        ))),
    )
    .await;
    assert_eq!(json_of(&b)["path"], "Pictures");
    let (s, _, _) = send(
        &app,
        as_app(tok(post_json(
            "/api/desktop/folder",
            chose(&base.join("gone")),
        ))),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// D-102 (from photoRx's D-74): in the desktop app, a download is saved
/// into the Downloads folder under a free name, never over a file, and
/// only the app's own window may do it or choose the folder.
#[tokio::test]
async fn desktop_downloads_save_into_the_downloads_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().canonicalize().unwrap().join("home");
    let dl = home.join("Saved");
    fs::create_dir_all(&dl).unwrap();
    fs::write(dl.join("a.setlist.toml"), b"keep me").unwrap();
    let store = glitchrx_serve::settings::SettingsStore::open(
        home.join(".config/glitchrx/config.toml"),
        &home,
    )
    .unwrap();
    let app = router(
        AppState::new(None, None)
            .with_settings(store)
            .with_desktop(KEY.into()),
    );

    // Choose the folder: the window only.
    let pick = json!({"folder": "Saved"});
    let (s, _, _) = send(&app, put_json("/api/desktop/downloads", pick.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, b) = send(&app, as_app(put_json("/api/desktop/downloads", pick))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert_eq!(
        json_of(&b)["downloads"],
        json!({"dir": "Saved", "default": false})
    );

    // A download: kept beside the file already there, never over it.
    let (_, _, b) = send(
        &app,
        Request::post("/api/downloads?name=a.setlist.toml")
            .body(Body::from("new"))
            .unwrap(),
    )
    .await;
    let url = json_of(&b)["url"].as_str().unwrap().to_string();
    let save = json!({ "url": url });
    let (s, _, _) = send(&app, post_json("/api/desktop/save-download", save.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, b) = send(&app, as_app(post_json("/api/desktop/save-download", save))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let saved = json_of(&b);
    assert_eq!(saved["name"], "a-1.setlist.toml");
    assert_eq!(saved["dir"], "~/Saved");
    assert_eq!(fs::read(dl.join("a.setlist.toml")).unwrap(), b"keep me");
    assert_eq!(fs::read(dl.join("a-1.setlist.toml")).unwrap(), b"new");

    // Show in folder takes only a file it just saved.
    let (s, _, _) = send(
        &app,
        as_app(post_json(
            "/api/desktop/reveal",
            json!({"path": "/etc/passwd"}),
        )),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Back to the system's folder.
    let (_, _, b) = send(
        &app,
        as_app(put_json("/api/desktop/downloads", json!({"folder": null}))),
    )
    .await;
    assert_eq!(json_of(&b)["downloads"]["default"], true);
}

/// D-106 (photoRx's D-83): the token cookie is named per port, the old
/// shared name still works, and the desktop app's switches are its
/// window's alone.
#[tokio::test]
async fn a_cookie_per_port_and_the_windows_switches() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().canonicalize().unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    let config = home.join(".config/glitchrx/config.toml");
    let store = glitchrx_serve::settings::SettingsStore::open(config.clone(), &home).unwrap();
    let token_file = home.join(".config/glitchrx/token");
    let restarts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = restarts.clone();
    let app = router(
        AppState::new(None, Some("tok".into()))
            .with_settings(store)
            .with_desktop(KEY.into())
            .with_serving(2323, false)
            .with_token_file(token_file.clone())
            .with_restart(std::sync::Arc::new(move || {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            })),
    );
    let with_cookie = |c: &str, mut r: Request<Body>| {
        r.headers_mut().append(header::COOKIE, c.parse().unwrap());
        r
    };

    // Signing in sets this port's cookie; it and the old name both work,
    // another port's does not.
    let (_, h, _) = send(&app, get("/?token=tok")).await;
    assert!(
        h[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .starts_with("glitchrx_token_2323=tok;")
    );
    for (cookie, ok) in [
        ("glitchrx_token_2323=tok", true),
        ("glitchrx_token=tok", true),
        ("glitchrx_token_7878=tok", false),
    ] {
        let (s, _, _) = send(&app, with_cookie(cookie, get("/api/config"))).await;
        assert_eq!(s == StatusCode::OK, ok, "{cookie}");
    }
    let tok = |r| with_cookie("glitchrx_token_2323=tok", r);

    // Only the window sees how it is served, and may change it.
    let (_, _, b) = send(&app, tok(get("/api/settings"))).await;
    assert!(json_of(&b).get("serving").is_none());
    let (_, _, b) = send(&app, as_app(tok(get("/api/settings")))).await;
    assert_eq!(
        json_of(&b)["serving"],
        json!({"open": false, "port": 2323, "addresses": [], "token": "tok"})
    );
    let on = json!({"open": true});
    let (s, _, _) = send(
        &app,
        tok(post_json("/api/desktop/other-devices", on.clone())),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&app, tok(post_json("/api/desktop/token", json!({})))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&app, tok(get("/api/desktop/qr?address=127.0.0.1"))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Open to other devices: saved, then a restart.
    let (s, _, b) = send(
        &app,
        as_app(tok(post_json("/api/desktop/other-devices", on))),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["restarting"], true);
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("open_to_other_devices = true")
    );
    // Not one of this computer's addresses while closed: no QR code.
    let (s, _, _) = send(&app, as_app(tok(get("/api/desktop/qr?address=10.9.9.9")))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // A new token: written to its file, then a restart.
    let (s, _, b) = send(
        &app,
        as_app(tok(post_json("/api/desktop/token", json!({})))),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let new = json_of(&b)["token"].as_str().unwrap().to_string();
    assert_eq!(new.len(), 32);
    assert_eq!(fs::read_to_string(&token_file).unwrap().trim(), new);

    // The restarts come after the answers.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(restarts.load(std::sync::atomic::Ordering::SeqCst), 2);
}

/// Camera info always goes into an export; the location only with
/// Include location, for pictures and projects alike (D-109).
#[tokio::test]
async fn exports_carry_the_camera_and_the_location_when_asked() {
    use glitchrx_core::exif::{self, Camera, Gps};
    let camera = Camera {
        make: Some("FUJIFILM".into()),
        model: Some("X100V".into()),
        iso: Some(320),
        exposure: Some((1, 250)),
        taken: Some("2026:04:12 14:42:31".into()),
        ..Camera::default()
    };
    let gps = Gps {
        lat_ref: b'N',
        lat: [(38, 1), (53, 1), (2340, 100)],
        lon_ref: b'W',
        lon: [(77, 1), (2, 1), (1230, 100)],
        alt: None,
    };
    let original = exif::embed(
        fixture("baseline-420.jpg"),
        Format::Jpeg,
        &camera,
        Some(&gps),
    );
    let app = app(None, None);
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap();
    let export = |body: Value| {
        let app = app.clone();
        let uri = format!("/api/docs/{id}/export");
        async move {
            let (s, _, b) = send(&app, post_json(&uri, body)).await;
            assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
            b
        }
    };

    for format in ["jpeg", "png", "tiff"] {
        let off = exif::read(&export(json!({"recipe": sample_recipe(), "format": format})).await);
        assert_eq!(off.camera, camera, "{format}");
        assert_eq!(off.gps, None, "{format}");
        let on = exif::read(
            &export(json!({"recipe": sample_recipe(), "format": format, "location": true})).await,
        );
        assert_eq!(on.gps.as_ref(), Some(&gps), "{format}");
    }
    // WebP carries nothing yet, whatever is asked.
    let webp = export(json!({"recipe": sample_recipe(), "format": "webp", "location": true})).await;
    assert_eq!(exif::read(&webp), exif::Found::default());

    // A project's original keeps its location only when asked.
    for (location, kept) in [(false, None), (true, Some(&gps))] {
        let b = export(json!({"recipe": sample_recipe(), "format": "tiff", "project": true, "location": location})).await;
        let p = Project::from_bytes(&b).unwrap();
        let found = exif::read(&p.original);
        assert_eq!(found.camera, camera);
        assert_eq!(found.gps.as_ref(), kept, "location {location}");
    }
}

/// Pictures (0.10.0): added, used by a vocoder, carried inside a project
/// and held again when the project is opened on a server that never saw
/// them.
#[tokio::test]
async fn pictures_render_travel_in_projects_and_come_back() {
    let app = app(None, None);
    let doc = upload(&app, "baseline-420.jpg", fixture("baseline-420.jpg")).await;
    let id = doc["id"].as_str().unwrap().to_string();
    let (s, _, b) = send(
        &app,
        Request::post("/api/pictures?name=texture.png")
            .body(Body::from(fixture("rgb8.png")))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let pic = json_of(&b);
    let pid = pic["id"].as_str().unwrap().to_string();
    assert_eq!(pic["name"], "texture.png");
    let (s, h, _) = send(
        &app,
        Request::get(format!("/api/pictures/{pid}/thumb"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");
    // The photo's own thumbnail, for the vocoder card.
    let (s, h, _) = send(
        &app,
        Request::get(format!("/api/docs/{id}/thumb"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");

    let recipe = json!({
        "pictures": {pid.clone(): "texture.png"},
        "steps": [{"effect": "vocoder", "seed": "1", "params": {"picture": pid, "frame": "256"}}]
    });
    // Held: nothing missing.
    let (s, h, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": recipe, "max_w": 200, "max_h": 200}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(!h.contains_key("x-missing-pictures"));

    // A project carries the picture.
    let (s, _, project) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/export"),
            json!({"recipe": recipe, "format": "png", "project": true}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&project));
    let p = glitchrx_core::project::Project::from_bytes(&project).unwrap();
    assert!(p.pictures.contains_key(&pid));

    // A fresh server: the picture is missing until the project is opened.
    let fresh = router(AppState::new(None, None));
    let doc2 = upload(&fresh, "baseline-420.jpg", fixture("baseline-420.jpg")).await;
    let id2 = doc2["id"].as_str().unwrap().to_string();
    let (s, h, _) = send(
        &fresh,
        post_json(
            &format!("/api/docs/{id2}/preview"),
            json!({"recipe": recipe, "max_w": 200, "max_h": 200}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h["x-missing-pictures"].to_str().unwrap(), pid);
    let (s, _, b) = send(
        &fresh,
        post_json(
            &format!("/api/docs/{id2}/export"),
            json!({"recipe": recipe, "format": "png"}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&b).contains("picture missing"));
    upload(&fresh, "edit.glrx", project).await;
    let (s, _, _) = send(
        &fresh,
        Request::get(format!("/api/pictures/{pid}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

/// Smush (0.10.0) end to end, as the GUI drives it: the smushed setlist
/// exports the same picture as its jams did; a project saved with the jams
/// kept, or without them (Keep the smushed jams off: one-way), opens on a
/// fresh server (a restart) and exports the same picture again; and a
/// fresh server asked for a smush it does not hold says the smushed
/// picture is missing, in the words the GUI watches for to make it again
/// (web/src/lib/app.svelte.ts, `fail`).
#[tokio::test]
async fn a_smush_survives_projects_kept_or_not_and_a_restart() {
    let original = fixture("baseline-444.jpg");
    let app = app(None, None);
    let doc = upload(&app, "photo.jpg", original.clone()).await;
    let id = doc["id"].as_str().unwrap().to_string();
    let jams = json!([
        {"effect": "echo", "seed": "1", "params": {}},
        {"effect": "shift", "seed": "2", "params": {"hits": "6"}},
        {"effect": "echo", "seed": "3", "params": {"delay": "0.2rows"}}
    ]);
    let plain = json!({"encoding": "u8", "steps": jams});
    let export = |app: Router, id: String, recipe: Value, project: bool| async move {
        let (s, _, b) = send(
            &app,
            post_json(
                &format!("/api/docs/{id}/export"),
                json!({"recipe": recipe, "format": "png", "project": project}),
            ),
        )
        .await;
        (s, b)
    };
    let (s, whole) = export(app.clone(), id.clone(), plain.clone(), false).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&whole));

    // Smush the first two.
    let (s, _, b) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/smush"),
            json!({"recipe": plain, "through": 2}),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let picture = json_of(&b)["picture"].as_str().unwrap().to_string();
    let smushed = |kept: Value| {
        json!({"encoding": "u8",
               "smush": {"picture": picture, "count": 2, "jams": kept},
               "steps": [jams[2].clone()]})
    };
    let kept = smushed(json!([jams[0].clone(), jams[1].clone()]));
    let one_way = smushed(json!([]));
    let (s, b) = export(app.clone(), id.clone(), kept.clone(), false).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    assert!(b == whole, "the smushed setlist exports the same picture");

    // Download setlist: a setlist file cannot hold the picture, so the
    // kept jams go back on top, all three, with no [smush].
    let (s, _, toml) = send(&app, post_json("/api/recipe/to-toml", kept.clone())).await;
    assert_eq!(s, StatusCode::OK);
    let setlist = Recipe::from_toml(&String::from_utf8(toml).unwrap()).unwrap();
    assert!(setlist.smush.is_none());
    assert_eq!(setlist.steps.len(), 3);

    for (recipe, n) in [(kept.clone(), 2), (one_way, 0)] {
        let (s, glrx) = export(app.clone(), id.clone(), recipe, true).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&glrx));
        let p = Project::from_bytes(&glrx).unwrap();
        assert!(p.smushed.is_some(), "the picture goes in either way");
        assert_eq!(p.recipe.smush.as_ref().unwrap().jams.len(), n);
        // Opened on a fresh server: the smush and its jams (or none) come
        // back, and it exports the same picture.
        let fresh = app_fresh();
        let opened = upload(&fresh, "edit.glrx", glrx).await;
        let smush = &opened["recipe"]["smush"];
        assert_eq!(smush["count"], 2);
        assert_eq!(smush["jams"].as_array().map_or(0, Vec::len), n);
        let oid = opened["id"].as_str().unwrap().to_string();
        let (s, b) = export(fresh, oid, opened["recipe"].clone(), false).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        assert!(b == whole, "reopened with {n} kept jams: the same picture");
    }

    // A restart with the page still open: the server holds no picture.
    let fresh = app_fresh();
    let doc = upload(&fresh, "photo.jpg", original).await;
    let fid = doc["id"].as_str().unwrap().to_string();
    let (s, b) = export(fresh, fid, kept, false).await;
    assert!(!s.is_success());
    let msg = json_of(&b)["error"].as_str().unwrap().to_string();
    assert!(
        msg.contains("smushed picture (") && msg.contains(") is missing"),
        "the GUI's /smushed picture .* is missing/ must match: {msg}"
    );
}

fn app_fresh() -> Router {
    app(None, None)
}

/// A ScanRx frame opens as its finished picture, a plain photo with no jams,
/// and saves as a glitchRx project with that picture inside.
#[tokio::test]
async fn a_scanrx_frame_opens_as_its_positive() {
    let app = app_without_presets();
    let positive = fixture("rgb16.tif");
    let snrx = glitchrx_core::scan::sample("roll-3-12", 1, &positive, None);
    let doc = upload(&app, "roll-3-12.snrx", snrx).await;
    assert_eq!(doc["name"], "roll-3-12.tif");
    assert!(doc["project"].is_null(), "{doc}");
    assert!(doc["recipe"].is_null(), "{doc}");
    let plain = upload(&app, "roll-3-12.tif", positive.clone()).await;
    assert_eq!(doc["width"], plain["width"]);
    let id = doc["id"].as_str().unwrap().to_string();
    let jam = json!({"encoding": "u8",
                     "steps": [{"effect": "lighting", "seed": "1", "params": {"shadows": "40"}}]});
    let body = json!({"recipe": jam, "format": "jpeg", "project": true});
    let url = format!("/api/docs/{id}/export");
    let (s, _, glrx) = send(&app, post_json(&url, body)).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&glrx));
    let p = Project::from_bytes(&glrx).unwrap();
    assert_eq!(p.name, "roll-3-12.tif");
    assert_eq!(p.recipe.steps[0].effect, "lighting");
    assert_eq!(
        codec::decode(&p.original).unwrap().raster.bytes,
        codec::decode(&positive).unwrap().raster.bytes,
        "the positive itself is inside"
    );
}

/// The opened bottom bar's page of facts: the bytes the jams of the render
/// shown read and wrote, and the memory held.
#[tokio::test]
async fn the_machine_says_what_the_jams_read_and_wrote() {
    let app = app(None, None);
    let id = upload(&app, "a.jpg", fixture("baseline-420.jpg")).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ask = |uri: String| Request::get(uri).body(Body::empty()).unwrap();
    let (_, h, _) = send(
        &app,
        post_json(
            &format!("/api/docs/{id}/preview"),
            json!({"recipe": sample_recipe(), "max_w": 200, "max_h": 200, "exact": true}),
        ),
    )
    .await;
    let render = h["x-render-id"].to_str().unwrap();
    let (s, _, b) = send(&app, ask(format!("/api/machine?doc={id}&render={render}"))).await;
    assert_eq!(s, StatusCode::OK);
    let m = json_of(&b);
    let jams = m["signal"]["jams"].as_array().unwrap();
    assert_eq!(jams.len(), 2);
    assert_eq!(m["signal"]["width"], 480);
    // The jams' own encodings, and each sample from its bytes.
    let (echo, shift) = (&jams[0], &jams[1]);
    assert_eq!(echo["encoding"], "ulaw");
    assert_eq!(shift["encoding"], "s16le");
    assert_eq!(echo["stream"], 480 * 320 * 3);
    for (jam, enc) in [(echo, Encoding::ULaw), (shift, Encoding::S16Le)] {
        for side in ["before", "after"] {
            let bytes: Vec<u8> = serde_json::from_value(jam[side]["bytes"].clone()).unwrap();
            let samples: Vec<f64> = serde_json::from_value(jam[side]["samples"].clone()).unwrap();
            assert_eq!(samples.len(), bytes.len() / enc.width());
            for (x, b) in samples.iter().zip(bytes.chunks_exact(enc.width())) {
                assert!((x - enc.read(b)).abs() < 1e-4);
            }
        }
    }
    assert_eq!(m["memory"]["photo"], 480 * 320 * 3);
    assert!(m["memory"]["full"].as_u64().unwrap() >= 480 * 320 * 3);

    // No photo, or a render long gone: the rest still answers.
    let (s, _, b) = send(&app, ask("/api/machine".into())).await;
    assert_eq!(s, StatusCode::OK);
    assert!(json_of(&b)["signal"].is_null());
    let (_, _, b) = send(&app, ask(format!("/api/machine?doc={id}&render=0"))).await;
    assert!(json_of(&b)["signal"].is_null());
    assert!(json_of(&b)["memory"].is_object());
}
