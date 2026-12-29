// The menu for words that the reader has marked in the PDF: ask the helper about them, find their reference, copy them.
import { ask, make, sendsWithEnter } from "./common.js";
import { floating } from "./floating.js";
import { findReference } from "./references/find.js";

const menu = floating("menu"), sheet = floating("question");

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
export function setUpMarked({ evidence, scroller, api, helper, sent }) {
  scroller.addEventListener("contextmenu", e => {
    const marked = evidence.marked();
    if (!marked) return;                  // nothing is marked: the usual menu
    e.preventDefault();
    const choice = (text, onclick) => make("button", { type: "button", role: "menuitem", textContent: text,
      onclick: () => { menu.close(); onclick(); } });
    menu.fill(make("div", { role: "menu" },
      choice(`Ask ${helper()} about this`, () => askAbout(marked, { api, name: helper(), sent })),
      choice("Find this reference and put it here", () => findReference(marked)),
      choice("Copy", () => navigator.clipboard.writeText(marked.words))));
    menu.show({ left: e.clientX, right: e.clientX, top: e.clientY - 8, bottom: e.clientY - 4 });
  });
}
