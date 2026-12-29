//! The references of a paper, with the public registers in one small server.
use crate::bench::*;
use crate::common::*;
use crate::tools::Host;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

/// The public registers in one small server. It knows one open paper and one that is not free.
fn registers() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let own = base.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            reader.read_line(&mut line).unwrap();
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let path = line.split(' ').nth(1).unwrap().to_lowercase();
            let work = |title: &str, name: &str, year: u16, doi: &str| json!({"title": [title], "author": [{"family": name}], "issued": {"date-parts": [[year]]}, "DOI": doi});
            let tubes = work("Flow in long and very narrow glass tubes", "Smith", 2019, "10.1234/tubes");
            let trees = work("Pressure in trees that branch many times", "Jones", 2020, "10.1234/trees");
            let (status, body) = if path.contains("/works/10.1234/trees") {
                (200, json!({"message": trees}).to_string().into_bytes())
            } else if path.contains("/works?") {
                (200, json!({"message": {"items": [trees, tubes]}}).to_string().into_bytes())
            } else if path.contains("/europepmc/") && path.contains("tubes") {
                let known = json!({"pmcid": "PMC7", "abstractText": "<h4>Aim</h4>We measured flow."});
                (200, json!({"resultList": {"result": [known]}}).to_string().into_bytes())
            } else if path.contains("/europepmc/") {
                let copy =
                    json!({"documentStyle": "pdf", "availabilityCode": "F", "url": format!("{own}/only-people")});
                let known =
                    json!({"abstractText": "We measured pressure.", "fullTextUrlList": {"fullTextUrl": [copy]}});
                (200, json!({"resultList": {"result": [known]}}).to_string().into_bytes())
            } else if path.contains("prefix=pmc7.") {
                (200, b"<Key>PMC7.1/PMC7.1.pdf</Key><Key>PMC7.1/more.pdf</Key>".to_vec())
            } else if path.ends_with("/pmc7.1/pmc7.1.pdf") {
                (200, pdf(&[page(PAGE_1), page(PAGE_2)]))
            } else {
                (403, b"<html>Are you a person?</html>".to_vec())
            };
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            stream.write_all(&[head.into_bytes(), body].concat()).unwrap();
        }
    });
    base
}

const CITING: &[(i32, i32, &str)] = &[
    (50, 700, "Flow was measured in tubes before [1], and in trees [2]."),
    (50, 660, "References"),
    (50, 640, "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."),
    (50, 626, "[2] B. Jones, Pressure in trees that branch many times, J. Flow (2020). doi:10.1234/trees"),
];

fn citing(bench: &Bench) -> String {
    bench.open("Citing 2024.pdf", CITING)
}

#[test]
fn all_references_are_fetched_and_the_others_keep_their_abstract() {
    let bench = Bench::new();
    let paper = citing(&bench);
    let pages = bench.pages_with(&[("PAPERTHREAD_REGISTERS", &registers())]);
    let address = format!("/api/{paper}/references");
    let status = |v: &Value, k: usize| v["entries"][k]["status"].as_str().unwrap().to_owned();
    assert_eq!(status(&pages.json(&address), 0), "open");
    assert_eq!(pages.post(&format!("/api/{paper}/references/get-all"), json!({})).0, 200);
    let start = Instant::now();
    while pages.json(&format!("/api/{paper}"))["cited"]["progress"]["now"] != json!([]) {
        assert!(start.elapsed() < Duration::from_secs(30), "it takes too long");
        std::thread::sleep(Duration::from_millis(50));
    }
    let progress = pages.json(&format!("/api/{paper}"))["cited"]["progress"].clone();
    assert_eq!((&progress["total"], &progress["done"], &progress["got"]), (&json!(2), &json!(2), &json!(1)));
    let all = pages.json(&address);
    assert_eq!((status(&all, 0).as_str(), status(&all, 1).as_str()), ("here", "by_hand"));
    assert_eq!(all["entries"][0]["paper"]["label"], "Smith 2019");
    assert_eq!(all["entries"][0]["found"]["abstract"], "Aim We measured flow.");
    assert_eq!(all["entries"][1]["found"]["abstract"], "We measured pressure.");
    assert_eq!(all["entries"][1]["found"]["url"], "https://doi.org/10.1234/trees");

    // the other one comes by hand
    let answer = pages.attach(&paper, "?entry=2&name=x.pdf", &pdf(&[page(PAGE_2)]));
    assert_eq!(answer.0, 200, "{}", answer.1);
    let all = pages.json(&address);
    assert_eq!(status(&all, 1), "here");
    assert_eq!(all["entries"][1]["paper"]["title"], "Pressure in trees that branch many times");
    assert_eq!(all["beside"].as_array().unwrap().len(), 1);
    assert_eq!(pages.attach(&paper, "?entry=9", &pdf(&[page(PAGE_1)])).0, 400);
}

