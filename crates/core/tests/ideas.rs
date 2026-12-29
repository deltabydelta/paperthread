//! Topics, sources, ideas and their links.
mod common;
use common::*;
use paperthread_core::ideas::Answer;
use paperthread_core::notes::Verdict;
use paperthread_core::{Library, Reading};
use serde_json::{Value, json};

fn idea(title: &str, words: &str, links: Value) -> Value {
    json!({"title": title, "words": words, "notes": ["n1"], "links": links})
}

/// A paper about which the reader has said something that is checked.
fn talked(desk: &Desk) -> Reading {
    let paper = desk.paper();
    paper.talk().say("The pressure went up in everyone after the operation, by a small amount.").unwrap();
    paper.add_notes(said(), false).unwrap();
    paper
}

fn keep_all(library: &Library, reading: &Reading) -> Vec<String> {
    let ideas = library.ideas();
    let open = ideas.proposals(reading).unwrap().into_iter().filter(|p| p.answer == Answer::Open);
    open.map(|p| {
        let links: Vec<String> = p.links.iter().map(|l| l.to.clone()).collect();
        ideas.keep(reading, &p.id, &p.words, &links).unwrap()
    })
    .collect()
}

#[test]
fn a_kept_proposal_becomes_an_idea_with_its_check() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    let warnings = ideas
        .propose(
            &paper,
            json!({"ideas": [idea("Pressure after surgery", "The pressure went up in everyone.", json!([]))]}),
        )
        .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(ideas.all().unwrap().is_empty(), "a proposal alone changes nothing");
    assert_eq!(desk.library.overview().unwrap().readings[0].waiting, 1);
    assert_eq!(ideas.keep(&paper, "p1", "The pressure went up a little.", &[]).unwrap(), "pressure-after-surgery");
    let all = desk.library.overview().unwrap();
    assert_eq!(all.readings[0].waiting, 0);
    let entry = &all.ideas[0].entries[0];
    assert_eq!(entry.words, "The pressure went up a little.", "the reader's correction counts");
    assert_eq!(entry.source.as_deref(), Some("papers/my-paper-2025"));
    assert_eq!((entry.checks[0].note.as_str(), entry.checks[0].verdict), ("n1", Some(Verdict::Correct)));
    assert!(refusal(ideas.keep(&paper, "p1", "Again.", &[])).contains("already"));
}

#[test]
fn a_proposal_left_out_changes_nothing() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    ideas.propose(&paper, idea("Pressure", "The pressure went up.", json!([]))).unwrap();
    ideas.leave_out(&paper, "p1").unwrap();
    assert!(ideas.all().unwrap().is_empty());
    assert!(ideas.keep(&paper, "p1", "x", &[]).is_err());
}

#[test]
fn a_proposal_must_rest_on_what_the_reader_said() {
    let desk = desk();
    let paper = talked(&desk);
    paper
        .add_notes(
            json!({"kind": "missed", "heading": "An assumption", "points": [
        {"text": "Both lungs are treated alike.", "quotes": ["the narrowing was the same in both lungs"]}]}),
            false,
        )
        .unwrap();
    let ideas = desk.library.ideas();
    let with = |change: Value| {
        let mut one = idea("Pressure", "The pressure went up.", json!([]));
        one.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        refusal(ideas.propose(&paper, one))
    };
    assert!(with(json!({"notes": ["n2"]})).contains("nothing the reader said"));
    assert!(with(json!({"notes": ["n7"]})).contains("n7"));
    assert!(with(json!({"title": " "})).contains("title"));
    assert!(with(json!({"words": ""})).contains("words"));
    assert!(with(json!({"links": [{"to": "Nowhere", "why": "x"}]})).contains("Nowhere"));
    assert!(with(json!({"links": [{"to": "pressure", "why": "x"}]})).contains("itself"));
    assert!(ideas.proposals(&paper).unwrap().is_empty());
}

#[test]
fn words_the_reader_never_used_are_reported() {
    let desk = desk();
    let paper = talked(&desk);
    let words = "The pressures went up because of distal arteriopathy.";
    let warnings = desk.library.ideas().propose(&paper, idea("Pressure", words, json!([]))).unwrap();
    assert!(warnings[0].contains("distal") && warnings[0].contains("arteriopathy"), "{warnings:?}");
    assert!(!warnings[0].contains("pressures"), "another ending is the same word");
}

