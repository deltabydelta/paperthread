"""Tries the built in browser in the real window, which stays hidden unless PAPERTHREAD_WINDOW=aside: python tools/browser.py [address of a page]

Without an address it uses a small site of its own: a page about a paper, whose PDF needs the cookie of that page, as
behind a login. Needs a debug build (cargo build)."""
import hashlib
import http.server
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRAM = os.environ.get("PAPERTHREAD", ROOT / "target/debug/paperthread")


def pdf(lines):
    """A PDF with one page."""
    text = b"".join(b"BT /F1 12 Tf %d %d Td (%s) Tj ET\n" % (x, y, t.replace("(", "\\(").replace(")", "\\)").encode()) for x, y, t in lines)
    parts = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
             b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>",
             b"<</Length %d>>stream\n%sendstream" % (len(text), text), b"<</Type/Font/Subtype/Type1/BaseFont/Times-Roman>>"]
    out, places = b"%PDF-1.4\n", []
    for number, part in enumerate(parts, 1):
        places.append(len(out))
        out += b"%d 0 obj%sendobj\n" % (number, part)
    table = b"".join(b"%010d 00000 n \n" % p for p in places)
    return out + b"xref\n0 6\n0000000000 65535 f \n%strailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % (table, len(out))


CITING = pdf([(50, 700, "Flow was measured in tubes before [1]. The PARSE study came later."), (50, 660, "References"),
              (50, 640, "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34.")])
WORD = (ROOT / "crates/core/tests/files/note.docx").read_bytes()
TUBES = pdf([(50, 700, "Flow in tubes. We measured the flow in many long and narrow tubes.")])
PAGE = b"""<!DOCTYPE html><html><head><title>Journal of Flow</title><meta name="citation_title" content="Flow in tubes">
<meta name="citation_pdf_url" content="/files/tubes.pdf"></head><body>An abstract.
<a id="own" href="/files/attached.pdf">Download</a></body></html>"""
OTHER = pdf([(50, 700, "Pressure in trees. We measured the pressure in trees that branch many times.")])
# a site whose PDF button leads to a page of its own that shows the PDF in a frame, with an address that does not end in .pdf
READER = b"""<!DOCTYPE html><html><head><title>Pressure in trees</title><meta name="citation_title" content="Pressure in trees">
<meta name="citation_pdf_url" content="/reader/trees"></head><body>An abstract.</body></html>"""
FRAME = b"""<!DOCTYPE html><html><head><title>Reader</title></head><body><iframe src="/direct/trees" width="600" height="500"></iframe></body></html>"""


