//! The same content as plain text pages with [[links]], which Obsidian and any editor can open.
use crate::ideas::Idea;
use crate::notes::{Kind, Link, Note, Source, Verdict};
use crate::reading::{Info, Shelf};
use crate::remarks::{Drawn, Inked, Remarks};
use crate::talk::{Message, Who};
use std::collections::BTreeMap;
use std::fmt::Write;

const SECTIONS: [(Kind, &str); 4] = [
    (Kind::Said, "What you said"),
    (Kind::Missed, "What you missed"),
    (Kind::Question, "Your questions"),
    (Kind::Summary, "In plain language"),
];

pub fn notes(info: &Info, notes: &[Note], sources: &[Source]) -> String {
    let mut out = format!("# {}\n", info.title);
    for (kind, title) in SECTIONS {
        let chosen: Vec<&Note> = notes.iter().filter(|n| n.kind == kind).collect();
        if !chosen.is_empty() {
            let _ = write!(out, "\n## {title}\n");
        }
        for note in chosen {
            let _ = write!(out, "\n### {}: {}\n\n", note.id, note.heading);
            checked(&mut out, note, info.shelf, sources);
        }
    }
    out
}

/// The verdict of a note, its points with their evidence, and the words that were searched.
fn checked(out: &mut String, note: &Note, shelf: Shelf, sources: &[Source]) {
    if let Some(verdict) = note.verdict {
        let words = match (verdict, shelf) {
            (Verdict::NotInPaper, Shelf::Projects) => "Not in the papers",
            _ => verdict.words(),
        };
        let _ = write!(out, "**{words}**\n\n");
    }
    for point in &note.points {
        let own = match (point.outside, shelf) {
            (false, _) => "",
            (true, Shelf::Papers) => " (Added by the helper, not said in the paper.)",
            (true, Shelf::Projects) => " (Added by the helper, not said in the papers.)",
            (true, Shelf::Topics) => " (No source yet.)",
        };
        let _ = writeln!(out, "- {}{own}", point.text);
        for link in &point.links {
            let other = link.paper().map_or(String::new(), |path| format!("{}, ", other_paper(path, "notes")));
            let lost = if link.is_lost() { " (not in the new PDF)" } else { "" };
            let _ = match link {
                Link::Quote { page, text, .. } => writeln!(out, "  - {other}page {page}: \"{text}\"{lost}"),
                Link::Box { page, label, .. } => writeln!(out, "  - {other}page {page}: {label}{lost}"),
                Link::Source { id } => match sources.iter().find(|s| s.id == *id) {
                    Some(s) => writeln!(out, "  - [{}]({})", s.title, s.url),
                    None => writeln!(out, "  - {id}"),
                },
            };
        }
    }
    for s in &note.searched {
        let papers = if s.papers.is_empty() { String::new() } else { format!(" in {}", s.papers.join(", ")) };
        let _ = writeln!(out, "- Searched for \"{}\": {} found{papers}", s.term, s.count);
    }
}

fn other_paper(path: &str, page: &str) -> String {
    format!("[[{path}/{page}|{}]]", path.rsplit('/').next().unwrap_or(path))
}

