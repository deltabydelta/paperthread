//! What the reader leaves on the pages: comments, bridges between sentences, and what they wrote by hand.
mod common;
use common::*;
use paperthread_core::Reading;
use paperthread_core::notes::Verdict;
use paperthread_core::remarks::{Color, Drawn, Stroke};
use paperthread_core::talk::Passage;
use paperthread_core::text::After;
use serde_json::{Value, json};

const TUBES: &[(i32, i32, &str)] = &[
    (50, 700, "Resistance of narrow tubes by A. Jones"),
    (50, 660, "Halving the radius raised the resistance sixteen times. The pulse"),
    (50, 648, "was not measured, as Smith et al. 2019 did in Fig. 3 of their work.12"),
    (50, 636, "Nobody has done it since."),
];

/// The place of a quote, as the page sends it when the reader has marked it.
fn marked(paper: &Reading, quote: &str) -> Passage {
    let place = paper.text().unwrap().find(quote, None).unwrap();
    Passage { paper: None, page: place.page, text: place.text, rects: place.rects, lost: None }
}

fn in_paper(paper: &Reading, quote: &str) -> Passage {
    Passage { paper: Some(paper.path()), ..marked(paper, quote) }
}

const FLOW: &str = "The change in flow was -0.5 litres";
const RADIUS: &str = "Halving the radius raised the resistance";

#[test]
fn a_comment_belongs_to_the_paper_and_can_be_changed_and_removed() {
    let desk = desk();
    let paper = desk.paper();
    let id = paper.comment(marked(&paper, FLOW), "  Less blood came back, so the heart gave less.  ").unwrap();
    assert_eq!(id, "c1");
    let again = desk.library.find(&paper.path()).unwrap();
    let kept = again.remarks().unwrap().comments;
    assert_eq!((kept.len(), kept[0].words.as_str()), (1, "Less blood came back, so the heart gave less."));
    assert_eq!((kept[0].place.page, kept[0].place.text.as_str()), (1, FLOW));
    let page = std::fs::read_to_string(paper.dir.join("remarks.md")).unwrap();
    assert!(page.contains("Less blood came back") && page.contains("page 1") && page.contains(FLOW), "{page}");

    paper.reword("c1", "The heart gave less.").unwrap();
    assert_eq!(paper.remarks().unwrap().comments[0].words, "The heart gave less.");
    assert!(refusal(paper.reword("c9", "x")).contains("no comment c9"));
    assert!(refusal(paper.reword("c1", "  ")).contains("no words"));
    paper.remove_remark("c1").unwrap();
    assert!(paper.remarks().unwrap().comments.is_empty());
    assert!(refusal(paper.remove_remark("c1")).contains("c1"));
    assert_eq!(paper.comment(marked(&paper, FLOW), "Another one.").unwrap(), "c2", "a name is never used twice");
}

fn wrong(comment: &str, text: &str, quote: Value) -> Value {
    json!({"comment": comment, "verdict": "wrong", "points": [{"text": text, "quotes": [quote]}]})
}

