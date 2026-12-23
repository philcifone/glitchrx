//! What the log says, and what it must never say. A test program of its
//! own: it sets the whole process's subscriber, so that work on other
//! threads is caught too.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use glitchrx_serve::{AppState, logs, router, token_cookie};
use http_body_util::BodyExt;
use tower::ServiceExt;

const TOKEN: &str = "tok-5ecret-5ecret";
const KEY: &str = "key-5ecret-5ecret";

/// Collects what is logged.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn the_log_says_what_happened_and_never_a_secret() {
    let kept = Kept::default();
    let writer = kept.clone();
    // Everything of ours, down to the smallest.
    let all = logs::to_writer(move || writer.clone(), "trace");
    tracing::subscriber::set_global_default(all).unwrap();
    logs::log_panics();

    let app = router(
        AppState::new(None, Some(TOKEN.into()))
            .with_desktop(KEY.into())
            .with_serving(2323, true),
    );
    let send = |req: Request<Body>| {
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.unwrap();
            let status = res.status();
            let body = res.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8_lossy(&body).into_owned())
        }
    };
    let cookie = format!("{}={TOKEN}; glitchrx_desktop={KEY}", token_cookie(2323));
    let signed = |method: &str, uri: &str, body: Vec<u8>| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::COOKIE, &cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap()
    };

    // Every way the secrets travel: the address, then the cookies.
    let first = format!("/?token={TOKEN}&desktop={KEY}");
    let (s, _) = send(Request::get(first).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    assert_eq!(send(signed("GET", "/api/config", vec![])).await.0, 200);
    // A mistyped token is nearly the real one: not in the log either.
    let near = format!("/?token={TOKEN}x");
    let (s, _) = send(Request::get(near).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // A photo opened, shown and exported behind a link; one refused.
    let photo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/baseline-420.jpg");
    let bytes = std::fs::read(photo).unwrap();
    let (s, doc) = send(signed("POST", "/api/docs?name=lake.jpg", bytes)).await;
    assert_eq!(s, 200, "{doc}");
    let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let id = doc["id"].as_str().unwrap();
    let recipe = serde_json::json!({
        "encoding": "u8",
        "steps": [{"effect": "echo", "seed": "1", "params": {}}],
    });
    let shown = serde_json::json!({"recipe": recipe, "max_w": 64, "max_h": 64});
    let uri = format!("/api/docs/{id}/preview");
    let (s, said) = send(signed("POST", &uri, shown.to_string().into())).await;
    assert_eq!(s, 200, "{said}");
    let export = serde_json::json!({"recipe": recipe, "format": "png", "link": true});
    let uri = format!("/api/docs/{id}/export");
    let (s, link) = send(signed("POST", &uri, export.to_string().into())).await;
    assert_eq!(s, 200, "{link}");
    let link: serde_json::Value = serde_json::from_str(&link).unwrap();
    let url = link["url"].as_str().unwrap();
    assert_eq!(send(signed("GET", url, vec![])).await.0, 200);
    let link_id = url.split('/').nth(3).unwrap();
    let (s, _) = send(signed("POST", "/api/docs?name=bad.jpg", b"no".to_vec())).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    glitchrx_serve::panics::survive("reading a file", || panic!("mangled"));

    let log = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    for secret in [TOKEN, KEY, link_id, "?token", "desktop="] {
        assert!(!log.contains(secret), "{secret} is in the log:\n{log}");
    }
    let line = |all: &[&str]| {
        let found = log.lines().any(|l| all.iter().all(|w| l.contains(w)));
        assert!(found, "no line with {all:?} in:\n{log}");
    };
    line(&["INFO", "request", "path=/api/config", "status=200", "ms="]);
    line(&["WARN", "sign-in refused"]);
    line(&["INFO", "opened", "lake.jpg", "size="]);
    line(&["INFO", "rendered", "preview", "jams=1", "echo"]);
    line(&["INFO", "exported", "lake.jpg", "png"]);
    line(&["path=/api/downloads/...", "status=200"]);
    line(&["WARN", "could not open bad.jpg"]);
    line(&["WARN", "request", "status=415", "why="]);
    line(&["ERROR", "panic: mangled", "at=", "tests/logs.rs"]);
    line(&["ERROR", "reading a file: panicked: mangled"]);
}
