//! The conversation between the page and the helper, and how a helper is started.
mod common;
use common::*;
use paperthread_core::engine::{Engine, PRESETS, Settings, call, preset};
use paperthread_core::talk::{Heard, State, Who};
use std::path::Path;
use std::time::Duration;

const NOW: Option<Duration> = Some(Duration::ZERO);

fn words(heard: Heard) -> (Vec<String>, bool) {
    match heard {
        Heard::Words { messages, done } => (messages.into_iter().map(|m| m.text).collect(), done),
        other => panic!("{other:?}"),
    }
}

#[test]
fn words_wait_for_the_helper_and_are_handed_over_until_answered() {
    let desk = desk();
    let talk = desk.paper().talk();
    assert_eq!(talk.state().unwrap(), State::None);
    talk.say("The pressure rose.\nIn all of them.").unwrap();
    talk.say("A second thought.").unwrap();
    assert!(talk.begin("Claude", true).unwrap());
    assert!(!talk.begin("Claude", true).unwrap(), "a second helper is not needed");
    assert_eq!(words(talk.wait(NOW).unwrap()).0, ["The pressure rose.\nIn all of them.", "A second thought."]);
    assert_eq!(talk.state().unwrap(), State::Working);
    assert_eq!(words(talk.wait(NOW).unwrap()).0.len(), 2, "a new helper gets the unanswered words again");
    talk.say("Said while the helper worked.").unwrap();
    let answer = talk.reply("I checked it, see n1.").unwrap();
    assert_eq!((answer.from, answer.by.as_deref()), (Who::Helper, Some("Claude")));
    assert_eq!(words(talk.wait(NOW).unwrap()).0, ["Said while the helper worked."]);
    talk.reply("Fine.").unwrap();
    assert!(matches!(talk.wait(NOW).unwrap(), Heard::Nothing { stop: false }));
    assert_eq!(talk.state().unwrap(), State::Waiting);
    assert!(talk.say("  ").is_err() && talk.reply("").is_err());
}

#[test]
fn a_waiting_helper_hears_words_at_once() {
    let desk = desk();
    let dir = desk.paper().dir;
    let waiting = {
        let dir = dir.clone();
        std::thread::spawn(move || {
            words(paperthread_core::talk::Talk::new(&dir).wait(Some(Duration::from_secs(20))).unwrap())
        })
    };
    std::thread::sleep(Duration::from_millis(600));
    paperthread_core::talk::Talk::new(&dir).say("Now.").unwrap();
    assert_eq!(waiting.join().unwrap(), (vec!["Now.".to_owned()], false));
}

#[test]
fn the_newest_helper_takes_over() {
    let desk = desk();
    let dir = desk.paper().dir;
    let old = {
        let dir = dir.clone();
        std::thread::spawn(move || paperthread_core::talk::Talk::new(&dir).wait(Some(Duration::from_secs(20))).unwrap())
    };
    std::thread::sleep(Duration::from_millis(600));
    assert!(matches!(paperthread_core::talk::Talk::new(&dir).wait(NOW).unwrap(), Heard::Nothing { .. }));
    let new = paperthread_core::talk::Talk::new(&dir).wait(Some(Duration::from_millis(900))).unwrap();
    assert!(matches!(new, Heard::Nothing { .. }));
    assert!(matches!(old.join().unwrap(), Heard::Replaced));
}

#[test]
fn done_ends_the_wait_and_later_a_new_helper_can_start() {
    let desk = desk();
    let talk = desk.paper().talk();
    talk.begin("Claude", true).unwrap();
    talk.say("One last thing.").unwrap();
    talk.finish().unwrap();
    assert_eq!(words(talk.wait(None).unwrap()), (vec!["One last thing.".to_owned()], true));
    talk.reply("Answered.").unwrap();
    assert_eq!(talk.state().unwrap(), State::Done, "an answer does not open it again");
    talk.lost().unwrap();
    assert_eq!(talk.state().unwrap(), State::Done);
    assert!(talk.begin("GPT", true).unwrap());
    assert_eq!(talk.name().unwrap().as_deref(), Some("GPT"));
}

