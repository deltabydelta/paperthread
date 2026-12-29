//! The models that run on this computer itself, through Ollama (<https://ollama.com>). They need no internet, and the
//! paper stays here. The reader brings their own: this program finds what is there, and starts Ollama when the reader
//! wants one of its models and it does not run.
use paperthread_core::engine::{Engine, find_program};
use paperthread_core::{Error, Result, refuse};
use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Somebody who is there on this computer answers at once.
const PATIENCE: Duration = Duration::from_millis(500);
/// So many tokens a model must hold: our guide, a paper and the talk. On most computers Ollama's own choice is 4,000,
/// and it forgets the rest without a word.
const MEMORY: &str = "32768";

/// The Ollama that this program has started, which ends with it.
static STARTED: Mutex<Option<Child>> = Mutex::new(None);

fn started() -> MutexGuard<'static, Option<Child>> {
    STARTED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the pages show.
#[derive(Debug, Serialize)]
pub struct Found {
    pub local: Vec<Local>,
    /// Ollama is installed and does not run.
    pub asleep: bool,
}

#[derive(Debug, Serialize)]
pub struct Local {
    pub name: String,
    /// Where it is asked, in the form of OpenAI.
    pub url: String,
    /// It is the one that helps now.
    pub chosen: bool,
}

#[derive(Deserialize)]
struct Answer {
    models: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    name: String,
    #[serde(default)]
    capabilities: Vec<String>,
}

/// The models that can use tools, without which no model can help here.
pub fn look(now: &Engine) -> Found {
    let (url, own) = (service(), chosen(now));
    let local = |name: String| Local { chosen: own == Some(&name), url: url.clone(), name };
    match ask() {
        Some(answer) => {
            let able = answer.models.into_iter().filter(|m| m.capabilities.iter().any(|c| c == "tools"));
            Found { local: able.map(|m| local(m.name)).collect(), asleep: false }
        }
        None => Found {
            local: own.map(|name| local(name.to_owned())).into_iter().collect(),
            asleep: find_program("ollama").is_some(),
        },
    }
}

/// Starts Ollama unless it runs.
pub fn wake() -> Result<()> {
    if ask().is_some() {
        return Ok(());
    }
    let Some(program) = find_program("ollama") else { return refuse("Ollama is not installed on this computer") };
    let mut command = Command::new(&program);
    command.arg("serve").env("OLLAMA_CONTEXT_LENGTH", MEMORY);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    stop();
    *started() = Some(command.spawn().map_err(Error::file(&program))?);
    for _ in 0..75 {
        std::thread::sleep(Duration::from_millis(200));
        if ask().is_some() {
            return Ok(());
        }
    }
    stop();
    refuse("Ollama did not start")
}

/// Makes sure that the helper's model can be asked, when it is one of this computer.
pub fn wake_for(engine: &Engine) -> Result<()> {
    if chosen(engine).is_some() { wake() } else { Ok(()) }
}

/// Ends the Ollama that this program has started, and no other.
pub fn stop() {
    if let Some(mut child) = started().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn ask() -> Option<Answer> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(PATIENCE)).build().into();
    agent.get(format!("{}/api/tags", base())).call().ok()?.body_mut().read_json().ok()
}

fn chosen(engine: &Engine) -> Option<&str> {
    engine.address().filter(|(url, _)| *url == service()).map(|(_, model)| model)
}

fn service() -> String {
    format!("{}/v1", base())
}

fn base() -> String {
    address(std::env::var("OLLAMA_HOST").ok().as_deref())
}

/// Ollama's own setting may be a whole address, or a computer with or without a port.
fn address(host: Option<&str>) -> String {
    let host = host.map(str::trim).filter(|h| !h.is_empty()).unwrap_or("localhost");
    let (scheme, host) = host.split_once("://").unwrap_or(("http", host));
    let host = host.trim_end_matches('/').replace("0.0.0.0", "localhost");
    let port = if host.contains(':') { "" } else { ":11434" };
    format!("{scheme}://{host}{port}")
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn the_address_follows_the_setting_of_ollama() {
        assert_eq!(address(None), "http://localhost:11434");
        assert_eq!(address(Some("0.0.0.0")), "http://localhost:11434");
        assert_eq!(address(Some("127.0.0.1:9000")), "http://127.0.0.1:9000");
        assert_eq!(address(Some("http://box:9000/")), "http://box:9000");
    }
}
