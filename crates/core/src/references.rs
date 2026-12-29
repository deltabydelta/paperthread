//! The list of references of a paper, and the places in its text that point to it.
//!
//! No two journals print these alike, so nothing here is certain. It is only offered to the reader, who sees the
//! printed words of an entry before anything is done with it.
use crate::text::{PaperText, Rect, Run, even_dash, loose};
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

/// One work in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// The printed number, or its place in a list by names, from 1.
    pub number: usize,
    /// The words of the entry without its number.
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    pub page: usize,
    /// One box for each line on that page.
    pub rects: Vec<Rect>,
}

/// A place in the text that points to entries, such as [3, 5] or (Smith et al., 2020).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub page: usize,
    pub rects: Vec<Rect>,
    pub entries: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct References {
    /// The list has printed numbers.
    pub numbered: bool,
    pub entries: Vec<Entry>,
    pub marks: Vec<Mark>,
}

macro_rules! pattern {
    ($name:ident, $text:literal) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("it is valid"));
    };
}

pattern!(YEAR, r"\b(1[89]\d\d|20\d\d)([a-z]?)\b");
pattern!(
    NO_ENTRY,
    r"(?i)^(?:fig(?:ure|\.)?\s?\d|table\s\d|publisher.?s note|conflicts? of interest|competing interest|acknowledge?ments?\b|funding\b|author contributions?|copyright\b|data availability|additional information|supplementary (?:material|information)|open access this)"
);
pattern!(IN_SQUARE, r"\[\s*\d{1,3}(?:\s*[,;-]\s*\d{1,3})*\s*\]");
pattern!(IN_ROUND, r"\(\s*\d{1,3}(?:\s*[,;-]\s*\d{1,3})*\s*\)");
pattern!(RAISED, r"^\d{1,3}(?:[,-]\d{1,3})*[,-]?$");
pattern!(SPAN, r"(\d{1,3})(?:\s*-\s*(\d{1,3}))?");
pattern!(INITIALS, r"^(?:(?:\p{Lu}\.?-?){1,3}|Jr\.?)$");

/// How an entry can begin, each with its number.
static STARTS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
        r"^\[\s?(\d{1,3})\s?\]\s*",
        r"^(\d{1,3})\s?\.\s*(?:[^\d\s])",
        r"^\((\d{1,3})\)\s*",
        r"^(\d{1,3})\s+(?:['‘“\p{Lu}])",
    ]
    .map(|p| Regex::new(p).expect("it is valid"))
});

// ------------------------------------------------------------------------------ lines

/// One printed line of one column.
struct Line {
    run: Run,
    page: usize,
    bounds: [f32; 4],
    text: String,
}

fn same_row(a: [f32; 4], b: [f32; 4]) -> bool {
    let height = (a[3] - a[1]).min(b[3] - b[1]).max(0.1);
    (a[3].min(b[3]) - a[1].max(b[1])) / height >= 0.4
}

fn lines(paper: &PaperText) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for (i, word) in paper.words.iter().enumerate() {
        let b = word.bounds;
        if let Some(last) = out.last_mut().filter(|l| l.page == word.page) {
            let gap = b[0] - last.bounds[2];
            let height = last.bounds[3] - last.bounds[1];
            // a change of font inside a line looks like a new line to the reader of the PDF
            let goes_on = same_row(last.bounds, b) && (-0.5 * height..2.0 * height).contains(&gap);
            if goes_on || paper.words[i - 1].line == word.line {
                last.run.1 = i;
                let r = last.bounds;
                last.bounds = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
                last.text.push(' ');
                last.text.push_str(&word.text);
                continue;
            }
        }
        out.push(Line { run: (i, i), page: word.page, bounds: b, text: word.text.clone() });
    }
    without_running_lines(out, &paper.pages)
}