#[test]
fn an_answer_stands_below_a_comment_and_rests_on_the_paper() {
    let desk = desk();
    let paper = desk.paper();
    paper.comment(marked(&paper, FLOW), "The flow went up.").unwrap();
    paper.comment(marked(&paper, "We assumed the narrowing was the same"), "They measured both lungs.").unwrap();
    let answer = |answers: Value| desk.library.answer(&paper, json!({"answers": answers}));
    let kept = || paper.remarks().unwrap().comments;

    // one that does not hold keeps all of them out
    let good = wrong("c1", "It fell.", json!(FLOW));
    let mut not_there = wrong("c2", "They say so.", json!("The flow was measured only once in each patient"));
    assert!(refusal(answer(json!([good, not_there]))).contains("measured only once"));
    not_there["quotes"] = json!([]);
    assert!(refusal(answer(json!([not_there]))).contains("wrong form"));
    assert!(refusal(answer(json!([wrong("c9", "It fell.", json!(FLOW))]))).contains("no comment c9"));
    assert!(
        refusal(answer(json!([{"comment": "c1", "points": [{"text": "It fell.", "quotes": [FLOW]}]}])))
            .contains("verdict")
    );
    assert!(kept().iter().all(|c| c.answer.is_none()));

    let told = answer(json!([wrong("c1", "It fell by 0.7 litres.", json!(FLOW))])).unwrap();
    assert_eq!(told.ids, ["c1"]);
    assert!(told.warnings[0].contains("0.7"), "a number that the paper does not have: {:?}", told.warnings);
    let first = kept().remove(0);
    let note = first.answer.unwrap();
    assert_eq!((first.words.as_str(), note.heading.as_str()), ("The flow went up.", "The flow went up."));
    assert_eq!((note.verdict, note.points[0].links[0].paper()), (Some(Verdict::Wrong), Some(paper.path().as_str())));
    let page = || std::fs::read_to_string(paper.dir.join("remarks.md")).unwrap();
    assert!(
        page().contains("The flow went up.") && page().contains("**Not correct**") && page().contains("It fell by 0.7")
    );

    // a second answer takes the place of the first one, and other words of the reader leave it as it was
    answer(json!([good])).unwrap();
    paper.reword("c1", "The flow went down.").unwrap();
    let first = kept().remove(0);
    let note = first.answer.unwrap();
    assert_eq!((first.words.as_str(), note.heading.as_str()), ("The flow went down.", "The flow went up."));
    assert_eq!(note.points[0].text, "It fell.");

    let taken = paper.unanswer("c1").unwrap();
    assert!(kept()[0].answer.is_none() && !page().contains("It fell."));
    assert!(refusal(paper.unanswer("c1")).contains("no answer"));
    paper.put_back(taken.clone()).unwrap();
    assert_eq!(kept()[0].answer.as_ref().unwrap().points[0].text, "It fell.");
    assert!(refusal(paper.put_back(taken)).contains("cannot come back"));

    // it goes with its comment and comes back with it
    let taken = paper.remove_remark("c1").unwrap();
    paper.put_back(taken).unwrap();
    assert!(kept()[0].answer.is_some());
}

#[test]
fn an_answer_in_a_project_names_the_paper_and_is_seen_wherever_the_paper_is() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    let project = desk.library.open_project("Flow", &[&one, &two]).unwrap();
    one.comment(marked(&one, FLOW), "The flow went up.").unwrap();
    two.comment(marked(&two, RADIUS), "Eight times.").unwrap();
    let quote = json!({"text": RADIUS, "paper": two.path()});
    let mut answer = wrong("c1", "Sixteen times.", quote);
    assert!(refusal(desk.library.answer(&project, answer.clone())).contains("Say in which paper"));
    answer["paper"] = json!("papers/nobody");
    assert!(refusal(desk.library.answer(&project, answer.clone())).contains("papers/nobody"));
    answer["paper"] = json!(two.path());
    desk.library.answer(&project, answer).unwrap();
    assert!(one.remarks().unwrap().comments[0].answer.is_none());
    for reading in [&project, &two] {
        let seen = desk.library.remarks(reading).unwrap();
        let card = seen.comments.iter().find(|c| c.paper == two.path()).unwrap();
        assert_eq!(card.answer.as_ref().unwrap().points[0].text, "Sixteen times.", "from {}", reading.path());
    }
}

#[test]
fn a_comment_needs_words_and_a_place_in_the_paper() {
    let desk = desk();
    let paper = desk.paper();
    let good = marked(&paper, FLOW);
    assert!(refusal(paper.comment(good.clone(), " ")).contains("no words"));
    for wrong in [
        Passage { page: 9, ..good.clone() },
        Passage { page: 0, ..good.clone() },
        Passage { rects: vec![], ..good.clone() },
        Passage { rects: vec![[0.5, 0.5, 0.4, 0.6]], ..good.clone() },
        Passage { rects: vec![[0.1, 0.1, 1.5, 0.2]], ..good.clone() },
        Passage { rects: vec![[f32::NAN, 0.1, 0.5, 0.2]], ..good.clone() },
        Passage { text: "  ".into(), ..good.clone() },
    ] {
        assert!(refusal(paper.comment(wrong, "words")).contains("place in the paper"));
    }
    let project = desk.library.open_project("Flow", &[&paper]).unwrap();
    assert!(refusal(project.comment(good, "words")).contains("on the pages of a paper"));
}

