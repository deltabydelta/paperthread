// What the reader can do with one paper of a reading: the menu on its name, wherever that name stands.
import { chooseFile } from "../common.js";
import { showMenu } from "../menu.js";
import { rename } from "../rename.js";
import { canPutAway, isProject, openPaper, papers, pin, pinned, putAway, putBeside, reload, replacePdf, shownPapers } from "./state.js";

const PLACES = ["main source", "second paper", "third paper"];

export function showPaperMenu(event, path) {
  const paper = papers().find(p => p.path === path), pins = pinned(), place = pins.indexOf(path);
  const box = event.target.closest?.("button, .tab, .row, header")?.getBoundingClientRect() ?? { left: event.clientX, right: event.clientX, top: event.clientY, bottom: event.clientY };
  const show = shownPapers().includes(path) ? [] : [["Show it", () => openPaper(path)], ["Show it beside the others", () => putBeside(path)], null];
  const choices = [...show, ...PLACES.map((name, i) => (i === place ? [`Not my ${name} any more`, () => pin(path, 0)] : [`Make it my ${name}`, () => pin(path, i + 1)]))];
  if (paper) choices.push(null, ["Rename", () => rename({ path, title: paper.title, box, renamed: reload })],
    ["Replace with another PDF…", () => chooseFile(file => replacePdf(path, file))]);
  if (canPutAway(path)) choices.push([isProject() ? "Take it out of this project" : "Take it away from this paper", () => putAway(path)]);
  showMenu(event, choices);
}
