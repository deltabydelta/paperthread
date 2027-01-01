//! Another PDF takes the place of the one that a paper has: what the reader left on its pages moves along.
mod common;
use common::*;
use paperthread_core::Reading;
use paperthread_core::notes::Link;
use paperthread_core::remarks::{Color, Drawn, Stroke};
use paperthread_core::talk::Passage;
use serde_json::json;

const FULL_1: &[(i32, i32, &str)] = &[
    (50, 700, "Small vessels after the operation, a study of eleven patients"),
    (50, 660, "This page came in front of the pages that were there before."),
];
/// PAGE_1, 30 points lower, without its line about the flow.
const FULL_2: &[(i32, i32, &str)] = &[
    (50, 670, "The pressure rose by 1.5 mmHg in every patient of the re-"),
    (50, 656, "modeling group after the operation (n = 11)."),
    (50, 590, "This sentence is printed on two pages of the paper."),
    (50, 470, "Table 2 Pressures before and after"),
    (50, 450, "Mean 20 30"),
];
const PRESSURE: &str = "The pressure rose by 1.5 mmHg in every patient";
const FLOW: &str = "The change in flow was -0.5 litres";
const TWICE: &str = "This sentence is printed on two pages of the paper";

fn full() -> Vec<u8> {
    pdf(&[page(FULL_1), page(FULL_2), page(PAGE_2)])
}

fn marked(paper: &Reading, quote: &str, on: usize) -> Passage {
    let place = paper.text().unwrap().find(quote, Some(on)).unwrap();
    Passage { paper: Some(paper.path()), page: place.page, text: place.text, rects: place.rects, lost: None }
}

/// Every file that holds places, to compare before and after.
fn files(reading: &Reading) -> Vec<Option<String>> {
    ["notes.json", "notes.md", "remarks.json", "remarks.md", "ink.json", "cited.json", "talk.jsonl"]
        .map(|name| std::fs::read_to_string(reading.dir.join(name)).ok())
        .to_vec()
}