#[test]
fn a_bridge_is_seen_from_both_papers_and_kept_once() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    one.put_beside(&two).unwrap();
    let id = desk.library.bridge(&in_paper(&one, FLOW), &in_paper(&two, RADIUS)).unwrap();
    assert_eq!(id, "b1");
    assert_eq!((one.remarks().unwrap().bridges.len(), two.remarks().unwrap().bridges.len()), (1, 0));
    for reading in [&one, &two] {
        let seen = desk.library.remarks(reading).unwrap();
        assert_eq!(seen.bridges.len(), 1, "from {}", reading.path());
        let ends = &seen.bridges[0].ends;
        assert_eq!((ends[0].paper.as_deref(), ends[0].text.as_str()), (Some(one.path().as_str()), FLOW));
        assert_eq!((ends[1].paper.as_deref(), ends[1].text.as_str()), (Some(two.path().as_str()), RADIUS));
        assert_eq!(seen.bridges[0].paper, one.path());
    }
    // the same two sentences again, also the other way round, are the same bridge
    assert_eq!(desk.library.bridge(&in_paper(&two, RADIUS), &in_paper(&one, FLOW)).unwrap(), "b1");
    assert_eq!(desk.library.remarks(&one).unwrap().bridges.len(), 1);

    assert!(refusal(desk.library.bridge(&in_paper(&one, FLOW), &in_paper(&one, FLOW))).contains("same words"));
    let nowhere = Passage { paper: Some("papers/nobody".into()), ..in_paper(&one, FLOW) };
    assert!(desk.library.bridge(&in_paper(&one, FLOW), &nowhere).is_err());
    one.remove_remark("b1").unwrap();
    assert!(desk.library.remarks(&two).unwrap().bridges.is_empty());
}

#[test]
fn a_project_shows_the_remarks_of_its_papers_and_no_bridge_that_leads_out_of_it() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    let away = desk.with(&[(50, 700, "This third paper lies in no project at all.")]);
    let project = desk.library.open_project("Flow", &[&one, &two]).unwrap();
    two.comment(marked(&two, RADIUS), "Because of the fourth power.").unwrap();
    one.comment(marked(&one, "We assumed the narrowing was the same"), "On page two.").unwrap();
    one.comment(marked(&one, FLOW), "On page one.").unwrap();
    desk.library.bridge(&in_paper(&one, FLOW), &in_paper(&two, RADIUS)).unwrap();
    desk.library.bridge(&in_paper(&one, FLOW), &in_paper(&away, "This third paper lies in no project")).unwrap();
    let seen = desk.library.remarks(&project).unwrap();
    let words: Vec<(&str, &str)> = seen.comments.iter().map(|c| (c.paper.as_str(), c.words.as_str())).collect();
    let (a, b) = (one.path(), two.path());
    let wanted = [(a.as_str(), "On page one."), (&a, "On page two."), (&b, "Because of the fourth power.")];
    assert_eq!(words, wanted, "in the order of the papers and pages");
    assert_eq!(seen.bridges.len(), 1);
    // alone, the paper shows its own only
    assert_eq!(desk.library.remarks(&two).unwrap().comments.len(), 1);
    assert_eq!(desk.library.remarks(&two).unwrap().bridges.len(), 0, "the other paper does not lie beside it");
}

#[test]
fn the_stamp_changes_with_every_remark() {
    let desk = desk();
    let paper = desk.paper();
    let stamp = || desk.library.remarks_stamp().unwrap();
    let mut before = stamp();
    let mut moved = |what: &str| {
        let now = stamp();
        assert_ne!(now, before, "{what}");
        before = now;
    };
    paper.comment(marked(&paper, FLOW), "one").unwrap();
    moved("a new comment");
    paper.reword("c1", "two").unwrap();
    moved("other words");
    paper.write(vec![Stroke::line(1, vec![[0.1, 0.1], [0.2, 0.2]])]).unwrap();
    moved("ink");
    paper.remove_remark("c1").unwrap();
    moved("a comment less");
}

#[test]
fn ink_is_kept_stroke_by_stroke() {
    let desk = desk();
    let paper = desk.paper();
    let line = |page: usize, x: f32| Stroke::line(page, vec![[x, 0.1], [x, 0.2], [x + 0.1, 0.3]]);
    assert_eq!(paper.write(vec![line(1, 0.1), line(2, 0.2)]).unwrap(), [1, 2]);
    assert_eq!(paper.write(vec![line(1, 0.3)]).unwrap(), [3]);
    paper.erase(&[1, 99]).unwrap();
    let left: Vec<(usize, usize)> = paper.ink().unwrap().iter().map(|s| (s.id, s.stroke.page)).collect();
    assert_eq!(left, [(2, 2), (3, 1)]);
    assert_eq!(paper.write(vec![line(1, 0.5)]).unwrap(), [4]);
    for wrong in [line(9, 0.1), line(1, 1.5), line(1, f32::NAN), Stroke::line(1, vec![])] {
        assert!(refusal(paper.write(vec![wrong])).contains("not on a page"));
    }
}

