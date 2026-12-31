// Where a page opens so that a comment has room below the words it is about. Nothing here knows the PDF viewer or the page
// of the browser: a picture of the ink goes in, places come out. All places are fractions of the page in the file, 0 to 1.
//
// A page is cut below the marked line. In a paper with two columns only this column moves down; the other one stays until
// something that crosses both of them, such as a wide figure, has to move too. So a cut is a list of strips from left to
// right, and each strip says from which height on it moves.

const LINES_OF_A_GUTTER = 6;        // white over so many lines is a gutter, less is a space between words
const GUTTER = 0.008;               // of the width of the page, about 5 points
const NO_SPACE = 0.5;               // of the height of the line: in a title the space between two words can be wider than a gutter
const NARROWEST = 0.2;              // of the width: a narrower strip is a column of a table or a caption beside a figure
const NUMBERS = 0.06;               // of the width: a narrower strip holds the numbers of a list, which belong to the text beside them
const CROSSING = 0.015;             // of the width, to both sides of the middle of a gutter: wider than the space between two words
const LONG = 0.4;                   // of the height: several gutters that are shorter than this stand between the cells of a table

/** The ink of a page as a grid that says at once whether a part of it is empty. `data` are the bytes of an RGBA picture. */
export function inkOf({ data, width, height }) {
  const light = new Uint8Array(width * height), count = new Uint32Array(256);
  for (let i = 0; i < light.length; i++) {
    light[i] = (data[4 * i] * 77 + data[4 * i + 1] * 150 + data[4 * i + 2] * 29) >> 8;
    count[light[i]]++;
  }
  const paper = count.indexOf(Math.max(...count));      // the most common brightness: also a scan has a paper
  const sum = new Uint32Array((width + 1) * (height + 1)), row = width + 1;
  for (let y = 0; y < height; y++) {
    for (let x = 0, line = 0; x < width; x++) {
      line += Math.abs(light[y * width + x] - paper) > 40 ? 1 : 0;
      sum[(y + 1) * row + x + 1] = sum[y * row + x + 1] + line;
    }
  }
  return { width, height, paper,
    /** How many dark points lie in [x0, x1) and [y0, y1), given in points of the grid. */
    dark: (x0, y0, x1, y1) => sum[y1 * row + x1] - sum[y0 * row + x1] - sum[y1 * row + x0] + sum[y0 * row + x0] };
}

const clamp = (v, low, high) => Math.min(Math.max(v, low), high);

/** The gutters between the columns at a line: `sure` ones stand between columns of text, `other` ones in a table or beside a figure.
 *  Both lists begin and end with the margins, which can be [0, 0] and [width, width]. A gutter is [left, right, length up and
 *  down]. */
function gutters(ink, top, bottom) {
  const { width, height } = ink, size = bottom - top, least = LINES_OF_A_GUTTER * size;
  const lengths = Array.from({ length: width }, (_, x) => {        // of the white from the line up and down
    if (ink.dark(x, top, x + 1, bottom)) return 0;
    let up = top, down = bottom;
    while (up > 0 && !ink.dark(x, up - 1, x + 1, up)) up--;
    while (down < height && !ink.dark(x, down, x + 1, down + 1)) down++;
    return down - up;
  });
  /** The parts of [from, to) in which the white is at least so long. */
  const parts = (from, to, low) => {
    const out = [];
    for (let x = from; x < to; x++) if (lengths[x] >= low) { if (out.at(-1)?.[1] === x) out.at(-1)[1]++; else out.push([x, x + 1]); }
    return out;
  };
  const thinnest = Math.ceil(Math.max(GUTTER * width, NO_SPACE * size));
  /** The gutter in [from, to): as long as the white is over the least width of a gutter, and as wide as at least half of that
   *  white reaches. A figure above can stand in a part of it, or a label, or it goes on in a space between two words. */
  const describe = ([from, to]) => {
    let long = 0;
    for (let x = from; x + thinnest <= to; x++) long = Math.max(long, Math.min(...lengths.slice(x, x + thinnest)));
    return long ? [...parts(from, to, 0.5 * long).reduce((a, b) => (b[1] - b[0] > a[1] - a[0] ? b : a)), long] : [from, to, 0];
  };
  // Beside the text the line says nothing: a short last line and an empty column look the same there. Only what is white over a
  // good part of the page counts, and it is a gutter when it does not reach the edge.
  const white = parts(0, width, 1), wide = LONG * height;
  const found = white.flatMap(([a, b]) => (a > 0 && b < width ? [describe([a, b])] : parts(a, b, wide).filter(([c, d]) => c > 0 && d < width).map(describe)));
  const edge = parts(0, width, wide), left = edge[0]?.[0] === 0 ? edge[0] : [0, 0], right = edge.at(-1)?.[1] === width ? edge.at(-1) : [width, width];
  const all = found.filter(g => g[2] >= least);
  /** With the margins, and without the white between the numbers of a list and its text: that is the narrower one of the two. */
  const between = inner => {
    for (const list = [left, ...inner, right]; ;) {
      const k = list.findIndex((g, i) => i > 0 && g[0] - list[i - 1][1] < NUMBERS * width), broad = g => (g === left || g === right ? width : g[1] - g[0]);
      if (k < 0 || list.length === 2) return list;
      list.splice(broad(list[k]) < broad(list[k - 1]) ? k : k - 1, 1);
    }
  };
  const longest = Math.max(...all.map(g => g[2])), sure = between(all.filter(g => g[2] >= 0.7 * longest));
  const isText = sure.every((g, i) => !i || g[0] - sure[i - 1][1] >= NARROWEST * width) && (sure.length < 4 || longest >= wide);
  return { sure: isText ? sure : [left, right], other: [left, ...all, right] };
}

