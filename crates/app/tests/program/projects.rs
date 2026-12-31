//! A folder of papers as one project: from the pages, from the commands, and what a helper can do there.
use crate::bench::*;
use crate::common::*;
use crate::tools::Host;
use serde_json::{Value, json};

const TUBES: &[(i32, i32, &str)] = &[
    (50, 700, "Resistance of narrow tubes by A. Jones"),
    (50, 680, "Halving the radius raised the resistance sixteen times."),
    (50, 660, "The pulse was not measured in any of the tubes."),
];
const CITING: &[(i32, i32, &str)] = &[
    (50, 700, "Flow was measured in tubes before [1], and nobody has done more."),
    (50, 660, "References"),
    (50, 640, "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."),
];

/// A folder with two papers, one of them in a folder of its own.
fn folder(bench: &Bench) -> String {
    let folder = bench.folder.path().join("Tubes and trees");
    std::fs::create_dir_all(folder.join("more")).unwrap();
    std::fs::write(folder.join("Jones 2021.pdf"), pdf(&[page(TUBES)])).unwrap();
    std::fs::write(folder.join("more/Smith 2020.pdf"), pdf(&[page(PAGE_1), page(PAGE_2)])).unwrap();
    folder.to_str().unwrap().to_owned()
}

fn project(bench: &Bench) -> String {
    bench.ok(&["open", &folder(bench), "--no-window"], "").trim().to_owned()
}

