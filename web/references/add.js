// The sheet of what can be put beside the paper that is read, or into the project.
import { waysToAdd } from "../add.js";
import { ask, button, facts, make } from "../common.js";
import { floating } from "../floating.js";
import { onKey, withKey } from "../shortcuts.js";
import { addFile, isProject, mainPaper, openBeside, referencesOf, say, visit } from "./state.js";

const sheet = floating("pick");

/** The papers of the library that do not lie beside this one yet. Those that nobody has read come last. */
function others({ readings }) {
  const here = new Set([mainPaper(), ...referencesOf(mainPaper()).beside.map(p => p.path)]);
  return readings.filter(r => r.shelf === "papers" && !here.has(r.path))
    .sort((a, b) => a.only_cited - b.only_cited || b.opened.localeCompare(a.opened));
}

/** A list to choose a paper from, with a field that narrows it down. */
function choice(papers) {
  const seek = make("input", { type: "search", placeholder: "Find a paper", ariaLabel: "Find a paper", autocomplete: "off" });
  const list = make("ul", { className: "rows" });
  const row = r => {
    const choose = button(r.title, () => { sheet.close(); openBeside(r.path); });
    choose.append(make("small", { textContent: facts(r) }));
    return make("li", {}, choose);
  };
  seek.oninput = () => {
    const wanted = seek.value.toLowerCase().split(/\s+/).filter(Boolean);
    const found = papers.filter(r => wanted.every(w => r.title.toLowerCase().includes(w)));
    list.replaceChildren(...(found.length ? found.map(row) : [make("li", { className: "quiet", textContent: "Nothing was found." })]));
  };
  seek.oninput();
  return [seek, list];
}

const library = papers => papers.length ? choice(papers) : [make("p", { className: "quiet", textContent: "Every paper of your library is open here." })];

/** `box` is the place of the button, which may be drawn anew while the library answers. */
async function showWaysToAdd(box) {
  let overview;
  try { overview = await ask("/api/overview"); } catch (problem) { return say(problem.message); }
  const web = () => { sheet.close(); visit({}, mainPaper()); };
  const take = async file => { await addFile(file); sheet.close(); };
  sheet.fill(make("p", { className: "choices" }, ...waysToAdd({ take, web, tell: say })),
    make("h2", { textContent: "From your library" }), ...library(others(overview)));
  return sheet.show(box);
}

/** The button that opens the sheet. */
export function addButton() {
  const add = button("+ Add", () => showWaysToAdd(add.getBoundingClientRect()), "more");
  add.title = withKey(`Put a paper, a file or a text ${isProject() ? "into this project" : "beside this one"}`, "open");
  return add;
}
onKey("web", () => { visit({}, mainPaper()); });
