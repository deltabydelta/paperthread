//! Opening papers, finding quotes, and the rules for notes.
mod common;
use common::*;
use paperthread_core::notes::{BoxDraft, Kind, Link};
use paperthread_core::text::numbers_missing;
use paperthread_core::{Reading, pdf as engine};
use serde_json::json;

fn quote(r: &Reading, text: &str) -> (usize, String, Vec<[f32; 4]>) {
    match r.quote_link(text, None).unwrap() {
        Link::Quote { page, text, rects, .. } => (page, text, rects),
        other => panic!("{other:?}"),
    }
}

fn table(page: usize, bounds: [f32; 4], label: &str) -> BoxDraft {
    BoxDraft { page, bounds, label: label.into(), paper: None }
}

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

// ------------------------------------------------------------------------------ finding a quote

#[test]
fn a_quote_gives_its_page_and_position() {
    let desk = desk();
    let (page, _, rects) = quote(&desk.paper(), "The change in flow was -0.5 litres per minute");
    let [[x0, y0, _, y1]] = rects[..] else { panic!("{rects:?}") };
    assert_eq!(page, 1);
    assert!(near(x0 * 600.0, 50.0, 1.0), "printed at x = 50, found {}", x0 * 600.0);
    let baseline = (800.0 - 650.0) / 800.0;
    assert!(y0 < baseline && baseline < y1 + 0.001 && (y1 - y0) * 800.0 < 16.0, "{y0} {y1}");
}

#[test]
fn a_quote_over_a_line_end_gives_one_box_per_line_and_joins_the_word() {
    let desk = desk();
    let (_, text, rects) = quote(&desk.paper(), "in every patient of the remodeling group after the operation");
    assert_eq!(rects.len(), 2);
    assert_eq!(text, "in every patient of the remodeling group after the operation");
}

#[test]
fn a_word_split_between_tight_lines_belongs_to_both() {
    let desk = desk();
    let paper = desk.with(&[
        (50, 700, "We measured the flow in both main branches of the pul-"),
        (50, 691, "monary artery at rest."),
    ]);
    let (_, text, rects) = quote(&paper, "both main branches of the pulmonary artery at rest");
    assert_eq!(text, "both main branches of the pulmonary artery at rest.");
    assert!(rects.len() == 2 && rects[0][0] > 0.2 && rects[1][2] < 0.3, "{rects:?}");
}

#[test]
fn odd_letters_do_not_spoil_the_highlight() {
    let desk = desk();
    let extra = "1 0 0 1 50 700 Tm (Then the two spheres ) Tj /F1 0.1 Tf 100 0 0 100 150 700 Tm (S) Tj \
                 /F1 10 Tf 1 0 0 1 160 700 Tm (were set on the vessel by T\\250uretken.) Tj ";
    let paper = desk.library.open_document(&pdf(&[Page { extra, ..Page::default() }]), "p.pdf", None).unwrap();
    let (_, text, rects) = quote(&paper, "the two spheres S were set on the vessel by Turetken");
    assert!(text.ends_with("Turetken."), "{text}");
    assert!(rects.len() == 1 && (rects[0][3] - rects[0][1]) * 800.0 < 20.0, "{rects:?}");
}

#[test]
fn a_highlight_leaves_out_the_space_between_columns() {
    let desk = desk();
    let paper =
        desk.with(&[(50, 700, "WSS"), (150, 700, "Wall shear stress"), (50, 685, "RV"), (150, 685, "Right ventricle")]);
    let rects = quote(&paper, "WSS Wall shear stress RV Right ventricle").2;
    assert!(rects.len() == 4 && rects.iter().all(|r| r[2] < 0.15 || r[0] > 0.24), "{rects:?}");
}

#[test]
fn a_quote_that_differs_in_meaning_is_refused() {
    let desk = desk();
    let paper = desk.paper();
    for wrong in [
        "The pressure rose by 15 mmHg in every patient",  // decimal point lost
        "The change in flow was 0.5 litres per minute",   // minus sign lost
        "The pressure fell by 1.5 mmHg in every patient", // one word changed
        "after the operation (n = 1",                     // number cut short
        "0.5 litres per minute at rest",                  // leading minus sign lost
    ] {
        assert!(paper.quote_link(wrong, None).is_err(), "{wrong}");
    }
}

