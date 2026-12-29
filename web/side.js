// The left side of a reading: the notes, the conversation, or both of them above each other. The reader chooses, and the
// choice counts for every reading. The part that is out of sight keeps its place, and its button shows that it has news.
import { $ } from "./common.js";

const side = $("side"), buttons = [...$("side-tabs").children], KEEP = "side";
let changed = () => {};

export const isShown = part => [part, "both"].includes(side.dataset.shows);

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
  if (!isShown(part)) show(part);
}

/** Something is new in a part. The reader is not taken there. */
export function tellNews(part) {
  if (!isShown(part)) buttons.find(b => b.value === part).dataset.news = "";
}

/** `whenChanged` is called after every change. */
export function setUpSide(whenChanged) {
  const kept = localStorage.getItem(KEEP);
  for (const button of buttons) button.onclick = () => show(button.value);
  show(buttons.some(b => b.value === kept) ? kept : "both");
  changed = whenChanged;
}
