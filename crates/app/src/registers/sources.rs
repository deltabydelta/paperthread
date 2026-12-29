//! Opens the address of a book or paper that a helper named, and looks whether its title really stands there.
use super::matching::stands_in;
use super::{crossref, net};
use std::net::IpAddr;

const MOST_BYTES: u64 = 4_000_000;

pub fn confirm(url: &str, title: &str) -> bool {
    // publishers often turn programs away; the public register of papers answers
    if let Some(work) = doi(url).and_then(|doi| crossref::by_doi(doi).ok().flatten()) {
        return stands_in(title, &crossref::read(&work).title);
    }
    is_public(url)
        && net::get(url, "*/*", MOST_BYTES, 20).is_ok_and(|text| stands_in(title, &String::from_utf8_lossy(&text)))
}

fn doi(url: &str) -> Option<&str> {
    let start = url.find("/10.")? + 1;
    let doi = url[start..].split(['?', '#']).next()?;
    let (prefix, rest) = doi.split_once('/')?;
    let number = &prefix[3..];
    (number.len() >= 4 && number.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty()).then_some(doi)
}

/// A helper names the address, so it must not lead to this computer or its network.
fn is_public(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = if let Some(v6) = host.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or_default()
    };
    match host.parse::<IpAddr>() {
        Ok(_) => false, // books and papers have names
        Err(_) => host.contains('.') && !host.ends_with(".local") && !host.ends_with(".localhost"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doi_is_read_from_an_address() {
        assert_eq!(doi("https://doi.org/10.1002/pul2.70176?x=1"), Some("10.1002/pul2.70176"));
        assert_eq!(doi("https://site.org/v/10.5/notes"), None);
        assert_eq!(doi("https://site.org/book"), None);
    }

    #[test]
    fn only_public_names_are_opened() {
        assert!(is_public("https://math.mit.edu/~gs/"));
        for inside in
            ["http://127.0.0.1:80/", "http://localhost/", "http://[::1]/", "http://10.0.0.1/x", "http://printer.local/"]
        {
            assert!(!is_public(inside), "{inside}");
        }
        assert!(!is_public("http://user@127.0.0.1/"));
    }
}
