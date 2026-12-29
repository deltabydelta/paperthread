//! A model that is only an address.
use crate::bench::*;
use crate::common::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};

/// A stand in for a model service. It answers with the given messages, one after another, and keeps what it was asked.
struct Service {
    url: String,
    asked: std::sync::mpsc::Receiver<(String, Value)>,
}

impl Service {
    fn new(answers: Vec<(u16, Value)>) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let (send, asked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut from = BufReader::new(stream.try_clone().unwrap());
                let mut head = String::new();
                while from.read_line(&mut head).unwrap() > 2 {}
                let length = head
                    .to_lowercase()
                    .split("content-length: ")
                    .nth(1)
                    .map(|t| t.lines().next().unwrap().trim().parse::<usize>().unwrap());
                let mut bytes = vec![0; length.unwrap()];
                from.read_exact(&mut bytes).unwrap();
                send.send((head, serde_json::from_slice(&bytes).unwrap())).ok();
                let body = body.to_string();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        Self { url, asked }
    }
}

fn says(content: Value, calls: &[(&str, Value)]) -> (u16, Value) {
    let calls: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(i, (name, arguments))| {
            json!({"id": format!("call_{i}"), "type": "function",
                   "function": {"name": name, "arguments": arguments.to_string()}})
        })
        .collect();
    let mut message = json!({"role": "assistant", "content": content});
    if !calls.is_empty() {
        message["tool_calls"] = json!(calls);
    }
    (200, json!({"choices": [{"message": message}]}))
}

#[test]
fn a_model_that_is_only_an_address_can_help() {
    let bench = Bench::new();
    let paper = bench.paper();
    let service = Service::new(vec![
        says(Value::Null, &[("text", json!({"pages": "1-2"})), ("picture", json!({"page": 1}))]),
        (400, json!({"error": {"message": "this model has no eyes"}})),
        says(json!("I am ready."), &[]),
        says(Value::Null, &[("wait", json!({}))]),
        says(Value::Null, &[("add", json!({"notes": [said()]}))]),
        says(Value::Null, &[("reply", json!({"text": "Right, see n1."}))]),
        says(Value::Null, &[("wait", json!({}))]),
        says(json!("One note, all links hold."), &[]),
    ]);
    bench.ok(&["engine", "service", &service.url, "small-model", "--key"], "secret-7\n");
    assert!(
        !std::fs::read_to_string(bench.library.join("settings.json")).unwrap().contains("secret"),
        "not in the library"
    );

    let pages = bench.pages();
    let path = format!("/api/{paper}");
    pages.done(&format!("{path}/say"), json!({"text": "It rose by one and a half."}));
    pages.until(&path, "the answer", |s| s["talk"]["messages"].as_array().unwrap().len() == 2);
    pages.done(&format!("{path}/done"), json!({}));
    pages.until(&path, "the end", |s| s["talk"]["running"] == false);
    let state = pages.json(&path);
    assert_eq!((&state["talk"]["state"], &state["talk"]["trouble"]), (&json!("done"), &Value::Null), "{state:#}");
    assert_eq!(state["notes"][0]["by"], "small-model");

    let asked: Vec<(String, Value)> = service.asked.try_iter().collect();
    assert_eq!(asked.len(), 8);
    assert!(asked[0].0.to_lowercase().contains("authorization: bearer secret-7"), "{}", asked[0].0);
    assert_eq!(asked[0].1["model"], "small-model");
    assert!(asked[0].1["tools"].as_array().unwrap().iter().any(|t| t["function"]["name"] == "add"));
    let with_picture = asked[1].1["messages"].to_string();
    assert!(with_picture.contains("=== page 2 of 2") && with_picture.contains("data:image/png;base64,"));
    assert!(!asked[2].1["messages"].to_string().contains("base64"), "a model without eyes gets no pictures");
    let last = asked[3].1["messages"].as_array().unwrap().last().unwrap().clone();
    assert!(last["role"] == "user" && last["content"].as_str().unwrap().contains("wait"), "nobody sees it: {last}");
}

#[test]
fn what_a_service_complains_about_is_shown() {
    let bench = Bench::new();
    let paper = bench.paper();
    let service = Service::new(vec![(401, json!({"error": {"message": "This key is not valid."}}))]);
    bench.ok(&["engine", "service", &service.url, "m"], "");
    let pages = bench.pages();
    pages.done(&format!("/api/{paper}/begin"), json!({}));
    let state = pages.until(&format!("/api/{paper}"), "trouble", |s| !s["talk"]["trouble"].is_null());
    assert!(state["talk"]["trouble"].as_str().unwrap().contains("This key is not valid."), "{state:#}");
}

#[test]
fn a_service_can_be_chosen_on_the_page_and_its_key_stays_out_of_sight() {
    let bench = Bench::new();
    let pages = bench.pages();
    let order = json!({"engine": "service", "url": "https://models.example.org/v1", "model": "big", "key": "secret-8"});
    let state = pages.done("/api/engine", order);
    assert_eq!(state["service"], json!({"url": "https://models.example.org/v1", "model": "big", "key": true}));
    assert!(!state.to_string().contains("secret") && !bench.ok(&["engine"], "").contains("secret"));
    let open = json!({"engine": "service", "url": "http://models.example.org/v1", "model": "big", "key": "secret-9"});
    let (status, text) = pages.post("/api/engine", open);
    assert!(status == 400 && text.contains("https"), "a key does not travel in the open: {text}");
}
