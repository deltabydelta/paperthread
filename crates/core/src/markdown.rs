//! The same content as plain text pages with [[links]], which Obsidian and any editor can open.
use crate::ideas::Idea;
use crate::notes::{Kind, Link, Note, Source, Verdict};
use crate::reading::{Info, Shelf};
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
            if let Some(verdict) = note.verdict {
                let words = match (verdict, info.shelf) {
                    (Verdict::NotInPaper, Shelf::Projects) => "Not in the papers",
                    _ => verdict.words(),
                };
                let _ = write!(out, "**{words}**\n\n");
            }
            for point in &note.points {
                let own = match (point.outside, info.shelf) {
                    (false, _) => "",
                    (true, Shelf::Papers) => " (Added by the helper, not said in the paper.)",
                    (true, Shelf::Projects) => " (Added by the helper, not said in the papers.)",
                    (true, Shelf::Topics) => " (No source yet.)",
                };
                let _ = writeln!(out, "- {}{own}", point.text);
                for link in &point.links {
                    let other = link.paper().map_or(String::new(), |path| {
                        format!("[[{path}/notes|{}]], ", path.rsplit('/').next().unwrap_or(path))
                    });
                    let _ = match link {
                        Link::Quote { page, text, .. } => writeln!(out, "  - {other}page {page}: \"{text}\""),
                        Link::Box { page, label, .. } => writeln!(out, "  - {other}page {page}: {label}"),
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
        let _ = write!(out, "\n**{who}** ({}): {about}{}\n", day_and_time(&m.at), m.text);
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
