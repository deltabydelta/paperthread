// The papers that lie on top of each other: the one that is read, and those that lie beside it.
import { $, button, make } from "../common.js";
import { showWaysToAdd } from "./add.js";
import { mainPaper, onChange, putAway, referencesOf, shownPaper } from "./state.js";

function tab(path, label, title, turnTo) {
  const on = path === shownPaper(), name = button(label, () => turnTo(path));
  Object.assign(name, { title, ariaPressed: String(on) });
  const node = make("span", { className: `tab${on ? " on" : ""}` }, name);
  if (path !== mainPaper()) {
    const close = button("×", () => putAway(path), "close");
    node.append(Object.assign(close, { title: "Take it away from this paper. It stays in your library", ariaLabel: `Close ${label}` }));
  }
  return node;
}

export function setUpTabs(turnTo) {
  onChange(() => {
    const more = button("+ Add", () => showWaysToAdd(more.getBoundingClientRect()), "more");
    more.title = "Put a paper, a file or a text beside this one";
    $("tabs").replaceChildren(tab(mainPaper(), "This paper", $("title").textContent, turnTo),
      ...referencesOf(mainPaper()).beside.map(p => tab(p.path, p.label, p.title, turnTo)), more);
  });
}
