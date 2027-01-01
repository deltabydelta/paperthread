# Changes

## 0.11.0 (2027-01-01)

- The button for Chrome and Brave is gone. Download a PDF as usual and choose it with "Open a file" or "+ Add". For the button,
  Paperthread put a small file into the folders of both browsers at every start, and the browser started the app. Security software
  can take that for unwanted software. Now Paperthread puts nothing there, and no browser can start it.
- If you had 0.8.0 or 0.9.0, run `paperthread disconnect` once. It removes that file and nothing else. Then remove "Import to
  Paperthread" on the page `chrome://extensions`.
- The start page and the README say what does not belong into Paperthread: patient data, unpublished work and confidential documents.

## 0.10.0 (2026-12-30)

- A dictionary inside the app, English to English and English to Chinese. Mark a word or a phrase, press Command and E or the right
  mouse button, and a small card explains it. It needs no internet and no model. "Ask Claude about this" on the card goes on to the
  helper, and one click hides the Chinese part.
- An edit mode with its own line of tools. The button "Edit" (before "Pen") opens it below the bar: pen, highlighter, text and eraser,
  with four colors for each. "Done", the button or Esc closes it. Without it the page is for reading as before: marked words are for
  questions, comments and links.
- The highlighter colors the words that your hand goes over, line by line. It makes no comment, no link and no question.
- Text: click on the page and type. A click on typed words changes them.
- H takes the highlighter. When words are marked already, it highlights them at once.
- The helper knows what you highlighted and typed, so you can say "explain what I highlighted".
- Highlighted and typed words move along when the paper gets another PDF, and undo works for all of it. The PDF itself is never changed.
- The button "Highlights" is now called "Note marks", because it is about the yellow marks of the notes and not about the highlighter.

## 0.9.0 (2026-12-30)

- Settings, with a key for nearly everything. Click a key and press the one you want instead. If something else had it, the page says
  so. The sign with the two sliders on the start page and beside a reading opens them, and so do Command and the comma.
- New keys: Command and L links the marked words to another sentence, Command and J asks about them, Command and D takes the pen,
  Command and 1 to 4 choose what the left side shows. The settings list them all, and the menus and buttons name their keys.
- Answers below your comments. Ask in the conversation whether your comments are right. The helper checks them against the paper and
  writes its answer on the page, right below each one: correct, partly correct or not correct, then why, with a link to the sentence.
  Your words stay as they are. A × removes an answer, and undo brings it back.
- Each comment shows its name, such as c2, like the notes do. When the helper writes c2 in the conversation, a click leads there.
- "Highlights" in the bar takes the yellow marks of the notes off the pages and brings them back, so that they are not in the way of
  your own comments. The links stay: a click on a fact still shows its sentence.
- The text of the notes always fits its panel. A paper with a long name made the lines wider than the panel, and they were cut off.
- When you give a paper another name, the notes show the new one at once.
- One undo takes back the change of a comment. Before, it took two, because the change was saved twice.
- The bar of the built in browser is seen whole. On the Mac the page covered its last line.
- A link that you choose while the PDF is still opening stays chosen. Before, the first link of the same note took its place.
- The button for Chrome and Brave now comes with the app. "Chrome and Brave" in the settings shows its folder and says what to do
  with it.
- Command and Enter saves a comment (Ctrl and Enter on Windows and Linux), and the button "Save" says so. Enter alone still saves, and
  Shift and Enter begins a new line.
- Esc cancels what is active, one thing at a time and the innermost first: a menu or a card, a link or a line of the pen while your hand
  is still down, a drag that marks words, the question whether to remove something, marked words, the pen, a chosen link.
- When you write Chinese or Japanese, an Esc that only gives up the word no longer throws the comment away.

## 0.8.0 (2026-12-30)

- A button for Chrome and Brave. Open a PDF in the browser, press the button, and it asks where the PDF should go: into a project
  that you have, or into a new one. It works where you are logged in, and Paperthread does not have to be open.
- A PDF from the browser gets the title that stands on its first page, and not a number such as "1412.6980".
- The app tells Chrome and Brave at every start where it is, so that the button finds it.
- The part that reads PDFs is now a fixed part of the Mac app. Before, the app unpacked it into a folder at the first start.

## 0.7.2 (2026-12-30)

- In a project with many papers, a click on a paper far down in the column no longer throws the list back to its beginning.

## 0.7.1 (2026-12-29)

- Undo and redo. Two arrows at the top, or Command and Z, and Shift, Command and Z. They work for comments, links and the pen.
- A link can be removed in four ways: right click on a linked sentence, click its line, press "Remove" in the Comments list, or undo.
  On the Mac the right click selected a word first, so "Remove this link" never came up.
- Marking words is exact. The page now knows where each word is printed, so a drag marks what it goes over. Two clicks mark a word,
  three mark a sentence, and a click with Shift marks on to there.
- The column of papers keeps still. A click no longer moves the other rows or the buttons at the top. With two or three papers on
  the screen, the papers that you click go into the same pane one after the other.
- The panel of references has a × and can always be closed, also when the paper on the screen has no references.
- "Import this PDF" in the built in browser works again for the next paper. It finds a PDF that a site shows inside its own page,
  and when an import does not work it ends and says why.

## 0.7.0 (2026-12-29)

- Comments on the page. Mark words and press Command and I, or right click and choose "Leave a comment". The page opens below the line
  and your words stand there. The helper reads them too. "Comments" on the left side lists them all.
- Links between sentences. Mark words and pull the round knob beside them to a sentence in another paper. A line joins the two, and
  a click on either one leads to the other.
