//! What the reader writes, what the helper answers, and whether a helper is there.
use crate::error::{Error, Result, refuse};
use crate::replace::Spot;
use crate::store;
use crate::text::Rect;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    None,
    Starting,
    Waiting,
    Working,
    /// The reader has finished.
    Done,
}

impl State {
    /// Seconds without a sign of life after which a helper counts as gone.
    fn patience(self) -> Option<f64> {
        match self {
            Self::Starting => Some(900.0),
            Self::Waiting => Some(90.0),
            Self::Working => Some(1800.0),
            Self::None | Self::Done => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Reader,
    Helper,
}

/// Words of a paper that a question is about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    /// Another paper than the one that is being read, such as papers/smith-2020.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<String>,
    pub page: usize,
    pub text: String,
    pub rects: Vec<Rect>,
    /// The checksum of the PDF that had these words, when another one took its place that does not have them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
}

impl Passage {
    pub(crate) fn spot(&mut self) -> Spot<'_> {
        Spot::Words { page: &mut self.page, rects: &mut self.rects, text: &mut self.text, lost: &mut self.lost }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub from: Who,
    /// The name of the helper that wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub text: String,
    pub at: String,
    /// The last of the reader's messages that this answer covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upto: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Passage>,
    /// The paper that the reader had on the screen, such as papers/smith-2020. None: the one that is being read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
}

impl Message {
    fn new(from: Who, text: &str) -> Self {
        Self {
            id: String::new(),
            from,
            by: None,
            text: text.into(),
            at: store::now(),
            upto: None,
            about: None,
            shown: None,
        }
    }

    fn number(&self) -> usize {
        self.id[1..].parse().unwrap_or(0)
    }

    pub fn is_from_the_reader(&self) -> bool {
        self.from == Who::Reader
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Helper {
    state: State,
    /// Time of the last sign of life, in seconds.
    at: f64,
    /// Start of the present state of work.
    since: f64,
    /// The last of the reader's messages that was handed over.
    given: usize,
    token: String,
    name: String,
    /// Started by the program, which can start it again. Otherwise a chat started it.
    by_program: bool,
}

/// Everything a page shows about the conversation.
#[derive(Debug, Serialize)]
pub struct Status {
    pub messages: Vec<Message>,
    pub state: State,
    pub seconds: u64,
    pub name: String,
}

/// After so many seconds without a word, a helper that the program started ends itself.
pub const AWAY: u32 = 1800;

/// What a waiting helper hears.
#[derive(Debug)]
pub enum Heard {
    Words {
        messages: Vec<Message>,
        done: bool,
    },
    /// `stop`: the reader has been away so long that the helper should end. The next words start a new one.
    Nothing {
        stop: bool,
    },
    /// Another helper listens now.
    Replaced,
}

pub struct Talk {
    dir: PathBuf,
}

impl Talk {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_owned() }
    }