#[test]
fn everything_on_the_pages_moves_to_the_new_pdf_and_comes_back() {
    let desk = desk();
    let paper = desk.paper();
    let other = desk.with(&[(50, 700, "Narrow tubes hold most of the resistance of the tree.")]);
    let project = desk.library.open_project("Flow", &[&paper, &other]).unwrap();

    let table = json!({"page": 1, "box": [45.0, 290.0, 300.0, 330.0], "label": "Table 2, all of it"});
    let quote = json!([{"text": PRESSURE, "paper": paper.path()}]);
    paper
        .add_notes(
            json!([said(), said_with(json!({"points": [{"text": "See there.", "quotes": [FLOW], "boxes": [table]}]}))]),
            false,
        )
        .unwrap();
    project.add_notes(said_with(json!({"points": [{"text": "It rose.", "quotes": quote}]})), false).unwrap();
    paper.comment(marked(&paper, PRESSURE, 1), "More blood than before.").unwrap();
    paper.comment(marked(&paper, FLOW, 1), "Less came back.").unwrap();
    paper.comment(marked(&paper, TWICE, 2), "The second one.").unwrap();
    let answer = json!({"comment": "c1", "verdict": "correct", "points": [{"text": "It rose, and less came back.", "quotes": [PRESSURE, FLOW]}]});
    desk.library.answer(&paper, answer).unwrap();
    let there = marked(&other, "Narrow tubes hold most of the resistance", 1);
    desk.library.bridge(&there, &marked(&paper, PRESSURE, 1)).unwrap();
    // a ring around "Mean 20 30", which stands at 480 points from the bottom
    paper.write(vec![Stroke::line(1, vec![[0.08, 0.38], [0.2, 0.41]])]).unwrap();
    // the same words under the highlighter, a sentence that the new PDF does not have, and typed words beside the ring
    let felt = |words: &str| {
        let place = marked(&paper, words, 1);
        Stroke { page: 1, drawn: Drawn::Words { text: place.text, rects: place.rects }, color: Some(Color::Green) }
    };
    let typed = Drawn::Typed { typed: "too low?".into(), points: vec![[0.2, 0.4]] };
    paper.write(vec![felt(PRESSURE), felt(FLOW), Stroke { page: 1, drawn: typed, color: None }]).unwrap();
    project.talk().ask("Is that right?", Some(marked(&paper, PRESSURE, 1)), None).unwrap();
    paper.put_place(1, marked(&paper, PRESSURE, 1).rects, PRESSURE, "Smith 2020").unwrap();

    let before = [&paper, &other, &project].map(files);
    let (moved, lost) = desk.library.replace_pdf(&paper, &full(), "full text.pdf").unwrap();
    assert_eq!(
        (moved, lost),
        (12, 4),
        "only the sentence about the flow is gone, from a note, a comment, an answer and the highlighter"
    );

    let paper = desk.library.find(&paper.path()).unwrap();
    assert_eq!((paper.info.title.as_str(), paper.info.pdf.as_ref().unwrap().pages), ("My Paper (2025)", 3));
    assert_eq!(std::fs::read(paper.pdf()).unwrap(), full());
    let pressure = marked(&paper, PRESSURE, 2);
    let near = |a: f32, b: f32| (a - b).abs() < 2e-4;
    let notes = paper.notes().unwrap();
    assert!(
        matches!(&notes[0].points[0].links[0], Link::Quote { page: 2, rects, lost: None, .. } if *rects == pressure.rects)
    );
    assert!(matches!(&notes[1].points[0].links[0], Link::Quote { page: 1, lost: Some(_), .. }));
    let Link::Box { page: 2, rects, lost: None, .. } = &notes[1].points[0].links[1] else { panic!("{notes:?}") };
    assert!(near(rects[0][1], 320.0 / 800.0) && near(rects[0][3], 360.0 / 800.0), "{rects:?}");
    let (_, problems) = paper.check().unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("n2") && problems[0].contains(FLOW), "{problems:?}");
    assert!(project.check().unwrap().1.is_empty());

    let comments = paper.remarks().unwrap().comments;
    let places: Vec<_> = comments.iter().map(|c| (c.place.page, c.place.lost.is_some())).collect();
    let answer = &comments[0].answer.as_ref().unwrap().points[0].links;
    assert!(matches!(&answer[0], Link::Quote { page: 2, rects, lost: None, .. } if *rects == pressure.rects));
    assert!(answer[1].is_lost());
    assert_eq!(places, [(2, false), (1, true), (3, false)]);
    assert_eq!(comments[0].place.rects, pressure.rects);
    let end = other.remarks().unwrap().bridges[0].to.clone();
    assert_eq!((end.page, end.rects), (2, pressure.rects.clone()));
    let ink = paper.ink().unwrap();
    let Drawn::Line { points } = &ink[0].stroke.drawn else { panic!("{ink:?}") };
    assert!(ink[0].stroke.page == 2 && near(points[0][1], 0.38 + 30.0 / 800.0), "{ink:?}");
    assert!(
        matches!(&ink[1].stroke, Stroke { page: 2, drawn: Drawn::Words { rects, .. }, .. } if *rects == pressure.rects)
    );
    assert!(ink[1].lost.is_none() && ink[2].lost.is_some(), "{ink:?}");
    let Drawn::Typed { points, .. } = &ink[3].stroke.drawn else { panic!("{ink:?}") };
    assert!(ink[3].stroke.page == 2 && near(points[0][1], 0.4 + 30.0 / 800.0), "{ink:?}");
    let about = project.talk().messages().unwrap()[0].about.clone().unwrap();
    assert_eq!((about.page, about.rects), (2, pressure.rects));
    assert_eq!(desk.library.references(&paper).unwrap().places[0].page, 2);
    let page = std::fs::read_to_string(paper.dir.join("notes.md")).unwrap();
    assert!(page.contains(&format!("page 2: \"{PRESSURE}")) && page.contains("not in the new PDF"), "{page}");

    // the folder that it came from is opened again: the first PDF is still this paper
    let first = pdf(&[page_of(PAGE_1), page_of(PAGE_2)]);
    assert_eq!(desk.library.open_document(&first, "again.pdf", None).unwrap().path(), paper.path());

    desk.library.take_back_pdf(&paper).unwrap();
    for (reading, before) in [&paper, &other, &project].into_iter().zip(before) {
        for (now, before) in files(reading).iter().zip(&before) {
            assert!(now == before, "{} is not as it was: {now:?}", reading.path());
        }
    }
    let paper = desk.library.find(&paper.path()).unwrap();
    assert_eq!(paper.info.pdf.as_ref().unwrap().file, "My Paper (2025).pdf");
    assert!(paper.check().unwrap().1.is_empty());
    assert!(refusal(desk.library.take_back_pdf(&paper)).contains("no earlier PDF"));
}

