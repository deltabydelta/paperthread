//! The dictionary: what a word or a fixed phrase means, in English and Chinese, without a model and without the internet.
//!
//! `tools/pack_dictionary.py` makes the file and describes its form. Only the blocks that a word needs are read.
use crate::{Error, Result, refuse};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;
use zip::ZipArchive;

/// More words than this are more than a sentence, and the rest is left out.
const MOST_WORDS: usize = 80;
const MOST_ENTRIES: usize = 20;
const LONGEST_PHRASE: usize = 6;
/// Up to this many words, all but the very smallest are explained. In a longer text only the harder ones are.
const FEW_WORDS: usize = 4;
/// Ranks among the words of ordinary English: 1 is "the".
const SMALLEST: u32 = 150;
const EASY: u32 = 3000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub word: String,
    pub sound: String,
    pub meanings: Vec<Meaning>,
    #[serde(default)]
    pub chinese: Vec<String>,
    /// The English is from an older dictionary, because WordNet does not have the word.
    #[serde(default)]
    pub older: bool,
    /// 0 when it is not among the common words.
    #[serde(default, skip_serializing)]
    rank: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "(String, String, String)")]
pub struct Meaning {
    /// Such as "noun".
    pub kind: String,
    pub text: String,
    pub example: String,
}

impl From<(String, String, String)> for Meaning {
    fn from((kind, text, example): (String, String, String)) -> Self {
        Self { kind, text, example }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Found {
    pub entries: Vec<Entry>,
    /// Words that the dictionary does not have.
    pub missing: Vec<String>,
}

pub struct Dictionary {
    file: ZipArchive<BufReader<File>>,
    /// The first key of every block.
    index: Vec<String>,
}

impl Dictionary {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(Error::file(path))?;
        let file = ZipArchive::new(BufReader::new(file)).or_else(damaged)?;
        let mut dictionary = Self { file, index: Vec::new() };
        dictionary.index = dictionary.part("index")?.lines().map(str::to_owned).collect();
        Ok(dictionary)
    }

    /// Explains a word or a phrase as a whole, or else the words in it.
    pub fn look_up(&mut self, text: &str) -> Result<Found> {
        let mut words: Vec<String> = text.split_whitespace().take(MOST_WORDS).filter_map(bare).collect();
        let whole = if words.len() <= LONGEST_PHRASE { self.meaning_of(&words)? } else { Vec::new() };
        if !whole.is_empty() {
            return Ok(Found { entries: whole, missing: Vec::new() });
        }
        let easy = if words.len() <= FEW_WORDS { SMALLEST } else { EASY };
        let mut found = Found::default();
        let mut at = 0;
        while at < words.len() && found.entries.len() < MOST_ENTRIES {
            let (count, entries) = self.longest(&words[at..])?;
            if entries.is_empty() {
                let parts: Vec<String> = words[at].split('-').filter_map(bare).collect();
                if parts.len() > 1 {
                    words.splice(at..=at, parts);
                    continue;
                }
                add(&mut found.missing, words[at].clone());
            }
            // a word is as easy as the easiest of its forms: "found" is easy, although "found a town" is not
            let is_easy = entries.iter().any(|e| (1..=easy).contains(&e.rank));
            for entry in entries.into_iter().filter(|_| !is_easy) {
                add(&mut found.entries, entry);
            }
            at += count;
        }
        Ok(found)
    }

    /// Every entry with its key.
    pub fn each(&mut self, mut see: impl FnMut(&str, &Entry)) -> Result<()> {
        for block in 0..self.index.len() {
            for line in self.part(&block.to_string())?.lines() {
                if let Some((key, entry)) = line.split_once('\t').filter(|(_, e)| !e.starts_with('>')) {
                    see(key, &read(entry)?);
                }
            }
        }
        Ok(())
    }

    /// The longest phrase that begins here, and how many words it has.
    fn longest(&mut self, words: &[String]) -> Result<(usize, Vec<Entry>)> {
        for count in (2..=words.len().min(LONGEST_PHRASE)).rev() {
            // "in the" has an entry as well, but it is no phrase that anybody looks up
            if is_small(&words[0]) || is_small(&words[count - 1]) {
                continue;
            }
            let entries = self.entries(&words[..count].join(" "))?;
            if !entries.is_empty() {
                return Ok((count, entries));
            }
        }
        Ok((1, self.meaning_of(&words[..1])?))
    }

    fn meaning_of(&mut self, words: &[String]) -> Result<Vec<Entry>> {
        let Some((last, before)) = words.split_last() else { return Ok(Vec::new()) };
        let whole = words.join(" ");
        let forms = shorter(last).into_iter().map(|form| [before, &[form]].concat().join(" "));
        let ways = [whole.clone(), whole.replace('-', " "), whole.replace('-', ""), whole.replace(' ', "-")];
        for way in ways.into_iter().chain(forms) {
            let mut entries = self.entries(&way)?;
            if !entries.is_empty() {
                entries.dedup();
                return Ok(entries);
            }
        }
        Ok(Vec::new())
    }

    /// The entries of a word, and then those of the words that it is a form of.
    fn entries(&mut self, word: &str) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for line in self.lines(&key_of(word))? {
            let Some(bases) = line.strip_prefix('>') else {
                entries.push(read(&line)?);
                continue;
            };
            for base in bases.split('|') {
                for line in self.lines(base)?.iter().filter(|line| !line.starts_with('>')) {
                    entries.push(read(line)?);
                }
            }
        }
        // Polish and polish have the same key
        if entries.iter().any(|e| e.word == word) {
            entries.sort_by_key(|e| e.word != word);
        }
        Ok(entries)
    }

