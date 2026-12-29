"""Side by side paper reader: plain language notes linked to exact places in the raw PDF.

Every statement about the paper carries a quote. The quote must be found in the PDF, or nothing is
saved. Quotes are compared letter by letter after typography is evened out (dash and quote styles,
line breaks, hyphens inside words); numbers, signs and symbols must agree.

Needs Python 3.9 or later and poppler (pdftotext, pdftoppm, pdfinfo). No Python packages.
Run `python reader.py --help` for the commands.
"""
import argparse
import contextlib
import datetime
import fcntl
import hashlib
import html
import http.server
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata
import urllib.parse
import urllib.request
import uuid
import webbrowser
from collections import Counter
from pathlib import Path

VIEWER = Path(__file__).resolve().parents[1] / "viewer"
FIRST_PORT, PORTS_TO_TRY = 8790, 40
LOOSE_ENDS = ",;:-"       # signs that belong to what follows a quote
MIN_QUOTE_WORDS = 5
MIN_BOX_POINTS = 8

KINDS = ("said", "missed", "question", "summary")
VERDICTS = ("correct", "partly", "wrong", "not_in_paper")
NOTE_FIELDS = {"kind", "heading", "verdict", "points", "searched"}
POINT_FIELDS = {"text", "quotes", "boxes", "outside"}


class ReaderError(Exception):
    """A problem the person or the assistant can fix; shown without a traceback."""


class LinkError(ReaderError):
    """A quote or box that cannot be tied to the PDF."""


class NoteError(ReaderError):
    """A note that breaks a rule of the reading page."""


class TalkError(ReaderError):
    """Words that cannot be sent."""


def do_all(jobs):
    """Run every job and return the results, or report all their problems at once."""
    results, problems = [], []
    for job in jobs:
        try:
            results.append(job())
        except ReaderError as problem:
            problems.append(problem)
    if problems:
        raise type(problems[0])("\n".join(map(str, problems)))
    return results


# ------------------------------------------------------------------------------ text comparison

DASHES = dict.fromkeys(map(ord, "­‐‑‒–—―−﹣－"), "-")
QUOTES = {**dict.fromkeys(map(ord, "‘’‚′ʼ`"), "'"),
          **dict.fromkeys(map(ord, "“”„″"), '"')}
EVEN = {**DASHES, **QUOTES}
SIGNS = "-<>=≤≥±~≈"


def even_out(text):
    """Same characters for the same meaning: ligatures, dashes, quotes, case; no accents or spaces."""
    text = unicodedata.normalize("NFKD", text.translate(EVEN)).translate(EVEN).lower()
    return "".join(c for c in text
                   if not c.isspace() and unicodedata.category(c) not in ("Mn", "Cf"))


def comparable(words):
    """The characters that must agree, and for each one the index of its word.

    A hyphen between two letters is dropped, because a line break adds one ("re-" + "modeling").
    Every other sign stays, so 1.5 never equals 15 and -0.5 never equals 0.5.
    """
    chars, owner = [], []
    for i, word in enumerate(words):
        for c in even_out(word):
            chars.append(c)
            owner.append(i)
    keep = [not (c == "-" and 0 < k < len(chars) - 1 and chars[k - 1].isalpha() and chars[k + 1].isalpha())
            for k, c in enumerate(chars)]
    return ("".join(c for c, k in zip(chars, keep) if k), [o for o, k in zip(owner, keep) if k])


def bare(word):
    return even_out(word).strip(".,;:()[]'\"")


def loose(text):
    return "".join(c for c in even_out(text) if c.isalnum())


NUMBER_WORDS = {w: str(n) for n, w in enumerate(
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen "
    "sixteen seventeen eighteen nineteen twenty".split()) if w != "one"}   # "one" is rarely a count


def numbers_in(text):
    found = set(re.findall(r"\d+(?:\.\d+)?", text.replace(",", "")))
    return found | {NUMBER_WORDS[w] for w in re.findall(r"[a-z]+", text.lower()) if w in NUMBER_WORDS}


def numbers_missing(statement, evidence):
    """Numbers of the statement that no number in the evidence equals or rounds to."""
    printed = [float(n) for n in numbers_in(evidence)]
    missing = []
    for number in sorted(numbers_in(statement)):
        half = 0.5 * 10 ** -len(number.partition(".")[2])
        if not any(abs(float(number) - n) <= half + 1e-9 for n in printed):
            missing.append(number)
    return missing


# ------------------------------------------------------------------------------ reading the PDF

