use std::fs;
use std::ops::Deref;
use std::path::PathBuf;

use axum::body::{Body, to_bytes};
use axum::http::request::Builder;
use tower::ServiceExt;

use super::*;

/// An app with its own data folder, removed at the end of the test.
struct TestApp {
    store: Arc<Store>,
    dir: PathBuf,
}

impl Drop for TestApp {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.dir);
    }
}

impl Deref for TestApp {
    type Target = Store;
    fn deref(&self) -> &Store {
        &self.store
    }
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl TestApp {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pastebin-{test}-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        Self {
            store: Arc::new(Store::open(&dir).unwrap()),
            dir,
        }
    }

    async fn send(&self, request: Builder, body: impl Into<Body>) -> Answer {
        let request = request.body(body.into()).unwrap();
        let response = app(self.store.clone()).oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap();
        Answer {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8(body.to_vec()).unwrap(),
        }
    }

    async fn get(&self, path: &str) -> Answer {
        self.send(Request::get(path), "").await
    }

    /// Sends the form as Ada and returns the address of the new paste.
    async fn paste(&self, form: &str) -> String {
        let answer = self.send(post_as("ada", "/pastes"), form.to_string()).await;
        assert_eq!(answer.status, StatusCode::SEE_OTHER);
        answer.headers["location"].to_str().unwrap().to_string()
    }

    fn files(&self) -> usize {
        fs::read_dir(&self.dir).unwrap().count()
    }
}

fn post_as(user: &str, path: &str) -> Builder {
    Request::post(path)
        .header("x-smallrun-user-id", user)
        .header("content-type", "application/x-www-form-urlencoded")
}

fn get_as(user: &str, path: &str) -> Builder {
    Request::get(path).header("x-smallrun-user-id", user)
}

fn meta(owner: &str, created: u64, ends: u64) -> Meta {
    Meta {
        owner: owner.into(),
        title: "Notes".into(),
        created,
        ends,
    }
}

#[tokio::test]
async fn visitor_sees_the_welcome_page_and_cannot_paste() {
    let app = TestApp::new("visitor");
    let home = app.get("/").await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(home.body.contains("/.smallrun/login?next=/"));
    assert!(!home.body.contains("<form"));

    let request =
        Request::post("/pastes").header("content-type", "application/x-www-form-urlencoded");
    let answer = app.send(request, "text=hi&keep=day").await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.files(), 0);
}

#[tokio::test]
async fn anyone_with_the_address_reads_a_paste() {
    let app = TestApp::new("read");
    let path = app
        .paste("title=Greeting&text=one%0D%0Atwo%0D%0A&keep=week")
        .await;
    assert_eq!(path.len(), "/p/".len() + 32);

    let shown = app.get(&path).await;
    assert_eq!(shown.status, StatusCode::OK);
    assert!(shown.body.contains("<h1>Greeting</h1>"));
    assert!(shown.body.contains(">1\n2\n</pre>"));

    let raw = app.get(&format!("{path}/raw")).await;
    assert_eq!(raw.body, "one\ntwo\n");
    assert_eq!(raw.headers["content-type"], "text/plain; charset=utf-8");
}

#[tokio::test]
async fn pasted_html_is_never_run() {
    let app = TestApp::new("html");
    let script = "%3Cscript%3Ealert(1)%3C/script%3E";
    let path = app
        .paste(&format!("title={script}&text={script}&keep=day"))
        .await;

    let shown = app.get(&path).await;
    assert!(!shown.body.contains("<script"));
    assert!(shown.body.contains("&lt;script&gt;"));
    let raw = app.get(&format!("{path}/raw")).await;
    for answer in [shown, raw] {
        assert_eq!(answer.headers["x-content-type-options"], "nosniff");
        let policy = answer.headers["content-security-policy"].to_str().unwrap();
        assert!(policy.starts_with("default-src 'none'"));
    }
}

