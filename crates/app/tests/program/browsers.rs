//! Chrome and Brave. The program leaves them alone. Versions up to 0.10.0 put a file into their folders, which can be removed.
use crate::bench::Bench;
use serde_json::json;

/// A file in the folder of a browser is what unwanted programs leave there, so nothing in here can write one.
#[test]
fn nothing_connects_the_program_with_a_browser() {
    let bench = Bench::new();
    let (good, said) = bench.run(&["connect"], "");
    assert!(!good && said.contains("unrecognized subcommand"), "{said}");
    let pages = bench.pages();
    assert_ne!(pages.get("/api/extension").status(), 200);
    for action in ["show", "connect", "disconnect"] {
        let (status, said) = pages.post(&format!("/api/extension/{action}"), json!({}));
        assert!(matches!(status, 404 | 405), "{action}: {status} {said}");
    }
}

/// The folder has a name of its own here: security software watches for the real one in a temporary place.
#[test]
fn what_an_earlier_version_left_for_a_browser_can_be_removed() {
    let bench = Bench::new();
    let folder = bench.folder.path().join("test-output");
    std::fs::create_dir(&folder).unwrap();
    let (ours, other) =
        (folder.join("io.github.deltabydelta.paperthread.json"), folder.join("of another program.json"));
    for file in [&ours, &other] {
        std::fs::write(file, "{}").unwrap();
    }
    let disconnect = ["disconnect", "--from", folder.to_str().unwrap()];
    assert_eq!(bench.ok(&disconnect, ""), format!("DISCONNECTED {}\n", ours.display()));
    assert!(!ours.exists() && other.exists(), "only our own file goes");
    assert_eq!(bench.ok(&disconnect, ""), "Paperthread was not connected\n");
}