def poppler(tool, *args):
    if not shutil.which(tool):
        raise ReaderError(f"{tool} is missing. Install poppler (Mac: brew install poppler, "
                          "Linux: apt install poppler-utils).")
    done = subprocess.run([tool, *map(str, args)], capture_output=True)
    if done.returncode:
        raise ReaderError(f"{tool} failed: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout.decode("utf-8", errors="replace")


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_words(pdf):
    """Page sizes and every word with its box, in points from the top left of the visible page."""
    pdf = Path(pdf).resolve()
    raw = poppler("pdftotext", "-cropbox", "-bbox-layout", pdf, "-")
    info = poppler("pdfinfo", "-f", 1, "-l", 10 ** 6, pdf)
    turn = {int(p): int(r) for p, r in re.findall(r"^Page\s+(\d+) rot:\s+(\d+)", info, re.M)}
    pages, words, line, block = [], [], 0, 0
    token = re.compile(r'<page width="([\d.]+)" height="([\d.]+)"|(<block )|(<line )|'
                       r'<word xMin="([-\d.]+)" yMin="([-\d.]+)" xMax="([-\d.]+)" yMax="([-\d.]+)">(.*?)</word>',
                       re.S)
    for m in token.finditer(raw):
        if m.group(1):
            w, h = float(m.group(1)), float(m.group(2))
            if turn.get(len(pages) + 1, 0) % 180 == 90:   # poppler prints the unturned size
                w, h = h, w
            pages.append([w, h])
        elif m.group(3):
            block += 1
        elif m.group(4):
            line += 1
        else:
            text = html.unescape(m.group(9))
            if text.strip():
                words.append([len(pages), *(float(m.group(k)) for k in (5, 6, 7, 8)), text, line, block])
    return {"pages": pages, "words": words}


class PaperText:
    """The words of one PDF, searchable by exact quote."""

    def __init__(self, data):
        self.pages, self.words = data["pages"], data["words"]
        self.chars, self.owner = comparable([w[5] for w in self.words])
        self.vocabulary = {bare(w[5]) for i, w in enumerate(self.words) if not self.split_word(i)}

    def split_word(self, i):
        """True when word i is the second half of a word that a line end cut in two."""
        if i == 0 or self.words[i][6] == self.words[i - 1][6]:
            return False
        left, right = self.words[i - 1][5].translate(DASHES), self.words[i][5]
        return len(left) > 1 and left[-1] == "-" and left[-2].isalpha() and right[:1].isalpha()

    def real_hyphen(self, left, right):
        """Is the hyphen part of the word ("post-" + "intervention") or only of the line end ("simu-" + "lated")?

        The paper's own spelling elsewhere decides. Without it, two whole words keep their hyphen.
        """
        if bare(left[:-1] + right) in self.vocabulary:
            return False
        return (bare(left + right) in self.vocabulary or not right[0].islower()
                or (bare(left[:-1]) in self.vocabulary and bare(right) in self.vocabulary))

    # -- text for reading
    def display(self, first, last):
        """The PDF's own text of a run of words, with words split over two lines joined again."""
        out = ""
        for i in range(first, last + 1):
            text = unicodedata.normalize("NFC", self.words[i][5].translate(DASHES))
            for ligature in "ﬀﬁﬂﬃﬄ":
                text = text.replace(ligature, unicodedata.normalize("NFKD", ligature))
            if i > first and self.split_word(i):
                out = (out if self.real_hyphen(out.rsplit(" ", 1)[-1], text) else out[:-1]) + text
            else:
                out += (" " if out else "") + text
        return out

    def page_text(self, page):
        rows, last = [], None
        for w in self.words:
            if w[0] != page:
                continue
            if last is None or w[7] != last[7]:
                rows.append("\n" + w[5] if rows else w[5])
            elif w[6] != last[6]:
                rows.append(w[5])
            else:
                rows[-1] += " " + w[5]
            last = w
        return "\n".join(rows)

    # -- finding a quote
    def matches(self, quote, page=None):
        """Runs of words (first, last) that equal the quote and start and end at whole words."""
        wanted = comparable([quote])[0]
        found, at = [], self.chars.find(wanted) if wanted else -1
        while at >= 0:
            first, last = self.owner[at], self.owner[at + len(wanted) - 1]
            before = after = ""
            k = at - 1
            while k >= 0 and self.owner[k] == first:
                before, k = self.chars[k] + before, k - 1
            k = at + len(wanted)
            while k < len(self.chars) and self.owner[k] == last:
                after, k = after + self.chars[k], k + 1
            cut = any(c.isalnum() for c in before + after) or (wanted[0].isdigit() and before[-1:] in SIGNS and before)
            if not cut and (page is None or self.words[first][0] == page):
                found.append((first, last))
            at = self.chars.find(wanted, at + 1)
        return found

    def nearest(self, quote):
        """The passage that shares most words with a quote that was not found."""
        wanted = Counter(filter(None, (loose(w) for w in quote.split())))
        size = max(sum(wanted.values()), 1)
        have, score, best = Counter(), 0, (0, 0)
        tokens = [loose(w[5]) for w in self.words]
        for i, t in enumerate(tokens):
            have[t] += 1
            score += t in wanted and have[t] <= wanted[t]
            if i >= size:
                old = tokens[i - size]
                score -= old in wanted and have[old] <= wanted[old]
                have[old] -= 1
            if score > best[0]:
                best = (score, i)
        if best[0] < 0.4 * size:
            return None
        last = min(best[1] + 3, len(self.words) - 1)
        first = max(best[1] - size - 2, 0)
        return self.words[best[1]][0], self.display(first, last)

    def rects(self, first, last):
        """One box per printed line, as fractions of the page from its top left corner."""
        page, lines = self.words[first][0], {}
        for w in self.words[first:last + 1]:
            if w[0] == page:
                box = lines.setdefault(w[6], list(w[1:5]))
                box[:] = min(box[0], w[1]), min(box[1], w[2]), max(box[2], w[3]), max(box[3], w[4])
        w, h = self.pages[page - 1]
        return [[round(b[0] / w, 5), round(b[1] / h, 5), round(b[2] / w, 5), round(b[3] / h, 5)]
                for b in lines.values()]

    def count(self, term):
        key, chars, owner = loose(term), [], []
        for i, w in enumerate(self.words):
            for c in loose(w[5]):
                chars.append(c)
                owner.append(i)
        text, pages, n = "".join(chars), set(), 0
        at = text.find(key) if key else -1
        while at >= 0:
            n += 1
            pages.add(self.words[owner[at]][0])
            at = text.find(key, at + len(key))
        return n, sorted(pages)


# ------------------------------------------------------------------------------ one paper's folder

def printed_part(label):
    return label.split(",")[0]


def write_json(path, data):
    temporary = Path(str(path) + ".tmp")
    temporary.write_text(json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
    os.replace(temporary, path)


def slugify(name):
    text = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", text).strip("-")[:60].strip("-") or "paper"


def create_session(pdf, project, name=None):
    """Open a paper in <project>/reading/<name>/, or return the folder it already has."""
    pdf, project = Path(pdf).expanduser().resolve(), Path(project).resolve()
    if not pdf.is_file():
        raise ReaderError(f"There is no file {pdf}")
    if pdf.read_bytes()[:1024].find(b"%PDF") < 0:
        raise ReaderError(f"{pdf.name} is not a PDF")
    root, digest = project / "reading", sha256(pdf)
    known = [(f.parent, json.loads(f.read_text(encoding="utf-8"))) for f in sorted(root.glob("*/paper.json"))]
    for folder, old in known:                                     # the same paper, whatever name it was opened under
        if old["sha256"] == digest:
            if name and name != old["title"]:
                write_json(folder / "paper.json", {**old, "title": name})
            return Session(folder)
    for folder, old in known:                                     # the same file with new content: check reports it
        if (folder / old["pdf"]).resolve() == pdf:
            return Session(folder)
    slug = base = slugify(name or pdf.stem)
    k = 1
    while (root / slug / "paper.json").exists():
        k += 1
        slug = f"{base}-{k}"
    data = read_words(pdf)
    if len(data["words"]) < 5:
        raise ReaderError(f"{pdf.name} has no readable text. It is probably a scan and needs text "
                          "recognition (OCR) before statements can be linked to it.")
    folder = root / slug
    folder.mkdir(parents=True, exist_ok=True)
    if project in pdf.parents:
        where = os.path.relpath(pdf, folder)
    else:
        shutil.copyfile(pdf, folder / "paper.pdf")
        where = "paper.pdf"
    write_json(folder / "words.json", {"sha256": digest, **data})
    write_json(folder / "paper.json", {"title": name or pdf.stem, "pdf": where, "sha256": digest,
                                       "pages": len(data["pages"]), "opened": now()})
    return Session(folder)


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


class Session:
    """One paper, its text and its notes."""

    def __init__(self, folder):
        self.dir = Path(folder)
        try:
            self.paper = json.loads((self.dir / "paper.json").read_text(encoding="utf-8"))
        except FileNotFoundError:
            raise ReaderError(f"No opened paper in {self.dir}. Use the open command first.") from None
        self.pdf = (self.dir / self.paper["pdf"]).resolve()
        self._text = None

    @property
    def text(self):
        if self._text is None:
            if not self.pdf.is_file():
                raise ReaderError(f"The PDF of this paper is gone: {self.pdf}")
            digest, cache = sha256(self.pdf), self.dir / "words.json"
            data = json.loads(cache.read_text(encoding="utf-8")) if cache.exists() else {}
            if data.get("sha256") != digest:
                data = {"sha256": digest, **read_words(self.pdf)}
                write_json(cache, data)
            self.digest, self._text = digest, PaperText(data)
        return self._text

    # -- links
    def quote_link(self, quote, page=None):
        if len(quote.split()) < MIN_QUOTE_WORDS:
            raise LinkError(f'"{quote}" is too short to point to one place. Quote at least '
                            f"{MIN_QUOTE_WORDS} words, or use a box for a table or figure.")
        found = self.text.matches(quote, page)
        if not found:
            where = f" on page {page}" if page else ""
            near = self.text.nearest(quote)
            hint = (f'\n  Closest text, page {near[0]}: "{near[1]}"\n  A sentence that runs into another column '
                    "or page needs two quotes, one for each part." if near else "\n  Nothing similar was found.")
            raise LinkError(f'Not in the PDF{where}: "{quote}"{hint}')
        if len(found) > 1:
            pages = ", ".join(str(p) for p in sorted({self.text.words[f][0] for f, _ in found}))
            raise LinkError(f'"{quote}" stands in {len(found)} places (pages {pages}). '
                            "Give the page, or quote more words.")
        first, last = found[0]
        while last > first and not self.text.words[last][5].translate(DASHES).strip(LOOSE_ENDS):
            last -= 1                                             # a comma or dash that stands alone
        return {"type": "quote", "page": self.text.words[first][0],
                "text": self.text.display(first, last).rstrip(LOOSE_ENDS), "rects": self.text.rects(first, last)}

    def box_link(self, page, box, label):
        if not 1 <= page <= len(self.text.pages):
            raise LinkError(f"The paper has no page {page}")
        w, h = self.text.pages[page - 1]
        x0, y0, x1, y1 = map(float, box)
        if not (0 <= x0 < x1 <= w + 1 and 0 <= y0 < y1 <= h + 1):
            raise LinkError(f"Box {box} is not inside page {page}, which is {w:.0f} by {h:.0f} points "
                            "(left, top, right, bottom, from the top left corner)")
        if min(x1 - x0, y1 - y0) < MIN_BOX_POINTS:
            raise LinkError(f"Box {box} is too small to see")
        if page not in self.text.count(printed_part(label))[1]:
            raise LinkError(f'"{printed_part(label)}" is not printed on page {page}. A label starts with words that '
                            'are printed there; your own words may follow a comma ("Table 2, second row")')
        return {"type": "box", "page": page, "label": label,
                "rects": [[round(x0 / w, 5), round(y0 / h, 5), round(min(x1 / w, 1), 5), round(min(y1 / h, 1), 5)]]}

    def words_in(self, link):
        """All printed words under a link, to compare its numbers with the statement."""
        if link["type"] == "quote":
            return link["text"]
        (x0, y0, x1, y1), (w, h) = link["rects"][0], self.text.pages[link["page"] - 1]
        return link["label"] + " " + " ".join(
            t[5] for t in self.text.words if t[0] == link["page"]
            and x0 * w <= (t[1] + t[3]) / 2 <= x1 * w and y0 * h <= (t[2] + t[4]) / 2 <= y1 * h)

    # -- notes
    def _load(self):
        path = self.dir / "notes.json"
        return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {"next": 1, "notes": []}

    def notes(self):
        return self._load()["notes"]

    def _save(self, state):
        write_json(self.dir / "notes.json", state)
        (self.dir / "notes.md").write_text(as_markdown(self.paper, state["notes"]), encoding="utf-8")

    def _build(self, note, warnings):
        unknown = set(note) - NOTE_FIELDS
        if unknown:
            raise NoteError(f"Unknown field in a note: {', '.join(sorted(unknown))}")
        kind, heading = note.get("kind"), str(note.get("heading", "")).strip()
        if kind not in KINDS:
            raise NoteError(f"kind must be one of {', '.join(KINDS)}, not {kind!r}")
        if not heading:
            raise NoteError("A note needs a heading: the reader's words, the question, or the point missed")
        verdict = note.get("verdict")
        if (kind == "said") != (verdict in VERDICTS):
            raise NoteError(f"'{heading}': a 'said' note needs a verdict ({', '.join(VERDICTS)}); "
                            "the other kinds have none")
        points = do_all([lambda p=p: self._point(p, heading, warnings) for p in note.get("points", [])])
        if not points:
            raise NoteError(f"'{heading}' has no points")
        linked = any("links" in p and not p.get("outside") for p in points)
        built = {"kind": kind, "heading": heading, "points": points}
        if verdict:
            built["verdict"] = verdict
        if verdict == "not_in_paper":
            terms = note.get("searched") or []
            if not terms:
                raise NoteError(f"'{heading}': say what was searched for, for example "
                                '"searched": ["biopsy", "histology"]')
            built["searched"] = [dict(zip(("term", "count", "pages"), (t, *self.text.count(t)))) for t in terms]
        elif not linked and kind != "question":
            raise NoteError(f"'{heading}' rests on no quote from the paper")
        return built

    def _point(self, point, heading, warnings):
        unknown = set(point) - POINT_FIELDS
        if unknown:
            raise NoteError(f"'{heading}': unknown field in a point: {', '.join(sorted(unknown))}")
        text = str(point.get("text", "")).strip()
        if not text:
            raise NoteError(f"'{heading}' has a point without text")
        links = do_all([lambda q=q: self._quote(q) for q in point.get("quotes", [])]
                       + [lambda b=b: self._box(b) for b in point.get("boxes", [])])
        if point.get("outside"):                 # links of an own calculation show where its numbers come from
            return {"text": text, "outside": True, **({"links": links} if links else {})}
        if not links:
            raise NoteError(f"'{text}' has no quote or box. Link it, or mark it \"outside\": true if it does "
                            "not come from the paper")
        for number in numbers_missing(text, " ".join(self.words_in(k) for k in links)):
            warnings.append(f"The number {number} is in the statement but not in its evidence: \"{text}\"")
        return {"text": text, "links": links}

    def _quote(self, quote):
        if isinstance(quote, str):
            return self.quote_link(quote)
        if not isinstance(quote, dict) or not quote.get("text"):
            raise LinkError(f'A quote is a text, or {{"text": "...", "page": 3}}, not {json.dumps(quote)}')
        return self.quote_link(quote["text"], quote.get("page"))

    def _box(self, box):
        if not isinstance(box, dict) or not {"page", "box", "label"} <= set(box) or len(box["box"]) != 4:
            raise LinkError('A box needs "page", "box": [left, top, right, bottom] and "label", not ' + json.dumps(box))
        return self.box_link(box["page"], box["box"], box["label"])

    def add_notes(self, notes, reader_asked=False):
        """Check every note, then save all of them, or none. Returns warnings."""
        state, warnings = self._load(), []
        built = do_all([lambda n=n: self._build(n, warnings) for n in notes])
        spoken = any(n["kind"] == "said" for n in state["notes"] + built)
        if not spoken and not reader_asked and any(n["kind"] in ("missed", "summary") for n in built):
            raise NoteError("The reader has not said yet what they took from the paper. Wait for that, or "
                            "pass --reader-asked if they asked for this without reading first")
        for note in built:
            state["notes"].append({"id": f"n{state['next']}", "added": now(), **note})
            state["next"] += 1
        self._save(state)
        return warnings

    def talk(self):
        return Talk(self.dir)

    def _position(self, state, note_id):
        for i, n in enumerate(state["notes"]):
            if n["id"] == note_id:
                return i
        raise NoteError(f"There is no note {note_id}")

    def replace(self, note_id, note):
        state, warnings = self._load(), []
        i = self._position(state, note_id)
        state["notes"][i] = {"id": note_id, "added": now(), **self._build(note, warnings)}
        self._save(state)
        return warnings

    def remove(self, note_id):
        state = self._load()
        del state["notes"][self._position(state, note_id)]
        self._save(state)

    def check(self):
        """Compare every saved link with the PDF as it is now. Returns the problems."""
        problems, text = [], self.text
        if self.digest != self.paper["sha256"]:
            problems.append("The PDF file has changed since it was opened")
        for note in self.notes():
            for point in note["points"]:
                for link in point.get("links", []):
                    if link["type"] == "quote":
                        spots = [text.rects(*m) for m in text.matches(link["text"], link["page"])]
                        if link["rects"] not in spots:
                            problems.append(f'{note["id"]}: page {link["page"]} no longer has "{link["text"]}" there')
                    elif link["page"] not in text.count(printed_part(link["label"]))[1]:
                        problems.append(f'{note["id"]}: "{link["label"]}" is no longer on page {link["page"]}')
        return problems


class Talk:
    """What the reader writes on the page, what the helper answers, and whether a helper is there.

    The page server and the helper's commands are different processes, so every change happens under a file lock.
    """
    ALIVE = {"starting": 900, "waiting": 90, "working": 1800}   # seconds without a sign of life before a helper counts as gone

    def __init__(self, folder):
        self.dir = Path(folder)

    @contextlib.contextmanager
    def _locked(self):
        with open(self.dir / ".talk.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            yield

    def _messages(self):
        path = self.dir / "talk.jsonl"
        return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()] if path.exists() else []

    def _helper(self):
        path = self.dir / "helper.json"
        return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}

    def _mark(self, helper, **change):
        helper.update(at=time.time(), **change)
        write_json(self.dir / "helper.json", helper)

    def _append(self, who, text, **more):
        text = str(text).strip()
        if not text:
            raise TalkError("There are no words to send")
        message = {"id": f"m{len(self._messages()) + 1}", "from": who, "text": text, "at": now(), **more}
        with open(self.dir / "talk.jsonl", "a", encoding="utf-8") as f:
            f.write(json.dumps(message, ensure_ascii=False) + "\n")
        return message

    @staticmethod
    def _pending(messages):
        """The reader's words after the last ones that got an answer."""
        answered = max((m["upto"] for m in messages if m["from"] == "claude"), default=0)
        return [m for m in messages if m["from"] == "reader" and int(m["id"][1:]) > answered]

    @classmethod
    def _state(cls, helper):
        state = helper.get("state", "none")
        gone = state in cls.ALIVE and time.time() - helper["at"] > cls.ALIVE[state]
        return "none" if gone else state

    def messages(self):
        with self._locked():
            return self._messages()

    def state(self):
        """none, starting, waiting, working or done"""
        with self._locked():
            return self._state(self._helper())

    def status(self):
        """Everything the page shows about the talk."""
        with self._locked():
            helper = self._helper()
            return {"messages": self._messages(), "helper": self._state(helper),
                    "since": round(time.time() - helper.get("since", time.time()))}

    def begin(self):
        """The paper was opened: a helper is about to start, unless one is already there."""
        with self._locked():
            helper = self._helper()
            state = self._state(helper)
            if state in ("none", "done"):
                self._mark(helper, state="starting", since=time.time())
            return state

    def say(self, text):
        with self._locked():
            return self._append("reader", text)

    def finish(self):
        with self._locked():
            self._mark(self._helper(), state="done")

    def reply(self, text):
        with self._locked():
            helper = self._helper()
            message = self._append("claude", text, upto=helper.get("given", 0))
            if self._state(helper) != "done":
                self._mark(helper, state="waiting")
            return message

    def wait(self, seconds=None):
        """Block until the reader sends words or is done. The newest waiting helper is the one that counts."""
        me, end, marked = uuid.uuid4().hex, seconds is not None and time.monotonic() + seconds, None
        while True:
            with self._locked():
                helper = self._helper()
                done = helper.get("state") == "done"
                if marked is not None and helper.get("token") != me and not done:
                    return {"messages": [], "done": False, "replaced": True}
                pending = self._pending(self._messages())
                if pending or done:
                    given = max([helper.get("given", 0)] + [int(m["id"][1:]) for m in pending])
                    self._mark(helper, token=me, given=given,
                               **({} if done else {"state": "working", "since": time.time()}))
                    return {"messages": pending, "done": done}
                if marked is None or time.monotonic() - marked > 5:
                    self._mark(helper, state="waiting", token=me)
                    marked = time.monotonic()
            if end is not False and time.monotonic() >= end:
                return {"messages": [], "done": False}
            time.sleep(0.4)


SECTIONS = (("said", "What you said"), ("missed", "What you missed"),
            ("question", "Your questions"), ("summary", "In plain language"))
VERDICT_WORDS = {"correct": "Correct", "partly": "Partly correct", "wrong": "Not what the paper says",
                 "not_in_paper": "Not in the paper"}


def as_markdown(paper, notes):
    out = [f"# {paper['title']}", "", f"PDF: {paper['pdf']}", ""]
    for kind, title in SECTIONS:
        chosen = [n for n in notes if n["kind"] == kind]
        if chosen:
            out += [f"## {title}", ""]
        for n in chosen:
            out += [f"### {n['heading']}", ""]
            if "verdict" in n:
                out += [f"**{VERDICT_WORDS[n['verdict']]}**", ""]
            for p in n["points"]:
                own = " (Added by Claude, not said in the paper.)" if p.get("outside") else ""
                out.append(f"- {p['text']}{own}")
                for k in p.get("links", []):
                    out.append(f"  - page {k['page']}: " + (f'"{k["text"]}"' if k["type"] == "quote" else k["label"]))
            for s in n.get("searched", []):
                out.append(f"- Searched for \"{s['term']}\": {s['count']} found")
            out.append("")
    return "\n".join(out)


def talk_as_markdown(messages):
    names = {"reader": "Reader", "claude": "Claude"}
    return "\n\n".join(["## Conversation"] + [f"**{names[m['from']]}** ({m['at'][:16].replace('T', ' ')}): {m['text']}"
                                              for m in messages]) if messages else ""


# ------------------------------------------------------------------------------ speech to text on this Mac

SPEECH_SOURCE = Path(__file__).with_name("transcribe.swift")
SPEECH_LANGUAGE = "en-US"
NO_SPEECH = "This Mac cannot write down speech for the page. Click in the box and use your usual dictation instead."
_building = threading.Lock()


def speech_program():
    """The small program around Apple's speech recognition, built once from its source."""
    source = SPEECH_SOURCE.read_bytes()
    program = SPEECH_SOURCE.parent / ".built" / f"transcribe-{hashlib.sha256(source).hexdigest()[:12]}"
    with _building:
        if not program.exists():
            if not shutil.which("swiftc"):
                raise TalkError(NO_SPEECH)
            program.parent.mkdir(exist_ok=True)
            fresh = program.with_suffix(f".{os.getpid()}")
            built = subprocess.run(["swiftc", "-O", "-swift-version", "5", SPEECH_SOURCE, "-o", fresh], capture_output=True)
            if built.returncode:
                raise TalkError(NO_SPEECH)
            fresh.replace(program)
    return program


def build_early():
    """The build takes some seconds: have it done before anybody speaks. A failure is told when they do."""
    with contextlib.suppress(TalkError):
        speech_program()


def write_down(sound):
    """The words in a recording. The sound is deleted at once."""
    program = speech_program()
    with tempfile.NamedTemporaryFile(suffix=".wav") as f:
        f.write(sound)
        f.flush()
        done = subprocess.run([program, f.name, SPEECH_LANGUAGE], capture_output=True, text=True)
    if done.returncode:
        raise TalkError(f"The recording could not be written down. {done.stderr.strip()}")
    return done.stdout.strip()


# ------------------------------------------------------------------------------ the local page

POLICY = ("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; "
          "img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self' blob:; "
          "connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'")


def post_say(talk, body):
    words = json.loads(body)
    if not isinstance(words, dict) or not isinstance(words.get("text"), str):
        raise TalkError("There are no words to send")
    return talk.say(words["text"])


def post_done(talk, body):
    talk.finish()
    return {"done": True}


def post_hear(talk, body):
    return {"text": write_down(body)}


POSTS = {"say": ("application/json", 200_000, post_say),          # about two hours of talking
         "done": ("application/json", 1_000, post_done),
         "hear": ("audio/wav", 60_000_000, post_hear)}            # half an hour of sound
TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript", ".mjs": "text/javascript",
         ".css": "text/css", ".json": "application/json", ".pdf": "application/pdf",
         ".svg": "image/svg+xml", ".gif": "image/gif", ".wasm": "application/wasm"}


