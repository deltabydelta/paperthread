// The pen. While it is on, dragging writes on the page: with a mouse, with a pen, or with three fingers on a Mac that has
// "three finger drag" switched on. A line that ends in another paper links the two sentences and leaves no ink.
import { $, button, make, shape } from "../common.js";
import { onEscape } from "../escape.js";
import { onKey } from "../shortcuts.js";
import { link, sentenceAt } from "./bridges.js";
import { act, linesOf, say } from "./state.js";

const NEAR = 0.012;               // of the width of a page: so near the eraser has to come
const STEP = 6;                   // pixels between two looks of the eraser
const opener = $("pen"), tools = make("div", { className: "pen-tools", hidden: true });
let evidence, erases = false;
let giveUp = null;                // drops what the pen or the eraser is doing, while the hand is down

export const isOn = () => document.body.classList.contains("writing");

/** The points of one stroke on each page that it touched, in places of the file. */
function onPages(pane, points) {
  const strokes = [];
  for (const [x, y] of points) {
    const at = pane.at(x, y);
    if (!at) continue;
    if (strokes.at(-1)?.page !== at.n) strokes.push({ page: at.n, points: [] });
    strokes.at(-1).points.push([at.x, at.y]);
  }
  return strokes;
}

async function write(pane, points) {
  const strokes = onPages(pane, points);
  if (strokes.length) await act("write", { paper: pane.path, strokes });
}

async function connect(points) {
  const [one, two] = await Promise.all([points[0], points.at(-1)].map(p => sentenceAt(...p).catch(() => null)));
  if (one && two) return link(one, two);
  return say(`There is no sentence where the line ${one ? "ended" : "began"}. Nothing was linked.`, "calm");
}

/** The lines of the pen that lie at a point. */
function linesAt(pane, x, y) {
  const at = pane.at(x, y);
  if (!at) return [];
  const { width, height } = pane.scroller.querySelector(".page").getBoundingClientRect(), tall = height / width;
  const off = ([a, b], [c, d]) => {              // the distance to the piece of the line between two points
    const [px, py, dx, dy] = [at.x - a, (at.y - b) * tall, c - a, (d - b) * tall], long = dx * dx + dy * dy;
    const t = long ? Math.min(Math.max((px * dx + py * dy) / long, 0), 1) : 0;
    return Math.hypot(px - t * dx, py - t * dy);
  };
  return linesOf(pane.path).filter(l => l.page === at.n && l.points.some((p, i) => off(p, l.points[i + 1] ?? p) < NEAR)).map(l => l.id);
}

function press(e) {
  const pane = isOn() && e.button === 0 && !e.target.closest(".remark") && evidence.paneAt(e.clientX, e.clientY);
  if (!pane || !e.target.closest(".scroller")) return;
  e.preventDefault();
  e.stopPropagation();
  evidence.use(pane);
  const { scroller } = pane, points = [[e.clientX, e.clientY]], gone = new Set();
  const trail = shape("path", { class: "trail" });
  let isOff = false;
  giveUp = () => { giveUp = null; isOff = true; trail.remove(); evidence.draw(pane.path); };
  if (!erases) $("hand").append(trail);
  scroller.setPointerCapture(e.pointerId);
  /** Takes away what lies between two points: a fast hand leaves them far apart. */
  const wipe = ([a, b], [x, y]) => {
    for (let k = Math.ceil(Math.hypot(x - a, y - b) / STEP); k >= 0; k--) {
      const part = k * STEP / (Math.hypot(x - a, y - b) || 1);
      for (const id of linesAt(pane, x - (x - a) * Math.min(part, 1), y - (y - b) * Math.min(part, 1))) { gone.add(id); scroller.querySelector(`[data-line="${id}"]`)?.remove(); }
    }
  };
  const move = m => {
    if (isOff) return;
    for (const { clientX: x, clientY: y } of m.getCoalescedEvents?.().length ? m.getCoalescedEvents() : [m]) {
      if (erases) wipe(points.at(-1), [x, y]);
      points.push([x, y]);
    }
    trail.setAttribute("d", points.map(([x, y], i) => `${i ? "L" : "M"}${x} ${y}`).join(""));
  };
  if (erases) move(e);
  scroller.addEventListener("pointermove", move);
  scroller.addEventListener("lostpointercapture", async () => {
    scroller.removeEventListener("pointermove", move);
    if (isOff) return;
    giveUp = null;
    if (erases) { if (gone.size) await act("erase", { paper: pane.path, ids: [...gone] }); return; }
    const end = evidence.paneAt(...points.at(-1));
    await (end && end !== pane ? connect(points) : write(pane, points));
    trail.remove();
  }, { once: true });
}

function take(eraser) {
  erases = eraser;
  document.body.classList.toggle("erasing", eraser);
  tools.replaceChildren(...[["Pen", false], ["Eraser", true]].map(([text, value]) =>
    Object.assign(button(text, () => take(value)), { ariaPressed: String(erases === value) })));
}

function turn(on) {
  document.body.classList.toggle("writing", on);
  opener.ariaPressed = String(on);
  tools.hidden = !on;
  evidence.unmark();
  take(false);
}

export function setUpPen(panes) {
  evidence = panes;
  opener.hidden = false;
  $("panes").after(tools);
  opener.onclick = () => turn(!isOn());
  onKey("eraser", () => { const had = isOn() && erases; if (!isOn()) turn(true); take(!had); });
  $("panes").addEventListener("pointerdown", press, true);
  onEscape("pen", () => {
    const was = !!giveUp || isOn();
    if (giveUp) giveUp(); else if (was) turn(false);
    return was;
  });
}