#[test]
fn a_refusal_shows_the_real_text() {
    let desk = desk();
    let text = refusal(desk.paper().quote_link("The pressure fell by 1.5 mmHg in every patient", None));
    assert!(text.contains("rose by 1.5 mmHg"), "{text}");
}

#[test]
fn a_refusal_says_what_to_do_with_a_sentence_split_over_columns() {
    let desk = desk();
    let paper = desk.with(&[
        (50, 700, "The narrowing rules were taken from work"),
        (50, 686, "that was done before and are based on"),
        (50, 400, "FIGURE 1 A drawing that stands below the text"),
        (320, 700, "tissue findings in a different disease."),
        (320, 686, "No tissue was taken in this study."),
    ]);
    let text = refusal(paper.quote_link("done before and are based on tissue findings in a different disease", None));
    assert!(text.contains("two quotes"), "{text}");
}

#[test]
fn typographic_variants_match() {
    let desk = desk();
    let (_, text, _) = quote(&desk.paper(), "The change in flow was \u{2212}0.5  litres per\nminute");
    assert!(text.starts_with("The change in flow was -0.5 litres"));
}

#[test]
fn shown_text_has_no_loose_comma_at_its_end() {
    let desk = desk();
    let paper = desk.with(&[(50, 700, "We measured flow in both main branches, then in the trunk.")]);
    assert!(quote(&paper, "We measured flow in both main branches").1.ends_with("branches"));
}

#[test]
fn a_real_hyphen_at_a_line_end_is_kept() {
    let desk = desk();
    let paper = desk.with(&[
        (50, 700, "Flow was measured post surgery and again in the post-"),
        (50, 686, "intervention scan, and the simu-"),
        (50, 672, "lated flow followed the in-"),
        (50, 658, "put. This intervention had one input."),
    ]);
    assert!(quote(&paper, "again in the post-intervention scan").1.contains("post-intervention scan"));
    assert!(quote(&paper, "and the simulated flow followed").1.contains("the simulated flow"));
    assert!(quote(&paper, "again in the postintervention scan").1.contains("in the post"));
    assert!(quote(&paper, "simulated flow followed the input").1.ends_with("the input."));
}

#[test]
fn raised_numbers_stand_apart_from_their_word() {
    let desk = desk();
    let extra = "1 0 0 1 50 700 Tm (We found this in many different humans) Tj 6 Ts /F1 6 Tf (10,11) Tj \
                 0 Ts /F1 10 Tf (. The flow was 10) Tj 6 Ts /F1 6 Tf (3) Tj 0 Ts /F1 10 Tf ( cells and more.) Tj \
                 1 0 0 1 50 660 Tm (A S) Tj /F1 7 Tf (MITH) Tj /F1 10 Tf ( wrote these last words here.) Tj ";
    let paper = desk.library.open_document(&pdf(&[Page { extra, ..Page::default() }]), "p.pdf", None).unwrap();
    assert_eq!(quote(&paper, "We found this in many different humans").1, "We found this in many different humans");
    let cells = quote(&paper, "The flow was 10 3 cells and more").1;
    assert_eq!(numbers_missing("103 cells", &cells), ["103"], "ten to the third is not 103");
    assert!(
        quote(&paper, "A Smith wrote these last words").1.starts_with("A SMITH wrote"),
        "small capitals are one word"
    );
}

#[test]
fn a_repeated_sentence_needs_a_page() {
    let desk = desk();
    let paper = desk.paper();
    let sentence = "This sentence is printed on two pages of the paper.";
    assert!(refusal(paper.quote_link(sentence, None)).contains("pages 1, 2"));
    assert!(matches!(paper.quote_link(sentence, Some(2)), Ok(Link::Quote { page: 2, .. })));
}

#[test]
fn a_very_short_quote_is_refused() {
    let desk = desk();
    assert!(refusal(desk.paper().quote_link("the operation", None)).contains("at least"));
}

