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

**The paper on the screen comes first.** The page sends with each message which paper was shown, and the helper begins with that
one. It looks further when the reader names other papers or asks about all of them, and when the paper on the screen does not
have the answer; then it says where the answer comes from. This is a rule in the helper's instructions and no filter in the
program: a filter would keep a helper from the paper that has the answer. It also saves time and money. Measured on
2026-12-29 with 42 published papers: about 24,000 tokens for an average paper, so 30 papers fill about 0.7 million of the one
million that Claude can hold, and all 42 nearly all of it.

**Comments, bridges and ink stay out of the PDF.** They stand in `remarks.json` and `ink.json` beside the copy of the paper, so they belong to
the paper and show in every reading that has it. A PDF that is written again could break, its checksum would change, and other
programs show comments in ways of their own. A bridge is stored once, at the paper where it began, like a link between two papers.

**Every change can be taken back.** The answer to each change names the order that undoes it, and that order is an ordinary change with an
answer of the same kind. So the page keeps two lists of orders and knows nothing about what they do. What was removed comes back with its
name, its time and its place among the others. It does not come back onto another PDF.

**The program says where a word is printed.** Until 0.7.0 the browser marked the words. It follows the letters of a stand in font that PDF.js
lays below the picture, and on a page 800 pixels wide these are 1 to 2 pixels off as a rule and up to 28 at the worst. Now the page asks for the words with their
places, the same that quotes are checked with, and marks whole words that a drag covers for at least about one letter
(`web/words.js`). A word that a line end cut in two is marked whole. Measured on 2026-12-29 in WebKit with drags over 180 phrases of 15 papers, against the
places that poppler reads: with the notes open 152 were marked exactly before and 179 after, on a wide page 159 and 179. The last one is a word that a
line end cuts in two. A marking stays on one page, because a comment does too.

**What the reader clicks through keeps still.** A row of the column is made once and only told what has changed, a long name has two lines at
most, and what changes with the paper has a place of one size in the bar. A tool that is of no use now is grey and does not disappear.

**A page opens for a comment.** The reader wanted their words in line with the text, as on paper with room between the lines. PDF.js
draws a page as one picture, so the picture is cut and drawn again in pieces, and the text that can be marked moves with it.
Where to cut is decided by the ink alone (`web/gaps.js`): PDFs do not say what a column is. In two columns only the one
with the comment moves, until something crosses both. Measured on 2026-12-29 with `tools/cuts.mjs`, every line of a page
cut once: eleven published papers, 11,597 cuts, no word torn from left to right. 40 cuts touch the tail of a letter where the
lines stand too close, and in one old journal 362 go through the sideways stamp in the margin. Six of the papers had not been
used while the rules were written.

**The reader says what the main source is.** A paper gets the place 1, 2 or 3 by hand and never from the program. When a link leads away,
the page remembers where every paper stood before the first jump, and one button brings all of it back. A link never takes
the place of the main source or of the paper that it starts from.

**Reading is how a page begins, editing is a mode.** A drag can mean two things: "I want to ask, comment or link these words", or
"color this". A drag with three fingers for the pen also reaches the program as an ordinary drag. So the page has two states. In
the reading mode, which needs no button, marked words are for questions, comments and links. In the edit mode the hand does what the
chosen tool does, and nothing else. Its tools have a line of their own, so nobody has to guess in which state the page is. Yellow
belongs to the notes and blue to the marking, so the highlighter has neither. A line of the pen that ends in another paper is meant
as a link, and leaves no ink.

**A dictionary before the model.** Who looks up a word wants the answer at once, also in a train, and for free. So the program
brings ECDICT (English to Chinese) and Open English WordNet along, 28 MB packed. Measured on 2026-12-30: they know 89.5 % of the words
that stand at least five times in 74 papers, and most of the others are names. For a sentence, or for what a word means in this paper, the card hands the words
on to the helper.

**Another PDF for the same paper.** The reader often has the abstract first and the full text later. Quotes, comments and ends
of bridges are looked up by their words in the new PDF. Boxes and ink have no words, so they go where the words around them
went, and only when two of these agree. What is not found keeps its old place and the checksum of its PDF, so that nothing is lost and
it comes back with the old PDF.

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