    fn read(&self) -> Result<Vec<Message>> {
        let path = self.dir.join("talk.jsonl");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Error::file(&path)(e)),
        };
        text.lines()
            .map(|line| serde_json::from_str(line).map_err(|source| Error::Damaged { path: path.clone(), source }))
            .collect()
    }

    fn helper(&self) -> Result<Helper> {
        Ok(store::read_json(&self.dir.join("helper.json"))?.unwrap_or_default())
    }

    fn mark(&self, mut helper: Helper) -> Result<()> {
        helper.at = store::seconds();
        store::write_json(&self.dir.join("helper.json"), &helper)
    }

    fn append(&self, mut message: Message) -> Result<Message> {
        message.text = message.text.trim().to_owned();
        if message.text.is_empty() {
            return refuse("There are no words to send");
        }
        message.id = format!("m{}", self.read()?.len() + 1);
        let path = self.dir.join("talk.jsonl");
        let line = serde_json::to_string(&message).map_err(|source| Error::Damaged { path: path.clone(), source })?;
        let mut file = std::fs::File::options().create(true).append(true).open(&path).map_err(Error::file(&path))?;
        writeln!(file, "{line}").map_err(Error::file(&path))?;
        Ok(message)
    }

    fn state_of(helper: &Helper) -> State {
        match helper.state.patience() {
            Some(limit) if store::seconds() - helper.at > limit => State::None,
            _ => helper.state,
        }
    }

    /// Hands over the places that the conversation is about. `chosen` says which papers count.
    pub(crate) fn visit(&self, chosen: impl Fn(Option<&str>) -> bool, change: &mut dyn FnMut(Spot)) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        let (mut messages, mut any) = (self.read()?, false);
        for about in messages.iter_mut().filter_map(|m| m.about.as_mut()).filter(|a| chosen(a.paper.as_deref())) {
            change(about.spot());
            any = true;
        }
        if !any {
            return Ok(());
        }
        let path = self.dir.join("talk.jsonl");
        let mut lines = String::new();
        for message in &messages {
            lines += &serde_json::to_string(message).map_err(|source| Error::Damaged { path: path.clone(), source })?;
            lines.push('\n');
        }
        store::write(&path, lines.as_bytes())
    }

    pub fn messages(&self) -> Result<Vec<Message>> {
        let _lock = store::lock(&self.dir)?;
        self.read()
    }

    /// Are there words of the reader without an answer?
    pub fn is_pending(&self) -> Result<bool> {
        Ok(!unanswered(self.messages()?).is_empty())
    }

    pub fn state(&self) -> Result<State> {
        let _lock = store::lock(&self.dir)?;
        Ok(Self::state_of(&self.helper()?))
    }

    /// The name of the helper that works on this reading, for the record of who wrote a note.
    pub fn name(&self) -> Result<Option<String>> {
        Ok(Some(self.helper()?.name).filter(|n| !n.is_empty()))
    }

    pub fn status(&self) -> Result<Status> {
        let _lock = store::lock(&self.dir)?;
        let helper = self.helper()?;
        let seconds = if helper.since > 0.0 { (store::seconds() - helper.since).max(0.0) as u64 } else { 0 };
        Ok(Status { messages: self.read()?, state: Self::state_of(&helper), seconds, name: helper.name })
    }

    /// A helper is about to start. False if one is there already.
    pub fn begin(&self, name: &str, by_program: bool) -> Result<bool> {
        let _lock = store::lock(&self.dir)?;
        let helper = self.helper()?;
        let free = matches!(Self::state_of(&helper), State::None | State::Done);
        if free {
            let (since, token) = (store::seconds(), String::new());
            self.mark(Helper { state: State::Starting, since, token, name: name.into(), by_program, ..helper })?;
        }
        Ok(free)
    }

    /// Has the present helper done its part so far: waited for words, and answered all that it was given?
    pub fn is_in_order(&self) -> Result<bool> {
        let helper = self.helper()?;
        let left = unanswered(self.messages()?).iter().any(|m| m.number() <= helper.given);
        Ok(!helper.token.is_empty() && !left)
    }

    /// The helper could not be started, or it ended.
    pub fn lost(&self) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        let helper = self.helper()?;
        // without its token, a wait command that outlived its helper ends too
        let state = if helper.state == State::Done { State::Done } else { State::None };
        self.mark(Helper { state, token: String::new(), ..helper })
    }

    pub fn say(&self, text: &str) -> Result<Message> {
        self.ask(text, None, None)
    }

    /// The reader's words, about a place in a paper if they marked one, and with the paper that they had on the screen.
    pub fn ask(&self, text: &str, about: Option<Passage>, shown: Option<String>) -> Result<Message> {
        let _lock = store::lock(&self.dir)?;
        self.append(Message { about, shown, ..Message::new(Who::Reader, text) })
    }

    /// The reader goes on after they had finished.
    pub fn reopen(&self) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        self.mark(Helper { state: State::None, ..self.helper()? })
    }

    pub fn finish(&self) -> Result<()> {
        let _lock = store::lock(&self.dir)?;
        self.mark(Helper { state: State::Done, since: store::seconds(), ..self.helper()? })
    }

    /// The whole conversation for the helper, who has seen all of it from now on: its next reply answers these words, and
    /// `wait` does not hand them over a second time.
    pub fn catch_up(&self) -> Result<Vec<Message>> {
        let _lock = store::lock(&self.dir)?;
        let (messages, helper) = (self.read()?, self.helper()?);
        let given = messages.iter().map(Message::number).max().unwrap_or(0).max(helper.given);
        self.mark(Helper { given, ..helper })?;
        Ok(messages)
    }

    pub fn reply(&self, text: &str) -> Result<Message> {
        let _lock = store::lock(&self.dir)?;
        let helper = self.helper()?;
        let by = Some(helper.name.clone()).filter(|n| !n.is_empty());
        let message = self.append(Message { by, upto: Some(helper.given), ..Message::new(Who::Helper, text) })?;
        if Self::state_of(&helper) != State::Done {
            self.mark(Helper { state: State::Waiting, since: store::seconds(), ..helper })?;
        }
        Ok(message)
    }

    /// Blocks until the reader sends words or is done. The newest waiting helper is the one that counts.
    pub fn wait(&self, limit: Option<Duration>) -> Result<Heard> {
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let me = format!("{}-{}-{}", std::process::id(), CALLS.fetch_add(1, Ordering::Relaxed), store::seconds());
        let start = Instant::now();
        let mut marked: Option<Instant> = None;
        loop {
            {
                let _lock = store::lock(&self.dir)?;
                let mut helper = self.helper()?;
                let done = helper.state == State::Done;
                if marked.is_some() && helper.token != me && !done {
                    return Ok(Heard::Replaced);
                }
                let messages = unanswered(self.read()?);
                if done || !messages.is_empty() {
                    helper.given = messages.iter().map(Message::number).chain([helper.given]).max().unwrap_or(0);
                    helper.token = me;
                    if !done {
                        helper.state = State::Working;
                        helper.since = store::seconds();
                    }
                    self.mark(helper)?;
                    return Ok(Heard::Words { messages, done });
                }
                if limit.is_some_and(|l| start.elapsed() >= l) {
                    let stop = helper.by_program && store::seconds() - helper.since > f64::from(AWAY);
                    if stop {
                        self.mark(Helper { state: State::None, ..helper })?;
                    }
                    return Ok(Heard::Nothing { stop });
                }
                if marked.is_none_or(|m| m.elapsed() > Duration::from_secs(5)) {
                    helper.state = State::Waiting;
                    helper.token = me.clone();
                    self.mark(helper)?;
                    marked = Some(Instant::now());
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

/// The reader's words after the last ones that got an answer.
fn unanswered(messages: Vec<Message>) -> Vec<Message> {
    let answered = messages.iter().filter_map(|m| m.upto).max().unwrap_or(0);
    messages.into_iter().filter(|m| m.from == Who::Reader && m.number() > answered).collect()
}
