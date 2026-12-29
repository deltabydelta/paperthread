// The card at a citation. It stays up to date while the program looks for the paper.
import { make } from "../common.js";
import { floating } from "../floating.js";
import { item } from "./item.js";
import { onChange, referencesOf, shownPaper } from "./state.js";

let open = null;             // {path, numbers, more}
const card = floating("card", () => { open = null; });

function draw() {
  const entries = open.numbers.map(n => referencesOf().entries.find(e => e.number === n)).filter(Boolean);
  card.fill(make("ol", { className: "references" }, ...entries.map(e => item(e, true))), ...open.more);
}

/** `more` are further parts below the entries. */
export function showCard(numbers, box, more = []) {
  open = { path: shownPaper(), numbers, more };
  draw();
  card.show(box);
}

onChange(() => {
  if (!open) return;
  if (open.path === shownPaper()) draw(); else card.close();
});
