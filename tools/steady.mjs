// Tests that the page keeps still under the hand of the reader: the column of papers, the bar above the pages, the pane in which
// a paper opens, and the panel of the references. Usage: node tools/steady.mjs [folder for pictures]
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "./chrome.mjs";
import { pdf } from "./sample.mjs";
import { text, trial } from "./trial.mjs";

const LONG = "A long name of a file that somebody once gave to a paper about the flow in narrow tubes, and never changed, final version";
const NAMES = [...Array.from({ length: 9 }, (_, i) => `Alpha ${2001 + i}`), LONG, `${LONG} two`, "Zeta 2020"];
/** The papers have one to three pages, and one of them has references. */
const paperOf = (name, i) => pdf(Array.from({ length: 1 + i % 3 }, (_, n) => text([`${name.slice(0, 40)}, page ${n + 1}`, "Flow was measured in glass tubes [1].",
  ...(i === 1 && n === 1 ? ["", "References", "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."] : [])])));

await trial(async ({ page, run, check, folderOf, base, press }) => {
  const folder = folderOf("Steady", {});
  mkdirSync(folder);
  NAMES.forEach((name, i) => writeFileSync(join(folder, `${name}.pdf`), paperOf(name, i), "latin1"));
  const project = run(["open", folder, "--no-window"]).match(/projects\/\S+/)[0];
  await page.go(`${base}/read/${project}`);
  await page.until("the column of papers", `document.querySelectorAll(".row").length === 12 && document.querySelector(".textLayer")`);
  await sleep(500);

  // where every row and every tool stands, whatever is chosen
  const places = () => page.js(`const top = e => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map(v => Math.round(v * 2) / 2).join(":"); };
    return { rows: [...document.querySelectorAll(".row")].map(top).join(), tools: [...document.querySelectorAll(".tools > :not([hidden])")].map(top).join(), bar: top(document.querySelector(".bar")), focus: document.activeElement.textContent }`);
  const names = () => page.js(`return [...document.querySelectorAll(".row .name")].map(b => b.title)`);
  const WITH_REFERENCES = (await names()).indexOf("Alpha 2002");
  const open = async n => {
    await press(".row .name", n);
    const title = (await names())[n];
    await page.until(`the paper ${title}`, `document.querySelector(".row.on .name")?.title === ${JSON.stringify(title)} && [...document.querySelectorAll(".pane")].some(p => p.querySelector(".textLayer")?.textContent.includes(${JSON.stringify(title.slice(0, 40))}))`);
    await sleep(150);
  };
  const before = await places();
  for (const n of [1, 10, 2, 11, 9, 4]) {
    await open(n);
    const now = await places();
    check(`row ${n + 1}: nothing in the column moves`, now.rows === before.rows);
    check(`row ${n + 1}: nothing in the bar moves`, now.tools === before.tools && now.bar === before.bar);
    check(`row ${n + 1}: the focus stays on the row`, now.focus.startsWith((await names())[n].slice(0, 10)));
  }
  await page.picture("s1-column");

  // where there is no room for a column of its own, it lies over the pages, from the top to the bottom
  const lies = () => page.js(`const box = s => document.querySelector(s).getBoundingClientRect(), c = box("#shelf"), f = box(".frame"), p = box("#panes");
    return { over: Math.round(p.right - c.left), full: Math.abs(c.top - f.top) < 1 && Math.abs(c.bottom - f.bottom) < 1 && Math.abs(c.right - f.right) < 1, room: Math.round(f.width) }`);
  const wide = await lies();
  check("in a wide window the column stands beside the pages", wide.room > 620 && wide.over <= 0 && wide.full);
  await page.size(900, 900);
  await page.until("the narrow page", `document.querySelector("#shelf").getBoundingClientRect().left < document.querySelector("#panes").getBoundingClientRect().right - 100`);
  const slim = await lies();
  check("in a narrow one it lies over them, with its full height", slim.room <= 620 && slim.over === 270 && slim.full);
  await page.picture("s1-narrow");
  await page.size(1440, 900);
  await page.until("the wide page again", `document.querySelector("#shelf").getBoundingClientRect().left >= document.querySelector("#panes").getBoundingClientRect().right - 1`);
  await sleep(300);

  // with two papers on the screen, a click never takes the one that the reader works with
  const panes = () => page.js(`return [...document.querySelectorAll(".pane-head span")].map(s => s.title)`), all = await names();
  await open(1);
  await page.js(`document.querySelectorAll(".row")[3].querySelector(".beside").click()`);
  await page.until("two papers", `document.querySelectorAll(".pane .textLayer").length >= 2 && document.querySelectorAll(".pane").length === 2`);
  check("a paper stands beside the first one", (await panes()).join() === [all[1], all[3]].join());
  await open(4);
  check("the next paper takes the second pane", (await panes()).join() === [all[1], all[4]].join());
  await open(1);
  await open(5);
  check("so it does after a click on the first one, which is open already", (await panes()).join() === [all[1], all[5]].join());
  await open(6);
  check("and the one after it", (await panes()).join() === [all[1], all[6]].join());
  await page.js(`const p = document.querySelectorAll(".pane")[0]; p.querySelector(".scroller").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 2 }))`);
  await open(7);
  check("the pane that the reader has touched is the one that changes", (await panes()).join() === [all[7], all[6]].join());
  await page.js(`document.querySelectorAll(".pane")[0].querySelector(".close").click()`);
  await page.until("one pane", `document.querySelectorAll(".pane").length === 1`);

  // the panel of the references can always be closed
  const panel = () => page.js(`const l = document.querySelector("#list"), b = document.querySelector("#references"); return { open: !l.hidden, seen: b.offsetWidth > 0, on: !b.disabled, says: l.innerText }`);
  await open(WITH_REFERENCES);
  await page.until("its references", `!document.querySelector("#references").disabled`);
  await page.click("#references");
  check("the panel opens", (await panel()).open && (await panel()).says.includes("1 reference"));
  await open(5);
  const other = await panel();
  check("with a paper that has none, the panel says so and its button stays", other.open && other.seen && other.on && other.says.includes("No references were found"));
  await page.picture("s2-references");
  await page.click("#references");
  check("the button closes it", !(await panel()).open && !(await panel()).on);
  await open(WITH_REFERENCES);
  await page.until("its references again", `!document.querySelector("#references").disabled`);
  await page.click("#references");
  await open(5);
  await page.click("#list .close");
  check("the cross in the panel closes it too", !(await panel()).open);
});
