//! What the reader leaves on the pages of a paper: comments in their own words, bridges from one sentence to another, also
//! of another paper, and the plain marks of the edit mode: lines of the pen, highlighted words and typed words.
//!
//! All of it lies beside the PDF, which is never changed. It belongs to the paper and not to the reading that it was made
//! in, so every project that holds the paper shows it.
use crate::cited::both_ways;
use crate::error::{Error, Result, all, refuse};
use crate::library::Library;
use crate::notes::{Link, Note};
use crate::reading::{Added, Reading, Shelf};
use crate::replace::Spot;
use crate::talk::Passage;
use crate::text::Rect;
use crate::{markdown, store};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::time::UNIX_EPOCH;

const FILE: &str = "remarks.json";
const INK: &str = "ink.json";
const MOST_LETTERS: usize = 20_000;
const MOST_POINTS: usize = 20_000;

/// What the reader thinks about words of the paper.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    /// c1
    pub id: String,
    /// When it got its present words.
    pub at: String,
    pub place: Passage,
    pub words: String,
    /// What the helper found when it checked these words. Its heading has the words as they were then, and each of its
    /// links names the paper, because every project that holds this one shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Note>,
}

/// Two sentences that the reader linked. It is kept in the paper of the first one, and both papers show it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bridge {
    /// b1
    pub id: String,
    pub at: String,
    pub from: Passage,
    pub to: Passage,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Remarks {
    /// How many comments and bridges there ever were, so that no name is used twice.
    made: [usize; 2],
    pub comments: Vec<Comment>,
    pub bridges: Vec<Bridge>,
}

/// One thing that the reader put on a page in the edit mode. Its places are fractions of the width and height of the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub page: usize,
    #[serde(flatten)]
    pub drawn: Drawn,
    /// None: the color that the pen has at first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
}

/// The kinds are told apart by the names of their parts, so the line, whose part the typed words have too, comes last.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Drawn {
    /// Words of the paper under the highlighter.
    Words { text: String, rects: Vec<Rect> },
    /// Words that the reader typed. The one point is their upper left corner.
    Typed { typed: String, points: Vec<[f32; 2]> },
    /// A line of the pen.
    Line { points: Vec<[f32; 2]> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Black,
    Blue,
    Red,
    Green,
    Orange,
    Pink,
    Violet,
}

