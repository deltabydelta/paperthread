// The pen and the eraser of the edit mode: with a mouse, with a pen, or with three fingers on a Mac that has "three finger
// drag" switched on. A line that ends in another paper links the two sentences and leaves no ink.
import { $, shape } from "../common.js";
import { link, sentenceAt } from "./bridges.js";
import { act, inkOf, say } from "./state.js";

const NEAR = 0.012;               // of the width of a page: so near the eraser has to come
const STEP = 6;                   // pixels between two looks of the eraser
let giveUp = null;                // drops what the pen or the eraser is doing, while the hand is down

/** Ends what the hand is doing, without a trace. Says whether there was something. */
export function dropLine() {
  const was = !!giveUp;
  giveUp?.();
  return was;
}

/** Calls `move(points)` for each step of the hand, and `end(points)` when it lets go, or `drop()` when the reader gives up. */
function follow(pane, e, { move, end, drop }) {
  const { scroller } = pane, points = [[e.clientX, e.clientY]];
  let isOff = false;
  giveUp = () => { giveUp = null; isOff = true; drop(); };
  scroller.setPointerCapture(e.pointerId);
  const moved = m => {
    if (isOff) return;
    for (const { clientX: x, clientY: y } of m.getCoalescedEvents?.().length ? m.getCoalescedEvents() : [m]) {
      points.push([x, y]);
      move(points);
    }
  };
  scroller.addEventListener("pointermove", moved);
  scroller.addEventListener("lostpointercapture", () => {
    scroller.removeEventListener("pointermove", moved);
    if (isOff) return;
    giveUp = null;
    end(points);
  }, { once: true });
}

// ---- the pen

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

async function connect(points) {
  const [one, two] = await Promise.all([points[0], points.at(-1)].map(p => sentenceAt(...p).catch(() => null)));
  if (one && two) return link(one, two);
  return say(`There is no sentence where the line ${one ? "ended" : "began"}. Nothing was linked.`, "calm");
}

export function writeLine(evidence, pane, e, color) {
  const trail = shape("path", { class: "trail", "data-color": color });
  $("hand").append(trail);
  follow(pane, e, {
    move: points => trail.setAttribute("d", points.map(([x, y], i) => `${i ? "L" : "M"}${x} ${y}`).join("")),
    drop: () => trail.remove(),
    async end(points) {
      const last = evidence.paneAt(...points.at(-1)), strokes = onPages(pane, points).map(s => (color ? { ...s, color } : s));
      if (last && last !== pane) await connect(points);
      else if (strokes.length) await act("write", { paper: pane.path, strokes });
      trail.remove();
    },
  });
}

// ---- the eraser

const holds = ([x0, y0, x1, y1], x, y) => x >= x0 && x <= x1 && y >= y0 && y <= y1;

/** The numbers of what lies at a point: lines of the pen, highlighted words and typed words. */
function inkAt(pane, x, y) {
  const at = pane.at(x, y);
  if (!at) return [];
  const { width, height } = pane.scroller.querySelector(".page").getBoundingClientRect(), tall = height / width;
  const off = ([a, b], [c, d]) => {              // the distance to the piece of the line between two points
    const [px, py, dx, dy] = [at.x - a, (at.y - b) * tall, c - a, (d - b) * tall], long = dx * dx + dy * dy;
    const t = long ? Math.min(Math.max((px * dx + py * dy) / long, 0), 1) : 0;
    return Math.hypot(px - t * dx, py - t * dy);
  };
  const isHere = l => (l.rects ? l.rects.some(r => holds(r, at.x, at.y)) : !l.typed && l.points.some((p, i) => off(p, l.points[i + 1] ?? p) < NEAR));
  const typed = [...pane.scroller.querySelectorAll(".typed")].filter(t => { const b = t.getBoundingClientRect(); return holds([b.left, b.top, b.right, b.bottom], x, y); });
  return [...typed.map(t => Number(t.dataset.ink)), ...inkOf(pane.path).filter(l => l.page === at.n && !l.lost && isHere(l)).map(l => l.id)];
}

export function erase(evidence, pane, e) {
  const gone = new Set();
  /** Takes away what lies between two points: a fast hand leaves them far apart. */
  const wipe = ([a, b], [x, y]) => {
    const steps = Math.max(Math.ceil(Math.hypot(x - a, y - b) / STEP), 1);
    for (let k = 0; k <= steps; k++) {
      for (const id of inkAt(pane, a + (x - a) * k / steps, b + (y - b) * k / steps)) {
        gone.add(id);
        pane.scroller.querySelectorAll(`[data-ink="${id}"]`).forEach(node => node.remove());
      }
    }
  };
  follow(pane, e, {
    move: points => wipe(...points.slice(-2)),
    drop: () => evidence.draw(pane.path),
    end: async () => { if (gone.size) await act("erase", { paper: pane.path, ids: [...gone] }); },
  });
  wipe([e.clientX, e.clientY], [e.clientX, e.clientY]);
}
