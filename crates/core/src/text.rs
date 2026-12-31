//! Finding an exact quote in the words of a PDF.
//!
//! Quotes are compared letter by letter after typography is evened out: dash and quote styles, line breaks, hyphens
//! inside words. Numbers, signs and symbols must agree.
use crate::error::{Result, refuse};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

const MIN_QUOTE_WORDS: usize = 5;
/// So many words before and behind a point are looked at for the ends of its sentence.
const MOST_OF_A_SENTENCE: usize = 80;
/// Signs that belong to what follows a quote.
const LOOSE_ENDS: [char; 4] = [',', ';', ':', '-'];
const SIGNS: &str = "-<>=≤≥±~≈";

/// A part of a page as fractions of its width and height: left, top, right, bottom.
pub type Rect = [f32; 4];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub page: usize,
    /// Left, top, right, bottom in points from the top left corner of the visible page.
    pub bounds: [f32; 4],
    pub text: String,
    pub line: usize,
    pub block: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Words {
    /// Width and height of every page in points.
    pub pages: Vec<[f32; 2]>,
    pub words: Vec<Word>,
}

/// What stands between a word and the next one when both are read together.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum After {
    Space,
    /// A line end cut the word in two: its hyphen goes.
    Joins,
    /// The same, and the hyphen belongs to the word.
    KeepsHyphen,
}

/// A word as a page needs it, so that the reader can mark it.
#[derive(Debug, Clone, Serialize)]
pub struct Marked {
    pub text: String,
    pub rect: Rect,
    pub line: usize,
    pub block: usize,
    /// Words with the same number belong to one sentence, heading or caption.
    pub sentence: usize,
    pub after: After,
}

/// A run of words that equals a quote: index of the first and the last one.
pub type Run = (usize, usize);

fn even(c: char) -> char {
    match c {
        '\u{ad}' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{fe63}' | '\u{ff0d}' => '-',
        '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' | '\u{2bc}' | '`' => '\'',
        '\u{201c}'..='\u{201e}' | '\u{2033}' => '"',
        _ => c,
    }
}

pub(crate) fn even_dash(c: char) -> char {
    if even(c) == '-' { '-' } else { c }
}

/// The same characters for the same meaning: no ligatures, accents, spaces or capitals; one kind of dash and quote.
fn even_out(text: &str) -> impl Iterator<Item = char> {
    text.chars().map(even).nfkd().map(even).flat_map(char::to_lowercase).filter(|&c| {
        !c.is_whitespace()
            && !matches!(get_general_category(c), GeneralCategory::NonspacingMark | GeneralCategory::Format)
    })
}

/// The characters that must agree, and for each one the index of its word.
///
/// A hyphen between two letters is dropped, because a line end adds one ("re-" + "modeling"). Every other sign stays,
/// so 1.5 never equals 15 and -0.5 never equals 0.5.
fn comparable<'a>(words: impl IntoIterator<Item = &'a str>) -> (Vec<char>, Vec<usize>) {
    let all: Vec<(char, usize)> =
        words.into_iter().enumerate().flat_map(|(i, w)| even_out(w).map(move |c| (c, i))).collect();
    let letter = |k: Option<usize>| k.and_then(|k| all.get(k)).is_some_and(|(c, _)| c.is_alphabetic());
    (0..all.len())
        .filter(|&k| !(all[k].0 == '-' && letter(k.checked_sub(1)) && letter(Some(k + 1))))
        .map(|k| all[k])
        .unzip()
}

fn bare(word: &str) -> String {
    let even: String = even_out(word).collect();
    even.trim_matches(|c| ".,;:()[]'\"".contains(c)).to_owned()
}

pub(crate) fn loose(text: &str) -> String {
    even_out(text).filter(|c| c.is_alphanumeric()).collect()
}

