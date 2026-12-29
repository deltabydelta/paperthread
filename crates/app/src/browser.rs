//! The built in browser. The reader goes to the site of a paper with their own access, such as the login of a library,
//! and imports the PDF from there. The window has two views: a bar of our own, and below it the site.
//!
//! The site knows nothing of this program: it has its own store of cookies, and it cannot open our pages.
use crate::client::Address;
use crate::server::is_ours;
use paperthread_core::convert::Kind;
use paperthread_core::engine::{Search, Settings};
use paperthread_core::text::Rect;
use paperthread_core::{Error, Library, Reading, Result, refuse};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl, WindowEvent};

const WINDOW: &str = "browser";
const BAR: &str = "browser-bar";
const SITE: &str = "browser-site";
const BAR_HEIGHT: f64 = 92.0;
/// The name of the store in which the sites keep their cookies.
const PROFILE: [u8; 16] = *b"paperthread-web1";

/// What the reader does there.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Act {
    /// An address, or words to search for.
    Go {
        to: String,
    },
    /// Looks up words on this site from now on.
    Search {
        with: Search,
    },
    Back,
    Forward,
    Reload,
    Import,
    Close,
}

/// What an imported PDF is for.
#[derive(Debug, Default, Clone)]
pub struct Aim {
    /// The paper that cites it.
    pub citing: Option<String>,
    /// The entry of its list of references.
    pub entry: Option<String>,
    /// Words in its text that will lead to the new paper.
    pub place: Option<Place>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub page: usize,
    pub rects: Vec<Rect>,
    pub words: String,
}

/// What the bar shows.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Seen {
    pub url: String,
    /// The site where words are looked up.
    pub search: Search,
    pub title: String,
    /// The PDF that can be imported from here: this page itself, or one that it names.
    pub pdf: Option<String>,
    pub loading: bool,
    /// The PDF is being opened, to be imported as soon as it is shown. A site may ask the reader something first.
    pub opening: bool,
    pub importing: bool,
    /// The words that the PDF is wanted for.
    pub wanted: String,
    /// The paper of the library that came of it, such as papers/smith-2020.
    pub imported: Option<String>,
    pub problem: Option<String>,
}

#[derive(Default)]
struct State {
    aim: Aim,
    seen: Seen,
    /// The page itself is a PDF, so it can be saved from here.
    is_pdf: bool,
    /// Where the download goes that is under way.
    file: Option<PathBuf>,
    /// The name that the site gave it.
    name: String,
}

/// What the page in the view says about itself.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Look {
    kind: String,
    url: String,
    title: String,
    pdf: String,
}

/// Sites for scholars name the title and the PDF of a paper in the head of its page.
const LOOK: &str = r#"(() => { try {
  const named = name => document.querySelector(`meta[name="${name}"]`)?.content ?? "";
  const whole = address => address ? new URL(address, location.href).href : "";
  const shown = [...document.querySelectorAll("iframe[src], embed[src], object[data]")].map(e => e.src || e.data)
    .find(address => /\.pdf($|[?#])/i.test(address));
  return { kind: document.contentType, url: location.href, title: named("citation_title") || document.title,
           pdf: whole(named("citation_pdf_url") || shown) };
} catch { return {}; } })()"#;

/// Saves the PDF that is shown. The page fetches it itself, from its cache where it can: a download that the system makes
/// comes without the cookies of the login (WebKit, tried on 2026-12-26), and the site would answer with its login page.
const SAVE: &str = r#"(async () => {
  let address = location.href;
  try {
    const answer = await fetch(address, { credentials: "include", cache: "force-cache" });
    if (answer.ok) address = URL.createObjectURL(await answer.blob());
  } catch { /* the site forbids it: the plain way is left */ }
  const a = document.createElement("a");
  a.href = address;
  a.download = "paper.pdf";
  document.documentElement.append(a);
  a.click();
  a.remove();
})()"#;

#[derive(Clone)]
pub struct Browser {
    app: AppHandle,
    library: Library,
    address: Address,
    state: Arc<Mutex<State>>,
}

