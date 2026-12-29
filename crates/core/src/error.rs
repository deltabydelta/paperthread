//! Problems, in words that the person or the helper can act on.
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Something was asked for that breaks a rule. The text says how to fix it.
    #[error("{0}")]
    Refused(String),
    #[error("{path}: {source}", path = .path.display())]
    File { path: PathBuf, source: std::io::Error },
    #[error("{path} is damaged: {source}", path = .path.display())]
    Damaged { path: PathBuf, source: serde_json::Error },
    #[error("The PDF could not be read: {0}")]
    Pdf(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn file(path: &Path) -> impl FnOnce(std::io::Error) -> Self + '_ {
        move |source| Self::File { path: path.to_owned(), source }
    }
}

pub fn refuse<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::Refused(text.into()))
}

/// All results, or all refusals in one message, so that a helper can fix them in one go.
pub fn all<T>(results: impl IntoIterator<Item = Result<T>>) -> Result<Vec<T>> {
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    for result in results {
        match result {
            Ok(value) => good.push(value),
            Err(Error::Refused(text)) => bad.push(text),
            Err(other) => return Err(other),
        }
    }
    if bad.is_empty() { Ok(good) } else { refuse(bad.join("\n")) }
}
