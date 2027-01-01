// The menu of a right click on a page: for words that the reader has marked, for a linked sentence, or for the paper itself.
import { ask, isMac, make, sendsWithEnter } from "./common.js";
import { explain } from "./dictionary.js";
import { onEscape } from "./escape.js";
import { floating } from "./floating.js";
import { showMenu } from "./menu.js";
import { findReference } from "./references/find.js";
import { showPaperMenu } from "./references/paper.js";
import { linkFrom } from "./remarks/bridges.js";
import { commentOn } from "./remarks/comments.js";
import { onKey, withKey } from "./shortcuts.js";

const sheet = floating("question");

function askAbout(marked, { api, name, sent }) {
  const words = make("textarea", { rows: 2, ariaLabel: "Your question", placeholder: "What do you want to know?" });
  const hint = make("p", { className: "hint", role: "status" });
  const form = make("form", {}, make("blockquote", { textContent: marked.words }), words,
    make("p", { className: "choices" }, make("button", { className: "main", textContent: `Ask ${name}` }),
      make("button", { type: "button", textContent: "Explain it in plain words", onclick: () => send("Explain this in plain words.") })), hint);
  async function send(text) {
    try {
      await ask(`${api}/say`, { text, about: { paper: marked.paper, page: marked.page, text: marked.words, rects: marked.rects } });
      sheet.close();
      sent();
    } catch (problem) { hint.textContent = `This was not sent. ${problem.message}`; }
  }
  form.onsubmit = e => { e.preventDefault(); if (words.value.trim()) send(words.value); else words.focus(); };
  sendsWithEnter(words, form);
  sheet.fill(form);
  sheet.show(marked.box);
  words.focus();
}

/** `helper()` gives the name of the model that is chosen now. */
export function setUpMarked({ evidence, room, api, helper, sent }) {
  const questionOn = marked => askAbout(marked, { api, name: helper(), sent });
  const meaningOf = marked => explain(marked, helper(), () => questionOn(marked));
  room.addEventListener("contextmenu", e => {
    const pane = evidence.paneAt(e.clientX, e.clientY);
    if (!pane || e.target.closest(".remark")) return;      // the box of a comment keeps the usual menu
    e.preventDefault();
    const links = pane.spotsAt(e).filter(s => s.menu), ofLinks = links.flatMap(s => s.menu(links.length > 1));
    // a right click on a word that nothing belongs to means this word
    if (!pane.marked() && !links.length && !document.body.classList.contains("editing")) pane.markWord(e.clientX, e.clientY);
    const marked = pane.marked(), ofWords = !marked ? [] : [
      [withKey(/\s/.test(marked.words.trim()) ? "Explain these words" : "Explain this word", "define"), () => meaningOf(marked)],
      [withKey(`Ask ${helper()} about this`, "ask"), () => questionOn(marked)],
      [withKey("Leave a comment", "comment"), () => commentOn(marked)],
      [withKey("Link it to another sentence", "link"), () => linkFrom(marked)],
      [withKey("Find this reference and put it here", "reference"), () => findReference(marked)],
      ["Copy", () => navigator.clipboard.writeText(marked.words)]];
    if (!marked && !links.length) return void showPaperMenu(e, pane.path);
    return void showMenu(e, marked && links.length ? [...ofWords, null, ...ofLinks] : [...ofWords, ...ofLinks]);
  });
  onEscape("marked", () => evidence.unmark());
  for (const [name, act] of Object.entries({ define: meaningOf, ask: questionOn, comment: commentOn, link: linkFrom, reference: findReference })) {
    onKey(name, () => { const marked = evidence.marked(); return marked ? void act(marked) : false; });
  }
  addEventListener("keydown", e => {        // to copy is always the same key
    if (e.key.toLowerCase() !== "c" || !(isMac ? e.metaKey : e.ctrlKey) || e.shiftKey || e.altKey) return;
    const marked = getSelection().isCollapsed && !e.target.closest?.("textarea, input") && evidence.marked();
    if (!marked) return;
    e.preventDefault();
    navigator.clipboard.writeText(marked.words);
  });
}