/// What the reader wrote on the pages of a paper, and the sentences that they linked.
pub fn remarks(info: &Info, remarks: &Remarks, ink: &[Inked]) -> String {
    let mut out = format!("# On the pages of {}\n", info.title);
    for c in &remarks.comments {
        let lost = if c.place.lost.is_some() { " (not in the new PDF)" } else { "" };
        let _ = write!(out, "\n## {}, page {}{lost}\n\n> {}\n\n{}\n", c.id, c.place.page, c.place.text, c.words);
        if let Some(answer) = &c.answer {
            let _ = write!(out, "\n### Answer of {}\n\n", answer.by.as_deref().unwrap_or("the helper"));
            checked(&mut out, answer, info.shelf, &[]);
        }
    }
    if !remarks.bridges.is_empty() {
        out.push_str("\n## Linked sentences\n\n");
    }
    for b in &remarks.bridges {
        let other = b.to.paper.as_deref().map_or(String::new(), |path| format!("{}, ", other_paper(path, "remarks")));
        let _ = writeln!(out, "- page {}: \"{}\"", b.from.page, b.from.text);
        let _ = writeln!(out, "  - {other}page {}: \"{}\"", b.to.page, b.to.text);
    }
    let (mut highlighted, mut typed) = (String::new(), String::new());
    for Inked { stroke, lost, .. } in ink {
        let (page, lost) = (stroke.page, if lost.is_some() { " (not in the new PDF)" } else { "" });
        let _ = match &stroke.drawn {
            Drawn::Words { text, .. } => writeln!(highlighted, "- page {page}: \"{text}\"{lost}"),
            Drawn::Typed { typed: words, .. } => {
                writeln!(typed, "- page {page}: {}{lost}", words.replace('\n', "\n  "))
            }
            Drawn::Line { .. } => Ok(()),
        };
    }
    for (title, list) in [("Highlighted", highlighted), ("Typed on the pages", typed)] {
        if !list.is_empty() {
            let _ = write!(out, "\n## {title}\n\n{list}");
        }
    }
    out
}

pub fn talk(messages: &[Message]) -> String {
    let mut out = String::new();
    for m in messages {
        let who = match m.from {
            Who::Reader => "Reader",
            Who::Helper => m.by.as_deref().unwrap_or("Helper"),
        };
        let about = m.about.as_ref().map_or(String::new(), |p| format!("(about \"{}\") ", p.text));
        let shown = m.shown.as_ref().map_or(String::new(), |path| format!("(with {path} on the screen) "));
        let _ = write!(out, "\n**{who}** ({}): {shown}{about}{}\n", day_and_time(&m.at), m.text);
    }
    if out.is_empty() { out } else { format!("\n## Conversation\n{out}") }
}

fn day_and_time(at: &str) -> String {
    at.chars().take(16).collect::<String>().replace('T', " ")
}

/// A file name that every system and Obsidian accept.
pub fn file_name(title: &str) -> String {
    let clean: String =
        title.chars().map(|c| if "/\\:*?\"<>|#^[]".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}.md", clean.trim_matches('.'))
}

fn wiki(title: &str) -> String {
    format!("[[{}]]", file_name(title).trim_end_matches(".md"))
}

pub fn idea(name: &str, idea: &Idea, all: &BTreeMap<String, Idea>) -> String {
    let mut out = format!("# {}\n\n", idea.title);
    if let Some(now) = idea.entries.last() {
        let _ = write!(out, "{}\n\n", now.words);
    }
    let mut sources: Vec<&str> = Vec::new();
    for source in idea.entries.iter().rev().filter_map(|e| e.source.as_deref()) {
        if !sources.contains(&source) {
            sources.push(source);
            let _ = writeln!(out, "- From [[{source}/notes|{}]]", source.rsplit('/').next().unwrap_or(source));
        }
    }
    let own = idea.links.iter().filter_map(|l| Some((&all.get(&l.to)?.title, &l.why)));
    let from_others = all.values().filter_map(|i| Some((&i.title, &i.links.iter().find(|l| l.to == name)?.why)));
    let links: Vec<_> = own.chain(from_others).collect();
    if !links.is_empty() {
        out.push_str("\n## Linked ideas\n\n");
        for (title, why) in links {
            let _ = writeln!(out, "- {}: {why}", wiki(title));
        }
    }
    if !idea.questions.is_empty() {
        out.push_str("\n## Open questions\n\n");
        for q in &idea.questions {
            let _ = writeln!(out, "- {}", q.text);
        }
    }
    if idea.entries.len() > 1 {
        out.push_str("\n## Earlier\n\n");
        for e in idea.entries.iter().rev().skip(1) {
            let _ = writeln!(out, "- {}: {}", day_and_time(&e.at), e.words);
        }
    }
    out.push_str(
        "\n---\nWritten by Paperthread. Change the idea there, because this page is written again each time.\n",
    );
    out
}
