// The card that says what marked words mean. It comes from the dictionary in the program, so it needs no model and no internet.
import { ask, button, make } from "./common.js";
import { floating } from "./floating.js";

const FEW = 3;                         // so many meanings of a word are shown at first
const KEEP = "chinese";
let latest = 0;                        // an answer that comes late must not cover the card of other words
const card = floating("meaning", () => { latest++; });
const withChinese = () => localStorage.getItem(KEEP) !== "off";

function meaningsOf({ meanings }, all) {
  const list = make("ol"), shown = meanings.slice(0, all ? undefined : FEW);
  shown.forEach(({ kind, text, example }, i) => list.append(make("li", {},
    kind && kind !== shown[i - 1]?.kind ? make("i", { textContent: `${kind} ` }) : null, text,
    example ? make("span", { className: "example", textContent: example }) : null)));
  return list;
}

function article(entry) {
  const rest = entry.meanings.length - FEW, list = make("div", {}, meaningsOf(entry, false));
  const more = rest > 0 ? button(`${rest} more meaning${rest > 1 ? "s" : ""}`, () => { list.replaceChildren(meaningsOf(entry, true)); more.remove(); card.focus(); }, "plain") : null;
  return make("article", {},
    make("h3", {}, entry.word, entry.sound ? make("span", { className: "sound", textContent: `/${entry.sound}/` }) : null),
    withChinese() ? make("div", { lang: "zh" }, ...entry.chinese.map(textContent => make("p", { textContent }))) : null,
    list, more, entry.older ? make("p", { className: "quiet", textContent: "The English is from an older dictionary." }) : null);
}

/** `askHelper` asks the model about the same words, for what a dictionary cannot say. */
export async function explain(marked, helper, askHelper) {
  const mine = ++latest;
  let found;
  try { found = await ask("/api/dictionary", { words: marked.words }); }
  catch (problem) { found = { entries: [], missing: [], problem: `The dictionary could not be opened. ${problem.message}` }; }
  if (mine !== latest) return;
  const { entries, missing, problem } = found;
  const none = problem ?? (missing.length ? `Not in the dictionary: ${missing.join(", ")}` : entries.length ? "" : "There is no word here that needs a dictionary.");
  function draw() {
    card.fill(...entries.map(article), none ? make("p", { className: "quiet", textContent: none }) : null,
      make("p", { className: "choices" }, button(`Ask ${helper} about this`, askHelper, "main"),
        entries.some(e => e.chinese.length) ? button(withChinese() ? "Hide the Chinese" : "Show Chinese", () => {
          localStorage.setItem(KEEP, withChinese() ? "off" : "on");
          draw();
          card.focus();
        }) : null));
  }
  draw();
  card.show(marked.box);
}