impl Stroke {
    pub fn line(page: usize, points: Vec<[f32; 2]>) -> Self {
        Self { page, drawn: Drawn::Line { points }, color: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inked {
    pub id: usize,
    pub at: String,
    #[serde(flatten)]
    pub stroke: Stroke,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Ink {
    made: usize,
    strokes: Vec<Inked>,
}

/// What was taken away from a paper, exactly as it was. Whoever holds it can put it back.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Taken {
    /// The checksum of the PDF that it stood on.
    pdf: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bridges: Vec<Bridge>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Inked>,
    /// Each has the name of the comment that it stood below.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Note>,
}

/// The number in a name such as c12.
fn number_of(id: &str) -> usize {
    id.get(1..).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX)
}

/// Everything that a page shows of the papers of a reading.
#[derive(Debug, Default, Serialize)]
pub struct View {
    pub comments: Vec<CommentCard>,
    pub bridges: Vec<BridgeCard>,
}

#[derive(Debug, Serialize)]
pub struct CommentCard {
    pub paper: String,
    pub id: String,
    pub at: String,
    pub page: usize,
    pub text: String,
    pub rects: Vec<Rect>,
    pub words: String,
    /// The PDF that took the place of the old one does not have the words that it is about.
    pub lost: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Note>,
}

#[derive(Debug, Serialize)]
pub struct BridgeCard {
    /// The paper that keeps it.
    pub paper: String,
    pub id: String,
    pub at: String,
    /// Both name their paper.
    pub ends: [Passage; 2],
}

fn same_place(a: &Passage, b: &Passage) -> bool {
    (&a.paper, a.page, &a.rects) == (&b.paper, b.page, &b.rects)
}

impl Reading {
    /// Refuses words that do not stand on a page of this paper.
    pub(crate) fn check_place(&self, page: usize, rects: &[Rect], words: &str) -> Result<()> {
        let inside = |r: &Rect| r.iter().all(|v| (0.0..=1.0).contains(v)) && r[0] < r[2] && r[1] < r[3];
        let good = (1..=self.text()?.pages.len()).contains(&page) && !rects.is_empty() && rects.iter().all(inside);
        if good && !words.trim().is_empty() && words.len() <= MOST_LETTERS {
            Ok(())
        } else {
            refuse("These words have no place in the paper")
        }
    }

    pub fn remarks(&self) -> Result<Remarks> {
        Ok(store::read_json(&self.dir.join(FILE))?.unwrap_or_default())
    }

    fn change_remarks<T>(&self, change: impl FnOnce(&mut Remarks) -> Result<T>) -> Result<T> {
        if self.info.shelf != Shelf::Papers {
            return refuse("Remarks stand on the pages of a paper");
        }
        let _lock = store::lock(&self.dir)?;
        let mut remarks = self.remarks()?;
        let done = change(&mut remarks)?;
        store::write_json(&self.dir.join(FILE), &remarks)?;
        self.write_remarks(&remarks)?;
        Ok(done)
    }

    /// The page for people. It is only written when there ever was something to write.
    pub(crate) fn write_remarks(&self, remarks: &Remarks) -> Result<()> {
        let (file, ink) = (self.dir.join("remarks.md"), self.ink()?);
        let has_words = ink.iter().any(|i| !matches!(i.stroke.drawn, Drawn::Line { .. }));
        if remarks.made == [0, 0] && !has_words && !file.exists() {
            return Ok(());
        }
        store::write(&file, markdown::remarks(&self.info, remarks, &ink).as_bytes())
    }

    /// Returns the name of the new comment.
    pub fn comment(&self, place: Passage, words: &str) -> Result<String> {
        let words = own_words(words)?;
        self.change_remarks(|remarks| {
            self.check_place(place.page, &place.rects, &place.text)?;
            remarks.made[0] += 1;
            let id = format!("c{}", remarks.made[0]);
            let place = Passage { paper: None, ..place };
            remarks.comments.push(Comment { id: id.clone(), at: store::now(), place, words, answer: None });
            Ok(id)
        })
    }

    /// Returns the words that the comment had.
    pub fn reword(&self, id: &str, words: &str) -> Result<String> {
        let words = own_words(words)?;
        self.change_remarks(|remarks| match remarks.comments.iter_mut().find(|c| c.id == id) {
            Some(comment) => {
                comment.at = store::now();
                Ok(std::mem::replace(&mut comment.words, words))
            }
            None => refuse(format!("There is no comment {id}")),
        })
    }

    /// Takes a comment or a bridge away.
    pub fn remove_remark(&self, id: &str) -> Result<Taken> {
        self.change_remarks(|remarks| {
            let comments: Vec<Comment> = remarks.comments.extract_if(.., |c| c.id == id).collect();
            let bridges: Vec<Bridge> = remarks.bridges.extract_if(.., |b| b.id == id).collect();
            if comments.is_empty() && bridges.is_empty() {
                return refuse(format!("The paper has no remark {id}"));
            }
            Ok(Taken { pdf: self.checksum(), comments, bridges, ..Taken::default() })
        })
    }

    /// Takes the answer below a comment away.
    pub fn unanswer(&self, id: &str) -> Result<Taken> {
        self.change_remarks(|remarks| {
            let answer = remarks.comments.iter_mut().find(|c| c.id == id).and_then(|c| c.answer.take());
            match answer {
                Some(answer) => Ok(Taken { pdf: self.checksum(), answers: vec![answer], ..Taken::default() }),
                None => refuse(format!("There is no answer to {id}")),
            }
        })
    }

    fn checksum(&self) -> Option<String> {
        self.info.pdf.as_ref().map(|pdf| pdf.sha256.clone())
    }

    /// Puts back what was taken away: with its name, its time and its place among the others.
    pub fn put_back(&self, taken: Taken) -> Result<()> {
        if taken.pdf != self.checksum() {
            return refuse("The paper has another PDF now, so this cannot come back");
        }
        let Taken { comments, bridges, strokes, answers, .. } = taken;
        if !comments.is_empty() || !bridges.is_empty() || !answers.is_empty() {
            self.change_remarks(|remarks| {
                let ids = |all: &Remarks| -> Vec<String> {
                    all.comments.iter().map(|c| &c.id).chain(all.bridges.iter().map(|b| &b.id)).cloned().collect()
                };
                let there = ids(remarks);
                let was_given = |id: &str, made: usize| (1..=made).contains(&number_of(id));
                let known =
                    |id: &String| there.contains(id) || !was_given(id, remarks.made[usize::from(id.starts_with('b'))]);
                let names = comments.iter().map(|c| &c.id).chain(bridges.iter().map(|b| &b.id));
                if let Some(id) = names.into_iter().find(|id| known(id)) {
                    return refuse(format!("{id} cannot come back"));
                }
                remarks.comments.extend(comments);
                remarks.comments.sort_by_key(|c| number_of(&c.id));
                remarks.bridges.extend(bridges);
                remarks.bridges.sort_by_key(|b| number_of(&b.id));
                for answer in answers {
                    match remarks.comments.iter_mut().find(|c| c.id == answer.id && c.answer.is_none()) {
                        Some(comment) => comment.answer = Some(answer),
                        None => return refuse(format!("The answer to {} cannot come back", answer.id)),
                    }
                }
                Ok(())
            })?;
        }
        if strokes.is_empty() {
            return Ok(());
        }
        self.change_ink(|ink| {
            let known = |s: &Inked| !(1..=ink.made).contains(&s.id) || ink.strokes.iter().any(|k| k.id == s.id);
            if let Some(stroke) = strokes.iter().find(|s| known(s)) {
                return refuse(format!("The line {} cannot come back", stroke.id));
            }
            ink.strokes.extend(strokes);
            ink.strokes.sort_by_key(|s| s.id);
            Ok(())
        })
    }

    // -------------------------------------------------------------------------- the edit mode

    fn load_ink(&self) -> Result<Ink> {
        Ok(store::read_json(&self.dir.join(INK))?.unwrap_or_default())
    }

    pub fn ink(&self) -> Result<Vec<Inked>> {
        Ok(self.load_ink()?.strokes)
    }

    /// Adds strokes and returns their numbers.
    pub fn write(&self, mut strokes: Vec<Stroke>) -> Result<Vec<usize>> {
        if self.info.shelf != Shelf::Papers {
            return refuse("Only the pages of a paper can be written on");
        }
        let pages = self.text()?.pages.len();
        let on_page = |page: usize, points: &mut Vec<[f32; 2]>, most: usize| {
            let good = (1..=pages).contains(&page)
                && (1..=most).contains(&points.len())
                && points.iter().flatten().all(|v| (0.0..=1.0).contains(v));
            points.iter_mut().flatten().for_each(|v| *v = (*v * 1e4).round() / 1e4);
            if good { Ok(()) } else { refuse("This is not on a page") }
        };
        for Stroke { page, drawn, .. } in &mut strokes {
            match drawn {
                Drawn::Words { text, rects } => self.check_place(*page, rects, text)?,
                Drawn::Typed { typed, points } => {
                    *typed = own_words(typed)?;
                    on_page(*page, points, 1)?;
                }
                Drawn::Line { points } => on_page(*page, points, MOST_POINTS)?,
            }
        }
        self.change_ink(|ink| {
            let first = ink.made + 1;
            ink.made += strokes.len();
            let new = (first..).zip(strokes).map(|(id, stroke)| Inked { id, at: store::now(), stroke, lost: None });
            ink.strokes.extend(new);
            Ok((first..=ink.made).collect())
        })
    }

    /// Changes words that the reader typed, and returns those that stood there.
    pub fn retype(&self, id: usize, words: &str) -> Result<String> {
        let words = own_words(words)?;
        self.change_ink(|ink| {
            let there = ink.strokes.iter_mut().find(|s| s.id == id);
            let Some(Inked { at, stroke: Stroke { drawn: Drawn::Typed { typed, .. }, .. }, .. }) = there else {
                return refuse(format!("There are no typed words with the number {id}"));
            };
            *at = store::now();
            Ok(std::mem::replace(typed, words))
        })
    }

    fn change_ink<T>(&self, change: impl FnOnce(&mut Ink) -> Result<T>) -> Result<T> {
        let _lock = store::lock(&self.dir)?;
        let mut ink = self.load_ink()?;
        let done = change(&mut ink)?;
        store::write_json(&self.dir.join(INK), &ink)?;
        self.write_remarks(&self.remarks()?)?;
        Ok(done)
    }

    pub fn erase(&self, ids: &[usize]) -> Result<Taken> {
        self.change_ink(|ink| {
            let strokes = ink.strokes.extract_if(.., |s| ids.contains(&s.id)).collect();
            Ok(Taken { pdf: self.checksum(), strokes, ..Taken::default() })
        })
    }

    /// Hands over the places of comments, sentences and lines on the pages of the chosen papers.
    pub(crate) fn visit_remarks(
        &self,
        chosen: impl Fn(Option<&str>) -> bool,
        change: &mut dyn FnMut(Spot),
    ) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        let mut remarks = self.remarks()?;
        let mut any = false;
        let mut move_place = |place: &mut Passage| {
            if chosen(place.paper.as_deref()) {
                change(place.spot());
                any = true;
            }
        };
        remarks.bridges.iter_mut().flat_map(|b| [&mut b.from, &mut b.to]).for_each(&mut move_place);
        remarks.comments.iter_mut().map(|c| &mut c.place).for_each(&mut move_place);
        let answers = remarks.comments.iter_mut().filter_map(|c| c.answer.as_mut());
        let links = answers.flat_map(|a| &mut a.points).flat_map(|p| &mut p.links);
        for spot in links.filter(|l| chosen(l.paper())).filter_map(Link::spot) {
            change(spot);
            any = true;
        }
        if any {
            store::write_json(&self.dir.join(FILE), &remarks)?;
            self.write_remarks(&remarks)?;
        }
        let mut ink = self.load_ink()?;
        if !ink.strokes.is_empty() && chosen(None) {
            for Inked { stroke, lost, .. } in &mut ink.strokes {
                let page = &mut stroke.page;
                change(match &mut stroke.drawn {
                    Drawn::Words { text, rects } => Spot::Words { page, rects, text, lost },
                    Drawn::Typed { points, .. } | Drawn::Line { points } => Spot::Line { page, points, lost },
                });
            }
            store::write_json(&self.dir.join(INK), &ink)?;
            self.write_remarks(&remarks)?;
        }
        Ok(())
    }

    /// Has the reader left anything on its pages?
    pub(crate) fn has_remarks(&self) -> Result<bool> {
        let remarks = self.remarks()?;
        Ok(!remarks.comments.is_empty() || !remarks.bridges.is_empty() || !self.ink()?.is_empty())
    }
}

/// The paper of the comment, and the answer to it as a note.
fn answer_in<'a>(
    reading: &Reading,
    papers: &'a [Reading],
    mut draft: Map<String, Value>,
    warnings: &mut Vec<String>,
) -> Result<(&'a Reading, Note)> {
    let mut named = |key: &str| draft.remove(key).and_then(|v| v.as_str().map(str::to_owned));
    let (Some(id), path) = (named("comment"), named("paper")) else {
        return refuse("Say which comment you answer, for example \"comment\": \"c2\"");
    };
    let path = match path {
        Some(path) => path,
        None if reading.info.shelf == Shelf::Papers => reading.path(),
        None => return refuse(format!("Say in which paper {id} stands, for example \"paper\": \"papers/smith-2020\"")),
    };
    let Some(paper) = papers.iter().find(|p| p.path() == path) else {
        return refuse(format!("{path} is not open here"));
    };
    let Some(comment) = paper.remarks()?.comments.into_iter().find(|c| c.id == id) else {
        return refuse(format!("There is no comment {id} in {path}"));
    };
    draft.insert("kind".into(), "said".into());
    draft.insert("heading".into(), comment.words.into());
    let mut note = reading.build(id, &Value::Object(draft), warnings)?;
    note.points.iter_mut().flat_map(|p| &mut p.links).for_each(|link| link.name_paper(&reading.path()));
    Ok((paper, note))
}