#[test]
fn a_quote_beside_a_dash_or_a_loose_comma_is_found_again() {
    let desk = desk();
    let paper = desk.with(&[
        (
            50,
            700,
            "We saw that the pressure stayed high in one patient\u{2014} despite a complete and careful operation.",
        ),
        (50, 680, "Counted in s -2 the value was small , but not zero."),
    ]);
    for (text, saved) in [
        ("the pressure stayed high in one patient", "the pressure stayed high in one patient"),
        ("despite a complete and careful operation", "despite a complete and careful operation."),
        ("in s -2 the value was small ,", "in s -2 the value was small"),
    ] {
        assert_eq!(quote(&paper, text).1, saved);
        paper.add_notes(said_with(json!({"points": [{"text": "It stayed high.", "quotes": [text]}]})), false).unwrap();
    }
    assert_eq!(paper.check().unwrap(), (3, vec![]));
}

#[test]
fn cropped_and_turned_pages_give_places_on_the_visible_page() {
    let line = "These seven words sit on this page";
    let place = |crop, rotate| {
        let desk = desk();
        let page = Page { lines: vec![(50, 700, line)], crop, rotate, ..Page::default() };
        let paper = desk.library.open_document(&pdf(&[page]), "p.pdf", None).unwrap();
        let rects = quote(&paper, line).2;
        let edge = |k: usize, f: fn(f32, f32) -> f32| rects.iter().map(|r| r[k]).reduce(f).unwrap();
        [edge(0, f32::min), edge(1, f32::min), edge(2, f32::max), edge(3, f32::max)]
    };
    let [x0, y0, _, y1] = place(Some([40, 100, 540, 780]), None);
    let baseline = (780.0 - 700.0) / 680.0;
    assert!(near(x0, 10.0 / 500.0, 0.003) && y0 < baseline && baseline < y1 + 0.001, "{x0} {y0} {y1}");
    // turned clockwise by 90 degrees, the text at (50, 700) runs down from the top right
    let [x0, y0, x1, _] = place(None, Some(90));
    assert!(x0 - 0.005 <= 700.0 / 800.0 && 700.0 / 800.0 <= x1 + 0.005 && near(y0, 50.0 / 600.0, 0.005));
    // upside down: it ends 50 points from the right side and runs to the left
    let [_, y0, x1, y1] = place(None, Some(180));
    assert!(near(x1, 550.0 / 600.0, 0.003) && y0 - 0.005 <= 700.0 / 800.0 && 700.0 / 800.0 <= y1 + 0.005);
    // turned by 270 degrees: it runs up on the left side
    let [x0, _, x1, y1] = place(None, Some(270));
    assert!(x0 - 0.005 <= 100.0 / 800.0 && 100.0 / 800.0 <= x1 + 0.005 && near(y1, 550.0 / 600.0, 0.005));
}

// ------------------------------------------------------------------------------ boxes

#[test]
fn a_box_needs_its_label_on_that_page() {
    let desk = desk();
    let paper = desk.paper();
    let Link::Box { page: 1, rects, .. } = paper.box_link(&table(1, [45.0, 290.0, 300.0, 330.0], "Table 2")).unwrap()
    else {
        panic!()
    };
    assert!(near(rects[0][0], 45.0 / 600.0, 1e-4));
    assert!(refusal(paper.box_link(&table(2, [45.0, 290.0, 300.0, 330.0], "Table 2"))).contains("Table 2"));
    assert!(paper.box_link(&table(1, [45.0, 290.0, 300.0, 330.0], "Table 2, mean row")).is_ok());
    assert!(refusal(paper.box_link(&table(1, [45.0, 290.0, 300.0, 330.0], "Table 7, mean row"))).contains("Table 7"));
}

#[test]
fn a_bad_box_is_refused() {
    let desk = desk();
    let paper = desk.paper();
    for bounds in
        [[300., 290., 45., 330.], [45., 290., 900., 330.], [45., 290., 47., 292.], [f32::NAN, 290., 300., 330.]]
    {
        assert!(paper.box_link(&table(1, bounds, "Table 2")).is_err(), "{bounds:?}");
    }
    assert!(paper.box_link(&table(0, [45., 290., 300., 330.], "Table 2")).is_err());
    assert!(paper.box_link(&table(9, [45., 290., 300., 330.], "Table 2")).is_err());
}

