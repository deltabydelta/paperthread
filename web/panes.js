// Up to three papers on the screen, and the way back after a walk through the links between them.
//
// Notes, citations and linked sentences lead into papers. Such a jump never takes the main source away when there is another
// pane that can give way. The first jump remembers where the reader was, and one button leads back there.
import { $, button, make } from "./common.js";
import { openPane } from "./pane.js";
import { forget, isReplaced } from "./pdfs.js";
import { withKey } from "./shortcuts.js";

export const MOST = 3;
const KEEP = "arranged", LIT = "highlights";
const ARRANGEMENTS = {
  row: ["Side by side", "M3 4h14v12H3zM10 4v12"],
  column: ["Above each other", "M3 4h14v12H3zM3 10h14"],
  large: ["One large, two small", "M3 4h14v12H3zM11 4v12M11 10h6"],
};
const LEAST_SHARE = 0.15;
const READABLE = 360;             // pixels: papers beside each other should not be narrower, unless the reader wants it

/**
 * `main` is the paper that a link without a paper leads into. `nameOf(path)` gives a short name, `pinned()` the papers that have
 * the places 1 to 3, `several()` says whether the reading has more than one paper. `spots(path)` and `lines(path)` are further
 * things on the pages, see pane.js. `pick(link)` is called for a click on evidence, `cite(entries, box)` for one on a citation,
 * `moved()` when something has moved, `opened(pane)` when a paper is shown in a pane, `turned(path)` when another paper is the one
 * in use, `chose()` when the reader has marked words or let them go, `ready()` once.
 */
