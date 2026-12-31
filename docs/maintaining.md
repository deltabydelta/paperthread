# Maintaining it

Where things live, how to add something, and how to know that it works. `design.md` says why it is so, `CONTEXT.md` what
the words mean.

## The three layers

| Layer | Knows | Never knows |
|---|---|---|
| `crates/core` | every rule and the form of every file | the network, a window, the name of a model |
| `crates/app` | the network, the window, helpers, commands | how a rule is checked or a file looks |
| `web` | how it looks | anything that is not in an answer of the program |

A layer asks only the one above it in this table. When a change needs two layers, start in the core with a test.

## Where things live

| To change | Look in |
|---|---|
| how text and places are read from a PDF | `core/pdf.rs`, `core/text.rs` |
| the title of a PDF that comes without a name | `core/title.rs`. Try it on real papers: `cargo run -p paperthread-core --example titles -- *.pdf` |
| which kinds of files open, and how they become a PDF | `core/convert.rs`, `core/markdown.toml` |
| what a note must have | `core/notes.rs` |
| how the list of references and the citations are read | `core/references.rs` |
| what is remembered about cited papers, and links between papers | `core/cited.rs` |
| projects: several papers as one | `core/project.rs`, `app/desk/project.rs`, `web/folder.js` |
| ideas and the map | `core/ideas.rs`, `core/overview.rs`; `web/map.js`, `web/layout.js` |
| the commands of Claude, GPT and Gemini | the list `PRESETS` in `core/engine.rs` |
| a model that is only an address | `app/service.rs` |
| models of this computer | `app/local.rs` |
| what a helper can do | the table in `app/tools.rs`; its instructions in `app/guide/`, one for each shelf, with shared parts |
| when helpers start and end | `app/helpers.rs` |
| the public registers | `app/registers/`, one file for each |
| getting references in the background | `app/errands.rs` |
| the built in browser | `app/browser.rs`; its bar in `web/browser.js` |
| the button in Chrome and Brave | `extension/`: `popup.js` asks, `worker.js` gets the PDF, `find.js` finds it (the app uses it too). The program's side is `app/extension.rs` |
| speech | `app/speech.rs`, `web/speech.js` |
| what the pages can ask for | `app/server/`, one file for each area |
| the reading page | `web/reading.js` puts everything together: `panes.js` (which papers are on the screen, jumps and the way back), `talk.js`, `side.js`, `marked.js` (marked words and the right click), `references/` and `remarks/`; the lines to pull are `divider.js` |
| one paper on the screen | `web/pane.js` draws it with its marks and gaps, `web/pdfs.js` opens each PDF once |
| where a page opens for a comment | `web/gaps.js`. Measure it with `tools/cuts.mjs` before and after a change |
| comments, bridges, ink | the form in `core/remarks.rs`, the pages in `web/remarks/`, one file for each |
| the answer of the helper to a comment | a note without a place of its own: `Library::answer` in `core/remarks.rs` checks it like a note, the helper's rules for it are in `guide/pages.md`, `web/remarks/answers.js` shows it |
| undo and redo | each arm in `app/server/remarks.rs` answers with the order that takes it back; the two lists are in `web/remarks/state.js`, the arrows in `history.js` |
| marking words | `web/marking.js` (the hand), `web/words.js` (which words). Measure it with `tools/drags.mjs` before and after a change |
| a key, and what it does | one line in the table of `web/shortcuts.js`, with the button that it presses, or with `onKey(name, ...)` where the work is done. The settings (`web/settings.js`), the menus and the titles follow by themselves. `web/keys.js` says what a pressed key is called and which ones the reader may give |
| what Esc cancels, and in which order | `web/escape.js`. A new thing to cancel gets a name in `ORDER`, and a box to write in uses `onEscapeIn` |
| another PDF for a paper | `core/replace.rs` |
| the column of papers, tabs, places, the menu of a paper | `web/references/papers.js`, `tabs.js`, `paper.js` |
| how it looks | `web/style.css` for what several pages share, `web/reading.css` and `web/start.css` for one page each, so that a name of one never reaches the other |
| what the left side shows, and the dot for news | `web/side.js`. What a press leads to is brought into sight with `turnTo`, what comes by itself only with `tellNews` |
| the start page | `web/home.js`, `web/engine.js` |
| the ways to add a document | `web/add.js`, a folder in `web/folder.js`, what is dropped in `web/drops.js`; the sheet behind "+ Add" in `web/references/add.js` |