fn felt(place: &Passage, color: Color) -> Stroke {
    let words = Drawn::Words { text: place.text.clone(), rects: place.rects.clone() };
    Stroke { page: place.page, drawn: words, color: Some(color) }
}

fn typed(x: f32, words: &str) -> Stroke {
    Stroke { page: 1, drawn: Drawn::Typed { typed: words.into(), points: vec![[x, 0.5]] }, color: None }
}

#[test]
fn highlighted_and_typed_words_are_kept_beside_the_lines_of_the_pen() {
    let desk = desk();
    let paper = desk.paper();
    let flow = marked(&paper, FLOW);
    let line = Stroke { color: Some(Color::Blue), ..Stroke::line(1, vec![[0.1, 0.1], [0.2, 0.2]]) };
    let all = vec![felt(&flow, Color::Green), typed(0.25, "  ask Lee\n"), line];
    assert_eq!(paper.write(all).unwrap(), [1, 2, 3]);

    // the pages read them in this form
    let kept = serde_json::to_value(paper.ink().unwrap()).unwrap();
    assert_eq!(
        (&kept[0]["text"], &kept[0]["color"], &kept[0]["points"]),
        (&json!(flow.text), &json!("green"), &json!(null))
    );
    assert_eq!((&kept[1]["typed"], &kept[1]["points"]), (&json!("ask Lee"), &json!([[0.25, 0.5]])));
    assert_eq!((&kept[2]["color"], &kept[2]["typed"]), (&json!("blue"), &json!(null)));
    let again: Vec<Stroke> =
        kept.as_array().unwrap().iter().map(|k| serde_json::from_value(k.clone()).unwrap()).collect();
    assert_eq!(again, paper.ink().unwrap().into_iter().map(|i| i.stroke).collect::<Vec<_>>());

    // people read them in the page of the remarks
    let page = || std::fs::read_to_string(paper.dir.join("remarks.md")).unwrap();
    assert!(
        page().contains(&format!("- page {}: \"{}\"", flow.page, flow.text)) && page().contains("- page 1: ask Lee"),
        "{}",
        page()
    );

    assert_eq!(paper.retype(2, "ask Kim").unwrap(), "ask Lee", "the words that stood there");
    assert!(page().contains("ask Kim"));
    for id in [1, 3, 9] {
        assert!(refusal(paper.retype(id, "words")).contains("no typed words"), "{id}");
    }
    let taken = paper.erase(&[1, 2]).unwrap();
    assert!(!page().contains("ask Kim") && !page().contains(&flow.text), "{}", page());
    paper.put_back(taken).unwrap();
    assert!(page().contains("ask Kim") && page().contains(&flow.text));
}

#[test]
fn what_is_not_on_the_page_is_not_kept() {
    let desk = desk();
    let paper = desk.paper();
    let flow = marked(&paper, FLOW);
    let nowhere = Passage { rects: vec![[0.1, 0.1, 1.4, 0.2]], ..flow.clone() };
    let two = Drawn::Typed { typed: "words".into(), points: vec![[0.1, 0.1], [0.2, 0.2]] };
    for wrong in [
        felt(&nowhere, Color::Pink),
        felt(&Passage { rects: vec![], ..flow.clone() }, Color::Pink),
        felt(&Passage { page: 9, ..flow.clone() }, Color::Pink),
        typed(1.2, "words"),
        typed(0.2, "  "),
        Stroke { page: 1, drawn: two, color: None },
    ] {
        assert!(paper.write(vec![felt(&flow, Color::Pink), wrong.clone()]).is_err(), "{wrong:?}");
    }
    assert!(paper.ink().unwrap().is_empty(), "all or nothing");
}

