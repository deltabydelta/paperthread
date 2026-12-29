//! Crossref, the register of most papers and books, and doi.org for the works that Crossref does not have.
use super::matching::{fits, plain};
use super::net::{Service, escape};
use paperthread_core::cited::Found;
use paperthread_core::references::doi as printed_doi;
use paperthread_core::{Result, refuse};
use serde_json::Value;

const CROSSREF: Service = Service { address: "https://api.crossref.org", pause: 1100 };
const DOI: Service = Service { address: "https://doi.org", pause: 500 };

/// The work with this DOI, in the form of the register.
pub fn by_doi(doi: &str) -> Result<Option<Value>> {
    if let Some(answer) = CROSSREF.ask_json(&format!("/works/{}", escape(doi)))? {
        return Ok(Some(answer["message"].clone()));
    }
    DOI.ask_json(&format!("/{}", escape(doi)))
}

/// Works that fit some words, the best first.
pub fn search(words: &str, rows: usize) -> Result<Vec<Value>> {
    if words.trim().is_empty() {
        return refuse("Search for what?");
    }
    let words: String = words.chars().take(500).collect();
    let answer = CROSSREF.ask_json(&format!("/works?rows={rows}&query.bibliographic={}", escape(&words)))?;
    Ok(answer.and_then(|a| a["message"]["items"].as_array().cloned()).unwrap_or_default())
}

/// The work that an entry of a list of references names: by its DOI, or else by its words.
pub fn work_of(entry: &str) -> Result<Option<Value>> {
    if let Some(doi) = printed_doi(entry)
        && let Some(work) = by_doi(&doi)?.filter(|work| fits(work, entry))
    {
        return Ok(Some(work));
    }
    Ok(search(entry, 6)?.into_iter().find(|work| fits(work, entry)))
}

/// Crossref and doi.org write nearly the same form.
pub fn read(work: &Value) -> Found {
    let first = |v: &Value| v.as_str().or_else(|| v[0].as_str()).map(plain).unwrap_or_default();
    let names = work["author"].as_array().into_iter().flatten();
    let doi = work["DOI"].as_str().map(str::to_lowercase);
    let open = work["license"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|l| l["URL"].as_str().is_some_and(|u| u.contains("creativecommons.org")));
    let copies =
        work["link"].as_array().into_iter().flatten().filter(|l| open && l["content-type"] == "application/pdf");
    Found {
        title: first(&work["title"]),
        authors: names.filter_map(|a| a["family"].as_str().or(a["name"].as_str())).map(Into::into).collect(),
        year: year(work).and_then(|y| u16::try_from(y).ok()),
        place: first(&work["container-title"]),
        url: doi.as_ref().map(|d| format!("https://doi.org/{d}")).unwrap_or_default(),
        doi,
        summary: plain(work["abstract"].as_str().unwrap_or_default()),
        free: copies.filter_map(|l| l["URL"].as_str()).map(|u| u.replacen("http://", "https://", 1)).collect(),
    }
}

pub fn year(work: &Value) -> Option<u64> {
    work["issued"]["date-parts"][0][0].as_u64()
}

/// One line of text for a helper.
pub fn line(item: &Value) -> Option<String> {
    let title = item["title"][0].as_str()?;
    let authors: Vec<&str> =
        item["author"].as_array().into_iter().flatten().filter_map(|a| a["family"].as_str()).collect();
    let authors = match authors[..] {
        [] => "no author given".to_owned(),
        [one] => one.to_owned(),
        [one, two] => format!("{one} and {two}"),
        [first, ..] => format!("{first} and others"),
    };
    let year = item["issued"]["date-parts"][0][0].as_i64().map_or(String::new(), |y| format!(", {y}"));
    let place = item["container-title"][0].as_str().map_or(String::new(), |p| format!(", in {p}"));
    let kind = item["type"].as_str().unwrap_or("work").replace('-', " ");
    Some(format!("{title}. {authors}{year}{place} ({kind}). https://doi.org/{}", item["DOI"].as_str()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_work_is_read_and_its_text_is_plain() {
        let mut one = json!({"title": ["Flow at <i>Re</i> &lt; 10"], "author": [{"family": "Smith"}],
            "issued": {"date-parts": [[2019]]}, "DOI": "10.1/A"});
        one["abstract"] =
            json!("<jats:title>Abstract</jats:title><jats:p>We measured <jats:sub>it</jats:sub> .</jats:p>");
        one["link"] = json!([{"URL": "http://a.org/x.pdf", "content-type": "application/pdf"}]);
        let found = read(&one);
        assert_eq!((found.title.as_str(), found.summary.as_str()), ("Flow at Re < 10", "We measured it."));
        assert_eq!((found.url.as_str(), found.year), ("https://doi.org/10.1/a", Some(2019)));
        assert!(found.free.is_empty(), "a PDF without an open licence is not free");
        one["license"] = json!([{"URL": "http://creativecommons.org/licenses/by/4.0/"}]);
        assert_eq!(read(&one).free, ["https://a.org/x.pdf"]);
    }

    #[test]
    fn a_search_result_is_one_line() {
        let item = json!({"title": ["Linear Algebra Done Right"], "author": [{"family": "Axler"}],
            "issued": {"date-parts": [[2015]]}, "type": "book", "DOI": "10.1007/978-3-319-11080-6"});
        assert_eq!(
            line(&item).unwrap(),
            "Linear Algebra Done Right. Axler, 2015 (book). https://doi.org/10.1007/978-3-319-11080-6"
        );
        assert!(line(&json!({"DOI": "10.1/x"})).is_none());
    }
}