#[test]
fn new_proposals_replace_the_unanswered_ones_only() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    let propose = |title: &str| ideas.propose(&paper, idea(title, "The pressure went up.", json!([]))).unwrap();
    propose("First");
    ideas.leave_out(&paper, "p1").unwrap();
    propose("Second");
    propose("Third");
    let list: Vec<_> = ideas.proposals(&paper).unwrap().into_iter().map(|p| (p.id, p.title, p.answer)).collect();
    assert_eq!(list, [("p1".into(), "First".into(), Answer::LeftOut), ("p2".into(), "Third".into(), Answer::Open)]);
}

#[test]
fn an_idea_grows_and_keeps_its_earlier_words() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    ideas.propose(&paper, idea("Pressure", "The pressure went up.", json!([]))).unwrap();
    keep_all(&desk.library, &paper);
    ideas.propose(&paper, idea("Pressure", "The pressure went up by a small amount.", json!([]))).unwrap();
    keep_all(&desk.library, &paper);
    ideas.reword("pressure", "It rose, but only a little.").unwrap();
    ideas.reword("pressure", "It rose, but only a little.").unwrap(); // the same words are no change
    let all = desk.library.overview().unwrap();
    let words: Vec<&str> = all.ideas[0].entries.iter().map(|e| e.words.as_str()).collect();
    assert_eq!(
        words,
        ["It rose, but only a little.", "The pressure went up by a small amount.", "The pressure went up."]
    );
    assert!(all.ideas[0].entries[0].source.is_none(), "nobody has checked the reader's own new words");
    assert!(ideas.reword("nothing", "x").is_err() && ideas.reword("pressure", "  ").is_err());
}

#[test]
fn links_carry_a_reason_and_count_for_both_ideas() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    let why = "both are about the operation";
    ideas
        .propose(
            &paper,
            json!([
                idea(
                    "Pressure",
                    "The pressure went up.",
                    json!([{"to": "Surgery", "why": why}, {"to": "Amount", "why": "size"}])
                ),
                idea("Surgery", "The operation was done in everyone.", json!([])),
                idea("Amount", "It was a small amount.", json!([]))
            ]),
        )
        .unwrap();
    ideas.keep(&paper, "p1", "The pressure went up.", &["Surgery".into()]).unwrap(); // the second link is not wanted
    let links = |name: &str| {
        let all = desk.library.overview().unwrap();
        let card = all.ideas.iter().find(|i| i.name == name).unwrap();
        card.links.iter().map(|l| (l.to.clone(), l.why.clone())).collect::<Vec<_>>()
    };
    assert!(links("pressure").is_empty(), "the other idea is not kept yet, so there is nothing to link to");
    ideas.keep(&paper, "p2", "The operation was done in everyone.", &[]).unwrap();
    assert_eq!(links("pressure"), [("surgery".into(), why.into())]);
    let page =
        |title: &str| std::fs::read_to_string(desk.library.root.join("ideas").join(format!("{title}.md"))).unwrap();
    assert!(page("Pressure").contains(&format!("[[Surgery]]: {why}")), "{}", page("Pressure"));
    assert!(page("Surgery").contains(&format!("[[Pressure]]: {why}")), "{}", page("Surgery"));
    // the same pair linked from the other side has one link with the new reason
    ideas.link("surgery", "pressure", "the operation raised it").unwrap();
    assert!(links("pressure").is_empty());
    assert_eq!(links("surgery"), [("pressure".into(), "the operation raised it".into())]);
    ideas.unlink("pressure", "surgery").unwrap();
    assert!(links("surgery").is_empty() && !page("Pressure").contains("Surgery"));
    assert!(ideas.link("surgery", "surgery", "x").is_err() && ideas.link("surgery", "nothing", "x").is_err());
}

#[test]
fn a_removed_idea_can_be_found_again_and_leaves_no_dead_link() {
    let desk = desk();
    let paper = talked(&desk);
    let ideas = desk.library.ideas();
    ideas
        .propose(
            &paper,
            json!([
                idea("Pressure", "The pressure went up.", json!([{"to": "Surgery", "why": "cause"}])),
                idea("Surgery", "The operation.", json!([]))
            ]),
        )
        .unwrap();
    keep_all(&desk.library, &paper);
    ideas.remove("surgery").unwrap();
    let folder = desk.library.root.join("ideas");
    assert!(folder.join(".removed/surgery.json").is_file() && !folder.join("Surgery.md").exists());
    assert!(desk.library.overview().unwrap().ideas[0].links.is_empty());
    assert!(!std::fs::read_to_string(folder.join("Pressure.md")).unwrap().contains("Surgery"));
}

