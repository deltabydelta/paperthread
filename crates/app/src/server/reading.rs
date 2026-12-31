//! A paper, project or topic: its page, its PDF, everything the page shows, and what the reader does there.
use super::library::{File, MOST_FILE};
use super::{In, Named, Site, action, asset, expect, run};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use paperthread_core::Result;
use paperthread_core::engine::Engine;
use paperthread_core::ideas::Answer;
use paperthread_core::reading::Reading;
use paperthread_core::talk::{Passage, State as Work};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/read/{shelf}/{name}", get(page))
        .route("/read/{shelf}/{name}/paper.pdf", get(paper))
        .route("/api/{shelf}/{name}", get(state))
        .route("/api/{shelf}/{name}/replace", post(replace).layer(DefaultBodyLimit::max(MOST_FILE)))
        .route("/api/{shelf}/{name}/{action}", post(change))
}

async fn page(State(site): In, Path(named): Path<Named>) -> Response {
    match named.find(&site) {
        Ok(_) => asset("reading.html"),
        Err(problem) => (StatusCode::NOT_FOUND, problem.to_string()).into_response(),
    }
}

async fn paper(State(site): In, Path(named): Path<Named>) -> Response {
    let read = tokio::task::spawn_blocking(move || std::fs::read(named.find(&site).ok()?.pdf()).ok());
    match read.await {
        Ok(Some(bytes)) => ([(CONTENT_TYPE, "application/pdf")], bytes).into_response(),
        _ => (StatusCode::NOT_FOUND, "The PDF is not there").into_response(),
    }
}

async fn state(State(site): In, Path(named): Path<Named>) -> Response {
    run(site, move |site| state_of(site, &named.find(site)?)).await
}

fn state_of(site: &Site, reading: &Reading) -> Result<Value> {
    let (path, all) = (reading.path(), site.library.ideas().all()?);
    let proposals: Vec<Value> = site
        .library
        .ideas()
        .proposals(reading)?
        .iter()
        .filter(|p| p.answer == Answer::Open)
        .map(|p| {
            let known = all.get(&p.idea).and_then(|i| i.entries.last()).map(|e| &e.words);
            json!({"id": p.id, "title": p.title, "words": p.words, "notes": p.notes, "links": p.links,
                   "questions": p.questions, "before": known})
        })
        .collect();
    let on_the_map: Vec<Value> = all
        .iter()
        .filter(|(_, idea)| idea.entries.iter().any(|e| e.source.as_deref() == Some(&path)))
        .map(|(name, idea)| json!({"name": name, "title": idea.title}))
        .collect();
    let engine = Engine::of(&site.library.root)?;
    let mut talk = json!(reading.talk().status()?);
    talk["running"] = json!(site.helpers.is_running(&path));
    talk["trouble"] = json!(site.helpers.trouble(&path));
    Ok(json!({
        "reading": {"path": path, "shelf": reading.info.shelf, "title": reading.info.title,
                    "pages": reading.info.pdf.as_ref().map(|p| p.pages), "version": reading.info.version(),
                    "made_from": reading.info.original.as_ref().and(reading.info.pdf.as_ref()).map(|p| &p.file)},
        "notes": reading.notes()?,
        "sources": reading.sources()?,
        "proposals": proposals,
        "ideas": on_the_map,
        "talk": talk,
        "engine": {"name": engine.name, "starts": engine.starts_itself()},
        "cited": {"stamp": reading.cited_stamp(), "progress": site.errands.progress(&path)},
        "remarks": site.library.remarks_stamp()?,
    }))
}

/// Another PDF for the same paper. The answer says how many places on its pages were found in it, and how many were not.
async fn replace(
    State(site): In,
    Path(named): Path<Named>,
    Query(file): Query<File>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    run(site, move |site| {
        expect(&headers, "application/octet-stream", "This is not a file")?;
        Ok(exchanged(site.library.replace_pdf(&named.find(site)?, &bytes, &file.name)?))
    })
    .await
}

fn exchanged((moved, lost): (usize, usize)) -> Value {
    json!({"moved": moved, "lost": lost})
}

/// What the reader can do. The name of the action stands in the address, its fields in the body.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum Act {
    Say {
        text: String,
        #[serde(default)]
        about: Option<Passage>,
        /// The paper on the screen.
        #[serde(default)]
        shown: Option<String>,
    },
    /// The reader is there: a helper starts if none is.
    Begin,
    Done,
    /// Another name for the paper, the project or the topic. Its address stays.
    Rename {
        title: String,
    },
    /// Puts the PDF back that the paper had before.
    TakeBack,
    /// Puts a proposed idea on the map, in the reader's words and with the links that they chose.
    Keep {
        id: String,
        words: String,
        #[serde(default)]
        links: Vec<String>,
    },
    Leave {
        id: String,
    },
}

async fn change(State(site): In, Path((shelf, name, act)): Path<(String, String, String)>, order: Bytes) -> Response {
    run(site, move |site| {
        let reading = Named { shelf, name }.find(site)?;
        let (talk, ideas) = (reading.talk(), site.library.ideas());
        let act: Act = action(&act, &order)?;
        if matches!(act, Act::Say { .. } | Act::Begin) && talk.state()? == Work::Done {
            talk.reopen()?;
        }
        match act {
            Act::Say { text, about, shown } => {
                let other = |paper: Option<String>| paper.filter(|p| *p != reading.path());
                talk.ask(&text, about.map(|a| Passage { paper: other(a.paper), ..a }), other(shown))?;
                let _ = site.helpers.begin(&reading); // the state says what went wrong
            }
            Act::Begin => drop(site.helpers.begin(&reading)),
            Act::Done => talk.finish()?,
            Act::Rename { title } => return state_of(site, &site.library.rename(&reading, &title)?),
            Act::TakeBack => return Ok(exchanged(site.library.take_back_pdf(&reading)?)),
            Act::Keep { id, words, links } => drop(ideas.keep(&reading, &id, &words, &links)?),
            Act::Leave { id } => ideas.leave_out(&reading, &id)?,
        }
        state_of(site, &reading)
    })
    .await
}
