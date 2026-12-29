// The papers that lie on top of each other: the one that is read and those that lie beside it, or the papers of a project.
import { $, button, count, make } from "../common.js";
import { showPapers, showWaysToAdd } from "./add.js";
import { isProject, mainPaper, onChange, putAway, referencesOf, shownPaper } from "./state.js";

const MOST_TABS = 8;             // a project with more papers shows one tab and a list

function tab({ path, label, title }, turnTo, close) {
  const on = path === shownPaper(), name = button(label, () => turnTo(path));
  Object.assign(name, { title, ariaPressed: String(on) });
  return make("span", { className: `tab${on ? " on" : ""}` }, name, close && Object.assign(button("×", () => putAway(path), "close"),
    { title: `Take it ${isProject() ? "out of this project" : "away from this paper"}. It stays in your library`, ariaLabel: `Close ${label}` }));
}

/** A button that opens a sheet below it. */
function opener(text, title, show) {
  const node = button(text, () => show(node.getBoundingClientRect()), "more");
  return Object.assign(node, { title });
}

function tabsOfProject(papers, turnTo) {
  const close = papers.length > 1;               // a project without papers would be of no use
  if (papers.length <= MOST_TABS) return papers.map(p => tab(p, turnTo, close));
  return [...papers.filter(p => p.path === shownPaper()).map(p => tab(p, turnTo, close)),
    opener(`All ${count(papers.length, "paper", "papers")}`, "Show another paper of this project", showPapers)];
}

export function setUpTabs(turnTo) {
  onChange(() => {
    const { beside } = referencesOf(mainPaper());
    const tabs = isProject() ? tabsOfProject(beside, turnTo)
      : [tab({ path: mainPaper(), label: "This paper", title: $("title").textContent }, turnTo), ...beside.map(p => tab(p, turnTo, true))];
    $("tabs").replaceChildren(...tabs, opener("+ Add", `Put a paper, a file or a text ${isProject() ? "into this project" : "beside this one"}`, showWaysToAdd));
  });
}
