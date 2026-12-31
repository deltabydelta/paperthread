// The window with the settings: the keys of the reader, and the button for Chrome and Brave.
import { $, ask, button, isMac, make } from "./common.js";
import { onEscape } from "./escape.js";
import { closeFloating } from "./floating.js";
import { isAllowed } from "./keys.js";
import { FIXED, GROUPS, give, giveAllBack, giveBack, isChanged, keyFor, listenForKey, onKey, written, writtenKey } from "./shortcuts.js";

const REMOVES = ["backspace", "delete"];
const told = make("p", { className: "told", role: "status" });
const body = make("div", { className: "settings-body", tabIndex: -1 });
const dialog = make("dialog", { className: "settings", ariaLabel: "Settings" });
let waiting = null;                     // what the next key is for
let stop = () => {};                    // ends the waiting for it

// ---- the keys

/** Changes a key, and tells the reader when something else has lost it. */
async function change(name, work) {
  try {
    const before = await work();
    told.textContent = before ? `“${before}” had ${written(name)} until now. It has no key any more.` : "";
  } catch (problem) { told.textContent = `This was not saved. ${problem.message}`; }
  drawKeys(name);
}

function wait(name) {
  stop();
  waiting = name;
  told.textContent = `Press the new key, with ${isMac ? "Command, Option" : "Ctrl, Alt"} or Shift if you like. Backspace takes the key away, Esc leaves it as it is.`;
  drawKeys(name);
  const end = listenForKey(key => {
    if (key === null) { stop(); told.textContent = ""; return drawKeys(name); }
    const none = REMOVES.includes(key);
    if (!none && !isAllowed(key)) { told.textContent = `${writtenKey(key)} is needed for something else. Try another one.`; return undefined; }
    stop();
    return change(name, () => give(name, none ? "" : key));
  });
  stop = () => { end(); waiting = null; };
}

function keyRow([name, words]) {
  const isWaiting = waiting === name, cap = button(isWaiting ? "Press a key" : written(name) || "No key", () => wait(name), "cap");
  cap.classList.toggle("waits", isWaiting);
  cap.classList.toggle("none", !keyFor(name));
  cap.ariaLabel = `${words}: ${cap.textContent}`;
  return make("li", { className: "key-row" }, make("span", { textContent: words }),
    isChanged(name) ? button("As at the beginning", () => change(name, () => giveBack(name)), "plain first") : null, cap);
}

/** `focused` is the row that keeps the focus. */
function drawKeys(focused) {
  const at = body.scrollTop, all = GROUPS.flatMap(([, rows]) => rows);
  body.replaceChildren(make("p", { className: "quiet", textContent: "Click a key to change it. A plain letter works while you are not writing in a box." }),
    ...GROUPS.flatMap(([title, rows]) => [make("h3", { textContent: title }), make("ul", {}, ...rows.map(keyRow))]),
    make("h3", { textContent: "Always the same" }), make("ul", {}, ...FIXED.map(([words, key]) => make("li", { className: "key-row" }, make("span", { textContent: words }), make("kbd", { textContent: writtenKey(key) })))),
    all.some(([name]) => isChanged(name)) ? button("All keys as at the beginning", async () => {
      try { await giveAllBack(); told.textContent = "All keys are as at the beginning."; } catch (problem) { told.textContent = `This was not saved. ${problem.message}`; }
      drawKeys();
    }, "all-back") : "");
  body.scrollTop = at;
  const row = all.findIndex(([name]) => name === focused);
  if (row >= 0) body.querySelectorAll(".cap")[row].focus({ preventScroll: true });
}

// ---- the button for Chrome and Brave

function drawBrowser() {
  const where = make("p", { id: "extension-where", hidden: true });
  const show = Object.assign(button("Show the folder", async () => {
    try {
      const { folder } = await ask("/api/extension", {});
      where.replaceChildren("If dragging does not work, click “Load unpacked” on that page, press Shift, Command and G, and paste this: ", make("code", { textContent: folder }));
      where.hidden = false;
    } catch (problem) { told.textContent = problem.message; }
  }), { id: "extension-folder" });
  const step = (...parts) => make("li", {}, ...parts);
  body.replaceChildren(make("p", { textContent: "A button in your browser puts the PDF that you are looking at into one of your projects. You give it to the browser once:" }),
    make("ol", {}, step(show, " The Finder opens with the folder “extension” in it."),
      step("In Chrome or Brave, type ", make("b", { textContent: "chrome://extensions" }), " in the address bar and switch on “Developer mode” at the top right."),
      step("Drag the folder onto that page."),
      step("Click the piece of a puzzle beside the address bar and pin “Import to Paperthread”.")), where);
}

// ---- the window

const PARTS = [["keys", "Shortcuts", drawKeys], ["browser", "Chrome and Brave", drawBrowser]];
const tabs = make("nav", {}, ...PARTS.map(([value, words]) => Object.assign(button(words, () => turnTo(value)), { value })));

function turnTo(part) {
  stop();
  told.textContent = "";
  for (const tab of tabs.children) tab.ariaPressed = String(tab.value === part);
  PARTS.find(([value]) => value === part)[2]();
  body.scrollTop = 0;
}

function close() {
  const was = dialog.open;
  stop();
  dialog.close();
  return was;
}

function open() {
  if (dialog.open) return void close();
  closeFloating();
  turnTo("keys");
  dialog.showModal();
}

dialog.append(make("header", {}, make("h2", { textContent: "Settings" }), Object.assign(button("×", close, "close"), { title: "Close the settings", ariaLabel: "Close the settings" })), tabs, body, told);
dialog.addEventListener("click", e => { if (e.target === dialog) close(); });       // beside it
dialog.addEventListener("cancel", e => e.preventDefault());                          // Esc has its own order here
document.body.append(dialog);
onEscape("sheet", close);
onKey("settings", open);
$("settings").onclick = open;
