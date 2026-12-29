//! What a helper can do with the works that the paper cites.
use super::Desk;
use crate::errands;
use paperthread_core::cited::{EntryCard, Status};
use paperthread_core::reading::{Reading, Shelf};
use paperthread_core::{Result, refuse};
use std::fmt::Write;

/// One entry with its state. Long texts of the registers come only with `fetch`.
fn line(entry: &EntryCard) -> String {
    let state = match (entry.status, &entry.paper) {
        (Status::Here, Some(paper)) => format!("in the library as {}", paper.path),
        (Status::Open, _) => "not looked for yet".into(),
        (Status::Unknown, _) => "no public register knows it".into(),
        _ => "needs a manual import".into(),
    };
    format!("{}. {}\n   {state}", entry.number, entry.text)
}

impl Desk {
    /// A desk for a paper that belongs to this one: cited, citing, or open beside it. In a project: one of its papers, or
    /// one that belongs to these. The text of a PDF could try to lead a helper to other papers of the library, so those
    /// stay closed.
    pub fn beside(&self, path: &str) -> Result<Self> {
        let mut near = path == self.reading.path() || self.is_near(&self.reading, path)?;
        if !near && self.reading.info.shelf == Shelf::Projects {
            for paper in self.reading.papers()? {
                near = near || self.is_near(&paper, path)?;
            }
            if !near {
                return refuse(format!("{path} is not in this project, and none of its papers cites it"));
            }
        }
        if !near {
            return refuse(format!("{path} is neither cited nor open beside this paper. See the references"));
        }
        Self::new(self.library.clone(), path)
    }

    fn is_near(&self, reading: &Reading, path: &str) -> Result<bool> {
        let view = self.library.references(reading)?;
        let mut near = view.entries.iter().filter_map(|e| e.paper.as_ref()).chain(&view.beside).chain(&view.cited_by);
        Ok(near.any(|p| p.path == path))
    }

    pub fn references(&self) -> Result<String> {
        let view = self.library.references(&self.reading)?;
        let mut out: Vec<String> = view.entries.iter().map(line).collect();
        if out.is_empty() {
            out.push("No list of references was found in this paper.".into());
        }
        for paper in &view.beside {
            out.push(format!("Open beside this paper: {} \"{}\"", paper.path, paper.title));
        }
        for paper in &view.cited_by {
            out.push(format!("Cited by a paper of the library: {} \"{}\"", paper.path, paper.title));
        }
        Ok(out.join("\n"))
    }

    /// Gets one reference and says what came of it.
    pub fn fetch(&self, number: usize) -> Result<String> {
        let entry = |desk: &Self| -> Result<EntryCard> {
            let entries = desk.library.references(&desk.reading)?.entries;
            match entries.into_iter().find(|e| e.number == number) {
                Some(entry) => Ok(entry),
                None => refuse(format!("The list has no reference {number}")),
            }
        };
        let mut now = entry(self)?;
        if now.status != Status::Here {
            errands::fetch(&self.library, &self.reading, &now.text)?;
            now = entry(self)?;
        }
        let mut out = line(&now);
        if let Some(found) = &now.found {
            let _ = write!(out, "\n{} {}", found.title, found.url);
            if !found.summary.is_empty() {
                let _ = write!(out, "\nAbstract: {}", found.summary);
            }
        }
        Ok(out)
    }
}