#[test]
fn a_point_on_a_page_finds_its_sentence() {
    let desk = desk();
    let paper = desk.with(TUBES);
    let text = paper.text().unwrap();
    let at = |x: f32, y: f32| text.sentence_at(1, x / 600.0, (800.0 - y) / 800.0).map(|p| p.text);
    assert_eq!(at(120.0, 663.0).unwrap(), "Halving the radius raised the resistance sixteen times.");
    let second = "The pulse was not measured, as Smith et al. 2019 did in Fig. 3 of their work.12";
    assert_eq!(at(335.0, 663.0).unwrap(), second, "it goes on in the next line");
    assert_eq!(at(200.0, 651.0).unwrap(), second);
    assert_eq!(at(60.0, 639.0).unwrap(), "Nobody has done it since.");
    assert_eq!(at(100.0, 703.0).unwrap(), "Resistance of narrow tubes by A. Jones", "a heading stands alone");
    assert_eq!(at(60.0, 631.0).unwrap(), "Nobody has done it since.", "just below its line");
    assert_eq!(at(300.0, 300.0), None, "nothing is printed there");
    assert_eq!(text.sentence_at(7, 0.5, 0.5), None);
    let rects = text.sentence_at(1, 335.0 / 600.0, 137.0 / 800.0).unwrap().rects;
    assert_eq!(rects.len(), 2, "one box for each line");
}

#[test]
fn comments_are_words_of_the_reader() {
    let desk = desk();
    let paper = desk.paper();
    paper.comment(marked(&paper, FLOW), "The zebra effect.").unwrap();
    assert!(paper.reader_words().unwrap().contains("zebra"));
    let project = desk.library.open_project("Flow", &[&paper]).unwrap();
    assert!(project.reader_words().unwrap().contains("zebra"));
}

#[test]
fn a_paper_with_a_remark_counts_as_read() {
    let desk = desk();
    let (one, two, three) =
        (desk.paper(), desk.with(TUBES), desk.with(&[(50, 700, "This third paper has only ink on it.")]));
    desk.library.open_project("Flow", &[&one, &two, &three]).unwrap();
    one.comment(marked(&one, FLOW), "words").unwrap();
    three.write(vec![Stroke::line(1, vec![[0.1, 0.1], [0.2, 0.2]])]).unwrap();
    let cards = desk.library.overview().unwrap().readings;
    let alone = |r: &Reading| cards.iter().find(|c| c.path == r.path()).unwrap().only_in_project;
    assert_eq!((alone(&one), alone(&two), alone(&three)), (false, true, false));
}

// ------------------------------------------------------------------------------ the places 1, 2 and 3

#[test]
fn a_paper_gets_one_of_three_places() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    let project = desk.library.open_project("Flow", &[&one, &two]).unwrap();
    let pins = || desk.library.references(&project).unwrap().pinned;
    assert_eq!(pins(), [None, None, None]);
    project.pin(&one, 1).unwrap();
    project.pin(&two, 3).unwrap();
    assert_eq!(pins(), [Some(one.path()), None, Some(two.path())]);
    project.pin(&two, 1).unwrap();
    assert_eq!(pins(), [Some(two.path()), None, None], "one place for each paper, one paper for each place");
    project.pin(&two, 0).unwrap();
    assert_eq!(pins(), [None, None, None]);
    assert!(refusal(project.pin(&one, 4)).contains("1, 2 and 3"));

    project.pin(&one, 1).unwrap();
    project.take_away(&one).unwrap();
    assert_eq!(pins(), [None, None, None], "a paper that is gone has no place");
    assert!(refusal(project.pin(&one, 1)).contains("does not lie"));
}

#[test]
fn a_paper_that_is_read_alone_can_have_places_too() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    two.put_beside(&one).unwrap(); // linked from the other side
    one.pin(&two, 1).unwrap();
    one.pin(&one, 2).unwrap();
    assert_eq!(desk.library.references(&one).unwrap().pinned, [Some(two.path()), Some(one.path()), None]);
}

// ------------------------------------------------------------------------------ names

#[test]
fn a_reading_gets_another_name_and_keeps_its_address() {
    let desk = desk();
    let paper = desk.paper();
    let project = desk.library.open_project("Flow", &[&paper]).unwrap();
    project.add_notes(said_in(&paper), false).unwrap();
    let renamed = desk.library.rename(&project, "  Flow in children ").unwrap();
    assert_eq!((renamed.path().as_str(), renamed.info.title.as_str()), ("projects/flow", "Flow in children"));
    assert_eq!(desk.library.find("projects/flow").unwrap().info.title, "Flow in children");
    let notes = std::fs::read_to_string(project.dir.join("notes.md")).unwrap();
    assert!(notes.starts_with("# Flow in children\n"), "{notes}");
    assert!(refusal(desk.library.rename(&project, "  ")).contains("name"));

    // the folder that it was opened from still leads to it
    let again = desk.library.open_project("Flow", &[&paper]).unwrap();
    assert_eq!((again.path().as_str(), again.info.title.as_str()), ("projects/flow", "Flow in children"));

    let paper = desk.library.rename(&paper, "Smith 2020").unwrap();
    assert_eq!(desk.library.references(&renamed).unwrap().beside[0].title, "Smith 2020");
    assert!(!paper.dir.join("notes.md").exists(), "no empty page is written");
}

