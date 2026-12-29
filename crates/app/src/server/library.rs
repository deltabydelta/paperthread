//! The start page: what is in the library, opening papers, projects and topics, bringing a page to the front.
use super::{In, Site, body, expect, run};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub const MOST_FILE: usize = 400_000_000;

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/api/whoami", get(whoami))
        .route("/api/overview", get(|State(s): In| run(s, |s| Ok(json!(s.library.overview()?)))))
        .route("/api/open", post(open).layer(DefaultBodyLimit::max(MOST_FILE)))
        .route("/api/paper", post(paper).layer(DefaultBodyLimit::max(MOST_FILE)))
        .route("/api/project", post(project))
        .route("/api/topic", post(topic))
        .route("/api/show", post(show))
}

async fn whoami(State(site): In) -> Response {
    run(site, |s| Ok(json!({"app": "paperthread", "library": s.library.root.to_string_lossy()}))).await
}

#[derive(Deserialize)]
pub struct File {
    #[serde(default = "File::unnamed")]
    pub name: String,
    /// The number of the entry that this file belongs to. None or 0: to none.
    pub entry: Option<usize>,
}

impl File {
    fn unnamed() -> String {
        "paper.pdf".into()
    }
}

async fn open(State(site): In, Query(file): Query<File>, headers: HeaderMap, bytes: Bytes) -> Response {
    run(site, move |site| {
        expect(&headers, "application/octet-stream", "This is not a file")?;
        let reading = site.library.open_document(&bytes, &file.name, None)?;
        let _ = site.helpers.begin(&reading); // the page says what went wrong
        Ok(json!({"path": reading.path()}))
    })
    .await
}

/// Brings in one paper of a project that is made after it. No helper starts for the paper alone.
async fn paper(State(site): In, Query(file): Query<File>, headers: HeaderMap, bytes: Bytes) -> Response {
    run(site, move |site| {
        expect(&headers, "application/octet-stream", "This is not a file")?;
        Ok(json!({"path": site.library.open_document(&bytes, &file.name, None)?.path()}))
    })
    .await
}

#[derive(Deserialize)]
struct Project {
    title: String,
    /// The addresses of papers that are in the library already.
    papers: Vec<String>,
}

async fn project(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let Project { title, papers } = body(&order)?;
        let papers = papers.iter().map(|path| site.library.find(path)).collect::<Result<Vec<_>>>()?;
        let reading = site.library.open_project(&title, &papers.iter().collect::<Vec<_>>())?;
        let _ = site.helpers.begin(&reading);
        Ok(json!({"path": reading.path()}))
    })
    .await
}

#[derive(Deserialize)]
struct Topic {
    title: String,
}

async fn topic(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let Topic { title } = body(&order)?;
        let reading = site.library.open_topic(&title)?;
        let _ = site.helpers.begin(&reading);
        Ok(json!({"path": reading.path()}))
    })
    .await
}

#[derive(Deserialize)]
struct Show {
    /// The address of the page. Empty: only bring the window to the front.
    #[serde(default)]
    path: String,
    /// A helper starts there.
    #[serde(default)]
    begin: bool,
}

async fn show(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let Show { path, begin } = body(&order)?;
        if begin && let Some(reading) = path.strip_prefix("/read/") {
            let _ = site.helpers.begin(&site.library.find(reading)?);
        }
        if let Some(window) = site.window.get() {
            window.show(&path);
        }
        Ok(Value::Null)
    })
    .await
}
