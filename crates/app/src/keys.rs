//! The keys of model services. They stay in the settings folder of this computer's account and never in the library,
//! because a library may be shared or synchronised.
use paperthread_core::{Error, Result, refuse, store};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

/// Counts before the kept key, for people who would rather set it themselves.
const VARIABLE: &str = "PAPERTHREAD_KEY";

fn file() -> Result<PathBuf> {
    match dirs::config_dir() {
        Some(folder) => Ok(folder.join("paperthread").join("keys.json")),
        None => refuse("This account has no settings folder"),
    }
}

pub fn keep(url: &str, key: &str) -> Result<()> {
    if !may_travel(url) {
        return refuse("A key is only sent over https, or to this computer");
    }
    let path = file()?;
    let mut keys: BTreeMap<String, String> = store::read_json(&path)?.unwrap_or_default();
    keys.insert(url.into(), key.into());
    if let Some(folder) = path.parent() {
        store::make_folder(folder)?;
    }
    let mut options = std::fs::File::options();
    options.create(true).write(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = serde_json::json!(keys).to_string();
    options.open(&path).and_then(|mut f| f.write_all(text.as_bytes())).map_err(Error::file(&path))
}

pub fn of(url: &str) -> Result<Option<String>> {
    if !may_travel(url) {
        return Ok(None);
    }
    if let Ok(key) = std::env::var(VARIABLE) {
        return Ok(Some(key));
    }
    let keys: Option<BTreeMap<String, String>> = store::read_json(&file()?)?;
    Ok(keys.and_then(|mut k| k.remove(url)))
}

fn may_travel(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return url.starts_with("https://") };
    let host = rest.split('/').next().unwrap_or_default();
    let name = if host.starts_with('[') { host.split_inclusive(']').next() } else { host.split(':').next() };
    matches!(name, Some("localhost" | "127.0.0.1" | "[::1]"))
}

#[cfg(test)]
mod tests {
    use super::may_travel;

    #[test]
    fn a_key_travels_only_where_nobody_listens() {
        for good in
            ["https://api.openai.com/v1", "http://localhost:11434/v1", "http://127.0.0.1/v1", "http://[::1]:1/v1"]
        {
            assert!(may_travel(good), "{good}");
        }
        for bad in
            ["http://api.openai.com/v1", "http://localhost.example.org/v1", "http://localhost@example.org/v1", "x"]
        {
            assert!(!may_travel(bad), "{bad}");
        }
    }
}
