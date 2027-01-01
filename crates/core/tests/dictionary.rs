//! The dictionary, tried on the real file that is packed with the app.
use paperthread_core::dictionary::{Dictionary, Entry, Found, key_of};
use std::path::Path;

fn look_up(words: &str) -> Found {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/dictionary/words.zip");
    Dictionary::open(&file).expect("run tools/fetch_dictionary.sh first").look_up(words).unwrap()
}

fn names(found: &Found) -> Vec<&str> {
    found.entries.iter().map(|e| e.word.as_str()).collect()
}

fn chinese(entry: &Entry) -> String {
    entry.chinese.join(" ")
}

#[test]
fn a_word_has_its_meaning_in_english_and_chinese() {
    let found = look_up("perfusion");
    let [entry] = &found.entries[..] else { panic!("{found:?}") };
    assert_eq!((entry.word.as_str(), entry.older), ("perfusion", false));
    assert_eq!(entry.meanings[0].kind, "noun");
    assert!(entry.meanings[0].text.contains("liquid into an organ or tissue"), "{entry:?}");
    assert!(chinese(entry).contains("灌注") && !entry.sound.is_empty(), "{entry:?}");
    assert!(found.missing.is_empty());
}

#[test]
fn the_paper_may_write_it_in_another_way() {
    for (printed, word) in [
        ("Perfusion,", "perfusion"),
        ("(perfusion)", "perfusion"),
        ("\u{201c}perfusion\u{201d}", "perfusion"),
        ("in  vitro", "in vitro"),
        ("in-vitro", "in vitro"),
        ("\u{fb02}ow", "flow"),
        ("na\u{ef}ve", "naive"),
        ("patient\u{2019}s", "patient"),
        ("non-invasive", "non-invasive"),
        ("in-homogeneous", "inhomogeneous"),
    ] {
        let found = look_up(printed);
        assert_eq!(key_of(&found.entries.first().expect(printed).word), key_of(word), "{printed}: {found:?}");
    }
}

#[test]
fn a_form_leads_to_its_word() {
    for (form, word) in [("vessels", "vessel"), ("stenoses", "stenosis"), ("went", "go"), ("stenting", "stent")] {
        assert_eq!(names(&look_up(form)), [word], "{form}");
    }
    assert_eq!(names(&look_up("increased")), ["increased", "increase"], "a form can also be a word of its own");
    assert_eq!(names(&look_up("Polish"))[0], "Polish");
    assert_eq!(names(&look_up("polish"))[0], "polish");
}

#[test]
fn a_fixed_phrase_is_one_entry_and_others_are_explained_word_by_word() {
    assert_eq!(names(&look_up("cardiac output")), ["cardiac output"]);
    assert_eq!(names(&look_up("cardiac outputs")), ["cardiac output"]);
    let found = look_up("the vascular resistance");
    assert_eq!(names(&found), ["vascular", "resistance"], "the smallest words need no meaning");
    assert_eq!(names(&look_up("resistance to resistance")), ["resistance"], "each only once");
    assert_eq!(names(&look_up("patient-specific")), ["patient", "specific"]);
    assert_eq!(look_up("xqzt-specific").missing, ["xqzt"]);
}

#[test]
fn of_a_sentence_only_the_harder_words_are_explained() {
    let found =
        look_up("We found that the cardiac output was heterogeneous in most of the people with a narrow ostium.");
    let names = names(&found);
    for word in ["cardiac output", "heterogeneous", "ostium"] {
        assert!(names.contains(&word), "{names:?}");
    }
    for word in ["the", "find", "found", "people", "most", "be"] {
        assert!(!names.contains(&word), "{names:?}");
    }
}

#[test]
fn what_it_does_not_know_is_said() {
    let found = look_up("xqzt");
    assert!(found.entries.is_empty());
    assert_eq!(found.missing, ["xqzt"]);
    let found = look_up("xqzt resistance of 12.5");
    assert_eq!(
        (names(&found), found.missing.as_slice()),
        (vec!["resistance"], &["xqzt".to_owned()][..]),
        "a number is no word"
    );
    assert!(look_up(" ... 12 ").entries.is_empty());
    let much = "perfusion ".repeat(20_000);
    assert_eq!(names(&look_up(&much)), ["perfusion"]);
}

#[test]
fn meanings_from_an_older_dictionary_are_marked() {
    assert!(look_up("pulsatile").entries[0].older);
}

#[test]
fn nothing_that_was_gathered_from_web_pages_is_left() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/dictionary/words.zip");
    let mut count = 0;
    Dictionary::open(&file)
        .unwrap()
        .each(|key, entry| {
            count += 1;
            assert_eq!(key_of(&entry.word), key, "the packer and the program must agree on the key");
            assert!(!entry.chinese.iter().any(|line| line.starts_with("[网络]")), "{entry:?}");
            assert!(!entry.chinese.is_empty() || !entry.meanings.is_empty(), "{entry:?}");
        })
        .unwrap();
    assert!(count > 700_000, "{count}");
}
