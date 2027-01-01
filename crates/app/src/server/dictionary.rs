//! What words mean, without a model.
use super::{In, Site, body, run};
use crate::dictionary;
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::response::Response;
use axum::routing::post;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn routes() -> Router<Arc<Site>> {
    Router::new().route("/api/dictionary", post(look_up))
}

#[derive(Deserialize)]
struct Marked {
    words: String,
}

async fn look_up(State(site): In, order: Bytes) -> Response {
    run(site, move |_| {
        let Marked { words } = body(&order)?;
        Ok(json!(dictionary::look_up(&words)?))
    })
    .await
}