fn page_of(lines: &[(i32, i32, &'static str)]) -> Page<'static> {
    page(lines)
}

#[test]
fn a_file_that_cannot_take_the_place_changes_nothing() {
    let desk = desk();
    let paper = desk.paper();
    let list = || {
        let mut names: Vec<_> =
            std::fs::read_dir(&paper.dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        names.retain(|n| !n.starts_with(".lock"));
        names.sort();
        names
    };
    let before = (list(), std::fs::read(paper.pdf()).unwrap());
    let same = std::fs::read(paper.pdf()).unwrap();
    assert!(refusal(desk.library.replace_pdf(&paper, &same, "same.pdf")).contains("same PDF"));
    assert!(refusal(desk.library.replace_pdf(&paper, &pdf(&[page(&[])]), "scan.pdf")).contains("scan"));
    assert!(desk.library.replace_pdf(&paper, b"not a pdf", "x.pdf").is_err());
    let topic = desk.library.open_topic("Flow").unwrap();
    assert!(refusal(desk.library.replace_pdf(&topic, &full(), "x.pdf")).contains("Only a paper"));
    assert_eq!((list(), std::fs::read(paper.pdf()).unwrap()), before);
}

#[test]
fn a_word_file_can_take_the_place_of_a_pdf() {
    let desk = desk();
    let paper = desk.paper();
    desk.library.replace_pdf(&paper, b"The change in flow was -0.5 litres per minute at rest.", "full.txt").unwrap();
    let now = desk.library.find(&paper.path()).unwrap();
    assert_eq!(now.info.original.as_ref().unwrap().file, "original.txt");
    assert!(now.text().unwrap().find(FLOW, None).is_ok());
    // and a PDF again, so that nothing is left of the text file
    desk.library.replace_pdf(&now, &full(), "full.pdf").unwrap();
    let now = desk.library.find(&paper.path()).unwrap();
    assert!(now.info.original.is_none() && !now.dir.join("original.txt").exists());
}

#[test]
fn words_that_a_quick_hand_marked_only_in_part_move_too() {
    let desk = desk();
    let paper = desk.paper();
    let place = marked(&paper, PRESSURE, 1);
    // "pressure rose by 1.5 mmHg in every pat"
    let cut = Passage { text: "essure rose by 1.5 mmHg in every pat".into(), ..place };
    paper.comment(cut, "More blood than before.").unwrap();
    // a part of a word that stands twice: its neighbours say which one it is
    let twice = marked(&paper, TWICE, 2);
    paper
        .comment(Passage { text: "ntence is printed on two pages of the pa".into(), ..twice }, "The second one.")
        .unwrap();

    assert_eq!(desk.library.replace_pdf(&paper, &full(), "full text.pdf").unwrap(), (2, 0));
    let paper = desk.library.find(&paper.path()).unwrap();
    let places: Vec<_> = paper.remarks().unwrap().comments.into_iter().map(|c| c.place).collect();
    let (pressure, second) =
        (marked(&paper, "pressure rose by 1.5 mmHg in every patient", 2), marked(&paper, TWICE, 3));
    assert_eq!(
        (places[0].page, &places[0].rects, places[0].text.as_str()),
        (2, &pressure.rects, pressure.text.as_str())
    );
    assert_eq!((places[1].page, places[1].rects[0][1]), (3, second.rects[0][1]));
    assert_eq!(desk.library.take_back_pdf(&paper).unwrap(), (2, 0));
}
