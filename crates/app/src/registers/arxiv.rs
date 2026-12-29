//! arXiv, whose preprints everybody may read and programs may fetch.
use super::matching::{letters, plain};
use super::net::{Service, escape};
use paperthread_core::Result;
use paperthread_core::cited::Found;

const SEARCH: Service = Service { address: "https://export.arxiv.org", pause: 3100 };
const FILES: Service = Service { address: "https://arxiv.org", pause: 3100 };
const FIRST_YEAR: u16 = 1991;

fn pdf(number: &str) -> String {
    format!("{}/pdf/{number}", FILES.address)
}

/// The PDF of a preprint whose number is known.
pub fn by_number(found: &mut Found) -> Result<()> {
    let number = found.doi.as_deref().and_then(|doi| doi.to_lowercase().strip_prefix("10.48550/arxiv.").map(pdf));
    found.free.extend(number);
    Ok(())
}

/// A preprint with the same title and author, for a work that has no other free copy.
pub fn by_title(found: &mut Found) -> Result<()> {
    if !found.free.is_empty() || found.year.is_some_and(|y| y < FIRST_YEAR) {
        return Ok(());
    }
    let title: String = found.title.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let path = format!("/api/query?max_results=3&search_query={}", escape(&format!("ti:\"{}\"", title.trim())));
    let Some(bytes) = SEARCH.ask(&path, "*/*")? else { return Ok(()) };
    let text = String::from_utf8_lossy(&bytes);
    let part = |entry: &str, tag: &str| -> Option<String> {
        Some(plain(entry.split_once(&format!("<{tag}>"))?.1.split_once(&format!("</{tag}>"))?.0))
    };
    let author = found.authors.first().map(|a| letters(a)).unwrap_or_default();
    let same = text.split("<entry>").skip(1).find(|entry| {
        part(entry, "title").is_some_and(|t| letters(&t) == letters(&found.title)) && letters(entry).contains(&author)
    });
    let number = same.and_then(|entry| part(entry, "id")?.rsplit_once("/abs/").map(|(_, n)| pdf(n)));
    found.free.extend(number);
    Ok(())
}

/// A PDF from here, with the pause that arXiv asks for. None: the address belongs to somebody else.
pub fn file(url: &str, most: u64) -> Option<Option<Vec<u8>>> {
    url.strip_prefix(FILES.address).map(|path| FILES.file(path, most))
}

/// The number of a preprint in an entry, such as 1708.02002.
pub fn number_in(entry: &str) -> Option<String> {
    let lower = entry.to_lowercase();
    let after = &lower[lower.find("arxiv")? + 5..];
    let number = after.trim_start_matches(|c: char| !c.is_ascii_digit());
    let number: String = number.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let (month, rest) = number.trim_end_matches('.').split_once('.')?;
    (after.len() - after.trim_start_matches(|c: char| !c.is_ascii_digit()).len() < 20
        && month.len() == 4
        && (4..=5).contains(&rest.len()))
    .then(|| format!("{month}.{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preprint_number_is_found() {
        assert_eq!(
            number_in("Lin T. Focal loss. arXiv preprint arXiv:1708.02002, 2017").as_deref(),
            Some("1708.02002")
        );
        assert_eq!(number_in("Lin T. Focal loss. arXiv. 2017 Aug"), None);
        assert_eq!(number_in("Lin T. Focal loss, 2017"), None);
    }
}
