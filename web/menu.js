// The menu that a right click opens.
import { make } from "./common.js";
import { floating } from "./floating.js";

const menu = floating("menu");

/** `choices` are [words, what happens]. Null draws a line between two groups. */
export function showMenu({ clientX: x, clientY: y }, choices) {
  const item = ([textContent, action]) => make("button", { type: "button", role: "menuitem", textContent, onclick: () => { menu.close(); action(); } });
  menu.fill(make("div", { role: "menu" }, ...choices.map(c => (c ? item(c) : make("hr")))));
  menu.show({ left: x, right: x, top: y - 8, bottom: y - 4 });
}
