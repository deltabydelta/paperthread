//! Comments, linked sentences, ink, places and names: from the pages, and what a helper learns about them.
use crate::bench::*;
use crate::common::{PAGE_1, PAGE_2, page, pdf, said};
use serde_json::{Value, json};

const TUBES: &[(i32, i32, &str)] = &[
    (50, 700, "Resistance of narrow tubes by A. Jones"),
    (50, 660, "Halving the radius raised the resistance sixteen times."),
];

/// A project with the papers Smith 2020 and Jones 2021.
fn project(bench: &Bench, pages: &Pages) -> (String, String, String) {
    let (smith, jones) = (bench.paper(), bench.open("Jones 2021.pdf", TUBES));
    let made = pages.done("/api/project", json!({"title": "Flow", "papers": [smith, jones]}));
    (made["path"].as_str().unwrap().to_owned(), smith, jones)
}

/// The sentence at a point of the first page, in points from the left and from the bottom.
fn sentence(pages: &Pages, reading: &str, paper: &str, x: f32, y: f32) -> Value {
    let at = json!({"paper": paper, "page": 1, "x": x / 600.0, "y": (800.0 - y) / 800.0});
    pages.done(&format!("/api/{reading}/remarks/sentence"), at)["sentence"].clone()
}

#[test]
fn a_helper_reads_what_the_reader_left_on_the_pages() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, jones) = project(&bench, &pages);
    let act = |action: &str, order: Value| pages.done(&format!("/api/{project}/remarks/{action}"), order);
    let flow = sentence(&pages, &project, &smith, 100.0, 653.0);
    assert_eq!(flow["text"], "The change in flow was -0.5 litres per minute at rest.");
    assert_eq!(sentence(&pages, &project, &smith, 300.0, 100.0), Value::Null);

    let seen = act("comment", json!({"about": flow, "words": "Less blood came back."}));
    assert_eq!((&seen["id"], &seen["comments"][0]["words"]), (&json!("c1"), &json!("Less blood came back.")));
    let told = format!(
        "- c1, at {smith}, page 1, \"The change in flow was -0.5 litres per minute at rest.\", they wrote: Less"
    );
    let notes = bench.ok(&["notes", &project], "");
    assert!(notes.contains("## On the pages, left there by the reader") && notes.contains(&told), "{notes}");
    // alone, the paper needs no address for its own pages
    assert!(bench.ok(&["notes", &smith], "").contains("- c1, at page 1, \"The change in flow"));

    let next_second = || std::thread::sleep(std::time::Duration::from_millis(1100)); // the times are whole seconds
    next_second();
    pages.done(&format!("/api/{project}/say"), json!({"text": "Is that right?"}));
    let heard = bench.ok(&["wait", &project, "--seconds", "5"], "");
    assert!(heard.starts_with("NEW ON THE PAGES") && heard.contains("Less blood came back."), "{heard}");
    bench.ok(&["reply", &project], "Yes.");
    next_second();
    pages.done(&format!("/api/{project}/say"), json!({"text": "And this one?"}));
    let heard = bench.ok(&["wait", &project, "--seconds", "5"], "");
    assert!(!heard.contains("NEW ON THE PAGES"), "nothing is told twice: {heard}");
    bench.ok(&["reply", &project], "Yes.");

    let radius = sentence(&pages, &project, &jones, 100.0, 663.0);
    act("bridge", json!({"from": flow, "to": radius}));
    act("write", json!({"paper": jones, "strokes": [{"page": 1, "points": [[0.5, 0.7], [0.7, 0.7]]}]}));
    act("reword", json!({"paper": smith, "id": "c1", "words": "The heart gave less."}));
    pages.done(&format!("/api/{project}/say"), json!({"text": "Look at my pages."}));
    let heard = bench.ok(&["wait", &project, "--seconds", "5"], "");
    for part in [
        "The heart gave less.",
        "They linked two sentences: papers/smith-2020, page 1,",
        "with papers/jones-2021, page 1, \"Halving the radius",
        "by hand on page 1 of papers/jones-2021",
    ] {
        assert!(heard.contains(part), "{part} is missing: {heard}");
    }
}

