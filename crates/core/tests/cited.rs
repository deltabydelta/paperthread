//! What a reference leads to: a known work, a paper of the library, a place in the text.
mod common;
use common::*;
use paperthread_core::Reading;
use paperthread_core::cited::{Found, Status};
use paperthread_core::talk::Passage;
use serde_json::json;

const CITING: &[(i32, i32, &str)] = &[
    (50, 700, "Flow was measured in tubes before [1], and in trees [2]."),
    (50, 660, "References"),
    (50, 640, "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."),
    (50, 626, "[2] B. Jones, Pressure in trees, J. Flow 13 (2020) 1. doi:10.1234/trees.5"),
];

fn found(title: &str) -> Found {
    Found {
        title: title.into(),
        authors: vec!["Smith".into(), "Lee".into()],
        year: Some(2019),
        url: "https://doi.org/10.1234/tubes.1".into(),
        ..Found::default()
    }
}

fn citing(desk: &Desk) -> Reading {
    desk.with(CITING)
}

/// The PDF of a paper that is in the library already comes in for an entry.
fn lead_to(desk: &Desk, paper: &Reading, entry: &str, other: &Reading) {
    let same = desk.library.bring_in(&std::fs::read(other.pdf()).unwrap(), "x.pdf", paper, Some(entry)).unwrap();
    assert_eq!((same.path(), &same.info.title), (other.path(), &other.info.title));
}

#[test]
fn what_was_found_for_a_reference_is_kept() {
    let desk = desk();
    let paper = citing(&desk);
    let view = desk.library.references(&paper).unwrap();
    assert_eq!(view.entries.len(), 2);
    assert_eq!((view.entries[0].status, view.marks.len()), (Status::Open, 2));
    let entry = view.entries[0].text.clone();
    paper.keep_found(&entry, Some(found("Flow in long and very narrow glass tubes"))).unwrap();
    paper.keep_found(&view.entries[1].text, None).unwrap();
    let view = desk.library.references(&paper).unwrap();
    assert_eq!(view.entries[0].found.as_ref().unwrap().year, Some(2019));
    assert_eq!((view.entries[0].status, view.entries[1].status), (Status::ByHand, Status::Unknown));
}

#[test]
fn a_reference_leads_to_a_paper_of_the_library_and_back() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    let entry = desk.library.references(&paper).unwrap().entries[0].text.clone();
    paper.keep_found(&entry, Some(found("Flow in tubes"))).unwrap();
    lead_to(&desk, &paper, &entry, &other);
    let view = desk.library.references(&paper).unwrap();
    assert_eq!(view.entries[0].status, Status::Here);
    assert_eq!(view.entries[0].paper.as_ref().unwrap().path, other.path());
    assert_eq!(view.entries[0].paper.as_ref().unwrap().label, "Smith 2019");
    let back = desk.library.references(&other).unwrap().cited_by;
    assert_eq!(back.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), [paper.path()]);
    let own = std::fs::read(paper.pdf()).unwrap();
    assert!(desk.library.bring_in(&own, "x.pdf", &paper, Some(&entry)).is_err(), "a paper does not cite itself");
}

#[test]
fn a_paper_that_is_there_already_is_recognised() {
    let desk = desk();
    let paper = citing(&desk);
    // one by the title it was given, the other by the DOI on its first page
    let title = "Flow in long and very narrow glass tubes";
    let one = desk.library.open_document(&pdf(&[page(PAGE_1)]), "a.pdf", Some(title)).unwrap();
    let two = desk.with(&[(50, 700, "Pressure in trees https://doi.org/10.1234/TREES.5 is a paper of 2020")]);
    let view = desk.library.references(&paper).unwrap();
    let paths: Vec<_> = view.entries.iter().map(|e| e.paper.as_ref().unwrap().path.clone()).collect();
    assert_eq!(paths, [one.path(), two.path()]);
}

#[test]
fn papers_lie_beside_each_other_until_they_are_taken_away() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    paper.put_beside(&other).unwrap();
    paper.put_beside(&other).unwrap();
    let tabs = desk.library.references(&paper).unwrap().beside;
    assert_eq!((tabs.len(), tabs[0].title.as_str(), tabs[0].pages), (1, "My Paper (2025)", 2));
    paper.take_away(&other).unwrap();
    assert!(desk.library.references(&paper).unwrap().beside.is_empty());
    assert!(paper.put_beside(&paper).is_err());
}

#[test]
fn a_link_between_two_papers_is_seen_from_both() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    let beside = |of: &Reading| -> Vec<String> {
        desk.library.references(of).unwrap().beside.into_iter().map(|p| p.path).collect()
    };
    paper.put_beside(&other).unwrap();
    assert_eq!((beside(&paper), beside(&other)), (vec![other.path()], vec![paper.path()]));
    // made from both sides it is still one link
    other.put_beside(&paper).unwrap();
    assert_eq!((beside(&paper), beside(&other)), (vec![other.path()], vec![paper.path()]));
    let cards = desk.library.overview().unwrap().readings;
    let card = |path: String| cards.iter().find(|c| c.path == path).unwrap().beside.clone();
    assert_eq!((card(paper.path()), card(other.path())), (vec![other.path()], vec![paper.path()]));
    // and it is taken away from both, whichever side it was made from
    other.take_away(&paper).unwrap();
    assert_eq!((beside(&paper), beside(&other)), (vec![], vec![]));
}

