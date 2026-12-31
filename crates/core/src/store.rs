//! Plain files: read, write without half written states, lock, and name.
use crate::error::{Error, Result, refuse};
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::fs::{self, File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;

/// The content of a JSON file, or None if there is no such file.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map(Some).map_err(|source| Error::Damaged { path: path.to_owned(), source })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::file(path)(e)),
    }
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_vec_pretty(value).map_err(|source| Error::Damaged { path: path.to_owned(), source })?;
    write(path, &text)
}

/// Writes a file so that a reader sees the old content or the new one, never a part.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let fresh = path.with_file_name(name);
    fs::write(&fresh, bytes).map_err(Error::file(&fresh))?;
    fs::rename(&fresh, path).map_err(Error::file(path))
}

pub fn make_folder(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(Error::file(path))
}

/// Held while a folder changes. The window and the helper's commands are different processes.
#[must_use]
#[derive(Debug)]
pub struct Lock(#[allow(dead_code, reason = "closing the file ends the lock")] File);

/// Changes take milliseconds. Whoever waits longer than this gets a message and never a frozen window.
const PATIENCE: Duration = Duration::from_secs(20);

pub fn lock(folder: &Path) -> Result<Lock> {
    lock_within(folder, PATIENCE)
}

pub fn lock_within(folder: &Path, patience: Duration) -> Result<Lock> {
    let path = folder.join(".lock");
    let file = File::options().create(true).append(true).open(&path).map_err(Error::file(&path))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Lock(file)),
            Err(TryLockError::Error(e)) => return Err(Error::file(&path)(e)),
            Err(TryLockError::WouldBlock) if start.elapsed() < patience => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => {
                return refuse(format!("Another program is changing {}. Try again.", folder.display()));
            }
        }
    }
}

pub fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Compares two times as [`now`] writes them, which can come from different time zones. Equal ones count as later.
pub fn is_later(time: &str, than: &str) -> bool {
    let read = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    read(time) >= read(than)
}

pub fn seconds() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A folder name: small letters and digits of any script, with hyphens between them.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.nfc() {
        match c.nfkd().next() {
            Some(plain) if plain.is_ascii_alphanumeric() => out.push(plain.to_ascii_lowercase()), // é becomes e
            _ if c.is_alphanumeric() => out.extend(c.to_lowercase().filter(|c| c.is_alphanumeric())),
            _ if !out.is_empty() && !out.ends_with('-') => out.push('-'),
            _ => {}
        }
    }
    let out: String = out.chars().take(60).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() { "untitled".into() } else { out.into() }
}

/// Only such names are looked up, so a name can never lead out of the library.
pub fn is_slug(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| (c.is_alphanumeric() && !c.is_uppercase()) || c == '-')
}

/// The first free name: "smith", then "smith-2".
pub fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(base.to_owned())
        .chain((2..).map(|k| format!("{base}-{k}")))
        .find(|name| !taken(name))
        .expect("the names never end")
}
