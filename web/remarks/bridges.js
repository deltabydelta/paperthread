// Sentences that the reader linked, in the same paper or in two. Each end leads to the other one, and while both are on the
// screen a line connects them. There are three ways to make a link: pull the knob beside marked words to the other sentence,
// choose it in the menu and click the other sentence, or draw a line there with the pen.
import { $, button, make, shape } from "../common.js";
import { onEscape } from "../escape.js";
import { showMenu } from "../menu.js";
import { act, bridges, change, onChange, say } from "./state.js";

const knob = make("button", { type: "button", className: "knob", hidden: true, title: "Pull this to a sentence in another paper to link the two", ariaLabel: "Link the marked words to another sentence" });
let evidence, several = () => false;
let from = null;                  // the marked words that wait for their other end
let aimed = null;                 // the sentence below the pointer while a link is made
const lit = new Set();            // the ends that the reader was just led to

const keyOf = (b, k) => `${b.paper} ${b.id} ${k}`;
const passageOf = ({ paper, page, rects, words, text }) => ({ paper, page, rects, text: text ?? words });

/** Takes a link away. `words` name it where more than one is meant. */
export const unlink = b => act("remove", { paper: b.paper, id: b.id });
const removal = (b, words = "Remove this link") => [words, () => unlink(b)];
const short = ({ text }) => `“${text.length > 70 ? `${text.slice(0, 66).trimEnd()} …` : text}”`;

/** Leads to the other end. */
function follow(bridge, k, pane) {
  const end = bridge.ends[1 - k];
  if (end.lost) return say("The other sentence is not in the PDF that took the place of the old one.");
  light(end);
  return evidence.follow(end, pane);
}

function light(end) {
  lit.add(end);
  evidence.draw(end.paper);
  setTimeout(() => { lit.delete(end); evidence.draw(end.paper); }, 1800);
}

export const bridgeSpots = path => {
  const here = bridges().flatMap(b => b.ends.map((end, k) => ({ end, k, b }))).filter(({ end }) => end.paper === path && !end.lost);
  const go = ({ b, k }) => follow(b, k, evidence.paneOf(path));
  const signs = [[from, "aimed"], [aimed, "aimed"], ...[...lit].map(end => [end, "lit"])].filter(([end]) => end?.paper === path);
  return [...here.map(one => ({ key: keyOf(one.b, one.k), page: one.end.page, rects: one.end.rects, className: "bridge",
      press: () => go(one), menu: many => {
        const other = short(one.b.ends[1 - one.k]);
        return [[many ? `Go to ${other}` : "Go to the linked sentence", () => go(one)], removal(one.b, many ? `Remove the link to ${other}` : undefined)];
      } })),
    ...signs.map(([{ page, rects }, className]) => ({ page, rects, className }))];
};

// ---------------------------------------------------------------- the lines between both ends

/** Is a box inside the pane, so far that one can see it? */
const isSeen = (box, frame) => box && (box.top + box.bottom) / 2 > frame.top && (box.top + box.bottom) / 2 < frame.bottom && box.right > frame.left && box.left < frame.right;

function curve(a, b) {
  const beside = a.right <= b.left || b.right <= a.left;
  if (beside) {
    const [l, r] = a.right <= b.left ? [a, b] : [b, a], y = box => box.bottom - 1, bend = Math.max((r.left - l.right) * 0.45, 24);
    return `M${l.right} ${y(l)}C${l.right + bend} ${y(l)} ${r.left - bend} ${y(r)} ${r.left} ${y(r)}`;
  }
  const [u, d] = a.top <= b.top ? [a, b] : [b, a], x = box => (box.left + box.right) / 2, bend = Math.max((d.top - u.bottom) * 0.45, 16);
  return `M${x(u)} ${u.bottom}C${x(u)} ${u.bottom + bend} ${x(d)} ${d.top - bend} ${x(d)} ${d.top}`;
}

/** Draws the lines again, because something has moved. */
export function drawTies() {
  const seen = end => {
    const pane = !end.lost && evidence.paneOf(end.paper);
    if (!pane) return null;
    const box = pane.boxOf(end), frame = pane.scroller.getBoundingClientRect();
    return isSeen(box, frame) ? { pane, box: { ...box, left: Math.max(box.left, frame.left), right: Math.min(box.right, frame.right) } } : null;
  };
  $("bridges").replaceChildren(...bridges().flatMap(b => {
    const [one, two] = b.ends.map(seen);
    if (!one || !two || one.pane === two.pane) return [];
    const line = shape("path", { d: curve(one.box, two.box) });
    line.addEventListener("click", e => { b.ends.forEach(light); showMenu(e, [removal(b)]); });
    line.addEventListener("contextmenu", e => { e.preventDefault(); showMenu(e, [removal(b)]); });
    return [line];
  }));
}