#[tokio::test]
async fn people_list_and_delete_only_their_own_pastes() {
    let app = TestApp::new("own");
    let path = app.paste("title=Secret+plan&text=hi&keep=month").await;
    let ada = app.send(get_as("ada", "/"), "").await;
    assert!(ada.body.contains("Secret plan") && ada.body.contains("Ends "));
    let bob = app.send(get_as("bob", "/"), "").await;
    assert!(!bob.body.contains("Secret plan"));

    let delete = format!("{path}/delete");
    assert_eq!(
        app.send(Request::post(&delete), "").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.send(post_as("bob", &delete), "").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.get(&path).await.status, StatusCode::OK);

    assert_eq!(
        app.send(post_as("ada", &delete), "").await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(app.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.files(), 0);
}

#[tokio::test]
async fn forms_from_other_sites_are_refused() {
    let app = TestApp::new("cross-site");
    for (name, value, status) in [
        ("sec-fetch-site", "cross-site", StatusCode::FORBIDDEN),
        ("sec-fetch-site", "same-site", StatusCode::FORBIDDEN),
        ("sec-fetch-site", "same-origin", StatusCode::SEE_OTHER),
        ("origin", "https://evil.example", StatusCode::FORBIDDEN),
        ("origin", "null", StatusCode::FORBIDDEN),
        ("origin", "https://paste.example", StatusCode::SEE_OTHER),
    ] {
        let request = post_as("ada", "/pastes")
            .header("host", "paste.example")
            .header(name, value);
        let answer = app.send(request, "text=hi&keep=day").await;
        assert_eq!(answer.status, status, "{name}: {value}");
    }
}

#[tokio::test]
async fn bad_input_is_refused() {
    let app = TestApp::new("input");
    let long_title = format!("title={}&text=hi&keep=day", "x".repeat(MAX_TITLE + 1));
    let long_text = format!("text={}&keep=day", "x".repeat(MAX_TEXT + 1));
    for form in [
        "text=+%0D%0A&keep=day",
        "text=hi&keep=year",
        "text=a%00b&keep=day",
        "title=a%0Ab&text=hi&keep=day",
        &long_title,
        &long_text,
    ] {
        let answer = app.send(post_as("ada", "/pastes"), form.to_string()).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(answer.body.contains("role=\"alert\""));
    }
    let answer = app.send(post_as("ada", "/pastes"), "keep=day").await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    let answer = app
        .send(post_as("ada", "/pastes"), "x".repeat(MAX_FORM + 1))
        .await;
    assert_eq!(answer.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(app.files(), 0);

    // The largest text fits, also when every byte is a line break but one.
    app.paste(&format!("text=x{}&keep=day", "%0D%0A".repeat(MAX_TEXT - 1)))
        .await;
}

#[tokio::test]
async fn a_person_has_at_most_50_pastes() {
    let app = TestApp::new("limit");
    // One whose time is over does not count.
    app.create(meta("ada", 1, 2), "old").unwrap();
    for _ in 0..MAX_PASTES {
        app.paste("text=hi&keep=day").await;
    }
    let answer = app
        .send(post_as("ada", "/pastes"), "text=keep+me&keep=day")
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(answer.body.contains("Delete one first") && answer.body.contains("keep me"));
    let answer = app
        .send(post_as("bob", "/pastes"), "text=hi&keep=day")
        .await;
    assert_eq!(answer.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn an_ended_paste_is_gone_at_once_and_its_file_soon_after() {
    let app = TestApp::new("ended");
    let now = now();
    let ended = app
        .create(meta("ada", now - DAY, now), "old")
        .unwrap()
        .unwrap();
    app.create(meta("ada", now, now + DAY), "new").unwrap();
    for path in [format!("/p/{ended}"), format!("/p/{ended}/raw")] {
        assert_eq!(app.get(&path).await.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(app.list("ada", now).len(), 1);

    assert_eq!(app.files(), 2);
    app.sweep(now);
    assert_eq!(app.files(), 1);
}

#[test]
fn pastes_survive_a_restart_and_half_written_ones_do_not() {
    let app = TestApp::new("restart");
    let text = "\nfirst\n\nlast";
    let id = app.create(meta("ada", 1, 100), text).unwrap().unwrap();
    fs::write(app.dir.join("half.tmp"), "ada\nNo").unwrap();

    let reopened = Store::open(&app.dir).unwrap();
    let (meta, read) = reopened.read(&id, 50).unwrap().unwrap();
    assert_eq!(
        (meta.owner.as_str(), meta.title.as_str(), meta.ends),
        ("ada", "Notes", 100)
    );
    assert_eq!(read, text);
    assert_eq!(app.files(), 1);
}

#[tokio::test]
async fn health_check_needs_no_person() {
    let app = TestApp::new("health");
    assert_eq!(app.get("/healthz").await.status, StatusCode::OK);
}
