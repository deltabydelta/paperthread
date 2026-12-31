// The PDFs that were opened, each of them once, whichever part of the page shows it, and where their pages can be cut.
import * as pdfjs from "./vendor/pdfjs/pdf.min.mjs";
import { ask } from "./common.js";
import { cutBelow, inkOf } from "./gaps.js";

export const VENDOR = "/web/vendor/pdfjs/";
const POINTS = 900;              // the width of the small picture in which the white between the lines is looked for
const PICTURES = 4;              // so many of them are kept
pdfjs.GlobalWorkerOptions.workerSrc = VENDOR + "pdf.worker.min.mjs";

const opened = new Map();        // path -> {pdf, cuts, pictures, words}
const versions = new Map();      // path -> which PDF the paper has

function paper(path) {
  if (!opened.has(path)) {
    opened.set(path, { cuts: new Map(), pictures: new Map(), words: new Map(), pdf: pdfjs.getDocument({ url: `/read/${path}/paper.pdf`,
      cMapUrl: VENDOR + "cmaps/", cMapPacked: true, standardFontDataUrl: VENDOR + "standard_fonts/", wasmUrl: VENDOR + "wasm/",
      iccUrl: VENDOR + "iccs/", isEvalSupported: false }).promise });
  }
  return opened.get(path);
}

export const pdfOf = path => paper(path).pdf;

/** The words of page n with the places where they are printed. They are kept while the paper is open. */
export function wordsOf(path, n) {
  const { words } = paper(path);
  if (!words.has(n)) {
    const asked = { known: null };
    asked.all = ask(`/api/${path}/words/${n}`).then(all => (asked.known = all), problem => { words.delete(n); throw problem; });
    words.set(n, asked);
  }
  return words.get(n).all;
}
/** The same, if they are there already. */
export const knownWords = (path, n) => opened.get(path)?.words.get(n)?.known ?? null;

/** Gives up a paper that nobody shows any more. */
export function forget(path) {
  opened.get(path)?.pdf.then(pdf => pdf.destroy()).catch(() => {});
  opened.delete(path);
}

/** `version` belongs to the PDF that the paper has now. True when another one was opened here before. */
export function isReplaced(path, version) {
  const before = versions.get(path);
  versions.set(path, version);
  return before !== undefined && before !== version && opened.has(path);
}

async function inkOfPage(path, n) {
  const page = await (await pdfOf(path)).getPage(n), whole = page.getViewport({ scale: 1 });
  const viewport = page.getViewport({ scale: POINTS / whole.width }), canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [Math.round(viewport.width), Math.round(viewport.height)];
  const context = canvas.getContext("2d", { willReadFrequently: true });
  await page.render({ canvas, canvasContext: context, viewport }).promise;
  return inkOf(context.getImageData(0, 0, canvas.width, canvas.height));
}

const nameOf = (n, line) => `${n} ${line.join(" ")}`;

/** The cut below a line, if it is known already. */
export const knownCut = (path, n, line) => opened.get(path)?.cuts.get(nameOf(n, line));

/** The cut below a line of page n. */
export async function cutOf(path, n, line) {
  const { cuts, pictures } = paper(path), name = nameOf(n, line);
  if (cuts.has(name)) return cuts.get(name);
  if (!pictures.has(n)) {
    if (pictures.size >= PICTURES) pictures.delete(pictures.keys().next().value);
    pictures.set(n, inkOfPage(path, n));
  }
  const cut = cutBelow(await pictures.get(n), line);
  cuts.set(name, cut);
  return cut;
}
