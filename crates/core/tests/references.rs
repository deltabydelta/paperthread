//! The list of references of a paper, and the places in its text that point to it.
use paperthread_core::references::References;
use paperthread_core::text::{PaperText, Word, Words};

const SIZE: f32 = 10.0;

/// Sets lines of text: page, left edge, top edge, words. A word that begins with ^ is raised and small.
fn paper(lines: &[(usize, f32, f32, &str)]) -> PaperText {
    let mut words = Vec::new();
    for (n, (page, left, top, text)) in lines.iter().enumerate() {
        let mut x = *left;
        for word in text.split(' ') {
            let raised = word.strip_prefix('^');
            let (text, size) = (raised.unwrap_or(word), if raised.is_some() { 6.0 } else { SIZE });
            x += if raised.is_some() { 0.0 } else { 0.3 * SIZE };
            let wide = 0.5 * size * text.chars().count() as f32;
            let top = if raised.is_some() { top - 1.0 } else { *top };
            words.push(Word {
                page: *page,
                bounds: [x, top, x + wide, top + size],
                text: text.into(),
                line: n + 1,
                block: 1,
            });
            x += wide;
        }
    }
    let pages = lines.iter().map(|l| l.0).max().unwrap_or(1);
    PaperText::new(Words { pages: vec![[600.0, 800.0]; pages], words })
}

fn texts(found: &References) -> Vec<&str> {
    found.entries.iter().map(|e| e.text.as_str()).collect()
}

/// Page and numbers of every place that points to the list.
fn marks(found: &References) -> Vec<(usize, Vec<usize>)> {
    found.marks.iter().map(|m| (m.page, m.entries.clone())).collect()
}

