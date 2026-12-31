//! The window. It shows the local pages and nothing else; other addresses open in the browser.
use crate::browser::Browser;
use crate::client::Address;
use crate::server::{self, Site};
use crate::{client, commands, extension};
use paperthread_core::engine::Settings;
use paperthread_core::{Error, Library, Result, refuse};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use tauri::webview::{NewWindowResponse, PermissionKind, PermissionResponse};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// Shows a page in the open window, or starts the program for it. Does not wait. With `begin`, a helper starts there.
pub fn show(library: &Path, page: &str, begin: bool) -> Result<()> {
    if client::running(library).is_none() {
        let program = commands::program();
        let mut window = if let Some(app) = packed_app(&program) {
            // as from the desktop: nothing of the terminal or the chat that asked for it comes along
            let known = ["HOME", "USER", "LOGNAME", "SHELL", "LANG", "TMPDIR", "PATH"];
            let mut open = Command::new("/usr/bin/open");
            open.env_clear().envs(known.iter().filter_map(|name| Some((name, std::env::var_os(name)?))));
            open.arg("-n").arg(app).arg("--args");
            open
        } else {
            Command::new(&program)
        };
        window.arg("--library").arg(library).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut window, 0); // it stays when the terminal closes
        window.spawn().map_err(Error::file(&program))?;
    }
    for _ in 0..100 {
        if let Some(pages) = client::running(library) {
            return pages.show(page, begin);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    refuse("The window did not open")
}

fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// The folder with the files that are packed beside the program.
pub fn resources() -> Result<PathBuf> {
    if cfg!(target_os = "macos") {
        // Tauri's own search refuses a link, and the command in ~/.local/bin is a link into the app.
        let program = commands::program();
        let beside = program.parent().unwrap_or(Path::new("/"));
        let packed = beside.with_file_name("Resources");
        return Ok(if packed.is_dir() { packed } else { beside.to_path_buf() });
    }
    tauri::utils::platform::resource_dir(context().package_info(), &tauri::Env::default())
        .or_else(|e| refuse(format!("The program's own files were not found: {e}")))
}

/// The Mac app around this program. When the system opens it, permissions such as the microphone belong to the app and
/// not to the terminal that asked for it.
pub fn packed_app(program: &Path) -> Option<&Path> {
    let app = program.ancestors().nth(3)?;
    (program.parent()?.ends_with("Contents/MacOS") && app.extension()? == "app").then_some(app)
}

/// Opens the window and stays until it is closed. A second start only brings the first window to the front.
pub fn open(library: Library, page: &str) -> Result<()> {
    if let Some(pages) = client::running(&library.root) {
        return pages.show(page, false);
    }
    // The command must not hold the terminal or the chat that used it. The system starts the app without a link.
    if commands::started_by_link() && packed_app(&commands::program()).is_some() {
        return show(&library.root, page, false);
    }
    extension::connect_the_app(&library.root);
    let site = server::start(library)?;
    let (first, for_setup) = (site.address.url(page), Arc::clone(&site));
    let app = tauri::Builder::default()
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            if under_test("hidden") || under_test("aside") {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }
            build(app, &first, &for_setup)?;
            Ok(())
        })
        .build(context())
        .or_else(|e| refuse(format!("The window could not be made: {e}")))?;
    app.run(move |_, event| {
        if matches!(event, RunEvent::Exit) {
            site.helpers.stop_all();
        }
    });
    Ok(())
}

fn build(app: &tauri::App, first: &str, site: &Arc<Site>) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let port = site.address.port;
    let (one, two) = (site.library.root.clone(), site.library.root.clone());
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(first.parse()?))
        .title("Paperthread")
        .inner_size(1440.0, 920.0)
        .min_inner_size(760.0, 520.0)
        .visible(!under_test("hidden"))
        .focused(!under_test("aside"))
        .disable_drag_drop_handler() // the page itself takes a PDF that is dropped on it
        .on_navigation(move |url| {
            let ours = server::is_ours(url.as_str(), port) || url.scheme() == "about";
            if !ours {
                open_outside(&one, url.as_str());
            }
            ours
        })
        .on_new_window(move |url, _| {
            open_outside(&two, url.as_str());
            NewWindowResponse::Deny
        })
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Microphone => PermissionResponse::Allow, // the system asks the person itself
            _ => PermissionResponse::Deny,
        })
        .build()?;
    let browser = Browser::new(app.handle().clone(), site.library.clone(), site.address.clone());
    let closing = browser.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            closing.close();
        }
    });
    let _ = site.window.set(Box::new(Main { app: app.handle().clone(), address: site.address.clone(), browser }));
    Ok(())
}

struct Main {
    app: tauri::AppHandle,
    address: Address,
    browser: Browser,
}

impl server::Window for Main {
    fn browser(&self) -> Option<&Browser> {
        Some(&self.browser)
    }

    fn show(&self, page: &str) {
        let Some(window) = self.app.get_webview_window("main") else { return };
        if page.starts_with('/')
            && let Ok(url) = self.address.url(page).parse()
        {
            let _ = window.navigate(url);
        }
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// While the program is being worked on, PAPERTHREAD_WINDOW=hidden shows no window, and =aside one that leaves the
/// keyboard to the other programs.
pub fn under_test(way: &str) -> bool {
    cfg!(debug_assertions) && std::env::var("PAPERTHREAD_WINDOW").is_ok_and(|w| w == way)
}

/// A web address from a paper or a source, in the person's browser.
fn open_outside(library: &Path, url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    let mut command = Settings::load(library).map(|s| s.browser).unwrap_or_default();
    if command.is_empty() {
        let usual: &[&str] = if cfg!(target_os = "macos") {
            &["open", "{url}"]
        } else if cfg!(windows) {
            &["rundll32", "url.dll,FileProtocolHandler", "{url}"]
        } else {
            &["xdg-open", "{url}"]
        };
        command = usual.iter().map(ToString::to_string).collect();
    }
    let filled: Vec<String> = command.iter().map(|a| a.replace("{url}", url)).collect();
    let _ = Command::new(&filled[0]).args(&filled[1..]).stdin(Stdio::null()).spawn();
}

/// Shows where a file or a folder is, in the program that the system has for that.
pub fn show_file(file: &Path) {
    let mut command = Command::new(if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    });
    if cfg!(target_os = "macos") {
        command.arg("-R").arg(file); // chosen, in the folder around it
    } else {
        command.arg(file.parent().unwrap_or(file));
    }
    let _ = command.stdin(Stdio::null()).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_around_the_program_is_found() {
        let app = |program: &str| packed_app(Path::new(program)).map(|p| p.to_string_lossy().into_owned());
        let packed = "/Applications/Paperthread.app/Contents/MacOS/paperthread";
        assert_eq!(app(packed).as_deref(), Some("/Applications/Paperthread.app"));
        assert_eq!(app("/usr/local/bin/paperthread"), None);
        assert_eq!(app("/x/target/debug/paperthread"), None);
    }
}