/// Takes away page numbers and what is printed at the top or bottom of many pages.
fn without_running_lines(mut lines: Vec<Line>, pages: &[[f32; 2]]) -> Vec<Line> {
    let letters = |l: &Line| l.text.chars().filter(|c| c.is_alphabetic()).collect::<String>();
    let at_edge = |l: &Line| {
        let middle = (l.bounds[1] + l.bounds[3]) / 2.0 / pages[l.page - 1][1];
        !(0.1..=0.9).contains(&middle)
    };
    let mut seen: HashMap<String, Vec<(usize, f32)>> = HashMap::new();
    for l in lines.iter().filter(|l| at_edge(l)) {
        seen.entry(letters(l)).or_default().push((l.page, l.bounds[1]));
    }
    let many = (pages.len() / 4).max(2);
    lines.retain(|l| {
        let key = letters(l);
        let number = key.is_empty() && l.text.chars().count() <= 4;
        let again = || {
            let places = seen.get(&key).into_iter().flatten();
            places.filter(|(_, y)| (y - l.bounds[1]).abs() < 4.0).map(|(p, _)| p).collect::<HashSet<_>>().len() >= many
        };
        !(at_edge(l) && (number || again()))
    });
    lines
}

// ------------------------------------------------------------------------------ the list

/// Entries as indices of lines, with their numbers.
struct List {
    numbered: bool,
    entries: Vec<(usize, Vec<usize>)>,
}

fn is_heading(text: &str) -> bool {
    let key: String = text.to_lowercase().chars().filter(char::is_ascii_alphabetic).collect();
    matches!(
        key.as_str(),
        "references"
            | "reference"
            | "bibliography"
            | "literature"
            | "literaturecited"
            | "workscited"
            | "referencesandnotes"
    )
}

/// The usual distance from one line to the next.
fn usual_step(lines: &[Line]) -> f32 {
    let mut steps: Vec<f32> = lines
        .windows(2)
        .filter(|w| w[0].page == w[1].page)
        .map(|w| w[1].bounds[1] - w[0].bounds[1])
        .filter(|s| (1.0..40.0).contains(s))
        .collect();
    steps.sort_by(f32::total_cmp);
    steps.get(steps.len() / 2).copied().unwrap_or(12.0)
}

/// An entry ends at a wide gap, a caption or the end matter of the paper. The last one also ends where its column ends, unless it is plainly not complete.
fn cut(lines: &[Line], from: usize, to: usize, step: f32, last: bool) -> Vec<usize> {
    let mut own = vec![from];
    let mut text = lines[from].text.clone();
    for k in from + 1..to {
        let (a, b) = (&lines[k - 1], &lines[k]);
        let down = b.bounds[1] - a.bounds[1];
        let below = a.page == b.page && down > 0.0;
        let complete = || YEAR.is_match(&text) && text.ends_with(|c: char| c == '.' || c == ')' || c.is_ascii_digit());
        if NO_ENTRY.is_match(&b.text)
            || (below && down > 2.2 * step)
            || (last && !below && complete())
            || (last && own.len() >= 12)
        {
            break;
        }
        own.push(k);
        text.push(' ');
        text.push_str(&b.text);
    }
    own
}

/// The longest row of rising numbers at the beginning of lines.
fn numbered(lines: &[Line]) -> Option<List> {
    let step = usual_step(lines);
    let best = STARTS.iter().filter_map(|start| rising(lines, start)).max_by(|a, b| a.0.total_cmp(&b.0));
    let (score, chain) = best?;
    let (first, last) = (chain.first()?.1, chain.last()?.1);
    if score < 0.6 * last as f32 || (chain.len() < 2 && !lines[chain[0].0].text.starts_with('[')) {
        return None;
    }
    let mut starts: Vec<(usize, usize)> = chain;
    if first == 2 && starts[0].0 > 0 {
        starts.insert(0, (0, 1)); // the sign of the first number was not readable
    }
    let ends = starts.iter().skip(1).map(|s| s.0).chain([lines.len()]);
    let entries =
        starts.iter().zip(ends).map(|(&(from, number), to)| (number, cut(lines, from, to, step, number == last)));
    Some(List { numbered: true, entries: entries.collect() })
}

