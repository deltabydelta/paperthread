// One paper on the screen: the raw PDF with everything that lies on its pages, and the room for comments between its lines.
//
// The PDF is never changed. Where a comment stands, the picture of the page is drawn again with a gap, and the text that can
// be marked moves along. All places that come in or go out are places in the file, in parts of the width and height of a page.
import { cutOf, knownCut, pdfOf, VENDOR, wordsOf } from "./pdfs.js";       // first: it loads the library that the viewer needs
import { EventBus, LinkTarget, PDFLinkService, PDFViewer } from "./vendor/pdfjs/pdf_viewer.mjs";
import { make, shape, smooth } from "./common.js";
import { layOut } from "./gaps.js";
import { openMarking } from "./marking.js";

const AROUND = 8;                       // pixels above and below a comment
const RENDERED = 3;                     // pdf.js: the page is drawn
const BETWEEN = 0.0025;                 // of the height of a page: so far around a cut the white between two lines is looked for
const FLAT = layOut([]);
const BY_HAND = ["wheel", "touchmove", "pointerdown", "keydown"];
const ARRIVING = 1200;                  // milliseconds
const inside = (x, y, [x0, y0, x1, y1]) => x >= x0 && x <= x1 && y >= y0 && y <= y1;
const percent = v => `${v * 100}%`;

/**
 * `spots(path)` gives what lies on the pages: {page, rects, className, press(box, event), near, first}. A click takes the first
 * one with `first`, and of the others the one after the last that was pressed. `ink(path)` gives the marks of the
 * edit mode.
 * `moved()` is called when something on the page has moved, `ready(pane)` when a paper is shown, `changed()` when another page
 * or another paper stands in the pane, `chose()` when the reader has marked words or let them go.
 */
