# Paperthread

Read a paper, say in your own words what you took from it, and see each point checked against the paper. What you have
understood becomes a map of linked ideas.

[![A short film of Paperthread: a reader says what they took from a paper, each point is checked, and the ideas join a map](docs/pictures/film.webp)](docs/pictures/film.mp4)

*The program in the film and the pictures is real. The papers, the reader and the answers are invented. Click the film for a sharper version.*

## What it does

You go first. The helper is an AI model that you choose, and it says nothing about the content until you have said what you took
from the paper. Then it checks your points one by one.

Your points and its answers are on the left, and the PDF is on the right. A line runs from each statement to the sentence that
supports it. The program itself looks for every quote in the PDF and refuses one that is not there, whichever model wrote it.

![A paper with checked points beside it](docs/pictures/reading.png)

When you are done, the helper proposes a few ideas in your words. You keep, change or drop each one. The ideas you keep link to
each other and to the papers they came from.

![The map of ideas](docs/pictures/map.png)

A folder of PDFs opens as one project. You talk about all of its papers in one conversation, and each statement says which paper
it comes from. This helps with questions such as where two papers disagree. The model begins with the paper on your screen, and
looks at others when you name them, when you say "all papers", or when the open one does not have the answer.

![A project with two papers: each statement leads to its sentence in one of them](docs/pictures/project.png)

### Several papers at once

Up to three papers stand on the screen together. You can link a sentence of one paper with a sentence of another, and a click on
either one leads to the other. Give your most important papers the places 1, 2 and 3, and one button brings you back to them, exactly
where you were reading.

You can write on the pages too. Mark words and press Command and I: the page opens below the line and your comment stands there.
Ask in the conversation whether your comments are right. The helper then writes its answer below each one, with a link to the
sentence in the paper, and leaves your words as they are.

"Edit" opens a line of tools for plain marks, as in other PDF readers: a pen, a highlighter, typed text and an eraser. With the pen
you can also link two papers with one line. You can undo every step, and the PDF itself is never changed. The yellow marks of the
checked points can be switched off, so that your own marks have the page to themselves.

![Two papers side by side: a line joins two sentences. A comment stands between the lines, with the answer of the helper below it](docs/pictures/together.png)

### From your browser

Download the PDF as usual. Then choose it with "Open a file" on the start page or with "+ Add" beside a paper, or drop it on the page.
Paperthread has no button in your browser. It puts nothing into the folders of your browsers, and no browser can start it.

### And also

- point at a citation to see its reference and abstract. Free papers are fetched and open beside the one you are reading. For the
  others there is a browser window with an import button, where you use your own login.
- link any two papers of your library, so that each one opens beside the other.
- mark words in the PDF and ask about them with a right click.
- look up a word or a phrase, in English and in Chinese. The dictionary is part of the app and needs no internet and no model.
- replace the PDF of a paper, for example when you only had the abstract. Your comments, links and notes move to the same words.
- choose your own keys. Nearly everything has one, and the settings list them.
- explain a topic without a paper, such as linear algebra. The helper checks what you said and finds books and papers for it.
- open Word, PowerPoint, Markdown and plain text files, or paste a text.

Everything is in one folder, with a copy of every paper. The notes are text files that other programs, such as Obsidian, can
open.

## How it works

```mermaid
flowchart LR
  you["You say what you took<br>from the paper"] --> helper["The helper reads the paper<br>and checks each point"]
  helper --> found{"Is the quote<br>in the PDF?"}
  found -- "no: refused" --> helper
  found -- "yes" --> kept["A note, with a line<br>to its sentence"]
  kept --> map["You keep what you understood<br>on your map"]
```

## Install

You need a Mac with Apple silicon (M1 or newer) and macOS 13 or newer. With Homebrew:

```bash
brew install --cask deltabydelta/tap/paperthread
```