/// Numbers of the statement that no number in the evidence equals or rounds to.
pub fn numbers_missing(statement: &str, evidence: &str) -> Vec<String> {
    let printed: Vec<f64> = numbers_in(evidence).iter().filter_map(|n| n.parse().ok()).collect();
    numbers_in(statement)
        .into_iter()
        .filter(|number| {
            let decimals = number.split_once('.').map_or(0, |(_, d)| d.len());
            let half = 0.5 * 10f64.powi(-(decimals as i32));
            let value: f64 = number.parse().unwrap_or(f64::NAN);
            !printed.iter().any(|n| (value - n).abs() <= half + 1e-9)
        })
        .collect()
}

fn numbers_in(text: &str) -> BTreeSet<String> {
    // "one" is left out: it is rarely a count
    const NAMES: [&str; 21] = [
        "zero",
        "",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+(?:\.[0-9]+)?").expect("it is valid"));
    let mut found: BTreeSet<String> = DIGITS.find_iter(&text.replace(',', "")).map(|m| m.as_str().to_owned()).collect();
    for word in text.to_lowercase().split(|c: char| !c.is_ascii_lowercase()).filter(|w| !w.is_empty()) {
        found.extend(NAMES.iter().position(|n| *n == word).map(|n| n.to_string()));
    }
    found
}

/// The words of one PDF, searchable by exact quote.
pub struct PaperText {
    pub pages: Vec<[f32; 2]>,
    pub words: Vec<Word>,
    chars: Vec<char>,
    owner: Vec<usize>,
    vocabulary: HashSet<String>,
}

/// Where a quote stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub page: usize,
    pub text: String,
    pub rects: Vec<Rect>,
}

impl PaperText {
    pub fn new(data: Words) -> Self {
        let (chars, owner) = comparable(data.words.iter().map(|w| w.text.as_str()));
        let mut paper = Self { pages: data.pages, words: data.words, chars, owner, vocabulary: HashSet::new() };
        paper.vocabulary =
            (0..paper.words.len()).filter(|&i| !paper.is_split(i)).map(|i| bare(&paper.words[i].text)).collect();
        paper
    }

    /// True when word i is the second half of a word that a line end cut in two.
    pub(crate) fn is_split(&self, i: usize) -> bool {
        if i == 0 || self.words[i].line == self.words[i - 1].line {
            return false;
        }
        let mut left = self.words[i - 1].text.chars().rev().map(even_dash);
        left.next() == Some('-')
            && left.next().is_some_and(char::is_alphabetic)
            && self.words[i].text.starts_with(char::is_alphabetic)
    }

    /// Is the hyphen part of the word ("post-" + "intervention") or only of the line end ("simu-" + "lated")?
    ///
    /// The paper's own spelling elsewhere decides. Without it, two whole words keep their hyphen.
    fn is_real_hyphen(&self, left: &str, right: &str) -> bool {
        let stem = left.strip_suffix('-').unwrap_or(left);
        let known = |word: &str| self.vocabulary.contains(&bare(word));
        !known(&format!("{stem}{right}"))
            && (known(&format!("{left}{right}"))
                || !right.starts_with(char::is_lowercase)
                || (known(stem) && known(right)))
    }

