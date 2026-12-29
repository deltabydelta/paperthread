//! Word, PowerPoint, Markdown and text files. The library turns them into a PDF and keeps the original beside it.
mod common;
use common::*;
use paperthread_core::Reading;
use serde_json::json;

const WORD: &[u8] = include_bytes!("files/note.docx");
const SLIDES: &[u8] = include_bytes!("files/note.pptx");
const MARKDOWN: &str = "# Flow in tubes\n\nMost of the pressure was lost in the tubes *thinner* than one millimetre.\n\n\
                        中文段落:肺动脉高压。\n\n| Order | Share |\n|---|---|\n| 1 | 81 |\n";

fn words_of(paper: &Reading) -> String {
    paper.text().unwrap().words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

fn quote(paper: &Reading, words: &str) {
    let point = json!({"text": "The thin tubes hold most of the loss.", "quotes": [words]});
    paper.add_notes(said_with(json!({"points": [point]})), false).unwrap();
}

#[test]
fn a_markdown_file_is_read_like_a_paper() {
    let desk = desk();
    let paper = desk.library.open_document(MARKDOWN.as_bytes(), "My notes.md", None).unwrap();
    assert_eq!((paper.path().as_str(), paper.info.title.as_str()), ("papers/my-notes", "My notes"));
    quote(&paper, "Most of the pressure was lost in the tubes thinner than one millimetre");
    assert_eq!(paper.check().unwrap(), (1, vec![]));
    let all = words_of(&paper);
    assert!(all.contains("81") && all.contains("肺动脉高压"), "{all}");
    assert_eq!(std::fs::read(paper.dir.join("original.md")).unwrap(), MARKDOWN.as_bytes());
}

#[test]
fn a_word_file_is_read_with_its_tables_and_all_of_its_equations() {
    let desk = desk();
    let paper = desk.library.open_document(WORD, "note.docx", None).unwrap();
    quote(&paper, "Most of the pressure was lost in the tubes thinner than one millimetre");
    let all = words_of(&paper);
    assert!(all.contains("Radius (mm)") && all.contains("肺动脉高压"), "{all}");
    // both stand after the table, and none of them is lost
    let (table, first, second) =
        (all.find("Share (%)").unwrap(), all.find("tree = 8").unwrap(), all.find('∑').unwrap());
    assert!(table < first && first < second, "{all}");
    assert_eq!(std::fs::read(paper.dir.join("original.docx")).unwrap(), WORD);
}

#[test]
fn slides_are_read_one_page_each() {
    let desk = desk();
    let paper = desk.library.open_document(SLIDES, "talk.PPTX", None).unwrap();
    assert_eq!((paper.info.title.as_str(), paper.info.pdf.as_ref().unwrap().pages), ("talk", 3));
    quote(&paper, "Most of the pressure was lost in the tubes thinner than one millimetre");
    assert!(paper.dir.join("original.pptx").is_file());
}

#[test]
fn plain_text_keeps_every_sign_and_its_lines() {
    let desk = desk();
    let text = "# 3 of the *first* patients paid $5 and $10 for it.\n1. a_b_c <tag> [x](y) `z` ~w~ \\ end\n    indented & |bar|\n\nSecond part.";
    let paper = desk.library.open_document(text.as_bytes(), "Pasted.txt", None).unwrap();
    assert_eq!(paper.info.title, "Pasted");
    let all = words_of(&paper);
    assert_eq!(all, text.split_whitespace().collect::<Vec<_>>().join(" "));
    let words = &paper.text().unwrap().words;
    let at = |word: &str| words.iter().find(|w| w.text == word).unwrap().bounds;
    let ([left, first, ..], [_, second, ..], [indented, third, ..], [_, last, ..]) =
        (at("#"), at("1."), at("indented"), at("Second"));
    let line = second - first;
    assert!((third - second - line).abs() < 1.0, "every line stays a line");
    assert!((last - third - 2.0 * line).abs() < 1.0, "an empty line stays empty: {first} {second} {third} {last}");
    assert!(indented > left + 8.0, "a line keeps its indent");
    assert_eq!(std::fs::read(paper.dir.join("original.txt")).unwrap(), text.as_bytes());
}

#[test]
fn a_file_of_data_or_code_keeps_its_signs_and_loses_nothing_at_the_edge() {
    let desk = desk();
    let long: Vec<String> = (0..200).map(|n| format!("word{n}")).collect();
    let text = format!("name,share\n*a*,81\n\n```\n{}\n", long.join(" "));
    let paper = desk.library.open_document(text.as_bytes(), "table.csv", None).unwrap();
    assert!(paper.dir.join("original.csv").is_file());
    let all = words_of(&paper);
    assert!(all.starts_with("name,share *a*,81 ``` word0") && all.ends_with("word199"), "{all}");
    let tops: Vec<f32> = paper.text().unwrap().words.iter().map(|w| w.bounds[1]).take(3).collect();
    assert!(tops[2] - tops[1] > 1.8 * (tops[1] - tops[0]), "an empty line stays empty: {tops:?}");
    let [width, _] = paper.text().unwrap().pages[0];
    let out: Vec<_> = paper.text().unwrap().words.iter().filter(|w| w.bounds[2] > width).collect();
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn text_of_another_system_is_understood() {
    let desk = desk();
    let utf16: Vec<u8> = "\u{feff}Five words of a letter".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(words_of(&desk.library.open_document(&utf16, "a.txt", None).unwrap()), "Five words of a letter");
    let marked = "\u{feff}Another five words\r\nof it".as_bytes();
    assert_eq!(words_of(&desk.library.open_document(marked, "b.txt", None).unwrap()), "Another five words of it");
}

#[test]
fn the_same_file_is_kept_once_although_each_conversion_differs() {
    let desk = desk();
    let first = desk.library.open_document(MARKDOWN.as_bytes(), "a.md", None).unwrap();
    let again = desk.library.open_document(MARKDOWN.as_bytes(), "b.md", None).unwrap();
    assert_eq!(first.dir, again.dir);
    // the PDF that was made of it is the same paper too
    let made = std::fs::read(first.pdf()).unwrap();
    assert_eq!(desk.library.open_document(&made, "c.pdf", None).unwrap().dir, first.dir);
}

#[test]
fn the_content_tells_the_kind_and_not_the_name() {
    let desk = desk();
    let paper = desk.library.open_document(WORD, "download", None).unwrap();
    assert!(paper.dir.join("original.docx").is_file());
    let paper = desk.library.open_document(&pdf(&[page(PAGE_1)]), "wrong.docx", None).unwrap();
    assert!(!paper.dir.join("original.docx").exists());
}

#[test]
fn a_markdown_file_cannot_pull_in_pictures_of_this_computer() {
    let desk = desk();
    let picture = desk.folder.path().join("private.png");
    std::fs::write(&picture, include_bytes!("files/dot.png")).unwrap();
    let text = format!("# Notes\n\nFive words stand here now.\n\n![secret]({})\n", picture.display());
    let paper = desk.library.open_document(text.as_bytes(), "x.md", None).unwrap();
    let made = std::fs::read(paper.pdf()).unwrap();
    assert!(!made.windows(14).any(|w| w == b"/Subtype/Image" || w == b"/Subtype /Imag"), "the picture is in the PDF");
}

#[test]
fn what_cannot_be_turned_into_a_pdf_is_refused_with_a_way_out() {
    let desk = desk();
    let open = |bytes: &[u8], file: &str| refusal(desk.library.open_document(bytes, file, None));
    let old = open(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1 and more", "old.doc");
    assert!(old.contains("password") && old.contains(".docx"), "{old}");
    assert!(open(b"PK\x03\x04 word/document.xml and nonsense", "x.docx").contains("could not be read"));
    assert!(open(b"\x00\x01\x02\xff", "x.bin").contains("PDF, Word, PowerPoint, Markdown or text"));
    assert!(open(b"\xff\x00\x01", "x.md").contains("PDF, Word, PowerPoint, Markdown or text"));
    assert!(open(b"{\\rtf1 words of a letter}", "x.rtf").contains(".docx"));
    assert!(open(b"<html>Please log in to read this</html>", "x.pdf").contains("not a PDF"));
    assert!(open(b"Three words only", "x.md").contains("five words"));
    assert!(desk.library.readings().unwrap().is_empty());
}
