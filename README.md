# Paperthread

Read a paper, say in your own words what you took from it, and see each point checked against the paper itself. What you
have understood grows into a map of linked ideas that is yours.

[![A short film of Paperthread: a reader says what they took from a paper, each point is checked, and the ideas join a map](docs/pictures/film.webp)](docs/pictures/film.mp4)

*This is the real program. The paper, the reader and the answers are invented. Click for the sharper film.*

- **You go first.** The helper says nothing about the content before you have said what you took from it.
- **Every statement leads to its sentence.** Your points and the helper's answers stand on the left, the raw PDF on the
  right. A line runs from each statement to its highlighted sentence. The program refuses a quote that is not in the PDF,
  whichever model wrote it.
- **The papers that it cites.** Point at a citation to see the reference and its abstract. Free papers are fetched and open
  beside the one you read. For the others there is a browser window with an import button, for use with your own login.
- **More than PDFs.** Word, PowerPoint and Markdown files and any text open in the same way, also words that you paste.
  The layout can differ from the original: in a Word file a formula inside a line moves below its paragraph, for example. For
  a text full of formulas, export a PDF and open that. Pictures in a Markdown file are not shown.
- **Papers side by side.** Link any two papers of your library. Each one then lies beside the other.
- **Ask about any words.** Mark them in the PDF and click with the right button.
- **Topics without a paper.** Explain a topic you are learning, such as linear algebra. The helper checks it and finds
  books and papers for it.
- **Your own map.** When you are done, the helper proposes ideas in your words. You keep, change or leave out each one.
  Ideas link to each other and to the papers they came from.
- **Any model.** Claude, GPT, Gemini, any service with an OpenAI style address, or a model on your own computer.
- **Plain files.** One folder holds everything, with a copy of every paper. The notes are also text files that other
  programs, such as Obsidian, can open.

## How it works

```mermaid
flowchart LR
  you["You say what you took<br>from the paper"] --> helper["The helper reads the paper<br>and checks each point"]
  helper --> found{"Is the quote<br>in the PDF?"}
  found -- "no: refused" --> helper
  found -- "yes" --> kept["A note, with a line<br>to its sentence"]
  kept --> map["You keep what you understood<br>on your map"]
```

![A paper with checked points beside it](docs/pictures/reading.png)

![The map of ideas](docs/pictures/map.png)

## Install

You need a Mac with Apple silicon (M1 or newer) and macOS 13 or newer.

**With Homebrew**

```bash
brew install --cask deltabydelta/tap/paperthread
```

**Or as a download.** Get [Paperthread.dmg](https://github.com/deltabydelta/paperthread/releases/latest/download/Paperthread.dmg), open it, and drag Paperthread
to Applications.

**The first start.** Paperthread has no paid Apple signature, so macOS stops it once and says that it could not check the app:

1. Open Paperthread. Close the message with "Done".
2. Open System Settings, then Privacy & Security, and scroll down to Security.
3. Click "Open Anyway" and confirm. The button is there for about an hour after the first try.

Windows and Linux: the program is written for them too, but nobody has built or tried it there yet.

## Choose who helps you

The list "Who helps you" is on the start page.

| Choice | What you need | State |
|---|---|---|
| Claude | [Claude Code](https://claude.com/claude-code), signed in | tried with real papers |
| GPT | [Codex CLI](https://github.com/openai/codex), signed in | written from its documentation, not tried |
| Gemini | [Gemini CLI](https://github.com/google-gemini/gemini-cli), signed in | it finds the tools; a whole reading was not tried |
| A model on this computer | [Ollama](https://ollama.com) with a model that can use tools | tried with Gemma 4, the smallest and the 26B |
| Any other model | the address, the model's name and mostly a key | the same way of talking as with Ollama |

A model must be able to use tools. How good the notes are depends on the model.

**Without the internet.** Install Ollama and get one model, once: `ollama pull gemma4:e2b-it-qat` (4.3 GB, licence Apache
2.0). This is not finished: in trials this small
model answered some questions well and left others without any answer. For real checking use a larger model. The app starts Ollama when you choose such a model. If
you start Ollama yourself, give it a large context (`OLLAMA_CONTEXT_LENGTH=32768`): its own choice is often 4,000 tokens,
and a paper of ten pages already needs 24,000.

The helper reads the paper and your words, so both go to the company that runs the model. A model on your own computer
keeps them there. A paper's helper gets only the tools of this program: no other files, no other programs, no web.

A key is kept in the settings folder of your account, readable only by you, and never in the knowledge folder.

## From the terminal

The same program is a command. It works in any folder, and everything lands in the one knowledge folder.

```bash
paperthread open paper.pdf --name "Smith 2020"    # copies the PDF into the library and shows it
paperthread topic "Linear algebra"
paperthread say papers/smith-2020 < words.txt    # passes on what you said somewhere else
paperthread list
paperthread engine                                # who helps, and what else is there
paperthread engine service http://localhost:11434/v1 gemma4:e2b-it-qat
paperthread --help
```

The knowledge folder is `knowledge` in your home folder. `--library` or the variable `PAPERTHREAD_LIBRARY` names another.
`settings.json` in it can also name a browser and a program for speech:
`{"browser": ["open", "-a", "Google Chrome", "{url}"], "speech": ["my-program", "{file}", "{language}"]}`.

Speech is written down by Whisper, an open model that is packed into the app. Your voice does not leave the computer, and
the recording is not kept.

## Build it

```bash
tools/fetch_pdfium.sh              # the PDF engine, once
tools/fetch_whisper.sh             # the speech model, once, 575 MB
cargo test
cargo install tauri-cli --version "^2" --locked
cd crates/app && cargo tauri build
```

`docs/maintaining.md` says where things live and how to add something. `docs/design.md` explains the decisions. `THIRD_PARTY.txt` holds the licences of the parts.

Please tell about problems under [Issues](https://github.com/deltabydelta/paperthread/issues). Do not put private notes there.

Its sister is [Talkthread](https://github.com/deltabydelta/talkthread), for dictation in any program.

## Licence

[MIT](LICENSE)