#[test]
fn a_picture_has_one_pixel_per_point_and_a_box_two() {
    let desk = desk();
    let paper = desk.paper();
    let out = desk.folder.path().join("page.png");
    engine::picture(&paper.pdf(), 1, None, &[], &out).unwrap();
    assert_eq!(image::image_dimensions(&out).unwrap(), (600, 800));
    engine::picture(&paper.pdf(), 1, Some([45.0, 290.0, 300.0, 330.0]), &[], &out).unwrap();
    assert_eq!(image::image_dimensions(&out).unwrap(), (510, 80));
    let ink = image::open(&out).unwrap().to_luma8().pixels().filter(|p| p.0[0] < 128).count();
    assert!(ink > 100, "the table's words must be in the box, found {ink} dark pixels");
    assert!(engine::picture(&paper.pdf(), 3, None, &[], &out).is_err());
}

#[test]
fn a_picture_shows_what_the_reader_wrote_by_hand() {
    let desk = desk();
    let paper = desk.paper();
    let out = desk.folder.path().join("page.png");
    // an empty part of the page, crossed by one line of the pen
    let line = vec![vec![[0.5, 0.7], [0.75, 0.7]]];
    let coloured = |part| {
        engine::picture(&paper.pdf(), 1, part, &line, &out).unwrap();
        let (mut n, picture) = (0, image::open(&out).unwrap().to_rgb8());
        picture.pixels().for_each(|p| n += usize::from(p.0[0].saturating_sub(p.0[1]) > 40));
        n
    };
    let whole = coloured(None);
    assert!((250..900).contains(&whole), "150 points long and about two wide, found {whole}");
    let part = coloured(Some([300.0, 540.0, 450.0, 580.0]));
    assert!(part > 2 * whole, "twice the size in a box, found {part}");
}

// ------------------------------------------------------------------------------ notes

#[test]
fn notes_are_saved_with_checked_links() {
    let desk = desk();
    let paper = desk.paper();
    paper.talk().begin("Some model", true).unwrap();
    assert_eq!(paper.add_notes(json!({"notes": [said()]}), false).unwrap().ids, ["n1"]);
    let note = &Reading::load(&paper.dir).unwrap().notes().unwrap()[0];
    assert!(matches!(note.points[0].links[0], Link::Quote { page: 1, .. }));
    assert_eq!(note.by.as_deref(), Some("Some model"));
    assert!(std::fs::read_to_string(paper.dir.join("notes.md")).unwrap().contains("It rose by 1.5 mmHg."));
}

#[test]
fn all_refusals_are_reported_together_and_nothing_is_saved() {
    let desk = desk();
    let paper = desk.paper();
    let bad = said_with(json!({"points": [
        {"text": "x", "quotes": ["words that are nowhere in this paper", "other words that are not there either"]},
        {"text": "y", "boxes": [{"page": 1, "box": [45, 290, 300, 330], "label": "Table 9"}]}]}));
    let text = refusal(paper.add_notes(json!([said(), bad, said_with(json!({"verdict": "maybe"}))]), false));
    for part in ["nowhere", "not there either", "Table 9", "maybe"] {
        assert!(text.contains(part), "{part} is missing in: {text}");
    }
    assert!(paper.notes().unwrap().is_empty());
}

#[test]
fn a_statement_needs_a_link_or_the_mark_outside() {
    let desk = desk();
    let paper = desk.paper();
    let bare = json!({"points": [{"text": "No evidence given."}]});
    assert!(refusal(paper.add_notes(said_with(bare), false)).contains("outside"));
    let mut both = said();
    both["points"].as_array_mut().unwrap().push(json!({"text": "My own background.", "outside": true}));
    paper.add_notes(both, false).unwrap();
    assert!(paper.notes().unwrap()[0].points[1].outside);
}

#[test]
fn a_verdict_cannot_rest_on_outside_knowledge_alone() {
    let desk = desk();
    let paper = desk.paper();
    let own = json!({"text": "That is a rise of 28 percent.", "outside": true,
                     "boxes": [{"page": 1, "box": [45, 290, 300, 330], "label": "Table 2"}]});
    assert!(refusal(paper.add_notes(said_with(json!({"verdict": "wrong", "points": [own]})), false)).contains("quote"));
    let mut both = said();
    both["points"].as_array_mut().unwrap().push(own);
    assert!(paper.add_notes(both, false).unwrap().warnings.is_empty());
}

