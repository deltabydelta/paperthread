//! A library in a folder of its own, and the program that works on it.
use crate::common::{PAGE_1, PAGE_2, page, pdf};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use ureq::http::Response;

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_paperthread");

pub struct Bench {
    pub folder: TempDir,
    pub library: PathBuf,
}

impl Bench {
    /// A library whose engine is "chat", so that nothing starts by itself.
    pub fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let library = folder.path().join("my knowledge");
        let bench = Self { folder, library };
        bench.ok(&["engine", "use", "chat"], "");
        bench
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(PROGRAM);
        // the cache holds the address of the pages, and tests must not meet the pages of the person
        c.arg("--library").arg(&self.library).args(args).env("HOME", self.folder.path());
        c.env("XDG_CACHE_HOME", self.folder.path().join("cache"));
        c.env("OLLAMA_HOST", "127.0.0.1:9"); // nobody is there: the person's own models are not for tests
        c.env("PAPERTHREAD_WINDOW", "hidden"); // no window comes up in front of the person
        c
    }

    pub fn run(&self, args: &[&str], input: &str) -> (bool, String) {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program starts");
        child.stdin.take().unwrap().write_all(input.as_bytes()).ok();
        let done = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        (done.status.success(), text)
    }

    pub fn ok(&self, args: &[&str], input: &str) -> String {
        let (good, text) = self.run(args, input);
        assert!(good, "{args:?}: {text}");
        text
    }

    /// Saves a paper with one page.
    pub fn open(&self, file: &str, lines: &'static [(i32, i32, &'static str)]) -> String {
        let file = self.folder.path().join(file);
        std::fs::write(&file, pdf(&[page(lines)])).unwrap();
        self.ok(&["open", file.to_str().unwrap(), "--no-window"], "").trim().to_owned()
    }

    pub fn paper(&self) -> String {
        let file = self.folder.path().join("Smith 2020.pdf");
        std::fs::write(&file, pdf(&[page(PAGE_1), page(PAGE_2)])).unwrap();
        self.ok(&["open", file.to_str().unwrap(), "--no-window"], "").trim().to_owned()
    }

    pub fn say(&self, reading: &str, text: &str) {
        assert_eq!(self.ok(&["say", reading], text), "SAID m1\n");
    }

    pub fn engine(&self, script: &str) {
        self.ok(
            &["engine", "set", "--name", "Robo", "--", "sh", "-c", script, "{prompt}", "{program}", "{library}"],
            "",
        );
    }

    pub fn pages(&self) -> Pages {
        self.pages_with(&[])
    }

    pub fn pages_with(&self, more: &[(&str, &str)]) -> Pages {
        let mut child = self.command(&["serve"]).envs(more.iter().copied()).stdout(Stdio::piped()).spawn().unwrap();
        let mut url = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut url).unwrap();
        let (base, key) = url.trim().split_once("/?key=").expect("the address is printed");
        let agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().into();
        Pages { child, base: base.to_owned(), key: key.to_owned(), agent }
    }
}

pub struct Pages {
    pub child: Child,
    pub base: String,
    pub key: String,
    pub agent: ureq::Agent,
}

impl Drop for Pages {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Answer = Response<ureq::Body>;

impl Pages {
    pub fn port(&self) -> &str {
        self.base.rsplit(':').next().unwrap()
    }

    pub fn cookie(&self) -> String {
        format!("paperthread-{}={}", self.port(), self.key)
    }

    pub fn get(&self, path: &str) -> Answer {
        self.agent.get(format!("{}{path}", self.base)).header("cookie", self.cookie()).call().unwrap()
    }

    pub fn json(&self, path: &str) -> Value {
        let mut answer = self.get(path);
        assert_eq!(answer.status(), 200, "{path}");
        answer.body_mut().read_json().unwrap()
    }

    pub fn post(&self, path: &str, order: Value) -> (u16, String) {
        let answer = self
            .agent
            .post(format!("{}{path}", self.base))
            .header("cookie", self.cookie())
            .header("origin", &self.base)
            .send_json(order);
        let mut answer = answer.unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    }

    pub fn attach(&self, paper: &str, query: &str, file: &[u8]) -> (u16, String) {
        let request = self.agent.post(format!("{}/api/{paper}/attach{query}", self.base));
        let request = request.header("cookie", self.cookie()).header("origin", &self.base);
        let mut answer = request.header("content-type", "application/octet-stream").send(file).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    }

    /// The words for a recording, as the page asks for them.
    pub fn hear(&self, sound: &[u8], language: &str) -> (u16, String) {
        let answer = self
            .agent
            .post(format!("{}/api/speech?language={language}", self.base))
            .header("cookie", self.cookie())
            .header("origin", &self.base)
            .header("content-type", "audio/wav")
            .send(sound);
        let mut answer = answer.unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    }

    pub fn done(&self, path: &str, order: Value) -> Value {
        let (status, text) = self.post(path, order);
        assert_eq!(status, 200, "{path}: {text}");
        serde_json::from_str(&text).unwrap()
    }

    pub fn until(&self, path: &str, what: &str, good: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let now = self.json(path);
            if good(&now) {
                return now;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{what} did not happen: {now:#}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