#[test]
fn without_a_connection_a_reference_stays_open() {
    let bench = Bench::new();
    let paper = citing(&bench);
    let pages = bench.pages_with(&[("PAPERTHREAD_REGISTERS", "http://127.0.0.1:9")]);
    pages.post(&format!("/api/{paper}/references/get-all"), json!({}));
    let start = Instant::now();
    let progress = loop {
        let progress = pages.json(&format!("/api/{paper}"))["cited"]["progress"].clone();
        if progress["now"].as_array().unwrap().is_empty() {
            break progress;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "it takes too long");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(progress["trouble"].as_str().unwrap().contains("connection"), "{progress}");
    assert_eq!(pages.json(&format!("/api/{paper}/references"))["entries"][0]["status"], "open");
}

#[test]
fn a_question_about_marked_words_reaches_the_helper_with_its_place() {
    let bench = Bench::new();
    let paper = citing(&bench);
    let pages = bench.pages();
    let order = json!({"text": "What are trees here?", "about": {"text": "in trees [2]", "page": 1, "rects": [[0.1, 0.1, 0.2, 0.2]]}});
    assert_eq!(pages.post(&format!("/api/{paper}/say"), order).0, 200);
    let heard = bench.ok(&["wait", &paper, "--seconds", "5"], "");
    assert!(
        heard.contains("[m1] is about these words on page 1: \"in trees [2]\"\n[m1] What are trees here?"),
        "{heard}"
    );
}

#[test]
fn a_helper_can_read_and_quote_what_the_paper_cites() {
    let bench = Bench::new();
    let paper = citing(&bench);
    let mut host = Host::with(&bench, &paper, &[("PAPERTHREAD_REGISTERS", &registers())]);
    let list = host.tool("references", json!({})).0;
    assert!(list.contains("1. A. Smith, Flow in long and very narrow glass tubes"), "{list}");
    assert!(list.contains("not looked for yet"), "{list}");

    // one comes in, and can be read and quoted
    let (text, refused) = host.tool("fetch", json!({"number": 1}));
    assert!(!refused && text.contains("papers/flow-in-long-and-very-narrow-glass-tubes"), "{text}");
    let cited = "papers/flow-in-long-and-very-narrow-glass-tubes";
    assert!(host.tool("text", json!({"pages": "1", "paper": cited})).0.contains("The pressure rose by 1.5 mmHg"));
    let found = host.tool("find", json!({"quote": "The pressure rose by 1.5 mmHg in every patient", "paper": cited})).0;
    assert!(found.starts_with("page 1"), "{found}");
    assert!(host.tool("references", json!({})).0.contains(&format!("in the library as {cited}")));

    // the other one is not free, but its abstract is known
    let (text, refused) = host.tool("fetch", json!({"number": 2}));
    assert!(!refused && text.contains("needs a manual import") && text.contains("We measured pressure."), "{text}");

    // other papers of the library are not its business
    let other = bench.open("Private.pdf", &[(50, 700, "Nobody asked for the words of this other paper.")]);
    let (text, refused) = host.tool("text", json!({"pages": "1", "paper": other}));
    assert!(refused && text.contains("neither cited nor open beside"), "{text}");
}
