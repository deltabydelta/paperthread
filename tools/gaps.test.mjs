// node --test tools/gaps.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { cutBelow, inkOf, layOut } from "../web/gaps.js";

const W = 300, H = 400;
/** A white page with grey boxes [left, top, right, bottom] in points. */
function sheet(...boxes) {
  const data = new Uint8ClampedArray(W * H * 4).fill(255);
  for (const [x0, y0, x1, y1] of boxes) for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) data.fill(60, 4 * (y * W + x), 4 * (y * W + x) + 3);
  return inkOf({ data, width: W, height: H });
}
/** Lines of words, 6 high every 10. The spaces between the words stand elsewhere in every line, as in print. */
const lines = (x0, x1, from, to) => {
  const out = [];
  for (let y = from, k = 0; y < to; y += 10, k++) {
    for (let x = x0, w = 0; x < x1; w++) { const long = 9 + (k * 7 + w * 5) % 13, end = Math.min(x + long, x1); out.push([x, y, end, y + 6]); x = end + 2; }
  }
  return out;
};
const line = (x0, y0, x1) => [x0 / W, y0 / H, x1 / W, (y0 + 6) / H];
const near = (value, wanted, off = 0.006) => assert.ok(Math.abs(value - wanted) <= off, `${value} is not ${wanted}`);

test("one column is cut over the whole width between two lines", () => {
  const { strips, box, y } = cutBelow(sheet(...lines(30, 270, 40, 360)), line(60, 100, 200));
  assert.equal(strips.length, 1);
  assert.deepEqual(strips[0].slice(0, 2), [0, 1]);
  near(y, 108 / H);
  near(box[0], 30 / W); near(box[1], 270 / W);
});

const TWO = [...lines(30, 140, 40, 360), ...lines(160, 270, 40, 360)];

test("in two columns only the column of the words moves", () => {
  const page = sheet(...TWO);
  for (const [x, own] of [[60, 0], [200, 1]]) {
    const { strips, box, y } = cutBelow(page, line(x, 100, x + 40));
    assert.equal(strips.length, 2);
    near(strips[0][1], 150 / W);
    near(strips[own][2], 108 / H);
    near(y, 108 / H);
    assert.equal(strips[1 - own][2], 1, "the other column stays");
    near(box[0], [30, 160][own] / W); near(box[1], [140, 270][own] / W);
  }
});

test("a wide figure below both columns moves with the longer one", () => {
  const page = sheet(...lines(30, 140, 40, 200), ...lines(160, 270, 40, 200), [30, 220, 270, 300], ...lines(30, 140, 320, 380), ...lines(160, 270, 320, 380));
  const { strips } = cutBelow(page, line(60, 100, 100));
  near(strips[0][2], 108 / H);
  assert.ok(strips[1][2] > 196 / H && strips[1][2] < 220 / H, `the right side moves from above the figure on: ${strips[1][2] * H}`);
});

test("a line of words over both columns moves as a whole, also when a space lies in the middle of the gutter", () => {
  const page = sheet(...lines(30, 140, 40, 200), ...lines(160, 270, 40, 200), [30, 230, 147, 236], [153, 230, 270, 236]);
  const cuts = [cutBelow(page, line(60, 100, 100)), cutBelow(page, line(200, 140, 240))];
  assert.ok(cuts[0].strips[1][2] < 230 / H && cuts[1].strips[0][2] < 230 / H, `${cuts[0].strips[1][2] * H} and ${cuts[1].strips[0][2] * H}`);
  const { shift } = layOut([{ cut: cuts[0], room: 0.1 }, { cut: cuts[1], room: 0.2 }]);
  near(shift(0.2, 232 / H), 0.3);
  near(shift(0.8, 232 / H), 0.3);
});

test("a space between the large words of a title is no gutter", () => {
  const page = sheet([30, 60, 120, 80], [125, 60, 270, 80], [30, 250, 100, 256], ...lines(30, 270, 290, 380));
  assert.equal(cutBelow(page, [30 / W, 60 / H, 120 / W, 80 / H]).strips.length, 1);
});

