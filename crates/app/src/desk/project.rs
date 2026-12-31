//! What a helper can do with the papers of a project.
use super::{Desk, counted};
use paperthread_core::text::list;
use paperthread_core::{Result, refuse};

/// So many words of its beginning tell what a paper is, when its title is only the name of a file.
const FIRST_WORDS: usize = 40;

impl Desk {
    /// Every paper of the project with its address, its title and its first words.
    pub fn papers(&self) -> Result<String> {
        let pinned = self.library.references(&self.reading)?.pinned;
        let place = |path: &str| match pinned.iter().position(|p| p.as_deref() == Some(path)) {
            Some(0) => "  (their main source)",
            Some(1) => "  (their second paper)",
            Some(_) => "  (their third paper)",
            None => "",
        };
        let line = |paper: &paperthread_core::Reading| match paper.text() {
            Ok(text) => {
                let first: Vec<&str> = text.words.iter().take(FIRST_WORDS).map(|w| w.text.as_str()).collect();
                let pages = counted(text.pages.len(), "page");
                let place = place(&paper.path());
                format!("{}  \"{}\"  {pages}{place}\n   {}", paper.path(), paper.info.title, first.join(" "))
            }
            Err(problem) => format!("{}  \"{}\"  cannot be read: {problem}", paper.path(), paper.info.title),
        };
        Ok(self.reading.papers()?.iter().map(line).collect::<Vec<_>>().join("\n"))
    }

    /// In which papers of the project each of the words stands, and on which pages.
    pub fn look(&self, words: &[String]) -> Result<String> {
        if words.iter().all(|w| w.trim().is_empty()) {
            return refuse("Say which words to look for");
        }
        let papers = self.reading.papers()?;
        let mut out = Vec::new();
        for word in words {
            let mut places = Vec::new();
            for paper in &papers {
                let (count, pages) = paper.text()?.count(word);
                if count > 0 {
                    places.push(format!("{count} in {} (page {})", paper.path(), list(&pages)));
                }
            }
            let none = || format!("in none of the {}", counted(papers.len(), "paper"));
            out.push(format!("\"{word}\": {}", if places.is_empty() { none() } else { places.join("; ") }));
        }
        Ok(out.join("\n"))
    }
}