def list_papers(root):
    papers = []
    for f in sorted(Path(root).glob("*/paper.json")):
        s = Session(f.parent)
        papers.append({"name": f.parent.name, "title": s.paper["title"], "pages": s.paper["pages"],
                       "notes": len(s.notes())})
    return papers


def make_handler(root):
    root = Path(root).resolve()

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, format, *args):  # noqa: A002  (quiet)
            pass

        def reply(self, status, body=b"", kind="text/plain; charset=utf-8", path=None):
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(path.stat().st_size if path else len(body)))
            self.send_header("Content-Security-Policy", POLICY)
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Referrer-Policy", "no-referrer")
            self.send_header("Cache-Control", "no-cache")
            self.end_headers()
            if path:
                with open(path, "rb") as f:
                    shutil.copyfileobj(f, self.wfile)
            else:
                self.wfile.write(body)

        def is_ours(self):
            return self.headers.get("Host", "").rsplit(":", 1)[0] in ("127.0.0.1", "localhost")

        def do_POST(self):
            """Words or speech from our own page only: a browser names the page it posts from in Origin, and a page of
            another address cannot send these types here without asking first, which we never allow."""
            if not self.is_ours() or self.headers.get("Origin") != "http://" + self.headers["Host"]:
                return self.reply(403, b"Only the reading page itself can send words")
            paper, _, action = urllib.parse.urlsplit(self.path).path.strip("/").partition("/")
            if action not in POSTS or not self.is_paper(paper):
                return self.reply(404, b"Not found")
            kind, most, handle = POSTS[action]
            if self.headers.get_content_type() != kind:
                return self.reply(403, b"Only the reading page itself can send words")
            try:
                size = int(self.headers.get("Content-Length", ""))
                if not 0 <= size <= most:
                    return self.reply(413, b"That is too long")
                answer = handle(Session(root / paper).talk(), self.rfile.read(size))
            except (ValueError, TalkError) as problem:
                return self.reply(400, str(problem).encode())
            return self.reply(200, json.dumps(answer, ensure_ascii=False).encode(), TYPES[".json"])

        def is_paper(self, name):
            return bool(re.fullmatch(r"[a-z0-9-]+", name)) and (root / name / "paper.json").is_file()

        def do_GET(self):
            if not self.is_ours():
                return self.reply(403, b"This page is only for this computer")
            try:
                self.route(urllib.parse.unquote(urllib.parse.urlsplit(self.path).path).strip("/").split("/"))
            except (BrokenPipeError, ConnectionResetError):
                pass

        def file(self, path):
            return self.reply(200, kind=TYPES.get(path.suffix, "application/octet-stream"), path=path)

        def route(self, parts):
            if parts == [""]:
                return self.file(VIEWER / "papers.html")
            if parts == ["papers.json"]:
                return self.reply(200, json.dumps(list_papers(root)).encode(), TYPES[".json"])
            if parts == ["whoami.json"]:
                me = {"app": "read-paper", "root": str(root), "pid": os.getpid()}
                return self.reply(200, json.dumps(me).encode(), TYPES[".json"])
            if parts[0] == "static":
                target = VIEWER.joinpath(*parts[1:]).resolve()
                if VIEWER in target.parents and target.is_file():
                    return self.file(target)
            elif self.is_paper(parts[0]):
                session = Session(root / parts[0])
                if len(parts) == 1:
                    if not urllib.parse.urlsplit(self.path).path.endswith("/"):
                        self.send_response(301)
                        self.send_header("Location", f"/{parts[0]}/")
                        self.send_header("Content-Length", "0")
                        return self.end_headers()
                    return self.file(VIEWER / "index.html")
                if parts[1:] == ["paper.pdf"] and session.pdf.is_file():
                    return self.file(session.pdf)
                if parts[1:] == ["notes.json"]:
                    body = {"paper": {k: session.paper[k] for k in ("title", "pages")}, "notes": session.notes(),
                            "talk": session.talk().status()}
                    return self.reply(200, json.dumps(body, ensure_ascii=False).encode(), TYPES[".json"])
            return self.reply(404, b"Not found")

    return Handler