fn own_words(words: &str) -> Result<String> {
    let words = words.trim();
    if words.is_empty() {
        return refuse("There are no words in it");
    }
    if words.len() > MOST_LETTERS {
        return refuse("This is too long");
    }
    Ok(words.to_owned())
}

impl Library {
    /// The papers whose pages a reading shows: the paper with those that lie beside it, or the papers of a project.
    pub fn papers_of(&self, reading: &Reading) -> Result<Vec<Reading>> {
        match reading.info.shelf {
            Shelf::Projects => reading.papers(),
            Shelf::Topics => Ok(Vec::new()),
            Shelf::Papers => {
                let mut beside = Vec::new();
                for paper in self.readings()?.iter().filter(|r| r.info.shelf == Shelf::Papers) {
                    beside.extend(paper.beside()?.into_iter().map(|to| (paper.path(), to)));
                }
                let own = reading.path();
                let all = std::iter::once(own.clone()).chain(both_ways(&beside, &own));
                Ok(all.filter_map(|path| self.find(&path).ok()).collect())
            }
        }
    }

    pub fn remarks(&self, reading: &Reading) -> Result<View> {
        let papers = self.papers_of(reading)?;
        let paths: Vec<String> = papers.iter().map(Reading::path).collect();
        let mut view = View::default();
        for (paper, path) in papers.iter().zip(&paths) {
            let Remarks { mut comments, bridges, .. } = paper.remarks()?;
            // down the left column first
            let order = |c: &Comment| (c.place.page, c.place.rects[0][0] >= 0.5, c.place.rects[0][1]);
            comments.sort_by(|a, b| order(a).partial_cmp(&order(b)).unwrap_or(std::cmp::Ordering::Equal));
            view.comments.extend(comments.into_iter().map(|Comment { id, at, place, words, answer }| {
                let Passage { page, text, rects, lost, .. } = place;
                CommentCard { paper: path.clone(), id, at, page, text, rects, words, lost: lost.is_some(), answer }
            }));
            view.bridges.extend(bridges.into_iter().filter_map(|Bridge { id, at, from, to }| {
                let here = to.paper.as_ref().is_some_and(|p| paths.contains(p));
                let from = Passage { paper: Some(path.clone()), ..from };
                here.then(|| BridgeCard { paper: path.clone(), id, at, ends: [from, to] })
            }));
        }
        Ok(view)
    }