#[test]
fn not_in_the_paper_needs_a_search_that_is_counted() {
    let desk = desk();
    let paper = desk.paper();
    let note = json!({"verdict": "not_in_paper", "points": [{"text": "The paper is silent.", "outside": true}]});
    assert!(refusal(paper.add_notes(said_with(note.clone()), false)).contains("searched"));
    let mut note = said_with(note);
    note["searched"] = json!(["biopsy", "both lungs"]);
    paper.add_notes(note, false).unwrap();
    let found: Vec<_> = paper.notes().unwrap()[0].searched.iter().map(|s| (s.count, s.pages.clone())).collect();
    assert_eq!(found, [(0, vec![]), (1, vec![2])]);
}

#[test]
fn the_reader_speaks_first() {
    let desk = desk();
    let paper = desk.paper();
    let missed = |kind: &str| {
        json!({"kind": kind, "heading": "An assumption", "points": [
            {"text": "Both lungs are treated alike.", "quotes": ["the narrowing was the same in both lungs"]}]})
    };
    for kind in ["missed", "summary"] {
        assert!(refusal(paper.add_notes(missed(kind), false)).contains("reader"));
    }
    paper.add_notes(missed("question"), false).unwrap(); // a question is allowed while reading
    paper.add_notes(missed("summary"), true).unwrap(); // they asked for it
    paper.add_notes(json!([said(), missed("missed")]), false).unwrap();
    let kinds: Vec<Kind> = paper.notes().unwrap().iter().map(|n| n.kind).collect();
    assert_eq!(kinds, [Kind::Question, Kind::Summary, Kind::Said, Kind::Missed]);
}

#[test]
fn a_number_missing_from_the_evidence_is_reported() {
    let desk = desk();
    let paper = desk.paper();
    let quote = "The pressure rose by 1.5 mmHg in every patient";
    let wrong = json!({"points": [{"text": "It rose by 7 mmHg.", "quotes": [quote]}]});
    assert!(paper.add_notes(said_with(wrong), false).unwrap().warnings[0].contains('7'));
    let good = json!({"points": [{"text": "Table 2 gives one mean of 20.", "boxes": [
        {"page": 1, "box": [45, 290, 300, 330], "label": "Table 2"}]}]});
    assert!(paper.add_notes(said_with(good), false).unwrap().warnings.is_empty());
}

#[test]
fn a_rounded_number_is_no_false_alarm() {
    for (statement, printed, missing) in [
        ("33 mmHg", "33.0 (2.1)", ""),
        ("about 13", "13.21", ""),
        ("0.5", "0.50", ""),
        ("8 of 11", "8.43 in 11", ""),
        ("two of them", "2 patients", ""),
        ("1,200 cells", "1200 cells", ""),
        ("13.3", "13.21", "13.3"),
        ("15", "1.5", "15"),
        ("14", "13.21", "14"),
        ("0.52", "0.5", "0.52"),
    ] {
        assert_eq!(numbers_missing(statement, printed).join(" "), missing, "{statement} against {printed}");
    }
}

#[test]
fn wrong_forms_are_explained() {
    let desk = desk();
    let paper = desk.paper();
    for (points, part) in [
        (json!([{"text": "x", "qoutes": ["y"]}]), "qoutes"),
        (json!([{"text": "x", "boxes": [{"box": [45, 290, 300, 330], "label": "Table 2"}]}]), "page"),
        (json!([{"text": "x", "quotes": [{"text": "only this", "pgae": 3}]}]), "a quote is a text"),
        (json!([]), "no points"),
    ] {
        let text = refusal(paper.add_notes(said_with(json!({"points": points})), false));
        assert!(text.contains(part), "{part} is missing in: {text}");
    }
}

