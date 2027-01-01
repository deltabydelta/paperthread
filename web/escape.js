// Esc cancels one thing at a time, the innermost first.
import { button } from "./common.js";

/** What can be cancelled, in this order. "box" is not a name to use: there the box in which the reader writes has its turn. */
const ORDER = ["key", "sheet", "waiting", "box", "words", "marked", "edit", "chosen"];
const BOX = ORDER.indexOf("box"), ways = [];

/** Not the Esc that only gives up a word while writing Chinese. WebKit marks that one with the old key code 229 alone. */
export const isEscape = e => e.key === "Escape" && !e.isComposing && e.keyCode !== 229;

/** `cancel()` says whether there was something to cancel. If not, the next one in the order is asked. */
export function onEscape(what, cancel) {
  ways.push([ORDER.indexOf(what), cancel]);
  ways.sort(([a], [b]) => a - b);
}

/** Esc in a box, on its way to nothing else. */
export function onEscapeIn(box, cancel) {
  box.addEventListener("keydown", e => { if (isEscape(e)) { e.preventDefault(); e.stopPropagation(); cancel(); } });
}

const listen = isInner => e => {
  if (!isEscape(e) || !ways.some(([place, cancel]) => place < BOX === isInner && cancel())) return;
  e.preventDefault();                 // on a Mac an Esc that nobody takes also ends the full screen
  e.stopImmediatePropagation();
};
addEventListener("keydown", listen(true), true);
addEventListener("keydown", listen(false));

onEscape("words", () => {             // words that the browser has marked, for example in a note
  const marked = getSelection();
  if (marked.isCollapsed) return false;
  marked.removeAllRanges();
  return true;
});

let asked = null;                     // {node, text}: the button that waits for its second press

function takeBack() {
  const was = !!asked?.node.isConnected;
  if (asked) asked.node.textContent = asked.text;
  asked = null;
  return was;
}
onEscape("waiting", takeBack);

/** A button for what one may regret: the first press shows `sure`, the second one does it. Esc takes the first one back. */
export function askingButton(text, sure, act, className) {
  const node = button(text, () => {
    if (asked?.node === node) { asked = null; return act(); }
    takeBack();
    asked = { node, text };
    node.textContent = sure;
    return undefined;
  }, className);
  return node;
}
