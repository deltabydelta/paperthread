# Changes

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
