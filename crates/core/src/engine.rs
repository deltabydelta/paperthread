//! Which model helps. A helper is any command that starts a model. The model gets the actions of this program as tools
//! (Model Context Protocol), or it runs them as commands, or this program itself talks to the address of a model.
use crate::error::{Error, Result, refuse};
use crate::reading::{Reading, Shelf};
use crate::store;
use crate::talk::AWAY;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// How to start a helper. Filled in are {prompt}, {program}, {library}, {folder} and {reading}, and for models that take
/// tools: {server} (JSON), {server_toml}, or {settings}, the name of a settings file for Gemini CLI.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Engine {
    /// Shown on the pages and saved with every note.
    pub name: String,
    /// Empty: a chat starts the helper by hand.
    #[serde(default)]
    pub command: Vec<String>,
    /// For topics, where the helper searches the web. Empty: the same command.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topic_command: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
}

/// The file settings.json in the library.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<Engine>,
    /// A command that writes down speech, with {file} and {language}. Empty: Whisper, which is packed into the program.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub speech: Vec<String>,
    /// A command that opens a web address, with {url}. Empty: the system's own browser.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub browser: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<Search>,
    /// The keys that the reader has changed, for example {"link": "mod+k"}. "mod" is Command on a Mac and Ctrl elsewhere, and
    /// nothing between the quotes means no key. What can have one stands in `web/shortcuts.js`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcuts: BTreeMap<String, String>,
}

/// The site where the built in browser looks up words.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Search {
    #[default]
    Scholar,
    Google,
}

impl Settings {
    pub fn load(library: &Path) -> Result<Self> {
        Ok(store::read_json(&library.join("settings.json"))?.unwrap_or_default())
    }

    pub fn save(&self, library: &Path) -> Result<()> {
        store::make_folder(library)?;
        store::write_json(&library.join("settings.json"), self)
    }
}

pub struct Preset {
    pub key: &'static str,
    pub about: &'static str,
    name: &'static str,
    command: &'static [&'static str],
    topic_command: &'static [&'static str],
    environment: &'static [(&'static str, &'static str)],
}

/// A PDF is a stranger's text, so a paper's helper gets the tools of this program and nothing else: no files, no other
/// programs, no web. A topic's helper can also look things up. For Claude Code, `--safe-mode` would take away our tools
/// too; `--restricted` keeps them and leaves out the settings, hooks and instructions of the person.
pub const PRESETS: [Preset; 4] = [
    Preset {
        key: "claude",
        about: "Claude, through Claude Code",
        name: "Claude",
        command: &[
            "claude",
            "-p",
            "{prompt}",
            "--restricted",
            "--strict-mcp-config",
            "--mcp-config",
            "{server}",
            "--no-session-persistence",
            "--permission-mode",
            "dontAsk",
            "--tools",
            "",
            "--allowedTools",
            "mcp__paperthread",
        ],
        topic_command: &[
            "claude",
            "-p",
            "{prompt}",
            "--restricted",
            "--strict-mcp-config",
            "--mcp-config",
            "{server}",
            "--no-session-persistence",
            "--permission-mode",
            "dontAsk",
            "--tools",
            "WebSearch,WebFetch",
            "--allowedTools",
            "mcp__paperthread",
            "WebSearch",
            "WebFetch",
        ],
        environment: &[("MCP_TOOL_TIMEOUT", "2400000")],
    },
    Preset {
        key: "codex",
        about: "GPT, through OpenAI's Codex CLI",
        name: "GPT",
        command: &[
            "codex",
            "exec",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--config",
            "approval_policy=\"never\"",
            "--config",
            "features.shell_tool=false",
            "--config",
            "web_search=\"disabled\"",
            "--config",
            "mcp_servers.paperthread={server_toml}",
            "{prompt}",
        ],
        topic_command: &[
            "codex",
            "exec",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--config",
            "approval_policy=\"never\"",
            "--config",
            "features.shell_tool=false",
            "--config",
            "web_search=\"live\"",
            "--config",
            "mcp_servers.paperthread={server_toml}",
            "{prompt}",
        ],
        environment: &[],
    },
    Preset {
        key: "gemini",
        about: "Gemini, through Google's Gemini CLI",
        name: "Gemini",
        command: &["gemini", "--allowed-mcp-server-names=paperthread", "{prompt}"],
        topic_command: &[],
        environment: &[("GEMINI_CLI_SYSTEM_SETTINGS_PATH", "{settings}")],
    },
    Preset {
        key: "chat",
        about: "No own helper, a chat starts it",
        name: "Claude",
        command: &[],
        topic_command: &[],
        environment: &[],
    },
];

