mod pages;
mod store;
#[cfg(test)]
mod tests;

use std::io;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::rejection::FormRejection;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use serde::Deserialize;

use store::{MAX_PASTES, Meta, Store};

const MAX_TEXT: usize = 256 * 1024;
const MAX_TITLE: usize = 100;
/// A line break is one byte of text but six in a form (%0D%0A).
const MAX_FORM: usize = 6 * MAX_TEXT + 4096;
const DAY: u64 = 24 * 60 * 60;

#[tokio::main]
async fn main() -> io::Result<()> {
    let dir = std::env::var("DATA_DIR").unwrap_or("data".into());
    let port = std::env::var("PORT").unwrap_or("8080".into());
    let store = Arc::new(Store::open(dir)?);
    tokio::spawn(sweep_every_minute(store.clone()));
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await?;
    println!("listening on port {port}");
    axum::serve(listener, app(store)).await
}

async fn sweep_every_minute(store: Arc<Store>) {
    let mut minute = tokio::time::interval(Duration::from_secs(60));
    loop {
        minute.tick().await;
        blocking(&store, |s| s.sweep(now())).await;
    }
}

fn app(store: Arc<Store>) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/pastes", post(create))
        .route("/p/{id}", get(show))
        .route("/p/{id}/raw", get(raw))
        .route("/p/{id}/delete", post(delete))
        .route("/healthz", get(|| async { "ok" }))
        .route("/style.css", get(style))
        .fallback(|| async { Failure::NotFound })
        .layer(DefaultBodyLimit::max(MAX_FORM))
        .layer(middleware::from_fn(protect))
        .with_state(store)
}

// Handlers

#[derive(Deserialize)]
struct NewPaste {
    #[serde(default)]
    title: String,
    text: String,
    keep: String,
}

async fn home(State(store): State<Arc<Store>>, headers: HeaderMap) -> Response {
    let Some(user) = User::from(&headers) else {
        return page(pages::welcome());
    };
    let form = NewPaste {
        title: String::new(),
        text: String::new(),
        keep: "week".into(),
    };
    page(pages::home(
        &user,
        &store.list(&user.id, now()),
        &form,
        None,
    ))
}

async fn create(
    State(store): State<Arc<Store>>,
    headers: HeaderMap,
    form: Result<Form<NewPaste>, FormRejection>,
) -> Result<Response, Failure> {
    let user = User::from(&headers).ok_or(Failure::SignedOut)?;
    let Form(mut form) = form.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => Failure::TooLarge,
        _ => Failure::BadForm,
    })?;
    // Browsers send line breaks as \r\n.
    form.text = form.text.replace("\r\n", "\n").replace('\r', "\n");
    form.title = form.title.trim().to_string();

    let error = match check(&form) {
        Err(error) => error.to_string(),
        Ok(days) => {
            let created = now();
            let meta = Meta {
                owner: user.id.clone(),
                title: form.title.clone(),
                created,
                ends: created + days * DAY,
            };
            let text = form.text.clone();
            if let Some(id) = blocking(&store, move |s| s.create(meta, &text)).await? {
                return Ok(Redirect::to(&format!("/p/{id}")).into_response());
            }
            format!("You have {MAX_PASTES} pastes, the most one person can have. Delete one first.")
        }
    };
    let body = pages::home(&user, &store.list(&user.id, now()), &form, Some(&error));
    Ok((StatusCode::UNPROCESSABLE_ENTITY, page(body)).into_response())
}

/// Checks the form and returns the number of days to keep the paste.
fn check(form: &NewPaste) -> Result<u64, &'static str> {
    if form.text.trim().is_empty() {
        return Err("Write or paste a text first.");
    }
    if form.text.len() > MAX_TEXT {
        return Err("The text is larger than 256 KB.");
    }
    if form.text.contains('\0') {
        return Err("This is not a text: it contains a null character.");
    }
    if form.title.chars().count() > MAX_TITLE {
        return Err("The title is longer than 100 characters.");
    }
    if form.title.contains(char::is_control) {
        return Err("The title must be one line of plain text.");
    }
    match form.keep.as_str() {
        "day" => Ok(1),
        "week" => Ok(7),
        "month" => Ok(30),
        _ => Err("Choose a day, a week or a month."),
    }
}

