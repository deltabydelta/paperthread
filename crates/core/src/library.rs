//! The one folder that holds every paper, topic and idea, whichever project they were opened from.
use crate::convert::{self, Kind};
use crate::error::{Error, Result, refuse};
use crate::ideas::Ideas;
use crate::reading::{CACHE_VERSION, Cache, Info, Original, PdfInfo, Reading, Shelf, first_doi};
use crate::text::PaperText;
use crate::{pdf, store};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Library {
    pub root: PathBuf,
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// PAPERTHREAD_LIBRARY, or the folder "knowledge" in the home folder.
    pub fn default_root() -> PathBuf {
        std::env::var_os("PAPERTHREAD_LIBRARY")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("knowledge"))
    }

    pub fn ideas(&self) -> Ideas {
        Ideas::new(&self.root)
    }

    fn shelf(&self, shelf: Shelf) -> PathBuf {
        self.root.join(shelf.folder())
    }

    /// Every paper and topic, the newest first.
    pub fn readings(&self) -> Result<Vec<Reading>> {
        let mut found = Vec::new();
        for shelf in [Shelf::Papers, Shelf::Topics] {
            let Ok(folder) = std::fs::read_dir(self.shelf(shelf)) else { continue };
            for dir in folder.flatten().map(|e| e.path()).filter(|p| p.join("reading.json").is_file()) {
                found.push(Reading::load(&dir)?);
            }
        }
        found.sort_by(|a, b| b.info.opened.cmp(&a.info.opened).then_with(|| a.dir.cmp(&b.dir)));
        Ok(found)
    }

    /// A reading by its address (papers/smith-2020) or by its name alone.
    pub fn find(&self, name: &str) -> Result<Reading> {
        let (shelves, name) = match name.trim_matches('/').split_once('/') {
            Some(("papers", rest)) => (vec![Shelf::Papers], rest),
            Some(("topics", rest)) => (vec![Shelf::Topics], rest),
            Some(_) => (vec![], name),
            None => (vec![Shelf::Papers, Shelf::Topics], name),
        };
        if store::is_slug(name) {
            for dir in shelves.into_iter().map(|s| self.shelf(s).join(name)) {
                if dir.join("reading.json").is_file() {
                    return Reading::load(&dir);
                }
            }
        }
        refuse(format!("There is no paper or topic {name} in {}", self.root.display()))
    }

    pub fn open_file(&self, file: &Path, title: Option<&str>) -> Result<Reading> {
        let bytes = std::fs::read(file).map_err(Error::file(file))?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        self.open_document(&bytes, &name, title)
    }

    /// Opens a paper: a PDF, or a file that is turned into one. The library keeps its own copy; the same file from
    /// another place is the same paper.
    pub fn open_document(&self, bytes: &[u8], file: &str, title: Option<&str>) -> Result<Reading> {
        self.add(bytes, file, title, None)
    }

    pub(crate) fn add(
        &self,
        bytes: &[u8],
        file: &str,
        title: Option<&str>,
        came_with: Option<&str>,
    ) -> Result<Reading> {
        let kind = Kind::of(bytes, file)?;
        let title = title.map(str::trim).filter(|t| !t.is_empty());
        let shelf = self.shelf(Shelf::Papers);
        store::make_folder(&shelf)?;
        let _lock = store::lock(&shelf)?;
        let sha256 = store::sha256(bytes);
        let known = self.readings()?.into_iter().find(|r| {
            r.info.pdf.as_ref().is_some_and(|p| p.sha256 == sha256)
                || r.info.original.as_ref().is_some_and(|o| o.sha256 == sha256)
        });
        if let Some(mut reading) = known {
            if let Some(title) = title.filter(|t| *t != reading.info.title) {
                reading.info.title = title.to_owned();
                store::write_json(&reading.dir.join("reading.json"), &reading.info)?;
            }
            return Ok(reading);
        }
        let title = title.unwrap_or_else(|| convert::stem(file)).to_owned();
        let name = store::free_name(&store::slug(&title), |n| shelf.join(n).exists());
        // The folder gets its name only when everything is in it.
        let fresh = shelf.join(format!(".opening-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fresh);
        let made = fill(&fresh, kind, bytes, sha256, title, file, came_with);
        if let Err(problem) = made {
            let _ = std::fs::remove_dir_all(&fresh);
            return Err(problem);
        }
        let dir = shelf.join(name);
        std::fs::rename(&fresh, &dir).map_err(Error::file(&dir))?;
        Reading::load(&dir)
    }

    /// Opens a topic without a paper, or returns the one with this title.
    pub fn open_topic(&self, title: &str) -> Result<Reading> {
        let title = title.trim();
        if title.is_empty() {
            return refuse("A topic needs a title");
        }
        let shelf = self.shelf(Shelf::Topics);
        store::make_folder(&shelf)?;
        let _lock = store::lock(&shelf)?;
        let dir = shelf.join(store::slug(title));
        if !dir.join("reading.json").is_file() {
            store::make_folder(&dir)?;
            let info = Info {
                shelf: Shelf::Topics,
                title: title.to_owned(),
                opened: store::now(),
                pdf: None,
                original: None,
                doi: None,
                came_with: None,
            };
            store::write_json(&dir.join("reading.json"), &info)?;
        }
        Reading::load(&dir)
    }
}

fn fill(
    dir: &Path,
    kind: Kind,
    bytes: &[u8],
    sha256: String,
    title: String,
    file: &str,
    came_with: Option<&str>,
) -> Result<()> {
    store::make_folder(dir)?;
    let copy = dir.join("paper.pdf");
    let (pdf_sha256, original) = if kind == Kind::Pdf {
        store::write(&copy, bytes)?;
        (sha256, None)
    } else {
        let (pdf, name) = (kind.to_pdf(bytes, file)?, format!("original.{}", kind.extension(file)));
        store::write(&copy, &pdf)?;
        store::write(&dir.join(&name), bytes)?;
        (store::sha256(&pdf), Some(Original { file: name, sha256 }))
    };
    let words = pdf::read_words(&copy)?;
    if words.words.len() < 5 {
        return refuse(match original {
            None => format!(
                "{file} has no readable text. It is probably a scan and needs text recognition (OCR) before statements \
                 can be linked to it."
            ),
            Some(_) => format!("{file} has less than five words"),
        });
    }
    let pdf = Some(PdfInfo { sha256: pdf_sha256.clone(), pages: words.pages.len(), file: file.to_owned() });
    let cache = Cache { version: CACHE_VERSION, sha256: pdf_sha256, words };
    store::write_json(&dir.join("words.json"), &cache)?;
    let doi = Some(first_doi(&PaperText::new(cache.words)));
    let came_with = came_with.map(Into::into);
    let info = Info { shelf: Shelf::Papers, title, opened: store::now(), pdf, original, doi, came_with };
    store::write_json(&dir.join("reading.json"), &info)
}
