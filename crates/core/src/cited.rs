//! What the references of a paper lead to: the work that was found for each, the paper of the library that it is, the
//! papers that lie beside the open one, and words that the reader linked to a reference.
use crate::convert::Kind;
use crate::error::{Result, refuse};
use crate::library::Library;
use crate::reading::{Reading, Shelf};
use crate::references::{self, Mark};
use crate::text::{Rect, loose};
use crate::{replace, store};
use serde::{Deserialize, Serialize};

const FILE: &str = "cited.json";
const MOST_WORDS: usize = 3000;
/// Shorter titles stand in too many entries by chance.
const LETTERS_OF_A_TITLE: usize = 25;

/// A work in the public registers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    pub title: String,
    /// Family names, the first author first.
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    /// The journal or book.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// The page of the work.
    pub url: String,
    #[serde(rename = "abstract", skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Addresses of copies that anybody may read, the best first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub free: Vec<String>,
}

impl Found {
    /// Such as "Smith 2020".
    pub fn label(&self) -> Option<String> {
        let name = self.authors.first()?;
        Some(self.year.map_or_else(|| name.clone(), |y| format!("{name} {y}")))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Work {
    /// The printed words of the entry. They name it, because its number could be read differently one day.
    entry: String,
    /// The registers were asked.
    #[serde(default)]
    looked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    found: Option<Found>,
    /// papers/smith-2020
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paper: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Spot {
    page: usize,
    rects: Vec<Rect>,
    words: String,
    entry: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lost: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Cited {
    works: Vec<Work>,
    places: Vec<Spot>,
    /// The papers that lie beside this one, or those that a project holds.
    beside: Vec<String>,
    /// The papers that the reader gave the places 1, 2 and 3. The first one is the main source.
    pinned: Pinned,
}

pub type Pinned = [Option<String>; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Nobody has looked for it.
    Open,
    /// It is in the library.
    Here,
    /// It is known, but the reader has to get the PDF.
    ByHand,
    /// The registers do not know it.
    Unknown,
}

/// A paper of the library as a tab or a link shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaperCard {
    pub path: String,
    /// Short, such as "Smith 2020".
    pub label: String,
    pub title: String,
    pub pages: usize,
    /// Another one when the paper gets another PDF.
    pub version: String,
}

#[derive(Debug, Serialize)]
pub struct EntryCard {
    pub number: usize,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// None for words of the reader that are not in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<usize>,
    pub rects: Vec<Rect>,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper: Option<PaperCard>,
}

/// Words that the reader linked to a reference.
#[derive(Debug, Serialize)]
pub struct Place {
    pub page: usize,
    pub rects: Vec<Rect>,
    pub words: String,
    pub entry: usize,
}

/// Everything a page shows about the references of a paper.
#[derive(Debug, Default, Serialize)]
pub struct View {
    pub numbered: bool,
    pub entries: Vec<EntryCard>,
    pub marks: Vec<Mark>,
    pub places: Vec<Place>,
    pub beside: Vec<PaperCard>,
    pub cited_by: Vec<PaperCard>,
    /// Their addresses. The first one is the main source.
    pub pinned: Pinned,
}

// ------------------------------------------------------------------------------ changes

impl Reading {
    fn cited(&self) -> Result<Cited> {
        Ok(store::read_json(&self.dir.join(FILE))?.unwrap_or_default())
    }

    fn change_cited(&self, change: impl FnOnce(&mut Cited) -> Result<()>) -> Result<()> {
        if !self.info.shelf.rests_on_pdfs() {
            return refuse("A topic has no papers of its own");
        }
        let _lock = store::lock(&self.dir)?;
        let mut cited = self.cited()?;
        change(&mut cited)?;
        store::write_json(&self.dir.join(FILE), &cited)
    }

    fn change_work(&self, entry: &str, change: impl FnOnce(&mut Work)) -> Result<()> {
        let entry = entry.trim();
        if entry.is_empty() || entry.len() > MOST_WORDS {
            return refuse("This is no reference");
        }
        if self.info.shelf != Shelf::Papers {
            return refuse("Only a paper has references");
        }
        self.change_cited(|cited| {
            let at = cited.works.iter().position(|w| w.entry == entry).unwrap_or_else(|| {
                cited.works.push(Work { entry: entry.to_owned(), ..Work::default() });
                cited.works.len() - 1
            });
            change(&mut cited.works[at]);
            Ok(())
        })
    }

    /// Keeps what the registers said about a reference, also that they said nothing.
    pub fn keep_found(&self, entry: &str, found: Option<Found>) -> Result<()> {
        self.change_work(entry, |work| {
            work.looked = true;
            work.found = found;
        })
    }

    pub fn found(&self, entry: &str) -> Result<Option<Found>> {
        Ok(self.cited()?.works.into_iter().find(|w| w.entry == entry.trim()).and_then(|w| w.found))
    }

    /// The papers of the library that its references lead to.
    pub fn cites(&self) -> Result<Vec<String>> {
        Ok(self.cited()?.works.into_iter().filter_map(|w| w.paper).collect())
    }

    /// The reference is this paper of the library.
    fn lead_to(&self, entry: &str, other: &Self) -> Result<()> {
        if other.dir == self.dir {
            return refuse("This is the open paper itself");
        }
        self.change_work(entry, |work| work.paper = Some(other.path()))
    }

    /// Puts another paper beside this one, as a tab, or into this project. The link is kept here only, and both papers
    /// show it.
    pub fn put_beside(&self, other: &Self) -> Result<()> {
        self.put_all_beside(&[other])
    }

    pub(crate) fn put_all_beside(&self, others: &[&Self]) -> Result<()> {
        if others.iter().any(|other| other.dir == self.dir || other.info.shelf != Shelf::Papers) {
            return refuse(match self.info.shelf {
                Shelf::Projects => "Only papers lie in a project",
                _ => "Only another paper can lie beside this one",
            });
        }
        self.change_cited(|cited| {
            for path in others.iter().map(|other| other.path()) {
                if !cited.beside.contains(&path) {
                    cited.beside.push(path);
                }
            }
            Ok(())
        })
    }

    /// The papers that were put beside this one from here.
    pub(crate) fn beside(&self) -> Result<Vec<String>> {
        Ok(self.cited()?.beside)
    }

    /// Ends the link with another paper, whichever of the two it was made from. Both stay in the library.
    pub fn take_away(&self, other: &Self) -> Result<()> {
        for (one, path) in [(self, other.path()), (other, self.path())] {
            if one.beside()?.contains(&path) {
                one.change_cited(|cited| {
                    cited.beside.retain(|p| *p != path);
                    Ok(())
                })?;
            }
            if one.cited()?.pinned.contains(&Some(path.clone())) {
                one.change_cited(|cited| {
                    unpin(cited, &path);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    /// Gives a paper the place 1, 2 or 3 on the page. The place 0 takes it away.
    pub fn pin(&self, paper: &Self, place: usize) -> Result<()> {
        let path = paper.path();
        let here = paper.dir == self.dir || self.beside()?.contains(&path) || paper.beside()?.contains(&self.path());
        if !here || paper.info.shelf != Shelf::Papers {
            return refuse(format!("{path} does not lie here"));
        }
        if place > 3 {
            return refuse("The places are 1, 2 and 3");
        }
        self.change_cited(|cited| {
            unpin(cited, &path);
            if let Some(at) = place.checked_sub(1) {
                cited.pinned[at] = Some(path);
            }
            Ok(())
        })
    }

    /// Links marked words of the text to a reference.
    pub fn put_place(&self, page: usize, rects: Vec<Rect>, words: &str, entry: &str) -> Result<()> {
        self.check_place(page, &rects, words)?;
        self.change_work(entry, |_| {})?;
        let (words, entry) = (words.trim().to_owned(), entry.trim().to_owned());
        self.change_cited(|cited| {
            cited.places.retain(|p| p.page != page || p.words != words);
            cited.places.push(Spot { page, rects, words, entry, lost: None });
            Ok(())
        })
    }

    /// Hands over the places of words that lead to a reference.
    pub(crate) fn visit_places(&self, change: &mut dyn FnMut(replace::Spot)) -> Result<()> {
        if self.cited()?.places.is_empty() {
            return Ok(());
        }
        self.change_cited(|cited| {
            for Spot { page, rects, words, lost, .. } in &mut cited.places {
                change(replace::Spot::Words { page, rects, text: words, lost });
            }
            Ok(())
        })
    }

    /// Changes whenever one of the changes above was made.
    pub fn cited_stamp(&self) -> u64 {
        let time = std::fs::metadata(self.dir.join(FILE)).and_then(|m| m.modified()).ok();
        time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_micros() as u64)
    }
}

fn unpin(cited: &mut Cited, path: &str) {
    cited.pinned.iter_mut().filter(|p| p.as_deref() == Some(path)).for_each(|p| *p = None);
}

// ------------------------------------------------------------------------------ what a page shows

/// The papers of the library, to recognise a reference among them.
struct Known {
    papers: Vec<Reading>,
    dois: Vec<Option<String>>,
    titles: Vec<String>,
    /// Which paper cites which, by address: (from, entry, to).
    links: Vec<(String, Work)>,
    /// Which paper was put beside which: (from, to).
    beside: Vec<(String, String)>,
}

impl Known {
    fn new(library: &Library) -> Result<Self> {
        let papers: Vec<Reading> = library.readings()?.into_iter().filter(|r| r.info.shelf == Shelf::Papers).collect();
        let dois = papers.iter().map(|p| p.own_doi().unwrap_or_default().map(|d| d.to_lowercase())).collect();
        let titles = papers.iter().map(|p| loose(&p.info.title)).collect();
        let (mut links, mut beside) = (Vec::new(), Vec::new());
        for p in &papers {
            let cited = p.cited()?;
            links.extend(cited.works.into_iter().map(|w| (p.path(), w)));
            beside.extend(cited.beside.into_iter().map(|to| (p.path(), to)));
        }
        Ok(Self { papers, dois, titles, links, beside })
    }

    fn card(&self, path: &str) -> Option<PaperCard> {
        let paper = self.papers.iter().find(|p| p.path() == path)?;
        let named = self.links.iter().filter(|(_, w)| w.paper.as_deref() == Some(path));
        let label = named.filter_map(|(_, w)| w.found.as_ref()?.label()).next();
        Some(PaperCard {
            path: path.to_owned(),
            label: label.unwrap_or_else(|| paper.info.title.clone()),
            title: paper.info.title.clone(),
            pages: paper.info.pdf.as_ref().map_or(0, |p| p.pages),
            version: paper.info.version(),
        })
    }

    /// The paper of the library with this DOI, or with a title that stands in the entry.
    fn recognise(&self, own: &str, text: &str, doi: Option<&str>) -> Option<String> {
        let (words, doi) = (loose(text), doi.map(str::to_lowercase));
        let k = (0..self.papers.len()).filter(|&k| self.papers[k].path() != own).find(|&k| {
            (doi.is_some() && self.dois[k] == doi)
                || (self.titles[k].len() >= LETTERS_OF_A_TITLE && words.contains(&self.titles[k]))
        })?;
        Some(self.papers[k].path())
    }
}

/// The papers beside this one: first those that were put there from here, then those that it was put beside.
pub(crate) fn both_ways(beside: &[(String, String)], own: &str) -> Vec<String> {
    let mut all: Vec<String> = beside.iter().filter(|(from, _)| from == own).map(|(_, to)| to.clone()).collect();
    for (from, _) in beside.iter().filter(|(_, to)| to == own) {
        if !all.contains(from) {
            all.push(from.clone());
        }
    }
    all
}

impl Library {
    /// The references of a paper with everything that is known about them. A project has only its papers.
    pub fn references(&self, reading: &Reading) -> Result<View> {
        if reading.info.shelf == Shelf::Projects {
            let (known, papers) = (Known::new(self)?, reading.beside()?);
            let beside = papers.iter().filter_map(|p| known.card(p)).collect();
            return Ok(View { beside, pinned: reading.cited()?.pinned, ..View::default() });
        }
        let (list, cited, known, own) = (reading.references()?, reading.cited()?, Known::new(self)?, reading.path());
        let card = |number: usize, text: String, printed: Option<&references::Entry>| {
            let work = cited.works.iter().find(|w| w.entry == text);
            let found = work.and_then(|w| w.found.clone());
            let doi = printed.and_then(|e| e.doi.clone());
            let any_doi = found.as_ref().and_then(|f| f.doi.as_deref()).or(doi.as_deref());
            let paper = work
                .and_then(|w| known.card(w.paper.as_deref()?))
                .or_else(|| known.card(&known.recognise(&own, &text, any_doi)?));
            let status = match (&paper, &found, work.is_some_and(|w| w.looked)) {
                (Some(_), ..) => Status::Here,
                (None, Some(_), _) => Status::ByHand,
                (None, None, true) => Status::Unknown,
                (None, None, false) => Status::Open,
            };
            let (page, rects) = printed.map_or((None, Vec::new()), |e| (Some(e.page), e.rects.clone()));
            EntryCard { number, text, doi, page, rects, status, found, paper }
        };
        let mut entries: Vec<EntryCard> =
            list.entries.iter().map(|e| card(e.number, e.text.clone(), Some(e))).collect();
        let mut next = entries.iter().map(|e| e.number).max().unwrap_or(0) + 1;
        for work in &cited.works {
            if !entries.iter().any(|e| e.text == work.entry) {
                entries.push(card(next, work.entry.clone(), None));
                next += 1;
            }
        }
        let number = |text: &str| entries.iter().find(|e| e.text == text).map(|e| e.number);
        let places = cited.places.iter().filter(|p| p.lost.is_none()).filter_map(|p| {
            Some(Place { page: p.page, rects: p.rects.clone(), words: p.words.clone(), entry: number(&p.entry)? })
        });
        let mut cited_by: Vec<String> = known
            .links
            .iter()
            .filter(|(_, w)| w.paper.as_deref() == Some(&own))
            .map(|(from, _)| from.clone())
            .collect();
        cited_by.dedup();
        let beside = both_ways(&known.beside, &own);
        Ok(View {
            numbered: list.numbered,
            places: places.collect(),
            marks: list.marks,
            beside: beside.iter().filter_map(|p| known.card(p)).collect(),
            cited_by: cited_by.iter().filter_map(|p| known.card(p)).collect(),
            pinned: cited.pinned.clone(),
            entries,
        })
    }

    /// Adds a document that came because of a paper. With an entry of its list, that entry leads to it from now on, and it is
    /// marked as a reference, so that it does not hide the papers that the reader reads.
    pub fn bring_in(&self, bytes: &[u8], file: &str, citing: &Reading, entry: Option<&str>) -> Result<Reading> {
        let Some(entry) = entry else { return self.open_document(bytes, file, None) };
        let title = citing.found(entry)?.map(|f| f.title).filter(|t| !t.is_empty());
        let extension = Kind::of(bytes, file)?.extension(file);
        let file = title.map_or_else(|| file.to_owned(), |t| format!("{t}.{extension}"));
        let paper = self.add(bytes, &file, None, Some(&citing.path()))?;
        citing.lead_to(entry, &paper)?;
        Ok(paper)
    }
}