test("where no row between two lines is empty the cut takes the one with the least ink", () => {
  const tails = [40, 90, 150, 210, 250].map(x => [x, 106, x + 2, 109]), tops = [60, 120, 180].map(x => [x, 108, x + 2, 110]), hook = [[230, 106, 232, 110]];
  const { y } = cutBelow(sheet(...lines(30, 270, 40, 200), ...tails, ...tops, ...hook), line(60, 100, 200));
  near(y, 109.5 / H, 0.0013);                   // there only the hook and the three tops stand
});

test("the other column stays also where it is empty beside the marked line", () => {
  const right = [...lines(160, 270, 40, 80), [160, 104, 200, 116], ...lines(160, 270, 130, 360)];     // a large heading, a little lower than the line
  const { strips, box } = cutBelow(sheet(...lines(30, 140, 40, 360), ...right), line(60, 90, 100));
  assert.equal(strips.length, 2);
  near(strips[0][2], 98 / H);
  assert.equal(strips[1][2], 1);
  near(box[1], 140 / W);
  const left = [...lines(30, 140, 40, 80), [30, 104, 80, 116], ...lines(30, 140, 130, 360)];
  const other = cutBelow(sheet(...left, ...lines(160, 270, 40, 360)), line(200, 90, 240));
  assert.equal(other.strips[0][2], 1);
  near(other.box[0], 160 / W);
});

test("below a short last line there is room over the whole width of the text", () => {
  const { strips, box } = cutBelow(sheet(...lines(30, 270, 40, 100), ...lines(30, 90, 100, 110), ...lines(30, 270, 110, 360)), line(30, 100, 90));
  assert.equal(strips.length, 1);
  near(box[1], 270 / W);
});

test("the panels of a figure below a short line stay side by side", () => {
  const { strips } = cutBelow(sheet(...lines(30, 270, 40, 100), ...lines(30, 90, 100, 110), [30, 130, 140, 220], [160, 130, 270, 220], ...lines(30, 270, 240, 380)), line(30, 100, 90));
  assert.equal(strips.length, 1);
});

test("the numbers beside a list of references are no column of text", () => {
  const numbers = x => Array.from({ length: 10 }, (_, i) => [x, 45 + 30 * i + (x > 100 ? 3 : 0), x + 5, 51 + 30 * i + (x > 100 ? 3 : 0)]);
  const page = sheet(...numbers(30), ...lines(40, 142, 45, 360), ...numbers(157), ...lines(167, 270, 48, 360));
  const { strips, box } = cutBelow(page, line(40, 105, 100));
  assert.equal(strips.length, 2);
  near(strips[0][1], 149.5 / W);
  near(strips[0][2], 113 / H);
  near(box[0], 30 / W);
});

test("a caption beside a figure opens alone", () => {
  const panel = x => [[x, 60, x + 1, 160], [x, 160, x + 50, 161], [x + 20, 70, x + 22, 150]];           // axes and a curve
  const page = sheet(...lines(30, 80, 60, 170), ...panel(95), ...panel(155), ...panel(215), ...lines(30, 270, 200, 380));
  const { strips } = cutBelow(page, line(30, 100, 80));
  assert.equal(strips.length, 2);
  near(strips[0][2], 108 / H);
  assert.ok(strips[1][2] > 160 / H, `${strips[1][2] * H}`);
});

test("a gutter counts with its whole width, also when a figure above reaches into a part of it", () => {
  const page = sheet([30, 40, 158, 180], [160, 40, 270, 120], ...lines(160, 270, 210, 360), ...lines(30, 140, 213, 360));
  const { strips, box } = cutBelow(page, line(160, 270, 270));
  assert.equal(strips.length, 2);
  near(strips[1][2], 278 / H);
  assert.equal(strips[0][2], 1);
  near(box[0], 160 / W);
});