#[test]
fn numbers_of_notes_are_never_used_twice_and_a_new_version_keeps_its_place() {
    let desk = desk();
    let paper = desk.paper();
    let ids = || paper.notes().unwrap().into_iter().map(|n| n.id).collect::<Vec<_>>();
    paper.add_notes(json!([said(), said()]), false).unwrap();
    paper.remove_note("n2").unwrap();
    paper.add_notes(said(), false).unwrap();
    assert_eq!(ids(), ["n1", "n3"]);
    paper.replace_note("n1", &said_with(json!({"heading": "New words"}))).unwrap();
    assert_eq!(ids(), ["n1", "n3"]);
    assert_eq!(paper.notes().unwrap()[0].heading, "New words");
    assert!(paper.remove_note("n9").is_err());
}

// ------------------------------------------------------------------------------ the library

#[test]
fn the_library_keeps_its_own_copy_and_leaves_the_original_alone() {
    let desk = desk();
    let original = desk.folder.path().join("My Paper (2025).pdf");
    let bytes = pdf(&[page(PAGE_1), page(PAGE_2)]);
    std::fs::write(&original, &bytes).unwrap();
    let paper = desk.library.open_file(&original, None).unwrap();
    assert_eq!(paper.path(), "papers/my-paper-2025");
    assert_eq!(std::fs::read(&original).unwrap(), bytes);
    assert_eq!(std::fs::read(paper.pdf()).unwrap(), bytes);
    paper.add_notes(said(), false).unwrap();
    std::fs::remove_file(&original).unwrap(); // moved or deleted later: the links still work
    assert_eq!(Reading::load(&paper.dir).unwrap().check().unwrap(), (1, vec![]));
}

#[test]
fn the_same_pdf_is_kept_once_whatever_its_name_or_place() {
    let desk = desk();
    let bytes = pdf(&[page(PAGE_1)]);
    let first = desk.library.open_document(&bytes, "a.pdf", Some("Smith 2020")).unwrap();
    first.add_notes(said(), false).unwrap();
    let again = desk.library.open_document(&bytes, "copy.pdf", None).unwrap();
    assert_eq!((again.dir.clone(), again.info.title.as_str()), (first.dir.clone(), "Smith 2020"));
    assert_eq!(again.notes().unwrap().len(), 1);
    let renamed = desk.library.open_document(&bytes, "a.pdf", Some("Smith 2021")).unwrap();
    assert_eq!((renamed.dir, renamed.info.title.as_str()), (first.dir, "Smith 2021"));
    assert_eq!(desk.library.readings().unwrap().len(), 1);
}

#[test]
fn two_papers_with_one_name_get_two_folders() {
    let desk = desk();
    desk.library.open_document(&pdf(&[page(PAGE_1)]), "a.pdf", None).unwrap();
    assert_eq!(desk.library.open_document(&pdf(&[page(PAGE_2)]), "a.pdf", None).unwrap().name(), "a-2");
}

#[test]
fn a_changed_pdf_is_noticed() {
    let desk = desk();
    let paper = desk.paper();
    paper.add_notes(said(), false).unwrap();
    std::fs::write(paper.pdf(), pdf(&[page(PAGE_2)])).unwrap();
    let problems = Reading::load(&paper.dir).unwrap().check().unwrap().1.join("\n");
    assert!(problems.contains("changed") && problems.contains("n1"), "{problems}");
}

#[test]
fn what_cannot_be_read_is_refused_and_leaves_nothing_behind() {
    let desk = desk();
    let open = |bytes: &[u8]| refusal(desk.library.open_document(bytes, "x.pdf", None));
    assert!(open(&pdf(&[page(&[])])).contains("no readable text"));
    assert!(open(b"just some words").contains("not a PDF"));
    assert!(open(b"%PDF-1.4 and then nonsense").contains("could not be read"));
    assert!(desk.library.readings().unwrap().is_empty());
    let left: Vec<_> =
        std::fs::read_dir(desk.library.root.join("papers")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, [".lock"]);
}

#[test]
fn a_reading_is_found_by_name_and_never_outside_the_library() {
    let desk = desk();
    let paper = desk.paper();
    for name in ["my-paper-2025", "papers/my-paper-2025", "/papers/my-paper-2025/"] {
        assert_eq!(desk.library.find(name).unwrap().dir, paper.dir);
    }
    for name in ["topics/my-paper-2025", "../papers/my-paper-2025", "papers/../papers/my-paper-2025", "papers", ""] {
        assert!(desk.library.find(name).is_err(), "{name}");
    }
}
