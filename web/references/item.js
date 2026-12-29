// One reference: its words, what is known about it, and what can be done with it. The card and the list both use it.
import { button, chooseFile, make } from "../common.js";
import { act, addFile, isProject, isWanted, openBeside, referencesOf, say, visit } from "./state.js";

const STATES = {
  here: "In your library",
  by_hand: "Needs a manual import",
  unknown: "Not found in the public registers",
  open: "Not looked for yet",
};

function state(entry) {
  if (isWanted(entry)) return "Looking for it";
  if (entry.status === "by_hand" && entry.found.free?.length) return "Free to read, but its site lets only people in. Needs a manual import";
  return STATES[entry.status];
}

function choices(entry) {
  const { text, status, paper, number } = entry;
  if (isWanted(entry)) return [];
  const own = button("Add its file", () => chooseFile(f => addFile(f, number).catch(problem => say(problem.message))));
  switch (status) {
    case "here": return [button(isProject() ? "Open in this project" : "Open beside this paper", () => openBeside(paper.path), "main")];
    case "open": return [button("Get it", () => act("get", { text }), "main"), own];
    case "by_hand": return [button("Open its page", () => visit({ text }), "main"), own];
    default: return [button("Search the web", () => visit({ text }), "main"), own];
  }
}

/** "Smith, Lee and others, 2020, Journal of Flow" */
export function origin({ authors = [], year, place }) {
  return [authors.slice(0, 3).join(", ") + (authors.length > 3 ? " and others" : ""), year, place].filter(Boolean).join(", ");
}

/** With `whole` the title and the abstract stand open, otherwise the printed entry with a folded abstract. */
export function item(entry, whole) {
  const { found, paper, status } = entry;
  const abstract = found?.abstract && make("p", { className: "abstract", textContent: found.abstract });
  const node = make("li", { className: `reference ${status}` },
    make("p", { className: "entry" }, referencesOf().numbered && entry.page ? make("b", { textContent: `${entry.number} ` }) : null,
      whole && found ? make("strong", { textContent: found.title }) : entry.text),
    whole && found ? make("p", { className: "quiet", textContent: origin(found) }) : null,
    make("p", { className: "status", textContent: state(entry) }),
    abstract && !whole ? make("details", {}, make("summary", { textContent: "Abstract" }), abstract) : abstract || null,
    make("p", { className: "choices" }, ...choices(entry)));
  node.dataset.entry = entry.number;       // a file that is dropped here belongs to it
  if (paper) node.title = paper.title;
  return node;
}
