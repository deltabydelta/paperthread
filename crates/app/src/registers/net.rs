//! How the public registers are asked: politely, one question at a time for each, and with limits on what comes back.
use paperthread_core::{Result, refuse};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

const MOST_ANSWER: u64 = 8_000_000;
const NO_ANSWER: &str = "The public registers did not answer. Is there a connection to the internet?";

/// A server and the pause in milliseconds that it wants between two questions.
#[derive(Debug, Clone, Copy)]
pub struct Service {
    pub address: &'static str,
    pub pause: u64,
}

impl Service {
    /// The whole address of a path. Tests put all services into one small server.
    pub fn at(self, path: &str) -> String {
        #[cfg(debug_assertions)]
        if let Ok(stand_in) = std::env::var("PAPERTHREAD_REGISTERS") {
            return format!("{stand_in}/{}{path}", self.address.trim_start_matches("https://"));
        }
        format!("{}{path}", self.address)
    }

    /// Each service answers one question at a time. Others can be asked meanwhile.
    fn in_turn<T>(self, question: impl FnOnce() -> T) -> T {
        type Turns = Mutex<HashMap<&'static str, Arc<Mutex<Option<Instant>>>>>;
        static TURNS: LazyLock<Turns> = LazyLock::new(Mutex::default);
        let turn = Arc::clone(TURNS.lock().unwrap_or_else(PoisonError::into_inner).entry(self.address).or_default());
        let mut last = turn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = *last
            && self.at("") == self.address
        {
            std::thread::sleep(Duration::from_millis(self.pause).saturating_sub(last.elapsed()));
        }
        *last = Some(Instant::now());
        question()
    }

    /// The answer, or None when the service does not know what was asked for. No answer at all is an error, so that a
    /// missing connection is never taken for a missing paper.
    pub fn ask(self, path: &str, accept: &str) -> Result<Option<Vec<u8>>> {
        for again in [2, 5, 0] {
            match self.in_turn(|| get(&self.at(path), accept, MOST_ANSWER, 40)) {
                Ok(bytes) => return Ok(Some(bytes)),
                Err(ureq::Error::StatusCode(429 | 500..)) if again > 0 => {
                    std::thread::sleep(Duration::from_secs(again));
                }
                Err(ureq::Error::StatusCode(429 | 500..)) => return refuse(NO_ANSWER),
                Err(ureq::Error::StatusCode(_)) => return Ok(None),
                Err(_) => return refuse(NO_ANSWER),
            }
        }
        Ok(None)
    }

    pub fn ask_json(self, path: &str) -> Result<Option<Value>> {
        let accept = "application/vnd.citationstyles.csl+json, application/json";
        Ok(self.ask(path, accept)?.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    /// A file from this service, in its turn.
    pub fn file(self, path: &str, most: u64) -> Option<Vec<u8>> {
        self.in_turn(|| get(&self.at(path), "*/*", most, 120)).ok()
    }
}

/// Fetches one address.
pub fn get(url: &str, accept: &str, most: u64, seconds: u64) -> std::result::Result<Vec<u8>, ureq::Error> {
    let mut answer = ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .header("user-agent", concat!("paperthread/", env!("CARGO_PKG_VERSION")))
        .header("accept", accept)
        .call()?;
    answer.body_mut().with_config().limit(most).read_to_vec()
}

/// Text as a part of an address.
pub fn escape(text: &str) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"-._~/".contains(b);
    text.bytes().map(|b| if plain(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
