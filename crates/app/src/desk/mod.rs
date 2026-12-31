//! What a helper can do with one paper, project or topic. The commands, the tools of a model and the tests all come through here,
//! and what these actions answer tells the helper what to do next.
mod project;
mod references;
mod remarks;

use crate::registers;
use paperthread_core::ideas::Answer;
use paperthread_core::notes::Link;
use paperthread_core::reading::{Added, Reading, Shelf};
use paperthread_core::talk::{Heard, Message};
use paperthread_core::text::list;
use paperthread_core::{Library, Result, markdown, pdf, refuse, store};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;
use std::time::Duration;

pub struct Desk {
    pub library: Library,
    pub reading: Reading,
}

impl Desk {
    pub fn new(library: Library, reading: &str) -> Result<Self> {
        let reading = library.find(reading)?;
        Ok(Self { library, reading })
    }

    /// The instructions. `call` is how this program is started, for a helper that uses its commands.
    pub fn guide(&self, call: Option<&str>) -> String {
        let info = &self.reading.info;
        let text = match info.shelf {
            Shelf::Papers => include_str!("../../guide/paper.md"),
            Shelf::Projects => include_str!("../../guide/project.md"),
            Shelf::Topics => include_str!("../../guide/topic.md"),
        };
        let how =
            if call.is_some() { include_str!("../../guide/commands.md") } else { include_str!("../../guide/tools.md") };
        let paper = if info.shelf == Shelf::Projects { "papers/smith-2020".into() } else { self.reading.path() };
        let papers = self.reading.papers().map_or(0, |papers| papers.len());
        text.replace("{how}", how)
            .replace("{pages_part}", include_str!("../../guide/pages.md"))
            .replace("{checking}", include_str!("../../guide/checking.md"))
            .replace("{form}", include_str!("../../guide/form.md"))
            .replace("{mistakes}", include_str!("../../guide/mistakes.md"))
            .replace("{loop}", include_str!("../../guide/loop.md"))
            .replace("{ideas}", include_str!("../../guide/ideas.md"))
            .replace("{call}", call.unwrap_or_default())
            .replace("{ref}", &self.reading.path())
            .replace("{paper}", &paper)
            .replace("{count}", &counted(papers, "paper"))
            .replace("{title}", &info.title)
            .replace("{pages}", &info.pdf.as_ref().map_or(0, |p| p.pages).to_string())
    }

    pub fn text(&self, pages: Option<&str>) -> Result<String> {
        let text = self.reading.text()?;
        let mut out = String::new();
        for page in page_range(pages.unwrap_or("1-"), text.pages.len())? {
            let [w, h] = text.pages[page - 1];
            let _ = writeln!(out, "=== page {page} of {} ({w:.0} by {h:.0} points) ===", text.pages.len());
            let _ = writeln!(out, "{}\n", text.page_text(page));
        }
        Ok(out)
    }

    pub fn find(&self, quote: &str, page: Option<usize>) -> Result<String> {
        let Link::Quote { page, text, rects, .. } = self.reading.quote_link(quote, page)? else {
            return refuse("This is not a quote");
        };
        let [w, h] = self.reading.text()?.pages[page - 1];
        let edge = |k: usize, most: fn(f32, f32) -> f32| rects.iter().map(|r| r[k]).reduce(most).unwrap_or_default();
        Ok(format!(
            "page {page}: \"{text}\"\nbox: [{:.0}, {:.0}, {:.0}, {:.0}]",
            (edge(0, f32::min) * w).floor(),
            (edge(1, f32::min) * h).floor(),
            (edge(2, f32::max) * w).ceil(),
            (edge(3, f32::max) * h).ceil()
        ))
    }

    pub fn picture(&self, page: usize, part: Option<[f32; 4]>) -> Result<PathBuf> {
        self.reading.text()?; // says why there is no page to show
        let folder = self.reading.dir.join(".pictures");
        store::make_folder(&folder)?;
        let out = folder.join(format!("page-{page}{}.png", if part.is_some() { "-box" } else { "" }));
        pdf::picture(&self.reading.pdf(), page, part, &remarks::pen_on(&self.reading, page)?, &out)?;
        Ok(out)
    }

