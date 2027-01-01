//! What a helper learns about the pages: the reader's comments, the sentences they linked, and the marks of the edit mode.
use super::{Desk, counted};
use paperthread_core::notes::Verdict;
use paperthread_core::remarks::{Drawn, Inked};
use paperthread_core::talk::Passage;
use paperthread_core::text::list;
use paperthread_core::{Reading, Result, store};
use std::collections::BTreeSet;
use std::fmt::Write;

impl Desk {
    /// Everything that the reader left on the pages, or only what came later than `since`. Empty when there is nothing.
    pub(super) fn on_the_pages(&self, since: Option<&str>) -> Result<String> {
        let own = self.reading.path();
        let counts = |at: &str| since.is_none_or(|since| store::is_later(at, since));
        let page = |paper: &str, page: usize| {
            if paper == own { format!("page {page}") } else { format!("{paper}, page {page}") }
        };
        let gone = |lost: bool| if lost { " (not in the new PDF)" } else { "" };
        let end = |end: &Passage| {
            let place = page(end.paper.as_deref().unwrap_or(&own), end.page);
            format!("{place}, \"{}\"{}", end.text, gone(end.lost.is_some()))
        };
        let (seen, mut out) = (self.library.remarks(&self.reading)?, String::new());
        for c in seen.comments.iter().filter(|c| counts(&c.at)) {
            let place = page(&c.paper, c.page);
            let _ = writeln!(out, "- {}, at {place}, \"{}\"{}, they wrote: {}", c.id, c.text, gone(c.lost), c.words);
            if let Some(answer) = &c.answer {
                let verdict = answer.verdict.map_or("", Verdict::words);
                let points: Vec<&str> = answer.points.iter().map(|p| p.text.as_str()).collect();
                let old = if answer.heading == c.words { "" } else { " They have changed their words since." };
                let _ = writeln!(out, "  The answer below it ({verdict}): {}{old}", points.join(" "));
            }
        }
        for b in seen.bridges.iter().filter(|b| counts(&b.at)) {
            let _ = writeln!(out, "- They linked two sentences: {} with {}", end(&b.ends[0]), end(&b.ends[1]));
        }
        for paper in self.library.papers_of(&self.reading)? {
            let of = if paper.path() == own { String::new() } else { format!(" of {}", paper.path()) };
            if paper.info.replaced_at.as_deref().is_some_and(counts) {
                let long = counted(paper.info.pdf.as_ref().map_or(0, |p| p.pages), "page");
                let _ =
                    writeln!(out, "- They put another PDF{of} in place of the old one. It has {long}. Read it again.");
            }
            let mut pages = BTreeSet::new();
            for Inked { stroke, lost, .. } in paper.ink()?.iter().filter(|s| counts(&s.at)) {
                let place = format!("{}{}", page(&paper.path(), stroke.page), gone(lost.is_some()));
                let _ = match &stroke.drawn {
                    Drawn::Words { text, .. } => writeln!(out, "- They highlighted, on {place}: \"{text}\""),
                    Drawn::Typed { typed, .. } => writeln!(out, "- They typed on {place}: {typed}"),
                    Drawn::Line { .. } => {
                        pages.insert(stroke.page);
                        Ok(())
                    }
                };
            }
            if !pages.is_empty() {
                let _ = writeln!(out, "- They wrote by hand on page {}{of}. `picture` shows it.", list(&pages));
            }
        }
        Ok(out)
    }

    /// The same for the words of the reader that are handed over now: what is new since the ones before them.
    pub(super) fn new_on_the_pages(&self, first: &str) -> Result<String> {
        let talk = self.reading.talk().messages()?;
        let before = talk.iter().take_while(|m| m.id != first).filter(|m| m.is_from_the_reader()).last();
        self.on_the_pages(before.map(|m| m.at.as_str()))
    }
}

/// The lines of the pen on one page.
pub(super) fn pen_on(reading: &Reading, page: usize) -> Result<Vec<Vec<[f32; 2]>>> {
    let on_page = reading.ink()?.into_iter().filter(|s| s.stroke.page == page);
    Ok(on_page.filter_map(|s| if let Drawn::Line { points } = s.stroke.drawn { Some(points) } else { None }).collect())
}
