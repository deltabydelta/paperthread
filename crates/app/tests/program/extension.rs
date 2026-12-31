//! The button in Chrome and Brave. A test speaks with the program as the browser does.
use crate::bench::{Bench, PROGRAM};
use crate::common::{Page, page, pdf};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

struct Browser(Child);

impl Browser {
    fn new(bench: &Bench) -> Self {
        let mut program = Command::new(PROGRAM);
        program.arg("chrome-extension://abcdefghijklmnopabcdefghijklmnop/").env("PAPERTHREAD_LIBRARY", &bench.library);
        program.env("HOME", bench.folder.path()).env("XDG_CACHE_HOME", bench.folder.path().join("cache"));
        Self(program.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap())
    }

    fn ask(&mut self, order: &Value) -> Value {
        let order = order.to_string();
        let to = self.0.stdin.as_mut().unwrap();
        to.write_all(&u32::try_from(order.len()).unwrap().to_ne_bytes()).unwrap();
        to.write_all(order.as_bytes()).unwrap();
        let from = self.0.stdout.as_mut().unwrap();
        let mut length = [0; 4];
        from.read_exact(&mut length).unwrap();
        let mut answer = vec![0; u32::from_ne_bytes(length) as usize];
        from.read_exact(&mut answer).unwrap();
        serde_json::from_slice(&answer).unwrap()
    }

    fn ok(&mut self, order: &Value) -> Value {
        let answer = self.ask(order);
        assert!(answer["problem"].is_null(), "{order}: {answer}");
        answer["ok"].clone()
    }

    fn problem(&mut self, order: &Value) -> String {
        self.ask(order)["problem"].as_str().expect("a refusal").to_owned()
    }

    /// Hands over a file in pieces of 1000 bytes.
    fn hand_over(&mut self, file: &[u8]) {
        for part in file.chunks(1000) {
            self.ok(&json!({"ask": "part", "data": BASE64_STANDARD.encode(part)}));
        }
    }
}

fn paper(words: &'static str) -> Vec<u8> {
    pdf(&[page(&[(70, 700, words)])])
}

#[test]
fn a_pdf_from_the_browser_begins_a_project_and_the_next_one_joins_it() {
    let bench = Bench::new();
    let mut browser = Browser::new(&bench);
    assert_eq!(browser.ok(&json!({"ask": "projects"}))["projects"], json!([]));

    browser.hand_over(&paper("The flow in narrow tubes was measured."));
    let first = browser.ok(&json!({"ask": "import", "name": "Flow in tubes: vol. 3", "into": {"new": "My trees"}}));
    assert_eq!(first["project"], "projects/my-trees");
    assert_eq!(first["paper"], "papers/flow-in-tubes-vol-3");
    assert_eq!(first["title"], "Flow in tubes: vol. 3");
    assert_eq!(first["called"], "My trees");
    assert_eq!(first["known"], false);

    browser.hand_over(&paper("The pressure in trees was measured too."));
    let second = browser.ok(&json!({"ask": "import", "name": "Pressure", "into": {"project": "projects/my-trees"}}));
    assert_eq!(second["project"], "projects/my-trees");
    let projects = browser.ok(&json!({"ask": "projects"}));
    assert_eq!(projects["projects"], json!([{"path": "projects/my-trees", "title": "My trees", "papers": 2}]));

    // the same file is the same paper, and it keeps the name that the reader gave it
    browser.hand_over(&paper("The pressure in trees was measured too."));
    let again = browser.ok(&json!({"ask": "import", "name": "download", "into": {"project": "projects/my-trees"}}));
    assert_eq!((again["title"].as_str(), again["known"].as_bool()), (Some("Pressure"), Some(true)));
    assert!(bench.ok(&["papers", "projects/my-trees"], "").contains("Pressure"));
}

/// Whoever has the app has the extension too, and loads it from the folder that the start page shows.
#[test]
fn the_app_brings_the_extension_along() {
    let folder = Bench::new().pages().done("/api/extension", json!({}))["folder"].as_str().unwrap().to_owned();
    let folder = std::path::Path::new(&folder);
    let own = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extension");
    for file in ["manifest.json", "find.js", "worker.js", "popup.html", "popup.css", "popup.js", "icons/128.png"] {
        assert!(std::fs::read(folder.join(file)).unwrap() == std::fs::read(own.join(file)).unwrap(), "{file}");
    }
}

