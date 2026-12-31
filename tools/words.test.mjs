// Which words are marked between two points of a page: node --test tools/words.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { between, runOf, sentenceOf, wholeRun, wordAt } from "../web/words.js";

const TALL = 1.4;
/** Lines of text as {x, y, words, block, sentences}: each letter is 0.01 wide, a line 0.012 high. */
function page(...lines) {
  let line = 0;
  return lines.flatMap(({ x, y, text, block, sentence = block }) => {
    line++;
    let at = x;
    return text.split(" ").map(t => {
      const rect = [at, y, at + t.length * 0.01, y + 0.012], after = t.endsWith("=") ? "joins" : t.endsWith("-") ? "keeps-hyphen" : "space";
      at += (t.length + 1) * 0.01;
      return { text: t.replace("=", "-"), rect, line, block, sentence, after };
    });
  });
}
const TWO = page({ x: 0.1, y: 0.1, text: "The pressure rose in every small", block: 1 }, { x: 0.1, y: 0.12, text: "vessel of the re=", block: 1 }, { x: 0.1, y: 0.14, text: "modeling group.", block: 1 },
  { x: 0.55, y: 0.1, text: "Another column stands here beside", block: 2 }, { x: 0.55, y: 0.12, text: "the first one and is long", block: 2 }, { x: 0.55, y: 0.14, text: "enough to compare.", block: 2 });
const at = (x, y) => TWO[wordAt(TWO, x, y, TALL)].text;

test("a point on a word means this word, also at its first and last letter", () => {
  const { rect } = TWO.find(w => w.text === "pressure");
  for (const x of [rect[0] + 0.001, (rect[0] + rect[2]) / 2, rect[2] - 0.001]) assert.equal(at(x, 0.106), "pressure");
});
test("between two words the nearer one is meant, between two lines the nearer line", () => {
  assert.equal(at(0.132, 0.106), "The");
  assert.equal(at(0.139, 0.106), "pressure");
  assert.equal(at(0.11, 0.1130), "The");
  assert.equal(at(0.11, 0.1190), "vessel");
});
test("behind the end of a short line its last word is meant, and not a word above or in the next column", () => {
  assert.equal(at(0.38, 0.146), "group.");
  assert.equal(at(0.45, 0.126), "re-");
  assert.equal(at(0.02, 0.126), "vessel");
});
test("below the last line the last line is meant", () => assert.equal(at(0.12, 0.6), "modeling"));
test("a page without words means nothing", () => assert.equal(wordAt([], 0.5, 0.5, TALL), -1));

test("a run has the text as one reads it, and one box for each line", () => {
  const i = TWO.findIndex(w => w.text === "small"), j = TWO.findIndex(w => w.text === "group.");
  const { text, rects } = runOf(TWO, i, j, TALL);
  assert.equal(text, "small vessel of the remodeling group.");
  assert.equal(rects.length, 3);
  assert.deepEqual(rects[0], TWO[i].rect);
  assert.deepEqual(rects[1].map(v => +v.toFixed(3)), [0.1, 0.12, 0.27, 0.132]);
});
test("a hyphen that belongs to the word stays", () => {
  const words = page({ x: 0.1, y: 0.1, text: "after post-", block: 1 }, { x: 0.1, y: 0.12, text: "intervention care", block: 1 });
  assert.equal(runOf(words, 0, 3, TALL).text, "after post-intervention care");
});
test("a word that a line end cut in two is marked whole", () => {
  const cut = TWO.findIndex(w => w.text === "re-");
  assert.deepEqual(wholeRun(TWO, cut, cut), [cut, cut + 1]);
  assert.deepEqual(wholeRun(TWO, cut + 1, cut + 2), [cut, cut + 2]);
  assert.deepEqual(wholeRun(TWO, 0, 1), [0, 1]);
});
test("cells of a table do not become one wide box", () => {
  const words = [["12", 0.1], ["43", 0.4]].map(([text, x]) => ({ text, rect: [x, 0.1, x + 0.02, 0.112], line: 1, block: 1, sentence: 1, after: "space" }));
  assert.equal(runOf(words, 0, 1, TALL).rects.length, 2);
});
test("a sentence is found from any of its words", () => {
  const words = page({ x: 0.1, y: 0.1, text: "One is short.", block: 1, sentence: 0 }, { x: 0.1, y: 0.12, text: "Two is longer.", block: 1, sentence: 1 });
  assert.deepEqual(sentenceOf(words, 4), [3, 5]);
});

const pull = (from, to) => { const run = between(TWO, from, to, TALL); return run && runOf(TWO, ...run, TALL).text; };
const word = text => TWO.find(w => w.text === text).rect;
test("a drag marks the words that it covers, in both directions", () => {
  const from = [word("pressure")[0] - 0.002, 0.106], to = [word("in")[2] + 0.002, 0.107];
  assert.equal(pull(from, to), "pressure rose in");
  assert.equal(pull(to, from), "pressure rose in");
});
test("a drag that ends in the white before the next word leaves that word out", () => {
  assert.equal(pull([word("The")[0], 0.106], [word("rose")[0] - 0.001, 0.106]), "The pressure");
  assert.equal(pull([word("The")[2] + 0.001, 0.106], [word("rose")[2], 0.106]), "pressure rose");
});
test("the edge of a letter of the next word is not enough, half a word is", () => {
  assert.equal(pull([word("The")[0], 0.106], [word("rose")[0] + 0.003, 0.106]), "The pressure");
  assert.equal(pull([word("The")[0], 0.106], [word("rose")[0] + 0.02, 0.106]), "The pressure rose");
});
test("a drag inside one word marks this word", () => {
  assert.equal(pull([word("pressure")[0] + 0.02, 0.106], [word("pressure")[0] + 0.05, 0.106]), "pressure");
  assert.equal(pull([word("pressure")[0] + 0.03, 0.106], [word("pressure")[0] + 0.034, 0.106]), "pressure");
});
test("a drag over some lines marks to the end of the first and from the start of the last", () => {
  assert.equal(pull([word("every")[0], 0.106], [word("of")[2], 0.126]), "every small vessel of");
  assert.equal(pull([word("small")[2] + 0.05, 0.106], [word("vessel")[2], 0.126]), "vessel", "the white behind a line holds no word");
  assert.equal(pull([word("of")[0], 0.126], [word("vessel")[0] - 0.03, 0.146]), "of the re-");
});
test("a drag in the white marks nothing", () => {
  assert.equal(pull([word("group.")[2] + 0.02, 0.146], [word("group.")[2] + 0.06, 0.146]), null);
  assert.equal(between([], [0, 0], [1, 1], TALL), null);
});