impl Preset {
    pub fn is_installed(&self) -> bool {
        self.command.first().is_none_or(|c| find_program(c).is_some())
    }

    pub fn engine(&self) -> Engine {
        let own = |list: &[&str]| list.iter().map(ToString::to_string).collect();
        Engine {
            name: self.name.into(),
            command: own(self.command),
            topic_command: own(self.topic_command),
            environment: self.environment.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        }
    }
}

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key == key)
}

impl Engine {
    /// The chosen engine, or else the first one that is installed.
    pub fn of(library: &Path) -> Result<Self> {
        Ok(Settings::load(library)?.engine.unwrap_or_else(|| {
            let installed = PRESETS.iter().find(|p| p.is_installed() && !p.command.is_empty());
            installed.unwrap_or(&PRESETS[PRESETS.len() - 1]).engine()
        }))
    }

    /// A model that is only an address: this program talks to it, in the form that OpenAI began and most others answer.
    pub fn service(url: &str, model: &str) -> Result<Self> {
        let (url, model) = (url.trim().trim_end_matches('/'), model.trim());
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return refuse("The address must begin with https:// or http://, for example https://api.openai.com/v1");
        }
        if model.is_empty() {
            return refuse("Name the model, as the service writes it");
        }
        let command = ["{program}", "--library", "{library}", "talk", "{reading}", "--url", url, "--model", model];
        Ok(Self { name: model.into(), command: command.map(String::from).into(), ..Self::default() })
    }

    /// The address and the model, when it is one of those.
    pub fn address(&self) -> Option<(&str, &str)> {
        match &self.command[..] {
            [program, .., talk, _, _, url, _, model] if program == "{program}" && talk == "talk" => Some((url, model)),
            _ => None,
        }
    }

    pub fn save(&self, library: &Path) -> Result<()> {
        if self.name.trim().is_empty() {
            return refuse("The engine needs a name");
        }
        for command in [&self.command, &self.topic_command] {
            if !command.is_empty() && !command.iter().any(|a| a.contains("{prompt}") || a.contains("{reading}")) {
                return refuse("The command needs {prompt} where the task for the helper goes");
            }
        }
        Settings { engine: Some(self.clone()), ..Settings::load(library)? }.save(library)
    }

    pub fn starts_itself(&self) -> bool {
        !self.command.is_empty()
    }

    /// Starts a helper for a reading and does not wait for it.
    pub fn start(&self, library: &Path, program: &Path, reading: &Reading) -> Result<Child> {
        let topic = reading.info.shelf == Shelf::Topics && !self.topic_command.is_empty();
        let command = if topic { &self.topic_command } else { &self.command };
        let Some((first, rest)) = command.split_first() else { return refuse("This engine has no command") };
        let first = first.replace("{program}", &program.to_string_lossy());
        let Some(found) = find_program(&first) else {
            return refuse(format!("{first} is not installed, or not where programs usually are"));
        };
        let parts = || command.iter().chain(self.environment.values());
        let has_tools = parts().any(|a| a.contains("{server") || a.contains("{settings}"));
        let prompt = if has_tools { TASK_WITH_TOOLS.to_owned() } else { prompt(library, program, reading) };
        let settings = reading.dir.join(".helper.json");
        if parts().any(|a| a.contains("{settings}")) {
            store::write_json(&settings, &gemini_settings(library, program, reading))?;
        }
        let (server, server_toml) = (server(library, program, reading), server_toml(library, program, reading));
        let fill = |argument: &String| {
            argument
                .replace("{program}", &program.to_string_lossy())
                .replace("{library}", &library.to_string_lossy())
                .replace("{folder}", &reading.dir.to_string_lossy())
                .replace("{reading}", &reading.path())
                .replace("{server}", &server)
                .replace("{server_toml}", &server_toml)
                .replace("{settings}", &settings.to_string_lossy())
                .replace("{prompt}", &prompt)
        };
        let log = reading.dir.join("helper.log");
        let out = File::create(&log).map_err(Error::file(&log))?;
        let err = out.try_clone().map_err(Error::file(&log))?;
        Command::new(&found)
            .args(rest.iter().map(fill))
            .current_dir(&reading.dir)
            .env("PATH", search_path())
            .envs(self.environment.iter().map(|(name, value)| (name, fill(value))))
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .spawn()
            .map_err(Error::file(&found))
    }
}

