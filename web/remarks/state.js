// What the reader left on the pages: comments, linked sentences and the marks of the edit mode, as the program keeps them.
// It draws nothing: the views ask to be told with `onChange`.
import { ask } from "../common.js";

const MOST = 200;                             // steps that can be taken back
const WHAT = { comment: "the new comment", reword: "the change of a comment", bridge: "the new link", retype: "the change of the typed words", erase: "the eraser",
  unanswer: "the removal of an answer" };
const listeners = [], inks = new Map();       // path -> lines of the pen, highlighted words and typed words
const undos = [], redos = [];                 // {what, action, order}: the orders that take a change back, or do it again
let turn = Promise.resolve();                 // one step after the other
let api = "", tell = () => {}, view = { comments: [], bridges: [] }, stamp = null;

export const onChange = listener => listeners.push(listener);
/** Something is to be drawn again. */
export const changed = () => listeners.forEach(listener => listener());

export const comments = () => view.comments;
export const bridges = () => view.bridges;

async function loadInk(path) {
  try { inks.set(path, await ask(`/api/${path}/ink`)); } catch { return; }   // the paper is gone
  changed();
}

export function inkOf(path) {
  if (!inks.has(path)) { inks.set(path, []); loadInk(path); }
  return inks.get(path);
}

/** `reading` is the address of the paper or project that the page shows. */
export function setUp(options) { api = `/api/${options.reading}/remarks`; tell = options.tell; }

/** Called with the stamp of every new state. True when something has changed since the last one. */
export async function refresh(now) {
  if (now === stamp) return false;
  const isFirst = stamp === null;
  view = await ask(api);
  stamp = view.stamp;
  await Promise.all([...inks.keys()].map(loadInk));
  changed();
  return !isFirst;
}

async function send(action, order) {
  const now = await ask(`${api}/${action}`, order);
  if (action === "sentence") return now;
  const own = stamp;
  view = now;
  if (own !== null) stamp = now.stamp;
  if (["write", "retype", "erase"].includes(action) || order.taken?.strokes) await loadInk(order.paper); else changed();
  return now;
}

function nameOf(action, { strokes }, { taken }) {
  if (strokes) return strokes[0].rects ? "the highlight" : strokes[0].typed ? "the typed words" : "the line of the pen";
  return WHAT[action] ?? (taken?.comments ? "the removal of a comment" : "the removal of a link");
}

/** One of the actions that `server/remarks.rs` knows. A refusal arrives as an Error. */
export async function change(action, order) {
  const now = await send(action, order);
  if (now.undo) {
    undos.push({ what: nameOf(action, order, now.undo.order), ...now.undo });
    if (undos.length > MOST) undos.shift();
    redos.length = 0;
    changed();
  }
  return now;
}

/** What would be taken back, or done again, or undefined. */
export const undoes = () => undos.at(-1)?.what;
export const redoes = () => redos.at(-1)?.what;

const step = (from, to, done) => (turn = turn.then(async () => {
  const last = from.pop();
  if (!last) return;
  try {
    const now = await send(last.action, last.order);
    if (now.undo) to.push({ what: last.what, ...now.undo });
    tell(`${done}: ${last.what}.`, "brief");
  } catch (problem) { tell(`This was not possible: ${last.what} is not there any more. ${problem.message}`); }
  changed();
}));
export const undo = () => step(undos, redos, "Taken back");
export const redo = () => step(redos, undos, "Done again");

/** The same, but a refusal is said on the page and the answer is null. */
export async function act(action, order) {
  try { return await change(action, order); } catch (problem) { tell(problem.message); }
  return null;
}

/** Tells the reader something. */
export const say = (...what) => tell(...what);