#[test]
fn the_pages_bring_in_papers_one_by_one_and_then_the_project() {
    let bench = Bench::new();
    bench.engine("sleep 20");
    let pages = bench.pages();
    let add = |name: &str, bytes: &[u8]| {
        let sent = pages.agent.post(format!("{}/api/paper?name={name}", pages.base)).header("cookie", pages.cookie());
        let sent = sent.header("origin", &pages.base).header("content-type", "application/octet-stream");
        let mut answer = sent.send(bytes).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    };
    let path = |answer: (u16, String)| {
        assert_eq!(answer.0, 200, "{}", answer.1);
        serde_json::from_str::<Value>(&answer.1).unwrap()["path"].as_str().unwrap().to_owned()
    };
    let one = path(add("Jones%202021.pdf", &pdf(&[page(TUBES)])));
    let two = path(add("Smith%202020.pdf", &pdf(&[page(PAGE_1), page(PAGE_2)])));
    let (status, reason) = add("scan.pdf", &pdf(&[page(&[(50, 700, "7")])]));
    assert!(status == 400 && reason.contains("scan.pdf has no readable text"), "{status} {reason}");
    let running = |of: &str| pages.json(&format!("/api/{of}"))["talk"]["running"].clone();
    assert_eq!((running(&one), running(&two)), (json!(false), json!(false)), "no helper starts for each paper");

    let project = pages.done("/api/project", json!({"title": "Tubes and trees", "papers": [one, two]}));
    assert_eq!(project["path"], "projects/tubes-and-trees");
    let project = project["path"].as_str().unwrap();
    assert_eq!((running(project), running(&one)), (json!(true), json!(false)), "one helper for all of them");
    assert_eq!(pages.get(&format!("/read/{project}")).status(), 200);
    assert_eq!(pages.get(&format!("/read/{project}/paper.pdf")).status(), 404);
    let state = pages.json(&format!("/api/{project}"));
    assert_eq!((&state["reading"]["shelf"], &state["reading"]["pages"]), (&json!("projects"), &Value::Null));
    let beside = |answer: &Value| -> Vec<String> {
        answer["beside"].as_array().unwrap().iter().map(|p| p["path"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(beside(&pages.json(&format!("/api/{project}/references"))), [one.clone(), two.clone()]);

    // one more file, one paper less
    let (status, answer) = pages.attach(project, "?name=Pasted.txt", b"These five words were pasted.");
    assert_eq!(status, 200, "{answer}");
    let left = pages.done(&format!("/api/{project}/references/apart"), json!({"path": two}));
    assert_eq!(beside(&left), [one, "papers/pasted".into()]);

    for wrong in [json!({"title": "x", "papers": []}), json!({"title": "x", "papers": ["papers/nobody"]})] {
        assert_eq!(pages.post("/api/project", wrong).0, 400);
    }
}

#[test]
fn a_folder_opens_from_the_command_line() {
    let bench = Bench::new();
    let folder = folder(&bench);
    std::fs::write(format!("{folder}/scan.pdf"), pdf(&[page(&[(50, 700, "7")])])).unwrap();
    let said = bench.ok(&["open", &folder, "--no-window"], "");
    assert!(said.starts_with("projects/tubes-and-trees\n") && said.contains("scan.pdf has no readable text"), "{said}");
    let project = "projects/tubes-and-trees";
    assert!(bench.ok(&["list"], "").contains("projects/tubes-and-trees  Tubes and trees  (0 notes)"));

    let papers = bench.ok(&["papers", project], "");
    assert!(papers.contains("papers/jones-2021  \"Jones 2021\"  1 page\n   Resistance of narrow tubes by A. Jones"));
    assert!(papers.contains("papers/smith-2020  \"Smith 2020\"  2 pages"), "{papers}");
    let seen = bench.ok(&["look", project, "sentence", "resistance", "coffee"], "");
    assert!(seen.contains("\"sentence\": 2 in papers/smith-2020 (page 1, 2)"), "{seen}");
    assert!(
        seen.contains("\"resistance\": 2 in papers/jones-2021 (page 1)\n\"coffee\": in none of the 2 papers"),
        "{seen}"
    );
    let (good, text) = bench.run(&["text", project], "");
    assert!(!good && text.contains("papers/jones-2021"), "it says which papers there are: {text}");
    assert!(!bench.run(&["papers", "papers/smith-2020"], "").0);

    let guide = bench.ok(&["guide", project], "");
    assert!(guide.contains("Tubes and trees") && guide.contains("2 papers"), "{guide}");
    assert!(guide.contains("text papers/") && !guide.contains(&format!("text {project}")), "{guide}");
    for open in ["{ref}", "{how}", "{loop}", "{checking}", "{form}", "{ideas}", "{mistakes}", "{paper}", "{papers}"] {
        assert!(!guide.contains(open), "{open} is still there");
    }
    let named = bench.ok(&["open", &folder, "--name", "My tubes", "--no-window"], "");
    assert!(named.starts_with("projects/my-tubes\n"), "{named}");
}

#[test]
fn a_helper_reads_the_papers_of_its_project_and_no_others() {
    let bench = Bench::new();
    let project = project(&bench);
    let citing = bench.open("Review 2024.pdf", CITING);
    let stranger = bench.open("Stranger.pdf", &[(50, 700, "This paper has nothing to do with the others.")]);
    let mut host = Host::new(&bench, &project);
    let tools = host.list();
    let schema = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"].clone();
    for name in ["papers", "look", "text", "find", "picture", "references", "fetch"] {
        let needs_paper = schema(name)["required"].as_array().unwrap().contains(&json!("paper"));
        assert_eq!(needs_paper, !["papers", "look"].contains(&name), "{name}");
    }
    let quote = schema("add")["properties"]["notes"]["items"]["properties"]["points"]["items"]["properties"]["quotes"]
        ["items"]
        .clone();
    assert_eq!(quote["required"], json!(["text", "paper"]));

    let (guide, _) = host.tool("guide", json!({}));
    assert!(guide.contains("helper for a project") && guide.contains("\"paper\": \"papers/"), "{guide}");
    assert!(host.tool("papers", json!({})).0.contains("papers/jones-2021"));
    assert!(host.tool("look", json!({"words": ["pulse"]})).0.contains("papers/jones-2021 (page 1)"));
    assert!(host.tool("text", json!({"pages": "1", "paper": "papers/jones-2021"})).0.contains("sixteen times"));
    assert!(host.tool("text", json!({"pages": "1"})).1, "it has to say which paper");
    let (text, refused) = host.tool("text", json!({"pages": "1", "paper": stranger}));
    assert!(refused && text.contains("project"), "{text}");

    // a work that one of its papers cites can be read too
    assert!(host.tool("text", json!({"pages": "1", "paper": citing})).1);
    let pages = bench.pages();
    pages.done(&format!("/api/{project}/references/beside"), json!({"path": citing}));
    let listed = host.tool("references", json!({"paper": citing})).0;
    assert!(listed.contains("1. A. Smith, Flow in long") && listed.contains("not looked for yet"), "{listed}");
    let (status, answer) = pages.attach(
        &citing,
        "?name=tubes.pdf&entry=1",
        &pdf(&[page(&[(50, 700, "We measured the flow in narrow tubes.")])]),
    );
    assert_eq!(status, 200, "{answer}");
    assert!(host.tool("text", json!({"pages": "1", "paper": "papers/tubes"})).0.contains("We measured the flow"));

    // the helper hears which paper the reader had on the screen
    let words = "Half the radius means sixteen times the resistance.";
    pages.done(&format!("/api/{project}/say"), json!({"text": words, "shown": "papers/jones-2021"}));
    let heard = host.tool("wait", json!({})).0;
    assert!(
        heard.contains("[m1] was written with papers/jones-2021 on the screen") && heard.contains("sixteen"),
        "{heard}"
    );
    assert!(host.tool("notes", json!({})).0.contains("(with papers/jones-2021 on the screen) Half the radius"));
    let alone = "papers/jones-2021";
    pages.done(&format!("/api/{alone}/say"), json!({"text": "I read this one.", "shown": alone}));
    let heard = bench.ok(&["wait", alone, "--seconds", "5"], "");
    assert!(
        heard.contains("I read this one.") && !heard.contains("on the screen"),
        "it is the paper they read: {heard}"
    );
    let quote = json!({"text": "Halving the radius raised the resistance sixteen times", "paper": "papers/jones-2021"});
    let (text, refused) =
        host.tool("add", json!({"notes": [said_with(json!({"points": [{"text": "Yes.", "quotes": [quote]}]}))]}));
    assert!(!refused && text.contains("SAVED n1  (papers/jones-2021, page 1)"), "{text}");
    assert!(host.tool("check", json!({})).0.contains("All 1 links hold."));
    host.end();
}
