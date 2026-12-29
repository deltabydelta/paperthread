//! Several papers in one project: one conversation and one set of notes over all of them.
mod common;
use common::*;
use paperthread_core::Reading;
use paperthread_core::reading::Shelf;
use serde_json::json;
use std::fs::{create_dir_all, write};

const TUBES: &[(i32, i32, &str)] = &[
    (50, 700, "Halving the radius raised the resistance sixteen times."),
    (50, 660, "The pulse was not measured in any of the tubes."),
];

/// Two papers in the project "Flow".
fn flow(desk: &Desk) -> (Reading, Reading, Reading) {
    let (one, two) = (desk.paper(), desk.with(TUBES));
    let project = desk.library.open_project("Flow", &[&one, &two]).unwrap();
    (project, one, two)
}

fn papers(project: &Reading) -> Vec<String> {
    project.papers().unwrap().iter().map(Reading::path).collect()
}

#[test]
fn a_project_holds_its_papers_in_their_order() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    assert_eq!((project.path().as_str(), project.info.shelf), ("projects/flow", Shelf::Projects));
    assert_eq!(papers(&project), [one.path(), two.path()]);
    assert_eq!(desk.library.find("projects/flow").unwrap().info.title, "Flow");
    assert_eq!(desk.library.find("flow").unwrap().path(), "projects/flow");
    assert!(refusal(project.text()).contains("Name one of its papers"), "it has no PDF of its own");
    assert!(refusal(desk.library.open_project(" ", &[&one])).contains("title"));
    assert!(refusal(desk.library.open_project("Empty", &[])).contains("at least one paper"));
    let topic = desk.library.open_topic("Flow").unwrap();
    assert!(desk.library.open_project("Topics", &[&topic]).is_err(), "only papers lie in a project");
    assert!(one.put_beside(&project).is_err(), "a project does not lie beside a paper");
}

#[test]
fn the_same_folder_again_is_the_same_project_and_another_one_is_not() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    let third = desk.with(&[(50, 700, "A third paper came into the folder later.")]);
    let again = desk.library.open_project("Flow", &[&two, &third]).unwrap();
    assert_eq!(again.path(), project.path());
    assert_eq!(papers(&again), [one.path(), two.path(), third.path()]);
    // a folder of the same name with other papers
    let other = desk.with(&[(50, 700, "Quite another paper from quite another folder.")]);
    let second = desk.library.open_project("Flow", &[&other]).unwrap();
    assert_eq!((second.path().as_str(), papers(&second)), ("projects/flow-2", vec![other.path()]));
    assert_eq!(papers(&project).len(), 3);
}

#[test]
fn a_statement_in_a_project_names_its_paper() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    let words = "Halving the radius raised the resistance sixteen times";
    let unnamed = refusal(project.add_notes(said_with(json!({"points": [{"text": "x", "quotes": [words]}]})), false));
    assert!(
        unnamed.contains("\"paper\"") && unnamed.contains(&one.path()) && unnamed.contains(&two.path()),
        "{unnamed}"
    );
    let table = json!({"page": 1, "box": [45, 290, 300, 330], "label": "Table 2"});
    assert!(project.add_notes(said_with(json!({"points": [{"text": "x", "boxes": [table]}]})), false).is_err());

    let quotes = json!([{"text": words, "paper": two.path()},
        {"text": "The pressure rose by 1.5 mmHg in every patient", "paper": one.path()}]);
    let note = said_with(json!({"points": [{"text": "It rose by 1.5 mmHg in 12 people.", "quotes": quotes}]}));
    let added = project.add_notes(note, false).unwrap();
    assert!(
        added.warnings.len() == 1 && added.warnings[0].contains("12"),
        "numbers are compared: {:?}",
        added.warnings
    );
    let links = project.notes().unwrap().remove(0).points.remove(0).links;
    assert_eq!(links.iter().map(|l| l.paper().unwrap().to_owned()).collect::<Vec<_>>(), [two.path(), one.path()]);
    assert_eq!(project.check().unwrap(), (2, vec![]));
    let text = std::fs::read_to_string(project.dir.join("notes.md")).unwrap();
    assert!(text.contains(&format!("[[{}/notes|{}]], page 1", two.path(), two.name())), "{text}");
}

