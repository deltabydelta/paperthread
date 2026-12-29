//! How a command finds the window that is already open, and speaks to it.
use paperthread_core::{Error, Result, refuse, store};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the local pages of a library are. The key keeps other users of this computer out.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Address {
    pub port: u16,
    pub key: String,
}

fn record(library: &Path) -> PathBuf {
    let name = &store::sha256(library.to_string_lossy().as_bytes())[..16];
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("paperthread").join(format!("pages-{name}.json"))
}

impl Address {
    /// The last known address. Nobody may be there any more.
    pub fn last(library: &Path) -> Option<Self> {
        store::read_json(&record(library)).ok().flatten()
    }

    pub fn save(&self, library: &Path) -> Result<()> {
        let path = record(library);
        store::make_folder(path.parent().unwrap_or(library))?;
        let mut options = std::fs::File::options();
        options.create(true).write(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let text = json!(self).to_string();
        options.open(&path).and_then(|mut f| f.write_all(text.as_bytes())).map_err(Error::file(&path))
    }

    /// An address that a browser can open. The key turns into a cookie there.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}?key={}", self.port, self.key)
    }

    fn is_alive(&self, library: &Path) -> bool {
        let answer = ureq::get(format!("http://127.0.0.1:{}/api/whoami", self.port))
            .config()
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .header("x-paperthread-key", &self.key)
            .call();
        let Ok(mut answer) = answer else { return false };
        let Ok(who) = answer.body_mut().read_json::<serde_json::Value>() else { return false };
        who["app"] == "paperthread" && who["library"] == library.to_string_lossy().as_ref()
    }

    /// Asks the open window to show a page, and to start a helper there.
    pub fn show(&self, path: &str, begin: bool) -> Result<()> {
        let sent = ureq::post(format!("http://127.0.0.1:{}/api/show", self.port))
            .config()
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .header("x-paperthread-key", &self.key)
            .send_json(json!({"path": path, "begin": begin}));
        sent.map(drop).or_else(|e| refuse(format!("The window did not answer: {e}")))
    }
}

/// The pages of this library, if they are open.
pub fn running(library: &Path) -> Option<Address> {
    Address::last(library).filter(|a| a.is_alive(library))
}
