# Design

What was decided, and why. Change this file together with the program.

## What it is for

A person reads a paper and says what they took from it. A model checks each point against the paper and shows what was
missed. The evidence is visible: each statement leads to its sentence in the raw PDF. What the person has understood
becomes their own knowledge base, which grows with everything they read.

## The parts

```
        window (Tauri)  or  a browser
                 |
     local pages (axum, 127.0.0.1)  ----  starts and watches one helper for each reading
                 |                                     |
         crates/core: all rules                 a model, through
                 |                                tools (MCP), commands, or its address
     the knowledge folder: plain files  <--------------+
```

- **The core knows the rules and no model.** A note is saved only when each of its quotes is found in the PDF. That check
  is code, so it holds for a strong model and for a weak one.
- **The helper and the pages meet only in the files.** Each change is made under a lock and written in one step. The
  program can end at any time without losing words.
- **One binary.** It is the window, the pages, the command and the tools for the model. The PDF engine and the pages are
  packed inside it. The speech model lies beside it in the app, because it is large.

## Decisions

**Rust with a window from the system (Tauri).** One file to install and no Python or Node to bring along. The compiler
finds many mistakes early. The price is slower writing and fewer scientists who can read the code. The visible part stays
plain HTML and JavaScript without a build step.

**PDFium reads the text, PDF.js shows the page.** The program compares its text with an independent reader (poppler)
through `tools/referee.py`. The last result stands below.

**Every document becomes a PDF.** Quotes, boxes, marks and the check of a note know only pages of a PDF, so one step at the
door (`core/convert.rs`) gives Word, PowerPoint, Markdown and text files all of it at once. The original is kept, and its
checksum tells whether a file is there already, because a conversion does not give the same bytes twice. The converters are
Rust libraries (office2pdf, markdown2pdf), so nobody needs Office. LibreOffice was tried on 2026-12-27: it placed formulas inside a
line better, but it lost a Chinese line and is far too large to bring along. Seen in trials with office2pdf 0.12.1: slides come out well; in Word files a formula inside a
line moves below its paragraph, and a box that is not ticked can look ticked. A Markdown file could name any picture of this
computer, and the text would then go to a model, so no picture is read.

**A link between two papers is stored once and read from both sides.** It stands in the `cited.json` of the paper where it
was made. Writing it twice would mean two files that can disagree. Taking it away looks at both.

**A folder of PDFs becomes a project.** A project is a reading like a paper or a topic, with one conversation, one set of notes and one
helper. It has no PDF. Its papers are papers of the library like all others, and the project only names them, so a paper can
be in two projects, keeps its own notes, and is stored once. Every quote in a project says which paper it comes from, and the
program refuses one that does not. The helper cannot read thirty papers at once, so it gets two tools for a project: a list of
the papers with their first words, and a search that says in which papers and on which pages a word stands. It then reads
what it needs. The same folder opened again finds its project by the title and a paper that both have, and adds what is new.
The page sends one file after the other, so the reader sees how far it is, and a scan stops nobody: it is named with the
reason. More than 30 PDFs are only added after a question, because a folder is quickly chosen by mistake. Papers that came
with a folder and were never read alone are kept off the map and folded in the list, as fetched references are.

**Whisper writes down speech, on this computer.** The first version used Apple's recognition. It wrote "mint pomer pressure"
for "mean pulmonary pressure", and it hung on an empty recording. Compared on 2026-12-26 with 144 recordings, 6 sentences
from the field spoken by 12 machine voices, with and without background noise. Six of the voices belong to other languages
and barely speak English, so the total is a hard test and not what a person will see:

| | All | The six English voices |
|---|---|---|
| Apple | 39.5 % of the words wrong | 9.8 % |
| Whisper small.en | 29.8 % | 3.6 % |
| NVIDIA Parakeet v2 | 27.5 % | 2.9 % |
| **Whisper large v3 turbo, with time marks** | **12.9 %** | **3.1 %** |

Without time marks it repeated one sentence over and over in one recording. A hint with words
from the paper is not used. A short hint helped with abbreviations (mPAP was right in 11 of 12 recordings in place of 7),
but the total was no better (13.8 %), and one recording of 110 seconds got worse (8.8 % in place of 4.2 %). In silence Whisper makes up "Thank
you.", so a small detector (Silero) listens first. No recording of a person was part of the comparison.

**Pages on a local port, not inside the window only.** The same pages work in a browser, and the tests can drive them.
Everything asks for a key that is made at each start, and the address is answered only for this computer's own name. A
page from the internet therefore cannot read or change anything.

