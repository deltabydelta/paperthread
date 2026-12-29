"""Compares this program with an independent PDF reader (poppler, through old_reader.py, the first version of this program).

    python tools/referee.py <folder with PDFs> [--reader path/to/reader.py] [--show 20]

Short passages are drawn at random from the text that poppler reads: running text inside one block, which the older
version finds itself. This program must find each one on the same page and in the same place. Every passage that differs
is counted, and some are shown.
"""
import argparse, collections, json, pathlib, random, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def distance(ours, theirs, size):
    """The largest distance in points between the two sets of line boxes. Lines without a partner count fully."""
    def far(a, b):
        return max(abs(x - y) * s for x, y, s in zip(a, b, (*size, *size)))
    return max(max(min(far(a, b) for b in theirs) for a in ours), max(min(far(a, b) for a in ours) for b in theirs))


def letters(text):
    return "".join(text.split())


def running_text(text, first, last):
    """Whole words of one block, as a person would quote them. Formulas and tables are linked with boxes."""
    words = text.words[first:last + 1]
    plain = sum(w[5].strip(".,;:()[]'\"").isalpha() and len(w[5]) > 1 for w in words)
    whole = not text.split_word(first) and not (last + 1 < len(text.words) and text.split_word(last + 1))
    return whole and len({w[7] for w in words}) == 1 and plain >= 0.75 * len(words)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("folder", type=pathlib.Path)
    ask.add_argument("--reader", type=pathlib.Path,
                     default=ROOT / "tools/old_reader.py")
    ask.add_argument("--each", type=int, default=500, help="passages for each paper")
    ask.add_argument("--show", type=int, default=20)
    given = ask.parse_args()
    sys.path.insert(0, str(given.reader.parent))
    import old_reader as reader
    locate = ROOT / "target/release/examples/locate"
    total, shown = collections.Counter(), 0
    for pdf in sorted(given.folder.rglob("*.pdf")):
        try:
            text = reader.PaperText(reader.read_words(pdf))
        except reader.ReaderError as problem:
            print(f"{pdf.name}: the other reader refuses it ({problem})")
            continue
        pick, words, asked = random.Random(1), text.words, []
        for _ in range(100 * given.each if words else 0):
            if len(asked) == given.each:
                break
            first = pick.randrange(len(words))
            last = min(first + pick.randint(7, 15), len(words) - 1)
            page = words[first][0]
            if last - first >= 5 and running_text(text, first, last):
                quote = text.display(first, last)
                if text.matches(quote, page):
                    asked.append((page, quote, text.rects(first, last)))
        given_in = "\n".join(json.dumps([p, q]) for p, q, _ in asked)
        done = subprocess.run([locate, pdf], input=given_in, capture_output=True, text=True)
        if done.returncode:
            print(f"{pdf.name}: {done.stderr.strip()[:200]}")
            total["not opened"] += 1
            continue
        pages, *answers = map(json.loads, done.stdout.splitlines())
        count = collections.Counter()
        for (page, quote, want), places in zip(asked, answers, strict=True):
            off, text = min(((distance(rects, want, pages[page - 1]), text) for text, rects in places),
                            default=(None, ""))
            kind = ("not found" if off is None else "other place" if off > 6 else
                    "other text" if letters(text) != letters(quote.rstrip(",;:- ")) else "same")
            count[kind] += 1
            if kind != "same" and shown < given.show:
                shown += 1
                print(f"    {kind}, page {page}, {off and round(off)} points: {quote[:130]!r}"
                      + (f" / {text[:130]!r}" if kind == "other text" else ""))
        total += count
        print(f"{pdf.name[:60]:60} " + ", ".join(f"{k} {n}" for k, n in sorted(count.items())))
    print("ALL:", dict(total))


if __name__ == "__main__":
    main()
