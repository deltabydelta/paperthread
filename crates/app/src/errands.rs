//! Gets the references of a paper, a few at a time, while the reader goes on reading.
use crate::registers;
use paperthread_core::cited::Status;
use paperthread_core::reading::Reading;
use paperthread_core::{Library, Result};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default, Clone, Serialize)]
pub struct Progress {
    pub total: usize,
    pub done: usize,
    /// PDFs that came into the library.
    pub got: usize,
    /// The entries that are being looked for. None: everything is done.
    pub now: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<String>,
}

#[derive(Default)]
struct Errand {
    waiting: VecDeque<String>,
    progress: Progress,
}

/// So many entries at once: most of the time goes into waiting for one register or another.
const AT_ONCE: usize = 3;

pub struct Errands {
    library: PathBuf,
    errands: Mutex<HashMap<String, Errand>>,
}

impl Errands {
    pub fn new(library: PathBuf) -> Arc<Self> {
        Arc::new(Self { library, errands: Mutex::default() })
    }

    fn held(&self) -> MutexGuard<'_, HashMap<String, Errand>> {
        self.errands.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn progress(&self, path: &str) -> Option<Progress> {
        self.held().get(path).map(|e| e.progress.clone())
    }

    /// Gets every reference that is not in the library yet.
    pub fn get_all(self: &Arc<Self>, reading: &Reading) -> Result<()> {
        let view = Library::new(&self.library).references(reading)?;
        let missing = view.entries.into_iter().filter(|e| e.status != Status::Here).map(|e| e.text);
        self.add(&reading.path(), missing.collect(), false);
        Ok(())
    }

    /// Gets one reference, before all others that wait.
    pub fn get(self: &Arc<Self>, reading: &Reading, entry: &str) {
        self.add(&reading.path(), vec![entry.to_owned()], true);
    }

    pub fn stop(&self, path: &str) {
        if let Some(errand) = self.held().get_mut(path) {
            errand.progress.total -= errand.waiting.len();
            errand.waiting.clear();
        }
    }

    fn add(self: &Arc<Self>, path: &str, entries: Vec<String>, first: bool) {
        let mut errands = self.held();
        let errand = errands.entry(path.to_owned()).or_default();
        if errand.progress.now.is_empty() {
            *errand = Errand::default();
        }
        for entry in entries {
            if let Some(at) = errand.waiting.iter().position(|w| *w == entry) {
                errand.waiting.remove(at);
                errand.progress.total -= 1;
            }
            errand.progress.total += 1;
            if first { errand.waiting.push_front(entry) } else { errand.waiting.push_back(entry) }
        }
        while errand.progress.now.len() < AT_ONCE
            && let Some(entry) = errand.waiting.pop_front()
        {
            errand.progress.now.push(entry.clone());
            let (errands, path) = (Arc::clone(self), path.to_owned());
            std::thread::spawn(move || errands.work(&path, entry));
        }
    }

    fn work(&self, path: &str, first: String) {
        let mut entry = first;
        loop {
            let library = Library::new(&self.library);
            let got = library.find(path).and_then(|reading| fetch(&library, &reading, &entry));
            let mut errands = self.held();
            let Some(errand) = errands.get_mut(path) else { return };
            errand.progress.done += 1;
            match got {
                Ok(got) => errand.progress.got += usize::from(got),
                Err(problem) => {
                    errand.progress.trouble = Some(problem.to_string());
                    errand.waiting.clear();
                }
            }
            errand.progress.now.retain(|e| *e != entry);
            let Some(next) = errand.waiting.pop_front() else { return };
            errand.progress.now.push(next.clone());
            entry = next;
        }
    }
}

/// Looks one entry up and fetches it. True: its PDF came into the library.
pub fn fetch(library: &Library, reading: &Reading, entry: &str) -> Result<bool> {
    let found = if let Some(found) = reading.found(entry)? {
        found
    } else {
        let found = registers::look_up(entry)?;
        reading.keep_found(entry, found.clone())?;
        let Some(found) = found else { return Ok(false) };
        // now that its title and DOI are known, the library may turn out to have it
        if library.references(reading)?.entries.iter().any(|e| e.text == entry && e.status == Status::Here) {
            return Ok(false);
        }
        found
    };
    let Some(pdf) = registers::free_pdf(&found) else { return Ok(false) };
    Ok(library.bring_in(&pdf, "paper.pdf", reading, Some(entry)).is_ok()) // a scan without text cannot be read here
}
