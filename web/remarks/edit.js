// The edit mode: plain marks on a page, as on paper. The reading mode has no button, because the page always begins with it:
// there marked words are for questions, comments and links. In the edit mode the hand does what the chosen tool does, and
// nothing else.
import { $, button, make, shape } from "../common.js";
import { onEscape } from "../escape.js";
import { onKey } from "../shortcuts.js";
import { dropLine, erase, writeLine } from "./pen.js";
import { act } from "./state.js";
import { isTyping, typeAt } from "./typed.js";

const KEEP = "edit colors";
/** The names are those that the program keeps. The first color of the pen has none. */
const INKS = [["", "Plum"], ["black", "Black"], ["blue", "Blue"], ["red", "Red"]];
const FELTS = [["green", "Green"], ["orange", "Orange"], ["pink", "Pink"], ["violet", "Violet"]];     // yellow belongs to the notes
const TOOLS = {
  pen: { name: "Pen", colors: INKS, icon: "M4 16l1-4L14 3l3 3-9 9zM12 5l3 3", says: "Drag to draw. A line into another paper links two sentences." },
  highlighter: { name: "Highlighter", colors: FELTS, icon: "M7 12.500l5.500-9 4 2.500L11 15H7zM3 17.500h14", says: "Drag over the words." },
  text: { name: "Text", colors: INKS, icon: "M4 6V4h12v2M10 4v12M7.500 16h5", says: "Click, then type. A click on typed words changes them." },
  eraser: { name: "Eraser", colors: [], icon: "M8 16l-4.500-4.500L11 4l5.500 5.500L10 16zM7 8l5.500 5.500M8 16h9", says: "Drag over marks. Undo brings them back." },
};
const opener = $("edit"), bar = $("edit-bar"), buttons = {}, hint = make("span", { className: "says" });
const colors = make("span", { className: "colors", role: "group", ariaLabel: "Color" });
const chosen = { pen: "", highlighter: "green", text: "", ...JSON.parse(localStorage.getItem(KEEP) ?? "{}") };
let evidence, tool = "pen";
let wasTyping = false;            // the press only ended the writing of some words

const isOn = () => document.body.classList.contains("editing");

function choose(next) {
  tool = document.body.dataset.tool = next;
  document.body.dataset.color = chosen[tool] ?? "";
  for (const [key, node] of Object.entries(buttons)) node.ariaPressed = String(key === tool);
  hint.textContent = hint.title = TOOLS[tool].says;
  colors.hidden = !TOOLS[tool].colors.length;
  colors.replaceChildren(...TOOLS[tool].colors.map(([color, name]) => {
    const dot = make("button", { type: "button", title: name, ariaLabel: name, ariaPressed: String(chosen[tool] === color) });
    dot.dataset.color = color;
    dot.onclick = () => {
      chosen[tool] = color;
      localStorage.setItem(KEEP, JSON.stringify(chosen));
      choose(tool);
      colors.querySelector("[aria-pressed=true]").focus();
    };
    return dot;
  }));
}

function turn(on) {
  if (on === isOn()) return;
  evidence.unmark();
  if (tool === "eraser") choose("pen");
  const scrollers = [...document.querySelectorAll("#panes .scroller")], topOf = s => s.getBoundingClientRect().top, tops = scrollers.map(topOf);
  document.body.classList.toggle("editing", on);
  opener.ariaPressed = String(on);
  bar.hidden = !on;
  scrollers.forEach((s, i) => { s.scrollTop += topOf(s) - tops[i]; });          // the page stays where it is, although the bar takes a line
}

async function highlight({ paper, page, words, rects }) {
  await act("write", { paper, strokes: [{ page, text: words, rects, color: chosen.highlighter }] });
  const now = evidence.marked();                  // the hand may have marked other words by now
  if (now?.paper === paper && now.page === page && now.words === words) evidence.unmark();
}

/** Called when words are marked. In the edit mode they are for the highlighter, and not for links or questions. */
export function takesWords() {
  if (!isOn()) return false;
  const words = tool === "highlighter" && evidence.marked();
  if (words) highlight(words);
  return true;
}

const onPage = e => isOn() && e.target.closest(".scroller") && !e.target.closest(".remark, .typing");

function press(e) {
  const pane = onPage(e) && e.button === 0 && evidence.paneAt(e.clientX, e.clientY);
  if (!pane || tool === "highlighter") return;    // for the highlighter words are marked as always
  e.preventDefault();
  e.stopPropagation();
  evidence.use(pane);
  wasTyping = isTyping();
  pane.scroller.focus({ preventScroll: true });  // a box of typed words that is open saves itself
  if (tool === "pen") writeLine(evidence, pane, e, chosen.pen);
  if (tool === "eraser") erase(evidence, pane, e);
}

function click(e) {
  if (!onPage(e)) return;
  e.preventDefault();                             // a citation or a link below the hand means nothing now
  e.stopPropagation();
  const pane = evidence.paneAt(e.clientX, e.clientY);
  if (tool === "text" && pane && !wasTyping) typeAt(pane, e.clientX, e.clientY, chosen.text);
}

/** The key of a tool takes it, and changes back to the pen when the hand holds it already. */
function key(name) {
  const had = isOn() && tool === name;
  turn(true);
  choose(had ? "pen" : name);
}

export function setUpEdit(panes) {
  evidence = panes;
  for (const [name, { name: words, icon, says }] of Object.entries(TOOLS)) {
    buttons[name] = make("button", { type: "button", ariaLabel: words, title: says, onclick: () => choose(name) },
      shape("svg", { viewBox: "0 0 20 20", "aria-hidden": "true" }, shape("path", { d: icon })), make("span", { textContent: words }));
  }
  bar.append(make("strong", { textContent: "Edit mode" }),
    make("span", { className: "tools" }, make("span", { className: "together" }, ...Object.values(buttons)), colors), hint, button("Done", () => turn(false), "done"));
  choose("pen");
  opener.hidden = false;
  opener.onclick = () => turn(!isOn());
  onKey("eraser", () => key("eraser"));
  onKey("type", () => key("text"));
  onKey("highlighter", () => {
    const words = !isOn() && evidence.marked();
    if (words) highlight(words); else key("highlighter");
  });
  $("panes").addEventListener("pointerdown", press, true);
  $("panes").addEventListener("click", click, true);
  onEscape("edit", () => {
    const was = isOn();
    if (was && !dropLine()) turn(false);
    return was;
  });
}
