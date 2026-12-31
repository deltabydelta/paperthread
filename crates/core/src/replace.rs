//! Another PDF takes the place of the one that a paper has, such as the full text after an abstract.
//!
//! The paper keeps its address and with it its place in every project. Everything that points into its pages is moved to
//! where the same words stand in the new PDF: notes, comments, linked sentences, lines of the pen, questions. What has no
//! place there is kept and marked as lost, and it comes back when the old PDF does.
use crate::convert::Kind;
use crate::error::{Error, Result, refuse};
use crate::library::{Library, fill};
use crate::reading::{Info, Original, PdfInfo, Reading, Shelf};
use crate::store;
use crate::text::{PaperText, Place, Rect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

/// So many words in a row stand in one place of a paper only, as a rule.
const WORDS_OF_AN_ANCHOR: usize = 6;
/// In points. An anchor that is farther away says nothing about a place.
const NEAR: f32 = 120.0;
/// In points. Two anchors that moved alike.
const ALIKE: f32 = 3.0;

/// A PDF that had the place before.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Former {
    /// replaced-1.pdf
    pub file: String,
    pub pdf: PdfInfo,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Original>,
}

/// A place on a page of the paper, wherever it is kept. `lost` holds the checksum of the PDF that it belongs to when the
/// present one does not have it.
pub(crate) enum Spot<'a> {
    Words { page: &'a mut usize, rects: &'a mut Vec<Rect>, text: &'a mut String, lost: &'a mut Option<String> },
    Area { page: &'a mut usize, rects: &'a mut Vec<Rect>, lost: &'a mut Option<String> },
    Line { page: &'a mut usize, points: &'a mut Vec<[f32; 2]>, lost: &'a mut Option<String> },
}

/// The same word in both PDFs: where it stands in the old one, and in the new one.
struct Anchor {
    line: usize,
    from: [f32; 2],
    page: usize,
    to: [f32; 2],
}

struct Mover {
    old: PaperText,
    old_sha256: String,
    new: PaperText,
    new_sha256: String,
    /// For each page of the old PDF. They are only looked up when something without words has to move.
    anchors: RefCell<HashMap<usize, Rc<Vec<Anchor>>>>,
    moved: usize,
    lost: usize,
}

impl Mover {
    fn anchors(&self, page: usize) -> Rc<Vec<Anchor>> {
        let find = || {
            let on_page: Vec<usize> = (0..self.old.words.len()).filter(|&i| self.old.words[i].page == page).collect();
            let start = |text: &PaperText, i: usize| [text.words[i].bounds[0], text.words[i].bounds[1]];
            let anchor = |old: usize, new: usize| {
                let (line, page) = (self.old.words[old].line, self.new.words[new].page);
                Anchor { line, from: start(&self.old, old), page, to: start(&self.new, new) }
            };
            // both ends of the words, because they can stand on two lines
            let ends = |window: &[usize]| {
                let words: Vec<&str> = window.iter().map(|&i| self.old.words[i].text.as_str()).collect();
                let [(first, last)] = self.new.runs(&words.join(" "), None)[..] else { return None };
                Some([anchor(window[0], first), anchor(window[window.len() - 1], last)])
            };
            Rc::new(on_page.windows(WORDS_OF_AN_ANCHOR).filter_map(ends).flatten().collect())
        };
        Rc::clone(self.anchors.borrow_mut().entry(page).or_insert_with(find))
    }

    /// Where points of an old page lie in the new PDF, when the words around them moved there together.
    fn carry(&self, page: usize, points: &[[f32; 2]]) -> Option<(usize, Vec<[f32; 2]>)> {
        let &[w, h] = self.old.pages.get(page.checked_sub(1)?)?;
        let edge = |k: usize, most: fn(f32, f32) -> f32| points.iter().map(|p| p[k] * [w, h][k]).reduce(most);
        let (x0, x1) = (edge(0, f32::min)?, edge(0, f32::max)?);
        let (y0, y1) = (edge(1, f32::min)?, edge(1, f32::max)?);
        let away = |[x, y]: [f32; 2]| (x0 - x).max(x - x1).max(0.0).hypot((y0 - y).max(y - y1).max(0.0));
        let anchors = self.anchors(page);
        let mut near: Vec<&Anchor> = anchors.iter().filter(|a| away(a.from) <= NEAR).collect();
        near.sort_by(|a, b| away(a.from).total_cmp(&away(b.from)));
        let first = near.first()?;
        let shift = |a: &Anchor| [a.to[0] - a.from[0], a.to[1] - a.from[1]];
        let [dx, dy] = shift(first);
        let stayed = first.page == page && dx.hypot(dy) < 1.0;
        let with_another = near.iter().skip(1).any(|a| {
            let [x, y] = shift(a);
            a.line != first.line && a.page == first.page && (x - dx).hypot(y - dy) <= ALIKE
        });
        if !stayed && !with_another {
            return None;
        }
        let [to_w, to_h] = self.new.pages[first.page - 1];
        let there: Vec<_> = points.iter().map(|[x, y]| [(x * w + dx) / to_w, (y * h + dy) / to_h]).collect();
        there.iter().flatten().all(|v| (0.0..=1.0).contains(v)).then_some((first.page, there))
    }

    fn carry_rects(&self, page: usize, rects: &[Rect]) -> Option<(usize, Vec<Rect>)> {
        let corners: Vec<[f32; 2]> = rects.iter().flat_map(|r| [[r[0], r[1]], [r[2], r[3]]]).collect();
        let (page, corners) = self.carry(page, &corners)?;
        let short = |v: f32| (v * 1e5).round() / 1e5;
        Some((page, corners.chunks(2).map(|c| [c[0][0], c[0][1], c[1][0], c[1][1]].map(short)).collect()))
    }

    /// Where words of an old page stand in the new PDF. `known`: the page and the boxes are those of the old PDF.
    fn find(&self, page: usize, rects: &[Rect], text: &str, known: bool) -> Option<Place> {
        let is_cut = self.new.runs(text, None).is_empty();
        let look =
            |in_text: &PaperText| if is_cut { in_text.runs_with_cut_ends(text) } else { in_text.runs(text, None) };
        let runs = look(&self.new);
        let place = |k: usize| self.new.place(runs[k]);
        if runs.len() < 2 {
            return (!runs.is_empty()).then(|| place(0));
        }
        if !known {
            return None;
        }
        // The words stand there more than once. Their neighbours say which one it is, or else their number in the row.
        if let Some((page, there)) = self.carry_rects(page, rects) {
            let off = |p: &Place| (p.rects[0][0] - there[0][0]).hypot(p.rects[0][1] - there[0][1]);
            let here = (0..runs.len()).map(place).filter(|p| p.page == page && off(p) < 0.02);
            if let Some(found) = here.min_by(|a, b| off(a).total_cmp(&off(b))) {
                return Some(found);
            }
        }
        let before = look(&self.old);
        let was = before.iter().position(|&run| {
            let old = self.old.place(run);
            old.page == page && old.rects.first().zip(rects.first()).is_some_and(|(a, b)| (a[1] - b[1]).abs() < 0.005)
        });
        let number = if before.len() == runs.len() { was } else { None };
        // a whole sentence that is said twice is the same sentence; a single word is not
        number.or_else(|| (text.split_whitespace().count() >= WORDS_OF_AN_ANCHOR).then_some(0)).map(place)
    }

    fn move_spot(&mut self, spot: Spot) {
        let (lost, found) = match spot {
            Spot::Words { lost, .. } | Spot::Area { lost, .. } | Spot::Line { lost, .. }
                if lost.as_ref() == Some(&self.new_sha256) =>
            {
                (lost, true) // this is the PDF that it was made in
            }
            Spot::Words { page, rects, text, lost } => {
                let place = self.find(*page, rects, text, lost.is_none());
                let found = place.is_some();
                if let Some(place) = place {
                    (*page, *rects, *text) = (place.page, place.rects, place.text);
                }
                (lost, found)
            }
            Spot::Area { page, rects, lost } => {
                let there = if lost.is_none() { self.carry_rects(*page, rects) } else { None };
                let found = there.is_some();
                if let Some(there) = there {
                    (*page, *rects) = there;
                }
                (lost, found)
            }
            Spot::Line { page, points, lost } => {
                let there = if lost.is_none() { self.carry(*page, points) } else { None };
                let found = there.is_some();
                if let Some((to, there)) = there {
                    let short = |v: f32| (v * 1e4).round() / 1e4;
                    (*page, *points) = (to, there.into_iter().map(|p| p.map(short)).collect());
                }
                (lost, found)
            }
        };
        if found {
            *lost = None;
            self.moved += 1;
        } else {
            lost.get_or_insert_with(|| self.old_sha256.clone());
            self.lost += 1;
        }
    }
}

impl Library {
    /// Returns how many places of the reader and of the notes were found in the new PDF, and how many were not.
    pub fn replace_pdf(&self, paper: &Reading, bytes: &[u8], file: &str) -> Result<(usize, usize)> {
        if paper.info.shelf != Shelf::Papers {
            return refuse("Only a paper has a PDF that can be replaced");
        }
        let kind = Kind::of(bytes, file)?;
        let sha256 = store::sha256(bytes);
        let same = |sha: &str| sha == sha256;
        if paper.info.pdf.as_ref().is_some_and(|p| same(&p.sha256))
            || paper.info.original.as_ref().is_some_and(|o| same(&o.sha256))
        {
            return refuse("This is the same PDF");
        }
        let fresh = paper.dir.join(".replacing");
        let _ = std::fs::remove_dir_all(&fresh);
        let done = fill(&fresh, kind, bytes, sha256, &paper.info.title, file, None).and_then(|()| {
            let new = Reading::load(&fresh)?;
            self.exchange(paper, &new, |info| {
                let name = format!("replaced-{}", info.replaced.len() + 1);
                let former = put_away(&paper.dir, &name, info)?;
                info.replaced.push(former);
                for file in new.info.original.iter().map(|o| o.file.as_str()).chain(["paper.pdf"]) {
                    rename(&fresh.join(file), &paper.dir.join(file))?;
                }
                (info.pdf, info.original) = (new.info.pdf.clone(), new.info.original.clone());
                Ok(())
            })
        });
        let _ = std::fs::remove_dir_all(&fresh);
        done
    }

    /// Puts the PDF back that was there before the last exchange. The one that took its place is gone from the library.
    pub fn take_back_pdf(&self, paper: &Reading) -> Result<(usize, usize)> {
        let Some(former) = paper.info.replaced.last().cloned() else {
            return refuse("This paper has no earlier PDF");
        };
        let old = paper.dir.join(".replacing");
        let _ = std::fs::remove_dir_all(&old);
        store::make_folder(&old)?;
        let copy = old.join("paper.pdf");
        let from = paper.dir.join(&former.file);
        let done = std::fs::copy(&from, &copy).map_err(Error::file(&from)).and_then(|_| {
            store::write_json(
                &old.join("reading.json"),
                &Info { pdf: Some(former.pdf.clone()), ..paper.info.clone() },
            )?;
            self.exchange(paper, &Reading::load(&old)?, |info| {
                let wrong = put_away(&paper.dir, "wrong", info)?;
                for file in [Some(wrong.file), wrong.original.map(|o| o.file)].into_iter().flatten() {
                    let _ = std::fs::remove_file(paper.dir.join(file));
                }
                info.replaced.pop();
                rename(&from, &paper.pdf())?;
                info.pdf = Some(former.pdf.clone());
                info.original = match &former.original {
                    None => None,
                    Some(kept) => {
                        let ending = Path::new(&kept.file).extension().and_then(|e| e.to_str()).unwrap_or_default();
                        let file = format!("original.{ending}");
                        rename(&paper.dir.join(&kept.file), &paper.dir.join(&file))?;
                        Some(Original { file, sha256: kept.sha256.clone() })
                    }
                };
                Ok(())
            })
        });
        let _ = std::fs::remove_dir_all(&old);
        done
    }

    /// `swap` changes the files of the paper and what `Info` says about them.
    fn exchange(
        &self,
        paper: &Reading,
        new: &Reading,
        swap: impl FnOnce(&mut Info) -> Result<()>,
    ) -> Result<(usize, usize)> {
        let sha256 = |reading: &Reading| reading.info.pdf.as_ref().map(|p| p.sha256.clone()).unwrap_or_default();
        let mut mover = Mover {
            old: Reading::load(&paper.dir)?.into_text()?,
            old_sha256: sha256(paper),
            new_sha256: sha256(new),
            new: Reading::load(&new.dir)?.into_text()?,
            anchors: RefCell::default(),
            moved: 0,
            lost: 0,
        };
        {
            let _lock = store::lock(&paper.dir)?;
            let mut info = Reading::load(&paper.dir)?.info;
            swap(&mut info)?;
            (info.doi, info.replaced_at) = (None, Some(store::now()));
            store::write_json(&paper.dir.join("reading.json"), &info)?;
        }
        let path = paper.path();
        for reading in self.readings()? {
            reading.visit(&path, &mut |spot| mover.move_spot(spot))?;
        }
        Ok((mover.moved, mover.lost))
    }
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to).map_err(Error::file(from))
}

/// Gives the present files of the paper another name.
fn put_away(dir: &Path, name: &str, info: &Info) -> Result<Former> {
    let Some(pdf) = info.pdf.clone() else { return refuse("This paper has no PDF") };
    let file = format!("{name}.pdf");
    rename(&dir.join("paper.pdf"), &dir.join(&file))?;
    let original = match &info.original {
        None => None,
        Some(o) => {
            let kept = o.file.replacen("original", name, 1);
            rename(&dir.join(&o.file), &dir.join(&kept))?;
            Some(Original { file: kept, sha256: o.sha256.clone() })
        }
    };
    Ok(Former { file, pdf, original })
}
