//! Helpers that start, end and fail.
use crate::bench::*;
use serde_json::{Value, json};
use std::time::Duration;

/// Waits, answers once for each time it hears words, and ends as told. $1 is the program and $2 the library.
#[cfg(unix)]
const ROBOT: &str = r#"
R=$(pwd); R=$(basename "$(dirname "$R")")/$(basename "$R")
while true; do
  heard=$("$1" --library "$2" wait "$R" --seconds 2) || exit 1 # the test is over and its library is gone
  case "$heard" in
    *"READER WRITES"*) echo "I heard you." | "$1" --library "$2" reply "$R";;
  esac
  case "$heard" in *"IS DONE"*|STOP*) exit 0;; esac
done
"#;

#[cfg(unix)]
#[test]
fn a_helper_starts_with_the_paper_and_ends_when_the_reader_is_done() {
    let bench = Bench::new();
    bench.engine(ROBOT);
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let api = format!("/api/{path}");
    let state = pages.until(&api, "waiting", |s| s["talk"]["state"] == "waiting");
    assert_eq!(state["engine"]["name"], "Robo");
    pages.done(&format!("{api}/say"), json!({"text": "Small vessels matter."}));
    let state = pages.until(&api, "the answer", |s| s["talk"]["messages"].as_array().unwrap().len() == 2);
    assert_eq!(state["talk"]["messages"][1]["by"], "Robo");
    pages.done(&format!("{api}/done"), json!({}));
    let state = pages.until(&api, "the end", |s| s["talk"]["running"] == false);
    assert_eq!((&state["talk"]["state"], &state["talk"]["trouble"]), (&json!("done"), &Value::Null));
}

#[cfg(unix)]
#[test]
fn a_helper_that_fails_says_why_and_can_be_started_again() {
    let bench = Bench::new();
    bench.engine("echo 'Please log in first' >&2; exit 3");
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let api = format!("/api/{path}");
    let state = pages.until(&api, "the reason", |s| !s["talk"]["trouble"].is_null());
    assert_eq!((&state["talk"]["trouble"], &state["talk"]["state"]), (&json!("Please log in first"), &json!("none")));
    bench.engine(ROBOT);
    pages.done(&format!("{api}/begin"), json!({}));
    let state = pages.until(&api, "waiting", |s| s["talk"]["state"] == "waiting");
    assert_eq!(state["talk"]["trouble"], Value::Null);
    pages.done(&format!("{api}/done"), json!({}));
}

#[cfg(unix)]
#[test]
fn an_engine_that_is_not_there_is_named() {
    let bench = Bench::new();
    bench.ok(&["engine", "set", "--name", "Ghost", "--", "no-such-program", "{prompt}"], "");
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let state = pages.json(&format!("/api/{path}"));
    assert!(state["talk"]["trouble"].as_str().unwrap().contains("no-such-program is not installed"), "{state:#}");
}

#[cfg(unix)]
#[test]
fn words_after_the_end_go_to_a_new_helper() {
    let bench = Bench::new();
    // it still works for a moment after the reader is done, as a real one does
    let robot = ROBOT.replace(r#"*"IS DONE"*|STOP*) exit 0;;"#, r#"*"IS DONE"*) sleep 2; exit 0;; STOP*) exit 0;;"#);
    bench.engine(&format!("echo in >> ../../starts; trap 'echo out >> ../../starts' EXIT; {robot}"));
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let api = format!("/api/{path}");
    pages.until(&api, "waiting", |s| s["talk"]["state"] == "waiting");
    pages.done(&format!("{api}/done"), json!({}));
    std::thread::sleep(Duration::from_millis(800));
    let state = pages.done(&format!("{api}/say"), json!({"text": "One more thing."}));
    assert_eq!(state["talk"]["running"], true, "the old one is still at work");
    let state = pages.until(&api, "the answer", |s| s["talk"]["messages"].as_array().unwrap().len() == 2);
    assert_eq!(state["talk"]["trouble"], Value::Null);
    let order = std::fs::read_to_string(bench.library.join("starts")).unwrap();
    assert_eq!(order, "in\nout\nin\n", "never two at once");
    pages.done(&format!("{api}/done"), json!({}));
}

#[cfg(unix)]
#[test]
fn a_helper_that_leaves_words_unanswered_is_not_started_again_and_again() {
    let bench = Bench::new();
    let script =
        ROBOT.replace(r#"echo "I heard you." | "$1" --library "$2" reply "$R""#, "echo 'I am out of money'; exit 0");
    bench.engine(&format!("echo x >> ../../starts; {script}"));
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let api = format!("/api/{path}");
    pages.done(&format!("{api}/say"), json!({"text": "Hello."}));
    let state = pages.until(&api, "the reason", |s| !s["talk"]["trouble"].is_null());
    assert_eq!(state["talk"]["trouble"], "I am out of money");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(std::fs::read_to_string(bench.library.join("starts")).unwrap(), "x\n");
}

#[cfg(unix)]
#[test]
fn a_helper_that_never_listens_shows_what_it_said() {
    let bench = Bench::new();
    bench.engine("echo 'I cannot run commands here.'");
    let pages = bench.pages();
    let path = pages.done("/api/topic", json!({"title": "Vessels"}))["path"].as_str().unwrap().to_owned();
    let state = pages.until(&format!("/api/{path}"), "the reason", |s| !s["talk"]["trouble"].is_null());
    assert_eq!(state["talk"]["trouble"], "I cannot run commands here.");
}
