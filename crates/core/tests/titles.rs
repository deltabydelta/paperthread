//! The title that a paper prints on its first page.
mod common;

use common::{Page, page, pdf};
use paperthread_core::title;

/// A first page as journals print it: their own name at the top, the title in large letters, then the text.
const JOURNAL: &str = "/F1 7 Tf 1 0 0 1 50 780 Tm (Journal of Narrow Tubes 12 \\(2001\\) 34) Tj \
    /F1 20 Tf 1 0 0 1 50 740 Tm (The flow of water in tubes that) Tj 1 0 0 1 50 716 Tm (branch many times) Tj \
    /F1 11 Tf 1 0 0 1 50 690 Tm (A. Alpha and B. Beta) Tj \
    /F1 24 Tf 0 1 -1 0 30 200 Tm (arXiv:0101.00001v2 [physics.flu-dyn] 1 Jan 2001) Tj ";

#[test]
fn the_title_is_what_stands_in_the_largest_letters() {
    let text = [(50, 640, "We measured the flow of water in many tubes of glass."), (50, 625, "They were narrow.")];
    let paper =
        pdf(&[Page { lines: text.to_vec(), extra: JOURNAL, ..Page::default() }, page(&[(50, 700, "Page two")])]);
    assert_eq!(title::of(&paper).as_deref(), Some("The flow of water in tubes that branch many times"));
}

#[test]
fn a_page_without_a_title_has_none() {
    let plain = pdf(&[page(&[
        (50, 700, "All the words of this page have one size, so none of"),
        (50, 685, "them is a title."),
    ])]);
    assert_eq!(title::of(&plain), None);
    let parts = pdf(&[page(&[
        (50, 700, "The first part has words of the same size"),
        (50, 600, "as the second part of this page."),
    ])]);
    assert_eq!(title::of(&parts), None);
    assert_eq!(title::of(&pdf(&[page(&[])])), None);
    assert_eq!(title::of(b"no PDF at all"), None);
}

/// Many files say their title themselves, and many of them say something else, such as the name of a Word file.
#[test]
fn the_title_that_a_file_gives_itself_counts_when_the_page_has_it() {
    let shown = "/F1 30 Tf 1 0 0 1 50 740 Tm (Journal of very big letters) Tj /F1 14 Tf 1 0 0 1 50 700 Tm (Water in narrow tubes) Tj ";
    let with = |own: &str| {
        let paper = pdf(&[Page { lines: vec![(50, 640, "We measured the flow.")], extra: shown, ..Page::default() }]);
        let text: String = paper.iter().map(|&b| char::from(b)).collect();
        let text = text
            .replace("/Type /Catalog", &format!("/Type /Catalog /Title ({own})"))
            .replace("/Root 1 0 R", "/Root 1 0 R /Info 1 0 R");
        title::of(&text.chars().map(|c| c as u8).collect::<Vec<_>>())
    };
    assert_eq!(with("Water in Narrow Tubes").as_deref(), Some("Water in Narrow Tubes"));
    assert_eq!(with("Microsoft Word - draft7.doc").as_deref(), Some("Journal of very big letters"));
}