/** The first empty row of a strip from `from` on in steps of `step`, or null. It has to be empty over `thick` rows. */
function emptyRow(ink, x0, x1, from, to, step, thick) {
  for (let y = from; step > 0 ? y <= to : y >= to; y += step) {
    const a = clamp(y - (thick >> 1), 0, ink.height), b = clamp(a + thick, 0, ink.height);
    if (!ink.dark(x0, a, x1, b)) return y;
  }
  return null;
}

/** The row with the least ink from `from` to `to`: where the letters of two lines reach into each other. */
function thinnestRow(ink, x0, x1, from, to) {
  let best = clamp(from, 0, ink.height - 1), least = Infinity;
  for (let y = best; y <= Math.min(to, ink.height - 1); y++) {
    const dark = ink.dark(x0, y, x1, y + 1);
    if (dark < least) [best, least] = [y, dark];
  }
  return best;
}

/** How many letters a cut goes through: places with ink right above and right below it. */
function severed(ink, { strips }) {
  let count = 0;
  for (const [a, b, at] of strips) {
    const y = Math.round(at * ink.height);
    if (y < 1 || y >= ink.height || !ink.dark(0, y - 1, ink.width, y) || !ink.dark(0, y, ink.width, y + 1)) continue;
    for (let x = Math.round(a * ink.width); x < Math.round(b * ink.width); x++) if (ink.dark(x, y - 1, x + 1, y) && ink.dark(x, y, x + 1, y + 1)) count++;
  }
  return count;
}

/** The cut below a line of the page. `line` is its box; `strips` are [left, right, height] and `box` is the width of the text.
 *  `isDark` tells of a page with light letters. */
export function cutBelow(ink, line) {
  const { width, height } = ink;
  const top = clamp(Math.round(line[1] * height), 0, height - 2), bottom = clamp(Math.round(line[3] * height), top + 1, height - 1);
  const middle = Math.round((line[0] + line[2]) / 2 * width);
  const { sure, other } = gutters(ink, top, bottom), cut = cutBetween(ink, sure, top, bottom, middle);
  if (sure.length > 2 || other.length === 2) return cut;
  // no columns of text: all of the page moves, as the row of a table does, but not through a figure beside the line
  const through = severed(ink, cut), alone = through && cutBetween(ink, other, top, bottom, middle);
  return alone && severed(ink, alone) < through / 2 ? alone : cut;
}

