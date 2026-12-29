//! The bar of the built in browser.
use super::{In, Site, action, body, run};
use crate::browser::{Aim, Browser, Seen, address_of, look_up, search_in};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::{Result, refuse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/api/browser", get(|State(s): In| run(s, |s| asked(s, |b| Ok(b.look())))))
        .route("/api/browser/{action}", post(change))
        .route("/api/visit", post(visit))
}

#[derive(Deserialize)]
struct Visit {
    words: String,
}

/// From the start page: what is imported belongs to no other paper.
async fn visit(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let Visit { words } = body(&order)?;
        Ok(json!({"url": go(site, None, &words, Aim::default())?}))
    })
    .await
}

/// Opens the address `to`, or else a search for the words that are wanted. Without a window that could show it, the
/// answer is the address, and the page opens it itself.
pub fn go(site: &Site, to: Option<String>, wanted: &str, aim: Aim) -> Result<Option<String>> {
    let wanted = wanted.trim();
    let search = search_in(&site.library)?;
    let url = match to {
        None if wanted.is_empty() => look_up("", search),
        to => address_of(to.as_deref().unwrap_or(wanted), search)?,
    };
    match site.window.get().and_then(|w| w.browser()) {
        Some(browser) => browser.visit(url, wanted, aim).map(|()| None),
        None => Ok(Some(url.into())),
    }
}

fn asked(site: &Site, question: impl FnOnce(&Browser) -> Result<Seen>) -> Result<Value> {
    match site.window.get().and_then(|w| w.browser()) {
        Some(browser) => Ok(json!(question(browser)?)),
        None => refuse("The browser needs the Paperthread window"),
    }
}

async fn change(State(site): In, Path(act): Path<String>, order: Bytes) -> Response {
    run(site, move |site| {
        let act = action(&act, &order)?;
        asked(site, |browser| browser.act(act))
    })
    .await
}