    /// Checks every answer to a comment like a note, then saves all of them or none. Accepts one answer, a list, or
    /// {"answers": [...]}. An answer is a note without kind and heading, with the name of its `comment` and, in a project,
    /// of its `paper`. It takes the place of an older one.
    pub fn answer(&self, reading: &Reading, input: Value) -> Result<Added> {
        let drafts = match input {
            Value::Object(mut o) if o.contains_key("answers") => o.remove("answers").unwrap_or_default(),
            other => other,
        };
        let drafts = if let Value::Array(list) = drafts { list } else { vec![drafts] };
        let papers = self.papers_of(reading)?;
        let mut warnings = Vec::new();
        let built = all(drafts.into_iter().map(|draft| {
            let Value::Object(draft) = draft else { return refuse("An answer has the wrong form") };
            answer_in(reading, &papers, draft, &mut warnings)
        }))?;
        let ids = built.iter().map(|(_, note)| note.id.clone()).collect();
        for (paper, answer) in built {
            paper.change_remarks(|remarks| match remarks.comments.iter_mut().find(|c| c.id == answer.id) {
                Some(comment) => {
                    comment.answer = Some(answer);
                    Ok(())
                }
                None => refuse("The comment is not there any more"),
            })?;
        }
        Ok(Added { ids, warnings })
    }

