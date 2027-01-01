//! The commands.
use crate::bench::*;
use crate::common::*;
use serde_json::json;
use std::process::Stdio;

#[test]
fn a_helper_can_work_with_the_commands_alone() {
    let bench = Bench::new();
    let paper = bench.paper();
    assert_eq!(paper, "papers/smith-2020");
    assert!(bench.ok(&["list"], "").contains("papers/smith-2020  Smith 2020  (0 notes)"));

    let guide = bench.ok(&["guide", &paper], "");
    assert!(guide.contains(&format!("\"{}\"", bench.library.display())), "the folder has a space: {guide}");
    assert!(!guide.contains("{ref}") && !guide.contains("{call}") && !guide.contains("{loop}"));
    assert!(
        !guide.contains("{how}") && guide.contains("2 pages") && guide.contains("add papers/smith-2020"),
        "{guide}"
    );

    let text = bench.ok(&["text", &paper, "--pages", "2"], "");
    assert!(text.contains("=== page 2 of 2 (600 by 800 points) ===") && !text.contains("mmHg"));
    let found = bench.ok(&["find", &paper, "We assumed the narrowing was the same"], "");
    assert!(found.starts_with("page 2:") && found.contains("box: ["), "{found}");
    let (good, text) = bench.run(&["find", &paper, "We assumed the narrowing was different"], "");
    assert!(!good && text.starts_with("REFUSED: "), "{text}");

    let picture = bench.ok(&["picture", &paper, "1", "--box", "50", "280", "200", "330"], "");
    assert!(std::fs::read(picture.trim()).unwrap().starts_with(b"\x89PNG"));

    let missed = said_with(json!({"kind": "missed", "verdict": null}));
    let (good, text) = bench.run(&["add", &paper], &json!({"notes": [missed]}).to_string());
    assert!(!good && text.contains("The reader has not said yet"), "the reader speaks first: {text}");
    let added = bench.ok(&["add", &paper, "--reader-asked"], &json!({"notes": [missed]}).to_string());
    assert!(added.contains("SAVED n1  (page 1) The pressure went up"), "{added}");
    assert_eq!(bench.ok(&["check", &paper], ""), "All 1 links hold.\n");
    assert!(bench.ok(&["notes", &paper], "").contains("It rose by 1.5 mmHg."));
    assert!(bench.ok(&["ideas"], "").contains("empty"));
}

#[test]
fn words_from_a_chat_reach_the_helper() {
    let bench = Bench::new();
    let paper = bench.paper();
    bench.say(&paper, "It rose by one and a half.");
    assert!(bench.ok(&["wait", &paper, "--seconds", "1"], "").contains("It rose by one and a half."));
    assert!(
        !bench.ok(&["guide", &paper], "").contains(&format!("say {paper}")),
        "a helper never speaks for the reader"
    );
    assert!(!bench.run(&["say", &paper], "  ").0);
}

#[test]
fn an_unreadable_request_is_refused_in_plain_words() {
    let bench = Bench::new();
    let paper = bench.paper();
    let (good, text) = bench.run(&["add", &paper], "{notes: 3");
    assert!(!good && text.contains("The JSON could not be read"), "{text}");
    let (good, text) = bench.run(&["notes", "papers/nothing"], "");
    assert!(!good && text.starts_with("REFUSED"), "{text}");
    let (good, text) = bench.run(&["engine", "use", "magic"], "");
    assert!(!good && text.contains("no engine magic"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_reader_of_the_output_may_leave_early() {
    let bench = Bench::new();
    let mut child = bench.command(&["engine"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());
    let done = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&done.stderr), "");
}

#[test]
fn the_dictionary_explains_words_without_a_model() {
    let bench = Bench::new();
    let text = bench.ok(&["define", "cardiac output"], "");
    assert!(
        text.contains("cardiac output")
            && text.contains("noun: the amount of blood pumped")
            && text.contains("心输出量"),
        "{text}"
    );
    let text = bench.ok(&["define", "xqzt", "vessels"], "");
    assert!(text.contains("vessel") && text.contains("Not in the dictionary: xqzt"), "{text}");

    let pages = bench.pages();
    let found = pages.done("/api/dictionary", json!({"words": "perfusions"}));
    assert_eq!(found["entries"][0]["word"], "perfusion");
    assert_eq!(found["entries"][0]["meanings"][0]["kind"], "noun");
    assert_eq!(pages.post("/api/dictionary", json!({"words": 3})).0, 400);
}
