// Everything that a key can do on the pages stands in one table. A part of the page says with `onKey` what happens then, or the
// table names the button that is pressed. The reader changes the keys in the settings, and every sign on the page follows.
import { ask, isMac } from "./common.js";
import { onEscape } from "./escape.js";
import { keyOf, worksInBox, writtenAs } from "./keys.js";

/** [name, what it does, the key at the beginning, the button that it presses]. The settings show them like this. */
export const GROUPS = [
  ["Words that you have marked", [
    ["comment", "Leave a comment", "mod+i"],
    ["link", "Link them to another sentence", "mod+l"],
    ["define", "Explain them with the dictionary", "mod+e"],
    ["ask", "Ask the helper about them", "mod+j"],
    ["reference", "Find this reference and put it here", ""]]],
  ["Edit mode", [
    ["pen", "Begin to edit the pages, or end it", "mod+d", "#edit"],
    ["highlighter", "Take the highlighter, or highlight the words that you have marked", "h"],
    ["type", "Type words on the page", ""],
    ["eraser", "Take the eraser", ""],
    ["undo", "Undo", "mod+z", "#undo"],
    ["redo", "Redo", "mod+shift+z", "#redo"]]],
  ["The papers", [
    ["larger", "Larger", "mod+=", "#larger"],
    ["smaller", "Smaller", "mod+-", "#smaller"],
    ["fit", "Fit the width", "mod+0", "#fit"],
    ["back", "Back to your papers after a link", "mod+[", "#back"],
    ["papers", "Show or hide the list of papers", "mod+p", "#papers"],
    ["references", "Show or hide the references", "", "#references"]]],
  ["Notes and conversation", [
    ["notes", "The notes", "mod+1"],
    ["conversation", "The conversation", "mod+2"],
    ["both", "Both", "mod+3"],
    ["comments", "Your comments and links", "mod+4"],
    ["alone", "Hide the notes, or show them again", "mod+b", "#alone"],
    ["highlights", "Show or hide the yellow marks of the notes", "mod+shift+h", "#highlights"],
    ["next", "The next link of the notes", "j"],
    ["previous", "The link before", "k"],
    ["write", "Write to the helper", "mod+k"],
    ["speak", "Speak, and stop", "mod+shift+s"]]],
  ["Opening something", [
    ["open", "Open a file, or add a paper", "mod+o", "#open-file, #tabs .more, #shelf .more"],
    ["folder", "Open a folder as a project", "mod+shift+o", "#open-folder"],
    ["web", "Find a paper on the web", "", "#open-web"],
    ["topic", "Talk about a topic", "", "#topic"],
    ["find", "Find an idea or a paper on the start page", "mod+f"],
    ["map", "Your map", "mod+shift+m", ".home"],
    ["settings", "Settings", "mod+,", "#settings"]]],
];
/** What a key does that is always the same: [what it does, the key]. */
export const FIXED = [["Send, or save a comment", "enter"], ["Save a comment", "mod+enter"], ["A new line", "shift+enter"], ["Cancel what you have begun", "escape"], ["Copy the marked words", "mod+c"]];

const commands = new Map(GROUPS.flatMap(([, all]) => all.map(([name, words, first, button]) => [name, { name, words, first, button }])));
/** In a box these keys belong to the words that are written there. */
const LEFT_TO_BOX = ["undo", "redo"];
/** What goes on while a key is held down. Anything else happens once. */
const GO_ON = ["undo", "redo", "larger", "smaller", "next", "previous"];
const OWN_TITLES = ["undo", "redo", "back", "open"];
const doing = new Map(), listeners = [], titles = new Map();
let own = {};                     // name -> key, only what the reader has changed
let taker = null;                 // the settings wait for a key

export const keyFor = name => own[name] ?? commands.get(name).first;
export const written = name => writtenAs(keyFor(name), isMac);
export const writtenKey = key => writtenAs(key, isMac);
/** Words with their key behind them: "Leave a comment (⌘I)". */
export const withKey = (words, name) => (keyFor(name) ? `${words} (${written(name)})` : words);
export const isChanged = name => name in own;

/** Says what a key does. With `false` as its answer there was nothing to do, and the key goes on to the browser. */
export const onKey = (name, action) => doing.set(name, action);

/** `draw()` is called now and whenever the reader has changed a key. */
export function onKeys(draw) { listeners.push(draw); draw(); }

const isSeen = node => node.getClientRects().length > 0;

function press({ button }) {
  const node = [...document.querySelectorAll(button ?? ":not(*)")].find(isSeen);
  if (!node || node.disabled) return false;
  node.click();
  return true;
}

function changed(now) {
  own = now;
  for (const { name, words, button } of commands.values()) {
    if (!button || OWN_TITLES.includes(name)) continue;
    const node = document.querySelector(button);
    if (!node) continue;
    if (!titles.has(name)) titles.set(name, node.title || words);
    node.title = withKey(titles.get(name), name);
  }
  for (const draw of listeners) draw();
}

const save = async next => changed(await ask("/api/shortcuts", next));

/** Gives a key to something, or none with "". Answers with what had this key until now and has none any more. */
export async function give(name, key) {
  const next = { ...own }, before = key && [...commands.values()].find(c => c.name !== name && keyFor(c.name) === key);
  const put = (what, k) => { if (k === commands.get(what).first) delete next[what]; else next[what] = k; };
  put(name, key);
  if (before) put(before.name, "");
  await save(next);
  return before ? before.words : null;
}
export const giveBack = name => give(name, commands.get(name).first);
export const giveAllBack = () => save({});

/** Every key goes to `take(key)` and does nothing else, until the function that this returns is called. Without a key the reader
 *  has given up. */
export function listenForKey(take) {
  taker = take;
  return () => { if (taker === take) taker = null; };
}
onEscape("key", () => { const was = taker; taker = null; was?.(null); return !!was; });

addEventListener("keydown", e => {
  if (!taker || e.key === "Escape") return;
  e.preventDefault();
  e.stopImmediatePropagation();
  const key = !e.repeat && keyOf(e, isMac);
  if (key) taker(key);
}, true);

addEventListener("keydown", e => {
  if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
  const key = keyOf(e, isMac), command = key && [...commands.values()].find(c => keyFor(c.name) === key);
  if (!command || (document.querySelector("dialog[open]") && command.name !== "settings")) return;
  if (e.target.closest?.("textarea, input, select") && (!worksInBox(key) || LEFT_TO_BOX.includes(command.name))) return;
  if (e.repeat && !GO_ON.includes(command.name)) return void e.preventDefault();
  const action = doing.get(command.name);
  if ((action ? action() : press(command)) !== false) e.preventDefault();
});

ask("/api/shortcuts").then(changed, () => changed({}));       // without an answer the keys are those of the beginning
