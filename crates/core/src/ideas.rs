//! What the reader has understood: one page per idea, in their own words, with its history and its links.
//!
//! A helper can only propose. An idea changes when the reader accepts, corrects or rewrites it.
use crate::error::{Error, Result, all, refuse};
use crate::notes::Kind;
use crate::reading::Reading;
use crate::{markdown, store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// One state of the understanding. The newest is the present one, the others show how it changed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub words: String,
    pub at: String,
    /// The paper or topic it came from. None: the reader wrote it on the idea's page, and nobody checked it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Notes of that paper or topic that check it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// A link to another idea, with the reason. It counts for both.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tie {
    pub to: String,
    pub why: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    pub at: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Idea {
    pub title: String,
    pub created: String,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub links: Vec<Tie>,
    #[serde(default)]
    pub questions: Vec<Question>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Open,
    Kept,
    LeftOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposedLink {
    /// The title of the other idea.
    pub to: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proposal {
    pub id: String,
    pub idea: String,
    pub title: String,
    pub words: String,
    pub notes: Vec<String>,
    pub links: Vec<ProposedLink>,
    pub questions: Vec<String>,
    pub answer: Answer,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalDraft {
    title: String,
    words: String,
    notes: Vec<String>,
    #[serde(default)]
    links: Vec<ProposedLink>,
    #[serde(default)]
    questions: Vec<String>,
}

pub struct Ideas {
    dir: PathBuf,
}

impl Ideas {
    pub fn new(library: &Path) -> Self {
        Self { dir: library.join("ideas") }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    pub fn get(&self, name: &str) -> Result<Option<Idea>> {
        if store::is_slug(name) { store::read_json(&self.file(name)) } else { Ok(None) }
    }

    fn existing(&self, name: &str) -> Result<Idea> {
        self.get(name)?.map_or_else(|| refuse(format!("There is no idea {name}")), Ok)
    }

    /// All ideas by their folder name.
    pub fn all(&self) -> Result<BTreeMap<String, Idea>> {
        let mut found = BTreeMap::new();
        let Ok(folder) = std::fs::read_dir(&self.dir) else { return Ok(found) };
        for path in folder.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
            if let Some(idea) = self.get(&name)? {
                found.insert(name, idea);
            }
        }
        Ok(found)
    }

    /// Writes an idea and, for Obsidian and any other reader of plain text, its page and those of its neighbours.
    fn save(&self, name: &str, idea: &Idea) -> Result<()> {
        store::write_json(&self.file(name), idea)?;
        let ideas = self.all()?;
        let near = ideas.iter().filter(|(n, i)| {
            *n == name || i.links.iter().any(|l| l.to == name) || idea.links.iter().any(|l| l.to == **n)
        });
        for (name, idea) in near {
            let path = self.dir.join(markdown::file_name(&idea.title));
            store::write(&path, markdown::idea(name, idea, &ideas).as_bytes())?;
        }
        Ok(())
    }

    fn open(&self) -> Result<store::Lock> {
        store::make_folder(&self.dir)?;
        store::lock(&self.dir)
    }

    /// The reader says it in new words on the idea's page.
    pub fn reword(&self, name: &str, words: &str) -> Result<()> {
        let words = words.trim();
        if words.is_empty() {
            return refuse("There are no words to save");
        }
        let _lock = self.open()?;
        let mut idea = self.existing(name)?;
        if idea.entries.last().is_none_or(|e| e.words != words) {
            idea.entries.push(Entry { words: words.into(), at: store::now(), source: None, notes: Vec::new() });
            self.save(name, &idea)?;
        }
        Ok(())
    }

    /// Links two ideas. A pair has one link; a new reason replaces the old one.
    pub fn link(&self, from: &str, to: &str, why: &str) -> Result<()> {
        let _lock = self.open()?;
        let mut idea = self.existing(from)?;
        self.existing(to)?;
        if from == to || why.trim().is_empty() {
            return refuse("A link needs two different ideas and a reason");
        }
        self.drop_tie(to, from)?;
        idea.links.retain(|l| l.to != to);
        idea.links.push(Tie { to: to.into(), why: why.trim().into(), at: store::now() });
        self.save(from, &idea)
    }

    pub fn unlink(&self, one: &str, other: &str) -> Result<()> {
        let _lock = self.open()?;
        self.drop_tie(one, other)?;
        self.drop_tie(other, one)
    }

    fn drop_tie(&self, from: &str, to: &str) -> Result<()> {
        let Some(mut idea) = self.get(from)? else { return Ok(()) };
        if idea.links.iter().any(|l| l.to == to) {
            idea.links.retain(|l| l.to != to);
            self.save(from, &idea)?;
            // its neighbour lost the link too, so its page is written again
            if let Some(neighbour) = self.get(to)? {
                self.save(to, &neighbour)?;
            }
        }
        Ok(())
    }

    /// Takes an idea out of the map. Its file moves to ideas/.removed and can be put back.
    pub fn remove(&self, name: &str) -> Result<()> {
        let _lock = self.open()?;
        let idea = self.existing(name)?;
        let bin = self.dir.join(".removed");
        store::make_folder(&bin)?;
        let kept = bin.join(store::free_name(name, |n| bin.join(format!("{n}.json")).exists()) + ".json");
        std::fs::rename(self.file(name), &kept).map_err(Error::file(&kept))?;
        let _ = std::fs::remove_file(self.dir.join(markdown::file_name(&idea.title)));
        for (other, neighbour) in self.all()? {
            if idea.links.iter().any(|l| l.to == other) || neighbour.links.iter().any(|l| l.to == name) {
                self.save(&other, &neighbour)?;
            }
        }
        Ok(())
    }

    // -------------------------------------------------------------------------- proposals

    pub fn proposals(&self, reading: &Reading) -> Result<Vec<Proposal>> {
        Ok(store::read_json(&reading.dir.join("proposals.json"))?.unwrap_or_default())
    }

    /// A helper proposes ideas. They replace its proposals that wait for an answer. Returns warnings.
    pub fn propose(&self, reading: &Reading, input: Value) -> Result<Vec<String>> {
        let list = match input {
            Value::Object(mut o) if o.contains_key("ideas") => o.remove("ideas").unwrap_or_default(),
            other => other,
        };
        let list = if let Value::Array(list) = list { list } else { vec![list] };
        let drafts: Vec<ProposalDraft> = all(list.into_iter().map(|v| {
            serde_json::from_value(v).or_else(|e| refuse(format!("A proposed idea has the wrong form: {e}")))
        }))?;
        let spoken = beginnings(&reading.reader_words()?); // takes the lock itself, so it comes first
        let _lock = store::lock(&reading.dir)?;
        let mut proposals = self.proposals(reading)?;
        let mut known: BTreeSet<String> = self.all()?.into_keys().collect();
        known.extend(drafts.iter().map(|d| store::slug(&d.title)));
        let notes = reading.notes()?;
        proposals.retain(|p| p.answer != Answer::Open);
        let first = proposals.iter().filter_map(|p| p.id[1..].parse::<usize>().ok()).max().unwrap_or(0) + 1;
        let fresh = all(drafts.into_iter().enumerate().map(|(k, d)| {
            let (title, idea) = (d.title.trim().to_owned(), store::slug(&d.title));
            let problem = if title.is_empty() || title.chars().count() > 80 {
                Some("needs a short title".to_owned())
            } else if d.words.trim().is_empty() {
                Some("needs the reader's words".to_owned())
            } else if let Some(gone) = d.notes.iter().find(|id| !notes.iter().any(|n| n.id == **id)) {
                Some(format!("names the note {gone}, which does not exist"))
            } else if !notes.iter().any(|n| n.kind == Kind::Said && d.notes.contains(&n.id)) {
                Some("rests on nothing the reader said. Name at least one 'said' note in \"notes\"".to_owned())
            } else if let Some(l) = d.links.iter().find(|l| !known.contains(&store::slug(&l.to))) {
                Some(format!("links to '{}', which is no idea yet", l.to))
            } else if d.links.iter().any(|l| store::slug(&l.to) == idea) {
                Some("links to itself".to_owned())
            } else if d.links.iter().any(|l| l.why.trim().is_empty()) {
                Some("has a link without a reason".to_owned())
            } else {
                None
            };
            if let Some(problem) = problem {
                return refuse(format!("The idea '{title}' {problem}"));
            }
            let words = d.words.trim().to_owned();
            let ProposalDraft { notes, links, questions, .. } = d;
            Ok(Proposal {
                id: format!("p{}", first + k),
                idea,
                title,
                words,
                notes,
                links,
                questions,
                answer: Answer::Open,
            })
        }))?;
        let warnings = fresh
            .iter()
            .filter_map(|p| {
                let foreign: Vec<&str> = long_words(&p.words).filter(|w| !spoken.contains(&beginning(w))).collect();
                (!foreign.is_empty())
                    .then(|| format!("'{}' has words the reader did not use: {}", p.title, foreign.join(", ")))
            })
            .collect();
        proposals.extend(fresh);
        store::write_json(&reading.dir.join("proposals.json"), &proposals)?;
        Ok(warnings)
    }

    fn answer(&self, reading: &Reading, id: &str, answer: Answer) -> Result<Proposal> {
        let _lock = store::lock(&reading.dir)?;
        let mut proposals = self.proposals(reading)?;
        let Some(p) = proposals.iter_mut().find(|p| p.id == id && p.answer == Answer::Open) else {
            return refuse("This idea has been answered already");
        };
        p.answer = answer;
        let found = p.clone();
        store::write_json(&reading.dir.join("proposals.json"), &proposals)?;
        Ok(found)
    }

    pub fn leave_out(&self, reading: &Reading, id: &str) -> Result<()> {
        self.answer(reading, id, Answer::LeftOut).map(drop)
    }

    /// The reader takes a proposal, perhaps in other words and without some of its links. Returns the idea's name.
    pub fn keep(&self, reading: &Reading, id: &str, words: &str, links: &[String]) -> Result<String> {
        let words = words.trim().to_owned();
        if words.is_empty() {
            return refuse("There are no words to save");
        }
        let _lock = self.open()?;
        let p = self.answer(reading, id, Answer::Kept)?;
        let (at, source) = (store::now(), reading.path());
        let mut idea = self.get(&p.idea)?.unwrap_or_else(|| Idea {
            title: p.title.clone(),
            created: at.clone(),
            entries: Vec::new(),
            links: Vec::new(),
            questions: Vec::new(),
        });
        idea.entries.push(Entry { words, at: at.clone(), source: Some(source.clone()), notes: p.notes });
        for text in p.questions {
            if !idea.questions.iter().any(|q| q.text == text) {
                idea.questions.push(Question { text, at: at.clone(), source: source.clone() });
            }
        }
        for link in p.links.into_iter().filter(|l| links.contains(&l.to)) {
            let to = store::slug(&link.to);
            self.drop_tie(&to, &p.idea)?;
            idea.links.retain(|l| l.to != to);
            idea.links.push(Tie { to, why: link.why, at: at.clone() });
        }
        self.save(&p.idea, &idea)?;
        Ok(p.idea)
    }
}

fn long_words(text: &str) -> impl Iterator<Item = &str> {
    let mut seen = HashSet::new();
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 5).filter(move |w| seen.insert(*w))
}

/// The first five letters, so that "narrow" and "narrowing" count as the same word.
fn beginning(word: &str) -> String {
    word.to_lowercase().chars().take(5).collect()
}

fn beginnings(text: &str) -> HashSet<String> {
    long_words(text).map(beginning).collect()
}
