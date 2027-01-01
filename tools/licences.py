"""Collects the licences of everything that is packed into the program, as THIRD_PARTY.txt.

    python tools/licences.py            (cargo must be on the path; run it after every change of Cargo.lock)
"""
import collections, json, pathlib, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]


def packed(target):
    """The packages that end up in the program for one system, without build tools and tests."""
    told = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
                          cwd=ROOT, capture_output=True, text=True, check=True).stdout
    data = json.loads(told)
    nodes, packages = {n["id"]: n for n in data["resolve"]["nodes"]}, {p["id"]: p for p in data["packages"]}
    todo, seen = list(data["workspace_members"]), set()
    while todo:
        one = todo.pop()
        if one not in seen:
            seen.add(one)
            todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return {i: packages[i] for i in seen if i not in data["workspace_members"]}


def main():
    everything = {}
    for target in TARGETS:
        everything |= packed(target)
    users, bare = collections.defaultdict(list), []
    for package in everything.values():
        name = f"{package['name']} {package['version']} ({package['license'] or 'see its text'})"
        folder = pathlib.Path(package["manifest_path"]).parent
        files = [f for f in sorted(folder.iterdir())
                 if f.is_file() and f.name.lower().startswith(("licen", "copying", "copyright", "notice", "unlicense"))]
        for file in files:
            users[file.read_text(errors="replace").strip()].append(name)
        if not files:
            bare.append(f"{name}  {package['repository'] or ''}")
    users[(ROOT / "third_party/pdfium/LICENSE").read_text(errors="replace").strip()].append("PDFium, the PDF engine")
    users[(ROOT / "web/vendor/pdfjs/LICENSE").read_text(errors="replace").strip()].append("PDF.js, which shows the PDF")
    users[(ROOT / "third_party/whisper/LICENSE-whisper").read_text(errors="replace").strip()].append("Whisper, the speech model")
    users[(ROOT / "third_party/whisper/LICENSE-silero").read_text(errors="replace").strip()].append("Silero VAD, which notices silence")
    dictionary = ROOT / "third_party/dictionary"
    users[(dictionary / "LICENSE-wordnet").read_text().strip()].append("Open English WordNet, the English of the dictionary")
    users[(dictionary / "LICENSE-ecdict").read_text().strip()].append("ECDICT, the Chinese of the dictionary")
    line = "=" * 100
    parts = ["Paperthread contains the work of many others. Thank you. These are their licences.\n"]
    for text, names in sorted(users.items(), key=lambda pair: min(pair[1]).lower()):
        parts.append(f"{line}\n" + "\n".join(sorted(set(names), key=str.lower)) + f"\n{line}\n\n{text}\n")
    parts.append(f"{line}\nThese name a licence and bring no text of it\n{line}\n\n" + "\n".join(sorted(bare)) + "\n")
    (ROOT / "THIRD_PARTY.txt").write_text("\n".join(parts))
    print(f"{len(everything)} packages, {len(users)} different texts, {len(bare)} without a text")


if __name__ == "__main__":
    sys.exit(main())
