//! Who may come in.
use crate::bench::*;
use serde_json::json;

#[test]
fn only_the_holder_of_the_key_sees_the_pages() {
    let bench = Bench::new();
    let paper = bench.paper();
    let pages = bench.pages();
    let plain = |path: &str| pages.agent.get(format!("{}{path}", pages.base));
    for path in ["/", "/api/overview", "/api/whoami", &format!("/read/{paper}/paper.pdf"), "/web/icon.svg"] {
        assert_eq!(plain(path).call().unwrap().status(), 403, "{path}");
    }
    assert_eq!(plain("/?key=wrong").call().unwrap().status(), 403);
    let answer = plain(&format!("/?key={}", pages.key)).call().unwrap();
    assert_eq!(answer.status(), 303);
    let cookie = answer.headers()["set-cookie"].to_str().unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"), "{cookie}");
    assert_eq!(pages.get("/").status(), 200);
    assert_eq!(pages.get(&format!("/read/{paper}/paper.pdf")).status(), 200);
    // another site that points its name to this computer
    let tricked =
        plain("/api/overview").header("cookie", pages.cookie()).header("host", "evil.example").call().unwrap();
    assert_eq!(tricked.status(), 403);
}

#[test]
fn only_the_page_itself_can_change_something() {
    let bench = Bench::new();
    let paper = bench.paper();
    let pages = bench.pages();
    let url = format!("{}/api/{paper}/say", pages.base);
    for origin in ["https://evil.example", "null", "http://127.0.0.1:1"] {
        let sent = pages.agent.post(&url).header("cookie", pages.cookie()).header("origin", origin);
        assert_eq!(sent.send_json(json!({"text": "x"})).unwrap().status(), 403, "{origin}");
    }
    let without = pages.agent.post(&url).header("cookie", pages.cookie()).send_json(json!({"text": "x"})).unwrap();
    assert_eq!(without.status(), 403);
    assert_eq!(pages.post(&format!("/api/{paper}/say"), json!({"text": "The pressure went up"})).0, 200);
}

#[test]
fn nothing_outside_the_library_can_be_read() {
    let bench = Bench::new();
    bench.paper();
    std::fs::write(bench.folder.path().join("secret.pdf"), b"secret").unwrap();
    let pages = bench.pages();
    for path in [
        "/read/papers/..%2f..%2f/paper.pdf",
        "/read/..%2f/papers/paper.pdf",
        "/web/..%2f..%2fCargo.toml",
        "/web/../Cargo.toml",
        "/api/papers/..%2f..%2f",
        "/read/ideas/smith-2020",
    ] {
        assert!(pages.get(path).status().is_client_error(), "{path}");
    }
    let answer = pages.get("/");
    assert!(answer.headers()["content-security-policy"].to_str().unwrap().contains("default-src 'self'"));
}