#[test]
fn the_helper_answers_below_a_comment() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, _) = project(&bench, &pages);
    let act = |action: &str, order: &Value| pages.done(&format!("/api/{project}/remarks/{action}"), order.clone());
    let flow = sentence(&pages, &project, &smith, 100.0, 653.0);
    act("comment", &json!({"about": flow, "words": "The flow went up."}));
    let stamp = || pages.json(&format!("/api/{project}"))["remarks"].clone();
    let before = stamp();

    let quote = json!({"text": "The change in flow was -0.5 litres", "paper": smith});
    let points = json!([{"text": "It fell.", "quotes": [quote]}]);
    let answers = json!({"answers": [{"comment": "c1", "paper": smith, "verdict": "wrong", "points": points}]});
    let told = bench.ok(&["answer", &project], &answers.to_string());
    assert!(told.starts_with("ANSWERED c1"), "{told}");
    assert_ne!(stamp(), before, "the page sees it by itself");
    let shown = || pages.json(&format!("/api/{project}/remarks"))["comments"][0]["answer"].clone();
    let link = &shown()["points"][0]["links"][0];
    assert_eq!((&shown()["verdict"], &link["paper"], &link["page"]), (&json!("wrong"), &json!(smith), &json!(1)));
    let notes = || bench.ok(&["notes", &project], "");
    assert!(
        notes().contains("they wrote: The flow went up.\n  The answer below it (Not correct): It fell.\n"),
        "{}",
        notes()
    );

    act("reword", &json!({"paper": smith, "id": "c1", "words": "The flow went down."}));
    assert!(notes().contains("It fell. They have changed their words since."), "{}", notes());

    let id = json!({"paper": smith, "id": "c1"});
    let undo = act("unanswer", &id)["undo"].clone();
    assert_eq!(shown(), Value::Null);
    let back = act(undo["action"].as_str().unwrap(), &undo["order"]);
    assert_eq!((&shown()["verdict"], &back["undo"]), (&json!("wrong"), &json!({"action": "unanswer", "order": id})));
}

#[test]
fn the_pages_see_a_change_by_its_stamp() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, _) = project(&bench, &pages);
    let stamp = || pages.json(&format!("/api/{project}"))["remarks"].clone();
    let before = stamp();
    let place = sentence(&pages, &project, &smith, 100.0, 653.0);
    // the same paper in another window
    pages.done(&format!("/api/{smith}/remarks/comment"), json!({"about": place, "words": "One."}));
    assert_ne!(stamp(), before);
    let seen = pages.json(&format!("/api/{project}/remarks"));
    assert_eq!((&seen["stamp"], &seen["comments"][0]["paper"]), (&stamp(), &json!(smith)));
    pages.done(&format!("/api/{project}/remarks/remove"), json!({"paper": smith, "id": "c1"}));
    assert_eq!(pages.json(&format!("/api/{project}/remarks"))["comments"], json!([]));

    let line = json!({"page": 2, "points": [[0.1, 0.1], [0.2, 0.2]]});
    let ids = pages.done(&format!("/api/{project}/remarks/write"), json!({"paper": smith, "strokes": [line, line]}));
    assert_eq!(ids["ids"], json!([1, 2]));
    pages.done(&format!("/api/{project}/remarks/erase"), json!({"paper": smith, "ids": [1]}));
    let ink = pages.json(&format!("/api/{smith}/ink"));
    assert_eq!((ink.as_array().unwrap().len(), &ink[0]["id"], &ink[0]["page"]), (1, &json!(2), &json!(2)));

    for (action, wrong) in [
        ("comment", json!({"about": {"page": 1, "text": "x", "rects": [[0.1, 0.1, 0.2, 0.2]]}, "words": "no paper"})),
        ("comment", json!({"about": {"paper": "papers/../../x", "page": 1, "text": "x", "rects": []}, "words": "x"})),
        ("write", json!({"paper": smith, "strokes": [{"page": 1, "points": [[5, 5]]}]})),
        ("fly", json!({})),
    ] {
        assert_eq!(pages.post(&format!("/api/{project}/remarks/{action}"), wrong).0, 400);
    }
}