fn said_in(paper: &Reading) -> serde_json::Value {
    let quote = serde_json::json!({"text": "The pressure rose by 1.5 mmHg in every patient", "paper": paper.path()});
    said_with(serde_json::json!({"points": [{"text": "It rose by 1.5 mmHg.", "quotes": [quote]}]}))
}

#[test]
fn what_was_taken_away_comes_back_as_it_was() {
    let desk = desk();
    let (one, two) = (desk.paper(), desk.with(TUBES));
    one.comment(marked(&one, FLOW), "Less blood came back.").unwrap();
    one.comment(marked(&one, "The pressure rose by 1.5 mmHg"), "More.").unwrap();
    desk.library.bridge(&in_paper(&one, FLOW), &in_paper(&two, RADIUS)).unwrap();
    let line = |x: f32| Stroke::line(1, vec![[x, 0.1], [x, 0.2]]);
    one.write(vec![line(0.1), line(0.2), line(0.3)]).unwrap();
    let state =
        || ["remarks.json", "remarks.md", "ink.json"].map(|f| std::fs::read_to_string(one.dir.join(f)).unwrap());
    let before = state();

    let (comment, bridge, ink) =
        (one.remove_remark("c1").unwrap(), one.remove_remark("b1").unwrap(), one.erase(&[1, 3]).unwrap());
    assert_ne!(state(), before);
    // the pages keep it and send it back
    let sent = serde_json::to_string(&comment).unwrap();
    one.put_back(serde_json::from_str(&sent).unwrap()).unwrap();
    one.put_back(bridge).unwrap();
    one.put_back(ink).unwrap();
    assert_eq!(state(), before, "with their names, their times and their order");

    assert!(refusal(one.put_back(comment)).contains("c1"), "it is there already");
    let never: paperthread_core::remarks::Taken = serde_json::from_str(&sent.replace("\"c1\"", "\"c9\"")).unwrap();
    assert!(refusal(one.put_back(never)).contains("c9"), "a name that was never given");
    assert_eq!(one.reword("c1", "Other words.").unwrap(), "Less blood came back.", "the words that it had");
}

#[test]
fn a_remark_does_not_come_back_to_another_pdf() {
    let desk = desk();
    let paper = desk.paper();
    paper.comment(marked(&paper, FLOW), "Less blood came back.").unwrap();
    let taken = paper.remove_remark("c1").unwrap();
    desk.library.replace_pdf(&paper, &pdf(&[page(TUBES)]), "other.pdf").unwrap();
    let paper = desk.library.find(&paper.path()).unwrap();
    assert!(refusal(paper.put_back(taken)).contains("another PDF"));
}

#[test]
fn a_page_gives_its_words_with_their_places() {
    let desk = desk();
    let paper = desk.paper();
    let words = paper.text().unwrap().words_on(1);
    let start: Vec<&str> = words[..4].iter().map(|w| w.text.as_str()).collect();
    assert_eq!(start, ["The", "pressure", "rose", "by"]);
    let place = paper.text().unwrap().find("The pressure rose by 1.5 mmHg", None).unwrap();
    assert_eq!((words[0].rect[0], words[0].rect[1]), (place.rects[0][0], place.rects[0][1]));
    assert_eq!(words[5].rect[2], place.rects[0][2]);
    let at = |text: &str| words.iter().position(|w| w.text == text).unwrap();
    // "re-" and "modeling" stand on two lines, belong to one sentence, and are one word
    let (cut, rest) = (at("re-"), at("modeling"));
    assert_eq!(rest, cut + 1);
    assert_eq!((words[cut].line == words[rest].line, words[cut].sentence == words[rest].sentence), (false, true));
    assert_eq!((words[cut].after, words[0].after), (After::Joins, After::Space));
    assert_ne!(words[at("change")].sentence, words[cut].sentence);
    assert!(paper.text().unwrap().words_on(9).is_empty());
}