/// Lines and numbers of the best row that starts near 1, with its score: a point for each, less for what is missing.
fn rising(lines: &[Line], start: &Regex) -> Option<(f32, Vec<(usize, usize)>)> {
    let found: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .filter_map(|(k, l)| Some((k, start.captures(&l.text)?[1].parse().ok().filter(|n| *n > 0)?)))
        .collect();
    let mut best: Vec<(f32, Option<usize>)> = Vec::with_capacity(found.len());
    for (i, &(line, number)) in found.iter().enumerate() {
        let mut top = (1.0 - 0.5 * (number - 1) as f32, None);
        for (j, &(before, smaller)) in found[..i].iter().enumerate().filter(|(_, f)| f.1 < number) {
            // numbers stand below each other, or in another column
            let aside = (lines[line].bounds[0] - lines[before].bounds[0]).abs();
            let aligned = if aside < 3.0 || aside > 100.0 { 0.2 } else { 0.0 };
            let score = best[j].0 + 0.8 + aligned - 0.5 * (number - smaller - 1) as f32;
            if score > top.0 {
                top = (score, Some(j));
            }
        }
        best.push(top);
    }
    let mut at = (0..found.len()).max_by(|&a, &b| best[a].0.total_cmp(&best[b].0))?;
    let score = best[at].0;
    let mut chain = vec![found[at]];
    while let Some(before) = best[at].1 {
        chain.push(found[before]);
        at = before;
    }
    chain.reverse();
    Some((score, chain))
}

/// The smallest left edge that several lines share. A line of a figure or a label can stand further out.
fn left_edge(mut lefts: Vec<f32>) -> f32 {
    lefts.sort_by(f32::total_cmp);
    let enough = (lefts.len() / 12).max(2);
    let shared = |x: f32| lefts.iter().filter(|l| (x..x + 1.5).contains(l)).count() >= enough;
    let edge = lefts.iter().copied().find(|x| shared(*x));
    edge.or(lefts.first().copied()).unwrap_or_default()
}

/// A list by names: an entry begins at the left edge of its column and goes on further to the right.
fn by_names(lines: &[Line], pages: &[[f32; 2]]) -> Option<List> {
    let step = usual_step(lines);
    let column = |l: &Line| (l.page, l.bounds[0] > 0.45 * pages[l.page - 1][0]);
    let mut sides: HashMap<(usize, bool), (Vec<f32>, f32)> = HashMap::new();
    for l in lines {
        let side = sides.entry(column(l)).or_default();
        side.0.push(l.bounds[0]);
        side.1 = side.1.max(l.bounds[2]);
    }
    let edges: HashMap<(usize, bool), [f32; 2]> =
        sides.into_iter().map(|(column, (lefts, right))| (column, [left_edge(lefts), right])).collect();
    let like_a_name = |l: &Line| {
        l.text.starts_with(|c: char| c.is_alphabetic() || "'‘“\"".contains(c))
            && !["http", "doi", "www"].iter().any(|p| l.text.to_lowercase().starts_with(p))
    };
    let at_edge: Vec<bool> = lines.iter().map(|l| l.bounds[0] <= edges[&column(l)][0] + 4.0).collect();
    let flat = at_edge.iter().filter(|e| **e).count() * 20 >= lines.len() * 17; // nothing is set in
    let begins = |k: usize| {
        let l = &lines[k];
        if k == 0 {
            return true;
        }
        if !at_edge[k] || !like_a_name(l) {
            return false;
        }
        let before = &lines[k - 1];
        let [left, right] = edges[&column(before)];
        let short = before.bounds[2] < right - 0.15 * (right - left);
        let gap = l.page == before.page && l.bounds[1] - before.bounds[1] > 1.25 * step;
        !flat || gap || (short && l.text.starts_with(char::is_uppercase))
    };
    let starts: Vec<usize> = (0..lines.len()).filter(|&k| begins(k)).collect();
    let mut entries: Vec<Vec<usize>> = Vec::new();
    for (i, &from) in starts.iter().enumerate() {
        let to = starts.get(i + 1).copied().unwrap_or(lines.len());
        let own = cut(lines, from, to, step, to == lines.len());
        let dated = own.iter().any(|&k| YEAR.is_match(&lines[k].text));
        let far = from > 0
            && lines[from].page == lines[from - 1].page
            && lines[from].bounds[1] - lines[from - 1].bounds[1] > 2.2 * step;
        match entries.last_mut() {
            _ if dated => entries.push(own),
            Some(_) if far => break, // the list is over
            Some(last) => last.extend(own),
            None => {}
        }
    }
    let entries: Vec<(usize, Vec<usize>)> = entries.into_iter().enumerate().map(|(k, own)| (k + 1, own)).collect();
    (entries.len() >= 2).then_some(List { numbered: false, entries })
}