    pub fn wait(&self, limit: Option<Duration>) -> Result<String> {
        let mut out = String::new();
        match self.reading.talk().wait(limit)? {
            Heard::Words { messages, done } => {
                let new = self.new_on_the_pages(messages.first().map_or("", |m| &m.id))?;
                if !new.is_empty() {
                    let _ = writeln!(out, "NEW ON THE PAGES, left there by the reader:\n{new}");
                }
                if !messages.is_empty() {
                    out += "THE READER WRITES:\n";
                    for m in &messages {
                        if let Some(path) = &m.shown {
                            let _ = writeln!(out, "[{}] was written with {path} on the screen", m.id);
                        }
                        if let Some(p) = &m.about {
                            let place = p.paper.as_ref().map_or(String::new(), |path| format!(" of {path}"));
                            let _ = writeln!(
                                out,
                                "[{}] is about these words on page {}{place}: \"{}\"",
                                m.id, p.page, p.text
                            );
                        }
                        let _ = write!(out, "[{}] {}\n\n", m.id, m.text);
                    }
                }
                if done {
                    out += "THE READER IS DONE. Answer what stands above, propose ideas for the map, check, and end.";
                } else {
                    out += "Save your notes, reply, and wait again.";
                }
            }
            Heard::Nothing { stop: false } => out += "NOTHING YET. Wait again in the same way.",
            Heard::Nothing { stop: true } => {
                out += "STOP. The reader is away. End now; a new helper starts when they write.";
            }
            Heard::Replaced => out += "STOP. Another helper has taken over. End now.",
        }
        Ok(out)
    }

    pub fn reply(&self, text: &str) -> Result<String> {
        self.reading.talk().reply(text)?;
        Ok("SENT. Wait again.".into())
    }

    pub fn add(&self, notes: Value, reader_asked: bool) -> Result<String> {
        self.report(&self.reading.add_notes(notes, reader_asked)?)
    }

    pub fn replace(&self, id: &str, note: &Value) -> Result<String> {
        self.report(&self.reading.replace_note(id, note)?)
    }

    pub fn remove(&self, id: &str) -> Result<String> {
        self.reading.remove_note(id)?;
        Ok(format!("REMOVED {id}"))
    }

    /// Answers below comments of the reader.
    pub fn answer(&self, answers: Value) -> Result<String> {
        let Added { ids, warnings } = self.library.answer(&self.reading, answers)?;
        let lines = ids.iter().map(|id| format!("ANSWERED {id}"));
        Ok(lines.chain(warnings.iter().map(|w| format!("CHECK THIS: {w}"))).collect::<Vec<_>>().join("\n"))
    }

    fn report(&self, added: &Added) -> Result<String> {
        let mut out = Vec::new();
        for note in self.reading.notes()?.iter().filter(|n| added.ids.contains(&n.id)) {
            let mut places: BTreeMap<Option<&str>, BTreeSet<usize>> = BTreeMap::new();
            for link in note.points.iter().flat_map(|p| &p.links) {
                if let Link::Quote { page, paper, .. } | Link::Box { page, paper, .. } = link {
                    places.entry(paper.as_deref()).or_default().insert(*page);
                }
            }
            let place = |(paper, pages): (&Option<&str>, &BTreeSet<usize>)| {
                format!("{}page {}", paper.map_or(String::new(), |p| format!("{p}, ")), list(pages))
            };
            let places: Vec<String> = places.iter().map(place).collect();
            let place = if places.is_empty() { String::new() } else { format!("({}) ", places.join("; ")) };
            out.push(format!("SAVED {}  {place}{}", note.id, note.heading));
        }
        out.extend(added.warnings.iter().map(|w| format!("CHECK THIS: {w}")));
        Ok(out.join("\n"))
    }

    /// The notes, the sources, what the reader left on the pages, the conversation and the proposed ideas.
    pub fn notes(&self) -> Result<String> {
        self.notes_with(&self.reading.talk().messages()?)
    }

    /// The same for the helper, who has then seen all words of the reader.
    pub fn catch_up(&self) -> Result<String> {
        self.notes_with(&self.reading.talk().catch_up()?)
    }

