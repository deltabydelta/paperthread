//! The model that helps, and speech.
use super::{In, Site, body, expect, run};
use crate::{commands, keys, local, speech};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::engine::{Engine, PRESETS, preset};
use paperthread_core::{Library, Result, refuse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

const MOST_SOUND: usize = 60_000_000; // half an hour

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/api/engine", get(|State(s): In| run(s, |s| engines(&s.library))).post(choose))
        .route("/api/speech", post(hear).layer(DefaultBodyLimit::max(MOST_SOUND)))
}

#[derive(Deserialize)]
struct Choice {
    /// The key of a preset, "service" for a model that is only an address, or "wake" to see the models of this computer.
    engine: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    key: String,
}

async fn choose(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let Choice { engine, url, model, key } = body(&order)?;
        match preset(&engine) {
            _ if engine == "wake" => local::wake()?,
            _ if engine == "service" => commands::choose_service(&site.library.root, &url, &model, Some(&key))?,
            Some(p) => p.engine().save(&site.library.root)?,
            None => return refuse("There is no such engine"),
        }
        engines(&site.library)
    })
    .await
}

fn engines(library: &Library) -> Result<Value> {
    let now = Engine::of(&library.root)?;
    let known: Vec<Value> = PRESETS
        .iter()
        .map(|p| json!({"key": p.key, "about": p.about, "installed": p.is_installed(), "chosen": p.engine() == now}))
        .collect();
    let service = match now.address() {
        Some((url, model)) => json!({"url": url, "model": model, "key": keys::of(url)?.is_some()}),
        None => Value::Null,
    };
    let local::Found { local, asleep } = local::look(&now);
    Ok(json!({"name": now.name, "known": known, "service": service, "local": local, "asleep": asleep}))
}

#[derive(Deserialize)]
struct Language {
    language: Option<String>,
}

async fn hear(State(site): In, Query(q): Query<Language>, headers: HeaderMap, sound: Bytes) -> Response {
    run(site, move |site| {
        expect(&headers, "audio/wav", "This is not a recording")?;
        let named = |l: &String| l.len() < 20 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let language = q.language.filter(named).unwrap_or_else(|| "en-US".into());
        Ok(json!({"text": speech::write_down(&site.library.root, &sound, &language)?}))
    })
    .await
}
