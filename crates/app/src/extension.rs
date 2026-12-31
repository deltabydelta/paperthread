//! The button in Chrome and Brave. The browser starts this program when the reader presses it, and speaks with it over
//! standard input and output. A message is JSON, with its length in four bytes before it. So the pages of the web find no
//! open door here, and the window does not have to be there.
use crate::commands;
use crate::server::MOST_FILE;
use crate::window;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use paperthread_core::reading::Shelf;
use paperthread_core::{Error, Library, Reading, Result, refuse, store, title};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The name by which the extension asks for this program. It stands in `extension/worker.js` too.
const NAME: &str = "io.github.deltabydelta.paperthread";
/// The extensions that may do so. The browser keeps all others out. The first is the one in the folder `extension`.
const EXTENSIONS: &[&str] = &["nlkidejapjjdfccdbidbpkpmcoicboke"];
/// The browser sends no more at a time.
const MOST_MESSAGE: usize = 64 << 20;

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "kebab-case")]
enum Order {
    Projects,
    /// The next piece of the PDF, as base64.
    Part {
        data: String,
    },
    /// The PDF is complete. Without a name it gets the title of its first page, or else the name of its file.
    Import {
        name: String,
        #[serde(default)]
        file: String,
        into: Aim,
    },
    /// Shows a reading in the window.
    Show {
        path: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Aim {
    /// The path of a project.
    Project(String),
    /// The title of a new one.
    New(String),
}

/// Whether a browser has started this program for its button. It names the extension then.
pub fn is_wanted() -> bool {
    std::env::args().nth(1).is_some_and(|from| from.starts_with("chrome-extension://"))
}

/// Answers until the browser has nothing more to ask.
pub fn serve(library: &Library, mut from: impl Read, mut to: impl Write) -> Result<()> {
    let broken = |e: std::io::Error| Error::file(Path::new("the browser"))(e);
    let mut pdf = Vec::new();
    loop {
        let mut length = [0; 4];
        if from.read_exact(&mut length).is_err() {
            return Ok(());
        }
        let length = u32::from_ne_bytes(length) as usize;
        if length > MOST_MESSAGE {
            return refuse("This message is too long");
        }
        let mut message = vec![0; length];
        from.read_exact(&mut message).map_err(broken)?;
        let answer = match serde_json::from_slice(&message) {
            Ok(order) => answer(library, order, &mut pdf),
            Err(e) => refuse(format!("This was not understood: {e}")),
        };
        let answer = answer.map_or_else(|e| json!({"problem": e.to_string()}), |good| json!({"ok": good})).to_string();
        let length = u32::try_from(answer.len()).unwrap_or_default().to_ne_bytes();
        to.write_all(&length)
            .and_then(|()| to.write_all(answer.as_bytes()))
            .and_then(|()| to.flush())
            .map_err(broken)?;
    }
}

fn answer(library: &Library, order: Order, pdf: &mut Vec<u8>) -> Result<Value> {
    match order {
        Order::Projects => {
            let of = |p: Reading| Ok(json!({"path": p.path(), "title": p.info.title, "papers": p.papers()?.len()}));
            Ok(json!({"projects": projects(library)?.into_iter().map(of).collect::<Result<Vec<_>>>()?}))
        }
        Order::Part { data } => {
            let part = BASE64_STANDARD.decode(data).or_else(|e| refuse(format!("This was not understood: {e}")))?;
            if pdf.len() + part.len() > MOST_FILE {
                pdf.clear();
                return refuse("This PDF is too big");
            }
            pdf.extend(part);
            Ok(Value::Null)
        }
        Order::Import { name, file, into } => import(library, &std::mem::take(pdf), &name, &file, into),
        Order::Show { path } => {
            window::show(&library.root, &format!("/read/{}", library.find(&path)?.path()), true)?;
            Ok(Value::Null)
        }
    }
}

fn projects(library: &Library) -> Result<Vec<Reading>> {
    Ok(library.readings()?.into_iter().filter(|r| r.info.shelf == Shelf::Projects).collect())
}

/// Everything is looked at before anything is saved.
fn import(library: &Library, pdf: &[u8], name: &str, file: &str, into: Aim) -> Result<Value> {
    if pdf.is_empty() {
        return refuse("No PDF has arrived");
    }
    let given = |text: &str| Some(text.trim().to_owned()).filter(|t| !t.is_empty());
    let name = given(name).or_else(|| title::of(pdf)).or_else(|| given(file)).unwrap_or("A paper from the web".into());
    let into = match into {
        Aim::Project(path) => match library.find(&path)? {
            project if project.info.shelf == Shelf::Projects => Ok(project),
            _ => return refuse(format!("{path} is not a project")),
        },
        Aim::New(title) => {
            let title = title.trim().to_owned();
            if title.is_empty() {
                return refuse("The new project needs a name");
            }
            // the reader could not tell two of the same name apart in the list
            if projects(library)?.iter().any(|p| p.info.title.to_lowercase() == title.to_lowercase()) {
                return refuse(format!(
                    "You have a project called {title} already. Choose it in the list, or take another name"
                ));
            }
            Err(title)
        }
    };
    let before = library.readings()?.len();
    let paper = library.open_document(pdf, &format!("{name}.pdf"), None)?;
    let known = library.readings()?.len() == before;
    let project = match into {
        Ok(project) => project.put_beside(&paper).map(|()| project)?,
        Err(title) => library.open_project(&title, &[&paper])?,
    };
    Ok(json!({"paper": paper.path(), "title": paper.info.title, "known": known,
              "project": project.path(), "called": project.info.title}))
}

// ------------------------------------------------------------------------------ how the browsers find this program

/// Where each browser keeps its things, below the home folder. Brave looks into the folder of Chrome (1.101 on a Mac, tried on
/// 2026-12-30), and other versions may look into their own.
const BROWSERS: [(&str, &[&str]); 2] = if cfg!(target_os = "macos") {
    const CHROME: &str = "Library/Application Support/Google/Chrome";
    const BRAVE: &str = "Library/Application Support/BraveSoftware/Brave-Browser";
    [(CHROME, &[CHROME]), (BRAVE, &[CHROME, BRAVE])]
} else {
    const CHROME: &str = ".config/google-chrome";
    const BRAVE: &str = ".config/BraveSoftware/Brave-Browser";
    [(CHROME, &[CHROME]), (BRAVE, &[CHROME, BRAVE])]
};

/// Tells the browsers of this computer where the program is, or only the one that keeps its things in `folder`. Answers with
/// the files that say so.
pub fn connect(folder: Option<PathBuf>) -> Result<Vec<PathBuf>> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut folders: Vec<PathBuf> = folder.into_iter().collect();
    if folders.is_empty() {
        let there = BROWSERS.iter().filter(|(own, _)| home.join(own).is_dir());
        folders = there.flat_map(|(_, read)| read.iter().map(|folder| home.join(folder))).collect();
        folders.sort();
        folders.dedup();
    }
    if folders.is_empty() {
        return refuse("Neither Chrome nor Brave was found on this computer");
    }
    let origins: Vec<String> = EXTENSIONS.iter().map(|id| format!("chrome-extension://{id}/")).collect();
    let told = json!({"name": NAME, "description": "Paperthread takes PDFs from the browser", "type": "stdio",
                      "path": commands::program(), "allowed_origins": origins});
    let mut files = Vec::new();
    for folder in folders {
        let folder = folder.join("NativeMessagingHosts");
        let file = folder.join(format!("{NAME}.json"));
        if store::read_json::<Value>(&file).ok().flatten().as_ref() != Some(&told) {
            store::make_folder(&folder)?;
            store::write_json(&file, &told)?;
        }
        files.push(file);
    }
    Ok(files)
}

/// The folder of the extension, which the app brings along. Shows it to the reader, who has to give it to the browser by hand.
pub fn show_folder() -> Result<PathBuf> {
    if is_passing(&commands::program()) {
        return refuse(
            "Move Paperthread to your Applications folder first, and open it there. The browser needs a place that stays",
        );
    }
    let folder = window::resources()?.join("extension");
    if !folder.join("manifest.json").is_file() {
        return refuse("The folder of the extension is missing. Install Paperthread again");
    }
    if !window::under_test("hidden") {
        window::show_file(&folder);
    }
    Ok(folder)
}

/// An app that runs from its disk image, or from the hidden place that macOS gives to an app straight from the web, will not
/// be there tomorrow. No browser may be told of such a place.
fn is_passing(program: &Path) -> bool {
    program.starts_with("/Volumes") || program.components().any(|c| c.as_os_str() == "AppTranslocation")
}

/// The installed app does this at every start, so that the button finds it also after it was moved.
pub fn connect_the_app(library: &Path) {
    let program = commands::program();
    if window::packed_app(&program).is_some() && !is_passing(&program) && library == Library::default_root() {
        let _ = connect(None); // without the button everything else works as before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_that_goes_away_is_told_to_no_browser() {
        let inside = "Paperthread.app/Contents/MacOS/paperthread";
        for passing in ["/Volumes/Paperthread", "/private/var/folders/x1/T/AppTranslocation/0A-1B/d"] {
            assert!(is_passing(&Path::new(passing).join(inside)), "{passing}");
        }
        assert!(!is_passing(&Path::new("/Applications").join(inside)));
    }

    /// The id of an extension comes from the key in its manifest, sixteen bytes of a checksum written with the letters a to p.
    #[test]
    fn the_extension_of_this_project_may_ask() {
        let manifest: Value = serde_json::from_str(include_str!("../../../extension/manifest.json")).unwrap();
        let key = BASE64_STANDARD.decode(manifest["key"].as_str().unwrap()).unwrap();
        let digit = |c: char| char::from(b'a' + u8::try_from(c.to_digit(16).unwrap()).unwrap());
        assert_eq!(store::sha256(&key)[..32].chars().map(digit).collect::<String>(), EXTENSIONS[0]);
        assert!(include_str!("../../../extension/worker.js").contains(NAME));
    }
}
