// The papers of the reading in a row above the pages: the one that is read and those that lie beside it, or the papers of a
// project. While the list of papers is open, only the name of the paper on the screen stands here. Several papers on the
// screen have their names above their pages.
import { $, button, make } from "../common.js";
import { onKeys } from "../shortcuts.js";
import { addButton } from "./add.js";
import { showPaperMenu } from "./paper.js";
import { isOpen, MOST_TABS } from "./papers.js";
import { canPutAway, isProject, onChange, openPaper, papers, pinned, putAway, shownPaper, shownPapers } from "./state.js";

function tab({ path, label, title }) {
  const on = path === shownPaper(), place = pinned().indexOf(path) + 1, name = button(label, () => openPaper(path));
  Object.assign(name, { title, ariaPressed: String(on) });
  const node = make("span", { className: `tab${on ? " on" : ""}` }, place ? make("b", { className: "place", textContent: place }) : null, name,
    canPutAway(path) && !isOpen() ? Object.assign(button("×", () => putAway(path), "close"),
      { title: `Take it ${isProject() ? "out of this project" : "away from this paper"}. It stays in your library`, ariaLabel: `Close ${label}` }) : null);
  node.addEventListener("contextmenu", e => { e.preventDefault(); showPaperMenu(e, path); });
  return node;
}

export function drawTabs() {
  const all = papers(), shown = shownPapers(), few = !isOpen() && all.length <= MOST_TABS;
  $("tabs").classList.toggle("one", isOpen());       // a long name must not push the tools into another row
  $("tabs").replaceChildren(...all.filter(p => few || (shown.length < 2 && shown[0] === p.path)).map(tab), ...(isOpen() ? [] : [addButton()]));
}

export const setUpTabs = () => { onChange(drawTabs); onKeys(drawTabs); };
