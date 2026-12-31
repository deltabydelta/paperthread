//! What a helper can do, as tools for a model. A model that has only these can work on this one reading and on nothing
//! else.
//!
//! To add a tool, add a line to one of the lists below. Its action belongs into [`Desk`], where the commands find
//! it too.
use crate::desk::{Desk, ideas};
use crate::registers;
use paperthread_core::reading::Shelf;
use paperthread_core::{Result, refuse};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::Duration;

pub enum Output {
    Text(String),
    Picture(PathBuf),
}

type Action = fn(&Desk, &Given) -> Result<Output>;

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    /// JSON Schema of the arguments.
    pub arguments: Value,
    action: Action,
}

/// The arguments of one call.
struct Given<'a> {
    fields: &'a Map<String, Value>,
    /// So long `wait` waits before it answers that there is nothing yet.
    patience: Option<Duration>,
}

impl Given<'_> {
    fn text(&self, key: &str) -> &str {
        self.fields.get(key).and_then(Value::as_str).unwrap_or_default()
    }

    fn part(&self, key: &str) -> Value {
        self.fields.get(key).cloned().unwrap_or_default()
    }

    fn number(&self, key: &str) -> Option<usize> {
        self.fields.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok())
    }

    /// The desk of the paper that is named, or this one.
    fn at<T>(&self, desk: &Desk, action: impl FnOnce(&Desk) -> Result<T>) -> Result<T> {
        match self.text("paper") {
            "" => action(desk),
            path => action(&desk.beside(path)?),
        }
    }
}

// ------------------------------------------------------------------------------ the form of arguments

fn text() -> Value {
    json!({"type": "string"})
}

fn number() -> Value {
    json!({"type": "integer", "minimum": 1})
}

fn list_of(item: &Value) -> Value {
    json!({"type": "array", "items": item})
}

fn corners() -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
           "description": "left, top, right, bottom in points"})
}

/// Another paper than the one that is being read, or the paper of a project.
fn paper(shelf: Shelf) -> Value {
    let about = match shelf {
        Shelf::Projects => "The paper of the project, or one that it cites, such as papers/smith-2020",
        _ => {
            "A cited paper of the library, such as papers/smith-2020. Leave it out for the paper that you read together"
        }
    };
    json!({"type": "string", "description": about})
}