    fn lines(&mut self, key: &str) -> Result<Vec<String>> {
        let Some(block) = self.index.partition_point(|first| first.as_str() <= key).checked_sub(1) else {
            return Ok(Vec::new());
        };
        let text = self.part(&block.to_string())?;
        Ok(text
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .filter(|(k, _)| *k == key)
            .map(|(_, e)| e.to_owned())
            .collect())
    }

    fn part(&mut self, name: &str) -> Result<String> {
        let mut text = String::new();
        self.file.by_name(name).or_else(damaged)?.read_to_string(&mut text).or_else(damaged)?;
        Ok(text)
    }
}

fn read(entry: &str) -> Result<Entry> {
    serde_json::from_str(entry).or_else(damaged)
}

fn damaged<T>(problem: impl std::fmt::Display) -> Result<T> {
    refuse(format!("The dictionary is damaged: {problem}"))
}

fn add<T: PartialEq>(all: &mut Vec<T>, one: T) {
    if !all.contains(&one) {
        all.push(one);
    }
}

/// One spelling for all ways to write a word. The packer follows the same rule.
pub fn key_of(word: &str) -> String {
    let plain: String = word
        .nfkd()
        .filter(|&c| !matches!(get_general_category(c), GeneralCategory::NonspacingMark | GeneralCategory::Format))
        .collect::<String>()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            '\u{2018}' | '\u{2019}' => '\'',
            _ => c,
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The word without the signs around it. A number is no word.
fn bare(word: &str) -> Option<String> {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let word = word.strip_suffix("'s").or_else(|| word.strip_suffix("\u{2019}s")).unwrap_or(word);
    word.chars().any(char::is_alphabetic).then(|| word.to_owned())
}

fn is_small(word: &str) -> bool {
    const SMALL: [&str; 34] = [
        "a", "an", "the", "of", "in", "on", "at", "to", "for", "from", "by", "with", "and", "or", "but", "is", "are",
        "was", "were", "be", "been", "that", "this", "these", "those", "which", "it", "its", "we", "our", "they",
        "their", "as", "not",
    ];
    SMALL.contains(&key_of(word).as_str())
}

/// What a word may be a regular form of, for words that have no entry for it: "stenting" gives "stent" and "stente".
fn shorter(word: &str) -> Vec<String> {
    const ENDS: [(&str, &str); 8] =
        [("ies", "y"), ("es", ""), ("s", ""), ("ied", "y"), ("ed", ""), ("ed", "e"), ("ing", ""), ("ing", "e")];
    let word = key_of(word);
    let stems = ENDS.iter().filter_map(|(end, instead)| Some(format!("{}{instead}", word.strip_suffix(end)?)));
    stems.filter(|stem| stem.chars().count() > 2).collect()
}
