//! The tools of a model, over the Model Context Protocol.
use crate::bench::*;
use crate::common::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};

/// Speaks with `paperthread tools` as a program that hosts a model does.
pub struct Host {
    child: Child,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
    count: u64,
}

impl Host {
    pub fn new(bench: &Bench, reading: &str) -> Self {
        Self::with(bench, reading, &[])
    }

    pub fn with(bench: &Bench, reading: &str, env: &[(&str, &str)]) -> Self {
        let mut command = bench.command(&["tools", reading]);
        command.envs(env.iter().copied()).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Self { child, lines, count: 0 }
    }

    fn send(&mut self, method: &str, params: Value) -> u64 {
        self.count += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.count, "method": method, "params": params});
        writeln!(self.child.stdin.as_mut().unwrap(), "{request}").unwrap();
        self.count
    }

    fn next(&mut self) -> Value {
        serde_json::from_str(&self.lines.next().expect("an answer").unwrap()).unwrap()
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        let answer = self.next();
        assert_eq!(answer["id"], id);
        answer
    }

    /// All tools with their arguments.
    pub fn list(&mut self) -> Vec<Value> {
        self.ask("tools/list", json!({}))["result"]["tools"].as_array().unwrap().clone()
    }

    /// The host closes the conversation, and the program ends.
    pub fn end(mut self) {
        drop(self.child.stdin.take());
        assert!(self.child.wait().unwrap().success());
    }

    /// The text of a tool's answer, and whether it was refused.
    pub fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let answer = self.ask("tools/call", json!({"name": name, "arguments": arguments}));
        let result = &answer["result"];
        (result["content"][0]["text"].as_str().unwrap_or_default().to_owned(), result["isError"] == true)
    }
}

#[test]
fn a_model_gets_the_same_actions_as_tools() {
    let bench = Bench::new();
    let paper = bench.paper();
    let mut host = Host::new(&bench, &paper);
    let hello = host.ask("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}}));
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    writeln!(host.child.stdin.as_mut().unwrap(), r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#)
        .unwrap();

    let tools = host.ask("tools/list", json!({}));
    let tools = tools["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(names.contains(&"picture") && !names.contains(&"search"), "a paper needs no search: {names:?}");
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object"));

    let (guide, _) = host.tool("guide", json!({}));
    assert!(guide.contains("are tools that you have") && !guide.contains("standard input"), "{guide}");
    assert!(!guide.contains("{ref}") && !guide.contains("{how}"));
    assert!(host.tool("text", json!({"pages": "2"})).0.contains("=== page 2 of 2"));

    bench.say(&paper, "It rose.");
    assert!(host.tool("wait", json!({})).0.contains("It rose."));
    let (text, refused) = host.tool("add", json!({"notes": [said_with(json!({"points": []}))]}));
    assert!(refused && text.starts_with("REFUSED: "), "{text}");
    let (text, refused) = host.tool("add", json!({"notes": [said()]}));
    assert!(!refused && text.contains("SAVED n1"), "{text}");
    assert_eq!(host.tool("reply", json!({"text": "Yes, see n1."})).0, "SENT. Wait again.");
    assert!(host.tool("reply", json!({})).1, "a missing argument is named");
    assert!(host.tool("shell", json!({"command": "ls"})).1);
    assert!(bench.ok(&["notes", &paper], "").contains("Yes, see n1."));

    let picture = host.ask("tools/call", json!({"name": "picture", "arguments": {"page": 1}}));
    assert_eq!(picture["result"]["content"][0]["mimeType"], "image/png");
    assert_eq!(host.ask("something/else", json!({}))["error"]["code"], -32601);
    drop(host.child.stdin.take());
    assert!(host.child.wait().unwrap().success());
}

#[test]
fn waiting_for_the_reader_does_not_block_the_other_tools() {
    let bench = Bench::new();
    let paper = bench.paper();
    let mut host = Host::new(&bench, &paper);
    let waiting = host.send("tools/call", json!({"name": "wait", "arguments": {}}));
    assert!(host.tool("notes", json!({})).0.contains("Smith 2020"));
    bench.say(&paper, "Hello there.");
    let heard = host.next();
    assert_eq!(heard["id"], waiting);
    assert!(heard["result"]["content"][0]["text"].as_str().unwrap().contains("Hello there."));
    drop(host.child.stdin.take());
    host.child.wait().unwrap();
}

#[test]
fn words_that_the_helper_saw_in_the_notes_are_not_handed_over_again() {
    let bench = Bench::new();
    let paper = bench.paper();
    bench.say(&paper, "It rose.");
    let mut host = Host::new(&bench, &paper);
    assert!(host.tool("notes", json!({})).0.contains("It rose."));
    host.tool("reply", json!({"text": "Yes."}));
    bench.ok(&["say", &paper], "And then it fell.");
    let heard = host.tool("wait", json!({})).0;
    assert!(heard.contains("And then it fell.") && !heard.contains("It rose."), "{heard}");
    drop(host.child.stdin.take());
    host.child.wait().unwrap();
}

#[test]
fn the_newer_form_of_the_protocol_is_answered_too() {
    let bench = Bench::new();
    let paper = bench.paper();
    let mut host = Host::new(&bench, &paper);
    let meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28"});
    let found = host.ask("server/discover", json!({"_meta": meta}));
    assert_eq!(found["result"]["supportedVersions"][0], "2026-07-28");
    let tools = host.ask("tools/list", json!({"_meta": meta}));
    assert_eq!((&tools["result"]["resultType"], &tools["result"]["ttlMs"]), (&json!("complete"), &json!(0)));
    let old = host.ask("tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2031-01-01"}}));
    assert_eq!(old["error"]["code"], -32022, "a version that nobody knows yet: {old}");
    drop(host.child.stdin.take());
    host.child.wait().unwrap();
}
