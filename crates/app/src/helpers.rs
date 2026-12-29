//! Starts a helper when the reader needs one, notices when it ends, and stops all of them with the program.
use crate::local;
use paperthread_core::engine::Engine;
use paperthread_core::reading::Reading;
use paperthread_core::talk::State;
use paperthread_core::{Library, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// So many seconds a helper may need for its last work, or stay silent, before it is ended.
const LAST_WORK: u64 = 900;
/// The same while the reader is waiting for an answer.
const LAST_WORK_IN_A_HURRY: u64 = 300;

pub struct Helpers {
    library: PathBuf,
    program: PathBuf,
    running: Mutex<Vec<Running>>,
    /// Why the last helper of a reading did not work.
    trouble: Mutex<HashMap<String, String>>,
}

struct Running {
    reading: String,
    id: u32,
    child: Child,
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Helpers {
    pub fn new(library: PathBuf, program: PathBuf) -> Arc<Self> {
        Arc::new(Self { library, program, running: Mutex::default(), trouble: Mutex::default() })
    }

    /// Starts a helper unless one is there, or the engine is one that a chat starts by hand. When the last one is still
    /// finishing its work, the new one starts after it.
    pub fn begin(self: &Arc<Self>, reading: &Reading) -> Result<()> {
        let engine = Engine::of(&self.library)?;
        let path = reading.path();
        if self.is_running(&path) {
            return Ok(());
        }
        if !engine.starts_itself() || !reading.talk().begin(&engine.name, true)? {
            return Ok(());
        }
        held(&self.trouble).remove(&path);
        let start = || engine.start(&self.library, &self.program, reading);
        let child = match local::wake_for(&engine).and_then(|()| start()) {
            Ok(child) => child,
            Err(problem) => {
                reading.talk().lost()?;
                held(&self.trouble).insert(path, problem.to_string());
                return Err(problem);
            }
        };
        let id = child.id();
        held(&self.running).push(Running { reading: path.clone(), id, child });
        let helpers = Arc::clone(self);
        std::thread::spawn(move || helpers.watch(&path, id));
        Ok(())
    }

    /// Waits for the end of a helper and decides what comes next.
    fn watch(self: &Arc<Self>, path: &str, id: u32) {
        let mut looks = 0u32;
        let worked = loop {
            std::thread::sleep(Duration::from_millis(300));
            looks += 1;
            if looks.is_multiple_of(20) && self.is_stuck(path).unwrap_or(false) {
                held(&self.running).iter_mut().filter(|r| r.id == id).for_each(|r| drop(r.child.kill()));
            }
            let mut running = held(&self.running);
            let Some(at) = running.iter().position(|r| r.id == id) else { return };
            let ended = running[at].child.try_wait();
            if !matches!(ended, Ok(None)) {
                running.remove(at);
                break ended.ok().flatten().is_some_and(|status| status.success());
            }
        };
        if let Err(problem) = self.after(path, worked) {
            held(&self.trouble).insert(path.to_owned(), problem.to_string());
        }
    }

    fn is_stuck(&self, path: &str) -> Result<bool> {
        let talk = Library::new(&self.library).find(path)?.talk();
        let status = talk.status()?;
        Ok(match status.state {
            State::Done => status.seconds > LAST_WORK,
            State::None => status.seconds > if talk.is_pending()? { LAST_WORK_IN_A_HURRY } else { LAST_WORK },
            State::Starting | State::Waiting | State::Working => false,
        })
    }

    /// A helper has ended. Words that it never saw go to a new one. When it did not do its part, a new one would not
    /// either, so the reader is told.
    fn after(self: &Arc<Self>, path: &str, worked: bool) -> Result<()> {
        let reading = Library::new(&self.library).find(path)?;
        let talk = reading.talk();
        if talk.state()? == State::Done {
            return Ok(());
        }
        let in_order = worked && talk.is_in_order()?;
        talk.lost()?;
        if in_order {
            return if talk.is_pending()? { self.begin(&reading) } else { Ok(()) };
        }
        let log = std::fs::read_to_string(reading.dir.join("helper.log")).unwrap_or_default();
        let log = log.trim();
        let tail: String = log.chars().skip(log.chars().count().saturating_sub(400)).collect();
        let tail = if tail.is_empty() { "It ended without a message.".to_owned() } else { tail };
        held(&self.trouble).insert(path.to_owned(), tail);
        Ok(())
    }

    pub fn is_running(&self, path: &str) -> bool {
        held(&self.running).iter().any(|r| r.reading == path)
    }

    pub fn trouble(&self, path: &str) -> Option<String> {
        held(&self.trouble).get(path).cloned()
    }

    pub fn stop_all(&self) {
        for mut gone in held(&self.running).drain(..) {
            let _ = gone.child.kill();
            let _ = gone.child.wait();
            if let Ok(reading) = Library::new(&self.library).find(&gone.reading) {
                let _ = reading.talk().lost();
            }
        }
        local::stop();
    }
}