test("a space of a line far below does not make the gutter look longer than it is", () => {
  const page = sheet(...lines(30, 140, 40, 150), ...lines(160, 270, 40, 150), [30, 180, 149, 186], [151, 180, 270, 186]);
  const { strips } = cutBelow(page, line(60, 100, 100));
  assert.equal(strips.length, 2);
  assert.ok(strips[1][2] > 150 / H, `${strips[1][2] * H}`);
});

test("a number at the foot of the page stays below the text", () => {
  const { strips } = cutBelow(sheet(...TWO, [147, 380, 153, 386]), line(60, 100, 100));
  assert.ok(strips[1][2] > 356 / H && strips[1][2] < 380 / H, `${strips[1][2] * H}`);
});

test("a title above the columns does not hide the gutter", () => {
  const { strips } = cutBelow(sheet([40, 10, 260, 30], ...TWO), line(60, 40, 100));
  assert.equal(strips.length, 2);
  near(strips[0][2], 48 / H);
});

test("the cells of a table are not taken for columns of text", () => {
  const cells = [30, 70, 110].flatMap(x => Array.from({ length: 12 }, (_, k) => [x, 100 + 10 * k, x + 20, 106 + 10 * k]));
  const page = sheet(...lines(30, 140, 40, 90), ...cells, ...lines(30, 140, 230, 360), ...lines(160, 270, 40, 360));
  const { strips } = cutBelow(page, line(70, 130, 90));
  assert.equal(strips.length, 2, "one cut for the whole row");
  near(strips[0][1], 150 / W);
  near(strips[0][2], 138 / H);
});

test("the last line of a page has room below it", () => {
  const { y } = cutBelow(sheet(...lines(30, 270, 40, 360)), line(60, 350, 200));
  assert.ok(y > 356 / H && y < 366 / H, `${y * H}`);
});

test("a dark page is cut as well", () => {
  const data = new Uint8ClampedArray(W * H * 4).fill(20);
  for (const [x0, y0, x1, y1] of lines(30, 270, 40, 360)) for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) data.fill(230, 4 * (y * W + x), 4 * (y * W + x) + 3);
  near(cutBelow(inkOf({ data, width: W, height: H }), line(60, 100, 200)).y, 108 / H);
});

test("places move and come back", () => {
  const page = sheet(...TWO), at = (x, y) => cutBelow(page, line(x, y, x + 40));
  const gaps = [{ cut: at(60, 100), room: 0.1 }, { cut: at(60, 200), room: 0.05 }, { cut: at(200, 100), room: 0.2 }], page2 = layOut(gaps);
  near(page2.more, 0.2);
  near(page2.shift(0.3, 0.1), 0); near(page2.shift(0.3, 0.3), 0.1); near(page2.shift(0.3, 0.6), 0.15); near(page2.shift(0.8, 0.6), 0.2);
  near(page2.top(0), 108 / H); near(page2.top(1), 208 / H + 0.1); near(page2.top(2), 108 / H);
  for (const x of [0.2, 0.3, 0.7, 0.9]) for (let y = 0.01; y < 1; y += 0.037) near(page2.back(x, y + page2.shift(x, y)), y, 1e-9);
  near(page2.back(0.3, 108 / H + 0.05), 108 / H);          // inside the first gap
  const area = page2.pieces().reduce((s, [a, b, c, d]) => s + (c - a) * (d - b), 0);
  near(area, 1, 1e-9);
  assert.equal(layOut([]).more, 0);
  assert.equal(layOut([]).back(0.5, 0.4), 0.4);
});

test("two comments at the same line stand one below the other", () => {
  const cut = cutBelow(sheet(...TWO), line(60, 100, 100)), page = layOut([{ cut, room: 0.1 }, { cut, room: 0.05 }]);
  near(page.top(1) - page.top(0), 0.1, 1e-9);
  near(page.more, 0.15, 1e-9);
});
