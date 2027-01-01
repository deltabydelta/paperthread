//! Versions 0.8.0 to 0.10.0 put a small file into the folders of Chrome and Brave, so that a button there could start the
//! program. Nothing in here writes it any more. This takes it away when the reader asks for that.
use paperthread_core::{Error, Result};
use std::path::PathBuf;

const FILE: &str = "io.github.deltabydelta.paperthread.json";

/// Where the file can be, below the home folder.
const FOLDERS: [&str; 2] = if cfg!(target_os = "macos") {
    [
        "Library/Application Support/Google/Chrome/NativeMessagingHosts",
        "Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts",
    ]
} else {
    [".config/google-chrome/NativeMessagingHosts", ".config/BraveSoftware/Brave-Browser/NativeMessagingHosts"]
};

/// Removes the file from both browsers, or only from this folder, and nothing else. Answers with each one that was there.
pub fn disconnect(from: Option<PathBuf>) -> Result<Vec<PathBuf>> {
    let home = dirs::home_dir().unwrap_or_default();
    let folders = from.map_or_else(|| FOLDERS.map(|folder| home.join(folder)).to_vec(), |folder| vec![folder]);
    let there: Vec<PathBuf> = folders.into_iter().map(|folder| folder.join(FILE)).filter(|f| f.is_file()).collect();
    for file in &there {
        std::fs::remove_file(file).map_err(Error::file(file))?;
    }
    Ok(there)
}