    /// Links two sentences. Both name their paper. Two that are linked already keep their bridge, whose name is returned.
    pub fn bridge(&self, from: &Passage, to: &Passage) -> Result<String> {
        let paper = |end: &Passage| self.find(end.paper.as_deref().unwrap_or_default());
        let (one, two) = (paper(from)?, paper(to)?);
        if same_place(from, to) {
            return refuse("These are the same words");
        }
        for (reading, end) in [(&one, from), (&two, to)] {
            if reading.info.shelf != Shelf::Papers {
                return refuse("Only sentences of papers can be linked");
            }
            reading.check_place(end.page, &end.rects, &end.text)?;
        }
        let known = |reading: &Reading, a: &Passage, b: &Passage| -> Result<Option<String>> {
            let own = Passage { paper: None, ..a.clone() };
            let same = |k: &Bridge| same_place(&k.from, &own) && same_place(&k.to, b);
            Ok(reading.remarks()?.bridges.into_iter().find(same).map(|k| k.id))
        };
        if let Some(id) = known(&one, from, to)?.map_or_else(|| known(&two, to, from), |id| Ok(Some(id)))? {
            return Ok(id);
        }
        one.change_remarks(|remarks| {
            remarks.made[1] += 1;
            let id = format!("b{}", remarks.made[1]);
            let from = Passage { paper: None, ..from.clone() };
            remarks.bridges.push(Bridge { id: id.clone(), at: store::now(), from, to: to.clone() });
            Ok(id)
        })
    }

    /// Changes whenever something was left on a page of any paper or taken away, and when a paper got another name or another
    /// PDF. It only looks at the times of the files.
    pub fn remarks_stamp(&self) -> Result<u64> {
        let shelf = self.shelf(Shelf::Papers);
        let folders = match std::fs::read_dir(&shelf) {
            Ok(folders) => folders,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(Error::file(&shelf)(e)),
        };
        let time = |path: std::path::PathBuf| {
            let time = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
            Some(time.duration_since(UNIX_EPOCH).ok()?.as_micros() as u64)
        };
        Ok(folders
            .flatten()
            .flat_map(|f| [FILE, INK, "reading.json"].map(|name| time(f.path().join(name))))
            .flatten()
            .max()
            .unwrap_or(0))
    }
}