Without Homebrew, download
[Paperthread.dmg](https://github.com/deltabydelta/paperthread/releases/latest/download/Paperthread.dmg), open it, and drag
Paperthread to Applications.

The code is also written for Windows and Linux, but nobody has built or tried it there yet.

### If you had 0.8.0 or 0.9.0

These versions had a button for Chrome and Brave, and they put a small file into the folders of both browsers at every start. The button is
gone, and the file does nothing any more. To remove it, run `paperthread disconnect` once. If the terminal does not know the command, use
`/Applications/Paperthread.app/Contents/MacOS/paperthread disconnect`. Then remove "Import to Paperthread" on the page `chrome://extensions`.

### The first start

Paperthread has no paid Apple signature, so macOS blocks it once and says that it could not check the app.

1. Open Paperthread and close the message with "Done".
2. Open System Settings, then Privacy & Security, and scroll down to Security.
3. Click "Open Anyway" and confirm. The button stays for about an hour after the first try.

## Choose your model

Pick one in the list "Who helps you" on the start page. The model must be able to use tools, and a better model writes better
notes.

| Choice | What you need | Tested? |
|---|---|---|
| Claude | [Claude Code](https://claude.com/claude-code), signed in | yes, with real papers |
| GPT | [Codex CLI](https://github.com/openai/codex), signed in | no, written from its documentation |
| Gemini | [Gemini CLI](https://github.com/google-gemini/gemini-cli), signed in | partly: it finds the tools, but a whole reading was not tried |
| A model on this computer | [Ollama](https://ollama.com) with a model that can use tools | yes, with Gemma 4, the smallest and the 26B |
| Any service with an OpenAI style address | its address, the name of the model and usually a key | not with a real service, but it works the same way as Ollama |

### Without the internet

Install Ollama and get a model once: `ollama pull gemma4:e2b-it-qat` (4.3 GB, licence Apache 2.0). This part is not finished. In
trials this small model answered some questions well and gave no answer to others, so use a larger one for real checking.

Paperthread starts Ollama when you choose such a model. If you start Ollama yourself, give it a large context
(`OLLAMA_CONTEXT_LENGTH=32768`). Its own choice is often 4,000 tokens, and a paper of ten pages already needs 24,000.

## Privacy

Use Paperthread for published papers. Keep patient data, unpublished work and confidential documents out of it.

The helper reads the paper and your words, so both go to the company that runs the model. With a model on your own computer they
stay there. While it reads a paper, the helper can use only the tools of this program. It cannot open other files, start programs
or search the web.

Your key is kept in the settings folder of your account, where only you can read it, and never in the knowledge folder.

You can speak instead of typing. Whisper, an open model inside the app, writes it down. Your voice does not leave the computer,
and the recording is not kept.

## Limits

- Word, PowerPoint and Markdown files can look different from the original. For example, a formula inside a line of a Word file
  moves below its paragraph. If a text has many formulas, export it as a PDF and open that.
- Pictures in a Markdown file are not shown.
- Comments, links, highlights and ink show only in Paperthread, because the PDF stays as it is.
- The dictionary explains words and fixed phrases, not whole sentences. For a sentence, ask the helper.
- A folder brings in its PDFs only. A scanned PDF needs text recognition first, and the app names each one that it cannot read.

Found a problem? Open an [issue](https://github.com/deltabydelta/paperthread/issues), but leave private notes out of it.

## From the terminal

The app is also a command. It works in any folder and always uses the same knowledge folder.

```bash
paperthread open paper.pdf --name "Smith 2020"    # copies the PDF into the library and shows it
paperthread open tea-papers                       # a folder: all its PDFs become one project
paperthread topic "Linear algebra"
paperthread say papers/smith-2020 < words.txt    # passes on what you said somewhere else
paperthread list
paperthread engine                                # who helps, and what else is there
paperthread engine service http://localhost:11434/v1 gemma4:e2b-it-qat
paperthread --help
```

The knowledge folder is `knowledge` in your home folder. To use another one, pass `--library` or set `PAPERTHREAD_LIBRARY`. Its
`settings.json` can also name a browser and a program for speech:
`{"browser": ["open", "-a", "Google Chrome", "{url}"], "speech": ["my-program", "{file}", "{language}"]}`.

## Build it yourself

```bash
tools/fetch_pdfium.sh              # the PDF engine, once
tools/fetch_whisper.sh             # the speech model, once, 575 MB
tools/fetch_dictionary.sh          # the dictionary, once, 78 MB, needs Python
cargo test
cargo install tauri-cli --version "^2" --locked
cd crates/app && cargo tauri build
```

`docs/maintaining.md` says where things are and how to add something, and `docs/design.md` explains the decisions. The dictionary
comes from [ECDICT](https://github.com/skywind3000/ECDICT) and
[Open English WordNet](https://github.com/globalwordnet/english-wordnet). All licences are in `THIRD_PARTY.txt`.

I also make [Talkthread](https://github.com/deltabydelta/talkthread), a dictation app for any program.

## Licence

[MIT](LICENSE)
