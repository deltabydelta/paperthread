//! What the pages ask for.
use crate::bench::*;
use crate::common::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};

#[test]
fn a_file_can_be_dropped_on_the_page() {
    let bench = Bench::new();
    let pages = bench.pages();
    let send = |kind: &str, bytes: &[u8]| {
        let url = format!("{}/api/open?name=My%20Paper.pdf", pages.base);
        let sent = pages.agent.post(url).header("cookie", pages.cookie()).header("origin", &pages.base);
        sent.header("content-type", kind).send(bytes).unwrap()
    };
    let mut answer = send("application/octet-stream", &pdf(&[page(PAGE_1)]));
    assert_eq!(answer.body_mut().read_json::<Value>().unwrap()["path"], "papers/my-paper");
    assert_eq!(send("text/plain", b"hello").status(), 400);
    assert_eq!(send("application/octet-stream", b"not a pdf").status(), 400);
    assert!(bench.library.join("papers/my-paper/paper.pdf").is_file());
}

#[test]
fn a_text_can_be_added_to_a_paper_and_both_show_the_link() {
    let bench = Bench::new();
    let paper = bench.paper();
    let pages = bench.pages();
    let (status, answer) = pages.attach(&paper, "?name=Pasted%20words.txt", b"These five words were pasted.");
    assert_eq!(status, 200, "{answer}");
    let text = serde_json::from_str::<Value>(&answer).unwrap()["path"].as_str().unwrap().to_owned();
    assert_eq!(text, "papers/pasted-words");
    let beside = |of: &str| pages.json(&format!("/api/{of}/references"))["beside"][0]["path"].clone();
    assert_eq!((beside(&paper), beside(&text)), (json!(text), json!(paper)));
    // the page says what the PDF was made from
    let made = |of: &str| pages.json(&format!("/api/{of}"))["reading"]["made_from"].clone();
    assert_eq!((made(&text), made(&paper)), (json!("Pasted words.txt"), Value::Null));
    pages.done(&format!("/api/{text}/references/apart"), json!({"path": paper}));
    assert_eq!((beside(&paper), beside(&text)), (Value::Null, Value::Null));
}

