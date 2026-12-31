// Comments in the reader's own words. Each stands in a gap of the page, right below the words that it is about.
import { button, isMac, make, sendsWithEnter } from "../common.js";
import { askingButton, onEscapeIn } from "../escape.js";
import { answerTo } from "./answers.js";
import { change, changed, comments, onChange } from "./state.js";

const KEEP = "folded comments";
const cards = new Map();          // key -> {node, says}
let evidence;
let draft = null;                 // {paper, page, rects, text}: a comment that has no words yet
let folded = new Set(JSON.parse(localStorage.getItem(KEEP) ?? "[]"));

export const keyOf = c => `${c.paper} ${c.id ?? "new"}`;

function fold(keys, on) {
  for (const key of keys) if (on) folded.add(key); else folded.delete(key);
  localStorage.setItem(KEEP, JSON.stringify([...folded]));
  for (const key of keys) cards.get(key)?.node.classList.toggle("folded", on);
}

export const areFolded = () => comments().length > 0 && comments().every(c => folded.has(keyOf(c)));
export const foldAll = on => { fold(comments().map(keyOf), on); changed(); };

// ---- one comment

function read(node, comment) {
  const key = keyOf(comment);
  const words = make("p", { className: "remark-words", textContent: comment.words, title: "Click to change it" });
  const remove = askingButton("Remove", "Yes, remove it", () =>
    change("remove", { paper: comment.paper, id: comment.id }).catch(problem => { words.after(hint(problem.message)); }));
  const smaller = button("Fold", () => { fold([key], !folded.has(key)); smaller.textContent = folded.has(key) ? "Unfold" : "Fold"; });
  smaller.textContent = folded.has(key) ? "Unfold" : "Fold";
  words.onclick = () => { if (!getSelection().toString()) write(node, comment); };
  delete node.dataset.writing;
  node.classList.toggle("folded", folded.has(key));
  node.replaceChildren(make("span", { className: "note-name", textContent: comment.id }), words, make("div", { className: "remark-tools" }, button("Change", () => write(node, comment)), smaller, remove), answerTo(comment) ?? "");
}

const hint = text => make("p", { className: "remark-hint", role: "status", textContent: text });

function write(node, comment) {
  const isNew = !comment.id, box = make("textarea", { value: comment.words ?? "", rows: 1, ariaLabel: "Your comment", placeholder: "What do you make of this?" });
  const problem = hint(""), fit = () => { box.style.height = "auto"; box.style.height = `${box.scrollHeight + 2}px`; };
  let isSaving = false;
  const leave = () => { if (isNew) draft = null; else read(node, comment); changed(); };
  async function save() {
    const words = box.value.trim();
    if (isSaving) return;
    if (!words || words === comment.words) return leave();
    isSaving = true;
    try {
      const { paper, page, rects, text, id } = comment;
      delete node.dataset.writing;
      if (isNew) draft = null;
      if (isNew) await change("comment", { about: { paper, page, rects, text }, words }); else await change("reword", { paper, id, words });
    } catch (refused) {                       // the words stay in the box
      if (isNew) draft = comment;
      node.dataset.writing = "yes";
      problem.textContent = `This was not saved. ${refused.message}`;
      changed();
    }
    isSaving = false;
  }
  const form = make("form", {}, box, make("div", { className: "remark-tools" }, make("button", {}, "Save ", make("kbd", { textContent: isMac ? "⌘ Enter" : "Ctrl Enter" })), button("Cancel", leave)), problem);
  form.onsubmit = e => { e.preventDefault(); save(); };
  // a click on a tool must not end the writing first
  form.querySelector(".remark-tools").addEventListener("pointerdown", e => e.preventDefault());
  box.addEventListener("input", fit);
  onEscapeIn(box, leave);
  box.addEventListener("blur", () => setTimeout(() => { if (document.hasFocus() && box.isConnected && document.activeElement !== box) save(); }, 150));
  sendsWithEnter(box, form);
  node.dataset.writing = "yes";
  node.classList.remove("folded");
  node.replaceChildren(form);
  new ResizeObserver(fit).observe(node);
  fit();
  focusSoon(box);
}

/** The box can only take the keys once it has its place on the page. */
function focusSoon(box, tries = 40) {
  if (box.isConnected && !box.closest("[hidden]")) return box.focus({ preventScroll: true });
  return tries && setTimeout(() => focusSoon(box, tries - 1), 50);
}

function cardOf(comment) {
  const key = keyOf(comment), known = cards.get(key), says = JSON.stringify([comment.words, comment.answer]);
  if (known && (known.says === says || known.node.dataset.writing)) return known.node;
  const node = known?.node ?? make("section", { className: "remark", ariaLabel: "Your comment" });
  node.dataset.comment = key;
  cards.set(key, { node, says });
  if (comment.id) read(node, comment); else write(node, comment);
  return node;
}

// ---- on the pages

const all = () => [...comments(), ...(draft ? [draft] : [])];

/** The words that have a comment. */
export const commentSpots = path => all().filter(c => c.paper === path && !c.lost).map(c => ({ page: c.page, rects: c.rects, className: "said" }));

/** The names of the comments, each with the way to it. In a project two papers can have a c1: such a name leads nowhere. */
export function named() {
  const isOne = c => comments().filter(other => other.id === c.id).length === 1;
  return comments().filter(c => !c.lost && isOne(c)).map(c => [c.id, () => evidence.show(c)]);
}

export function putComments(pane) {
  const here = all().filter(c => c.paper === pane.path && !c.lost), low = c => c.rects.at(-1)[3];
  pane.putBoxes(here.sort((a, b) => a.page - b.page || low(a) - low(b)).map(c => ({ page: c.page, rects: c.rects, node: cardOf(c) })));
}

/** Opens an empty comment below the marked words. */
export function commentOn({ paper, page, rects, words }) {
  cards.delete(keyOf({ paper }));
  draft = { paper, page, rects, text: words };
  evidence.unmark();
  changed();
}

export function setUpComments(panes) {
  evidence = panes;
  onChange(() => {
    const known = new Set(all().map(keyOf));
    for (const key of cards.keys()) if (!known.has(key)) cards.delete(key);
    for (const pane of panes.panes) if (pane.isReady) { putComments(pane); pane.draw(); }
  });
}