async fn show(
    State(store): State<Arc<Store>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, Failure> {
    let (meta, text) = find(&store, &id).await?;
    Ok(page(pages::paste(
        User::from(&headers).as_ref(),
        &id,
        &meta,
        &text,
    )))
}

async fn raw(State(store): State<Arc<Store>>, Path(id): Path<String>) -> Result<String, Failure> {
    let (_, text) = find(&store, &id).await?;
    Ok(text) // sent as text/plain; charset=utf-8
}

async fn delete(
    State(store): State<Arc<Store>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Redirect, Failure> {
    let user = User::from(&headers).ok_or(Failure::SignedOut)?;
    match blocking(&store, move |s| s.delete(&id, &user.id, now())).await? {
        true => Ok(Redirect::to("/")),
        false => Err(Failure::NotFound),
    }
}

async fn style() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css")],
        include_str!("style.css"),
    )
}

// Helpers

/// The signed-in person, from the headers SmallRun sets.
struct User {
    id: String,
    name: String,
}

impl User {
    fn from(headers: &HeaderMap) -> Option<Self> {
        let get = |name| {
            let value = String::from_utf8_lossy(headers.get(name)?.as_bytes());
            Some(value.into_owned()).filter(|v| !v.is_empty())
        };
        let id = get("x-smallrun-user-id")?;
        let name = get("x-smallrun-user-name").or_else(|| get("x-smallrun-user-email"));
        Some(Self {
            id,
            name: name.unwrap_or_default(),
        })
    }
}

/// Refuses forms sent from other sites, and sets the security headers.
async fn protect(request: Request, next: Next) -> Response {
    let is_read = matches!(*request.method(), Method::GET | Method::HEAD);
    let mut response = if is_read || is_same_origin(request.headers()) {
        next.run(request).await
    } else {
        Failure::CrossSite.into_response()
    };
    for (name, value) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

/// Browsers say where a form comes from in Sec-Fetch-Site, older ones in
/// Origin. A request with neither, such as curl's, is not from a web page.
fn is_same_origin(headers: &HeaderMap) -> bool {
    if let Some(site) = headers.get("sec-fetch-site") {
        return site == "same-origin" || site == "none";
    }
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let origin_host = origin
        .to_str()
        .ok()
        .and_then(|o| o.split_once("://"))
        .map(|(_, host)| host);
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    origin_host.is_some() && origin_host == host
}

async fn find(store: &Arc<Store>, id: &str) -> Result<(Meta, String), Failure> {
    let id = id.to_string();
    blocking(store, move |s| s.read(&id, now()))
        .await?
        .ok_or(Failure::NotFound)
}

/// Runs disk work on a thread where it does not hold up other requests.
async fn blocking<T: Send + 'static>(
    store: &Arc<Store>,
    work: impl FnOnce(&Store) -> T + Send + 'static,
) -> T {
    let store = store.clone();
    tokio::task::spawn_blocking(move || work(&store))
        .await
        .expect("disk work panicked")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is before 1970")
        .as_secs()
}

fn page(markup: maud::Html) -> Response {
    Html(markup.into_string()).into_response()
}

enum Failure {
    NotFound,
    SignedOut,
    CrossSite,
    TooLarge,
    BadForm,
    Disk(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, title, text) = match &self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "Not found",
                "There is nothing here, or its time is over.",
            ),
            Self::SignedOut => (
                StatusCode::UNAUTHORIZED,
                "Signed out",
                "Sign in to do this.",
            ),
            Self::CrossSite => (
                StatusCode::FORBIDDEN,
                "Refused",
                "This form was sent from another site.",
            ),
            Self::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Too large",
                "A text can be at most 256 KB.",
            ),
            Self::BadForm => (
                StatusCode::BAD_REQUEST,
                "Not understood",
                "The form was not filled in correctly.",
            ),
            Self::Disk(error) => {
                eprintln!("disk error: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Something went wrong",
                    "Please try again later.",
                )
            }
        };
        let body = pages::message(title, text, matches!(self, Self::SignedOut));
        (status, page(body)).into_response()
    }
}