fn dated(lines: &[Line], list: &List) -> usize {
    list.entries.iter().filter(|(_, own)| own.iter().any(|&k| YEAR.is_match(&lines[k].text))).count()
}

/// The list and the line where it begins.
fn find_list(lines: &[Line], pages: &[[f32; 2]]) -> Option<(usize, List)> {
    let under_heading = lines.iter().enumerate().filter(|(_, l)| is_heading(&l.text)).filter_map(|(k, _)| {
        let rest = &lines[k + 1..];
        let list =
            numbered(rest).filter(|l| 2 * dated(rest, l) >= l.entries.len()).or_else(|| by_names(rest, pages))?;
        Some((k + 1, list))
    });
    under_heading.max_by_key(|(_, l)| l.entries.len()).or_else(|| {
        // some journals print the list without a heading
        let from = lines.len() / 2;
        let list = numbered(&lines[from..])?;
        (list.entries.len() >= 8 && 10 * dated(&lines[from..], &list) >= 7 * list.entries.len()).then_some((from, list))
    })
}

/// The DOI in an entry. Lines are often broken inside it.
pub fn doi(text: &str) -> Option<String> {
    pattern!(BEGIN, r"\b10\s?\.\s?(\d{4,9})\s?/\s?");
    pattern!(GOES_ON, r"^[a-z0-9(][^\s\[\]]*$");
    pattern!(LAST_PIECE, r"^[A-Za-z0-9._-]*\d[A-Za-z0-9._-]*$");
    const OTHERS: [&str; 7] = ["http", "doi", "www", "pmid", "pmc", "arxiv", "accessed"];
    let begin = BEGIN.captures(text)?;
    let mut rest = text[begin.get(0)?.end()..].split(' ').filter(|t| !t.is_empty()).peekable();
    let mut end = rest.next()?.to_owned();
    while let Some(next) = rest.next() {
        let other = OTHERS.iter().any(|o| next.to_lowercase().starts_with(o));
        let open = end.ends_with(['/', '.', '-', '_']) && GOES_ON.is_match(next);
        let last = !end.ends_with(['.', ',', ';', ']']) && rest.peek().is_none() && LAST_PIECE.is_match(next);
        if other || !(open || last) {
            break;
        }
        end.push_str(next);
    }
    let mut end = end.split('[').next().unwrap_or_default();
    if let Some(at) = end.to_ascii_lowercase().find("/asset") {
        end = &end[..at];
    }
    loop {
        let unpaired = |a: char, b: char| end.ends_with(b) && end.matches(b).count() > end.matches(a).count();
        if !end.ends_with(['.', ',', ';', ':', '"', '\'', '”']) && !unpaired('(', ')') && !unpaired('{', '}') {
            break;
        }
        end = &end[..end.len() - end.chars().last().map_or(0, char::len_utf8)];
    }
    (!end.is_empty()).then(|| format!("10.{}/{end}", &begin[1]))
}

