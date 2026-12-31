//! One reading: a paper with its PDF, a project with several papers, or a topic without any. It holds the notes and the
//! conversation.
use crate::error::{Result, all, refuse};
use crate::notes::{
    BoxDraft, Kind, Link, Note, NoteDraft, Point, PointDraft, QuoteDraft, Searched, Source, SourceDraft, Verdict,
};
use crate::references::{self, References};
use crate::replace::{Former, Spot};
use crate::talk::{Talk, Who};
use crate::text::{PaperText, Words, numbers_missing};
use crate::{markdown, pdf, store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MIN_BOX_POINTS: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shelf {
    Papers,
    /// Several papers that are read together. See the module `project`.
    Projects,
    Topics,
}

impl Shelf {
    pub const ALL: [Self; 3] = [Self::Papers, Self::Projects, Self::Topics];

    pub fn folder(self) -> &'static str {
        match self {
            Self::Papers => "papers",
            Self::Projects => "projects",
            Self::Topics => "topics",
        }
    }

    /// Its notes rest on places in a PDF, and not on sources from the web.
    pub fn rests_on_pdfs(self) -> bool {
        self != Self::Topics
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfInfo {
    pub sha256: String,
    pub pages: usize,
    /// The name the file had when it was opened.
    pub file: String,
}

/// The file of another kind that the PDF was made from. It lies beside the PDF.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Original {
    /// original.docx
    pub file: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Info {
    pub shelf: Shelf,
    pub title: String,
    /// The title that it was opened with, when the reader gave it another one. A folder finds its project by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_title: Option<String>,
    pub opened: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf: Option<PdfInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Original>,
    /// The DOI on the first page. An empty one means that none was found there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// The paper whose reference it is, when it came that way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came_with: Option<String>,
    /// The PDFs that it had before, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced: Vec<Former>,
    /// When it got its present PDF, if it is not the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_at: Option<String>,
}

impl Info {
    /// A reading that is opened now and has no PDF of its own.
    pub(crate) fn new(shelf: Shelf, title: &str) -> Self {
        let title = title.to_owned();
        let opened = store::now();
        Self {
            shelf,
            title,
            first_title: None,
            opened,
            pdf: None,
            original: None,
            doi: None,
            came_with: None,
            replaced: Vec::new(),
            replaced_at: None,
        }
    }

    /// Short and another one for each PDF.
    pub fn version(&self) -> String {
        self.pdf.as_ref().map_or(String::new(), |p| p.sha256.chars().take(12).collect())
    }

    /// Is this file the PDF of the paper, what it was made from, or one that it had before?
    pub(crate) fn has_file(&self, sha256: &str) -> bool {
        let pdfs = self.pdf.iter().chain(self.replaced.iter().map(|f| &f.pdf)).map(|p| &p.sha256);
        let originals = self.original.iter().chain(self.replaced.iter().filter_map(|f| f.original.as_ref()));
        pdfs.chain(originals.map(|o| &o.sha256)).any(|s| s == sha256)
    }
}

#[derive(Serialize, Deserialize)]
struct Notes {
    next: usize,
    notes: Vec<Note>,
}

impl Default for Notes {
    fn default() -> Self {
        Self { next: 1, notes: Vec::new() }
    }
}

/// The words of the PDF, kept beside it so that it is read once.
#[derive(Serialize, Deserialize)]
pub(crate) struct Cache {
    /// Grows when the way of reading changes, so that old files are read again.
    pub version: u32,
    pub sha256: String,
    pub words: Words,
}

pub(crate) const CACHE_VERSION: u32 = 1;

#[derive(Debug)]
pub struct Added {
    pub ids: Vec<String>,
    pub warnings: Vec<String>,
}

pub struct Reading {
    pub dir: PathBuf,
    pub info: Info,
    text: OnceCell<(String, PaperText)>,
}

impl Reading {
    pub(crate) fn new(dir: &Path, info: Info) -> Self {
        Self { dir: dir.to_owned(), info, text: OnceCell::new() }
    }

    pub fn load(dir: &Path) -> Result<Self> {
        match store::read_json(&dir.join("reading.json"))? {
            Some(info) => Ok(Self::new(dir, info)),
            None => refuse(format!("There is no reading in {}. Use the open command first.", dir.display())),
        }
    }

    /// Gives it another title. Its folder, and with it its address, stays as it is.
    pub(crate) fn rename(&self, title: &str) -> Result<Self> {
        let title = title.trim();
        if title.is_empty() {
            return refuse("It needs a name");
        }
        {
            let _lock = store::lock(&self.dir)?;
            let mut info = Self::load(&self.dir)?.info;
            let before = std::mem::replace(&mut info.title, title.to_owned());
            info.first_title.get_or_insert(before);
            store::write_json(&self.dir.join("reading.json"), &info)?;
        }
        let renamed = Self::load(&self.dir)?;
        renamed.write_pages()?;
        Ok(renamed)
    }

    /// Writes the pages for people again that carry the title, as far as there are any.
    fn write_pages(&self) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        if self.dir.join("notes.json").is_file() {
            self.save_notes(&self.load_notes()?)?;
        }
        self.write_remarks(&self.remarks()?)
    }

    /// Its folder name.
    pub fn name(&self) -> &str {
        self.dir.file_name().and_then(|n| n.to_str()).unwrap_or_default()
    }

    /// Its address inside the library, such as papers/smith-2020.
    pub fn path(&self) -> String {
        format!("{}/{}", self.info.shelf.folder(), self.name())
    }

    pub fn pdf(&self) -> PathBuf {
        self.dir.join("paper.pdf")
    }

    pub fn talk(&self) -> Talk {
        Talk::new(&self.dir)
    }

    /// The text of the PDF and the checksum of the file as it is now.
    fn read_text(&self) -> Result<&(String, PaperText)> {
        if let Some(text) = self.text.get() {
            return Ok(text);
        }
        match self.info.shelf {
            Shelf::Papers => {}
            Shelf::Projects => return refuse(self.which_paper()?),
            Shelf::Topics => return refuse("A topic has no PDF. Point to a source instead."),
        }
        let file = self.pdf();
        let bytes = std::fs::read(&file).map_err(crate::Error::file(&file))?;
        let sha256 = store::sha256(&bytes);
        let path = self.dir.join("words.json");
        let kept: Option<Cache> = store::read_json(&path).unwrap_or_default();
        let words = match kept {
            Some(c) if c.sha256 == sha256 && c.version == CACHE_VERSION => c.words,
            _ => {
                let cache = Cache { version: CACHE_VERSION, sha256: sha256.clone(), words: pdf::read_words(&file)? };
                store::write_json(&path, &cache)?;
                cache.words
            }
        };
        Ok(self.text.get_or_init(|| (sha256, PaperText::new(words))))
    }

    pub(crate) fn into_text(self) -> Result<PaperText> {
        self.read_text()?;
        self.text.into_inner().map_or_else(|| refuse("There is no text"), |(_, text)| Ok(text))
    }

    pub fn text(&self) -> Result<&PaperText> {
        self.read_text().map(|(_, text)| text)
    }

    /// The DOI that its first page prints. Older libraries learn it when it is first asked for.
    pub fn own_doi(&self) -> Result<Option<String>> {
        let doi = match &self.info.doi {
            Some(doi) => doi.clone(),
            None if self.info.shelf != Shelf::Papers => String::new(),
            None => {
                let doi = first_doi(self.text()?);
                store::write_json(
                    &self.dir.join("reading.json"),
                    &Info { doi: Some(doi.clone()), ..self.info.clone() },
                )?;
                doi
            }
        };
        Ok(Some(doi).filter(|d| !d.is_empty()))
    }

    /// The list of references, and the places in the text that point to it.
    pub fn references(&self) -> Result<References> {
        Ok(References::read(self.text()?))
    }

    // -------------------------------------------------------------------------- evidence

    /// How often each word stands in the PDF, or in those of a project.
    fn look_for(&self, words: &[String]) -> Result<Vec<Searched>> {
        if self.info.shelf == Shelf::Projects {
            return self.look_in_papers(words);
        }
        let text = self.text()?;
        Ok(words
            .iter()
            .map(|term| {
                let (count, pages) = text.count(term);
                Searched { term: term.clone(), count, pages, papers: Vec::new() }
            })
            .collect())
    }

    pub fn quote_link(&self, quote: &str, page: Option<usize>) -> Result<Link> {
        let place = self.text()?.find(quote, page)?;
        Ok(Link::Quote { page: place.page, text: place.text, rects: place.rects, paper: None, lost: None })
    }

    /// Another paper of the same library.
    pub fn other(&self, path: &str) -> Result<Self> {
        let folder = path.strip_prefix("papers/").filter(|name| store::is_slug(name));
        let (Some(name), Some(root)) = (folder, self.dir.ancestors().nth(2)) else {
            return refuse(format!("'{path}' is no paper of the library. Its address looks like papers/smith-2020"));
        };
        Self::load(&root.join("papers").join(name)).or_else(|_| refuse(format!("The library has no {path}")))
    }

    /// Makes a link in another paper, or in this one when none is named.
    fn link_in(&self, paper: Option<&str>, make: impl Fn(&Self) -> Result<Link>) -> Result<Link> {
        let Some(path) = paper.filter(|p| *p != self.path()) else {
            return if self.info.shelf == Shelf::Projects { refuse(self.which_paper()?) } else { make(self) };
        };
        if self.info.shelf == Shelf::Topics {
            return refuse("A topic points to sources, not into a PDF");
        }
        let mut link = make(&self.other(path)?)?;
        if let Link::Quote { paper, .. } | Link::Box { paper, .. } = &mut link {
            *paper = Some(path.to_owned());
        }
        Ok(link)
    }

    pub fn box_link(&self, draft: &BoxDraft) -> Result<Link> {
        let text = self.text()?;
        let &BoxDraft { page, bounds, ref label, .. } = draft;
        let Some(&[w, h]) = page.checked_sub(1).and_then(|p| text.pages.get(p)) else {
            return refuse(format!("The paper has no page {page}"));
        };
        let [x0, y0, x1, y1] = bounds;
        if !(0.0 <= x0 && x0 < x1 && x1 <= w + 1.0 && 0.0 <= y0 && y0 < y1 && y1 <= h + 1.0) {
            return refuse(format!(
                "Box {bounds:?} is not inside page {page}, which is {w:.0} by {h:.0} points (left, top, right, bottom, \
                 from the top left corner)"
            ));
        }
        if (x1 - x0).min(y1 - y0) < MIN_BOX_POINTS {
            return refuse(format!("Box {bounds:?} is too small to see"));
        }
        if !is_printed(text, label, page) {
            let printed = printed_part(label);
            return refuse(format!(
                "\"{printed}\" is not printed on page {page}. A label starts with words that are printed there; your \
                 own words may follow a comma (\"Table 2, second row\")"
            ));
        }
        Ok(Link::Box { page, label: label.clone(), rects: vec![text.fractions(page, bounds)], paper: None, lost: None })
    }

    fn source_link(&self, id: &str) -> Result<Link> {
        if self.sources()?.iter().any(|s| s.id == id) {
            Ok(Link::Source { id: id.to_owned() })
        } else {
            refuse(format!("There is no source {id}. Add it with the source command first."))
        }
    }

    /// All printed words under a link, to compare its numbers with the statement.
    fn words_under(&self, link: &Link) -> Result<String> {
        Ok(match link {
            Link::Quote { text, .. } => text.clone(),
            Link::Box { page, label, rects, paper, .. } => {
                let there = paper.as_deref().map(|p| self.other(p)).transpose()?;
                format!("{label} {}", there.as_ref().unwrap_or(self).text()?.words_in(*page, rects[0]))
            }
            Link::Source { .. } => String::new(),
        })
    }

    // -------------------------------------------------------------------------- notes

    fn load_notes(&self) -> Result<Notes> {
        Ok(store::read_json(&self.dir.join("notes.json"))?.unwrap_or_default())
    }

    fn save_notes(&self, notes: &Notes) -> Result<()> {
        store::write_json(&self.dir.join("notes.json"), notes)?;
        store::write(&self.dir.join("notes.md"), markdown::notes(&self.info, &notes.notes, &self.sources()?).as_bytes())
    }

    /// Hands over every place on the pages of a paper that is kept here: in notes, remarks, references and the talk.
    pub(crate) fn visit(&self, paper: &str, change: &mut dyn FnMut(Spot)) -> Result<()> {
        let own = self.path();
        let chosen = |of: Option<&str>| of.unwrap_or(&own) == paper;
        {
            let _lock = store::lock(&self.dir)?;
            let mut state = self.load_notes()?;
            let links = state.notes.iter_mut().flat_map(|n| &mut n.points).flat_map(|p| &mut p.links);
            let mut any = false;
            for spot in links.filter(|l| chosen(l.paper())).filter_map(Link::spot) {
                change(spot);
                any = true;
            }
            if any {
                self.save_notes(&state)?;
            }
        }
        self.visit_remarks(chosen, change)?;
        if own == paper {
            self.visit_places(change)?;
        }
        self.talk().visit(chosen, change)
    }

    pub fn notes(&self) -> Result<Vec<Note>> {
        Ok(self.load_notes()?.notes)
    }

    pub(crate) fn build(&self, id: String, draft: &Value, warnings: &mut Vec<String>) -> Result<Note> {
        let draft: NoteDraft = match serde_json::from_value(draft.clone()) {
            Ok(draft) => draft,
            Err(e) => return refuse(format!("A note has the wrong form: {e}")),
        };
        let heading = draft.heading.trim().to_owned();
        if heading.is_empty() {
            return refuse("A note needs a heading: the reader's words, the question, or the point missed");
        }
        let paper = self.info.shelf.rests_on_pdfs();
        match (draft.kind, draft.verdict) {
            (Kind::Said, None) => {
                let last = if paper { "not_in_paper" } else { "unsure" };
                return refuse(format!("'{heading}': a 'said' note needs a verdict (correct, partly, wrong, {last})"));
            }
            (Kind::Said, Some(Verdict::Unsure)) if paper => {
                return refuse(format!("'{heading}': the verdict unsure is for topics. A paper has not_in_paper"));
            }
            (Kind::Said, Some(Verdict::NotInPaper)) if !paper => {
                return refuse(format!("'{heading}': the verdict not_in_paper is for papers. A topic has unsure"));
            }
            (Kind::Said, Some(_)) | (_, None) => {}
            (_, Some(_)) => return refuse(format!("'{heading}': only a 'said' note has a verdict")),
        }
        if draft.points.is_empty() {
            return refuse(format!("'{heading}' has no points"));
        }
        let points = all(draft.points.iter().map(|p| self.point(p, &heading, warnings)))?;
        let mut searched = Vec::new();
        if draft.verdict == Some(Verdict::NotInPaper) {
            if draft.searched.is_empty() {
                return refuse(format!(
                    "'{heading}': say what was searched for, for example \"searched\": [\"biopsy\", \"histology\"]"
                ));
            }
            searched = self.look_for(&draft.searched)?;
        } else if draft.kind != Kind::Question && !points.iter().any(|p| !p.outside && !p.links.is_empty()) {
            if paper {
                return refuse(format!("'{heading}' rests on no quote from the paper"));
            }
            if draft.verdict.is_some_and(|v| v != Verdict::Unsure) {
                warnings.push(format!("No source backs this yet: '{heading}'"));
            }
        }
        let by = self.talk().name()?;
        Ok(Note { id, added: store::now(), by, kind: draft.kind, heading, verdict: draft.verdict, points, searched })
    }

    fn point(&self, draft: &PointDraft, heading: &str, warnings: &mut Vec<String>) -> Result<Point> {
        let text = draft.text.trim().to_owned();
        if text.is_empty() {
            return refuse(format!("'{heading}' has a point without text"));
        }
        let quotes = draft.quotes.iter().map(|q| match q {
            QuoteDraft::Text(text) => self.link_in(None, |r| r.quote_link(text, None)),
            QuoteDraft::At { text, page, paper } => self.link_in(paper.as_deref(), |r| r.quote_link(text, *page)),
        });
        let boxes = draft.boxes.iter().map(|b| self.link_in(b.paper.as_deref(), |r| r.box_link(b)));
        let sources = draft.sources.iter().map(|s| self.source_link(s));
        let links = all(quotes.chain(boxes).chain(sources))?;
        if draft.outside {
            return Ok(Point { text, outside: true, links }); // links of an own calculation show its numbers
        }
        if links.is_empty() {
            let (what, whose) = match self.info.shelf {
                Shelf::Papers => ("quote or box", "the paper"),
                Shelf::Projects => ("quote or box", "one of the papers"),
                Shelf::Topics => ("source", "a source"),
            };
            return refuse(format!(
                "'{text}' has no {what}. Link it, or mark it \"outside\": true if it does not come from {whose}"
            ));
        }
        if self.info.shelf.rests_on_pdfs() {
            let evidence = all(links.iter().map(|l| self.words_under(l)))?.join(" ");
            for number in numbers_missing(&text, &evidence) {
                warnings.push(format!("The number {number} is in the statement but not in its evidence: \"{text}\""));
            }
        }
        Ok(Point { text, outside: false, links })
    }

    /// Checks every note, then saves all of them or none. Accepts one note, a list, or {"notes": [...]}.
    pub fn add_notes(&self, input: Value, reader_asked: bool) -> Result<Added> {
        let drafts = match input {
            Value::Object(mut o) if o.contains_key("notes") => o.remove("notes").unwrap_or_default(),
            other => other,
        };
        let drafts = if let Value::Array(list) = drafts { list } else { vec![drafts] };
        let _lock = store::lock(&self.dir)?;
        let mut state = self.load_notes()?;
        let mut warnings = Vec::new();
        let first = state.next;
        let built =
            all(drafts.iter().enumerate().map(|(k, d)| self.build(format!("n{}", first + k), d, &mut warnings)))?;
        let spoken = state.notes.iter().chain(&built).any(|n| n.kind == Kind::Said);
        if !spoken && !reader_asked && built.iter().any(|n| matches!(n.kind, Kind::Missed | Kind::Summary)) {
            return refuse(
                "The reader has not said yet what they think. Wait for that, or pass --reader-asked if they asked for \
                 this without saying anything first",
            );
        }
        let ids = built.iter().map(|n| n.id.clone()).collect();
        state.next += built.len();
        state.notes.extend(built);
        self.save_notes(&state)?;
        Ok(Added { ids, warnings })
    }

    pub fn replace_note(&self, id: &str, draft: &Value) -> Result<Added> {
        let _lock = store::lock(&self.dir)?;
        let mut state = self.load_notes()?;
        let mut warnings = Vec::new();
        let i = position(&state, id)?;
        state.notes[i] = self.build(id.to_owned(), draft, &mut warnings)?;
        self.save_notes(&state)?;
        Ok(Added { ids: vec![id.to_owned()], warnings })
    }

    pub fn remove_note(&self, id: &str) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        let mut state = self.load_notes()?;
        let i = position(&state, id)?;
        state.notes.remove(i);
        self.save_notes(&state)
    }

    // -------------------------------------------------------------------------- sources of a topic

    pub fn sources(&self) -> Result<Vec<Source>> {
        Ok(store::read_json(&self.dir.join("sources.json"))?.unwrap_or_default())
    }

    /// Adds books, papers or pages. `confirm` opens an address and says whether the title stands there.
    pub fn add_sources(&self, input: Value, confirm: impl Fn(&str, &str) -> bool) -> Result<Vec<Source>> {
        if self.info.shelf != Shelf::Topics {
            return refuse("Sources belong to a topic. A paper is its own source.");
        }
        let list = if let Value::Array(list) = input { list } else { vec![input] };
        let drafts = all(list.into_iter().map(|v| match serde_json::from_value::<SourceDraft>(v) {
            Err(e) => refuse(format!("A source has the wrong form: {e}")),
            Ok(d) if d.title.trim().is_empty() || d.why.trim().is_empty() => {
                refuse("A source needs its title and one sentence on what it is good for (\"why\")")
            }
            Ok(d) if !d.url.starts_with("https://") && !d.url.starts_with("http://") => {
                refuse(format!("'{}' needs a web address that can be opened", d.title))
            }
            Ok(d) => Ok(d),
        }))?;
        // the addresses are opened before the lock, because that can take long
        let checked: Vec<(SourceDraft, bool)> = drafts
            .into_iter()
            .map(|d| {
                let ok = confirm(&d.url, &d.title);
                (d, ok)
            })
            .collect();
        let _lock = store::lock(&self.dir)?;
        let mut sources = self.sources()?;
        let mut added = Vec::new();
        for (SourceDraft { title, authors, year, url, why }, confirmed) in checked {
            if let Some(known) = sources.iter().find(|s| s.url == url) {
                added.push(known.clone());
                continue;
            }
            let id = format!("s{}", sources.len() + 1);
            let source = Source { id, title, authors, year, url, why, confirmed };
            sources.push(source.clone());
            added.push(source);
        }
        store::write_json(&self.dir.join("sources.json"), &sources)?;
        Ok(added)
    }

    // -------------------------------------------------------------------------- checks

    /// Compares every saved link with the PDF as it is now. Returns the number of links and the problems.
    pub fn check(&self) -> Result<(usize, Vec<String>)> {
        let mut problems = Vec::new();
        let (sources, notes) = (self.sources()?, self.notes()?);
        let all: Vec<(&Note, &Link)> =
            notes.iter().flat_map(|n| n.points.iter().flat_map(|p| &p.links).map(move |l| (n, l))).collect();
        // the papers that the links lead into, each read once
        let mut others: HashMap<&str, Option<Self>> = HashMap::new();
        for path in all.iter().filter_map(|(_, l)| l.paper()) {
            others.entry(path).or_insert_with(|| self.other(path).ok());
        }
        let mut texts: HashMap<Option<&str>, &PaperText> = HashMap::new();
        let named = others.iter().map(|(path, r)| (Some(*path), r.as_ref()));
        for (path, reading) in named.chain([(None, Some(self))]) {
            let Some(reading) = reading.filter(|r| r.info.shelf == Shelf::Papers) else { continue };
            let (sha256, text) = reading.read_text()?;
            if reading.info.pdf.as_ref().is_some_and(|pdf| pdf.sha256 != *sha256) {
                problems.push(format!("The PDF file of \"{}\" has changed since it was opened", reading.info.title));
            }
            texts.insert(path, text);
        }
        for (note, link) in &all {
            let wrong = match (link, texts.get(&link.paper())) {
                (Link::Quote { text: words, .. } | Link::Box { label: words, .. }, _) if link.is_lost() => {
                    Some(format!("\"{words}\" is not in the PDF that took the place of the old one"))
                }
                (Link::Quote { page, text, rects, .. }, Some(paper)) => {
                    let found = *page <= paper.pages.len()
                        && paper.runs(text, Some(*page)).into_iter().any(|run| {
                            let place = paper.place(run);
                            place.page == *page && place.text == *text && place.rects == *rects
                        });
                    (!found).then(|| format!("page {page} no longer has \"{text}\" there"))
                }
                (Link::Box { page, label, .. }, Some(paper)) => {
                    (!is_printed(paper, label, *page)).then(|| format!("\"{label}\" is no longer on page {page}"))
                }
                (Link::Source { id }, _) => {
                    (!sources.iter().any(|s| s.id == *id)).then(|| format!("the source {id} is gone"))
                }
                (_, None) => Some(match link.paper() {
                    Some(path) => format!("the paper {path} is gone"),
                    None => "it leads into no paper".to_owned(),
                }),
            };
            problems.extend(wrong.map(|w| format!("{}: {w}", note.id)));
        }
        Ok((all.len(), problems))
    }

    /// Everything the reader wrote here, for the check that an idea is in their own words.
    pub fn reader_words(&self) -> Result<String> {
        let said = self.talk().messages()?.into_iter().filter(|m| m.from == Who::Reader).map(|m| m.text);
        let headings = self.notes()?.into_iter().filter(|n| n.kind == Kind::Said).map(|n| n.heading);
        let papers = if self.info.shelf == Shelf::Projects { self.papers()? } else { Vec::new() };
        let mut comments = self.remarks()?.comments;
        for paper in &papers {
            comments.extend(paper.remarks()?.comments);
        }
        Ok(said.chain(headings).chain(comments.into_iter().map(|c| c.words)).collect::<Vec<_>>().join("\n"))
    }
}

/// The DOI on the first page, or an empty text.
pub(crate) fn first_doi(text: &PaperText) -> String {
    let words: Vec<&str> = text.words.iter().take_while(|w| w.page == 1).map(|w| w.text.as_str()).collect();
    references::doi(&words.join(" ")).unwrap_or_default()
}

fn position(state: &Notes, id: &str) -> Result<usize> {
    state.notes.iter().position(|n| n.id == id).map_or_else(|| refuse(format!("There is no note {id}")), Ok)
}

fn printed_part(label: &str) -> &str {
    label.split(',').next().unwrap_or(label)
}

fn is_printed(text: &PaperText, label: &str, page: usize) -> bool {
    text.count(printed_part(label)).1.contains(&page)
}
