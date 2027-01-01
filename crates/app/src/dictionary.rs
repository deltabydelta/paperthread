//! The dictionary that is packed with the program.
use crate::window;
use paperthread_core::Result;
use paperthread_core::dictionary::{Dictionary, Entry, Found};
use std::fmt::Write;

pub fn look_up(words: &str) -> Result<Found> {
    Dictionary::open(&window::resources()?.join("dictionary").join("words.zip"))?.look_up(words)
}

/// What the terminal shows.
pub fn written(found: &Found) -> String {
    let mut text = found.entries.iter().map(entry).collect::<Vec<_>>().join("\n");
    if !found.missing.is_empty() {
        let _ = write!(text, "\nNot in the dictionary: {}", found.missing.join(", "));
    }
    text.trim().to_owned()
}

fn entry(entry: &Entry) -> String {
    let sound = if entry.sound.is_empty() { String::new() } else { format!("  /{}/", entry.sound) };
    let mut text = format!("{}{sound}\n", entry.word);
    for line in &entry.chinese {
        let _ = writeln!(text, "  {line}");
    }
    for meaning in &entry.meanings {
        let _ = writeln!(text, "  {}: {}", meaning.kind, meaning.text);
    }
    text
}
