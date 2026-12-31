// The list of all papers of the reading in a column of its own. It stays open until the reader closes it, and in a project
// with many papers it is open from the beginning.
import { $, button, count, make } from "../common.js";
import { bridges, comments, onChange as onRemarks } from "../remarks/state.js";
import { addButton } from "./add.js";
import { showPaperMenu } from "./paper.js";
import { isProject, onChange, openPaper, papers, pinned, putBeside, shownPaper, shownPapers } from "./state.js";

export const MOST_TABS = 8;             // a project with more papers begins with the list
const KEEP = "papers", FEW = 6;         // so few papers need no field to search in
const SLIM = 620;                       // pixels: with less room the column lies over the pages
const column = $("shelf"), opener = $("papers");
const seek = make("input", { type: "search", placeholder: "Find a paper", ariaLabel: "Find a paper", autocomplete: "off" });
const list = make("ul", { className: "rows" });
const nothing = make("li", { className: "quiet", textContent: "Nothing was found." });
const rows = new Map();                 // path -> {node, tell}
let whenTurned = () => {};

export const isOpen = () => !column.hidden;

const facts = path => [count(comments().filter(c => c.paper === path).length, "comment", "comments"),
  count(bridges().filter(b => b.ends.some(e => e.paper === path)).length, "link", "links")].filter(t => !t.startsWith("0 ")).join(", ");

/** The row of a paper. It is made once and only told what has changed, so that nothing moves or loses the focus under the hand. */
function rowOf(path) {
  const place = make("b", { className: "place" }), label = make("span", { className: "label" }), about = make("small");
  const name = make("button", { type: "button", className: "name", onclick: () => openPaper(path) }, label, about);
  const beside = Object.assign(button("", () => putBeside(path), "beside"), { title: "Show it beside the others" });
  beside.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 4h14v12H3zM11 4v12M14 8v4M12.500 10h3"/></svg>`;
  const more = Object.assign(button("⋯", e => showPaperMenu(e, path), "menu-of"), { title: "More" });
  const node = make("li", { className: "row" }, place, name, make("span", { className: "row-tools" }, beside, more));
  node.addEventListener("contextmenu", e => { e.preventDefault(); showPaperMenu(e, path); });
  const tell = paper => {
    const at = pinned().indexOf(path) + 1, isOn = path === shownPaper(), isShown = shownPapers().includes(path);
    Object.assign(place, { hidden: !at, textContent: at || "", title: at === 1 ? "Your main source" : `Your paper ${at}` });
    [label.textContent, name.title, about.textContent] = [paper.label, paper.title, facts(path)];
    about.hidden = !about.textContent;
    name.ariaCurrent = isOn ? "true" : null;
    node.classList.toggle("on", isOn);
    node.classList.toggle("shown", isShown && !isOn);
    beside.hidden = isShown;
    beside.ariaLabel = `Show ${paper.label} beside the others`;
    more.ariaLabel = `More for ${paper.label}`;
  };
  return { node, tell };
}

function draw() {
  const all = papers();
  opener.hidden = all.length < 2 && !isProject();
  opener.textContent = `Papers ${all.length}`;
  if (!isOpen()) return;
  const wanted = seek.value.toLowerCase().split(/\s+/).filter(Boolean);
  const order = ({ path }) => { const place = pinned().indexOf(path); return place < 0 ? pinned().length : place; };   // the main source comes first
  const found = all.filter(p => wanted.every(w => `${p.label} ${p.title}`.toLowerCase().includes(w))).sort((a, b) => order(a) - order(b));
  seek.hidden = all.length <= FEW;
  for (const path of rows.keys()) if (!all.some(p => p.path === path)) rows.delete(path);
  const nodes = found.map(p => {
    if (!rows.has(p.path)) rows.set(p.path, rowOf(p.path));
    rows.get(p.path).tell(p);
    return rows.get(p.path).node;
  });
  if (!nodes.length) nodes.push(nothing);
  if (nodes.length !== list.children.length || nodes.some((node, i) => node !== list.children[i])) list.replaceChildren(...nodes);
}

function open(on) {
  column.hidden = !on;
  opener.ariaExpanded = String(on);
  draw();
  whenTurned();
}

/** `turned` is called when the column has come or gone. */
export function setUpPapers(turned) {
  column.append(make("header", {}, make("h2", { textContent: "Papers" }), addButton()), seek, list);
  seek.oninput = draw;
  opener.onclick = () => { localStorage.setItem(KEEP, isOpen() ? "closed" : "open"); open(!isOpen()); };
  // A container query could do this, but WebKit lays its box out twice, at first without the names in the rows. The list is
  // short for that moment, and a reader far down in it is thrown back to its beginning.
  const frame = column.parentElement;
  new ResizeObserver(() => frame.classList.toggle("slim", frame.clientWidth <= SLIM)).observe(frame);
  onChange(draw);
  onRemarks(draw);
  const kept = localStorage.getItem(KEEP);
  open(kept ? kept === "open" && (isProject() || papers().length > 1) : papers().length > MOST_TABS);
  whenTurned = turned;
}
