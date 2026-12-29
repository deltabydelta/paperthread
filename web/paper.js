// The raw PDF with its highlights, and other papers that lie beside it as tabs.
// Like sources.js it can: draw(links, active), show(link), place(link).
import * as pdfjs from "./vendor/pdfjs/pdf.min.mjs";
import { EventBus, LinkTarget, PDFLinkService, PDFViewer } from "./vendor/pdfjs/pdf_viewer.mjs";
import { $, make, smooth } from "./common.js";

const VENDOR = "/web/vendor/pdfjs/";
const inside = (x, y) => ([x0, y0, x1, y1]) => x >= x0 && x <= x1 && y >= y0 && y <= y1;
const cssBox = ([x0, y0, x1, y1]) => `left:${x0 * 100}%;top:${y0 * 100}%;width:${(x1 - x0) * 100}%;height:${(y1 - y0) * 100}%`;

/**
 * `main` is the address of the paper that is shown first, such as papers/smith-2020. A link without a paper leads into it.
 * `pick(link)` is called for a click on a highlight, `cite(entries, box)` for one on a citation, `moved` when something
 * on the page has moved, `turned(path)` when another paper is shown.
 */
export function openPaper({ main, pick, cite, moved, turned, ready: whenReady }) {
  const scroller = $("scroller");
  let links = [], active = null, ready = false, fitted = true, current = null, wanted = null;
  const cites = new Map();              // path -> [{page, rects, entries, here}]
  const papers = new Map();             // path -> {pdf, top, left}: what was opened, and where the reader was
  $("paper").hidden = false;

  pdfjs.GlobalWorkerOptions.workerSrc = VENDOR + "pdf.worker.min.mjs";
  const eventBus = new EventBus();
  const linkService = new PDFLinkService({ eventBus, externalLinkTarget: LinkTarget.BLANK, externalLinkRel: "noopener noreferrer" });
  const viewer = new PDFViewer({ container: scroller, viewer: $("viewer"), eventBus, linkService,
    annotationMode: pdfjs.AnnotationMode.ENABLE, imageResourcesPath: VENDOR + "images/" });
  linkService.setViewer(viewer);
  const sheet = n => (ready ? viewer.getPageView(n - 1)?.div : null);
  const paperOf = link => link.paper ?? main;

  // ---- the size of the page

  const where = () => { $("where").textContent = `Page ${viewer.currentPageNumber} of ${viewer.pagesCount}`; };
  const refit = () => { if (ready && fitted) viewer.currentScaleValue = "page-width"; moved(); };
  new ResizeObserver(refit).observe(scroller);
  $("fit").onclick = () => { fitted = true; refit(); };
  $("larger").onclick = () => { fitted = false; viewer.increaseScale(); moved(); };
  $("smaller").onclick = () => { fitted = false; viewer.decreaseScale(); moved(); };
  scroller.addEventListener("scroll", moved, { passive: true });

  // ---- highlights and citations

  function drawPage(n) {
    const page = sheet(n);
    if (!page) return;
    page.querySelectorAll(":scope > .marks").forEach(old => old.remove());
    const marks = links.filter(l => l.page === n && paperOf(l) === current).flatMap(l => l.rects.map(r =>
      make("i", { className: (l.type === "box" ? "box" : "") + (l.key === active ? " on" : ""), style: cssBox(r) })));
    const lines = (cites.get(current) ?? []).filter(c => c.page === n).flatMap(c => c.rects.map(r =>
      make("i", { className: `cite${c.here ? " here" : ""}`, style: cssBox(r) })));
    if (marks.length || lines.length) page.append(make("div", { className: "marks" }, ...marks, ...lines));
  }

  function drawAll() {
    if (ready) for (let n = 1; n <= viewer.pagesCount; n++) drawPage(n);
  }

  /** The page under the pointer and the place on it, from 0 to 1. */
  function spot(event) {
    const page = event.target.closest?.(".page");
    if (!page) return null;
    const box = page.getBoundingClientRect();
    return { page, n: Number(page.dataset.pageNumber), x: (event.clientX - box.left) / box.width, y: (event.clientY - box.top) / box.height };
  }

  function markAt(event) {
    const at = spot(event);
    if (!at) return null;
    const hits = links.filter(l => paperOf(l) === current && l.page === at.n && l.rects.some(inside(at.x, at.y)));
    // Two notes can rest on the same sentence: a second click moves on to the next one.
    return hits[(hits.findIndex(l => l.key === active) + 1) % hits.length] ?? null;
  }

  function citeAt(event) {
    const at = spot(event);
    const near = ([x0, y0, x1, y1]) => inside(at.x, at.y)([x0 - 0.004, y0 - 0.002, x1 + 0.004, y1 + 0.002]);   // a raised number is small
    return at && (cites.get(current) ?? []).find(c => c.page === at.n && c.rects.some(near));
  }

  scroller.addEventListener("mousemove", e => scroller.classList.toggle("over-mark", !!(citeAt(e) ?? markAt(e))));
  // before the PDF's own link, which would only jump to the list at the end
  scroller.addEventListener("click", e => {
    if (!getSelection().isCollapsed) return;
    const hit = citeAt(e);
    if (hit) {
      e.preventDefault();
      e.stopPropagation();
      return cite(hit.entries, onWindow(hit));
    }
    const mark = markAt(e);
    if (mark && !e.target.closest("a")) pick(mark);
  }, true);

  function onWindow({ page, rects }) {
    const box = sheet(page).getBoundingClientRect(), [x0, y0, x1, y1] = rects[0];
    return { left: box.left + x0 * box.width, right: box.left + x1 * box.width, top: box.top + y0 * box.height, bottom: box.top + y1 * box.height };
  }

  /** The words that the reader has marked, with their place. */
  function marked() {
    const selection = getSelection(), text = selection.toString().replace(/\s+/g, " ").trim();
    if (!text || !selection.rangeCount) return null;
    const range = selection.getRangeAt(0);
    const from = range.startContainer.parentElement?.closest(".page");
    if (!from || !scroller.contains(from)) return null;
    const box = from.getBoundingClientRect(), rows = [];
    for (const r of range.getClientRects()) {
      if (r.width < 1 || r.height < 1 || r.top < box.top || r.bottom > box.bottom + 1) continue;
      const row = rows.find(o => Math.abs((o[1] + o[3]) / 2 - (r.top + r.bottom) / 2) < r.height / 2);
      if (row) Object.assign(row, [Math.min(row[0], r.left), Math.min(row[1], r.top), Math.max(row[2], r.right), Math.max(row[3], r.bottom)]);
      else rows.push([r.left, r.top, r.right, r.bottom]);
    }
    if (!rows.length) return null;
    const part = v => Math.min(Math.max(v, 0), 1);
    const rects = rows.map(([a, b, c, d]) => [part((a - box.left) / box.width), part((b - box.top) / box.height),
      part((c - box.left) / box.width), part((d - box.top) / box.height)]);
    const [first] = rows;
    return { paper: current, page: Number(from.dataset.pageNumber), words: text, rects,
      box: { left: first[0], right: first[2], top: first[1], bottom: rows.at(-1)[3] } };
  }

  // ---- opening and turning to another paper

  eventBus.on("pagesinit", () => { viewer.currentScaleValue = "page-width"; });
  eventBus.on("pagesloaded", () => {
    ready = true;
    fitted = true;
    drawAll();
    where();
    const { top = 0, left = 0 } = papers.get(current);
    scroller.scrollTo({ top, left });
    const link = wanted;
    wanted = null;
    if (link) show(link);
    turned(current);
    moved();
  });
  eventBus.on("pagerendered", e => drawPage(e.pageNumber));   // a redraw removes what lies on the page
  eventBus.on("pagechanging", where);

  function turnTo(path) {
    if (path === current) return papers.get(path).pdf;
    if (current) Object.assign(papers.get(current), { top: scroller.scrollTop, left: scroller.scrollLeft });
    current = path;
    ready = false;
    if (!papers.has(path)) {
      papers.set(path, { pdf: pdfjs.getDocument({ url: `/read/${path}/paper.pdf`, cMapUrl: VENDOR + "cmaps/", cMapPacked: true,
        standardFontDataUrl: VENDOR + "standard_fonts/", wasmUrl: VENDOR + "wasm/", iccUrl: VENDOR + "iccs/",
        isEvalSupported: false }).promise });
    }
    return papers.get(path).pdf.then(pdf => {
      if (current !== path) return;         // the reader has turned on already
      linkService.setDocument(pdf, null);
      viewer.setDocument(pdf);
    });
  }

  function show(link) {
    if (paperOf(link) !== current || !ready) {
      wanted = link;
      return void turnTo(paperOf(link));
    }
    const page = sheet(link.page);
    if (!page) return;
    const [x0, y0, , y1] = link.rects[0];
    const tall = (y1 - y0) * page.offsetHeight > scroller.clientHeight * 0.6;
    const top = page.offsetTop + y0 * page.offsetHeight - (tall ? 40 : scroller.clientHeight * 0.35);
    const left = page.offsetWidth > scroller.clientWidth ? page.offsetLeft + x0 * page.offsetWidth - 60 : 0;
    scroller.scrollTo({ top, left, behavior: smooth() });
  }

  const opened = main ? turnTo(main) : Promise.resolve();
  const first = () => { eventBus.off("pagesloaded", first); whenReady(); };
  eventBus.on("pagesloaded", first);

  return {
    opened, show, turnTo, marked,
    get current() { return current; },
    draw(all, chosen) {
      const before = links.find(l => l.key === active), same = links === all;
      links = all;
      active = chosen;
      if (!same) return drawAll();
      const now = links.find(l => l.key === active);
      for (const n of new Set([before?.page, now?.page])) if (n) drawPage(n);
    },
    /** The places of a paper that point to its references. */
    citations(path, all) {
      cites.set(path, all);
      if (path === current) drawAll();
    },
    /** Gives up a paper whose tab was closed. */
    forget(path) {
      papers.get(path)?.pdf.then(pdf => pdf.destroy()).catch(() => {});
      papers.delete(path);
    },
    /** The end of the thread: a point on the window, and the frame that it can be scrolled out of. */
    place(link) {
      const page = paperOf(link) === current && sheet(link.page);
      if (!page) return null;
      const box = page.getBoundingClientRect();
      const [x0, y0, , y1] = link.rects.reduce((a, b) => (b[0] < a[0] - 0.005 ? b : a));   // the row nearest the notes
      const middle = (y0 + (link.type === "box" ? y0 : y1)) / 2;
      return { x: box.left + x0 * box.width - 5, y: box.top + middle * box.height, frame: scroller.getBoundingClientRect() };
    },
  };
}