#[test]
fn a_numbered_list_and_the_brackets_that_point_to_it() {
    let found = References::read(&paper(&[
        (1, 50.0, 100.0, "Flow was measured before [1], and later in children [2, 4]."),
        (1, 50.0, 112.0, "Others disagree [2–4]. The array a[7] is code [99]."),
        (2, 50.0, 100.0, "References"),
        (2, 50.0, 115.0, "[1] A. Smith, Flow in tubes, J. Flow 12"),
        (2, 65.0, 125.0, "(2019) 34–45."),
        (2, 50.0, 135.0, "[2] B. Jones, Pressure in trees, J. Flow 13 (2020) 1."),
        (2, 50.0, 145.0, "[3] C. Lee, A book on lungs, 2001."),
        (2, 50.0, 155.0, "[4] D. Diaz, Small vessels, 2015."),
    ]));
    assert_eq!(texts(&found)[0], "A. Smith, Flow in tubes, J. Flow 12 (2019) 34-45.");
    assert_eq!(found.entries.iter().map(|e| e.number).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert!(found.numbered);
    assert_eq!((found.entries[0].page, found.entries[0].rects.len()), (2, 2));
    assert_eq!(marks(&found), [(1, vec![1]), (1, vec![2, 4]), (1, vec![2, 3, 4])]);
}

#[test]
fn running_lines_and_numbers_at_a_line_start_do_not_disturb_the_list() {
    let mut lines = vec![
        (1, 50.0, 30.0, "Journal of Flow 12"),
        (1, 50.0, 100.0, "It is known [1] [2] [3]."),
        (1, 300.0, 780.0, "1"),
        (2, 50.0, 30.0, "Journal of Flow 13"),
        (2, 50.0, 700.0, "REFERENCES"),
        (2, 50.0, 715.0, "1. Smith A. Flow in tubes. J Flow. 2019;"),
        (2, 65.0, 725.0, "2. 34 to 45."),
        (2, 50.0, 735.0, "2. Jones B. Pressure in trees that"),
        (2, 300.0, 780.0, "2"),
        (3, 50.0, 30.0, "Journal of Flow 14"),
        (3, 65.0, 60.0, "have many branches. J Flow. 2020;13:1."),
        (3, 50.0, 70.0, "3. Lee C. A book on lungs. 2001."),
        (3, 50.0, 110.0, "Publisher's note This journal stays neutral with regard to maps."),
        (3, 300.0, 780.0, "3"),
    ];
    lines.push((3, 50.0, 120.0, "Every reader may use this text."));
    let found = References::read(&paper(&lines));
    assert_eq!(
        texts(&found),
        [
            "Smith A. Flow in tubes. J Flow. 2019; 2. 34 to 45.",
            "Jones B. Pressure in trees that have many branches. J Flow. 2020;13:1.",
            "Lee C. A book on lungs. 2001."
        ]
    );
}

#[test]
fn raised_numbers_point_to_the_list_and_powers_do_not() {
    let found = References::read(&paper(&[
        (1, 50.0, 100.0, "Flow falls with age. ^1,2 The area was 12 mm ^2 and the force 10 ^3 N."),
        (1, 50.0, 112.0, "This holds in children ^2–4 and in adults. ^3"),
        (2, 50.0, 100.0, "References"),
        (2, 50.0, 115.0, "1. Smith, A. Flow in tubes. J. Flow 12, 34 (2019)."),
        (2, 50.0, 125.0, "2. Jones, B. Pressure in trees. J. Flow 13, 1 (2020)."),
        (2, 50.0, 135.0, "3. Lee, C. A book on lungs (2001)."),
        (2, 50.0, 145.0, "4. Diaz, D. Small vessels (2015)."),
    ]));
    assert_eq!(marks(&found), [(1, vec![1, 2]), (1, vec![2, 3, 4]), (1, vec![3])]);
}

#[test]
fn a_list_by_names_and_the_names_that_point_to_it() {
    let found = References::read(&paper(&[
        (1, 50.0, 100.0, "Flow falls (Smith et al. 2019; Jones and Lee 2020)."),
        (1, 50.0, 112.0, "Van Ooij et al. (2018, 2021) saw the same, and so did Smith"),
        (1, 50.0, 124.0, "(2019). Jones was born in 1950. In May 2020 Lee went home."),
        (2, 50.0, 100.0, "References"),
        (2, 50.0, 115.0, "Jones B, Lee C (2020) Pressure in trees that have many"),
        (2, 65.0, 125.0, "branches. J Flow 13:1"),
        (2, 50.0, 135.0, "Jones B, Diaz D (2020) Other trees. J Flow 14:2"),
        (2, 320.0, 100.0, "Smith A, Lee C, Diaz D (2019) Flow in tubes. J Flow"),
        (2, 335.0, 110.0, "12:34–45"),
        (2, 320.0, 120.0, "van Ooij P, Markl M (2018) Shear. J Flow 11:3"),
        (2, 320.0, 130.0, "van Ooij P, Markl M (2021) More shear. J Flow 15:4"),
    ]));
    assert!(!found.numbered);
    assert_eq!(texts(&found)[2], "Smith A, Lee C, Diaz D (2019) Flow in tubes. J Flow 12:34-45");
    assert_eq!(found.entries.len(), 5);
    // the second name tells the two works of Jones apart
    assert_eq!(marks(&found), [(1, vec![3]), (1, vec![1]), (1, vec![4, 5]), (1, vec![3])]);
}

#[test]
fn captions_and_end_matter_are_no_part_of_an_entry() {
    let found = References::read(&paper(&[
        (1, 50.0, 100.0, "References"),
        (1, 50.0, 115.0, "1. Smith A. Flow in tubes. J Flow. 2019;12:34."),
        (1, 50.0, 125.0, "Figure 6. The tubes and their wide ends."),
        (1, 50.0, 135.0, "2. Jones B. Pressure in trees. J Flow. 2020;13:1."),
        (1, 50.0, 145.0, "3. Lee C. A book on lungs. 2001"),
        (1, 50.0, 155.0, "Conflict of Interest: The authors have none."),
    ]));
    assert_eq!(texts(&found)[0], "Smith A. Flow in tubes. J Flow. 2019;12:34.");
    assert_eq!(texts(&found)[2], "Lee C. A book on lungs. 2001");
}

#[test]
fn one_line_out_of_place_does_not_move_the_edge_of_a_column() {
    let mut lines = vec![(1, 310.0, 100.0, "References"), (1, 290.0, 112.0, "x")];
    for (k, text) in [
        "Diaz D (2015) Small vessels and what",
        "they do. J Flow 9:1",
        "Jones B (2020) Pressure in trees that",
        "branch. J Flow 13:1",
        "Lee C (2001) A book on lungs and on",
        "hearts. Press",
        "Smith A (2019) Flow in tubes that are",
        "thin. J Flow 12:34",
    ]
    .into_iter()
    .enumerate()
    {
        lines.push((1, if k % 2 == 0 { 310.0 } else { 320.0 }, 125.0 + 10.0 * k as f32, text));
    }
    assert_eq!(References::read(&paper(&lines)).entries.len(), 4);
}

#[test]
fn a_doi_is_put_together_again() {
    let list = |entry: &'static [&'static str]| {
        let mut lines = vec![(1, 50.0, 100.0, "References")];
        lines.extend(
            entry.iter().enumerate().map(|(k, t)| (1, if k == 0 { 50.0 } else { 65.0 }, 115.0 + 10.0 * k as f32, *t)),
        );
        let y = 115.0 + 10.0 * entry.len() as f32;
        lines.push((1, 50.0, y, "2. Jones B. Pressure in trees. J Flow. 2020;13:1."));
        lines.push((1, 50.0, y + 10.0, "3. Lee C. A book on lungs. 2001."));
        References::read(&paper(&lines)).entries[0].doi.clone()
    };
    let is = |entry, doi: &str| assert_eq!(list(entry).as_deref(), Some(doi));
    is(&["1. Smith A. Flow. 2019. https://doi.org/10.1007/", "s10237-017-0940-4"], "10.1007/s10237-017-0940-4");
    is(&["1. Smith A. Flow. 2019. doi:10.1016/j.cma.2007.", "05.008"], "10.1016/j.cma.2007.05.008");
    is(&["1. Smith A. Flow. 2019. https://doi.org/10.1161/CIR.00000", "00000000329"], "10.1161/CIR.0000000000000329");
    is(&["1. Smith A. Flow. 2019. https:// doi.org/ 10. 1007/", "s10439-018-2027-5."], "10.1007/s10439-018-2027-5");
    is(&["1. Smith A. Flow. doi: 10.1016/j.media.2014.07.003. Epub", "2014 Jul 5."], "10.1016/j.media.2014.07.003");
    is(
        &["1. Smith A. Flow. 2019. 10.1002/(SICI)1097-0258(19980815)17:15. PMID: 12", "PMCID: 13"],
        "10.1002/(SICI)1097-0258(19980815)17:15",
    );
    assert_eq!(list(&["1. Smith A. Flow. J Flow. 2019;10.1:12."]), None);
}

#[test]
fn a_paper_without_a_list_has_none() {
    let found = References::read(&paper(&[
        (1, 50.0, 100.0, "We say [1] in this text, and nothing more."),
        (1, 50.0, 112.0, "1. This is a step."),
        (1, 50.0, 124.0, "2. This is the next step."),
    ]));
    assert!(found.entries.is_empty() && found.marks.is_empty());
}
