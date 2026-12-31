// Measures on real papers whether a drag marks the words that it goes over: node tools/drags.mjs <folder of PDFs> [page]
// An independent reader, pdftotext of poppler, says where some phrases of a page are printed. A hand in the engine of the Mac app
// pulls from their first to their last letter, and what is marked is compared. Run it before and after a change of web/marking.js
// or web/words.js. Needs a Mac with a screen, and poppler.
import { spawnSync } from "node:child_process";
import { join, resolve } from "node:path";
import { trial } from "./trial.mjs";
import { viewer } from "./viewer.mjs";

const [folder, number = "2"] = process.argv.splice(2);
const WORDS = 4, PHRASES = 12;                 // of each page
const SIGNS = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", "#39": "'" };
const even = t => t.normalize("NFKD").replace(/[\u0300-\u036f\u00ad]/g, "").replace(/[\u2010-\u2015\u2212]/g, "-").replace(/[\u2018\u2019]/g, "'").replace(/[\u201c\u201d]/g, '"').replace(/\s+/g, " ").trim();
let seed = 7;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;      // the same phrases each time

/** Some phrases of the page: words that stand close together on one line, with their place in parts of the page. */
function phrases(pdf) {
  const html = spawnSync("pdftotext", ["-bbox", "-f", number, "-l", number, pdf, "-"], { encoding: "utf8", maxBuffer: 1e9 }).stdout;
  const [, w, h] = html.match(/page width="([\d.]+)" height="([\d.]+)"/)?.map(Number) ?? [];
  if (!w) return [];
  const printed = [...html.matchAll(/xMin="([\d.-]+)" yMin="([\d.-]+)" xMax="([\d.-]+)" yMax="([\d.-]+)">([^<]*)</g)]
    .map(m => ({ word: m[5].replace(/&([a-z#0-9]+);/g, (_, name) => SIGNS[name] ?? ""), x0: +m[1], y0: +m[2], x1: +m[3], y1: +m[4] }));
  const isRun = run => run.every((p, i) => p.y1 - p.y0 > 5 && p.y1 - p.y0 < 16 && (!i || (Math.abs(p.y0 - run[i - 1].y0) < 0.6 && p.x0 > run[i - 1].x1 && p.x0 - run[i - 1].x1 < 6)));
  const runs = printed.map((_, i) => printed.slice(i, i + WORDS)).filter(run => run.length === WORDS && isRun(run));
  return runs.length ? Array.from({ length: PHRASES }, () => runs[Math.floor(random() * runs.length)])
    .map(run => ({ text: run.map(p => p.word).join(" "), x0: run[0].x0 / w, x1: run.at(-1).x1 / w, y: (run[0].y0 + run[0].y1) / 2 / h })) : [];
}

/** Pulls over each phrase, one point inside its ends, and gives back what was marked. */
const pulling = wanted => `const hand = wish => webkit.messageHandlers.hand.postMessage(wish), wait = ms => new Promise(r => setTimeout(r, ms)), marked = [];
  for (let i = 0; i < 400 && !document.querySelector(".textLayer span"); i++) await wait(50);
  await wait(800);
  const scroller = document.querySelector(".scroller"), page = document.querySelectorAll(".page")[${number} - 1];
  navigator.clipboard.writeText = async text => { window.copied = text; };
  for (const { x0, x1, y } of ${JSON.stringify(wanted)}) {
    scroller.scrollTop = page.offsetTop + y * page.offsetHeight - 300;
    for (let i = 0; i < 100 && !page.querySelector(".textLayer span"); i++) await wait(50);
    await wait(250);
    const box = page.getBoundingClientRect(), left = box.left + x0 * box.width + 1, right = box.left + x1 * box.width - 1, at = box.top + y * box.height;
    window.copied = "";
    hand({ mouse: "down", x: left, y: at });
    for (const part of [0.3, 0.7, 1]) { await wait(25); hand({ mouse: "move", x: left + part * (right - left), y: at }); }
    await wait(25); hand({ mouse: "up", x: right, y: at });
    await wait(120); hand({ key: "c", command: true });
    await wait(80); marked.push(window.copied);
  }
  throw new Error("MARKED" + btoa(unescape(encodeURIComponent(JSON.stringify(marked)))) + "MARKED");`;       // an error is the only thing that the window says aloud

await trial(async ({ run, check, base, start, library }) => {
  const webkit = viewer(), sum = { right: 0, all: 0 };
  const project = run(["open", resolve(folder ?? "."), "--no-window"]).match(/projects\/\S+/)[0];
  const papers = [...run(["list"]).matchAll(/papers\/\S+/g)].map(m => m[0]);
  console.log(`${papers.length} papers of ${project}, page ${number}`);
  for (const path of papers) {
    const wanted = phrases(join(library, path, "paper.pdf")), url = new URL(start);
    if (!wanted.length) { console.log(`${path}: no phrases on this page`); continue; }
    url.pathname = `/read/${path}`;
    const said = spawnSync(webkit, [url.href, "/", "1", pulling(wanted), "false"], { encoding: "utf8", maxBuffer: 1e9 }).stdout, data = said.match(/MARKED([A-Za-z0-9+/=]+)MARKED/);
    if (!data) { console.log(`${path}: ${said.trim().slice(0, 200)}`); continue; }
    const marked = JSON.parse(Buffer.from(data[1], "base64").toString()), wrong = wanted.map(({ text }, i) => [text, marked[i]]).filter(([a, b]) => even(a) !== even(b));
    console.log(`${path}: ${wanted.length - wrong.length} of ${wanted.length}`);
    wrong.forEach(([a, b]) => console.log(`    wanted «${a}», marked «${b}»`));
    sum.right += wanted.length - wrong.length;
    sum.all += wanted.length;
  }
  check(`${sum.right} of ${sum.all} phrases marked exactly`, sum.all > 0);
});
