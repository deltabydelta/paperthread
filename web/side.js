// The left side of a reading: the notes, the conversation, both of them above each other, or the comments. The reader chooses,
// and the choice counts for every reading. A part that is out of sight keeps its place, and its button shows that it has news.
// The whole side can go, so that the papers have all the room.
import { $ } from "./common.js";
import { onKey } from "./shortcuts.js";

const side = $("side"), desk = $("desk"), alone = $("alone"), KEEP = "side", BOTH = ["notes", "conversation"];
let buttons = [...$("side-tabs").children], changed = () => {};

export const isShown = part => !desk.classList.contains("alone") && (side.dataset.shows === part || (side.dataset.shows === "both" && BOTH.includes(part)));

/** With `on` the papers have all the room. */
function leaveAlone(on) {
  desk.classList.toggle("alone", on);
  alone.ariaPressed = String(on);
  alone.textContent = on ? "Show notes" : "Hide notes";
  changed();
}

function show(part) {
  side.dataset.shows = part;
  localStorage.setItem(KEEP, part);
  for (const button of buttons) {
    button.ariaPressed = String(button.value === part);
    if (isShown(button.value)) delete button.dataset.news;
  }
  changed();
}

/** Brings a part into sight, because something that the reader pressed leads there. */
export function turnTo(part) {
  if (desk.classList.contains("alone")) leaveAlone(false);
  if (!isShown(part)) show(part);
}

/** Something is new in a part. The reader is not taken there. */
export function tellNews(part) {
  if (!isShown(part)) buttons.find(b => b.value === part).dataset.news = "";
}

/** `whenChanged` is called after every change. A topic has no pages, and so no comments. */
export function setUpSide(whenChanged, hasPages) {
  const kept = localStorage.getItem(KEEP);
  if (!hasPages) { buttons.pop().remove(); $("comments").remove(); } else $("comments").hidden = false;
  alone.onclick = () => leaveAlone(!desk.classList.contains("alone"));
  for (const button of buttons) {
    button.onclick = () => show(button.value);
    onKey(button.value, () => { if (desk.classList.contains("alone")) leaveAlone(false); show(button.value); });
  }
  show(buttons.some(b => b.value === kept) ? kept : "both");
  changed = whenChanged;
}