const TASK_WITH_TOOLS: &str = "You are the helper for one reading in Paperthread. You work only with the tools that it \
                               gives you. Use the tool `guide` first, and follow it until it tells you to stop.";

/// Where the tools for one reading come from: this program, started as `paperthread tools`.
/// It may wait for the reader until it gives up by itself, so that a model is not woken for nothing.
fn server_arguments(library: &Path, reading: &Reading) -> [String; 6] {
    let patience = (AWAY + 10).to_string();
    [
        "--library".into(),
        library.to_string_lossy().into(),
        "tools".into(),
        reading.path(),
        "--patience".into(),
        patience,
    ]
}

fn server(library: &Path, program: &Path, reading: &Reading) -> String {
    json!({"mcpServers": {"paperthread": {"command": program, "args": server_arguments(library, reading)}}}).to_string()
}

/// For Codex. A JSON text is also a TOML text.
fn server_toml(library: &Path, program: &Path, reading: &Reading) -> String {
    format!(
        "{{command={},args={},tool_timeout_sec=2400,default_tools_approval_mode=\"approve\"}}",
        json!(program),
        json!(server_arguments(library, reading))
    )
}

fn gemini_settings(library: &Path, program: &Path, reading: &Reading) -> serde_json::Value {
    let more: &[&str] = if reading.info.shelf == Shelf::Topics { &["google_web_search", "web_fetch"] } else { &[] };
    json!({
        "mcpServers": {"paperthread": {"command": program, "args": server_arguments(library, reading),
                                       "timeout": 2_400_000, "trust": true}},
        "tools": {"core": more},
    })
}

/// The task for a helper that runs commands. All the rest stands in the guide, which the program prints itself.
pub fn prompt(library: &Path, program: &Path, reading: &Reading) -> String {
    format!(
        "You are the helper for one reading in Paperthread. Run this command, read what it prints, and follow it until \
         it tells you to stop:\n{} guide {}",
        call(library, program),
        reading.path()
    )
}

/// How a helper calls this program.
pub fn call(library: &Path, program: &Path) -> String {
    let quoted = |p: &Path| {
        let p = p.to_string_lossy();
        if p.chars().all(|c| c.is_alphanumeric() || "/\\:._-".contains(c)) {
            p.into_owned()
        } else {
            format!("\"{p}\"")
        }
    };
    format!("{} --library {}", quoted(program), quoted(library))
}

/// An app that is started from the desktop does not know the folders of the terminal, so the usual ones are added.
fn search_folders() -> Vec<PathBuf> {
    let known = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&known).collect();
    if let Some(home) = dirs::home_dir() {
        folders
            .extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".cargo/bin"].map(|f| home.join(f)));
    }
    folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    folders
}

pub fn search_path() -> std::ffi::OsString {
    std::env::join_paths(search_folders()).unwrap_or_default()
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    let given = Path::new(name);
    if given.is_absolute() {
        return given.is_file().then(|| given.to_owned());
    }
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    search_folders()
        .iter()
        .flat_map(|f| endings.iter().map(move |e| f.join(format!("{name}{e}"))))
        .find(|p| p.is_file())
}
