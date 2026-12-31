// The answer of the helper to a comment: what it found when it checked the reader's words against the paper.
import { button, make, placeWords, verdict } from "../common.js";
import { onEscape } from "../escape.js";
import { tellNews } from "../side.js";
import { act, comments, onChange } from "./state.js";

let evidence, nameOf, chose;
let chosen = null;            // {link, of}: only what the reader has chosen is lit on the page
let seen = null;              // the answers that were there already

const nameFor = c => `${c.paper} ${c.id} ${c.answer.added}`;

/** The sentence that the chosen link leads to. */
export const proofSpots = path => (chosen?.link.paper !== path ? []
  : [{ page: chosen.link.page, rects: chosen.link.rects, className: `evidence on${chosen.link.type === "box" ? " box" : ""}` }]);

/** Takes the light away. Says whether there was one. */
export function letGo() {
  const before = chosen;
  chosen = null;
  if (before) evidence.draw(before.link.paper);
  return !!before;
}

function choose(link, of) {
  letGo();
  chosen = { link, of };
  chose();
  evidence.show(link);
  evidence.draw(link.paper);
}

/** The answer to a comment, or null. It never touches the words of the reader. */
export function answerTo(comment) {
  const { paper, id, words, answer } = comment;
  if (!answer) return null;
  const who = answer.by ?? "the helper";
  const proof = link => make("button", { type: "button", className: "link", disabled: !!link.lost, onclick: () => choose(link, nameFor(comment)) },
    ...placeWords(link, link.paper === paper ? "" : nameOf(link.paper)));
  const point = p => make("li", p.outside ? { className: "outside" } : {}, make("p", { textContent: p.text }),
    p.outside ? make("small", { textContent: `Not said in the paper: added by ${who}` }) : null, ...(p.links ?? []).map(proof));
  return make("section", { className: "answer", ariaLabel: `The answer of ${who}` },
    make("header", {}, verdict(answer.verdict), make("span", { className: "quiet", textContent: who }),
      Object.assign(button("×", () => act("unanswer", { paper, id }), "close"), { title: "Remove this answer. Undo brings it back", ariaLabel: "Remove this answer" })),
    answer.heading === words ? null : make("p", { className: "quiet", textContent: "Written before you changed your comment." }),
    make("ul", { className: "points" }, ...answer.points.map(point)));
}

/** `chose()` is called when the reader has chosen a link of an answer. */
export function setUpAnswers(options) {
  ({ evidence, nameOf, chose } = options);
  onEscape("chosen", letGo);
  onChange(() => {
    const now = comments().filter(c => c.answer).map(nameFor);
    if (chosen && !now.includes(chosen.of)) letGo();
    if (seen && now.some(key => !seen.has(key))) tellNews("comments");
    seen = new Set([...seen ?? [], ...now]);
  });
}