    /// The PDF's own text of a run of words, with words split over two lines joined again.
    pub fn display(&self, (first, last): Run) -> String {
        let mut out = String::new();
        for i in first..=last {
            let text: String = self.words[i].text.chars().map(even_dash).nfc().flat_map(open_ligature).collect();
            if i > first && self.is_split(i) {
                if !self.is_real_hyphen(out.rsplit(' ').next().unwrap_or_default(), &text) {
                    out.pop();
                }
            } else if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&text);
        }
        out
    }

    /// The text of lines that need not follow each other in the PDF.
    pub(crate) fn display_lines(&self, lines: &[Run]) -> String {
        let mut out = String::new();
        for &line in lines {
            let text = self.display(line);
            let letter_before = || out.chars().rev().nth(1).is_some_and(char::is_alphabetic);
            if out.ends_with('-') && letter_before() && text.starts_with(char::is_alphabetic) {
                let (left, right) = (out.rsplit(' ').next(), text.split(' ').next());
                if !self.is_real_hyphen(left.unwrap_or_default(), right.unwrap_or_default()) {
                    out.pop();
                }
            } else if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&text);
        }
        out
    }

    /// The words of a page in their order, with everything that is needed to mark some of them.
    pub fn words_on(&self, page: usize) -> Vec<Marked> {
        let mut sentence = 0;
        let here = (0..self.words.len()).filter(|&i| self.words[i].page == page);
        here.map(|i| {
            let (word, text) = (&self.words[i], self.display((i, i)));
            let after = match self.words.get(i + 1).filter(|_| self.is_split(i + 1)) {
                Some(next) if self.is_real_hyphen(&text, &self.display((i + 1, i + 1))) || next.page != page => {
                    After::KeepsHyphen
                }
                Some(_) => After::Joins,
                None => After::Space,
            };
            let own = sentence;
            sentence += usize::from(self.ends_after(i));
            let Word { line, block, .. } = *word;
            Marked { text, rect: self.fractions(page, word.bounds), line, block, sentence: own, after }
        })
        .collect()
    }

    /// One page as text, line by line, with an empty line between blocks.
    pub fn page_text(&self, page: usize) -> String {
        let mut out = String::new();
        let mut last: Option<&Word> = None;
        for word in self.words.iter().filter(|w| w.page == page) {
            out.push_str(match last {
                None => "",
                Some(l) if l.block != word.block => "\n\n",
                Some(l) if l.line != word.line => "\n",
                Some(_) => " ",
            });
            out.push_str(&word.text);
            last = Some(word);
        }
        out
    }

    /// Runs of words that equal the quote and start and end at whole words.
    pub fn runs(&self, quote: &str, page: Option<usize>) -> Vec<Run> {
        self.runs_of(quote, page, true)
    }

    /// The same for words that a hand has marked: the first and the last one can be cut, and the run has them whole.
    pub(crate) fn runs_with_cut_ends(&self, marked: &str) -> Vec<Run> {
        self.runs_of(marked, None, false)
    }

    fn runs_of(&self, quote: &str, page: Option<usize>, whole: bool) -> Vec<Run> {
        let (wanted, _) = comparable([quote]);
        let (Some(&start), n) = (wanted.first(), wanted.len()) else { return Vec::new() };
        (0..(self.chars.len() + 1).saturating_sub(n))
            .filter(|&at| self.chars[at] == start && self.chars[at..at + n] == wanted[..])
            .filter_map(|at| {
                let (first, last) = (self.owner[at], self.owner[at + n - 1]);
                let before = self.owner[..at].iter().rev().take_while(|&&o| o == first).count();
                let after = self.owner[at + n..].iter().take_while(|&&o| o == last).count();
                let (before, after) = (&self.chars[at - before..at], &self.chars[at + n..at + n + after]);
                let cut = before.iter().chain(after).any(|c| c.is_alphanumeric())
                    || (start.is_ascii_digit() && before.last().is_some_and(|&c| SIGNS.contains(c)));
                (!(whole && cut) && page.is_none_or(|p| self.words[first].page == p)).then_some((first, last))
            })
            .collect()
    }

    /// The one place where a quote stands, or the reason why there is none.
    pub fn find(&self, quote: &str, page: Option<usize>) -> Result<Place> {
        if quote.split_whitespace().count() < MIN_QUOTE_WORDS {
            return refuse(format!(
                "\"{quote}\" is too short to point to one place. Quote at least {MIN_QUOTE_WORDS} words, or use a box \
                 for a table or figure."
            ));
        }
        let runs = self.runs(quote, page);
        match runs[..] {
            [run] => Ok(self.place(run)),
            [] => {
                let place = page.map(|p| format!(" on page {p}")).unwrap_or_default();
                let hint = self.nearest(quote).map_or_else(
                    || "Nothing similar was found.".to_owned(),
                    |(page, text)| {
                        format!(
                            "Closest text, page {page}: \"{text}\"\n  A sentence that runs into another column or page \
                             needs two quotes, one for each part."
                        )
                    },
                );
                refuse(format!("Not in the PDF{place}: \"{quote}\"\n  {hint}"))
            }
            _ => {
                let pages: BTreeSet<usize> = runs.iter().map(|r| self.words[r.0].page).collect();
                refuse(format!(
                    "\"{quote}\" stands in {} places (pages {}). Give the page, or quote more words.",
                    runs.len(),
                    list(&pages)
                ))
            }
        }
    }

    pub fn place(&self, (first, mut last): Run) -> Place {
        while last > first && self.words[last].text.chars().map(even_dash).all(|c| LOOSE_ENDS.contains(&c)) {
            last -= 1; // a comma or dash that stands alone
        }
        let text = self.display((first, last)).trim_end_matches(LOOSE_ENDS).to_owned();
        Place { page: self.words[first].page, text, rects: self.rects((first, last)) }
    }

    /// The sentence that is printed at a point of a page, given in fractions of its width and height.
    pub fn sentence_at(&self, page: usize, x: f32, y: f32) -> Option<Place> {
        let &[w, h] = self.pages.get(page.checked_sub(1)?)?;
        let (x, y) = (x * w, y * h);
        let away = |b: [f32; 4]| [(b[0] - x).max(x - b[2]).max(0.0), (b[1] - y).max(y - b[3]).max(0.0)];
        let on_page = (0..self.words.len()).filter(|&i| self.words[i].page == page);
        // the gap between two words, or half of the one between two lines
        let near = on_page.filter(|&i| {
            let (b, [dx, dy]) = (self.words[i].bounds, away(self.words[i].bounds));
            dx <= b[3] - b[1] && dy <= 0.5 * (b[3] - b[1])
        });
        let far = |i: &usize| away(self.words[*i].bounds).iter().map(|d| d * d).sum::<f32>();
        let at = near.min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let first = (at.saturating_sub(MOST_OF_A_SENTENCE)..at)
            .rev()
            .find(|&i| self.ends_after(i))
            .map_or_else(|| at.saturating_sub(MOST_OF_A_SENTENCE), |i| i + 1);
        let end = (at + MOST_OF_A_SENTENCE).min(self.words.len() - 1);
        let last = (at..end).find(|&i| self.ends_after(i)).unwrap_or(end);
        Some(self.place((first, last)))
    }

    /// Does a sentence, a heading or a caption end with word i?
    fn ends_after(&self, i: usize) -> bool {
        let Some(next) = self.words.get(i + 1) else { return true };
        let word = &self.words[i];
        let goes_on = next.text.starts_with(char::is_lowercase);
        if word.page != next.page {
            return true;
        }
        if word.block != next.block && !goes_on {
            return true;
        }
        let raised = |k: usize| self.words[k].text.chars().all(|c| c.is_ascii_digit() || ",-\u{2013}".contains(c));
        // "vessels." with the raised number of a reference behind it
        let k = if i > 0 && raised(i) && next.text.starts_with(char::is_uppercase) { i - 1 } else { i };
        !goes_on && !next.text.starts_with(|c: char| c.is_ascii_digit()) && ends_a_sentence(&self.words[k].text)
    }

    /// One box per printed line, as far as the run stands on its first page. Wide gaps, as in a table, stay free.
    pub(crate) fn rects(&self, (first, last): Run) -> Vec<Rect> {
        let page = self.words[first].page;
        let mut lines: Vec<(usize, [f32; 4])> = Vec::new();
        for word in self.words[first..=last].iter().filter(|w| w.page == page) {
            let b = word.bounds;
            match lines.last_mut().filter(|(line, r)| *line == word.line && b[0] - r[2] < 3.0 * (r[3] - r[1])) {
                Some((_, r)) => *r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])],
                None => lines.push((word.line, b)),
            }
        }
        lines.into_iter().map(|(_, b)| self.fractions(page, b)).collect()
    }

    pub fn fractions(&self, page: usize, b: [f32; 4]) -> Rect {
        let [w, h] = self.pages[page - 1];
        let part = |v: f32, whole: f32| ((v / whole).clamp(0.0, 1.0) * 1e5).round() / 1e5;
        [part(b[0], w), part(b[1], h), part(b[2], w), part(b[3], h)]
    }

    /// The passage that shares most words with a quote that was not found.
    fn nearest(&self, quote: &str) -> Option<(usize, String)> {
        let mut wanted: HashMap<String, usize> = HashMap::new();
        for word in quote.split_whitespace().map(loose).filter(|w| !w.is_empty()) {
            *wanted.entry(word).or_default() += 1;
        }
        let size = wanted.values().sum::<usize>().max(1);
        let tokens: Vec<String> = self.words.iter().map(|w| loose(&w.text)).collect();
        let (mut have, mut score, mut best) = (HashMap::<&str, usize>::new(), 0usize, (0usize, 0usize));
        for (i, token) in tokens.iter().enumerate() {
            let count = have.entry(token).or_default();
            *count += 1;
            score += usize::from(wanted.get(token).is_some_and(|w| *count <= *w));
            if i >= size {
                let old = &tokens[i - size];
                let count = have.entry(old).or_default();
                score -= usize::from(wanted.get(old).is_some_and(|w| *count <= *w));
                *count -= 1;
            }
            if score > best.0 {
                best = (score, i);
            }
        }
        if (best.0 as f64) < 0.4 * size as f64 {
            return None;
        }
        let last = (best.1 + 3).min(self.words.len() - 1);
        Some((self.words[best.1].page, self.display((best.1.saturating_sub(size + 2), last))))
    }

    /// How often a word or the beginning of a word is printed, and on which pages.
    pub fn count(&self, term: &str) -> (usize, Vec<usize>) {
        let key: Vec<char> = loose(term).chars().collect();
        if key.is_empty() {
            return (0, Vec::new());
        }
        let (chars, owner): (Vec<char>, Vec<usize>) = self
            .words
            .iter()
            .enumerate()
            .flat_map(|(i, w)| loose(&w.text).chars().map(move |c| (c, i)).collect::<Vec<_>>())
            .unzip();
        let (mut n, mut pages, mut at) = (0, BTreeSet::new(), 0);
        while at + key.len() <= chars.len() {
            if chars[at..at + key.len()] == key[..] {
                n += 1;
                pages.insert(self.words[owner[at]].page);
                at += key.len();
            } else {
                at += 1;
            }
        }
        (n, pages.into_iter().collect())
    }

    /// All words whose middle lies in a part of a page.
    pub fn words_in(&self, page: usize, r: Rect) -> String {
        let [w, h] = self.pages[page - 1];
        let inside = |b: [f32; 4]| {
            let (x, y) = ((b[0] + b[2]) / 2.0 / w, (b[1] + b[3]) / 2.0 / h);
            (r[0]..=r[2]).contains(&x) && (r[1]..=r[3]).contains(&y)
        };
        let words: Vec<&str> =
            self.words.iter().filter(|t| t.page == page && inside(t.bounds)).map(|t| t.text.as_str()).collect();
        words.join(" ")
    }
}

/// "times." and "times.12" and "times.)" end a sentence, "et al." and "A." do not.
fn ends_a_sentence(word: &str) -> bool {
    const SHORT: [&str; 14] =
        ["al", "fig", "figs", "eq", "eqs", "ref", "refs", "vs", "dr", "no", "tab", "i.e", "e.g", "cf"];
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit() || ")]\"'\u{201d}\u{2019},-\u{2013}".contains(c));
    let Some(stem) = word.strip_suffix(['.', '?', '!']) else { return false };
    let stem = stem.trim_start_matches(|c: char| !c.is_alphanumeric());
    let initial = stem.chars().count() == 1 && stem.starts_with(char::is_uppercase);
    !initial && !SHORT.contains(&stem.to_lowercase().as_str())
}

fn open_ligature(c: char) -> Vec<char> {
    if ('\u{fb00}'..='\u{fb06}').contains(&c) { c.nfkd().collect() } else { vec![c] }
}

pub fn list<'a>(numbers: impl IntoIterator<Item = &'a usize>) -> String {
    numbers.into_iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}