class Publisher(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        member = "member=yes" in self.headers.get("Cookie", "")
        if self.path == "/paper":
            self.answer(PAGE, "text/html", {"Set-Cookie": "member=yes; Path=/"})
        elif self.path == "/files/supplement.docx":
            self.answer(WORD, "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                        {"Content-Disposition": 'attachment; filename="supplement.docx"'})
        elif self.path == "/other":
            self.answer(READER, "text/html", {})
        elif self.path == "/reader/trees":
            self.answer(FRAME, "text/html", {})
        elif self.path == "/direct/trees":
            self.answer(OTHER, "application/pdf", {})
        elif self.path == "/closed.pdf":                    # shows the PDF, and lets no page or program take it from there
            self.answer(TUBES, "application/pdf", {"Content-Security-Policy": "sandbox; default-src 'none'"})
        elif self.path.startswith("/files/") and member:
            attached = {"Content-Disposition": 'attachment; filename="x.pdf"'} if "attached" in self.path else {}
            self.answer(TUBES, "application/pdf", attached)
        else:
            self.answer(b"<html><title>Log in</title>Only members read this.</html>", "text/html", {}, 403)

    def answer(self, body, kind, more, status=200):
        self.send_response(status)
        for name, value in {"Content-Type": kind, "Content-Length": len(body), **more}.items():
            self.send_header(name, str(value))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


class Window:
    def __init__(self, library):
        env = {"PAPERTHREAD_WINDOW": "hidden", **os.environ}
        self.process = subprocess.Popen([PROGRAM, "--library", library], env=env)
        # where client.rs keeps the address of the open pages, on a Mac
        name = hashlib.sha256(library.encode()).hexdigest()[:16]
        self.record = pathlib.Path.home() / f"Library/Caches/paperthread/pages-{name}.json"

    def ask(self, path, order=None):
        now = json.loads(self.record.read_text())
        request = urllib.request.Request(f"http://127.0.0.1:{now['port']}{path}",
                                         data=None if order is None else json.dumps(order).encode(),
                                         headers={"x-paperthread-key": now["key"], "content-type": "application/json"})
        try:
            return json.load(urllib.request.urlopen(request, timeout=60))
        except urllib.error.HTTPError as problem:
            raise SystemExit(f"{path}: {problem.read().decode()}") from None

    def until(self, what, test, path="/api/browser", seconds=30):
        end = time.time() + seconds
        while time.time() < end:
            seen = self.ask(path)
            if test(seen):
                print(f"  ok  {what}")
                return seen
            time.sleep(0.3)
        raise SystemExit(f"FAILED waiting for {what}: {seen}")


def main():
    site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Publisher)
    threading.Thread(target=site.serve_forever, daemon=True).start()
    page = sys.argv[1] if len(sys.argv) > 1 else f"http://127.0.0.1:{site.server_port}/paper"
    with tempfile.TemporaryDirectory() as folder:
        library = f"{folder}/library"
        file = pathlib.Path(folder, "Citing 2024.pdf")
        file.write_bytes(CITING)
        subprocess.run([PROGRAM, "--library", library, "engine", "use", "chat"], check=True, stdout=subprocess.DEVNULL)
        paper = subprocess.run([PROGRAM, "--library", library, "open", file, "--no-window"], check=True, capture_output=True, text=True).stdout.strip()
        window = Window(library)
        try:
            time.sleep(3)
            api = f"/api/{paper}"
            entry = window.ask(f"{api}/references")["entries"][0]["text"]
            window.ask(f"{api}/references/visit", {"text": entry})
            window.ask("/api/browser/go", {"to": page})
            window.until("no part of the bar lies below the title of the window or behind the site", lambda s: s.get("bar") == 92, seconds=10)
            seen = window.until("the PDF of the page is seen", lambda s: s["pdf"] and not s["loading"])
            print("     ", seen)
            window.ask("/api/browser/import", {})
            seen = window.until("it is imported", lambda s: s["imported"] or s["problem"], seconds=90)
            if seen["problem"]:
                raise SystemExit(f"FAILED {seen}")
            print("     ", seen)
            view = window.ask(f"{api}/references")
            assert view["entries"][0]["status"] == "here" and view["beside"][0]["path"] == seen["imported"], view
            print("  ok  the entry leads to it, and it lies beside the paper")
            if len(sys.argv) > 1:
                return
            base = page.replace("/paper", "")
            first = seen["imported"]
            window.ask("/api/browser/go", {"to": f"{base}/other"})
            seen = window.until("the next page can be imported too, without closing the window", lambda s: s["url"].endswith("/other") and s["pdf"] and not s["loading"] and not s["imported"])
            window.ask("/api/browser/import", {})
            seen = window.until("a PDF inside a page of the site is imported", lambda s: s["imported"] or s["problem"], seconds=40)
            view = window.ask(f"{api}/references")
            assert seen["imported"] not in (None, first) and seen["imported"] in [p["path"] for p in view["beside"]], (seen, view["beside"])
            assert view["entries"][0]["paper"]["path"] == first, "the entry still leads to its own paper"
            print("  ok  it lies beside the paper, and the entry keeps its own")
            window.ask("/api/browser/go", {"to": f"{base}/closed.pdf"})
            seen = window.until("a PDF that the site keeps for itself is named as such", lambda s: s["url"].endswith("/closed.pdf") and s["problem"])
            print("     ", seen)
            window.ask("/api/browser/go", {"to": f"{base}/other"})
            window.until("after that the next page can be imported", lambda s: s["url"].endswith("/other") and s["pdf"] and not s["importing"] and not s["problem"] and not s["loading"])
            place = {"page": 1, "rects": [[0.1, 0.1, 0.2, 0.2]], "words": "PARSE"}
            window.ask(f"{api}/references/visit", {"words": "PARSE", "place": place})
            window.ask("/api/browser/go", {"to": page.replace("/paper", "/files/attached.pdf")})
            window.until("a file that the site hands over is caught", lambda s: s["imported"])
            view = window.ask(f"{api}/references")
            assert view["places"][0]["words"] == "PARSE", view
            print("  ok  marked words lead to it")
            # from "+ Add": no words, and what is imported lies beside the paper
            window.ask(f"{api}/references/visit", {})
            window.ask("/api/browser/go", {"to": page.replace("/paper", "/files/supplement.docx")})
            seen = window.until("a Word file is caught too", lambda s: s["imported"] or s["problem"], seconds=60)
            view = window.ask(f"{api}/references")
            assert seen["imported"] in [p["path"] for p in view["beside"]], (seen, view)
            made = window.ask(f"/api/{seen['imported']}")["reading"]["made_from"]
            assert made.endswith(".docx"), made
            print("  ok  it lies beside the paper")
            # from the start page: it belongs to no other paper
            window.ask("/api/visit", {"words": ""})
            window.until("the page where a search begins", lambda s: "scholar.google" in s["url"] and not s["loading"])
            # the other search site, which stays chosen
            window.ask("/api/browser/search", {"with": "google"})
            window.until("Google instead of Google Scholar", lambda s: "www.google." in s["url"] and s["search"] == "google" and not s["loading"])
            window.ask("/api/browser/go", {"to": "flow in narrow tubes"})
            print("     ", window.until("words are looked up there", lambda s: "flow" in s["url"] and "flow" in s["title"] and not s["loading"]))
            window.ask("/api/visit", {"words": ""})
            window.until("the next search begins there too", lambda s: "www.google." in s["url"] and not s["loading"])
            window.ask("/api/browser/go", {"to": f"http://127.0.0.1:{site.server_port}/files/no"})
            window.ask("/api/browser/close", {})
        finally:
            window.process.terminate()
            window.record.unlink(missing_ok=True)


main()
