// What the checks of the pages share: a library of its own, the program, a browser without a window, and hands for it.
import { spawn, spawnSync } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { browser, sleep } from "./chrome.mjs";
import { pdf } from "./sample.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
const KEYS = { Enter: 13, Escape: 27, Backspace: 8, ",": 188 }, PLACES = { ",": "Comma" };
export const SHIFT = 8, COMMAND = process.platform === "darwin" ? 4 : 2;

/** A script that finds where a hand has to pull to mark words: a point in the first one and a point in the last one. */
export const ENDS = `(words, pane = document) => {
  const text = [...pane.querySelectorAll(".textLayer span")].find(s => s.textContent.includes(words) && !s.children.length).firstChild, from = text.data.indexOf(words);
  const box = (a, b) => { const range = document.createRange(); range.setStart(text, a); range.setEnd(text, b); return range.getBoundingClientRect(); };
  const first = box(from, from + words.split(" ")[0].length), last = box(from + words.length - words.split(" ").at(-1).length, from + words.length);
  return [first.left + first.width / 4, (first.top + first.bottom) / 2, last.right - last.width / 4, (last.top + last.bottom) / 2];
}`;

/** Lines of a page, from its top. */
export const text = rows => rows.map((t, i) => [70, 760 - 18 * i, t]);
const CITED = pdf([text(["Flow in long and very narrow glass tubes", "", "We measured the flow in narrow tubes."])]);

/** The public registers in one small server: one free paper, one that is not free, and nothing about the third. */
async function standIn() {
  const work = (title, family, year, doi) => ({ title: [title], author: [{ family }], issued: { "date-parts": [[year]] }, DOI: doi, "container-title": ["Journal of Flow"] });
  const works = [work("Flow in long and very narrow glass tubes", "Smith", 2019, "10.1234/tubes"),
    work("Pressure in trees that branch many times", "Jones", 2020, "10.1234/trees")];
  const server = createServer((request, answer) => {
    const url = decodeURIComponent(request.url).toLowerCase(), json = value => answer.end(JSON.stringify(value));
    if (url === "/api/tags") return json({ models: [{ name: "small:2b", capabilities: ["completion", "tools"] }] });
    if (url.includes("/works?")) return json({ message: { items: works } });
    if (url.includes("/europepmc/")) return json({ resultList: { result: [url.includes("tubes") ? { pmcid: "PMC7", abstractText: "We measured the flow in narrow tubes." }
      : { abstractText: "We measured the pressure in trees of glass." }] } });
    if (url.includes("prefix=pmc7.")) return answer.end("<Key>PMC7.1/PMC7.1.pdf</Key>");
    if (url.endsWith("/pmc7.1/pmc7.1.pdf")) return answer.end(Buffer.from(CITED, "latin1"));
    answer.statusCode = 404;
    answer.end();
  });
  await new Promise(r => server.listen(0, "127.0.0.1", r));
  server.unref();
  return { address: `http://127.0.0.1:${server.address().port}` };
}

/**
 * Runs `test` with everything that it needs. `refusals` are parts of addresses that the program refuses on purpose.
 * Pictures go into the folder that the command line names.
 */
export async function trial(test, refusals = []) {
  const pictures = process.argv[2] && resolve(process.argv[2]);
  const home = mkdtempSync(join(tmpdir(), "paperthread-pages-")), library = join(home, "knowledge"), registers = await standIn();
  const env = { ...process.env, PAPERTHREAD_REGISTERS: registers.address, OLLAMA_HOST: registers.address, HOME: home, XDG_CACHE_HOME: join(home, "cache"), PAPERTHREAD_WEB: join(ROOT, "web") };

  function run(args, input = "") {
    const done = spawnSync(PROGRAM, ["--library", library, ...args],
      { input: typeof input === "string" ? input : JSON.stringify(input), env, encoding: "utf8" });
    if (done.status !== 0) throw new Error(`${args.join(" ")}: ${done.stderr}`);
    return done.stdout.trim();
  }

  let passed = 0;
  function check(what, good) {
    if (!good) throw new Error(`wrong: ${what}`);
    passed++;
    console.log(`  ok  ${what}`);
  }

  /** A folder of PDFs with one page each: file name -> its lines. */
  const folderOf = (name, papers) => {
    for (const [path, lines] of Object.entries(papers)) {
      const file = join(home, name, path);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, pdf([text(lines)]));
    }
    return join(home, name);
  };

  const server = spawn(PROGRAM, ["--library", library, "serve"], { env, stdio: ["ignore", "pipe", "inherit"] });
  const start = await new Promise(r => server.stdout.once("data", d => r(String(d).trim())));
  const page = await browser(home, pictures);

  const mouse = (type, x, y, button = "left") => page.send("Input.dispatchMouseEvent", { type, x, y, button, buttons: button === "left" ? 1 : 2, clickCount: 1 });
  /** Holds the button down along some points. */
  const pull = async (...points) => {
    await mouse("mousePressed", ...points[0]);
    for (const p of points.slice(1)) await mouse("mouseMoved", ...p);
    await mouse("mouseReleased", ...points.at(-1));
  };
  const pressAt = async (x, y, button) => { await mouse("mousePressed", x, y, button); await mouse("mouseReleased", x, y, button); };
  const at = (selector, n = 0) => page.js(`const b = document.querySelectorAll(${JSON.stringify(selector)})[${n}].getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]`);
  const hands = {
    mouse, pull, pressAt, at,
    press: async (selector, n) => pressAt(...await at(selector, n)),
    pressRight: async (selector, n) => pressAt(...await at(selector, n), "right"),
    async type(key, modifiers = 0) {
      const code = PLACES[key] ?? (/^\d$/.test(key) ? `Digit${key}` : key.length === 1 ? `Key${key.toUpperCase()}` : key);
      const which = { key, code, modifiers, windowsVirtualKeyCode: KEYS[key] ?? key.toUpperCase().charCodeAt(0) };
      await page.send("Input.dispatchKeyEvent", { type: "keyDown", text: key === "Enter" ? "\r" : undefined, ...which });
      await page.send("Input.dispatchKeyEvent", { type: "keyUp", ...which });
    },
    write: words => page.send("Input.insertText", { text: words }),
    /** Marks words on a page. The answer is their box on the window. */
    async mark(words) {
      const [x0, y0, x1, y1] = await page.js(`return (${ENDS})(${JSON.stringify(words)})`);
      await pull([x0, y0], [(x0 + x1) / 2, (y0 + y1) / 2], [x1, y1]);
      await page.until(`marked words: ${words}`, `document.querySelector(".marking i")`);
      return page.js(`const b = document.querySelector(".marking i").getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom]`);
    },
    choose: words => page.js(`[...document.querySelectorAll(".menu button")].find(b => b.textContent.startsWith(${JSON.stringify(words)})).click()`),
  };
  try {
    await page.size(1440, 900);
    await page.go(start);
    await test({ page, run, check, home, library, folderOf, start, base: new URL(start).origin, ...hands });
    const known = page.errors.filter(e => !e.includes("favicon") && !refusals.some(r => e.includes(r)));
    check(`no error in the browser ${known.join("; ")}`, known.length === 0);
    console.log(`${passed} checks passed`);
  } catch (problem) {
    console.error(`FAILED ${problem.message}\n${page.errors.join("\n")}`);
    process.exitCode = 1;
  } finally {
    await page.close();
    server.kill();
    await sleep(300);
    rmSync(home, { recursive: true, force: true, maxRetries: 5 });
  }
}