/** The cut below the line from `top` to `bottom` when these gutters stand between the columns. */
function cutBetween(ink, all, top, bottom, middle) {
  const { width, height } = ink, size = bottom - top;
  const after = Math.max(1, all.findIndex(([a]) => a >= middle)), [a, b] = [all[after - 1], all[after]];
  const [x0, x1] = [a[1], b[0]];
  const from = Math.round(bottom - size * 0.25), below = emptyRow(ink, x0, x1, from, Math.min(bottom + size, height), 1, 1);
  let y = below ?? thinnestRow(ink, x0, x1, from, Math.round(bottom + size * 0.6));
  if (below !== null) {               // the middle of the white between this line and the next one, but near this one
    let end = below;
    while (end < height && end - below < size * 0.5 && !ink.dark(x0, end, x1, end + 1)) end++;
    y = Math.round((below + end) / 2);
  }
  const side = (s0, s1, gutter) => {
    if (gutter[0] === 0 || gutter[1] === width) return null;          // the margin of the page: nothing stands there
    const g = Math.round((gutter[0] + gutter[1]) / 2), reach = Math.round(CROSSING * width);
    const g0 = Math.min(Math.max(gutter[0], g - reach), g - 1), g1 = Math.max(Math.min(gutter[1], g + reach), g + 2);
    let crossing = y;
    while (crossing < height && !ink.dark(g0, crossing, g1, crossing + 1)) crossing++;
    if (crossing >= height) return height;
    const thick = Math.max(2, Math.round(size * 0.3));
    const [left, right] = s0 < g ? [s0, g] : [g, s1];
    return emptyRow(ink, left, right, crossing - (thick >> 1), Math.round(size), -1, thick) ?? thinnestRow(ink, left, right, crossing - size, crossing);
  };
  const strips = [], gl = side(0, a[0], a), gr = side(b[1], width, b);
  const inner = [gl === null ? 0 : (a[0] + a[1]) / 2 / width, gr === null ? 1 : (b[0] + b[1]) / 2 / width];
  if (gl !== null) strips.push([0, inner[0], gl / height]);
  strips.push([...inner, y / height]);
  if (gr !== null) strips.push([inner[1], 1, gr / height]);
  return { strips, box: [x0 / width, x1 / width], y: y / height, isDark: ink.paper < 128 };
}

const stripAt = ({ strips }, x) => strips.find(([, b]) => x < b) ?? strips.at(-1);

/** The gaps of one page. Each has its `cut` and its `room`, the height that it needs. */
export function layOut(gaps) {
  const moving = (x, y) => gaps.filter(g => y >= stripAt(g.cut, x)[2]);
  const sum = list => list.reduce((s, g) => s + g.room, 0);
  /** How far a point of the file has moved down. */
  const shift = (x, y) => sum(moving(x, y));
  const middle = ({ box }) => (box[0] + box[1]) / 2;
  const edges = [...new Set([0, 1, ...gaps.flatMap(g => g.cut.strips.flatMap(([a, b]) => [a, b]))])].sort((a, b) => a - b);
  const cells = edges.slice(1).map((b, i) => [edges[i], b]).filter(([a, b]) => b - a > 1e-6);
  return {
    shift,
    /** How much higher the page is than in the file. */
    get more() { return Math.max(0, ...cells.map(([a, b]) => shift((a + b) / 2, 0.99999))); },
    /** The upper edge of the room of gap k on the screen. Two at the same place stand one below the other. */
    top(k) {
      const { cut } = gaps[k], x = middle(cut);
      const before = gaps.filter((g, i) => { const t = stripAt(g.cut, x)[2]; return t < cut.y || (t === cut.y && i < k); });
      return cut.y + sum(before);
    },
    /** The place in the file of a point on the screen. In a gap it is the line above it. */
    back(x, y) {
      const steps = gaps.map(g => [stripAt(g.cut, x)[2], g.room]).sort((a, b) => a[0] - b[0]);
      let moved = 0;
      for (const [at, room] of steps) {
        if (y < at + moved) break;
        if (y < at + moved + room) return at;
        moved += room;
      }
      return y - moved;
    },
    /** The pieces that the page is drawn from: [left, top, right, bottom, how far it moves]. */
    pieces() {
      return cells.flatMap(([a, b]) => {
        const steps = [...new Set([0, 1, ...gaps.map(g => stripAt(g.cut, (a + b) / 2)[2])])].sort((p, q) => p - q);
        return steps.slice(1).map((end, i) => [a, steps[i], b, end, shift((a + b) / 2, steps[i])]);
      });
    },
  };
}
