// Small helpers for all pages.
export const isMac = /Mac/.test(navigator.platform);
export const $ = id => document.getElementById(id);
export const calm = matchMedia("(prefers-reduced-motion: reduce)");
export const smooth = () => (calm.matches ? "auto" : "smooth");

const SVG = "http://www.w3.org/2000/svg";

export function make(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter(c => c !== null && c !== undefined));
  return node;
}

export function shape(tag, attributes = {}, ...children) {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attributes)) node.setAttribute(k, v);
  node.append(...children);
  return node;
}

function icon(path) {
  return shape("svg", { viewBox: "0 0 20 20", "aria-hidden": "true" },
    shape("path", { d: path, fill: "none", stroke: "currentColor", "stroke-width": "2.6",
      "stroke-linecap": "round", "stroke-linejoin": "round" }));
}

const VERDICTS = {
  correct: ["Correct", "M4 10.5l4 4 8-9"],
  partly: ["Partly correct", "M3 11.5c2.3-4.5 4.8-4.5 7-1.5s4.7 3 7-1.5"],
  wrong: ["Not correct", "M5 5l10 10M15 5L5 15"],
  not_in_paper: ["Not in the paper", "M5 10h10"],
  unsure: ["Not settled yet", "M7 7.5a3 3 0 1 1 4.2 2.7c-.8.4-1.2 1-1.2 1.9M10 15.5v.1"],
};

/** `several`: in a project the note is about all its papers. */
export function verdict(kind, several = false) {
  if (!VERDICTS[kind]) return null;
  const [word, path] = VERDICTS[kind];
  return make("p", { className: `verdict ${kind}` }, icon(path), several ? word.replace("the paper", "the papers") : word);
}

/** What a link to a place in a paper shows: its words, and where they stand. `name` is the name of the paper, if it is to be said. */
export function placeWords(link, name = "") {
  const words = link.type === "box" ? make("span", { className: "spot", textContent: link.label }) : make("q", { textContent: link.text });
  return [words, make("span", { className: "at", textContent: `${name ? `${name}, ` : ""}${link.lost ? "not in the new PDF" : `page ${link.page}`}` })];
}

/** Asks the program. With an order it changes something. A refusal arrives as an Error with plain words. */
export async function ask(path, order) {
  const how = order === undefined ? {}
    : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(order) };
  return heard(await fetch(path, how));
}

async function heard(answer) {
  if (!answer.ok) throw new Error(await answer.text());
  return answer.json();
}

/** Gives the program a document of any kind that it can read. */
export async function send(path, file) {
  return heard(await fetch(path, { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: file }));
}

/** Opens a document as a paper of its own. */
export async function openFile(file) {
  location.href = `/read/${(await send(`/api/open?name=${encodeURIComponent(file.name)}`, file)).path}`;
}

let chooser = null;   // held here: WebKit forgets an input that nothing holds, even while its file window is open

/** Without a list of kinds: the program itself says what it cannot read, and what to do then. */
export function chooseFile(take) {
  const input = make("input", { type: "file", onchange: () => input.files[0] && take(input.files[0]) });
  chooser = input;
  chooser.click();
}

/** Where no window can show a site, the program answers with its address. */
export const openSite = url => { if (url) window.open(url, "_blank", "noopener"); };

export function button(text, onclick, className = "") {
  return make("button", { type: "button", textContent: text, onclick, className });
}

/** Enter sends what stands in a box, Shift and Enter make a new line. An Enter that only chooses a word, as when writing Chinese,
 *  does neither. WebKit marks that one with the old key code 229 alone. */
export function sendsWithEnter(box, form) {
  box.addEventListener("keydown", e => {
    if (e.key !== "Enter" || e.shiftKey || e.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    form.requestSubmit();
  });
}

/** Shows what the program has to say: a text or a list of texts and nodes. Nothing hides the place. `manner` is "calm" when
 *  nothing went wrong. */
export const teller = node => (content, manner = "") => {
  node.hidden = !content;
  node.className = `problem ${manner}`;
  node.replaceChildren(...[content ?? ""].flat());
};

export function day(stamp) {
  const date = new Date(stamp);
  return isNaN(date) ? "" : date.toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" });
}

export const count = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** "8 pages, 12 notes", or for a project "5 papers, 12 notes" */
export const facts = ({ shelf, beside, pages, notes }) => [shelf === "projects" ? count(beside.length, "paper", "papers") : null,
  pages ? count(pages, "page", "pages") : null, notes === undefined ? null : count(notes, "note", "notes")].filter(Boolean).join(", ");