## How to add

**A kind of file.** One variant of `Kind` in `core/convert.rs`: how it is recognised by its content, and how it becomes a
PDF. Nothing else changes, neither the pages nor the server. Add a small file to `core/tests/files` and a test that quotes from it.

**A register.** One file in `app/registers/` with a function that takes `&mut Found` and fills in what it knows. Add it to
the list `REGISTERS` in `mod.rs`. Name its address and its pause in a `Service`, so that it is asked politely and the
tests can stand in for it.

**A model with its own command.** One entry in `PRESETS`. Nothing else knows the names of models.

**A tool for the helper.** One entry in the table in `tools.rs`, one function on the desk, one line in the guide. The
command line can offer it too, through the same function.

**Something the reader can do on a page.** One variant of the enum `Act` in the file of its area in `app/server/`. The
page sends it with `act("name", {...})`. Unknown orders are refused by themselves. A new act of `remarks.rs` also answers with its `undo`.

**A file in the library.** Its form belongs into the core, with `#[serde(default)]` for everything new, because old
libraries must open for ever. Say in `design.md` what it holds.

**A page.** An HTML file and a script in `web/`. The program packs the whole folder.

## How to know that it works

```bash
tools/check.sh                  # everything below, before each commit
python tools/browser.py         # the built in browser in the real window, hidden; needs a Mac with a screen
tools/release_mac.sh a.pdf      # the packed app opens a PDF and a Word file; its signature brings rules of its own
```

A packed Mac app is held to rules that a plain build never meets: what it may load, which sites it may show, the
microphone. To try the browser under these rules, put the debug build into a copy of the packed app, sign it again as
the release does, and run `PAPERTHREAD=<that copy>/Contents/MacOS/paperthread python tools/browser.py http://example.com`.

`check.sh` runs the format, the lints, all Rust tests, the layout of the map, the cuts for comments, the words of a drag and the pages in a browser without a
window. `tools/trial.mjs` holds what the page checks share. On a Mac it also runs `tools/webkit.mjs`: the app draws with WebKit, which behaves unlike Chrome in some places. What
only WebKit shows gets its check there. `tools/extension.mjs` tries the extension in Chrome and in Brave, with folders of its own. Give a list in a check more rows than fit on the screen, or nothing in it can jump. The tests start the real program and speak to it as a person would. Services from outside are stood in for by
small servers in the tests, so no test needs the internet and none sends anything out.

After a change in `core/references.rs`, read a folder of real papers again and compare the counts: there are more ways to
print a list of references than any test holds.

## The button for Chrome and Brave

The app carries `extension/` among its resources, and the settings show it to the reader, who loads it into the browser by hand.
`release_mac.sh` lets both browsers load it from the packed app and then looks at the signature again.

`tools/pack_extension.sh` makes the file for the store, `target/extension.zip`. The texts, the reasons for the rights and the
pictures for the store are in `docs/store/`. A new version needs a higher number in `extension/manifest.json`, and the store looks
at it again before it goes out.

The browser knows an extension by its id, which comes from a key. `manifest.json` holds the public key, so that the folder has the
same id on every computer. `EXTENSIONS` in `app/extension.rs` names the ids that may speak with the program. The store makes a key of
its own at the first upload: copy it from the tab "Package", "View public key", into `manifest.json`, and put its id first in
`EXTENSIONS`. A test compares the two. An app that is older than this change does not let the extension of the store in, so the app
has to be public first.

## Parts from outside

| Part | Where its version stands | When it changes |
|---|---|---|
| Rust crates | `Cargo.lock` | `cargo update`, then `check.sh`, then the packed app |
| office2pdf, markdown2pdf | `Cargo.lock` | look at some real files, not only at the tests; see whether `without_bookmarks` in `convert.rs` is still needed |
| PDFium | `tools/fetch_pdfium.sh`, with a checksum | compare with `tools/referee.py` before and after |
| PDF.js | `web/vendor/pdfjs` | the page checks hold what we use of it |
| Whisper and Silero | `tools/fetch_whisper.sh`, with a checksum | the comparison in `design.md` |
| Claude Code, Codex, Gemini CLI, Ollama | on the reader's computer | their options are in `PRESETS` and `local.rs` only |

The built in browser needs two views in one window, which Tauri keeps behind its feature `unstable`. That name means that
its form may change with a new version of Tauri, so look at `browser.rs` first after an update.