    fn notes_with(&self, talk: &[Message]) -> Result<String> {
        let (reading, sources) = (&self.reading, self.reading.sources()?);
        let mut out = markdown::notes(&reading.info, &reading.notes()?, &sources);
        for s in &sources {
            let sure = if s.confirmed { "" } else { " (not confirmed)" };
            let _ = writeln!(out, "Source {}: {} <{}>{sure}", s.id, s.title, s.url);
        }
        let left = self.on_the_pages(None)?;
        if !left.is_empty() {
            let _ = write!(out, "\n## On the pages, left there by the reader\n\n{left}");
        }
        out += &markdown::talk(talk);
        for p in self.library.ideas().proposals(reading)? {
            let answer = match p.answer {
                Answer::Open => "waits for the reader",
                Answer::Kept => "on the map",
                Answer::LeftOut => "left out by the reader",
            };
            let _ = writeln!(out, "Idea \"{}\": {answer}", p.title);
        }
        Ok(out)
    }

    pub fn check(&self) -> Result<String> {
        let (links, problems) = self.reading.check()?;
        if problems.is_empty() {
            Ok(format!("All {links} links hold."))
        } else {
            refuse(format!("{}\n{} of {links} links have a problem", problems.join("\n"), problems.len()))
        }
    }

    pub fn source(&self, mut sources: Value) -> Result<String> {
        if let Some(list) = sources.get_mut("sources") {
            sources = list.take();
        }
        let added = self.reading.add_sources(sources, registers::confirm)?;
        let line = |s: &paperthread_core::notes::Source| {
            let state = if s.confirmed { "confirmed" } else { "NOT CONFIRMED: the title was not found there" };
            format!("{}  {}  {}  ({state})", s.id, s.title, s.url)
        };
        Ok(added.iter().map(line).collect::<Vec<_>>().join("\n"))
    }

    pub fn propose(&self, ideas: Value) -> Result<String> {
        let mut out: Vec<String> =
            self.library.ideas().propose(&self.reading, ideas)?.iter().map(|w| format!("CHECK THIS: {w}")).collect();
        out.push("PROPOSED. The reader decides on the page.".into());
        Ok(out.join("\n"))
    }
}

/// The map as text.
pub fn ideas(library: &Library) -> Result<String> {
    let overview = library.overview()?;
    if overview.ideas.is_empty() {
        return Ok("The map is empty.".into());
    }
    let title = |name: &str| overview.ideas.iter().find(|i| i.name == name).map_or("", |i| i.title.as_str());
    let mut out = String::new();
    for idea in &overview.ideas {
        let _ = writeln!(out, "{}\n  {}", idea.title, idea.entries.first().map_or("", |e| e.words.as_str()));
        idea.links.iter().for_each(|l| out += &format!("  linked to \"{}\": {}\n", title(&l.to), l.why));
        idea.questions.iter().for_each(|q| out += &format!("  open question: {}\n", q.text));
    }
    Ok(out)
}

/// "1 page" or "8 pages"
fn counted(number: usize, what: &str) -> String {
    format!("{number} {what}{}", if number == 1 { "" } else { "s" })
}

/// "3" or "2-5,8" or "4-", kept inside the paper.
fn page_range(text: &str, last: usize) -> Result<Vec<usize>> {
    let mut pages = Vec::new();
    for part in text.split(',').map(str::trim) {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let number = |t: &str, open: usize| if t.is_empty() { Some(open) } else { t.trim().parse().ok() };
        let (Some(from), Some(to)) = (number(from, 1), number(to, last)) else {
            return refuse(format!("'{part}' is no page range. Write for example 3 or 2-5,8"));
        };
        pages.extend(from.max(1)..=to.min(last));
    }
    if pages.is_empty() { refuse(format!("The paper has pages 1 to {last}")) } else { Ok(pages) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ranges() {
        assert_eq!(page_range("2-4,6", 9).unwrap(), [2, 3, 4, 6]);
        assert_eq!(page_range("8-", 9).unwrap(), [8, 9]);
        assert_eq!(page_range("5-100", 6).unwrap(), [5, 6]);
        assert!(page_range("x", 9).is_err() && page_range("12", 9).is_err() && page_range("", 0).is_err());
    }
}