export function openPane({ spots, ink, moved, ready, changed, chose }) {
  const viewerNode = make("div", { className: "pdfViewer" }), over = make("div", { className: "over" });
  const scroller = make("div", { className: "scroller", tabIndex: 0 }, viewerNode, over);
  const node = make("section", { className: "pane" }, make("header", { className: "pane-head", hidden: true }), make("div", { className: "pane-frame" }, scroller));
  let path = null, isReady = false, fitted = true, wanted = null, boxes = [], pressed = null, waiting = false;
  let aim = null;                       // {link, until}: the page is on its way there, and must arrive also when it is laid out anew
  const layouts = new Map();            // page -> how it is laid out, as far as it has gaps

  const eventBus = new EventBus();
  const linkService = new PDFLinkService({ eventBus, externalLinkTarget: LinkTarget.BLANK, externalLinkRel: "noopener noreferrer" });
  const until = new AbortController(), { signal } = until;
  let viewer;

  // ---- a page and its places

  const viewOf = n => (isReady ? viewer.getPageView(n - 1) : null);
  const layoutOf = n => layouts.get(n) ?? FLAT;

  /** The size of a page in points, as it is shown. */
  function sizeOf(n) {
    const { rawDims: { pageWidth, pageHeight }, rotation } = viewOf(n).viewport;
    return rotation % 180 ? { width: pageHeight, height: pageWidth } : { width: pageWidth, height: pageHeight };
  }

  /** A page on the window: its box, and the height that it has in the file. */
  function sheetOf(n) {
    const { div } = viewOf(n), box = div.getBoundingClientRect(), { width, height } = sizeOf(n);
    return { div, box, tall: box.width * height / width };
  }

  /** The box of a part of page n, in pixels from the upper left corner of the page. */
  function lay(n, [x0, y0, x1, y1], width, tall) {
    const { shift } = layoutOf(n), x = (x0 + x1) / 2, up = y0 + shift(x, y0), down = y1 + shift(x, Math.max(y0, y1 - 1e-4));
    return { left: x0 * width, top: up * tall, right: x1 * width, bottom: down * tall };
  }

  function onWindow(n, rect) {
    const { box, tall } = sheetOf(n), b = lay(n, rect, box.width, tall);
    return { left: box.left + b.left, right: box.left + b.right, top: box.top + b.top, bottom: box.top + b.bottom };
  }

  /** The page at a point of the window, and the place on it. With `n` that page, also when the point lies beside it. */
  function at(clientX, clientY, n = null) {
    if (!isReady) return null;
    for (let k = n ?? 1; k <= (n ?? viewer.pagesCount); k++) {
      const { box, tall } = sheetOf(k);
      if (n === null && !(clientX >= box.left && clientX <= box.right && clientY >= box.top && clientY <= box.bottom)) continue;
      const part = v => Math.min(Math.max(v, 0), 1), x = part((clientX - box.left) / box.width);
      return { n: k, x, y: part(layoutOf(k).back(x, (clientY - box.top) / tall)) };
    }
    return null;
  }

  // ---- the size of the page

  /** Changes the size of the pages, and the reader keeps their place. */
  function rescale(change) {
    if (!isReady) return;
    const place = placeNow();
    change();
    arrangeNow(place);
  }
  const refit = () => rescale(() => { if (fitted) viewer.currentScaleValue = "page-width"; });

  // ---- what lies on a page

  const spotsOn = n => spots(path).filter(s => s.page === n);

  /** Where a part of page n lies on the sheet that shows it. */
  function styleOf(n, rect) {
    const b = lay(n, rect, 1, 1), tall = 1 + layoutOf(n).more;
    return `left:${percent(b.left)};top:${percent(b.top / tall)};width:${percent(b.right - b.left)};height:${percent((b.bottom - b.top) / tall)}`;
  }

  /** The same for a point of the page. */
  const pointOf = (n, [x, y]) => { const { left, top } = lay(n, [x, y, x, y], 1, 1); return `left:${percent(left)};top:${percent(top / (1 + layoutOf(n).more))}`; };

  function drawPage(n) {
    const view = viewOf(n);
    if (!view) return;
    const { div } = view, { width, height } = sizeOf(n), layout = layoutOf(n), tall = 1 + layout.more;
    div.querySelectorAll(":scope > .marks").forEach(old => old.remove());
    const marks = spotsOn(n).flatMap(s => s.rects.map((r, i) =>
      make("i", { className: `${s.className}${i === s.rects.length - 1 ? " tail" : ""}`, title: s.title ?? "", style: styleOf(n, r) })));
    const own = ink(path).filter(l => l.page === n && !l.lost), strokes = own.filter(l => !l.rects && !l.typed), felts = own.filter(l => l.rects);
    const ofInk = (node, { id, color = "" }) => { Object.assign(node.dataset, { ink: id, color }); return node; };
    if (felts.length) marks.unshift(make("div", { className: "felts" }, ...felts.flatMap(l => l.rects.map(r => ofInk(make("i", { style: styleOf(n, r) }), l)))));
    marks.push(...own.filter(l => l.typed).map(l => ofInk(make("p", { className: "typed", textContent: l.typed, style: pointOf(n, l.points[0]) }), l)));
    if (strokes.length) {
      const d = ({ points }) => points.map(([x, y], i) => `${i ? "L" : "M"}${(x * width).toFixed(1)} ${((y + layout.shift(x, y)) * height).toFixed(1)}`).join("");
      marks.push(shape("svg", { class: "ink", viewBox: `0 0 ${width} ${height * tall}`, preserveAspectRatio: "none" },
        ...strokes.map(l => shape("path", { d: l.points.length > 1 ? d(l) : `${d(l)}l.1 0`, "data-ink": l.id, "data-color": l.color ?? "" }))));
    }
    if (marks.length) div.append(make("div", { className: "marks" }, ...marks));
    if (marking.run?.n === n) drawMarking();
  }

  function drawMarking() {
    const { run } = marking;
    viewerNode.querySelectorAll(".marking").forEach(old => old.remove());
    if (run && viewOf(run.n)) viewOf(run.n).div.append(make("div", { className: "marking" }, ...run.rects.map(r => make("i", { style: styleOf(run.n, r) }))));
  }

  const eachPage = action => { if (isReady) for (let n = 1; n <= viewer.pagesCount; n++) action(n); };

  /** Everything at this point that a click can mean something for. */
  function spotsAt(event) {
    const here = event.target.closest?.(".page") && at(event.clientX, event.clientY);
    if (!here) return [];
    return spotsOn(here.n).filter(s => s.press && s.rects.some(([x0, y0, x1, y1]) => {
      const [dx, dy] = s.near ?? [0, 0];              // a raised number is small
      return inside(here.x, here.y, [x0 - dx, y0 - dy, x1 + dx, y1 + dy]);
    }));
  }

  /** What a click at this point means. */
  function spotAt(event) {
    const hits = spotsAt(event);
    return hits.find(s => s.first) ?? hits[(hits.findIndex(s => s.key === pressed) + 1) % hits.length] ?? null;
  }

  scroller.addEventListener("mousemove", e => marking.isPulling || scroller.classList.toggle("over-mark", !!spotAt(e)));
  // before the PDF's own link, which would only jump to the list at the end
  scroller.addEventListener("click", e => {
    if (marking.pulled || e.shiftKey || e.detail > 1) return;           // it belongs to the marking of words
    const spot = spotAt(e);
    if (!spot || (!spot.first && e.target.closest("a"))) return;
    if (spot.first) { e.preventDefault(); e.stopPropagation(); }
    pressed = spot.key;
    spot.press(onWindow(spot.page, spot.rects[0]), e);
  }, true);

  // ---- the room for comments

  /** Draws the picture of a page again, with its gaps. */
  function compose(n) {
    const view = viewOf(n), wrapper = view?.div.querySelector(":scope > .canvasWrapper"), source = view?.canvas;
    const layout = layouts.get(n), old = wrapper?.querySelector(":scope > .composed");
    if (!layout) return void old?.remove();
    if (!wrapper || !source?.width || view.renderingState !== RENDERED) return;
    const canvas = old ?? make("canvas", { className: "composed" }), { width, height } = source;
    [canvas.width, canvas.height] = [width, Math.round(height * (1 + layout.more))];
    const context = canvas.getContext("2d"), pieces = layout.pieces();
    pieces.forEach(([x0, y0, x1, y1, down], i) => {
      const [a, b, c, d, by] = [x0 * width, y0 * height, x1 * width, y1 * height, down * height].map(Math.round), next = pieces[i + 1];
      if (c <= a || d <= b) return;
      context.drawImage(source, a, b, c - a, d - b, a, b + by, c - a, d - b);
      // The gap has the colours that the page has at the cut, so that a frame or a coloured box goes on through it. Of the rows
      // around the cut the lightest one counts at each point, or the lower ends of letters would go on too.
      const until = next?.[0] === x0 ? Math.round(next[1] * height) + Math.round(next[4] * height) : canvas.height;
      if (until <= d + by) return;
      const around = Math.round(BETWEEN * height);
      for (let row = Math.max(d - 1 - around, 0); row < Math.min(d + around, height); row++) {
        context.drawImage(source, a, row, c - a, 1, a, d + by, c - a, until - d - by);
        context.globalCompositeOperation = layout.isDark ? "darken" : "lighten";
      }
      context.globalCompositeOperation = "source-over";
    });
    if (!old) wrapper.append(canvas);
  }

  /** Moves the text that can be marked, and the links of the PDF, to where the picture shows them. */
  function shiftText(n) {
    const view = viewOf(n);
    if (!view || (!layouts.has(n) && !view.div.dataset.shifted)) return;
    const { shift } = layoutOf(n), { height } = sizeOf(n);
    view.div.dataset.shifted = "yes";
    for (const part of view.div.querySelectorAll(":scope > .textLayer :is(span, br), :scope > .annotationLayer > section")) {
      const { left, top, height: high } = part.style;
      if (!top.endsWith("%")) continue;
      const size = parseFloat(high) / 100 || (parseFloat(part.style.getPropertyValue("--font-height")) || 0) / height;
      const down = shift(parseFloat(left) / 100 + 0.002, parseFloat(top) / 100 + size / 2);
      part.style.translate = down ? `0 calc(var(--total-scale-factor) * ${(down * height).toFixed(2)}px)` : "";
    }
  }

  function arrange() {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(() => { waiting = false; if (isReady) arrangeNow(); });
  }

  function arrangeNow(place = placeNow()) {
    const pages = new Map(), before = new Set(layouts.keys());
    for (const box of boxes) {
      const line = box.rects.at(-1), cut = knownCut(path, box.page, line);
      box.node.hidden = !cut;
      if (!cut) {
        const of = path;
        cutOf(of, box.page, line).then(() => { if (of === path) arrange(); }, () => {});
        continue;
      }
      if (!pages.has(box.page)) pages.set(box.page, []);
      pages.get(box.page).push({ box, cut });
    }
    layouts.clear();
    for (const [n, list] of pages) {
      const { box: { width }, tall } = sheetOf(n);
      for (const { box, cut } of list) box.node.style.width = `${(cut.box[1] - cut.box[0]) * width}px`;
      const layout = layOut(list.map(({ box, cut }) => ({ cut, room: (box.node.offsetHeight + 2 * AROUND) / tall })));
      layout.isDark = list[0].cut.isDark;
      layouts.set(n, layout);
      before.add(n);
    }
    for (const n of before) {
      const { div } = viewOf(n), layout = layouts.get(n);
      div.classList.toggle("gapped", !!layout);
      if (layout) div.style.setProperty("--tall", sizeOf(n).height * (1 + layout.more));
      compose(n);
      shiftText(n);
      drawPage(n);
    }
    for (const [n, list] of pages) {              // now that every page has its height
      const { div } = viewOf(n), { box: { width }, tall } = sheetOf(n);
      list.forEach(({ box, cut }, k) => Object.assign(box.node.style,
        { left: `${div.offsetLeft + cut.box[0] * width}px`, top: `${div.offsetTop + layouts.get(n).top(k) * tall + AROUND}px` }));
    }
    if (aim && performance.now() < aim.until) show(aim.link, "instant");
    else if (place) goTo(place);
    moved();
  }

  const grown = new ResizeObserver(arrange);

  /** The comments of the paper: {page, rects, node}. Those of one page stand in their order from the top. */
  function putBoxes(list) {
    for (const old of boxes) if (!list.some(b => b.node === old.node)) { grown.unobserve(old.node); old.node.remove(); }
    for (const b of list) if (b.node.parentNode !== over) { over.append(b.node); grown.observe(b.node); }
    boxes = list;
    arrange();
  }

  // ---- where the reader is

  /** The place at the upper edge of the pane. */
  function placeNow() {
    if (!isReady) return null;
    const top = scroller.scrollTop;
    for (let n = 1; n <= viewer.pagesCount; n++) {
      const { div } = viewOf(n);
      if (div.offsetTop + div.offsetHeight <= top && n < viewer.pagesCount) continue;
      const { box, tall } = sheetOf(n), there = (top - div.offsetTop) / tall, x = 0.3;
      const y = Math.max(0, layoutOf(n).back(x, Math.max(there, 0)));
      return { n, x, y, more: (there - y - layoutOf(n).shift(x, y)) * tall / box.width, left: scroller.scrollLeft };
    }
    return null;
  }

  function goTo({ n, x, y, more = 0, left = 0 }, behavior = "instant") {
    if (n > viewer.pagesCount) return;
    const { div } = viewOf(n), { box, tall } = sheetOf(n), top = div.offsetTop + (y + layoutOf(n).shift(x, y)) * tall + more * box.width;
    if (Math.abs(top - scroller.scrollTop) > 0.5 || left !== scroller.scrollLeft) scroller.scrollTo({ top, left, behavior });
  }

  /** Brings a place of the paper into sight. */
  function show({ page, rects }, behavior = smooth()) {
    if (!isReady || page > viewer.pagesCount) return;
    const { div } = viewOf(page), { box, tall } = sheetOf(page), b = lay(page, rects[0], box.width, tall);
    const isTall = b.bottom - b.top > scroller.clientHeight * 0.6;
    const top = div.offsetTop + b.top - (isTall ? 40 : scroller.clientHeight * 0.35);
    const left = div.offsetWidth > scroller.clientWidth ? div.offsetLeft + b.left - 60 : 0;
    aim ??= { link: { page, rects }, until: performance.now() + ARRIVING };
    scroller.scrollTo({ top, left, behavior });
  }

  for (const kind of BY_HAND) scroller.addEventListener(kind, () => { aim = null; }, { passive: true });

  // ---- the words that are marked

  const marking = openMarking({ scroller, at, path: () => path, draw: drawMarking, chose: () => chose(self),
    tallOf: n => { const { width, height } = sizeOf(n); return height / width; } });

  /** The words of this paper that the reader has marked, with their place. */
  function marked() {
    if (!marking.run || !isReady) return null;
    const { n, text, rects } = marking.run, boxes = rects.map(r => onWindow(n, r)), [first] = boxes, last = boxes.at(-1);
    return { paper: path, page: n, words: text, rects, box: { left: first.left, right: first.right, top: first.top, bottom: last.bottom },
      end: { x: last.right, y: last.bottom } };
  }

  // ---- opening a paper

  function start() {
    viewer = new PDFViewer({ container: scroller, viewer: viewerNode, eventBus, linkService, annotationMode: 1,
      imageResourcesPath: VENDOR + "images/", abortSignal: signal });
    linkService.setViewer(viewer);
    eventBus.on("pagesinit", () => { viewer.currentScaleValue = "page-width"; });
    eventBus.on("pagesloaded", () => {
      isReady = true;
      fitted = true;
      eachPage(drawPage);
      const { place, link } = wanted ?? {};
      [wanted, aim] = [null, null];
      ready(self);                          // its comments come first, so that their gaps are there at once
      arrangeNow(place ?? { n: 1, x: 0, y: 0 });
      if (link) show(link, "instant");
      changed();
      moved();
    });
    eventBus.on("pagerendered", e => { compose(e.pageNumber); drawPage(e.pageNumber); });   // a redraw removes what lies on the page
    eventBus.on("textlayerrendered", e => {
      shiftText(e.pageNumber);
      wordsOf(path, e.pageNumber).catch(() => {});         // so that they are there when the hand comes
    });
    eventBus.on("annotationlayerrendered", e => shiftText(e.pageNumber));
    eventBus.on("pagechanging", changed);
    scroller.addEventListener("scroll", moved, { passive: true });
    new ResizeObserver(refit).observe(scroller);
  }

  /** Shows a paper. `then` can hold a `place` to go to, or a `link` whose sentence is to be seen. */
  function open(to, then = {}) {
    if (to === path && isReady) {
      if (then.place) goTo(then.place, smooth());
      aim = null;
      if (then.link) show(then.link);
      return pdfOf(path);
    }
    wanted = then;
    if (to === path) return pdfOf(path);
    [path, isReady, pressed] = [to, false, null];
    layouts.clear();
    marking.clear();
    putBoxes([]);
    changed();
    return pdfOf(to).then(pdf => {
      if (path !== to) return;            // the reader has turned on already
      if (!viewer) start();
      linkService.setDocument(pdf, null);
      viewer.setDocument(pdf);
    });
  }

  const self = {
    node, scroller, open, show, marked, at, spotsAt, placeNow, putBoxes,
    unmark: marking.clear, markWord: marking.word,
    head: node.firstChild,
    get path() { return path; },
    get isReady() { return isReady; },
    get page() { return { now: viewer?.currentPageNumber ?? 1, of: viewer?.pagesCount ?? 0 }; },
    draw: n => { if (n) drawPage(n); else eachPage(drawPage); },
    fit() { fitted = true; refit(); },
    larger() { fitted = false; rescale(() => viewer.increaseScale()); },
    smaller() { fitted = false; rescale(() => viewer.decreaseScale()); },
    /** The box of a sentence on the window, or null when this pane does not show its page. */
    boxOf: ({ page, rects }, k = 0) => (isReady && page <= viewer.pagesCount ? onWindow(page, rects.at(k)) : null),
    /** Puts something on page n, with its upper left corner at a point. */
    pin(thing, n, point) { thing.style = pointOf(n, point); viewOf(n).div.append(thing); },
    /** The PDF file of the paper is another one now. */
    reopen() { const place = placeNow(), was = path; path = null; return open(was, { place }); },
    close() { until.abort(); viewer?.setDocument(null); viewer?.cleanup(); node.remove(); },
  };
  return self;
}