#[test]
fn a_claim_is_looked_for_in_every_paper_of_a_project() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    let quote = json!({"text": "The pulse was not measured in any of the tubes", "paper": two.path()});
    let claim = |words: &[&str]| {
        said_with(json!({"verdict": "not_in_paper", "searched": words,
            "points": [{"text": "Nobody measured it.", "quotes": [quote]}]}))
    };
    project.add_notes(claim(&["pulse", "pressure", "coffee"]), false).unwrap();
    let searched = project.notes().unwrap().remove(0).searched;
    let seen: Vec<_> = searched.iter().map(|s| (s.count, s.pages.len(), s.papers.clone())).collect();
    assert_eq!(seen, [(1, 0, vec![two.path()]), (2, 0, vec![one.path()]), (0, 0, vec![])]);
    let text = std::fs::read_to_string(project.dir.join("notes.md")).unwrap();
    assert!(
        text.contains("Not in the papers") && text.contains(&format!("\"pulse\": 1 found in {}", two.path())),
        "{text}"
    );
    assert!(refusal(project.add_notes(claim(&[]), false)).contains("searched"));
    assert!(refusal(project.add_notes(said_with(json!({"verdict": "unsure"})), false)).contains("unsure"));
}

#[test]
fn a_project_shows_its_papers_and_no_references_of_its_own() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    let view = desk.library.references(&project).unwrap();
    assert_eq!(view.beside.iter().map(|p| p.path.clone()).collect::<Vec<_>>(), [one.path(), two.path()]);
    assert!(view.entries.is_empty() && view.marks.is_empty() && view.cited_by.is_empty());
    assert!(desk.library.references(&one).unwrap().beside.is_empty(), "papers of a project are not linked by that");
    project.take_away(&one).unwrap();
    assert_eq!(papers(&project), [two.path()]);
    project.put_beside(&one).unwrap();
    assert_eq!(papers(&project), [two.path(), one.path()]);
    assert!(refusal(project.add_sources(json!([]), |_, _| true)).contains("topic"));
}

#[test]
fn the_overview_tells_papers_apart_that_only_came_with_a_project() {
    let desk = desk();
    let (project, one, two) = flow(&desk);
    let alone = desk.with(&[(50, 700, "This paper was opened by itself and not yet read.")]);
    two.talk().say("I read this one by itself.").unwrap();
    let cards = desk.library.overview().unwrap().readings;
    let card = |path: String| cards.iter().find(|c| c.path == path).unwrap();
    assert_eq!(card(project.path()).beside, [one.path(), two.path()]);
    assert_eq!(card(one.path()).beside, [project.path()]);
    let only: Vec<bool> = [&project, &one, &two, &alone].map(|r| card(r.path()).only_in_project).into();
    assert_eq!(only, [false, true, false, false]);
}

#[test]
fn a_folder_of_pdfs_becomes_one_project() {
    let desk = desk();
    let folder = desk.folder.path().join("Tubes and trees");
    create_dir_all(folder.join("older")).unwrap();
    create_dir_all(folder.join(".hidden")).unwrap();
    let (one, two) = (pdf(&[page(PAGE_1), page(PAGE_2)]), pdf(&[page(TUBES)]));
    let scan = pdf(&[page(&[(50, 700, "7")])]);
    write(folder.join("b Smith.PDF"), &one).unwrap();
    write(folder.join("A Jones.pdf"), &two).unwrap();
    write(folder.join("older/copy of Smith.pdf"), &one).unwrap();
    write(folder.join("older/scan.pdf"), &scan).unwrap();
    write(folder.join("readme.txt"), "This is a text file and not a paper at all.").unwrap();
    write(folder.join(".hidden/x.pdf"), pdf(&[page(&[(50, 700, "Nobody should ever see this hidden paper.")])]))
        .unwrap();
    let opened = desk.library.open_folder(&folder, None).unwrap();
    assert_eq!(opened.project.info.title, "Tubes and trees");
    assert_eq!(papers(&opened.project), ["papers/a-jones", "papers/b-smith"], "the same file twice is one paper");
    assert!(opened.problems.len() == 1 && opened.problems[0].contains("scan.pdf"), "{:?}", opened.problems);
    assert_eq!(desk.library.readings().unwrap().len(), 3);
    // the same folder leads back to its project, also with a name of its own
    write(folder.join("c.pdf"), pdf(&[page(&[(50, 700, "This paper came into the folder a week later.")])])).unwrap();
    let again = desk.library.open_folder(&folder, None).unwrap();
    assert_eq!((again.project.path(), papers(&again.project).len()), (opened.project.path(), 3));

    let empty = desk.folder.path().join("empty");
    create_dir_all(&empty).unwrap();
    assert!(refusal(desk.library.open_folder(&empty, None)).contains("no PDF"));
    write(empty.join("scan.pdf"), &scan).unwrap();
    assert!(refusal(desk.library.open_folder(&empty, None)).contains("no readable text"));
    assert!(desk.library.open_folder(&folder.join("nowhere"), None).is_err());
}

#[test]
fn a_project_that_could_not_be_made_leaves_nothing_behind() {
    let desk = desk();
    let topic = desk.library.open_topic("Flow").unwrap();
    assert!(desk.library.open_project("Mixed", &[&desk.paper(), &topic]).is_err());
    assert_eq!(desk.library.open_project("Mixed", &[&desk.paper()]).unwrap().path(), "projects/mixed");
}
