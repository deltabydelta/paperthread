//! What the reader leaves on the pages of a paper: comments, linked sentences, and the marks of the edit mode.
use super::{In, Named, Site, action, run};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::{get, post};
use paperthread_core::reading::Reading;
use paperthread_core::remarks::{Stroke, Taken};
use paperthread_core::talk::Passage;
use paperthread_core::{Result, refuse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/api/{shelf}/{name}/remarks", get(all))
        .route("/api/{shelf}/{name}/remarks/{action}", post(change))
        .route("/api/{shelf}/{name}/ink", get(ink))
        .route("/api/{shelf}/{name}/words/{page}", get(words))
}

async fn all(State(site): In, Path(named): Path<Named>) -> Response {
    run(site, move |site| view(site, &named.find(site)?)).await
}

fn view(site: &Site, reading: &Reading) -> Result<Value> {
    let stamp = site.library.remarks_stamp()?; // before the files are read: a change in between is then seen next time
    let mut all = json!(site.library.remarks(reading)?);
    all["stamp"] = json!(stamp);
    Ok(all)
}

async fn ink(State(site): In, Path(named): Path<Named>) -> Response {
    run(site, move |site| Ok(json!(named.find(site)?.ink()?))).await
}

/// The words of a page with their places.
async fn words(State(site): In, Path((shelf, name, page)): Path<(String, String, usize)>) -> Response {
    run(site, move |site| Ok(json!(Named { shelf, name }.find(site)?.text()?.words_on(page)))).await
}

/// `paper` is the one that the page of the remark belongs to. The answer to each change has as `undo` the order that takes
/// it back. That order is a change too, and its answer says how to do the first one again.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
enum Act {
    /// `about.paper` names the paper. The answer has the name of the comment as `id`.
    Comment {
        about: Passage,
        words: String,
    },
    Reword {
        paper: String,
        id: String,
        words: String,
    },
    /// Takes a comment or a link of two sentences away.
    Remove {
        paper: String,
        id: String,
    },
    /// Takes the answer of the helper below a comment away.
    Unanswer {
        paper: String,
        id: String,
    },
    /// Links two sentences.
    Bridge {
        from: Passage,
        to: Passage,
    },
    /// The sentence at a point of a page, in fractions of its width and height. The answer has it as `sentence`.
    Sentence {
        paper: String,
        page: usize,
        x: f32,
        y: f32,
    },
    /// Lines of the pen, highlighted words and typed words. The answer has their numbers as `ids`.
    Write {
        paper: String,
        strokes: Vec<Stroke>,
    },
    /// Other words for typed ones.
    Retype {
        paper: String,
        id: usize,
        words: String,
    },
    Erase {
        paper: String,
        ids: Vec<usize>,
    },
    /// What a removal or the eraser took away.
    PutBack {
        paper: String,
        taken: Taken,
    },
}

/// The order that takes away again what comes back with `taken`.
fn away_with(paper: &str, taken: &Taken) -> Value {
    if let Some(answer) = taken.answers.first() {
        return undo("unanswer", json!({"paper": paper, "id": answer.id}));
    }
    match taken.comments.iter().map(|c| &c.id).chain(taken.bridges.iter().map(|b| &b.id)).next() {
        Some(id) => undo("remove", json!({"paper": paper, "id": id})),
        None => {
            let ids: Vec<usize> = taken.strokes.iter().map(|s| s.id).collect();
            undo("erase", json!({"paper": paper, "ids": ids}))
        }
    }
}

fn undo(action: &str, order: Value) -> Value {
    json!({"action": action, "order": order})
}

async fn change(State(site): In, Path((shelf, name, act)): Path<(String, String, String)>, order: Bytes) -> Response {
    run(site, move |site| {
        let reading = Named { shelf, name }.find(site)?;
        let paper = |path: &str| site.library.find(path);
        let mut answer = Vec::new();
        match action(&act, &order)? {
            Act::Comment { about, words } => {
                let Some(path) = about.paper.clone() else { return refuse("Say which paper this is about") };
                let id = paper(&path)?.comment(about, &words)?;
                answer.push(("undo", undo("remove", json!({"paper": path, "id": id}))));
                answer.push(("id", json!(id)));
            }
            Act::Reword { paper: path, id, words } => {
                let before = paper(&path)?.reword(&id, &words)?;
                answer.push(("undo", undo("reword", json!({"paper": path, "id": id, "words": before}))));
            }
            Act::Remove { paper: path, id } => {
                let taken = paper(&path)?.remove_remark(&id)?;
                answer.push(("undo", undo("put-back", json!({"paper": path, "taken": taken}))));
            }
            Act::Unanswer { paper: path, id } => {
                let taken = paper(&path)?.unanswer(&id)?;
                answer.push(("undo", undo("put-back", json!({"paper": path, "taken": taken}))));
            }
            Act::Bridge { from, to } => {
                let first = paper(from.paper.as_deref().unwrap_or_default())?;
                let before = first.remarks()?.bridges.len();
                let id = site.library.bridge(&from, &to)?;
                // two sentences that were linked already stay so
                if first.remarks()?.bridges.len() > before {
                    answer.push(("undo", undo("remove", json!({"paper": first.path(), "id": id}))));
                }
                answer.push(("id", json!(id)));
            }
            Act::Sentence { paper: path, page, x, y } => {
                let place = paper(&path)?.text()?.sentence_at(page, x, y);
                let passage = place.map(|p| Passage {
                    paper: Some(path),
                    page: p.page,
                    text: p.text,
                    rects: p.rects,
                    lost: None,
                });
                return Ok(json!({"sentence": passage}));
            }
            Act::Write { paper: path, strokes } => {
                let ids = paper(&path)?.write(strokes)?;
                answer.push(("undo", undo("erase", json!({"paper": path, "ids": ids}))));
                answer.push(("ids", json!(ids)));
            }
            Act::Retype { paper: path, id, words } => {
                let before = paper(&path)?.retype(id, &words)?;
                answer.push(("undo", undo("retype", json!({"paper": path, "id": id, "words": before}))));
            }
            Act::Erase { paper: path, ids } => {
                let taken = paper(&path)?.erase(&ids)?;
                if !taken.strokes.is_empty() {
                    answer.push(("undo", undo("put-back", json!({"paper": path, "taken": taken}))));
                }
            }
            Act::PutBack { paper: path, taken } => {
                answer.push(("undo", away_with(&path, &taken)));
                paper(&path)?.put_back(taken)?;
            }
        }
        let mut all = view(site, &reading)?;
        answer.into_iter().for_each(|(name, value)| all[name] = value);
        Ok(all)
    })
    .await
}
