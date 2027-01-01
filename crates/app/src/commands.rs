//! The commands. Most of them are for a helper that works with commands instead of tools.
use crate::desk::{Desk, ideas};
use crate::{
    Command, EngineChange, dictionary, disconnect, keys, local, mcp, registers, server, service, speech, window,
};
use paperthread_core::engine::{Engine, PRESETS, call, preset};
use paperthread_core::{Error, Library, Reading, Result, refuse};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Whether a link in a folder of commands was used to start this program.
pub fn started_by_link() -> bool {
    std::env::current_exe().is_ok_and(|path| path.is_symlink())
}

/// This program. A link to it, as in a folder of commands, is followed to the real place.
pub fn program() -> PathBuf {
    let program = std::env::current_exe().unwrap_or_else(|_| "paperthread".into());
    if cfg!(unix) { program.canonicalize().unwrap_or(program) } else { program }
}

fn input() -> Result<String> {
    let mut text = String::new();
    match std::io::stdin().read_to_string(&mut text) {
        Ok(_) => Ok(text),
        Err(e) => Err(Error::file(Path::new("standard input"))(e)),
    }
}

fn json() -> Result<Value> {
    serde_json::from_str(&input()?).or_else(|e| refuse(format!("The JSON could not be read: {e}")))
}

fn show(library: &Library, reading: &Reading, no_window: bool) -> Result<()> {
    say!("{}", reading.path());
    if no_window { Ok(()) } else { window::show(&library.root, &format!("/read/{}", reading.path()), true) }
}

pub fn run(library: Library, command: Command) -> Result<()> {
    let desk = |reading: &str| Desk::new(library.clone(), reading);
    let answer = match command {
        Command::Open { pdf, name, how } => {
            if !pdf.is_dir() {
                return show(&library, &library.open_file(&pdf, name.as_deref())?, how.no_window);
            }
            let opened = library.open_folder(&pdf, name.as_deref())?;
            opened.problems.iter().for_each(|problem| eprintln!("LEFT OUT: {problem}"));
            return show(&library, &opened.project, how.no_window);
        }
        Command::Topic { title, how } => return show(&library, &library.open_topic(&title)?, how.no_window),
        Command::List => {
            let line =
                |r: paperthread_core::overview::ReadingCard| format!("{}  {}  ({} notes)", r.path, r.title, r.notes);
            library.overview()?.readings.into_iter().map(line).collect::<Vec<_>>().join("\n")
        }
        Command::Engine { change } => return engine(&library.root, change),
        Command::Serve => return server::serve(library),
        Command::Disconnect { from } => match &disconnect::disconnect(from)?[..] {
            [] => "Paperthread was not connected".into(),
            files => files.iter().map(|f| format!("DISCONNECTED {}", f.display())).collect::<Vec<_>>().join("\n"),
        },
        Command::Tools { reading, patience } => return mcp::serve(&library, &reading, Duration::from_secs(patience)),
        Command::Talk { reading, url, model } => return service::talk(&desk(&reading)?, &url, &model),
        Command::Define { words } => dictionary::written(&dictionary::look_up(&words.join(" "))?),
        Command::Hear { file, language } => speech::hear(&file, &language)?,
        Command::Say { reading } => format!("SAID {}", desk(&reading)?.reading.talk().say(&input()?)?.id),
        Command::Guide { reading } => desk(&reading)?.guide(Some(&call(&library.root, &program()))),
        Command::References { reading } => desk(&reading)?.references()?,
        Command::Fetch { reading, number } => desk(&reading)?.fetch(number)?,
        Command::Papers { reading } => desk(&reading)?.papers()?,
        Command::Look { reading, words } => desk(&reading)?.look(&words)?,
        Command::Text { reading, pages } => desk(&reading)?.text(pages.as_deref())?,
        Command::Find { reading, quote, page } => desk(&reading)?.find(&quote, page)?,
        Command::Picture { reading, page, part } => {
            desk(&reading)?.picture(page, part.and_then(|p| p.try_into().ok()))?.display().to_string()
        }
        Command::Wait { reading, seconds } => desk(&reading)?.wait(seconds.map(Duration::from_secs))?,
        Command::Reply { reading } => desk(&reading)?.reply(&input()?)?,
        Command::Add { reading, reader_asked } => desk(&reading)?.add(json()?, reader_asked)?,
        Command::Answer { reading } => desk(&reading)?.answer(json()?)?,
        Command::Replace { reading, note } => desk(&reading)?.replace(&note, &json()?)?,
        Command::Remove { reading, note } => desk(&reading)?.remove(&note)?,
        Command::Notes { reading } => desk(&reading)?.notes()?,
        Command::Check { reading } => desk(&reading)?.check()?,
        Command::Search { words } => registers::search_as_text(&words.join(" "))?,
        Command::Source { reading } => desk(&reading)?.source(json()?)?,
        Command::Ideas => ideas(&library)?,
        Command::Propose { reading } => desk(&reading)?.propose(json()?)?,
    };
    say!("{}", answer.trim_end());
    Ok(())
}

/// Saves a model that is only an address. The key goes to a place of its own, never into the library.
pub fn choose_service(library: &Path, url: &str, model: &str, key: Option<&str>) -> Result<()> {
    let engine = Engine::service(url, model)?;
    if let (Some(key), Some((url, _))) = (key.map(str::trim).filter(|k| !k.is_empty()), engine.address()) {
        keys::keep(url, key)?;
    }
    engine.save(library)
}

fn engine(library: &Path, change: Option<EngineChange>) -> Result<()> {
    match change {
        None => {}
        Some(EngineChange::Use { key }) => match preset(&key) {
            Some(p) => p.engine().save(library)?,
            None => return refuse(format!("There is no engine {key}. Use the engine command alone to see all")),
        },
        Some(EngineChange::Service { url, model, key }) => {
            let key = if key { Some(input()?) } else { None };
            choose_service(library, &url, &model, key.as_deref())?;
        }
        Some(EngineChange::Set { name, command }) => Engine { name, command, ..Engine::default() }.save(library)?,
    }
    let now = Engine::of(library)?;
    say!("In use: {}  {}", now.name, now.command.join(" "));
    for p in &PRESETS {
        say!("  {:8} {}{}", p.key, p.about, if p.is_installed() { "" } else { " (not installed)" });
    }
    for m in local::look(&now).local {
        say!("  service {} {}  a model of this computer", m.url, m.name);
    }
    Ok(())
}