def show_in_browser(url):
    """Always Google Chrome where it is installed, so the pages never spread over two browsers."""
    if sys.platform != "darwin" or subprocess.run(["open", "-a", "Google Chrome", url], capture_output=True).returncode:
        webbrowser.open(url)


def serve(root):
    root = Path(root).resolve()
    known = running_state(root).get("port")
    ports = ([known] if known else []) + list(range(FIRST_PORT, FIRST_PORT + PORTS_TO_TRY))
    for port in ports:
        try:
            httpd = http.server.ThreadingHTTPServer(("127.0.0.1", port), make_handler(root))
            break
        except OSError:
            continue
    else:
        raise ReaderError(f"No free port from {FIRST_PORT} to {FIRST_PORT + PORTS_TO_TRY - 1}")
    httpd.daemon_threads = True
    threading.Thread(target=build_early, daemon=True).start()
    write_json(root / ".server.json", {"port": httpd.server_address[1]})
    httpd.serve_forever()


def running_state(root):
    try:
        return json.loads((Path(root) / ".server.json").read_text(encoding="utf-8"))
    except (FileNotFoundError, ValueError):
        return {}


def whoami(root):
    """The answer of our own running server for this folder, or None."""
    port = running_state(root).get("port")
    if port:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/whoami.json", timeout=2) as r:
                me = json.loads(r.read())
            if me.get("app") == "read-paper" and me.get("root") == str(Path(root).resolve()):
                return {**me, "url": f"http://127.0.0.1:{port}/"}
        except (OSError, ValueError):
            pass
    return None


