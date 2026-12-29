// "Find this reference and put it here": from words that the reader marked to the work that they stand for.
import { button, make } from "../common.js";
import { showCard } from "./card.js";
import { origin } from "./item.js";
import { act, referencesOf, visit } from "./state.js";

const plain = text => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");

/** The entries that the words point to (`sure`), that stand behind them on the line, or that name them. */
function guess({ page, rects, words, paper }) {
  const { entries, marks } = referencesOf(paper), here = marks.filter(m => m.page === page);
  const meets = ([a0, b0, a1, b1]) => rects.some(([x0, y0, x1, y1]) => a0 < x1 && x0 < a1 && b0 < y1 && y0 < b1);
  const touched = here.filter(m => m.rects.some(meets));
  if (touched.length) return { sure: true, numbers: [...new Set(touched.flatMap(m => m.entries))] };
  const [, top, right, bottom] = rects.at(-1), middle = (top + bottom) / 2;
  const [behind] = here.map(m => ({ entries: m.entries, box: m.rects[0] }))
    .filter(({ box: [x0, y0, , y1] }) => Math.abs((y0 + y1) / 2 - middle) < 0.015 && x0 >= right - 0.005 && x0 - right < 0.2)
    .sort((a, b) => a.box[0] - b.box[0]);
  if (behind) return { numbers: behind.entries };
  const name = plain(words);
  return { numbers: name.length < 3 ? [] : entries.filter(e => plain(e.text + (e.found?.title ?? "")).includes(name)).slice(0, 5).map(e => e.number) };
}

/** An entry of its own for a work that stands in no list. */
function entryFor({ authors, year, title, place, doi }) {
  return `${authors.slice(0, 3).join(", ")} (${year ?? "no year"}). ${title}. ${place ?? ""}${doi ? ` doi:${doi}` : ""}`.trim();
}

function searchForm(words, choose) {
  const results = make("ol", { className: "references" });
  const box = make("input", { value: words, ariaLabel: "What to search for", spellcheck: false });
  const result = found => make("li", { className: "reference" },
    make("p", { className: "entry" }, make("strong", { textContent: found.title })),
    make("p", { className: "quiet", textContent: origin(found) }),
    make("p", { className: "choices" }, button("This is it", () => choose(found))));
  const says = text => make("li", { className: "quiet", textContent: text });
  const form = make("form", { className: "seek" }, box, make("button", { textContent: "Search" }));
  form.onsubmit = async event => {
    event.preventDefault();
    results.replaceChildren(says("Searching."));
    const found = (await act("search", { words: box.value }))?.results ?? [];
    results.replaceChildren(...(found.length ? found.map(result) : [says("Nothing was found.")]));
  };
  return [form, results, make("p", { className: "choices" }, button("Search the web", () => visit({ words: box.value })))];
}

export function findReference(marked) {
  const { sure, numbers } = guess(marked);
  if (sure) return showCard(numbers, marked.box);
  const { page, rects, words } = marked;
  const link = async text => {
    if (!await act("place", { page, rects, words, text })) return;
    const entry = referencesOf().entries.find(e => e.text === text);
    if (entry.status === "open") await act("get", { text });
    showCard([entry.number], marked.box);
  };
  const says = text => make("p", { className: "quiet", textContent: text });
  const more = !numbers.length ? [says("The list of references does not name these words. Search for the work that they stand for.")] : [
    make("p", { className: "choices" }, ...numbers.map(n => button(numbers.length === 1 ? "Link the marked words to it" : `Link them to ${n}`,
      () => link(referencesOf().entries.find(e => e.number === n).text)))),
    says("Is it another work? Search for it.")];
  return showCard(numbers, marked.box, [...more, ...searchForm(words, async found => {
    const text = entryFor(found);
    if (await act("found", { text, found })) await link(text);
  })]);
}
