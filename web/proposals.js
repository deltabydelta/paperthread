// Ideas that the helper proposes for the map. The reader corrects the words, keeps an idea or leaves it out.
import { $, ask, make, smooth } from "./common.js";
import { tellNews } from "./side.js";

let api = "", refresh = () => {}, showNote = () => {}, drawn = null;

export function setUpProposals(use) { ({ api, refresh, showNote } = use); }

const draftOf = id => `idea ${api} ${id}`;

function noteLinks(notes) {
  return make("p", { className: "quiet" }, "Checked in ", ...notes.flatMap((n, i) => [i ? ", " : "",
    make("button", { type: "button", className: "to-note", textContent: n, onclick: () => showNote(n) })]));
}

function card(p) {
  const words = make("textarea", { value: localStorage.getItem(draftOf(p.id)) ?? p.words, rows: 3, ariaLabel: `Your words for ${p.title}` });
  words.addEventListener("input", () => { localStorage.setItem(draftOf(p.id), words.value); fit(); });
  const fit = () => { words.style.height = "auto"; words.style.height = `${words.scrollHeight + 2}px`; };
  requestAnimationFrame(fit);
  const ties = p.links.map(l => {
    const tick = make("input", { type: "checkbox", checked: true, value: l.to });
    return { tick, row: make("label", { className: "tie" }, tick, make("span", {}, make("b", { textContent: l.to }), ` ${l.why}`)) };
  });
  const problem = make("p", { className: "hint" });
  const answer = async (action, order) => {
    try {
      await ask(`${api}/${action}`, { id: p.id, ...order });
      localStorage.removeItem(draftOf(p.id));
      await refresh();
    } catch (e) { problem.textContent = e.message; }
  };
  return make("article", { className: "proposal" },
    make("h3", { textContent: p.title }),
    p.before ? make("p", { className: "before" }, make("b", { textContent: "Until now: " }), p.before) : null,
    words,
    noteLinks(p.notes),
    ties.length ? make("fieldset", {}, make("legend", { textContent: "Link it to" }), ...ties.map(t => t.row)) : null,
    p.questions.length ? make("p", { className: "quiet", textContent: `Open: ${p.questions.join(" ")}` }) : null,
    make("p", { className: "choices" },
      make("button", { type: "button", className: "main", textContent: p.before ? "Update my map" : "Put it on my map",
        onclick: () => answer("keep", { words: words.value, links: ties.filter(t => t.tick.checked).map(t => t.tick.value) }) }),
      make("button", { type: "button", textContent: "Leave it out", onclick: () => answer("leave", {}) })),
    problem);
}

export function drawProposals(proposals) {
  const now = JSON.stringify(proposals);
  if (now === drawn) return;
  const first = drawn === null || drawn === "[]";
  drawn = now;
  const place = $("proposals");
  place.hidden = proposals.length === 0;
  place.replaceChildren(make("h2", { textContent: "Ideas for your map" }),
    make("p", { className: "quiet", textContent: "These should be your words. Change what is not." }), ...proposals.map(card));
  if (proposals.length) tellNews("notes");
  if (first && proposals.length) place.scrollIntoView({ block: "start", behavior: smooth() });
}
