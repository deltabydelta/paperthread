"""Packs Open English WordNet and ECDICT into the one file that the program reads (crates/core/src/dictionary.rs).

    python tools/pack_dictionary.py wordnet.zip ecdict.csv words.zip       (tools/fetch_dictionary.sh calls it)

The file is a zip of blocks. A block holds sorted lines, "key<tab>entry", and "index" holds the first key of every block.
An entry is JSON, or ">base|base" for a form such as "vessels". A key may stand on several lines (Polish, polish).
"""
import csv, json, re, sys, unicodedata, zipfile
from collections import defaultdict

KINDS = {"n": "noun", "v": "verb", "a": "adjective", "s": "adjective", "r": "adverb"}
MOST_MEANINGS = 12
BLOCK = 64_000                       # bytes of text
WEB = "[网络]"                       # gathered from web pages by a machine, with advertisements among them
OF_FORMS = re.compile(r"^[sdpi3rt]$")   # ECDICT's marks for plural, past, participle, -ing, third person, -er, -est


def key_of(word):
    """The same rule as `key_of` in dictionary.rs. A test compares the two on every word of the file."""
    plain = "".join(c for c in unicodedata.normalize("NFKD", word) if unicodedata.category(c) not in ("Mn", "Cf")).lower()
    plain = re.sub("[‐-―−]", "-", plain).replace("‘", "'").replace("’", "'")
    return " ".join(plain.split())


def sound_of(said):
    """ECDICT writes sounds with signs of an ordinary keyboard. Broken ones are left out."""
    said = said.strip().translate(str.maketrans({"ә": "ə", "'": "ˈ", ",": "ˌ", ".": "ˌ", ":": "ː", "ˋ": "ˈ"})).replace(" ", "")
    return said if said and not re.search(r"[\\/\[\]{}();\d=]", said) else ""


def wordnet(file):
    """word -> its entry, and form -> the words that it belongs to."""
    words, meanings, forms = {}, {}, defaultdict(list)
    packed = zipfile.ZipFile(file)
    for name in sorted(packed.namelist()):
        kind = name.rsplit("/", 1)[-1]
        if kind.startswith("entries"):
            words |= json.loads(packed.read(name))
        elif kind.endswith(".json") and kind != "frames.json":
            meanings |= json.loads(packed.read(name))
    entries = {}
    for word, parts in words.items():
        sounds, senses = {}, []
        for part, entry in parts.items():
            for said in entry.get("pronunciation", []):
                sounds.setdefault(said.get("variety", ""), said["value"])
            for form in entry.get("form", []):
                forms[key_of(form)].append(key_of(word))
            for sense in entry["sense"]:
                meaning = meanings[sense["synset"]]
                example = next((e if isinstance(e, str) else e["text"] for e in meaning.get("example", [])), "")
                senses.append([KINDS[part[0]], meaning["definition"][0], example])
        sound = sounds.get("US") or sounds.get("") or next(iter(sounds.values()), "")
        entries[word] = {"word": word, "sound": sound.replace(".", ""), "meanings": senses[:MOST_MEANINGS]}
    return entries, forms


def lines_of(text):
    return [" ".join(line.split()) for line in re.split(r"\\r|\\n|\r|\n", text) if line.strip()]


def older(definition):
    """English that ECDICT took from older dictionaries. A line that begins with spaces goes on with the one before."""
    whole = re.sub(r"(?:\\n|\n)\s{2,}", " ", definition)
    found = [re.match(r"^(n|v|a|s|r|vt|vi|v\. t|v\. i|p\. p|adv|imp|prep|pl)\.? (.+)$", line) for line in lines_of(whole)]
    kinds = KINDS | {"vt": "verb", "vi": "verb", "v. t": "verb", "v. i": "verb", "adv": "adverb"}
    return [[kinds.get(m[1], ""), m[2], ""] for m in found if m][:3]


def main(wordnet_file, ecdict_file, packed):
    entries, irregular = wordnet(wordnet_file)
    by_key, bases = defaultdict(list), defaultdict(list)
    for word, entry in entries.items():
        by_key[key_of(word)].append(entry)
    csv.field_size_limit(10**8)
    with open(ecdict_file, encoding="utf-8", newline="") as file:
        rows = list(csv.DictReader(file))
    waiting = []                      # forms that ECDICT gives an entry of their own
    for row in rows:
        word, key = row["word"].strip(), key_of(row["word"])
        changes = dict(c.split(":", 1) for c in row["exchange"].split("/") if ":" in c)
        for mark, form in changes.items():
            if OF_FORMS.match(mark) and key_of(form) != key:
                bases[key_of(form)].append(key)
        base = key_of(changes.get("0", ""))
        if base and base != key:
            bases[key].append(base)
            if key not in by_key:
                waiting.append((key, base, row))
                continue
        add(by_key, word, key, row)
    for key, base, row in waiting:
        if base not in by_key and base not in irregular:
            add(by_key, row["word"].strip(), key, row)
    lines = []
    for key, all_of_it in by_key.items():
        lines += [(key, json.dumps(e, ensure_ascii=False, separators=(",", ":"))) for e in all_of_it]
    for form in set(bases) | set(irregular):
        found = [b for b in dict.fromkeys(irregular.get(form, []) + bases.get(form, [])) if b in by_key and b != form]
        known = [b for b in found if any(e["word"] in entries for e in by_key[b])]
        if known or found:
            lines.append((form, ">" + "|".join(known or found)))
    write(lines, packed)
    print(f"{len(by_key)} words and phrases, {len(lines)} lines")


def add(by_key, word, key, row):
    chinese = [line for line in lines_of(row["translation"]) if not line.startswith(WEB)]
    ranks = [int(row[r]) for r in ("bnc", "frq") if row[r] not in ("", "0")]
    more = {"chinese": chinese[:6], "rank": min(ranks, default=0)}
    if by_key.get(key):
        # WordNet can have several words with these letters. The one that is written the same way comes first.
        by_key[key].sort(key=lambda e: e["word"] != word)
        first = by_key[key][0]
        first |= {k: v for k, v in more.items() if v}
        first["sound"] = first["sound"] or sound_of(row["phonetic"])
    elif chinese:
        meanings = older(row["definition"])
        by_key[key].append({"word": word, "sound": sound_of(row["phonetic"]), "meanings": meanings, **more, "older": bool(meanings)})


def write(lines, packed):
    lines.sort(key=lambda line: (line[0].encode(), line[1].startswith(">")))
    blocks, size = [[]], 0
    for i, (key, entry) in enumerate(lines):
        if size > BLOCK and key != lines[i - 1][0]:      # all lines of one key stay together
            blocks.append([])
            size = 0
        blocks[-1].append(f"{key}\t{entry}\n")
        size += len(blocks[-1][-1].encode())
    with zipfile.ZipFile(packed, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as out:
        def put(name, text):
            out.writestr(zipfile.ZipInfo(name), text, zipfile.ZIP_DEFLATED, 9)
        put("index", "\n".join(block[0].split("\t")[0] for block in blocks))
        for i, block in enumerate(blocks):
            put(str(i), "".join(block))


if __name__ == "__main__":
    main(*sys.argv[1:])
