//! A project: several papers that are read together, with one conversation and one set of notes over all of them.
//!
//! It is a reading without a PDF of its own. Its papers are ordinary papers of the library, and each can lie in several
//! projects. Their list stands where a paper keeps the papers beside it, so tabs, links and tools treat both alike. What is
//! different: every quote and box names its paper.
use crate::error::{Error, Result, refuse};
use crate::library::Library;
use crate::notes::Searched;
use crate::reading::{Info, Reading, Shelf};
use crate::store;
use std::path::{Path, PathBuf};

/// A folder that was opened as a project.
pub struct Opened {
    pub project: Reading,
    /// The files that could not be opened, each with the reason.
    pub problems: Vec<String>,
}

impl Library {
    /// Opens papers as one project. The project of this title that has one of the papers already gets the others too, so that
    /// a folder that has grown leads back to its notes. Another folder of the same name gets a project of its own.
    pub fn open_project(&self, title: &str, papers: &[&Reading]) -> Result<Reading> {
        let title = title.trim();
        if title.is_empty() {
            return refuse("A project needs a title");
        }
        if papers.is_empty() {
            return refuse("A project needs at least one paper");
        }
        let shelf = self.shelf(Shelf::Projects);
        store::make_folder(&shelf)?;
        let _lock = store::lock(&shelf)?;
        let shares_a_paper = |project: &Reading| {
            project.beside().is_ok_and(|held| papers.iter().any(|paper| held.contains(&paper.path())))
        };
        let mut projects = self.readings()?.into_iter().filter(|r| r.info.shelf == Shelf::Projects);
        let called = |p: &Reading| p.info.title == title || p.info.first_title.as_deref() == Some(title);
        if let Some(project) = projects.find(|p| called(p) && shares_a_paper(p)) {
            project.put_all_beside(papers)?;
            return Ok(project);
        }
        let dir = shelf.join(store::free_name(&store::slug(title), |name| shelf.join(name).exists()));
        store::make_folder(&dir)?;
        let project = Reading::new(&dir, Info::new(Shelf::Projects, title));
        // The library sees the project only when its papers are in it.
        if let Err(problem) = project.put_all_beside(papers) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(problem);
        }
        store::write_json(&dir.join("reading.json"), &project.info)?;
        Ok(project)
    }

    /// Opens every PDF of a folder as one project, also those in the folders inside it.
    pub fn open_folder(&self, folder: &Path, title: Option<&str>) -> Result<Opened> {
        let folder = folder.canonicalize().map_err(Error::file(folder))?;
        let mut files = Vec::new();
        pdfs_in(&folder, &mut files)?;
        files.sort_by_key(|file| file.to_string_lossy().to_lowercase());
        let (mut papers, mut problems) = (Vec::new(), Vec::new());
        for file in &files {
            match self.open_file(file, None) {
                Ok(paper) => papers.push(paper),
                Err(problem) => problems.push(problem.to_string()),
            }
        }
        if papers.is_empty() {
            problems.insert(0, format!("There is no PDF in {} that can be read", folder.display()));
            return refuse(problems.join("\n"));
        }
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let project = self.open_project(title.unwrap_or(&name), &papers.iter().collect::<Vec<_>>())?;
        Ok(Opened { project, problems })
    }
}

/// Hidden files are left out, and links to other folders are not followed: they could lead in a circle.
fn pdfs_in(folder: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(folder).map_err(Error::file(folder))?.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            pdfs_in(&path, found)?;
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) && path.is_file() {
            found.push(path);
        }
    }
    Ok(())
}

impl Reading {
    /// The papers that a project holds, in their order. One that is gone from the library is left out.
    pub fn papers(&self) -> Result<Vec<Self>> {
        if self.info.shelf != Shelf::Projects {
            return refuse("Only a project holds papers");
        }
        Ok(self.beside()?.iter().filter_map(|path| self.other(path).ok()).collect())
    }

    /// What to say when a place in a project does not name its paper.
    pub(crate) fn which_paper(&self) -> Result<String> {
        let papers: Vec<String> = self.papers()?.iter().map(Self::path).collect();
        Ok(format!("This project has no PDF of its own. Name one of its papers as \"paper\": {}", papers.join(", ")))
    }

    /// How often each word stands in the papers of a project, and in which of them.
    pub(crate) fn look_in_papers(&self, words: &[String]) -> Result<Vec<Searched>> {
        let papers = self.papers()?;
        let mut found = Vec::new();
        for term in words {
            let mut searched = Searched { term: term.clone(), count: 0, pages: Vec::new(), papers: Vec::new() };
            for paper in &papers {
                let (count, _) = paper.text()?.count(term);
                if count > 0 {
                    searched.count += count;
                    searched.papers.push(paper.path());
                }
            }
            found.push(searched);
        }
        Ok(found)
    }
}