**The model gets tools, not a shell.** The first version let the model run this program as a command. Claude Code refused
exactly the commands that carry notes, because JSON in a shell command looks dangerous. Tools (Model Context Protocol)
have no such problem, are the same for Claude, GPT and Gemini, and leave the model without any other power. A PDF is a
stranger's text and could try to give orders; a paper's helper can do nothing but write notes about that paper. The
commands stay for people and for a chat that wants to help by hand.

**A model can also be just an address.** `service.rs` keeps the conversation itself, in the form that OpenAI began and
nearly every service and local program answers.

**The reader goes first.** The program refuses `missed` and `summary` notes until the reader has said something, unless
they asked for an overview.

**References come from the program, not from the model.** Code reads the list of references and the citations from the
PDF. Public registers (Crossref, Europe PMC, arXiv, PLOS) name the work, and a match is kept only when title, author and
year agree with the words of the entry. No model takes part, so it costs nothing and nothing is made up. Tried on
2026-12-26 with three papers and 172 references: 163 were recognised, and in the lists no wrong match was seen. 36 papers were free and
came by themselves, 29 were free but their sites hand them only to people.

**A site's check for people is respected.** Where a site turns programs away, the program does not try to get around it.
The reader goes there in the built in browser, with their own login where one is needed, and imports the PDF with one
click. The page itself hands the file over, because a download by the system comes without the cookies of the login.
That browser has a store of its own, sees nothing of this program, and cannot open its pages.

**A cited paper is read as a neighbour.** The helper can read and quote a paper that the open one cites, that cites it, or
that lies beside it. Everything else in the library stays closed to it.

**Models of this computer.** The program finds what Ollama has and brings no model along: people choose their own, and the
files are large. It starts Ollama only when the reader wants such a model, and ends only the one that it started.

**Ideas belong to the reader.** A helper proposes, the reader decides. The words of an idea must be the reader's own; the
program names words that they never used. Every link has a reason in one sentence. The map draws only such links, so a
line always means something.

**Plain files.** `papers/<name>/` holds `paper.pdf`, `reading.json`, `notes.json`, `talk.jsonl`, `sources.json` and
`cited.json` (the references that were looked up, the links to other papers, and the papers that lie beside it).
A paper that was made from another kind of file has that file as `original.docx`, `original.md` and so on.
`projects/<name>/` holds the same without `paper.pdf`, and its `cited.json` names its papers.
`ideas/<name>.json` holds an idea. Beside them the program writes Markdown for people and for other programs. The same
file is recognised by its checksum, so opening it again brings the notes back.

**A helper waits up to 30 minutes, then ends.** Being woken for nothing costs money. Its tool `wait` therefore answers
only when there are words or when the time is over. A new helper reads the notes and goes on when the reader returns.

## Who can see what

| Data | Where it goes |
|---|---|
| Papers, notes, ideas | the knowledge folder, and the model that you chose |
| Your voice | written down on the Mac itself, then deleted |
| Key of a service | your account's settings folder, mode 600, sent only over https or to this computer |
| Titles of sources | Crossref and the address of the source, to check that it exists |
| References that you look up | the registers get the words of the reference, nothing about you |
| Sites in the built in browser | the sites themselves, as in any browser |

## Tests

| Check | Command |
|---|---|
| The next three together, with format and lints | `tools/check.sh [folder for pictures]` |
| Rules, program, tools, services (stand ins) | `cargo test` |
| Pages in a real browser without a window | `node tools/pages.mjs [folder for pictures]` |
| Layout of the map | `node --test tools/layout.test.mjs` |
| The built in browser in the hidden window | `python tools/browser.py [address of a page]` |
| Quotes copied from the printed text are found again | `cargo run --release -p paperthread-core --example roundtrip -- *.pdf` |
| Text and places against poppler | `python tools/referee.py <folder with PDFs>` |

Against poppler, 2026-12-26, 43 papers, 500 short passages from each: 20,824 of 21,500 were found with the same words at
the same place, 165 with other letters (mostly signs in formulas), 54 with another box, and 457 were not found. In the
samples that were looked at, those were table cells, formulas, and words that poppler had joined across a break. A quote
that is not found is refused, and the helper takes another one.

Copied from the program's own printed text, 56,468 passages from the same papers were looked for again and all were found.
Passages that begin or end at a dash are left out, because a dash can be the middle of a broken word.