#[test]
fn the_web_can_be_searched_from_a_paper_and_from_the_start_page() {
    let bench = Bench::new();
    let paper = bench.paper();
    let pages = bench.pages();
    let beside = format!("/api/{paper}/references/visit");
    // without a window the page opens the address itself
    for path in [beside.as_str(), "/api/visit"] {
        assert_eq!(pages.done(path, json!({"words": ""}))["url"], "https://scholar.google.com/", "{path}");
        assert_eq!(
            pages.done(path, json!({"words": "focal loss"}))["url"],
            "https://scholar.google.com/scholar?q=focal+loss"
        );
    }
    // the reader chose the other site
    std::fs::write(bench.library.join("settings.json"), r#"{"search": "google"}"#).unwrap();
    for path in [beside.as_str(), "/api/visit"] {
        assert_eq!(pages.done(path, json!({"words": ""}))["url"], "https://www.google.com/", "{path}");
        assert_eq!(
            pages.done(path, json!({"words": "focal loss"}))["url"],
            "https://www.google.com/search?q=focal+loss"
        );
    }
}

#[test]
fn the_reader_has_keys_of_their_own() {
    let bench = Bench::new();
    std::fs::create_dir_all(&bench.library).unwrap();
    std::fs::write(bench.library.join("settings.json"), r#"{"search": "google"}"#).unwrap();
    let pages = bench.pages();
    let kept = || pages.json("/api/shortcuts");
    assert_eq!(kept(), json!({}));
    let own = json!({"link": "mod+k", "pen": ""});
    assert_eq!(pages.done("/api/shortcuts", own.clone()), own);
    assert_eq!(kept(), own);
    let file = std::fs::read_to_string(bench.library.join("settings.json")).unwrap();
    assert!(file.contains("google"), "the other settings stay: {file}");
    let long = "x".repeat(41);
    for wrong in [json!({"Link it": "mod+k"}), json!({"link": long}), json!({"link": 5}), json!(["link"])] {
        assert_eq!(pages.post("/api/shortcuts", wrong.clone()).0, 400, "{wrong}");
    }
    assert_eq!(kept(), own);
    // back to how it was at the beginning
    assert_eq!(pages.done("/api/shortcuts", json!({})), json!({}));
    assert!(!std::fs::read_to_string(bench.library.join("settings.json")).unwrap().contains("shortcuts"));
}

#[test]
fn an_idea_travels_from_the_talk_to_the_map() {
    let bench = Bench::new();
    let paper = bench.paper();
    let pages = bench.pages();
    let api = format!("/api/{paper}");
    pages.done(&format!("{api}/say"), json!({"text": "The pressure rose after the operation."}));
    assert!(bench.ok(&["wait", &paper, "--seconds", "5"], "").contains("[m1] The pressure rose after the operation."));
    bench.ok(&["add", &paper], &json!({"notes": [said()]}).to_string());
    bench.ok(&["reply", &paper], "That holds, see n1.");
    let proposal = json!({"ideas": [
        {"title": "Pressure after surgery", "words": "The pressure rose after the operation.", "notes": ["n1"],
         "questions": ["Why?"]}]});
    bench.ok(&["propose", &paper], &proposal.to_string());

    let state = pages.json(&api);
    assert_eq!(state["notes"][0]["heading"], "The pressure went up");
    assert_eq!(state["talk"]["messages"][1]["text"], "That holds, see n1.");
    let id = state["proposals"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(pages.json("/api/overview")["readings"][0]["waiting"], 1);
    let after =
        pages.done(&format!("{api}/keep"), json!({"id": id, "words": "It went up after surgery.", "links": []}));
    assert_eq!(after["proposals"], json!([]));
    assert_eq!(after["ideas"][0]["title"], "Pressure after surgery");

    let map = pages.json("/api/overview");
    let idea = &map["ideas"][0];
    assert_eq!(idea["entries"][0]["words"], "It went up after surgery.");
    assert_eq!(idea["entries"][0]["checks"][0]["verdict"], "correct");
    let name = idea["name"].as_str().unwrap();
    let map = pages.done(&format!("/api/ideas/{name}/reword"), json!({"words": "It always goes up."}));
    assert_eq!(map["ideas"][0]["entries"].as_array().unwrap().len(), 2);
    pages.done("/api/map", json!({name: [10.5, -3.0]}));
    assert_eq!(pages.json("/api/map")[name], json!([10.5, -3.0]));
    let map = pages.done(&format!("/api/ideas/{name}/remove"), json!({}));
    assert_eq!(map["ideas"], json!([]));
}

#[test]
fn a_topic_opens_and_finishes_and_goes_on() {
    let bench = Bench::new();
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Linear algebra"}))["path"].as_str().unwrap().to_owned();
    assert_eq!(path, "topics/linear-algebra");
    assert!(bench.ok(&["guide", &path], "").contains("**Linear algebra**"));
    let api = format!("/api/{path}");
    assert_eq!(pages.done(&format!("{api}/done"), json!({}))["talk"]["state"], "done");
    pages.done(&format!("{api}/say"), json!({"text": "One more thing."}));
    assert!(bench.ok(&["wait", &path, "--seconds", "5"], "").contains("One more thing."));
    assert_eq!(pages.post(&format!("{api}/explode"), json!({})).0, 400);
    assert_eq!(pages.post("/api/topic", json!({"title": "  "})).0, 400);
}

#[test]
fn the_engine_can_be_chosen_on_the_page() {
    let bench = Bench::new();
    let pages = bench.pages();
    let chosen =
        |v: &Value| v["known"].as_array().unwrap().iter().find(|k| k["chosen"] == true).unwrap()["key"].clone();
    assert_eq!(chosen(&pages.json("/api/engine")), "chat");
    assert_eq!(chosen(&pages.done("/api/engine", json!({"engine": "codex"}))), "codex");
    assert!(bench.ok(&["engine"], "").starts_with("In use: GPT"));
    assert_eq!(pages.post("/api/engine", json!({"engine": "rm -rf"})).0, 400);
    assert_eq!(pages.json("/api/engine")["local"], json!([]));
}

/// Answers as Ollama does, with one model that can use tools and one that cannot.
fn ollama(listener: std::net::TcpListener) {
    let model = |name: &str, can: &[&str]| json!({"name": name, "capabilities": can});
    let models = json!({"models": [model("small:2b", &["completion", "tools"]), model("embed", &["embedding"])]});
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert!(line.starts_with("GET /api/tags "), "{line}");
        let body = models.to_string();
        write!(stream, "HTTP/1.1 200 X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
    }
}

#[test]
fn the_models_of_this_computer_can_be_chosen_by_name() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || ollama(listener));
    let bench = Bench::new();
    let pages = bench.pages_with(&[("OLLAMA_HOST", &host)]);
    let url = format!("http://{host}/v1");
    let local = |chosen: bool| json!([{"name": "small:2b", "url": url, "chosen": chosen}]);
    assert_eq!(pages.json("/api/engine")["local"], local(false), "only models that can use tools are offered");
    let now = pages.done("/api/engine", json!({"engine": "service", "url": url, "model": "small:2b"}));
    assert_eq!(now["local"], local(true));
}

#[cfg(unix)]
#[test]
fn a_sleeping_ollama_is_started_when_the_reader_wants_it() {
    use std::os::unix::fs::PermissionsExt;
    let bench = Bench::new();
    let folder = bench.folder.path().join("programs");
    std::fs::create_dir(&folder).unwrap();
    let started = folder.join("started");
    let script = format!(
        "#!/bin/sh\necho \"$1 $OLLAMA_CONTEXT_LENGTH\" > '{0}.new'; mv '{0}.new' '{0}'; sleep 20\n",
        started.display()
    );
    std::fs::write(folder.join("ollama"), script).unwrap();
    std::fs::set_permissions(folder.join("ollama"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let host = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let path = format!("{}:{}", folder.display(), std::env::var("PATH").unwrap());
    let pages = bench.pages_with(&[("OLLAMA_HOST", &host), ("PATH", &path)]);
    let before = pages.json("/api/engine");
    assert_eq!((&before["local"], &before["asleep"]), (&json!([]), &json!(true)));
    assert!(!started.exists(), "nothing starts by itself");
    std::thread::spawn({
        let started = started.clone();
        move || {
            while !started.exists() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            ollama(std::net::TcpListener::bind(host).unwrap());
        }
    });
    let now = pages.done("/api/engine", json!({"engine": "wake"}));
    assert_eq!((&now["local"][0]["name"], &now["asleep"]), (&json!("small:2b"), &json!(false)));
    assert_eq!(std::fs::read_to_string(started).unwrap(), "serve 32768\n");
}