#[test]
fn a_helper_without_a_sign_of_life_counts_as_gone() {
    let desk = desk();
    let paper = desk.paper();
    let old = paperthread_core::store::seconds() - 100.0;
    let file = |state: &str| {
        format!(
            r#"{{"state":"{state}","at":{old},"since":{old},"given":0,"token":"","name":"Claude","by_program":true}}"#
        )
    };
    std::fs::write(paper.dir.join("helper.json"), file("waiting")).unwrap();
    assert_eq!(paper.talk().state().unwrap(), State::None);
    std::fs::write(paper.dir.join("helper.json"), file("working")).unwrap();
    assert_eq!(paper.talk().state().unwrap(), State::Working, "reading a long paper takes time");
}

#[test]
fn a_helper_of_the_program_stops_when_the_reader_stays_away() {
    let desk = desk();
    let paper = desk.paper();
    let hour_ago = paperthread_core::store::seconds() - 3600.0;
    let file = |by_program: bool| {
        format!(
            r#"{{"state":"waiting","at":{hour_ago},"since":{hour_ago},"given":0,"token":"","name":"Claude","by_program":{by_program}}}"#
        )
    };
    std::fs::write(paper.dir.join("helper.json"), file(false)).unwrap();
    assert!(matches!(paper.talk().wait(NOW).unwrap(), Heard::Nothing { stop: false }), "a chat decides itself");
    std::fs::write(paper.dir.join("helper.json"), file(true)).unwrap();
    assert!(matches!(paper.talk().wait(NOW).unwrap(), Heard::Nothing { stop: true }));
    assert_eq!(paper.talk().state().unwrap(), State::None, "the next words start a new helper");
    assert!(!paper.talk().is_pending().unwrap());
    paper.talk().say("I am back.").unwrap();
    assert!(paper.talk().is_pending().unwrap());
}

#[test]
fn a_helper_that_was_ended_lets_go() {
    let desk = desk();
    let dir = desk.paper().dir;
    let orphan = {
        let dir = dir.clone();
        std::thread::spawn(move || paperthread_core::talk::Talk::new(&dir).wait(Some(Duration::from_secs(20))).unwrap())
    };
    std::thread::sleep(Duration::from_millis(600));
    paperthread_core::talk::Talk::new(&dir).lost().unwrap();
    assert!(matches!(orphan.join().unwrap(), Heard::Replaced));
    assert_eq!(paperthread_core::talk::Talk::new(&dir).state().unwrap(), State::None);
}

// ------------------------------------------------------------------------------ the engine

#[test]
fn any_command_can_be_the_helper() {
    let desk = desk();
    let paper = desk.paper();
    let shell = |script: &str| ["/bin/sh", "-c", script, "helper", "{prompt}", "{program}"].map(String::from).to_vec();
    let engine = Engine {
        name: "My model".into(),
        command: shell("printf '%s|%s|%s' \"$1\" \"$2\" \"$PWD\""),
        ..Engine::default()
    };
    engine.save(&desk.library.root).unwrap();
    assert_eq!(Engine::of(&desk.library.root).unwrap(), engine);
    let program = Path::new("/some where/paperthread");
    let status = engine.start(&desk.library.root, program, &paper).unwrap().wait().unwrap();
    assert!(status.success());
    let log = std::fs::read_to_string(paper.dir.join("helper.log")).unwrap();
    let [prompt, given, folder] = log.split('|').collect::<Vec<_>>()[..] else { panic!("{log}") };
    assert!(
        prompt.contains("\"/some where/paperthread\" --library") && prompt.ends_with("guide papers/my-paper-2025"),
        "{prompt}"
    );
    assert_eq!(given, "/some where/paperthread");
    assert_eq!(Path::new(folder), paper.dir.canonicalize().unwrap());
}