/// The fields that have to be there. In a project each place in a PDF names its paper.
fn needed_in(shelf: Shelf, mut needed: Vec<&'static str>) -> Vec<&'static str> {
    if shelf == Shelf::Projects {
        needed.push("paper");
    }
    needed
}

fn object(fields: &Value, needed: &[&str]) -> Value {
    json!({"type": "object", "properties": fields, "required": needed, "additionalProperties": false})
}

/// The statements of a note, with what they rest on.
fn points(shelf: Shelf) -> Value {
    let with_paper = |mut fields: Value| {
        if shelf.rests_on_pdfs() {
            fields["paper"] = paper(shelf);
        }
        fields
    };
    let quote = object(&with_paper(json!({"text": text(), "page": number()})), &needed_in(shelf, vec!["text"]));
    let quote = if shelf == Shelf::Projects { quote } else { json!({"anyOf": [text(), quote]}) };
    let spot = with_paper(json!({"page": number(), "box": corners(), "label": text()}));
    let point = json!({
        "text": text(),
        "quotes": list_of(&quote),
        "boxes": list_of(&object(&spot, &needed_in(shelf, vec!["page", "box", "label"]))),
        "sources": list_of(&text()),
        "outside": {"type": "boolean"},
    });
    list_of(&object(&point, &["text"]))
}

fn note(shelf: Shelf) -> Value {
    let note = json!({
        "kind": {"type": "string", "enum": ["said", "missed", "question", "summary"]},
        "heading": text(),
        "verdict": {"type": "string", "enum": ["correct", "partly", "wrong", "not_in_paper", "unsure"]},
        "points": points(shelf),
        "searched": list_of(&text()),
    });
    object(&note, &["kind", "heading"])
}

fn answer(shelf: Shelf) -> Value {
    let answer = json!({
        "comment": {"type": "string", "description": "The name of the comment, such as c2"},
        "paper": {"type": "string", "description": "The paper that it stands in, such as papers/smith-2020"},
        "verdict": {"type": "string", "enum": ["correct", "partly", "wrong", "not_in_paper"]},
        "points": points(shelf),
        "searched": list_of(&text()),
    });
    object(&answer, &needed_in(shelf, vec!["comment", "verdict", "points"]))
}

fn idea() -> Value {
    let link = object(&json!({"to": text(), "why": text()}), &["to", "why"]);
    let idea = json!({"title": text(), "words": text(), "notes": list_of(&text()), "questions": list_of(&text()),
                      "links": list_of(&link)});
    object(&idea, &["title", "words", "notes"])
}

fn source() -> Value {
    let source = json!({"title": text(), "authors": text(), "year": {"type": "integer"}, "url": text(), "why": text()});
    object(&source, &["title", "url", "why"])
}

// ------------------------------------------------------------------------------ the tools

fn tool(name: &'static str, about: &'static str, fields: &Value, needed: &[&str], action: Action) -> Tool {
    Tool { name, about, arguments: object(fields, needed), action }
}

fn said(text: String) -> Output {
    Output::Text(text)
}

fn for_all(shelf: Shelf) -> Vec<Tool> {
    let nothing = json!({});
    let asked = json!({"type": "boolean",
                       "description": "The reader asked for an overview without saying anything first"});
    vec![
        tool("guide", "Your instructions. Read them first.", &nothing, &[], |d, _| Ok(said(d.guide(None)))),
        tool("wait", "Wait for the reader's words. It can take many minutes to answer.", &nothing, &[], |d, g| {
            d.wait(g.patience).map(said)
        }),
        tool("reply", "Answer the reader on the page.", &json!({"text": text()}), &["text"], |d, g| {
            d.reply(g.text("text")).map(said)
        }),
        tool(
            "add",
            "Save new notes, all or none. The guide shows their form.",
            &json!({"notes": list_of(&note(shelf)), "reader_asked": asked}),
            &["notes"],
            |d, g| d.add(g.part("notes"), g.part("reader_asked").as_bool().unwrap_or(false)).map(said),
        ),
        tool("replace", "Correct one note.", &json!({"id": text(), "note": note(shelf)}), &["id", "note"], |d, g| {
            d.replace(g.text("id"), &g.part("note")).map(said)
        }),
        tool("remove", "Remove one note.", &json!({"id": text()}), &["id"], |d, g| d.remove(g.text("id")).map(said)),
        tool("notes", "All notes, sources, the conversation and the proposed ideas.", &nothing, &[], |d, _| {
            d.catch_up().map(said)
        }),
        tool("check", "Compare every link of the notes with its source again.", &nothing, &[], |d, _| {
            d.check().map(said)
        }),
        tool("ideas", "The reader's map of ideas, from everything they read.", &nothing, &[], |d, _| {
            ideas(&d.library).map(said)
        }),
        tool(
            "propose",
            "Propose ideas for the reader's map.",
            &json!({"ideas": list_of(&idea())}),
            &["ideas"],
            |d, g| d.propose(json!({"ideas": g.part("ideas")})).map(said),
        ),
    ]
}

/// What reads a PDF, for a paper and for a project.
fn for_pdfs(shelf: Shelf) -> Vec<Tool> {
    let (paper, needed) = (paper(shelf), |fields: Vec<&'static str>| needed_in(shelf, fields));
    // A paper has one list of references, its own.
    let cited = |fields: Value| {
        let mut fields = fields;
        if shelf == Shelf::Projects {
            fields["paper"] = paper.clone();
        }
        fields
    };
    let pages = json!({"type": "string", "description": "for example 1-5 or 3,7"});
    vec![
        tool(
            "text",
            "The text of the paper, to read and to quote from.",
            &json!({"pages": pages, "paper": paper}),
            &needed(vec!["pages"]),
            |d, g| g.at(d, |d| d.text(Some(g.text("pages")))).map(said),
        ),
        tool(
            "find",
            "Test a quote without saving it, and get its page and box.",
            &json!({"quote": text(), "page": number(), "paper": paper}),
            &needed(vec!["quote"]),
            |d, g| g.at(d, |d| d.find(g.text("quote"), g.number("page"))).map(said),
        ),
        tool(
            "picture",
            "See a page, or a box of it at twice the size. One pixel of a whole page is one point.",
            &json!({"page": number(), "box": corners(), "paper": paper}),
            &needed(vec!["page"]),
            |d, g| {
                let bounds = serde_json::from_value(g.part("box")).ok();
                g.at(d, |d| d.picture(g.number("page").unwrap_or(0), bounds)).map(Output::Picture)
            },
        ),
        tool(
            "answer",
            "Answer comments of the reader. Each answer stands on the page, below their words.",
            &json!({"answers": list_of(&answer(shelf))}),
            &["answers"],
            |d, g| d.answer(g.part("answers")).map(said),
        ),
        tool(
            "references",
            "The list of references, with what is known about each and which are in the library.",
            &cited(json!({})),
            &needed(vec![]),
            |d, g| g.at(d, Desk::references).map(said),
        ),
        tool(
            "fetch",
            "Get one reference: its PDF when it is free, or else its abstract.",
            &cited(json!({"number": number()})),
            &needed(vec!["number"]),
            |d, g| g.at(d, |d| d.fetch(g.number("number").unwrap_or(0))).map(said),
        ),
    ]
}

fn for_projects() -> Vec<Tool> {
    vec![
        tool("papers", "The papers of the project, each with its first words.", &json!({}), &[], |d, _| {
            d.papers().map(said)
        }),
        tool(
            "look",
            "In which papers of the project each word stands, and on which pages.",
            &json!({"words": list_of(&text())}),
            &["words"],
            |d, g| d.look(&serde_json::from_value::<Vec<String>>(g.part("words")).unwrap_or_default()).map(said),
        ),
    ]
}

fn for_topics() -> Vec<Tool> {
    vec![
        tool(
            "search",
            "Search the public register of books and papers.",
            &json!({"words": text()}),
            &["words"],
            |_, g| registers::search_as_text(g.text("words")).map(said),
        ),
        tool(
            "source",
            "Add books, papers or pages to the list that the reader sees. Every address is opened and checked.",
            &json!({"sources": list_of(&source())}),
            &["sources"],
            |d, g| d.source(g.part("sources")).map(said),
        ),
    ]
}

pub fn all(shelf: Shelf) -> Vec<Tool> {
    let mut tools = for_all(shelf);
    tools.extend(match shelf {
        Shelf::Papers => for_pdfs(shelf),
        Shelf::Projects => for_projects().into_iter().chain(for_pdfs(shelf)).collect(),
        Shelf::Topics => for_topics(),
    });
    tools
}

/// Runs a tool. A refusal is an answer that the model can act on.
pub fn run(desk: &Desk, name: &str, arguments: &Value, patience: Option<Duration>) -> Result<Output> {
    let none = Map::new();
    let fields = arguments.as_object().unwrap_or(&none);
    let Some(tool) = all(desk.reading.info.shelf).into_iter().find(|t| t.name == name) else {
        return refuse(format!("There is no tool {name} here"));
    };
    for needed in tool.arguments["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !fields.contains_key(needed) {
            return refuse(format!("{name} needs {needed}"));
        }
    }
    (tool.action)(desk, &Given { fields, patience })
}
