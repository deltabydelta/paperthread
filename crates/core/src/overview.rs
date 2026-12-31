//! Everything the map and the idea pages show, in one piece.
use crate::cited::both_ways;
use crate::error::Result;
use crate::ideas::{Answer, Question, Tie};
use crate::library::Library;
use crate::notes::Verdict;
use crate::reading::Shelf;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct Overview {
    pub readings: Vec<ReadingCard>,
    pub ideas: Vec<IdeaCard>,
}

#[derive(Debug, Serialize)]
pub struct ReadingCard {
    /// papers/smith-2020
    pub path: String,
    pub shelf: Shelf,
    pub title: String,
    pub opened: String,
    pub pages: Option<usize>,
    pub notes: usize,
    /// Proposed ideas that wait for the reader's answer.
    pub waiting: usize,
    /// It came as the reference of another paper, and the reader has not said anything about it.
    pub only_cited: bool,
    /// It lies in a project, and the reader has not said anything about it alone.
    pub only_in_project: bool,
    /// The papers of the library that it cites, as far as they were linked.
    pub cites: Vec<String>,
    /// The papers that lie beside it, whichever of the two the link was made from. For a project its papers, and for each
    /// of these also the project.
    pub beside: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct IdeaCard {
    pub name: String,
    pub title: String,
    /// The newest first.
    pub entries: Vec<EntryCard>,
    pub links: Vec<Tie>,
    pub questions: Vec<Question>,
}

#[derive(Debug, Serialize)]
pub struct EntryCard {
    pub words: String,
    pub at: String,
    pub source: Option<String>,
    pub checks: Vec<Check>,
}

/// A note that checked the words, with the first place in the PDF it rests on.
#[derive(Debug, Serialize)]
pub struct Check {
    pub note: String,
    pub heading: String,
    pub verdict: Option<Verdict>,
}

impl Library {
    pub fn overview(&self) -> Result<Overview> {
        let ideas = self.ideas();
        let (mut readings, mut notes, mut beside) = (Vec::<ReadingCard>::new(), HashMap::new(), Vec::new());
        for reading in self.readings()? {
            let own = reading.notes()?;
            let untouched = own.is_empty() && reading.talk().messages()?.is_empty() && !reading.has_remarks()?;
            let waiting = ideas.proposals(&reading)?.iter().filter(|p| p.answer == Answer::Open).count();
            readings.push(ReadingCard {
                path: reading.path(),
                shelf: reading.info.shelf,
                title: reading.info.title.clone(),
                opened: reading.info.opened.clone(),
                pages: reading.info.pdf.as_ref().map(|p| p.pages),
                notes: own.len(),
                waiting,
                cites: reading.cites()?,
                beside: Vec::new(),
                only_cited: untouched && reading.info.came_with.is_some(),
                only_in_project: untouched && reading.info.shelf == Shelf::Papers,
            });
            beside.extend(reading.beside()?.into_iter().map(|to| (reading.path(), to)));
            notes.insert(reading.path(), own);
        }
        for card in &mut readings {
            card.beside = both_ways(&beside, &card.path);
            card.only_in_project &= card.beside.iter().any(|p| p.starts_with(Shelf::Projects.folder()));
        }
        let all = ideas.all()?;
        let mut cards = Vec::new();
        for (name, idea) in &all {
            let entries = idea.entries.iter().rev().map(|e| {
                let known = e.source.as_ref().and_then(|s| notes.get(s));
                let checks = known.into_iter().flatten().filter(|n| e.notes.contains(&n.id));
                EntryCard {
                    words: e.words.clone(),
                    at: e.at.clone(),
                    source: e.source.clone().filter(|s| notes.contains_key(s)),
                    checks: checks
                        .map(|n| Check { note: n.id.clone(), heading: n.heading.clone(), verdict: n.verdict })
                        .collect(),
                }
            });
            cards.push(IdeaCard {
                name: name.clone(),
                title: idea.title.clone(),
                entries: entries.collect(),
                links: idea.links.iter().filter(|l| all.contains_key(&l.to)).cloned().collect(),
                questions: idea.questions.clone(),
            });
        }
        Ok(Overview { readings, ideas: cards })
    }
}
