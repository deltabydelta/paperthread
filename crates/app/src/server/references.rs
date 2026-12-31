//! The references of a paper: what is known about them, and everything a page can do with them.
use super::browser::go;
use super::library::{File, MOST_FILE};
use super::{In, Named, Site, action, expect, run};
use crate::browser::{Aim, Place};
use crate::registers;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::cited::Found;
use paperthread_core::reading::Reading;
use paperthread_core::text::Rect;
use paperthread_core::{Result, refuse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/api/{shelf}/{name}/references", get(all))
        .route("/api/{shelf}/{name}/references/{action}", post(change))
        .route("/api/{shelf}/{name}/attach", post(attach).layer(DefaultBodyLimit::max(MOST_FILE)))
}

async fn all(State(site): In, Path(named): Path<Named>) -> Response {
    run(site, move |site| view(site, &named.find(site)?)).await
}

fn view(site: &Site, reading: &Reading) -> Result<Value> {
    let mut all = json!(site.library.references(reading)?);
    all["stamp"] = json!(reading.cited_stamp());
    all["progress"] = json!(site.errands.progress(&reading.path()));
    Ok(all)
}

/// A document that the reader has: for an entry of the list, or only to lie beside this paper.
async fn attach(
    State(site): In,
    Path(named): Path<Named>,
    Query(file): Query<File>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    run(site, move |site| {
        expect(&headers, "application/octet-stream", "This is not a file")?;
        let reading = named.find(site)?;
        let entry = match file.entry.filter(|n| *n > 0) {
            Some(number) => {
                let entries = site.library.references(&reading)?.entries;
                let Some(entry) = entries.into_iter().find(|e| e.number == number) else {
                    return refuse(format!("The list has no reference {number}"));
                };
                Some(entry.text)
            }
            None => None,
        };
        let paper = site.library.bring_in(&bytes, &file.name, &reading, entry.as_deref())?;
        reading.put_beside(&paper)?;
        let mut all = view(site, &reading)?;
        all["path"] = json!(paper.path());
        Ok(all)
    })
    .await
}

/// `text` is always the whole text of an entry.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum Act {
    /// Looks for every reference that is not in the library, and fetches the free ones.
    GetAll,
    Get {
        text: String,
    },
    Stop,
    /// Links a paper of the library with this one. Each lies beside the other as a tab.
    Beside {
        path: String,
    },
    Apart {
        path: String,
    },
    /// Gives a paper the place 1, 2 or 3 on the page, or with 0 none. The first place is the main source.
    Pin {
        path: String,
        place: usize,
    },
    /// Links marked words of the paper to an entry, or to a work that is in no list.
    Place {
        page: usize,
        rects: Vec<Rect>,
        words: String,
        text: String,
    },
    /// Works that fit some words. The answer has them as `results`.
    Search {
        words: String,
    },
    /// Opens the site of a work in the built in browser, or searches the web for it. `place` are words of the text that
    /// will lead to what is imported there.
    Visit {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        place: Option<Place>,
        #[serde(default)]
        words: String,
    },
    /// The reader chose one of the results.
    Found {
        text: String,
        found: Found,
    },
}

async fn change(State(site): In, Path((shelf, name, act)): Path<(String, String, String)>, order: Bytes) -> Response {
    run(site, move |site| {
        let reading = Named { shelf, name }.find(site)?;
        let (mut results, mut url) = (None, None);
        match action(&act, &order)? {
            Act::GetAll => site.errands.get_all(&reading)?,
            Act::Get { text } => site.errands.get(&reading, text.trim()),
            Act::Stop => site.errands.stop(&reading.path()),
            Act::Beside { path } => reading.put_beside(&site.library.find(&path)?)?,
            Act::Apart { path } => reading.take_away(&site.library.find(&path)?)?,
            Act::Pin { path, place } => reading.pin(&site.library.find(&path)?, place)?,
            Act::Place { page, rects, words, text } => reading.put_place(page, rects, &words, &text)?,
            Act::Search { words } => results = Some(registers::search(&words)?),
            Act::Visit { text, place, words } => {
                let found = text.as_ref().map_or(Ok(None), |t| reading.found(t))?;
                let wanted = text.clone().unwrap_or(words);
                let to = found.as_ref().and_then(registers::page_of);
                url = go(site, to, &wanted, Aim { citing: Some(reading.path()), entry: text, place })?;
            }
            Act::Found { text, mut found } => {
                registers::complete(&mut found)?;
                reading.keep_found(&text, Some(found))?;
            }
        }
        let mut all = view(site, &reading)?;
        if let Some(url) = url {
            all["url"] = json!(url); // without a window the page opens it itself
        }
        if let Some(results) = results {
            all["results"] = json!(results);
        }
        Ok(all)
    })
    .await
}