// ------------------------------------------------------------------------------ the places that point to it

type Pointers = Vec<(Run, Vec<usize>)>;

/// "1, 3-5" as numbers, or nothing if one of them is not in the list.
fn numbers(text: &str, known: &BTreeSet<usize>) -> Option<Vec<usize>> {
    let mut out = BTreeSet::new();
    for part in SPAN.captures_iter(text) {
        let from: usize = part[1].parse().ok()?;
        let to: usize = part.get(2).map_or(Ok(from), |m| m.as_str().parse()).ok()?;
        if !known.contains(&from) || !known.contains(&to) || to < from {
            return None;
        }
        out.extend((from..=to).filter(|n| known.contains(n)));
    }
    (!out.is_empty()).then(|| out.into_iter().collect())
}

/// Numbers in brackets, in the words that `free` leaves.
fn in_brackets(paper: &PaperText, free: &[Run], bracket: &Regex, known: &BTreeSet<usize>) -> Pointers {
    let mut out = Vec::new();
    for &(first, last) in free {
        let (mut text, mut begins) = (String::new(), Vec::new());
        for word in &paper.words[first..=last] {
            begins.push(text.len());
            text.extend(word.text.chars().map(even_dash));
            text.push(' ');
        }
        let word_at = |at: usize| first + begins.partition_point(|b| *b <= at) - 1;
        for m in bracket.find_iter(&text) {
            let run = (word_at(m.start()), word_at(m.end() - 1));
            if let Some(entries) = numbers(m.as_str(), known) {
                out.push((run, entries));
            }
        }
    }
    out
}

/// The number of an equation stands alone at the edge of its line.
fn is_equation_number(paper: &PaperText, (first, last): Run) -> bool {
    let word = &paper.words[first];
    let height = word.bounds[3] - word.bounds[1];
    let ends = paper.words.get(last + 1).is_none_or(|w| w.line != word.line);
    let before = first.checked_sub(1).map(|k| &paper.words[k]).filter(|w| w.line == word.line);
    ends && before.is_none_or(|w| word.bounds[0] - w.bounds[2] > 2.0 * height)
}

/// Small raised numbers after a word. Powers and units are not meant.
fn raised(paper: &PaperText, free: &[Run], known: &BTreeSet<usize>) -> Pointers {
    const UNITS: [&str; 18] =
        ["mm", "cm", "m", "km", "µm", "μm", "nm", "s", "ms", "min", "h", "kg", "g", "ml", "l", "n", "hz", "pixels"];
    let mut out: Pointers = Vec::new();
    for &(first, last) in free {
        let mut base = first;
        let mut i = first + 1;
        while i <= last {
            let on = &paper.words[base];
            let height = on.bounds[3] - on.bounds[1];
            let is_raised = |k: usize| {
                let (w, b) = (&paper.words[k], paper.words[k].bounds);
                w.page == on.page
                    && b[3] - b[1] < 0.85 * height
                    && b[3] < on.bounds[3] - 0.1 * height
                    && b[1] < on.bounds[3]
                    && b[3] > on.bounds[1] - 0.3 * height
                    && b[0] - paper.words[k - 1].bounds[2] < 0.5 * height
                    && b[0] >= paper.words[k - 1].bounds[2] - 0.3 * height
            };
            if !is_raised(i) {
                (base, i) = (i, i + 1);
                continue;
            }
            let mut end = i;
            while end < last && is_raised(end + 1) {
                end += 1;
            }
            let text: String = paper.words[i..=end].iter().flat_map(|w| w.text.chars()).map(even_dash).collect();
            let under = on.text.trim_matches(|c: char| !c.is_alphanumeric());
            let power = on.text.ends_with(|c: char| c.is_ascii_digit())
                || under.chars().count() < 2
                || UNITS.contains(&under.to_lowercase().as_str());
            let text = text.trim_end_matches(['.', ',', ';', ':', ')']);
            if !power
                && RAISED.is_match(text)
                && let Some(entries) = numbers(text, known)
            {
                out.push(((i, end), entries));
            }
            i = end + 1;
        }
    }
    out
}

