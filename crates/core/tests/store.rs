//! Locks and names.
use paperthread_core::store::{free_name, is_slug, lock, lock_within, slug};
use std::time::Duration;

#[test]
fn a_lock_that_is_never_free_ends_with_a_message() {
    let folder = tempfile::tempdir().unwrap();
    let held = lock(folder.path()).unwrap();
    let text = lock_within(folder.path(), Duration::from_millis(50)).unwrap_err().to_string();
    assert!(text.contains("Another program"), "{text}");
    drop(held);
    assert!(lock_within(folder.path(), Duration::from_millis(50)).is_ok());
}

#[test]
fn names_are_simple_and_free() {
    assert_eq!(slug("  Müller & Søn (2020): A/B?  "), "muller-søn-2020-a-b");
    assert_eq!(slug("線形代数 Teil 1"), "線形代数-teil-1", "every script has its own names");
    assert_eq!(slug("?!"), "untitled");
    assert!(is_slug("線形代数-teil-1"));
    assert!(slug(&"long ".repeat(40)).len() <= 60 && is_slug(&slug(&"long ".repeat(40))));
    assert!(!is_slug("..") && !is_slug("a/b") && !is_slug("") && !is_slug("A"));
    assert_eq!(free_name("a", |n| n == "a" || n == "a-2"), "a-3");
}
