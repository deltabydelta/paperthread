// All comments and linked sentences of the reading in one list on the left side. A click leads to the place on the page.
import { $, button, count, make } from "../common.js";
import { answerTo } from "./answers.js";
import { areFolded, foldAll } from "./comments.js";
import { unlink } from "./bridges.js";
import { act, bridges, comments, onChange } from "./state.js";

const HOW = "Mark words in a paper and press Command and I, or choose “Leave a comment” with a right click. Your comment then stands on the page, right below these words.";
const LINK = "Mark words and pull the round knob beside them to a sentence in another paper. Each of the two sentences then leads to the other.";

/** `go(place)` leads to a place of a page, `nameOf(path)` gives the short name of a paper. */
export function setUpList({ go, nameOf }) {
  const place = p => `${nameOf(p.paper)}, page ${p.page}`;
  const quote = p => make("q", { textContent: p.text });

  const removal = (what, action) => Object.assign(button("Remove", action, "plain"), { title: `Remove this ${what}. Undo brings it back`, ariaLabel: `Remove this ${what}` });

  const commentRow = c => make("li", {}, make("button", { type: "button", className: "remark-row", disabled: !!c.lost, onclick: () => go(c) },
    make("p", {}, make("span", { className: "note-name", textContent: c.id }), c.words), quote(c), make("span", { className: "at", textContent: c.lost ? `${nameOf(c.paper)}, not in the new PDF` : place(c) })),
    answerTo(c), removal("comment", () => act("remove", { paper: c.paper, id: c.id })));
  const end = p => make("button", { type: "button", className: "remark-row", disabled: !!p.lost, onclick: () => go(p) }, quote(p),
    make("span", { className: "at", textContent: p.lost ? `${nameOf(p.paper)}, not in the new PDF` : place(p) }));
  const bridgeRow = b => make("li", { className: "both-ends" }, ...b.ends.map(end), removal("link", () => unlink(b)));

  function draw() {
    const said = [...comments()].sort((a, b) => a.paper.localeCompare(b.paper) || !!a.lost - !!b.lost || a.page - b.page || a.rects[0][1] - b.rects[0][1]);
    const heading = (n, one, many, ...more) => make("header", {}, make("h2", { textContent: count(n, one, many) }), ...more);
    const fold = areFolded();
    $("comments").replaceChildren(
      ...(said.length ? [heading(said.length, "comment", "comments", button(fold ? "Unfold all on the pages" : "Fold all on the pages", () => foldAll(!fold), "plain")),
        make("ul", { className: "remark-rows" }, ...said.map(commentRow))]
        : [make("div", { className: "empty" }, make("p", { className: "empty-lead", textContent: "No comments yet." }), make("p", { textContent: HOW }))]),
      ...(bridges().length ? [heading(bridges().length, "linked pair", "linked pairs"), make("ul", { className: "remark-rows" }, ...bridges().map(bridgeRow))]
        : [make("p", { className: "quiet", textContent: LINK })]));
  }
  onChange(draw);
  draw();
}