def ensure_server(root):
    root = Path(root).resolve()
    me = whoami(root)
    if me:
        return me["url"]
    with open(root / ".server.log", "ab") as log:
        subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "--project", str(root.parent), "serve"],
                         stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    for _ in range(100):
        time.sleep(0.05)
        me = whoami(root)
        if me:
            return me["url"]
    raise ReaderError(f"The page did not start; see {root / '.server.log'}")


def stop_server(root):
    me = whoami(root)
    if me:
        os.kill(me["pid"], signal.SIGTERM)
    return bool(me)


# ------------------------------------------------------------------------------ commands

def page_range(text, last):
    pages = []
    for part in text.split(","):
        a, _, b = part.partition("-")
        pages += range(int(a), int(b or a) + 1)
    return [p for p in pages if 1 <= p <= last]


def report(session, url, notes, warnings):
    for n in notes:
        spots = sorted({k["page"] for p in n["points"] for k in p.get("links", [])})
        where = "page " + ", ".join(map(str, spots)) if spots else "no link"
        print(f"{n['id']}  {url}{session.dir.name}/#{n['id']}  ({where})  {n['heading']}")
    for w in warnings:
        print(f"CHECK THIS: {w}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--project", default=os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd(),
                        help="project folder; notes go to <project>/reading/ (default: the current one)")
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("open", help="open a PDF in the side by side page")
    p.add_argument("pdf")
    p.add_argument("--name", help="short name for the folder and the page title")
    p.add_argument("--no-browser", action="store_true", help="start the page without opening a tab")
    p = sub.add_parser("text", help="print the PDF's text page by page, to copy quotes from")
    p.add_argument("paper")
    p.add_argument("--pages", help="for example 3 or 2-5,8")
    p = sub.add_parser("find", help="test one quote without saving anything")
    p.add_argument("paper")
    p.add_argument("quote")
    p.add_argument("--page", type=int)
    p = sub.add_parser("picture", help="write a picture of a page; one pixel is one point, for reading box corners")
    p.add_argument("paper")
    p.add_argument("page", type=int)
    p.add_argument("out", help="PNG file to write")
    p.add_argument("--box", type=float, nargs=4, metavar=("LEFT", "TOP", "RIGHT", "BOTTOM"),
                   help="show only this box, enlarged, to check it")
    p = sub.add_parser("add", help="add notes (JSON on standard input); saves all or nothing")
    p.add_argument("paper")
    p.add_argument("--reader-asked", action="store_true",
                   help="the reader asked for a summary without reading first")
    p = sub.add_parser("replace", help="replace one note (JSON of one note on standard input)")
    p.add_argument("paper")
    p.add_argument("id")
    p = sub.add_parser("remove", help="remove one note")
    p.add_argument("paper")
    p.add_argument("id")
    p = sub.add_parser("wait", help="wait for the reader's words from the page, for the helper")
    p.add_argument("paper")
    p.add_argument("--seconds", type=float, help="stop waiting after this time (default: wait without end)")
    p = sub.add_parser("reply", help="answer on the page (text on standard input)")
    p.add_argument("paper")
    p = sub.add_parser("say", help="pass on what the reader said elsewhere (text on standard input)")
    p.add_argument("paper")
    p = sub.add_parser("finish", help="the reader is done: lets the waiting helper end")
    p.add_argument("paper")
    p = sub.add_parser("notes", help="print the saved notes and the conversation as text")
    p.add_argument("paper")
    p = sub.add_parser("check", help="compare every saved link with the PDF again")
    p.add_argument("paper")
    sub.add_parser("list", help="list the papers opened in this project")
    sub.add_parser("serve", help="run the page in the foreground")
    sub.add_parser("stop", help="stop the page of this project")
    args = parser.parse_args(argv)
    root = Path(args.project).resolve() / "reading"

    if args.command == "open":
        pdf = Path(args.pdf).expanduser()
        session = create_session(pdf if pdf.is_absolute() else Path(args.project) / pdf, args.project, args.name)
        url = ensure_server(root) + session.dir.name + "/"
        helper = session.talk().begin()
        helper = "none, start one" if helper in ("none", "done") else f"already {helper}"
        print(f"paper: {session.dir.name}\npages: {session.paper['pages']}\nnotes: {len(session.notes())}\n"
              f"page:  {url}\nhelper: {helper}")
        if not args.no_browser:
            show_in_browser(url)
    elif args.command == "list":
        for p in list_papers(root):
            print(f"{p['name']}  {p['pages']} pages, {p['notes']} notes  {p['title']}")
    elif args.command == "serve":
        serve(root)
    elif args.command == "stop":
        print("Stopped" if stop_server(root) else "No page was running for this project")
    else:
        session = Session(root / args.paper)
        if args.command == "text":
            total = len(session.text.pages)
            for n in page_range(args.pages, total) if args.pages else range(1, total + 1):
                w, h = session.text.pages[n - 1]
                print(f"===== PAGE {n} of {total} ({w:.0f} by {h:.0f} points) =====\n{session.text.page_text(n)}\n")
        elif args.command == "find":
            link = session.quote_link(args.quote, args.page)
            w, h = session.text.pages[link["page"] - 1]
            left, top, right, bottom = zip(*link["rects"])
            place = [round(min(left) * w), round(min(top) * h), round(max(right) * w), round(max(bottom) * h)]
            print(f"page {link['page']}, box {place}: \"{link['text']}\"")
        elif args.command == "picture":
            out = Path(args.out).resolve()
            crop = ["-r", 72]
            if args.box:
                x0, y0, x1, y1 = (round(v * 2) for v in args.box)
                crop = ["-r", 144, "-x", x0, "-y", y0, "-W", x1 - x0, "-H", y1 - y0]
            poppler("pdftoppm", "-cropbox", "-png", "-singlefile", "-f", args.page, "-l", args.page, *crop,
                    session.pdf, out.with_suffix(""))
            print(out.with_suffix(".png"))
        elif args.command in ("add", "replace"):
            data = json.load(sys.stdin)
            if args.command == "add":
                before = {n["id"] for n in session.notes()}
                warnings = session.add_notes(data["notes"] if isinstance(data, dict) and "notes" in data else
                                             data if isinstance(data, list) else [data], args.reader_asked)
                changed = [n for n in session.notes() if n["id"] not in before]
            else:
                warnings = session.replace(args.id, data)
                changed = [n for n in session.notes() if n["id"] == args.id]
            report(session, ensure_server(root), changed, warnings)
        elif args.command == "remove":
            session.remove(args.id)
            print(f"Removed {args.id}")
        elif args.command == "wait":
            given = session.talk().wait(args.seconds)
            for m in given["messages"]:
                print(f"----- {m['id']}, the reader wrote at {m['at'][11:16]} -----\n{m['text']}\n")
            if given["done"]:
                print("THE READER IS DONE")
            elif given.get("replaced"):
                print("REPLACED: another helper listens to this page now. Stop here.")
            elif not given["messages"]:
                print("NOTHING YET")
        elif args.command in ("reply", "say"):
            print(getattr(session.talk(), args.command)(sys.stdin.read())["id"])
        elif args.command == "finish":
            session.talk().finish()
            print("The helper will end by itself")
        elif args.command == "notes":
            print(as_markdown(session.paper, session.notes()))
            print(talk_as_markdown(session.talk().messages()))
        elif args.command == "check":
            problems = session.check()
            links = sum(len(p.get("links", [])) for n in session.notes() for p in n["points"])
            print("\n".join(problems) if problems else f"All {links} links agree with the PDF")
            return 1 if problems else 0
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ReaderError as problem:
        saved = "NOTHING WAS SAVED. " if {"add", "replace"} & set(sys.argv) else ""
        sys.exit(f"{saved}{problem}")
    except json.JSONDecodeError as problem:
        sys.exit(f"NOTHING WAS SAVED. The input is not valid JSON: {problem}")