export function openPanes({ main, nameOf, pinned, several, spots, lines, pick, cite, moved, opened, turned, chose, ready }) {
  const room = $("panes"), panes = [], places = new Map();       // places: path -> where the reader was when it was closed
  let filler = null;                     // the pane that a chosen paper goes into: the one that the reader used last by hand
  let focus = null, links = [], active = null, isStarted = false;
  let chosen = localStorage.getItem(KEEP);        // the arrangement that the reader wants, or null: then the room decides
  let shares = [0.5, 0.5];               // how far the first line stands, and the second one in the rest
  const cites = new Map();               // path -> [{page, rects, entries, here}]
  let isLit = localStorage.getItem(LIT) !== "off";        // the evidence of all notes is marked, or only what is chosen
  let walk = null;                       // since the first jump: {paths, focus, starts: path -> place, landed: path -> link}
  $("paper").hidden = false;

  const paneOf = path => panes.find(p => p.path === path);
  const paperOf = link => link.paper ?? main;

  // ---- what lies on the pages

  const allSpots = path => [
    ...(cites.get(path) ?? []).map(c => ({ page: c.page, rects: c.rects, className: `cite${c.here ? " here" : ""}`, first: true, near: [0.004, 0.002],
      press: box => cite(c.entries, box) })),
    ...links.filter(l => l.rects && !l.lost && paperOf(l) === path && (isLit || l.key === active)).map(l => ({ key: l.key, page: l.page, rects: l.rects,
      className: `evidence${l.type === "box" ? " box" : ""}${l.key === active ? " on" : ""}`, press: () => pick(l) })),
    ...spots(path)];

  // ---- how the panes share the room

  const arrangement = () => {
    const how = chosen ?? (room.clientWidth >= READABLE * panes.length ? "row" : "column");
    return how === "large" && panes.length < MOST ? "row" : how;
  };

  const lineBetween = k => {
    const node = make("div", { className: "pane-line", role: "separator", tabIndex: 0, ariaLabel: "Size of the papers", title: "Pull this line" });
    const put = share => { shares[k] = Math.min(Math.max(share, LEAST_SHARE), 1 - LEAST_SHARE); arrange(); };
    const isUpright = () => (arrangement() === "large" ? k === 0 : arrangement() === "row");
    const shareAt = e => {
      const box = room.getBoundingClientRect(), upright = isUpright(), all = upright ? box.width : box.height;
      const at = (upright ? e.clientX - box.left : e.clientY - box.top) / all;
      return k === 0 || arrangement() === "large" ? at : (at - shares[0]) / (1 - shares[0]);
    };
    node.addEventListener("pointerdown", e => {
      node.setPointerCapture(e.pointerId);
      const pull = m => put(shareAt(m));
      node.addEventListener("pointermove", pull);
      node.addEventListener("lostpointercapture", () => node.removeEventListener("pointermove", pull), { once: true });
    });
    node.addEventListener("keydown", e => {
      const by = { ArrowLeft: -0.03, ArrowUp: -0.03, ArrowRight: 0.03, ArrowDown: 0.03 }[e.key];
      if (by) { e.preventDefault(); put(shares[k] + by); }
    });
    return Object.assign(node, { isUpright });
  };
  const evenly = () => [panes.length === MOST && arrangement() !== "large" ? 1 / 3 : 0.5, 0.5];

  const separators = [lineBetween(0), lineBetween(1)];
  room.append(...separators);

  function arrange() {
    const n = panes.length, how = arrangement(), [a, b] = shares;
    const fr = v => `minmax(0, ${v.toFixed(4)}fr)`;
    const three = [fr(a), fr((1 - a) * b), fr((1 - a) * (1 - b))], two = [fr(a), fr(1 - a)];
    const tracks = (n === 1 ? [fr(1)] : n === 2 ? two : three).join(" 9px ");
    room.style.gridTemplate = how === "large" ? `${fr(b)} 9px ${fr(1 - b)} / ${two.join(" 9px ")}`
      : how === "row" ? `minmax(0, 1fr) / ${tracks}` : `${tracks} / minmax(0, 1fr)`;
    const areas = how === "large" ? ["1 / 1 / 4 / 2", "1 / 3 / 2 / 4", "3 / 3 / 4 / 4"] : [1, 3, 5].map(k => (how === "row" ? `1 / ${k}` : `${k} / 1`));
    const between = how === "large" ? ["1 / 2 / 4 / 3", "2 / 3 / 3 / 4"] : [2, 4].map(k => (how === "row" ? `1 / ${k}` : `${k} / 1`));
    panes.forEach((p, k) => { p.node.style.gridArea = areas[k]; });
    separators.forEach((line, k) => {
      line.hidden = k > n - 2;
      line.style.gridArea = between[k];
      line.classList.toggle("upright", line.isUpright());
    });
    $("arrange").hidden = n < 2;
    for (const choice of $("arrange").children) {
      choice.ariaPressed = String(choice.value === how);
      choice.hidden = choice.value === "large" && n < MOST;
    }
  }

  $("arrange").replaceChildren(...Object.entries(ARRANGEMENTS).map(([value, [title, path]]) => {
    const node = make("button", { type: "button", value, title, ariaLabel: title });
    node.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="${path}"/></svg>`;
    node.onclick = () => { chosen = value; shares = evenly(); localStorage.setItem(KEEP, value); arrange(); };
    return node;
  }));

  // ---- the names above the panes, and the bar

  function drawHeads() {
    const pins = pinned();
    for (const p of panes) {
      const place = pins.indexOf(p.path) + 1, alone = panes.length === 1;
      p.head.hidden = alone;
      p.node.classList.toggle("in-use", !alone && p === focus);
      if (alone || !p.path) continue;
      p.head.replaceChildren(place ? make("b", { className: "place", textContent: place, title: place === 1 ? "Your main source" : `Your paper ${place}` }) : "",
        make("span", { textContent: nameOf(p.path), title: nameOf(p.path) }),
        Object.assign(button("×", () => close(p), "close"), { title: "Close this pane. The paper stays here in the list", ariaLabel: `Close the pane of ${nameOf(p.path)}` }));
    }
    drawBar();
  }

  function drawBar() {
    const { now, of } = focus.page;
    $("where").textContent = of ? `Page ${now} of ${of}` : "";
    const pins = pinned().filter(Boolean), away = pins.some(path => !paneOf(path)), back = $("back");
    // it keeps its place in the bar also while there is no way back, so that the other tools stay where they are
    back.hidden = !several();
    back.disabled = !(walk || away);
    const to = pins[0] ?? walk?.focus, words = pins.length > 1 ? "Back to my papers" : pinned()[0] ? "Back to main source" : to ? `Back to ${nameOf(to)}` : "Back";
    if (back.lastChild.textContent !== words) back.lastChild.textContent = words;
    back.title = withKey(back.disabled ? "Leads back after you have followed a link" : `${words}: the papers as they were before you followed a link`, "back");
  }

  new ResizeObserver(() => { if (!chosen) arrange(); }).observe(room);
  $("fit").onclick = () => focus.fit();
  $("larger").onclick = () => focus.larger();
  $("smaller").onclick = () => focus.smaller();
  $("highlights").ariaPressed = String(isLit);
  $("highlights").onclick = () => {
    isLit = !isLit;
    localStorage.setItem(LIT, isLit ? "on" : "off");
    $("highlights").ariaPressed = String(isLit);
    draw();
  };

  // ---- opening and closing panes

  function add(at = panes.length) {
    const pane = openPane({ spots: allSpots, lines, moved, changed: () => { if (pane === focus) drawBar(); },
      chose: () => {
        if (pane.marked()) for (const p of panes) if (p !== pane) p.unmark();        // only one thing is marked at a time
        chose();
      },
      ready: p => {
        opened(p);
        if (!isStarted) { isStarted = true; ready(); }
      } });
    pane.node.addEventListener("pointerdown", () => { filler = pane; use(pane); }, true);
    pane.node.addEventListener("focusin", () => use(pane));
    panes.splice(at, 0, pane);
    room.append(pane.node);
    shares = evenly();
    arrange();
    return pane;
  }

  function close(pane) {
    if (panes.length === 1) return;
    if (pane.path) places.set(pane.path, pane.placeNow());
    panes.splice(panes.indexOf(pane), 1);
    pane.close();
    shares = evenly();
    if (focus === pane) focus = panes[0];
    arrange();
    use(focus, true);
  }

  /** From now on the tools and the lists belong to this pane. */
  function use(pane, always = false) {
    if (pane === focus && !always) return;
    focus = pane;
    drawHeads();
    if (pane.path) turned(pane.path);
  }

  /** Shows a paper in a pane, where the reader left it or where `then` says. */
  function put(pane, path, then = {}) {
    if (pane.path && pane.path !== path) places.set(pane.path, pane.placeNow());
    const opened = pane.open(path, then.place || then.link ? then : { place: places.get(path) });
    drawHeads();
    if (pane === focus) turned(path);
    return opened;
  }

  /**
   * The reader chooses a paper by themself. One paper after the other goes into the same pane, also when some of them are on
   * the screen already, and the main source stays when there is another pane.
   */
  function turnTo(path) {
    const there = paneOf(path);
    if (there) { use(there); return there.open(path); }
    const pane = [filler, focus].find(p => panes.includes(p) && (panes.length === 1 || p.path !== pinned()[0])) ?? givesWay(null) ?? focus;
    filler = pane;
    const opened = put(pane, path);
    use(pane);
    return opened;
  }

  /** Shows a paper beside the others. When there is no more room, it takes the place of one that is not the main source. */
  function beside(path) {
    const there = paneOf(path);
    if (there) return use(there);
    const pane = panes.length < MOST ? add() : givesWay(focus) ?? focus;
    filler = pane;
    put(pane, path);
    return use(pane, true);
  }

  /** The pane that can show something else: not the main source, and not `origin`. */
  const givesWay = origin => panes.findLast(p => p !== origin && p.path !== pinned()[0]);

  // ---- jumps, and the way back

  /** Has the reader gone on by hand since a jump brought them to `link`? */
  function hasLeft(pane, link) {
    const now = pane.placeNow(), page = pane.scroller.querySelector(".page");
    if (!now || !page) return true;
    return Math.abs(now.n + now.y - link.page - link.rects[0][1]) * page.offsetHeight > 1.2 * pane.scroller.clientHeight;
  }

  /** `paneFor` chooses the pane, and may open one: so it is asked after the present state is remembered. */
  function jump(path, link, paneFor) {
    walk ??= { paths: panes.map(p => p.path), focus: focus.path, starts: new Map(), landed: new Map() };
    for (const p of panes) {
      const landed = walk.landed.get(p.path);
      if (landed && !hasLeft(p, landed)) continue;            // still in the middle of the walk
      walk.starts.set(p.path, p.placeNow());
      walk.landed.delete(p.path);
    }
    walk.landed.set(path, link);
    const pane = paneOf(path) ?? paneFor();
    put(pane, path, { link });
    use(pane, true);
  }

  function back() {
    const pins = pinned().filter(Boolean), starts = walk?.starts ?? new Map();
    let paths = pins.length > 1 ? pins : walk?.paths ?? pins;
    if (pins.length === 1 && !paths.includes(pins[0])) paths = pins;
    const first = pins[0] ?? walk.focus;
    walk = null;
    while (panes.length > paths.length) close(panes.findLast(p => !paths.includes(p.path)) ?? panes.at(-1));
    while (panes.length < paths.length) add();
    // what is on the screen stays in its pane, so that nothing moves without need
    const free = panes.filter(p => !paths.includes(p.path));
    for (const path of paths) {
      const place = starts.get(path) ?? undefined, there = paneOf(path) ?? free.shift();
      if (there.path === path) { if (place) there.open(path, { place }); } else put(there, path, { place: place ?? places.get(path) });
    }
    use(paneOf(first) ?? panes[0], true);
  }
  $("back").onclick = back;

  /** Evidence from the notes, or a passage from the talk. */
  function show(link) {
    if (link.lost) return;
    jump(paperOf(link), link, () => (focus.path === pinned()[0] ? givesWay(focus) : null) ?? focus);
  }

  /** The other end of a linked sentence. Both ends are on the screen then. */
  function follow(end, origin) {
    jump(paperOf(end), end, () => (panes.length > 1 ? givesWay(origin) : null) ?? (panes.length < MOST ? add() : origin));
  }

  const draw = path => { for (const p of panes) if (!path || p.path === path) p.draw(); };

  return {
    show, follow, turnTo, beside, draw, use,
    /** Begins with these papers. */
    start(paths) {
      const list = paths.length ? paths : [main];
      const opened = list.map((path, k) => { const pane = add(); if (!k) focus = pane; return path ? pane.open(path) : null; });
      use(focus, true);
      return Promise.all(opened);
    },
    get panes() { return panes; },
    get focus() { return focus; },
    get current() { return focus?.path; },
    paneOf,
    marked: () => panes.map(p => p.marked()).find(Boolean) ?? null,
    unmark: () => panes.map(p => p.unmark()).some(Boolean),
    paneAt: (x, y) => panes.find(p => { const b = p.scroller.getBoundingClientRect(); return x >= b.left && x <= b.right && y >= b.top && y <= b.bottom; }),
    /** The evidence of the notes, and the link that is chosen. */
    setLinks(all, chosen) {
      const before = links.find(l => l.key === active), same = links === all;
      [links, active] = [all, chosen];
      if (!same) return draw();
      for (const l of [before, links.find(l => l.key === active)]) if (l?.rects) paneOf(paperOf(l))?.draw(l.page);
      return undefined;
    },
    /** The places of a paper that point to its references. */
    citations(path, all) { cites.set(path, all); draw(path); },
    /** The names or the places of the papers may have changed. */
    drawHeads,
    /** Gives up a paper that was taken out. `other` is shown when nothing else is left. */
    leave(path, other) {
      const pane = paneOf(path);
      if (pane && panes.length > 1) close(pane); else if (pane) put(pane, other);
      if (walk) { walk.paths = walk.paths.filter(p => p !== path); if (!walk.paths.length || walk.focus === path) walk = null; }
      places.delete(path);
      forget(path);
      drawHeads();
    },
    /** `version` belongs to the PDF that the paper has now. */
    follows(path, version) {
      if (!isReplaced(path, version)) return;
      forget(path);
      paneOf(path)?.reopen();
    },
    /** The end of the thread: a point on the window, and the frame that it can be scrolled out of. */
    place(link) {
      const pane = !link.lost && paneOf(paperOf(link)), rows = link.rects ?? [];
      if (!pane || !rows.length) return null;
      const near = rows.reduce((a, b) => (b[0] < a[0] - 0.005 ? b : a)), box = pane.boxOf({ ...link, rects: [near] });   // the row nearest the notes
      if (!box) return null;
      return { x: box.left - 5, y: link.type === "box" ? box.top : (box.top + box.bottom) / 2, frame: pane.scroller.getBoundingClientRect() };
    },
  };
}
