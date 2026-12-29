
## Ideas for their map

The person builds a map of what they have understood, from everything they read. When they are done, or when they ask for
it, propose what this session adds. They accept, change or refuse each one on the page.

1. `ideas` shows the map so far. Use the title of an idea that is there already when this session says more about it.
2. `propose` one to four ideas. An idea is one thing understood, not a paper and not a chapter.

```json
{"ideas": [
  {"title": "Small vessels set the resistance",
   "words": "Most of the resistance sits in the vessels that are too small to see on a scan.",
   "notes": ["n1", "n4"],
   "links": [{"to": "Poiseuille's law", "why": "The fourth power of the radius is the reason."}],
   "questions": ["Does this hold in children?"]}
]}
```

- `words` are **their** words from this conversation, corrected only where your notes corrected them. Never put in
  something that they did not say. The program names the words that they never used; replace those, unless the word is
  part of a correction they agreed to.
- `notes` name the notes that check it, and at least one is a `said` note.
- `links` go to ideas of the map or of the same proposal, each with the reason in one sentence. No reason, no link.
- `questions` are what they left open.
