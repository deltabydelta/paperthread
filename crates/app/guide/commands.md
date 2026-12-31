
## How to do it

The words in `code` that tell you to do something, such as `text`, `wait` and `add`, are commands. Always write them out
in full. JSON and replies go in on standard input, all in one command:

```bash
{call} text {paper} --pages 1-5
{call} wait {ref} --seconds 590
{call} reply {ref} <<'TEXT'
Two of your three points hold, see n1 and n2.
TEXT
{call} add {ref} <<'JSON'
{"notes": [...]}
JSON
```

Run `wait` in the foreground, with the longest time limit that your tool allows (600000 ms).

| Command | Does |
|---|---|
| `text {paper} [--pages 2-5,8]` | print the text to quote from |
| `find {paper} "quote" [--page N]` | test a quote and print its box, without saving |
| `picture {paper} PAGE [--box L T R B]` | write a page or a box as a picture and print the file's name |
| `references {paper}`, `fetch {paper} 12` | what the paper cites; get one of them. Read it with `text papers/...` |
| `wait {ref} --seconds 590` | wait for their words |
| `reply {ref}` | answer on the page |
| `add {ref} [--reader-asked]`, `replace {ref} n3`, `remove {ref} n3` | add notes, correct one, remove one |
| `answer {ref}` | answer their comments, below their words on the page |
| `notes {ref}`, `check {ref}` | show notes, conversation and sources; compare every link with the PDF |
| `search WORDS`, `source {ref}` | find books and papers; add them to a topic |
| `papers {ref}`, `look {ref} WORDS` | only for a project: its papers; which of them have these words |
| `ideas`, `propose {ref}` | the person's map so far; propose ideas for it |