// ---------------------------------------------------------------- making a link

/** The sentence that is printed at a point of the window, or null. */
export async function sentenceAt(x, y) {
  const pane = evidence.paneAt(x, y), at = pane?.at(x, y);
  if (!at) return null;
  return (await change("sentence", { paper: pane.path, page: at.n, x: at.x, y: at.y })).sentence;
}

/** Links two sentences and says so. */
export async function link(one, two) {
  const made = one && two && await act("bridge", { from: passageOf(one), to: passageOf(two) });
  if (made) light(two);
  return !!made;
}

function show(end) {
  const papers = new Set([aimed?.paper, end?.paper].filter(Boolean));
  aimed = end;
  papers.forEach(path => evidence.draw(path));
}

function stop() {
  const path = from?.paper;
  from = null;
  $("hand").querySelector(".rope")?.remove();
  say(null);
  document.body.classList.remove("linking");
  show(null);
  if (path) evidence.draw(path);
}

const waitFor = text => say([make("span", { textContent: `${text} ` }), button("Cancel", stop)], "calm");

/** Waits for the other sentence: the reader clicks it or marks it, in any paper. */
export function linkFrom(marked) {
  from = marked;
  evidence.unmark();
  knob.hidden = true;
  waitFor("Now click the other sentence, or mark words there. You can turn to another paper first.");
  document.body.classList.add("linking");
  evidence.draw(marked.paper);
}

/** While `from` waits, a click or marked words in a pane are the other end. */
async function take(e) {
  if (!from || !e.target.closest?.(".scroller")) return;
  e.preventDefault();
  e.stopPropagation();
  const one = from, two = evidence.marked() ?? await sentenceAt(e.clientX, e.clientY);
  if (!two) return void waitFor("There is no sentence at this place. Click one, or mark words.");
  evidence.unmark();
  stop();
  await link(one, two);
}

/** Pulls a line from marked words to the sentence below the pointer. */
function pull(e, marked) {
  const start = knob.getBoundingClientRect(), rope = shape("path", { class: "rope" });
  const x0 = start.left + start.width / 2, y0 = start.top + start.height / 2;
  let isAsking = false, last = e;
  knob.setPointerCapture(e.pointerId);
  from = marked;
  evidence.draw(marked.paper);
  const aim = async () => {
    if (isAsking) return;
    isAsking = true;
    const { clientX, clientY } = last, end = await sentenceAt(clientX, clientY).catch(() => null);
    isAsking = false;
    if (from !== marked) return;
    show(end);
    if (last.clientX !== clientX || last.clientY !== clientY) aim();
  };
  const move = m => {
    if (from !== marked) return;                 // Esc has given it up, but the hand is still down
    last = m;
    rope.setAttribute("d", `M${x0} ${y0}L${m.clientX} ${m.clientY}`);
    if (!rope.isConnected) $("hand").append(rope);
    aim();
  };
  knob.addEventListener("pointermove", move);
  knob.addEventListener("lostpointercapture", async () => {
    knob.removeEventListener("pointermove", move);
    rope.remove();
    if (from !== marked) return placeKnob();
    knob.hidden = true;
    const hasMoved = Math.hypot(last.clientX - x0, last.clientY - y0) > 12;
    if (!hasMoved) { from = null; return linkFrom(marked); }        // a click on the knob
    const two = await sentenceAt(last.clientX, last.clientY).catch(() => null);
    stop();
    evidence.unmark();
    if (!two) return say("The line ended where no sentence stands. Nothing was linked.", "calm");
    return link(marked, two);
  }, { once: true });
}

/** The knob stands beside the marked words, while there is something to link them with. */
export function placeKnob() {
  const marked = several() && !from && !document.body.classList.contains("writing") ? evidence.marked() : null;
  knob.hidden = !marked;
  if (marked) Object.assign(knob.style, { left: `${Math.min(marked.end.x + 4, innerWidth - 30)}px`, top: `${marked.end.y - 6}px` });
}

export function setUpBridges(options) {
  ({ evidence, several } = options);
  knob.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M8 12l4-4M7 9.500l-2 2a2.500 2.500 0 0 0 3.500 3.500l2-2M13 10.500l2-2A2.500 2.500 0 0 0 11.500 5l-2 2"/></svg>`;
  document.body.append(knob);
  addEventListener("click", take, true);
  onEscape("waiting", () => { const was = !!from; if (was) stop(); return was; });
  addEventListener("scroll", () => { knob.hidden = true; }, { passive: true, capture: true });
  knob.addEventListener("pointerdown", e => { const marked = evidence.marked(); if (marked) { e.preventDefault(); pull(e, marked); } });
  onChange(() => drawTies());
}
