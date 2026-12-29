//! The public registers of papers and books, and the copies of papers that anybody may read.
//!
//! To add a register: write a file that adds what it knows about a work to a [`Found`], and put its function into
//! [`REGISTERS`]. Nothing else has to change.
mod arxiv;
mod crossref;
mod europe_pmc;
mod matching;
mod net;
mod sources;

use paperthread_core::Result;
use paperthread_core::cited::Found;
use std::collections::HashSet;

pub use sources::confirm;

const MOST_PDF: u64 = 200_000_000;

/// Each adds abstracts and free copies, in this order. The first copy that opens is taken. A site that turns programs
/// away is left to the reader.
const REGISTERS: [fn(&mut Found) -> Result<()>; 4] = [arxiv::by_number, plos, europe_pmc::add, arxiv::by_title];

/// The work that an entry of a list of references names, or None when no register knows it.
pub fn look_up(entry: &str) -> Result<Option<Found>> {
    let preprint = arxiv::number_in(entry).map(|number| format!("10.48550/arXiv.{number}"));
    let mut work = crossref::work_of(entry)?;
    if let (None, Some(doi)) = (&work, &preprint) {
        work = crossref::by_doi(doi)?.filter(|work| matching::fits(work, entry));
    }
    let Some(work) = work else { return Ok(None) };
    let mut found = crossref::read(&work);
    if preprint.is_some() {
        // the entry names the preprint itself, whatever else the register found
        let mut named = Found { doi: preprint, ..Found::default() };
        arxiv::by_number(&mut named)?;
        found.free.extend(named.free);
    }
    complete(&mut found)?;
    Ok(Some(found))
}

/// Works that fit some words, for the reader to choose from.
pub fn search(words: &str) -> Result<Vec<Found>> {
    Ok(crossref::search(words, 8)?.iter().map(crossref::read).filter(|w| !w.title.is_empty()).collect())
}

/// The same as text for a helper.
pub fn search_as_text(words: &str) -> Result<String> {
    let lines: Vec<String> = crossref::search(words, 10)?.iter().filter_map(crossref::line).collect();
    Ok(if lines.is_empty() { "Nothing found.".into() } else { lines.join("\n") })
}

/// Adds what the registers know about a work: its abstract and its free copies.
pub fn complete(found: &mut Found) -> Result<()> {
    if found.doi.is_some() {
        REGISTERS.iter().try_for_each(|add| add(found))?;
    }
    let mut seen = HashSet::new();
    found.free.retain(|url| seen.insert(url.clone()));
    Ok(())
}

/// The papers of the Public Library of Science are free, and their address follows from the DOI.
fn plos(found: &mut Found) -> Result<()> {
    let doi = found.doi.as_ref().filter(|doi| doi.starts_with("10.1371/journal."));
    found.free.extend(doi.map(|doi| format!("https://journals.plos.org/plosone/article/file?id={doi}&type=printable")));
    Ok(())
}

/// The best address to open for a person: a free copy, or the page of the publisher.
pub fn page_of(found: &Found) -> Option<String> {
    let url = found.free.first().unwrap_or(&found.url);
    europe_pmc::article(url).or_else(|| Some(url.clone())).filter(|url| !url.is_empty())
}

/// A free copy, from the first address that hands one to a program.
pub fn free_pdf(found: &Found) -> Option<Vec<u8>> {
    found.free.iter().take(5).find_map(|url| {
        let bytes = arxiv::file(url, MOST_PDF)
            .unwrap_or_else(|| net::get(url, "application/pdf, */*;q=0.5", MOST_PDF, 120).ok())?;
        is_pdf(&bytes).then_some(bytes)
    })
}

pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes.get(..1024).unwrap_or(bytes).windows(5).any(|w| w == b"%PDF-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_goes_to_the_page_of_an_article_where_there_is_one() {
        let at = |free: &[&str]| {
            let free = free.iter().map(|&url| url.to_owned()).collect();
            page_of(&Found { free, url: "https://doi.org/10.1/x".into(), ..Found::default() })
        };
        assert_eq!(at(&[]).as_deref(), Some("https://doi.org/10.1/x"));
        assert_eq!(at(&["https://arxiv.org/pdf/1"]).as_deref(), Some("https://arxiv.org/pdf/1"));
        let article = Some("https://pmc.ncbi.nlm.nih.gov/articles/PMC6214740/".to_owned());
        assert_eq!(at(&["https://europepmc.org/articles/pmc6214740?pdf=render"]), article);
        assert_eq!(page_of(&Found::default()), None);
    }
}