/// A tab with a PDF knows no title, and its address often ends with a number.
#[test]
fn a_pdf_without_a_name_gets_the_title_of_its_first_page() {
    let bench = Bench::new();
    let mut browser = Browser::new(&bench);
    let title = "/F1 20 Tf 1 0 0 1 50 740 Tm (The flow in narrow tubes) Tj ";
    browser.hand_over(&pdf(&[Page { lines: vec![(50, 640, "We measured it.")], extra: title, ..Page::default() }]));
    let into = json!({"new": "My trees"});
    let first = browser.ok(&json!({"ask": "import", "name": " ", "file": "0101.00001", "into": into}));
    assert_eq!(first["title"], "The flow in narrow tubes");
    assert_eq!(first["paper"], "papers/the-flow-in-narrow-tubes");

    let into = json!({"project": "projects/my-trees"});
    browser.hand_over(&paper("All the words of this page are printed in letters of one size."));
    let second = browser.ok(&json!({"ask": "import", "name": "", "file": "0101.00002", "into": into}));
    assert_eq!(second["title"], "0101.00002", "no title on the page: the name of the file");
}

#[test]
fn what_is_no_pdf_is_refused_and_nothing_is_left_of_it() {
    let bench = Bench::new();
    let mut browser = Browser::new(&bench);
    let into = json!({"new": "My trees"});
    assert!(browser.problem(&json!({"ask": "import", "name": "x", "into": into})).contains("No PDF"));
    browser.hand_over(b"<html>Please log in to read this paper</html>");
    assert!(browser.problem(&json!({"ask": "import", "name": "x", "into": into})).contains("not a PDF"));
    browser.hand_over(include_bytes!("../../../core/tests/files/note.docx"));
    assert!(browser.problem(&json!({"ask": "import", "name": "x", "into": into})).contains("not a PDF"));
    assert_eq!(browser.ok(&json!({"ask": "projects"}))["projects"], json!([]));

    // the refused one is forgotten: the next PDF is not glued to it
    browser.hand_over(&paper("The flow in narrow tubes was measured."));
    browser.ok(&json!({"ask": "import", "name": "Flow", "into": into}));

    // two projects of one name could not be told apart in the list
    browser.hand_over(&paper("Another paper about something else."));
    let refusal = browser.problem(&json!({"ask": "import", "name": "Other", "into": {"new": " my TREES "}}));
    assert!(refusal.contains("already"), "{refusal}");
    browser.hand_over(&paper("Another paper about something else."));
    let refusal = browser.problem(&json!({"ask": "import", "name": "Other", "into": {"project": "papers/flow"}}));
    assert!(refusal.contains("project"), "{refusal}");
    assert_eq!(bench.ok(&["list"], "").lines().count(), 2, "one paper and one project");
    assert!(browser.problem(&json!({"ask": "dance"})).contains("not understood"));
    assert!(browser.problem(&json!({"ask": "part", "data": "%%"})).contains("not understood"));
}

#[test]
fn the_browsers_of_this_computer_learn_where_the_program_is() {
    let bench = Bench::new();
    let home = bench.folder.path();
    let support =
        if cfg!(target_os = "macos") { "Library/Application Support/Google/Chrome" } else { ".config/google-chrome" };
    let brave = if cfg!(target_os = "macos") {
        "Library/Application Support/BraveSoftware/Brave-Browser"
    } else {
        ".config/BraveSoftware/Brave-Browser"
    };
    let hosts = "NativeMessagingHosts";
    let read = |folder: &Path| -> Option<Value> {
        let file = folder.join(hosts).join("io.github.deltabydelta.paperthread.json");
        std::fs::read(file).ok().map(|text| serde_json::from_slice(&text).unwrap())
    };
    let (good, said) = bench.run(&["connect"], "");
    assert!(!good && said.contains("Chrome"), "{said}");

    // Brave reads the folder of Chrome (Brave 1.101 on a Mac, tried on 2026-12-30), also where there is no Chrome
    std::fs::create_dir_all(home.join(brave)).unwrap();
    bench.ok(&["connect"], "");
    for folder in [support, brave] {
        let told = read(&home.join(folder)).expect(folder);
        assert_eq!(told["name"], "io.github.deltabydelta.paperthread");
        assert_eq!(told["type"], "stdio");
        assert_eq!(Path::new(told["path"].as_str().unwrap()), Path::new(PROGRAM).canonicalize().unwrap());
        assert!(told["allowed_origins"][0].as_str().unwrap().starts_with("chrome-extension://"));
    }
    let other = home.join("a browser of its own");
    bench.ok(&["connect", other.to_str().unwrap()], "");
    assert!(read(&other).is_some());
}
