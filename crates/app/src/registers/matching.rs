//! Whether two descriptions mean the same work.
use super::crossref;
use serde_json::Value;
use std::collections::HashSet;

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect()
}

/// Only its letters and digits, for texts that differ in spaces and signs.
pub fn letters(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Text without tags.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            c if !inside => out.push(c),
            _ => {}
        }
    }
    for (code, letter) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")] {
        out = out.replace(code, letter);
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let out = out.replace(" ,", ",").replace(" .", ".").replace(" )", ")").replace("( ", "(");
    out.strip_prefix("Abstract ").map(Into::into).unwrap_or(out)
}

/// Is this the work that the entry names? Its title stands there with its author or year. Lists without titles give
/// author, year, volume and page instead.
pub fn fits(work: &Value, entry: &str) -> bool {
    let there: HashSet<String> = words(entry).into_iter().collect();
    let printed = letters(entry);
    let stands = |s: &str| !letters(s).is_empty() && printed.contains(&letters(s));
    let title = plain(work["title"].as_str().or_else(|| work["title"][0].as_str()).unwrap_or_default());
    let author = work["author"][0]["family"].as_str().or(work["author"][0]["name"].as_str()).is_some_and(stands);
    let year = crossref::year(work).is_some_and(|y| (y - 1..=y + 1).any(|y| entry.contains(&y.to_string())));
    let long: Vec<String> = words(&title).into_iter().filter(|w| w.chars().count() > 3).collect();
    let known = long.iter().filter(|w| there.contains(*w) || (w.chars().count() > 6 && printed.contains(*w))).count();
    let titled = stands(&title) || (long.len() >= 3 && known * 5 >= long.len() * 4);
    if titled {
        return if long.len() >= 4 { author || year } else { author && year };
    }
    let page = work["page"].as_str().and_then(|p| p.split('-').next()).unwrap_or_default().to_lowercase();
    let volume = work["volume"].as_str().unwrap_or_default().to_lowercase();
    author && year && page.len() > 1 && there.contains(&page) && there.contains(&volume)
}

/// Most of the title's words must be there.
pub fn stands_in(title: &str, text: &str) -> bool {
    let there: HashSet<String> = words(text).into_iter().collect();
    let mut wanted = words(title);
    if wanted.iter().any(|w| w.chars().count() > 3) {
        wanted.retain(|w| w.chars().count() > 3);
    }
    let found = wanted.iter().filter(|w| there.contains(*w)).count();
    !wanted.is_empty() && found * 5 >= wanted.len() * 4
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn work(title: &str, author: &str, year: u16) -> Value {
        json!({"title": [title], "author": [{"family": author}], "issued": {"date-parts": [[year]]},
               "volume": "86", "page": "114-116", "DOI": "10.1/A", "container-title": ["Circulation Research"]})
    }

    #[test]
    fn an_entry_and_its_work_belong_together() {
        let smith = work("Flow in long and very narrow glass tubes", "Smith", 2019);
        assert!(fits(&smith, "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."));
        assert!(fits(&smith, "Smith A. Flow in long and very nar rowglass tubes. J Flow 2020;12:34"), "printed later");
        assert!(!fits(&smith, "B. Jones, Pressure in trees, J. Flow 13 (2020) 1."));
        assert!(!fits(&smith, "Lee C. Flow in long and very narrow glass tubes. A reply. J Flow 1987"));
    }

    #[test]
    fn a_short_title_needs_the_author_and_the_year() {
        let lung = work("The lung", "Weibel", 1984);
        assert!(fits(&lung, "Weibel ER. The lung. Harvard, 1984."));
        assert!(!fits(&lung, "Miller WS. The lung. Thomas, 1947."));
    }

    #[test]
    fn a_list_without_titles_is_matched_by_volume_and_page() {
        let spatial = work("Spatial hemodynamics", "Davies", 2000);
        assert!(fits(&spatial, "Davies, P. F. (2000) Circ. Res. 86, 114-116."));
        assert!(!fits(&spatial, "Davies, P. F. (2000) Circ. Res. 86, 220-226."));
    }

    #[test]
    fn a_title_is_recognised_and_another_one_is_not() {
        let page = "<title>Gilbert Strang: Introduction to Linear Algebra, 5th Edition</title>";
        assert!(stands_in("Introduction to Linear Algebra", page));
        assert!(!stands_in("Matrix Computations", page));
        assert!(!stands_in("", page));
    }
}