/// Every program that hosts a model wants to hear about the tools in its own way.
#[test]
fn the_tools_are_described_in_three_ways() {
    let desk = desk();
    let paper = desk.paper();
    let script = r#"printf '%s\n%s\n%s\n' "$1" "$2" "$3"; cat "$SETTINGS""#;
    let command = ["/bin/sh", "-c", script, "helper", "{prompt}", "{server}", "{server_toml}"];
    let engine = Engine {
        name: "x".into(),
        command: command.map(String::from).to_vec(),
        environment: [("SETTINGS".to_owned(), "{settings}".to_owned())].into(),
        ..Engine::default()
    };
    engine.start(&desk.library.root, Path::new("/a \"b\"/p"), &paper).unwrap().wait().unwrap();
    let log = std::fs::read_to_string(paper.dir.join("helper.log")).unwrap();
    let lines: Vec<&str> = log.splitn(4, '\n').collect();
    assert!(lines[0].contains("tool `guide`") && !lines[0].contains("--library"), "{log}");
    let server: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    let server = &server["mcpServers"]["paperthread"];
    assert_eq!(server["command"], "/a \"b\"/p");
    assert_eq!(server["args"][2], "tools");
    assert_eq!(server["args"][3], "papers/my-paper-2025");
    assert!(lines[2].starts_with(r#"{command="/a \"b\"/p",args=["--library","#), "{log}");
    let settings: serde_json::Value = serde_json::from_str(lines[3]).unwrap();
    assert_eq!(settings["mcpServers"]["paperthread"]["trust"], true);
    assert_eq!(settings["tools"]["core"], serde_json::json!([]), "a paper's helper has no other tools");
}

#[test]
fn a_model_can_be_just_an_address() {
    let desk = desk();
    let root = &desk.library.root;
    let service = Engine::service("https://models.example.org/v1/", "big-model").unwrap();
    service.save(root).unwrap();
    assert_eq!(service.name, "big-model");
    assert_eq!(service.address(), Some(("https://models.example.org/v1", "big-model")));
    assert_eq!(preset("claude").unwrap().engine().address(), None);
    assert!(refusal(Engine::service("models.example.org", "m")).contains("http"));
    assert!(refusal(Engine::service("https://models.example.org", " ")).contains("model"));
}

#[test]
fn choosing_an_engine_keeps_the_other_settings() {
    let desk = desk();
    let root = &desk.library.root;
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(root.join("settings.json"), r#"{"speech": ["listen", "{file}"], "browser": ["b", "{url}"]}"#)
        .unwrap();
    preset("codex").unwrap().engine().save(root).unwrap();
    let settings = Settings::load(root).unwrap();
    assert_eq!((settings.speech.len(), settings.browser.len()), (2, 2));
    assert_eq!(settings.engine.unwrap().name, "GPT");
}

#[test]
fn a_topic_can_have_its_own_command() {
    let desk = desk();
    let topic = desk.library.open_topic("Linear algebra").unwrap();
    let echo = |word: &str| ["/bin/echo", word, "{prompt}"].map(String::from).to_vec();
    let engine = Engine { name: "x".into(), command: echo("paper"), topic_command: echo("topic"), ..Engine::default() };
    engine.start(&desk.library.root, Path::new("p"), &topic).unwrap().wait().unwrap();
    assert!(std::fs::read_to_string(topic.dir.join("helper.log")).unwrap().starts_with("topic"));
}

#[test]
fn a_wrong_engine_is_refused() {
    let desk = desk();
    let root = &desk.library.root;
    let engine = |name: &str, command: &[&str]| Engine {
        name: name.into(),
        command: command.iter().map(ToString::to_string).collect(),
        ..Engine::default()
    };
    assert!(refusal(engine("x", &["tool"]).save(root)).contains("{prompt}"));
    assert!(refusal(engine(" ", &["tool", "{prompt}"]).save(root)).contains("name"));
    assert!(engine("By hand", &[]).save(root).is_ok());
    let missing = engine("x", &["no-such-program-anywhere", "{prompt}"]);
    assert!(refusal(missing.start(root, Path::new("p"), &desk.paper())).contains("not installed"));
}

#[test]
fn the_presets_are_complete() {
    for p in &PRESETS {
        let engine = p.engine();
        assert!(engine.save(desk().library.root.as_path()).is_ok(), "{}", p.key);
    }
    let claude = preset("claude").unwrap().engine();
    assert!(!claude.command.iter().any(|a| a.contains("Web")), "a paper's helper has no way to the web");
    assert!(!claude.command.iter().any(|a| a.contains("Bash")), "nor to other programs");
    assert!(!claude.command.iter().any(|a| a == "--safe-mode"), "that takes away the tools too");
    assert!(claude.topic_command.iter().any(|a| a == "WebSearch"));
    assert!(preset("nothing").is_none());
}

#[test]
fn the_call_quotes_folders_with_spaces() {
    assert_eq!(call(Path::new("/a/b"), Path::new("/c d/p")), "\"/c d/p\" --library /a/b");
}