impl Browser {
    pub fn new(app: AppHandle, library: Library, address: Address) -> Self {
        Self { app, library, address, state: Arc::default() }
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn site(&self) -> Option<Webview> {
        self.app.get_webview(SITE)
    }

    /// Opens a page, and remembers what a PDF from there is for.
    pub fn visit(&self, url: Url, wanted: &str, aim: Aim) -> Result<()> {
        let search = search_in(&self.library)?;
        *self.held() =
            State { aim, seen: Seen { wanted: wanted.to_owned(), search, ..Seen::default() }, ..State::default() };
        let failed = |e: tauri::Error| Error::Refused(format!("The browser window did not open: {e}"));
        match self.site() {
            Some(site) => site.navigate(url).map_err(failed)?,
            None => self.build(url).map_err(failed)?,
        }
        if let Some(window) = self.app.get_window(WINDOW)
            && !crate::window::under_test("hidden")
        {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        Ok(())
    }

    pub fn act(&self, act: Act) -> Result<Seen> {
        let Some(site) = self.site() else { return refuse("The browser window is closed") };
        match act {
            Act::Go { to } => {
                let search = self.held().seen.search;
                drop(site.navigate(address_of(&to, search)?));
            }
            Act::Search { with } => {
                let root = &self.library.root;
                Settings { search: Some(with), ..Settings::load(root)? }.save(root)?;
                let now = {
                    let mut state = self.held();
                    state.seen.search = with;
                    state.seen.url.clone()
                };
                if let Some(url) = moved_to(&now, with) {
                    drop(site.navigate(url));
                }
            }
            Act::Back => drop(site.eval("history.back()")),
            Act::Forward => drop(site.eval("history.forward()")),
            Act::Reload => drop(site.reload()),
            Act::Import => self.import(&site),
            Act::Close => self.close(),
        }
        Ok(self.look())
    }

    pub fn close(&self) {
        if let Some(window) = self.app.get_window(WINDOW) {
            let _ = window.close();
        }
    }

    /// What is known now. The page is asked again, and the next call has its answer.
    pub fn look(&self) -> Seen {
        if let Some(site) = self.site() {
            let own = self.clone();
            let _ = site.eval_with_callback(LOOK, move |answer| {
                own.hear(serde_json::from_str(&answer).unwrap_or_default());
            });
        }
        self.held().seen.clone()
    }

    fn hear(&self, look: Look) {
        let mut state = self.held();
        if look.url.is_empty() {
            return;
        }
        state.is_pdf = look.kind == "application/pdf";
        state.seen.pdf = if state.is_pdf { Some(look.url.clone()) } else { Some(look.pdf).filter(|p| !p.is_empty()) };
        // the title of a PDF is often only its file name; the page before it knew better
        if !state.is_pdf && !look.title.is_empty() {
            state.seen.title = look.title;
        }
        state.seen.url = look.url;
        if state.is_pdf && state.seen.opening {
            (state.seen.opening, state.seen.importing) = (false, true);
            drop(state);
            if let Some(site) = self.site() {
                let _ = site.eval(SAVE);
            }
        }
    }

    fn import(&self, site: &Webview) {
        let mut state = self.held();
        let (to, is_pdf) = (state.seen.pdf.clone().and_then(|pdf| pdf.parse().ok()), state.is_pdf);
        (state.seen.importing, state.seen.opening) = (is_pdf, !is_pdf);
        (state.seen.problem, state.seen.imported) = (None, None);
        drop(state);
        let _ = match to {
            _ if is_pdf => site.eval(SAVE),
            Some(url) => site.navigate(url),
            None => {
                self.end(refuse("There is no PDF on this page"));
                Ok(())
            }
        };
    }

    /// The end of an import, good or bad.
    fn end(&self, result: Result<Reading>) {
        let mut state = self.held();
        (state.seen.importing, state.seen.opening, state.file) = (false, false, None);
        match result {
            Ok(paper) => state.seen.imported = Some(paper.path()),
            Err(problem) => state.seen.problem = Some(problem.to_string()),
        }
    }

    /// A file from the site, asked for by the import or by a button of the site itself.
    fn download(&self, event: DownloadEvent) -> bool {
        match event {
            DownloadEvent::Requested { destination, .. } => {
                static COUNT: AtomicU32 = AtomicU32::new(0);
                let name = destination.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let count = COUNT.fetch_add(1, Ordering::Relaxed);
                let file = std::env::temp_dir().join(format!("paperthread-{}-{count}", std::process::id()));
                let _ = std::fs::remove_file(&file); // the system writes over nothing
                destination.clone_from(&file);
                let mut state = self.held();
                (state.file, state.name) = (Some(file), name);
                (state.seen.importing, state.seen.opening) = (true, false);
                state.seen.problem = None;
            }
            DownloadEvent::Finished { success, .. } => {
                let (own, file) = (self.clone(), self.held().file.clone());
                std::thread::spawn(move || {
                    let Some(file) = file else { return };
                    let (aim, title, name) = {
                        let state = own.held();
                        (state.aim.clone(), state.seen.title.clone(), state.name.clone())
                    };
                    let done = if success { take(&own.library, &aim, &title, &name, &file) } else { refuse(NO_FILE) };
                    let _ = std::fs::remove_file(&file);
                    own.end(done);
                });
            }
            _ => {}
        }
        true
    }

    // -------------------------------------------------------------------------- the window

    fn build(&self, url: Url) -> tauri::Result<()> {
        let hidden = crate::window::under_test("hidden");
        let window = WindowBuilder::new(&self.app, WINDOW)
            .title("Find a paper")
            .inner_size(1180.0, 860.0)
            .min_inner_size(720.0, 420.0)
            .visible(!hidden)
            .build()?;
        let bar = self.address.url("/web/browser.html");
        let bar = WebviewBuilder::new(BAR, WebviewUrl::External(bar.parse().map_err(tauri::Error::InvalidUrl)?));
        let (own, port) = (self.clone(), self.address.port);
        let (loads, opens, app) = (self.clone(), self.app.clone(), self.app.clone());
        let site = WebviewBuilder::new(SITE, WebviewUrl::External(url))
            .profile_identifier(PROFILE)
            .on_navigation(move |url| !is_ours(url.as_str(), port))
            .on_new_window(move |url, _| {
                // one view is enough: what wants a window of its own opens here
                if let Some(site) = opens.get_webview(SITE) {
                    let _ = site.navigate(url);
                }
                NewWindowResponse::Deny
            })
            .on_page_load(move |_, load| {
                let loading = load.event() == PageLoadEvent::Started;
                let mut state = loads.held();
                state.seen.loading = loading;
                if loading {
                    (state.seen.url, state.seen.pdf, state.is_pdf) = (load.url().to_string(), None, false);
                }
                drop(state);
                loads.look();
            })
            .on_download(move |_, event| own.download(event));
        let everywhere = LogicalSize::new(1180.0, 860.0);
        window.add_child(bar, LogicalPosition::new(0.0, 0.0), everywhere)?;
        window.add_child(site, LogicalPosition::new(0.0, BAR_HEIGHT), everywhere)?;
        arrange(&app);
        window.on_window_event(move |event| {
            if let WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } = event {
                arrange(&app);
            }
        });
        Ok(())
    }
}

/// The bar keeps its height, the site gets the rest.
fn arrange(app: &AppHandle) {
    let Some(window) = app.get_window(WINDOW) else { return };
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else { return };
    let size = size.to_logical::<f64>(scale);
    if let Some(bar) = app.get_webview(BAR) {
        let _ = bar.set_size(LogicalSize::new(size.width, BAR_HEIGHT));
    }
    if let Some(site) = app.get_webview(SITE) {
        let _ = site.set_size(LogicalSize::new(size.width, (size.height - BAR_HEIGHT).max(1.0)));
    }
}

const NO_FILE: &str = "The site did not hand over the PDF. Try its own download button: the file is caught here too";

/// The search that the reader has chosen.
pub fn search_in(library: &Library) -> Result<Search> {
    Ok(Settings::load(&library.root)?.search.unwrap_or_default())
}

/// The results for these words. Without words it is the page where a search begins.
pub fn look_up(words: &str, search: Search) -> Url {
    let (start, results) = match search {
        Search::Scholar => ("https://scholar.google.com/", "scholar"),
        Search::Google => ("https://www.google.com/", "search"),
    };
    let mut url = Url::parse(start).expect("a fixed address");
    if !words.trim().is_empty() {
        url.set_path(results);
        url.query_pairs_mut().append_pair("q", words.trim());
    }
    url
}

/// What the reader typed: an address, or words to look up.
pub fn address_of(to: &str, search: Search) -> Result<Url> {
    let to = to.trim();
    if to.is_empty() {
        return refuse("Where to?");
    }
    let looks_like_one = to.contains('.') && !to.contains(char::is_whitespace);
    let whole = if looks_like_one && !to.contains("://") { format!("https://{to}") } else { to.to_owned() };
    Ok(match Url::parse(&whole) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => url,
        _ => look_up(to, search),
    })
}