#[test]
fn the_helper_knows_the_main_source() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, jones) = project(&bench, &pages);
    let pin = |path: &str, place: usize| {
        pages.done(&format!("/api/{project}/references/pin"), json!({"path": path, "place": place}))["pinned"].clone()
    };
    pin(&smith, 2);
    assert_eq!(pin(&jones, 1), json!([jones, smith, null]));
    let papers = bench.ok(&["papers", &project], "");
    assert!(papers.contains("papers/jones-2021  \"Jones 2021\"  1 page  (their main source)"), "{papers}");
    assert!(papers.contains("papers/smith-2020  \"Smith 2020\"  2 pages  (their second paper)"), "{papers}");
}

#[test]
fn a_project_gets_another_name() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, _) = project(&bench, &pages);
    let rename = |path: &str, title: &str| pages.post(&format!("/api/{path}/rename"), json!({"title": title}));
    let (status, answer) = rename(&project, "Flow in children");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(serde_json::from_str::<Value>(&answer).unwrap()["reading"]["title"], "Flow in children");
    assert_eq!(rename(&smith, "Smith and Lee 2020").0, 200);
    assert_eq!(rename(&project, " ").0, 400);
    let list = bench.ok(&["list"], "");
    assert!(list.contains("projects/flow  Flow in children") && list.contains("papers/smith-2020  Smith and Lee 2020"));
}

