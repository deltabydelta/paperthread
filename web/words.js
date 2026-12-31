// Which words of a page lie between two points, with their text and their boxes. The words come from the program, which
// knows where each of them is printed. Points and boxes are parts of the width and height of the page; `tall` is its height
// divided by its width.
const ACROSS = 8;                  // so much more a step up or down counts than one to the side
const APART = 3;                   // heights of a line: a wider gap in it stays free, as in a table
const TOUCHED = 0.4;               // of the height of a line: a word is marked from about one letter on
const shapes = new WeakMap();      // the words of a page -> its lines

function linesOf(words) {
  if (shapes.has(words)) return shapes.get(words);
  const lines = new Map(), blocks = new Map();
  words.forEach(({ rect: [x0, y0, x1, y1], line, block }, i) => {
    if (!lines.has(line)) lines.set(line, { block, first: i, last: i, y0, y1 });
    const l = lines.get(line), b = blocks.get(block);
    Object.assign(l, { last: i, y0: Math.min(l.y0, y0), y1: Math.max(l.y1, y1) });
    blocks.set(block, b ? [Math.min(b[0], x0), Math.max(b[1], x1)] : [x0, x1]);
  });
  // the white behind a short last line belongs to this line, so each one is as wide as its paragraph
  const all = [...lines.values()].map(l => ({ ...l, x0: blocks.get(l.block)[0], x1: blocks.get(l.block)[1] }));
  shapes.set(words, all);
  return all;
}

const away = (v, from, to) => Math.max(from - v, v - to, 0);

function lineAt(words, x, y, tall) {
  let best = null, least = Infinity;
  for (const line of linesOf(words)) {
    const far = away(x, line.x0, line.x1) + ACROSS * tall * away(y, line.y0, line.y1);
    if (far < least) [best, least] = [line, far];
  }
  return best;
}

/** The number of the word that is meant at a point, or -1 on a page without words. */
export function wordAt(words, x, y, tall) {
  const best = lineAt(words, x, y, tall);
  if (!best) return -1;
  let word = best.first;
  const off = i => away(x, words[i].rect[0], words[i].rect[2]);
  for (let i = best.first; i <= best.last; i++) if (off(i) < off(word)) word = i;
  return word;
}

/**
 * The first and the last word that a drag from one point to another covers, or null. The white before and behind a word belongs
 * to no word, and a word that is only touched does not count: a hand seldom stops exactly at the end of a word.
 */
export function between(words, one, two, tall) {
  let [p, q] = [one, two].map(([x, y]) => ({ x, line: lineAt(words, x, y, tall) }));
  if (!p.line) return null;
  if (p.line.first > q.line.first || (p.line === q.line && p.x > q.x)) [p, q] = [q, p];
  const isIn = i => {
    const [x0, y0, x1, y1] = words[i].rect, from = i <= p.line.last ? Math.max(p.x, x0) : x0, to = i >= q.line.first ? Math.min(q.x, x1) : x1;
    return to - from >= Math.min(TOUCHED * (y1 - y0) * tall, 0.4 * (x1 - x0)) || (from === p.x && to === q.x && to > from);
  };
  let [first, last] = [p.line.first, q.line.last];
  while (first <= last && !isIn(first)) first++;
  while (last >= first && !isIn(last)) last--;
  return first <= last ? [first, last] : null;
}

/** The first and the last word of the sentence that has this word. */
export function sentenceOf(words, i) {
  const { sentence } = words[i];
  return [words.findIndex(w => w.sentence === sentence), words.findLastIndex(w => w.sentence === sentence)];
}

/** The same run, with both halves of a word that a line end cut in two. */
export function wholeRun(words, first, last) {
  while (first > 0 && words[first - 1].after !== "space") first--;
  while (last < words.length - 1 && words[last].after !== "space") last++;
  return [first, last];
}

/** The words from the first to the last one: their text, and one box for each line. */
export function runOf(words, first, last, tall) {
  let text = "";
  const rows = [];
  for (let i = first; i <= last; i++) {
    const { rect, line, after } = words[i], [x0, y0, x1, y1] = rect, row = rows.at(-1);
    text += i === last ? words[i].text : after === "space" ? `${words[i].text} ` : after === "joins" ? words[i].text.slice(0, -1) : words[i].text;
    if (row?.line === line && x0 - row.rect[2] < APART * (row.rect[3] - row.rect[1]) * tall) {
      row.rect = [Math.min(row.rect[0], x0), Math.min(row.rect[1], y0), Math.max(row.rect[2], x1), Math.max(row.rect[3], y1)];
    } else rows.push({ line, rect: [...rect] });
  }
  return { text, rects: rows.map(r => r.rect) };
}
