// Words that the reader types on a page in the edit mode. While they are written they stand in a box on the page.
import { make, sendsWithEnter } from "../common.js";
import { onEscapeIn } from "../escape.js";
import { act, inkOf } from "./state.js";

const UP = 9;                     // pixels: the line of a new text stands around the point of the click, and not below it
let open = null;                  // the box that is open

export const isTyping = () => !!open;

const holds = (node, x, y) => { const b = node.getBoundingClientRect(); return x >= b.left && x <= b.right && y >= b.top && y <= b.bottom; };

/** Opens a box at a point of the window: with the typed words that stand there, or empty for new ones. */
export function typeAt(pane, x, y, color) {
  const paper = pane.path, node = [...pane.scroller.querySelectorAll(".typed")].find(t => holds(t, x, y));
  const old = node && inkOf(paper).find(l => l.id === Number(node.dataset.ink)), at = old ? { n: old.page, x: old.points[0][0], y: old.points[0][1] } : pane.at(x, y - UP) ?? pane.at(x, y);
  if (!at) return;
  const words = make("textarea", { value: old?.typed ?? "", rows: 1, ariaLabel: "Words on the page" }), size = make("span");
  const form = make("form", { className: "typing" }, size, words);          // the words in `size` give the box its size
  form.dataset.color = (old ? old.color : color) ?? "";
  const fit = () => { size.textContent = `${words.value}​`; };
  const end = () => { if (open === form) open = null; form.remove(); if (node) node.hidden = false; };
  async function save() {
    if (open !== form) return;
    open = null;
    const now = words.value.trim();
    if (now === (old?.typed ?? "")) return end();
    const done = await (!old ? act("write", { paper, strokes: [{ page: at.n, typed: now, points: [[at.x, at.y]], ...(color && { color }) }] })
      : now ? act("retype", { paper, id: old.id, words: now }) : act("erase", { paper, ids: [old.id] }));
    if (done) return end();
    open = form;                  // a refusal: the words stay in the box
    words.focus({ preventScroll: true });
  }
  form.onsubmit = e => { e.preventDefault(); save(); };
  sendsWithEnter(words, form);
  onEscapeIn(words, end);
  words.addEventListener("input", fit);
  words.addEventListener("blur", () => setTimeout(() => { if (document.hasFocus() && document.activeElement !== words) save(); }));
  for (const kind of ["pointerdown", "mousedown", "click", "contextmenu"]) form.addEventListener(kind, e => e.stopPropagation());     // it is no part of the page
  new ResizeObserver(() => { if (!form.isConnected) save(); }).observe(form);       // another size of the page takes the box away
  if (node) node.hidden = true;
  open = form;
  fit();
  pane.pin(form, at.n, [at.x, at.y]);
  words.focus({ preventScroll: true });
}