#[test]
fn another_pdf_takes_the_place_of_the_old_one() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, _) = project(&bench, &pages);
    bench.ok(&["add", &smith], &json!({"notes": [said()]}).to_string());
    let flow = sentence(&pages, &project, &smith, 100.0, 653.0);
    pages.done(&format!("/api/{project}/remarks/comment"), json!({"about": flow, "words": "Less blood came back."}));
    let card = |of: &str| pages.json(&format!("/api/{project}/references"))["beside"][0][of].clone();
    let (before, stamp) = (card("version"), pages.json(&format!("/api/{project}"))["remarks"].clone());

    let full = pdf(&[page(TUBES), page(PAGE_1), page(PAGE_2)]);
    let send = |path: &str| {
        let request = pages.agent.post(format!("{}/api/{path}/replace?name=full.pdf", pages.base));
        let request = request.header("cookie", pages.cookie()).header("origin", &pages.base);
        let mut answer = request.header("content-type", "application/octet-stream").send(&full).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    };
    assert_eq!(send(&smith), (200, r#"{"lost":0,"moved":2}"#.to_owned()));
    assert_ne!(card("version"), before);
    assert_ne!(pages.json(&format!("/api/{project}"))["remarks"], stamp);
    assert_eq!(card("pages"), 3);
    assert_eq!(pages.json(&format!("/api/{project}/remarks"))["comments"][0]["page"], 2);
    assert_eq!(pages.json(&format!("/api/{smith}"))["notes"][0]["points"][0]["links"][0]["page"], 2);
    let notes = bench.ok(&["notes", &project], "");
    assert!(notes.contains(&format!("another PDF of {smith} in place of the old one. It has 3 pages")), "{notes}");
    assert!(bench.ok(&["text", &smith, "--pages", "1"], "").contains("Halving the radius"));

    assert_eq!(send(&smith).0, 400, "it is there already");
    assert_eq!(send(&project).0, 400, "a project has no PDF");
    assert_eq!(pages.done(&format!("/api/{smith}/take-back"), json!({})), json!({"moved": 2, "lost": 0}));
    assert_eq!(card("version"), before);
}

#[test]
fn every_change_says_how_it_is_taken_back() {
    let bench = Bench::new();
    let pages = bench.pages();
    let (project, smith, jones) = project(&bench, &pages);
    let act = |action: &str, order: Value| pages.done(&format!("/api/{project}/remarks/{action}"), order);
    let step = |change: &Value| act(change["undo"]["action"].as_str().unwrap(), change["undo"]["order"].clone());
    let ink = || pages.json(&format!("/api/{smith}/ink"));
    let seen = |now: &Value| (now["comments"].clone(), now["bridges"].clone());
    let flow = sentence(&pages, &project, &smith, 100.0, 653.0);
    let radius = sentence(&pages, &project, &jones, 100.0, 663.0);
    let line = json!({"page": 1, "points": [[0.1, 0.1], [0.2, 0.2]]});

    // new: undo takes it away, and undoing that brings the same thing back
    for (action, order) in [
        ("comment", json!({"about": flow, "words": "One."})),
        ("bridge", json!({"from": flow, "to": radius})),
        ("reword", json!({"paper": smith, "id": "c1", "words": "Two."})),
        ("remove", json!({"paper": smith, "id": "b1"})),
        ("remove", json!({"paper": smith, "id": "c1"})),
    ] {
        let before = pages.json(&format!("/api/{project}/remarks"));
        let done = act(action, order);
        assert_ne!(seen(&done), seen(&before), "{action}");
        let back = step(&done);
        // a comment that was changed has the time of its last change
        if action != "reword" {
            assert_eq!(seen(&back), seen(&before), "{action} is undone");
        } else {
            assert_eq!(back["comments"][0]["words"], before["comments"][0]["words"]);
        }
        let again = step(&back);
        assert_eq!(
            again["comments"].as_array().unwrap().len(),
            done["comments"].as_array().unwrap().len(),
            "{action} again"
        );
        assert_eq!(again["bridges"], done["bridges"], "{action} again");
    }
    let written = act("write", json!({"paper": smith, "strokes": [line, line]}));
    let both = ink();
    let gone = step(&written);
    assert_eq!(ink(), json!([]));
    step(&gone);
    assert_eq!(ink(), both, "the same lines with the same numbers");

    // the other tools of the edit mode
    let felt = json!({"page": 1, "text": flow["text"], "rects": flow["rects"], "color": "green"});
    let typed = json!({"page": 1, "typed": "ask Lee", "points": [[0.4, 0.4]], "color": "red"});
    let written = act("write", json!({"paper": smith, "strokes": [felt, typed]}));
    let id = written["ids"][1].clone();
    let told = bench.ok(&["notes", &project], "");
    let quote = flow["text"].as_str().unwrap();
    assert!(told.contains(&format!("They highlighted, on {smith}, page 1: \"{quote}\"")), "{told}");
    assert!(told.contains(&format!("They typed on {smith}, page 1: ask Lee")), "{told}");
    let other = act("retype", json!({"paper": smith, "id": id, "words": "ask Kim"}));
    assert_eq!(ink()[3]["typed"], "ask Kim");
    step(&other);
    assert_eq!(ink()[3]["typed"], "ask Lee");
    let four = ink();
    step(&act("erase", json!({"paper": smith, "ids": written["ids"]})));
    assert_eq!(ink(), four, "the eraser is undone for them too");

    // two sentences that are linked already: nothing was done, so there is nothing to undo
    act("bridge", json!({"from": flow, "to": radius}));
    assert_eq!(act("bridge", json!({"from": radius, "to": flow}))["undo"], Value::Null);
}

#[test]
fn a_page_of_a_paper_gives_its_words() {
    let bench = Bench::new();
    let pages = bench.pages();
    let smith = bench.paper();
    let words = pages.json(&format!("/api/{smith}/words/1"));
    assert_eq!(words[1]["text"], "pressure");
    assert_eq!(pages.json(&format!("/api/{smith}/words/99")), json!([]));
}