- Up to three papers on the screen, side by side, above each other, or one large and two small.
- Main source, second and third paper: right click on a paper to give it one of these places. A button at the top brings you back
  to them, exactly where you were reading, after links have led you away.
- A pen. A line inside a paper is handwriting. A line from one paper to another links the two sentences. There is an eraser, and
  Command and Z takes the last line back.
- A column with all papers of the project on the right side, with "Papers" to show and hide it. "Hide notes" gives the whole window to
  the papers.
- "Replace with another PDF" in the right click menu of a paper. The paper keeps its place, its name, notes, comments and links, and
  what you marked moves to the same words. The old PDF is kept, so you can take it back.
- "Rename" in the right click menu of papers, projects and topics, on the start page and while you read.
- Your PDFs are never changed. Comments, links and ink are saved beside the copy in your library.

## 0.6.1 (2026-12-29)

- The helper knows which paper you have on the screen and begins with it. Name other papers, or say "all papers", when you want it
  to look further. It also looks further by itself when the paper on the screen does not have the answer.

## 0.6.0 (2026-12-29)

- "Open a folder" makes one project of all PDFs in a folder and in the folders inside it. You can also drop the folder on the
  page. The project has one conversation and one set of notes for all its papers.
- Each statement says which paper it rests on, and its link opens that paper at the sentence. When the papers do not say what
  you said, the note names the words that were searched and the papers that have them.
- The papers are tabs above the PDF. A project with more than eight shows a list that you can search. "+ Add" puts another paper into the
  project, and the × takes one out. It stays in your library.
- A PDF that cannot be read, such as a scan, is named with the reason, and the others open. Before more than 30 PDFs are added, the
  app asks.
- Opening the same folder again brings back the project and adds the papers that are new.
- From the terminal: `paperthread open <folder>`.

## 0.5.2 (2026-12-29)

- Enter sends what you wrote in the conversation. Shift and Enter make a new line.

## 0.5.1 (2026-12-28)

- Every note begins with its name, such as n7. It is the name that the helper writes in the conversation, so you find a note by
  scrolling as well as by its link. The names never change, also when a note is removed.
- A name in a capital, "N7", is a link too, because models write differently.

## 0.5.0 (2026-12-28)

- The left side has three buttons: "Notes", "Conversation" and "Both". The first two give the whole height to one part, "Both"
  shows them above each other as before. The choice is kept for every paper and topic, and each part keeps its place.
- A blue dot on a button says that something new came in the part that you do not see.
- What you press leads to the right part by itself: a note's name in the conversation and a marked sentence in the PDF open
  the notes, and a question about marked words opens the conversation.

## 0.4.2 (2026-12-28)

- "Open a file", "Choose a file" and "Add its file" open the file again when you take some seconds to find it. Before, the app
  forgot that it had asked, and nothing happened after the choice.

## 0.4.1 (2026-12-27)

- A paper that is put beside another one is fitted to the width that you see. Before, every tab made the bar above the paper
  longer, the bar pushed the paper over the edge of the window, and the page was fitted to that hidden width.
- The bar above the paper follows the window: tabs and buttons go to another row when there is no room, and none is hidden.
- "Your map" stays at the top left while you scroll through the notes.
- Pull the line above the conversation up or down to give it more or less room. The height is kept.
- The browser window looks words up in Google Scholar or in Google. You choose beside the address, and the choice is kept.

## 0.4.0 (2026-12-27)

- Not only PDFs: Word (.docx), PowerPoint (.pptx), Markdown and any text file open like a paper, with marks and links. The
  original is kept beside the PDF that is made from it.
- Paste or write a text in the app, and it becomes a paper of its own.
- "+ Add" beside the tabs puts something next to the paper you read: a file, a paper that is already in your library, a
  text that you paste, or one that you find on the web in the built in browser and import with one click. The start page
  has the same ways.
- A link between two papers counts for both. Open either one and the other lies beside it. Closing the tab ends the link
  on both sides, and both papers stay in the library.
- Linked papers are joined on the map, and the page of a paper names them.
- What the program says about a file that it cannot read stays on the page. Before, it was gone after two seconds.

## 0.3.0 (2026-12-26)

- Point at a citation in the PDF to see its reference with the abstract. Get the paper when it is free, and it opens
  beside the one you read, linked to the citation.
- "Import all references" gets every free paper of the list. For the others you keep the abstract and the address of
  their page, and a note says that they need a manual import.
- A browser window inside the app for papers behind a login. It sees the PDF of a page and imports it with one click.
- Mark words in the PDF and click with the right button: ask the model about them, or find their reference and link it.
- Load another PDF beside the one you read.
- Papers that cite each other are joined on the map. Papers that were only fetched wait in a folded list.
- Models of this computer (Ollama) are offered by name, work without the internet, and are started when you want one.
- The helper can read the papers that are linked to the open one, and quote them.
- The helper no longer answers the same words twice when it met them first in the notes.

## 0.2.0 (2026-12-26)

- Speech is written down by Whisper in place of Apple's recognition, on every system and still on your own computer.
- Silence and an empty recording give no words. Before, an empty recording never came to an end.
- A new version can be installed while the old one is open.

## 0.1.0 (2026-12-26)

The first version.

- Read a paper side by side with its notes; every statement is linked to its highlighted sentence.
- Talk about a topic without a paper, with books and papers whose titles are checked at their address.
- Ideas in your own words, linked and shown as a map.
- Type or speak.
- Claude, GPT, Gemini, any service with an OpenAI style address, or a model on your own computer.