#[test]
fn a_title_with_signs_makes_a_good_file_name() {
    let desk = desk();
    let paper = talked(&desk);
    desk.library.ideas().propose(&paper, idea("Ax = b: what is it? [part 1/2]", "The pressure.", json!([]))).unwrap();
    assert_eq!(keep_all(&desk.library, &paper), ["ax-b-what-is-it-part-1-2"]);
    assert!(desk.library.root.join("ideas/Ax = b what is it part 1 2.md").is_file());
}

// ------------------------------------------------------------------------------ topics

#[test]
fn a_topic_works_without_a_paper() {
    let desk = desk();
    let topic = desk.library.open_topic("Linear algebra").unwrap();
    assert_eq!(topic.path(), "topics/linear-algebra");
    let note = |points: Value, verdict: &str| json!({"kind": "said", "heading": "A matrix moves space", "verdict": verdict, "points": points});
    let bare = json!([{"text": "Yes, it is a linear map."}]);
    assert!(refusal(topic.add_notes(note(bare, "correct"), false)).contains("source"));
    let own = json!([{"text": "Yes, it is a linear map.", "outside": true}]);
    let added = topic.add_notes(note(own.clone(), "correct"), false).unwrap();
    assert!(added.warnings[0].contains("No source"));
    assert!(topic.add_notes(note(own.clone(), "unsure"), false).unwrap().warnings.is_empty());
    assert!(refusal(topic.add_notes(note(own, "not_in_paper"), false)).contains("unsure"));
    let quoted = json!([{"text": "Yes.", "quotes": ["five words that stand somewhere"]}]);
    assert!(refusal(topic.add_notes(note(quoted, "correct"), false)).contains("no PDF"));
    assert_eq!(desk.library.open_topic("  linear Algebra ").unwrap().notes().unwrap().len(), 2, "the same topic");
}

#[test]
fn a_source_says_whether_it_was_confirmed() {
    let desk = desk();
    let topic = desk.library.open_topic("Linear algebra").unwrap();
    let book = json!({"title": "Introduction to Linear Algebra", "authors": "G. Strang", "year": 2016,
                      "url": "https://example.org/strang", "why": "It starts from pictures."});
    let added =
        topic.add_sources(book.clone(), |url, title| url.contains("strang") && title.contains("Linear")).unwrap();
    assert_eq!((added[0].id.as_str(), added[0].confirmed), ("s1", true));
    assert_eq!(topic.add_sources(book, |_, _| false).unwrap()[0].id, "s1", "the same address is the same source");
    let linked = json!({"kind": "said", "heading": "A matrix moves space", "verdict": "correct",
                        "points": [{"text": "It is a linear map.", "sources": ["s1"]}]});
    assert!(topic.add_notes(linked.clone(), false).unwrap().warnings.is_empty());
    assert_eq!(topic.check().unwrap(), (1, vec![]));
    let mut wrong = linked;
    wrong["points"][0]["sources"] = json!(["s4"]);
    assert!(refusal(topic.add_notes(wrong, false)).contains("s4"));
    let file = json!({"title": "x", "url": "file:///etc/passwd", "why": "y"});
    assert!(refusal(topic.add_sources(file, |_, _| true)).contains("web address"));
    assert!(desk.paper().add_sources(json!([]), |_, _| true).is_err());
}

#[test]
fn an_idea_can_come_from_a_topic() {
    let desk = desk();
    let topic = desk.library.open_topic("Linear algebra").unwrap();
    topic.talk().say("A matrix moves every point of the space.").unwrap();
    topic
        .add_notes(
            json!({"kind": "said", "heading": "A matrix moves space", "verdict": "unsure",
                           "points": [{"text": "Right in outline.", "outside": true}]}),
            false,
        )
        .unwrap();
    desk.library.ideas().propose(&topic, idea("What a matrix does", "A matrix moves every point.", json!([]))).unwrap();
    keep_all(&desk.library, &topic);
    assert_eq!(desk.library.overview().unwrap().ideas[0].entries[0].source.as_deref(), Some("topics/linear-algebra"));
}