/// The family name of the first author.
fn first_name(entry: &str) -> Option<String> {
    let spaced = entry.replace('.', ". ");
    let chunk = spaced.split([',', '(', '&', ';', ':']).next()?;
    let chunk = chunk.split(" and ").next()?.split(" et al").next()?;
    let tokens: Vec<&str> = chunk.split_whitespace().collect();
    let initial = |t: &&str| INITIALS.is_match(t);
    let name = match tokens.iter().position(initial) {
        Some(at) if at > 0 => tokens[at - 1],
        _ => tokens.iter().rev().find(|t| !initial(t))?,
    };
    Some(loose(name)).filter(|n| n.chars().count() > 1)
}

/// Names with a year: (Smith et al., 2019; Lee and Diaz 2020a, b).
fn named(paper: &PaperText, free: &[Run], entries: &[Entry]) -> Pointers {
    pattern!(DATE, r"^[(\[]*(1[89]\d\d|20\d\d)([a-z]?)[,;:.)\]]*$");
    pattern!(MORE, r"^(1[89]\d\d|20\d\d)?([a-z]?)[,;:.)\]]*$");
    const BETWEEN: [&str; 14] =
        ["", "et", "al", "etal", "and", "colleagues", "coworkers", "others", "de", "van", "der", "von", "la", "di"];
    /// An entry with its letters and its years, each with the letter behind it (2020, a).
    type Work<'a> = (&'a Entry, String, Vec<(String, String)>);
    let mut by_name: HashMap<String, Vec<Work>> = HashMap::new();
    for e in entries {
        if let Some(name) = first_name(&e.text) {
            let years = YEAR.captures_iter(&e.text).map(|c| (c[1].to_owned(), c[2].to_owned())).collect();
            by_name.entry(name).or_default().push((e, loose(&e.text), years));
        }
    }
    let word = |k: usize| paper.words[k].text.as_str();
    let mut out = Vec::new();
    for &(first, last) in free {
        let mut i = first;
        while i <= last {
            let from = i;
            let split = from < last && paper.is_split(from + 1);
            i += 1;
            let whole = if split {
                format!("{}{}", word(from).trim_end_matches(['-', '‐']), word(from + 1))
            } else {
                word(from).into()
            };
            let plain = whole.split(['\'', '’']).next().unwrap_or_default();
            let Some(works) = by_name.get(&loose(plain)) else { continue };
            let second = from > first && ["and", "&"].contains(&word(from - 1));
            if second || whole.ends_with([';', ')', '.']) || !plain.chars().any(char::is_uppercase) {
                continue;
            }
            let mut names = Vec::new();
            let mut at = from + 1 + usize::from(split);
            while at <= last && at <= from + 10 && !DATE.is_match(word(at)) {
                let t = word(at);
                let name = t.trim_start_matches('(').starts_with(char::is_uppercase);
                if (!name && !BETWEEN.contains(&loose(t).as_str())) || t.ends_with([';', ')']) {
                    break;
                }
                if name {
                    names.push(loose(t));
                }
                at += 1;
            }
            let Some(date) = (at <= last).then(|| DATE.captures(word(at))).flatten() else { continue };
            let mut years = vec![(date[1].to_owned(), date[2].to_owned())];
            while at < last && !word(at).ends_with([';', ')', '.']) {
                let Some(more) = MORE.captures(word(at + 1)).filter(|m| m.get(1).is_some() || !m[2].is_empty()) else {
                    break;
                };
                if more.get(1).is_none() && !word(at).ends_with(',') {
                    break; // a word such as "a" after the year
                }
                let year = more.get(1).map_or_else(|| years[years.len() - 1].0.clone(), |m| m.as_str().to_owned());
                years.push((year, more[2].to_owned()));
                at += 1;
            }
            let fits = |of: &[(String, String)]| {
                years.iter().any(|(y, s)| {
                    of.iter().any(|(year, suffix)| y == year && (s.is_empty() || suffix.is_empty() || s == suffix))
                })
            };
            let mut meant: Vec<&Work> = works.iter().filter(|w| fits(&w.2)).collect();
            if meant.len() > 1 && meant.iter().any(|w| names.iter().all(|n| w.1.contains(n))) {
                meant.retain(|w| names.iter().all(|n| w.1.contains(n)));
            }
            if !meant.is_empty() {
                out.push(((from, at), meant.iter().map(|w| w.0.number).collect()));
                i = at + 1;
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------ both together

impl References {
    pub fn read(paper: &PaperText) -> Self {
        let lines = lines(paper);
        let Some((begin, list)) = find_list(&lines, &paper.pages) else { return Self::default() };
        let part = &lines[begin..];
        let entries: Vec<Entry> = list
            .entries
            .iter()
            .map(|(number, own)| {
                let runs: Vec<Run> = own.iter().map(|&k| part[k].run).collect();
                let mut text = paper.display_lines(&runs);
                if list.numbered {
                    text = text
                        .trim_start_matches(['[', '(', ' '])
                        .trim_start_matches(&number.to_string())
                        .trim_start_matches([']', ')', '.', ' '])
                        .to_owned();
                }
                let page = part[own[0]].page;
                let rects = own
                    .iter()
                    .filter(|&&k| part[k].page == page)
                    .map(|&k| paper.fractions(page, part[k].bounds))
                    .collect();
                Entry { number: *number, doi: doi(&text), text, page, rects }
            })
            .collect();
        let own = list.entries.iter().flat_map(|(_, own)| own).map(|&k| part[k].run);
        let free = outside(paper, own.chain([lines[begin.saturating_sub(1)].run]).collect());
        let known: BTreeSet<usize> = entries.iter().map(|e| e.number).collect();
        let covered = |p: &Pointers| p.iter().flat_map(|(_, e)| e).collect::<BTreeSet<_>>().len();
        let mut pointers = Pointers::new();
        if list.numbered {
            let mut round = in_brackets(paper, &free, &IN_ROUND, &known);
            round.retain(|(run, _)| !is_equation_number(paper, *run));
            // the way that reaches most entries is the way of this paper
            for way in [in_brackets(paper, &free, &IN_SQUARE, &known), raised(paper, &free, &known), round] {
                if covered(&way) > covered(&pointers) {
                    pointers = way;
                }
            }
        }
        if 10 * covered(&pointers) < 3 * entries.len() {
            let names = named(paper, &free, &entries);
            if covered(&names) > covered(&pointers) {
                pointers = names;
            }
        }
        let marks = pointers
            .into_iter()
            .map(|(run, entries)| Mark { page: paper.words[run.0].page, rects: paper.rects(run), entries })
            .collect();
        Self { numbered: list.numbered, entries, marks }
    }
}

/// The words of each page that are not in the list.
fn outside(paper: &PaperText, list: Vec<Run>) -> Vec<Run> {
    let taken: BTreeMap<usize, usize> = list.into_iter().collect();
    let mut free: Vec<Run> = Vec::new();
    let mut i = 0;
    while i < paper.words.len() {
        if let Some(&last) = taken.get(&i) {
            i = last + 1;
            continue;
        }
        match free.last_mut() {
            Some(run) if run.1 + 1 == i && paper.words[i].page == paper.words[run.1].page => run.1 = i,
            _ => free.push((i, i)),
        }
        i += 1;
    }
    free
}