/// The same search on another site. Nothing when this page belongs to no search.
fn moved_to(page: &str, search: Search) -> Option<Url> {
    let page = Url::parse(page).ok()?;
    let host = page.host_str()?;
    let is_search = ["scholar.google.", "www.google."].iter().any(|site| host.starts_with(site));
    let words = page.query_pairs().find(|(name, _)| name == "q").map(|(_, words)| words.into_owned());
    is_search.then(|| look_up(&words.unwrap_or_default(), search))
}

/// Saves the document in the library and links it to what it was wanted for. `name` is what the site calls the file.
fn take(library: &Library, aim: &Aim, title: &str, name: &str, file: &Path) -> Result<Reading> {
    let bytes = std::fs::read(file).map_err(Error::file(file))?;
    let html = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_lowercase().contains("<html");
    let kind = match Kind::of(&bytes, name) {
        Ok(kind @ (Kind::Pdf | Kind::Word | Kind::Slides)) => kind,
        Ok(kind @ (Kind::Markdown | Kind::Prose)) if !html => kind,
        _ => return refuse(NO_FILE), // most often the page of a login
    };
    let title = Some(title.trim()).filter(|t| !t.is_empty()).unwrap_or("A paper from the web");
    let name = format!("{title}.{}", kind.extension(name));
    let Some(citing) = &aim.citing else { return library.open_document(&bytes, &name, None) };
    let citing = library.find(citing)?;
    // marked words that no entry stands for lead to an entry of their own, which bears the title of the paper
    let entry = aim.entry.as_deref().or_else(|| aim.place.is_some().then_some(title));
    let paper = library.bring_in(&bytes, &name, &citing, entry)?;
    if let (Some(Place { page, rects, words }), Some(entry)) = (&aim.place, entry) {
        citing.put_place(*page, rects.clone(), words, entry)?;
    }
    citing.put_beside(&paper)?;
    Ok(paper)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_are_an_address_or_a_search() {
        let to = |text: &str| address_of(text, Search::Scholar).map(|u| u.to_string()).unwrap_or_default();
        assert_eq!(to("https://doi.org/10.1/x"), "https://doi.org/10.1/x");
        assert_eq!(to("arxiv.org/abs/1708.02002"), "https://arxiv.org/abs/1708.02002");
        assert_eq!(to("focal loss"), "https://scholar.google.com/scholar?q=focal+loss");
        assert_eq!(to("Smith J. Flow in tubes."), "https://scholar.google.com/scholar?q=Smith+J.+Flow+in+tubes.");
        assert_eq!(to("file:///etc/passwd"), "https://scholar.google.com/scholar?q=file%3A%2F%2F%2Fetc%2Fpasswd");
        assert_eq!(
            address_of("focal loss", Search::Google).unwrap().as_str(),
            "https://www.google.com/search?q=focal+loss"
        );
        assert_eq!(address_of("arxiv.org", Search::Google).unwrap().as_str(), "https://arxiv.org/");
        assert!(address_of("  ", Search::Google).is_err());
    }

    #[test]
    fn the_other_search_site_gets_the_same_words() {
        let there = |page: &str, search| moved_to(page, search).map(|u| u.to_string());
        let google = there("https://scholar.google.com/scholar?hl=en&q=10.1038%2Fx+tubes&btnG=", Search::Google);
        assert_eq!(google.as_deref(), Some("https://www.google.com/search?q=10.1038%2Fx+tubes"));
        let scholar = there("https://www.google.de/search?q=focal+loss&ie=UTF-8", Search::Scholar);
        assert_eq!(scholar.as_deref(), Some("https://scholar.google.com/scholar?q=focal+loss"));
        assert_eq!(there("https://scholar.google.com/", Search::Google).as_deref(), Some("https://www.google.com/"));
        // the page of a journal stays where it is
        assert_eq!(there("https://journal.example/search?q=tubes", Search::Google), None);
    }

    #[test]
    fn a_site_can_hand_over_a_document_but_not_its_login_page() {
        let folder = tempfile::tempdir().unwrap();
        let library = Library::new(folder.path().join("knowledge"));
        let file = folder.path().join("caught");
        let caught = |name: &str, bytes: &[u8]| {
            std::fs::write(&file, bytes).unwrap();
            take(&library, &Aim::default(), "Journal of Flow", name, &file).map(|r| r.info.title)
        };
        let word = include_bytes!("../../core/tests/files/note.docx");
        assert_eq!(caught("supplement.docx", word).unwrap(), "Journal of Flow");
        assert_eq!(caught("data.txt", b"Five words of a text").unwrap(), "Journal of Flow");
        for name in ["paper.pdf", "download", "login.html", "data.csv"] {
            let refusal = caught(name, b"<html>Please log in to read this paper</html>").unwrap_err().to_string();
            assert_eq!(refusal, NO_FILE, "{name}");
        }
    }
}
