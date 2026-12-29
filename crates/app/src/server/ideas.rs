//! The map: changes to ideas, and where the reader has put them.
use super::{In, Site, action, body, run};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::store;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

const PLACES: &str = "map.json";

pub fn routes() -> Router<Arc<Site>> {
    Router::new().route("/api/map", get(places).post(keep_places)).route("/api/ideas/{name}/{action}", post(change))
}

async fn places(State(site): In) -> Response {
    run(site, |site| Ok(store::read_json::<Value>(&site.library.root.join(PLACES))?.unwrap_or(json!({})))).await
}

async fn keep_places(State(site): In, order: Bytes) -> Response {
    run(site, move |site| {
        let places: HashMap<String, [f32; 2]> = body(&order)?;
        store::write_json(&site.library.root.join(PLACES), &places)?;
        Ok(Value::Null)
    })
    .await
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum Act {
    Reword { words: String },
    Link { to: String, why: String },
    Unlink { to: String },
    Remove,
}

async fn change(State(site): In, Path((name, act)): Path<(String, String)>, order: Bytes) -> Response {
    run(site, move |site| {
        let ideas = site.library.ideas();
        match action(&act, &order)? {
            Act::Reword { words } => ideas.reword(&name, &words)?,
            Act::Link { to, why } => ideas.link(&name, &to, &why)?,
            Act::Unlink { to } => ideas.unlink(&name, &to)?,
            Act::Remove => ideas.remove(&name)?,
        }
        Ok(json!(site.library.overview()?))
    })
    .await
}
