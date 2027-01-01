//! The local pages: only for this computer, only for whoever holds the key, and only for our own page.
//!
//! Each file here is one area of the pages, with its addresses and the orders it understands. To add an action, add it
//! to the `Act` of its area; the compiler then asks for what it does.
mod browser;
mod dictionary;
mod ideas;
mod library;
mod reading;
mod references;
mod remarks;
mod settings;

use crate::browser::Browser;
use crate::client::Address;
use crate::commands;
use crate::errands::Errands;
use crate::helpers::Helpers;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::header::{CONTENT_TYPE, COOKIE, HOST, LOCATION, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use include_dir::{Dir, include_dir};
use paperthread_core::reading::Reading;
use paperthread_core::{Error, Library, Result, refuse, store};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::net::TcpListener;
use std::sync::{Arc, OnceLock};

static WEB: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../web");

const PORTS: std::ops::Range<u16> = 47600..47640;
const MOST_WORDS: usize = 300_000;

/// Nothing comes from elsewhere, and nothing goes elsewhere.
const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; \
                      img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self' blob:; \
                      connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; \
                      frame-ancestors 'none'";

/// What the pages ask of the window. Without a window they are shown in a browser, and there is none to ask.
pub trait Window: Send + Sync {
    /// Comes to the front and shows this page. Empty: the page that it shows already.
    fn show(&self, page: &str);
    /// The browser for sites with papers.
    fn browser(&self) -> Option<&Browser>;
}

pub struct Site {
    pub library: Library,
    pub address: Address,
    pub helpers: Arc<Helpers>,
    pub errands: Arc<Errands>,
    /// Set once the window is there.
    pub window: OnceLock<Box<dyn Window>>,
}

/// Starts the pages in the background. They run until the program ends.
pub fn start(library: Library) -> Result<Arc<Site>> {
    store::make_folder(&library.root)?;
    let last = Address::last(&library.root).map(|a| a.port);
    let listener = last.into_iter().chain(PORTS).find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok());
    let Some(listener) = listener else { return refuse("No free port was found for the local pages") };
    let broken = |e: std::io::Error| Error::file(std::path::Path::new("the local pages"))(e);
    let port = listener.local_addr().map_err(broken)?.port();
    listener.set_nonblocking(true).map_err(broken)?;
    let mut secret = [0u8; 24];
    getrandom::fill(&mut secret).or_else(|e| refuse(format!("This system gives no random numbers: {e}")))?;
    let address = Address { port, key: secret.iter().map(|b| format!("{b:02x}")).collect() };
    address.save(&library.root)?;
    let helpers = Helpers::new(library.root.clone(), commands::program());
    let errands = Errands::new(library.root.clone());
    let site = Arc::new(Site { library, address, helpers, errands, window: OnceLock::new() });
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(broken)?;
    let router = routes(Arc::clone(&site));
    std::thread::spawn(move || {
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            axum::serve(listener, router).await
        })
    });
    Ok(site)
}

/// The pages without a window, for a browser or for tests.
pub fn serve(library: Library) -> Result<()> {
    let site = start(library)?;
    say!("{}", site.address.url("/"));
    loop {
        std::thread::park();
    }
}

fn routes(site: Arc<Site>) -> Router {
    Router::new()
        .route("/", get(|| async { asset("index.html") }))
        .route("/web/{*path}", get(|Path(path): Path<String>| async move { asset(&path) }))
        .merge(library::routes())
        .merge(reading::routes())
        .merge(references::routes())
        .merge(remarks::routes())
        .merge(ideas::routes())
        .merge(dictionary::routes())
        .merge(settings::routes())
        .merge(browser::routes())
        .fallback(|| async { (StatusCode::NOT_FOUND, "There is no such page") })
        .layer(DefaultBodyLimit::max(MOST_WORDS))
        .layer(axum::middleware::from_fn_with_state(Arc::clone(&site), guard))
        .with_state(site)
}

// ------------------------------------------------------------------------------ who may come in

fn text(headers: &HeaderMap, name: impl axum::http::header::AsHeaderName) -> &str {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default()
}