#[test]
fn marked_words_can_lead_to_a_reference_too() {
    let desk = desk();
    let paper = citing(&desk);
    let entry = desk.library.references(&paper).unwrap().entries[1].text.clone();
    paper.put_place(1, vec![[0.1, 0.1, 0.2, 0.12]], "in trees", &entry).unwrap();
    // words that are not in the list stand for a work of their own
    paper.put_place(1, vec![[0.3, 0.1, 0.4, 0.12]], "PARSE", "The PARSE challenge 2022").unwrap();
    let view = desk.library.references(&paper).unwrap();
    assert_eq!(view.places.len(), 2);
    assert_eq!((view.places[0].entry, view.places[1].entry), (2, 3));
    assert_eq!((view.entries.len(), view.entries[2].text.as_str()), (3, "The PARSE challenge 2022"));
    assert!(view.entries[2].page.is_none());
    assert!(paper.put_place(9, vec![[0.1, 0.1, 0.2, 0.2]], "x", &entry).is_err(), "there is no page 9");
}

#[test]
fn a_paper_that_only_came_as_a_reference_is_told_apart() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    let entries = desk.library.references(&paper).unwrap().entries;
    paper.keep_found(&entries[0].text, Some(found("Assumptions"))).unwrap();
    let bring = |pdf: &[u8], entry: usize| {
        desk.library.bring_in(pdf, "some file.pdf", &paper, Some(&entries[entry].text)).unwrap()
    };
    let fresh = bring(&pdf(&[page(PAGE_2)]), 0);
    assert_eq!(fresh.info.title, "Assumptions");
    let known = bring(&std::fs::read(other.pdf()).unwrap(), 1);
    assert_eq!((known.path(), known.info.title.as_str()), (other.path(), "My Paper (2025)"));
    let beside = desk.library.bring_in(&pdf(&[page(PAGE_1)]), "some file.pdf", &paper, None).unwrap();
    assert_eq!((beside.info.title.as_str(), &beside.info.came_with), ("some file", &None));
    let cards = desk.library.overview().unwrap().readings;
    let only = |path: String| cards.iter().find(|c| c.path == path).unwrap().only_cited;
    assert_eq!((only(fresh.path()), only(other.path()), only(paper.path())), (true, false, false));
    fresh.talk().say("I read this one now.").unwrap();
    let cards = desk.library.overview().unwrap().readings;
    assert!(!cards.iter().find(|c| c.path == fresh.path()).unwrap().only_cited);
}

#[test]
fn a_statement_can_rest_on_a_paper_that_is_cited() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    let quote = json!({"text": "The pressure rose by 1.5 mmHg in every patient", "paper": other.path()});
    let table = json!({"page": 1, "box": [45, 290, 300, 330], "label": "Table 2", "paper": other.path()});
    let note = said_with(json!({"points": [{"text": "It rose by 1.5 mmHg.", "quotes": [quote], "boxes": [table]}]}));
    let added = paper.add_notes(note, false).unwrap();
    assert!(added.warnings.is_empty(), "{:?}", added.warnings);
    let links = paper.notes().unwrap().remove(0).points.remove(0).links;
    assert!(links.iter().all(|l| l.paper() == Some(&other.path())), "{links:?}");
    assert_eq!(paper.check().unwrap(), (2, vec![]));
    let text = std::fs::read_to_string(paper.dir.join("notes.md")).unwrap();
    assert!(
        text.contains(&format!("[[{}/notes|{}]], page 1: \"The pressure rose", other.path(), other.name())),
        "{text}"
    );
    for bad in ["papers/nobody", "../secret", "papers/../../x", "topics/x"] {
        let quote = json!({"text": "The pressure rose by 1.5 mmHg in every patient", "paper": bad});
        assert!(
            paper.add_notes(said_with(json!({"points": [{"text": "x", "quotes": [quote]}]})), false).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_question_can_be_about_marked_words() {
    let desk = desk();
    let paper = citing(&desk);
    let passage =
        Passage { paper: None, page: 1, text: "in trees [2]".into(), rects: vec![[0.1, 0.1, 0.2, 0.2]], lost: None };
    paper.talk().ask("What is meant here?", Some(passage.clone()), None).unwrap();
    paper.talk().ask("And in this one?", None, Some("papers/smith-2020".into())).unwrap();
    paper.talk().say("Thanks.").unwrap();
    let messages = paper.talk().messages().unwrap();
    assert_eq!((messages[0].about.as_ref(), messages[1].about.as_ref()), (Some(&passage), None));
    let shown: Vec<_> = messages.iter().map(|m| m.shown.as_deref()).collect();
    assert_eq!(shown, [None, Some("papers/smith-2020"), None], "the paper on the screen is kept with the words");
}

#[test]
fn the_overview_knows_which_papers_cite_each_other() {
    let desk = desk();
    let (paper, other) = (citing(&desk), desk.paper());
    let entry = desk.library.references(&paper).unwrap().entries[0].text.clone();
    lead_to(&desk, &paper, &entry, &other);
    let cards = desk.library.overview().unwrap().readings;
    let cites = |path: String| cards.iter().find(|c| c.path == path).unwrap().cites.clone();
    assert_eq!((cites(paper.path()), cites(other.path())), (vec![other.path()], vec![]));
}
