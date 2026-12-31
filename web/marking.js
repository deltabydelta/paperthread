// Marking words on the pages with the mouse. The browser's own marking follows the letters of a stand in font that lies below
// the picture of the page, and these are not exactly where the paper prints them. Here the program says where each word
// stands, and a drag marks the words that it covers. The marked words stay on one page.
import { isMac } from "./common.js";
import { knownWords, wordsOf } from "./pdfs.js";
import { between, runOf, sentenceOf, wholeRun, wordAt } from "./words.js";

const FAR = 4;                    // pixels: a shorter way is a click
const EDGE = 30;                  // pixels: so near the upper or lower end the page scrolls along

/**
 * `path()` is the paper in the pane, `at(x, y, n)` a place on a page, `tallOf(n)` the height of a page divided by its width.
 * `draw()` is called when other words are marked, and `chose()` when the hand has finished or the marking is gone.
 */
export function openMarking({ scroller, path, at, tallOf, draw, chose }) {
  let run = null;                 // the marked words: {n, first, last, text, rects}
  let hand = null;                // the button is down: {n, from, x, y, x0, y0, id}
  let pulled = false;             // the last press became a drag, so its click means nothing else

  function set(n, found) {
    const words = knownWords(path(), n), before = run;
    if (found) found = wholeRun(words, ...found);
    if (before?.n === n && found && before.first === found[0] && before.last === found[1]) return;
    run = found ? { n, first: found[0], last: found[1], ...runOf(words, ...found, tallOf(n)) } : null;
    if (run || before) draw();
  }

  /** Lets the marked words go, also below a hand that is still down. Says whether there were any. */
  function clear() {
    hand = null;
    if (!run) return false;
    run = null;
    draw();
    chose();
    return true;
  }

  /** Marks what lies between the point where the button went down and the hand. */
  function follow({ n, from, x, y }) {
    const words = knownWords(path(), n), to = at(x, y, n);
    if (words && to) set(n, between(words, from, [to.x, to.y], tallOf(n)));
  }

  function roll() {
    if (!hand) return;
    const { top, bottom } = scroller.getBoundingClientRect(), by = hand.y < top + EDGE ? hand.y - top - EDGE : hand.y > bottom - EDGE ? hand.y - bottom + EDGE : 0;
    if (by) { scroller.scrollTop += Math.max(-40, Math.min(by / 2, 40)); follow(hand); }
    requestAnimationFrame(roll);
  }

  // the browser marks nothing here, also not in a comment that lies in the way, and lets go what it has marked elsewhere
  scroller.addEventListener("mousedown", e => {
    if (e.button !== 0 || !e.target.closest(".page")) return;
    e.preventDefault();
    scroller.focus({ preventScroll: true });
    getSelection().removeAllRanges();
  });
  scroller.addEventListener("pointerdown", e => {
    pulled = false;
    if (e.button !== 0 || e.pointerType === "touch" || (isMac && e.ctrlKey) || !e.target.closest(".page")) return;
    const place = at(e.clientX, e.clientY);
    if (!place) return;
    wordsOf(path(), place.n).catch(() => {});
    if (e.shiftKey && run?.n === place.n) return;           // the click makes the marking longer
    clear();
    hand = { n: place.n, from: [place.x, place.y], x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY, id: e.pointerId };
  });
  scroller.addEventListener("pointermove", e => {
    if (!hand) return;
    [hand.x, hand.y] = [e.clientX, e.clientY];
    if (!pulled) {
      if (Math.hypot(hand.x - hand.x0, hand.y - hand.y0) < FAR) return;
      pulled = true;
      scroller.setPointerCapture(hand.id);
      roll();
    }
    follow(hand);
  });
  const end = async () => {
    const last = hand, of = path();
    hand = null;
    if (!last || !pulled) return;
    await wordsOf(of, last.n).catch(() => {});              // they are there already, but for the first moments of a page
    if (of !== path()) return;
    follow(last);
    chose();
  };
  scroller.addEventListener("pointerup", end);
  scroller.addEventListener("pointercancel", end);
  scroller.addEventListener("dragstart", e => e.preventDefault());     // a link of the PDF would be pulled away

  scroller.addEventListener("click", async e => {
    const place = !pulled && !document.body.classList.contains("writing") && (e.shiftKey ? !!run : e.detail > 1) && e.target.closest(".page") && at(e.clientX, e.clientY);
    if (!place) return;
    const of = path(), words = await wordsOf(of, place.n).catch(() => []), i = wordAt(words, place.x, place.y, tallOf(place.n));
    if (i < 0 || of !== path()) return;
    if (!e.shiftKey) set(place.n, e.detail === 2 ? [i, i] : sentenceOf(words, i));
    else if (run?.n === place.n) set(place.n, [Math.min(run.first, i), Math.max(run.last, i)]);
    chose();
  });

  return {
    clear,
    get run() { return run; },
    get pulled() { return pulled; },
    get isPulling() { return !!hand && pulled; },
    /** Marks the word at a point, if one stands there. */
    word(x, y) {
      const place = at(x, y), words = place && knownWords(path(), place.n);
      if (!words) return;
      const tall = tallOf(place.n), i = wordAt(words, place.x, place.y, tall);
      if (i < 0) return;
      const [x0, y0, x1, y1] = words[i].rect, near = 0.3 * (y1 - y0);
      if (place.x < x0 - near * tall || place.x > x1 + near * tall || place.y < y0 - near || place.y > y1 + near) return;
      set(place.n, [i, i]);
      chose();
    },
  };
}