/// A page of another site can send requests to this address, and so can other users of the computer. The host name
/// stops the first kind of trick, the key stops all others, and changes must come from our own page or a command.
async fn guard(State(site): State<Arc<Site>>, request: Request, next: Next) -> Response {
    let Address { port, key } = &site.address;
    let (headers, uri) = (request.headers(), request.uri());
    let host = text(headers, HOST);
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return refused("These pages are only for this computer");
    }
    let cookie = format!("paperthread-{port}={key}");
    if request.method() == Method::GET && uri.query() == Some(&format!("key={key}")) {
        let cookie = format!("{cookie}; Path=/; HttpOnly; SameSite=Strict");
        return (StatusCode::SEE_OTHER, [(LOCATION, uri.path().to_owned()), (SET_COOKIE, cookie)]).into_response();
    }
    let by_command = text(headers, "x-paperthread-key") == key;
    if !by_command && !text(headers, COOKIE).split(';').any(|c| c.trim() == cookie) {
        return refused("Open this page from the Paperthread window");
    }
    if request.method() != Method::GET && !by_command && text(headers, ORIGIN) != format!("http://{host}") {
        return refused("Only the page itself can change something");
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-security-policy", POLICY),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-cache"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

fn refused(why: &'static str) -> Response {
    (StatusCode::FORBIDDEN, why).into_response()
}

// ------------------------------------------------------------------------------ orders and answers

type In = State<Arc<Site>>;

/// The paper or topic in an address.
#[derive(Deserialize)]
struct Named {
    shelf: String,
    name: String,
}

impl Named {
    fn find(&self, site: &Site) -> Result<Reading> {
        site.library.find(&format!("{}/{}", self.shelf, self.name))
    }
}

/// What a page sends.
fn body<T: DeserializeOwned>(order: &[u8]) -> Result<T> {
    serde_json::from_slice(order).or_else(|e| refuse(format!("This request was not understood: {e}")))
}

/// The same for an action that is named in the address.
fn action<T: DeserializeOwned>(name: &str, order: &[u8]) -> Result<T> {
    let mut fields: Value = body(order)?;
    if !fields.is_object() {
        return refuse("This request was not understood");
    }
    fields["action"] = json!(name);
    serde_json::from_value(fields).or_else(|e| refuse(format!("This request was not understood: {e}")))
}

/// The kind of file that comes in.
fn expect(headers: &HeaderMap, kind: &str, otherwise: &str) -> Result<()> {
    if text(headers, CONTENT_TYPE) == kind { Ok(()) } else { refuse(otherwise) }
}

/// Files are read and written away from the threads that answer requests.
async fn run(site: Arc<Site>, job: impl FnOnce(&Site) -> Result<Value> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(move || job(&site)).await {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(problem @ Error::Refused(_))) => (StatusCode::BAD_REQUEST, problem.to_string()).into_response(),
        Ok(Err(problem)) => (StatusCode::INTERNAL_SERVER_ERROR, problem.to_string()).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "The program made a mistake here").into_response(),
    }
}

fn asset(path: &str) -> Response {
    let kind = match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    };
    // while the pages are being worked on, they come fresh from the disk
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os("PAPERTHREAD_WEB") {
        let clean = !path.split('/').any(|p| p == "..");
        return match std::fs::read(std::path::Path::new(&folder).join(path)) {
            Ok(bytes) if clean => ([(CONTENT_TYPE, kind)], bytes).into_response(),
            _ => (StatusCode::NOT_FOUND, "There is no such file").into_response(),
        };
    }
    match WEB.get_file(path) {
        Some(file) => ([(CONTENT_TYPE, kind)], Body::from(file.contents())).into_response(),
        None => (StatusCode::NOT_FOUND, "There is no such file").into_response(),
    }
}

/// Is this one of our own pages?
pub fn is_ours(url: &str, port: u16) -> bool {
    [format!("http://127.0.0.1:{port}/"), format!("http://localhost:{port}/")].iter().any(|ours| url.starts_with(ours))
}
