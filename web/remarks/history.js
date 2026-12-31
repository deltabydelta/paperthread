// The two arrows in the bar: they take back what was done on the pages, and do it again.
import { $ } from "../common.js";
import { onKeys, withKey } from "../shortcuts.js";
import { onChange, redo, redoes, undo, undoes } from "./state.js";

function draw() {
  for (const [id, words, what] of [["undo", "Undo", undoes()], ["redo", "Redo", redoes()]]) {
    $(id).disabled = !what;
    $(id).title = withKey(what ? `${words} ${what}` : words, id);
  }
}

export function setUpHistory() {
  $("undo").onclick = undo;
  $("redo").onclick = redo;
  onChange(draw);
  onKeys(draw);
}