**The program leaves Chrome and Brave alone.** From 0.8.0 to 0.10.0 there was a button for both browsers. The browser started the program for
it (native messaging), and for that the app wrote a small file into the folders of both browsers at every start. A file that appears by
itself in the folder of a browser is what unwanted programs do, and security software can raise an alarm about it. So on 2027-01-01 the owner
took the button out of the app. `app/disconnect.rs` only removes the file that the earlier versions wrote.

Four ways to get a PDF from the browser were compared on that day. Mendeley's importer needs an account and a server on the web. Zotero's
connector speaks to a server on the computer, and its own documentation says that any web page can send requests there. Native messaging
needs the file. The fourth way is a button that only downloads the PDF, with the login of the reader (`chrome.downloads`), and the app takes
it from the folder of downloads. It needs no file in the folder of a browser, and the browser starts nothing. If the button comes back, it
comes back in this way, as an extension of its own from the Chrome Web Store.

**A PDF without a name can get its title from its first page.** The name of a downloaded PDF is often only a number. `core/title.rs` takes the
title that the file gives itself when the page has the same words, or else the largest letters. Tried on 2026-12-30 with 43
papers: 41 titles were right, one had letters that the file itself garbles, and one page prints its title no larger than its
text. That paper keeps the name of its file.

**A cited paper is read as a neighbour.** The helper can read and quote a paper that the open one cites, that cites it, or
that lies beside it. Everything else in the library stays closed to it.

**Models of this computer.** The program finds what Ollama has and brings no model along: people choose their own, and the
files are large. It starts Ollama only when the reader wants such a model, and ends only the one that it started.

**Ideas belong to the reader.** A helper proposes, the reader decides. The words of an idea must be the reader's own; the
program names words that they never used. Every link has a reason in one sentence. The map draws only such links, so a
line always means something.

**Plain files.** `papers/<name>/` holds `paper.pdf`, `reading.json`, `notes.json`, `talk.jsonl`, `sources.json` and
`cited.json` (the references that were looked up, the links to other papers, the papers that lie beside it, and the places 1 to 3).
`remarks.json` holds the comments and bridges of a paper, `ink.json` what was drawn, highlighted and typed on it, and `remarks.md` is the page for people. `replaced-1.pdf` and so on are PDFs that it had before.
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
| Everything except the last five, with format and lints | `tools/check.sh [folder for pictures]` |
| Rules, program, tools, services (stand ins) | `cargo test` |
| Pages in a real browser without a window | `node tools/pages.mjs [folder for pictures]` |
| Layout of the map, the cuts for comments, the words of a drag | `node --test tools/layout.test.mjs tools/gaps.test.mjs tools/words.test.mjs` |
| What a reader does with papers: comments, links, pen, places | `node tools/papers.mjs [folder for pictures]` |
| Nothing moves under the hand: column, bar, panes, panel of references | `node tools/steady.mjs [folder for pictures]` |
| The same in the engine of the Mac app | `node tools/webkit.mjs [folder for pictures]` |
| The cuts for comments on real papers | `node tools/cuts.mjs <folder with PDFs>` |
| Marking words on real papers | `node tools/drags.mjs <folder with PDFs> [page]` |
| The built in browser in the hidden window | `python tools/browser.py [address of a page]` |
| Quotes copied from the printed text are found again | `cargo run --release -p paperthread-core --example roundtrip -- *.pdf` |
| Text and places against poppler | `python tools/referee.py <folder with PDFs>` |

Against poppler, 2026-12-26, 43 papers, 500 short passages from each: 20,824 of 21,500 were found with the same words at
the same place, 165 with other letters (mostly signs in formulas), 54 with another box, and 457 were not found. In the
samples that were looked at, those were table cells, formulas, and words that poppler had joined across a break. A quote
that is not found is refused, and the helper takes another one.

Copied from the program's own printed text, 56,468 passages from the same papers were looked for again and all were found.
Passages that begin or end at a dash are left out, because a dash can be the middle of a broken word.
