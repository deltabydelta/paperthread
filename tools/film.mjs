// Makes the pictures and the short film for the page on GitHub, into docs/pictures: node tools/film.mjs
// Needs what tools/pages.mjs needs, and ffmpeg and Python with Pillow. Builds nothing: run cargo build first.
//
// It is the real program with a library of its own. The paper, the reader, the notes and the answer of the helper are invented.
// Only the pointer of the mouse and the line below the window are drawn. Everything runs slower than it will be shown, so that
// no picture is missed.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { browser, sleep } from "./chrome.mjs";

const SLOW = 3, RATE = 25, WIDE = 1280, HIGH = 800, LINE = 76, SCALE = 1.5;
const ROOT = resolve(import.meta.dirname, "..");
const PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
const out = join(ROOT, "docs/pictures");
const home = mkdtempSync(join(tmpdir(), "paperthread-film-"));
const library = join(home, "knowledge");
const env = { ...process.env, OLLAMA_HOST: "http://127.0.0.1:9", HOME: home, XDG_CACHE_HOME: join(home, "cache"), PAPERTHREAD_WEB: join(ROOT, "web") };
mkdirSync(out, { recursive: true });

function tool(name, words, input = "") {
  const done = spawnSync(name, words, { input, env, encoding: "utf8", maxBuffer: 1e9 });
  if (done.status) throw new Error(`${name} ${words[0]}: ${done.stderr}`);
  return done.stdout.trim();
}
const run = (args, input) => tool(PROGRAM, ["--library", library, ...args], typeof input === "object" ? JSON.stringify(input) : input);

const SAID = "A lid helps more than a thick wall. Most of the heat goes out through the wall. And it is the same for coffee.";
const NOTES = { notes: [
  { kind: "said", heading: "A lid helps more than a thick wall.", verdict: "correct",
    points: [{ text: "Yes, about three times as much.", quotes: ["The lid alone slowed the cooling by 46 percent, the thick wall alone by 14 percent"] }] },
  { kind: "said", heading: "Most of the heat goes out through the wall.", verdict: "wrong",
    points: [{ text: "Most of it leaves at the top. The wall takes less than a quarter.", quotes: ["About two thirds of the heat left through the open surface, and less than a quarter through the wall"] }] },
  { kind: "said", heading: "It is the same for coffee.", verdict: "not_in_paper", searched: ["coffee", "milk"],
    points: [{ text: "They tested nothing but black tea.", quotes: ["We tested one size of cup and black tea only"] }] },
  { kind: "missed", heading: "A cold thick cup cools the tea at first.",
    points: [{ text: "It takes 7 degrees in the first minute.", quotes: ["In the first minute the tea lost 7 degrees to the thick wall and only 3 degrees to the thin one"] }] }] };
const IDEAS = { ideas: [
  { title: "Steam carries the heat away", words: "Most of the heat goes out at the open top.", notes: ["n2"], questions: ["Is it the same in moving air?"],
    links: [{ to: "Water that dries takes heat", why: "Both lose heat because water turns into steam." }] },
  { title: "A lid beats a thick wall", words: "A lid helps more than a thick wall.", notes: ["n1", "n2"],
    links: [{ to: "Steam carries the heat away", why: "The lid keeps the steam in, and the steam takes most of the heat." }] }] };

/** Two papers in a folder, for the picture of a project. */
const PROJECT = { said: "A lid always beats a thick wall. Both papers tested tea.",
  reply: "Your first point holds only in still air, see n1. In wind the two are level. The second paper used coffee, see n2.",
  notes: { notes: [
    { kind: "said", heading: "A lid always beats a thick wall.", verdict: "partly", points: [
      { text: "In still air both papers put the lid far ahead.", quotes: [
        { text: "The lid alone slowed the cooling by 46 percent, the thick wall alone by 14 percent", paper: "papers/example-2025" },
        { text: "In still air the lid slowed the cooling by 44 percent and the thick wall by 12 percent", paper: "papers/sample-2026" }] },
      { text: "In wind Sample 2026 found them almost equal.", quotes: [
        { text: "In wind the thick wall slowed it by 31 percent and the lid by 29 percent", paper: "papers/sample-2026" }] }] },
    { kind: "said", heading: "Both papers tested tea.", verdict: "wrong", points: [
      { text: "Sample 2026 tested coffee and says so.", quotes: [{ text: "We did not test tea, which has less oil on its surface than coffee", paper: "papers/sample-2026" }] }] }] },
  answer: { comment: "c1", paper: "papers/sample-2026", verdict: "partly", points: [
    { text: "The wall counts more in wind. But the lid still slowed the cooling by 29 percent.", quotes: [
      { text: "In wind the thick wall slowed it by 31 percent and the lid by 29 percent", paper: "papers/sample-2026" }] }] } };

const page = await browser(home);
let server, helper;
try {
  // The papers, printed by the browser
  const folder = join(home, "Warm drinks outdoors");
  mkdirSync(folder);
  const print = async (source, name) => {
    await page.go(`file://${join(ROOT, "tools/film", source)}`);
    await sleep(500);
    const file = join(folder, name);
    writeFileSync(file, Buffer.from((await page.send("Page.printToPDF", { preferCSSPageSize: true, printBackground: true })).data, "base64"));
    return file;
  };
  const file = await print("paper.html", "Example 2025.pdf");
  run(["engine", "use", "chat"]);

  // What the reader understood earlier, so that the map has something to link to
  const topic = run(["topic", "Why sweat cools us", "--no-window"]);
  run(["say", topic], "Sweat takes heat with it when it dries. Wind makes it dry faster.");
  run(["add", topic], { notes: [
    { kind: "said", heading: "Sweat takes heat with it when it dries.", verdict: "correct", points: [{ text: "Yes. Turning water into steam needs a lot of heat.", outside: true }] },
    { kind: "said", heading: "Wind makes it dry faster.", verdict: "correct", points: [{ text: "Yes. It carries the damp air away.", outside: true }] }] });
  run(["propose", topic], { ideas: [
    { title: "Water that dries takes heat", words: "Sweat takes heat with it when it dries.", notes: ["n1"] },
    { title: "Wind makes water dry faster", words: "Wind makes it dry faster.", notes: ["n2"], links: [{ to: "Water that dries takes heat", why: "Faster drying takes more heat each minute." }] }] });
  const paper = run(["open", file, "--no-window"]);

  server = spawn(PROGRAM, ["--library", library, "serve"], { env, stdio: ["ignore", "pipe", "inherit"] });
  const start = await new Promise(r => server.stdout.once("data", d => r(String(d).trim())));
  const base = new URL(start).origin;
  await page.size(WIDE, HIGH, SCALE);
  await page.go(start);
  await sleep(1500);
  await page.go(`${base}/read/${topic}`);
  for (let left = 2; left > 0; left--) {
    await page.until("a proposal", `document.querySelectorAll(".proposal").length === ${left}`);
    await page.click(".proposal .main");
  }
  await page.until("the kept ideas", `document.querySelector("#proposals").hidden`);

  // The film. Every picture remembers its time and the line that stands below it.
  const shots = [], lines = [];
  let begin, runs = false;
  const now = () => (Date.now() - begin) / 1000 / SLOW;
  const wait = seconds => sleep(seconds * 1000 * SLOW);
  const line = text => lines.push(text);
  const film = async () => {
    while (runs) {
      const shot = { at: now(), line: lines.length - 1, file: join(home, `${String(shots.length).padStart(5, "0")}.png`) };
      writeFileSync(shot.file, await page.look().catch(() => readFileSync(shots.at(-1).file)));
      shots.push(shot);
    }
  };
  const pointer = (x, y) => page.js(`if (document.querySelector("#pointer")) return;
    document.documentElement.insertAdjacentHTML("beforeend", '<svg id="pointer" viewBox="0 0 20 28" style="position:fixed;left:0;top:0;width:24px;z-index:99999;pointer-events:none;transition:translate ${0.55 * SLOW}s cubic-bezier(.4,0,.2,1);translate:${x}px ${y}px;filter:drop-shadow(0 1px 2px #0006)"><path d="M2 2V21L7 16.5L10.5 25L14 23.5L10.5 15.5H17Z" fill="#111" stroke="#fff" stroke-width="1.6"/></svg>')`);
  const move = async selector => {
    await page.js(`const e = ${selector}; e.scrollIntoView({ block: "nearest" }); const r = e.getBoundingClientRect();
      document.querySelector("#pointer").style.translate = (r.left + Math.min(r.width * 0.6, 260)) + "px " + (r.top + r.height * 0.55) + "px"`);
    await wait(0.7);
  };
  const click = async selector => { await move(selector); await page.js(`(${selector}).click()`); };
  const still = async name => {
    await page.js(`document.querySelector("#pointer").style.display = "none"`);
    writeFileSync(join(out, `${name}.png`), await page.look());
    await page.js(`document.querySelector("#pointer").style.display = ""`);
  };
  const $ = selector => `document.querySelector(${JSON.stringify(selector)})`;

  await page.go(`${base}/read/${paper}`);
  await page.until("the paper", `document.querySelectorAll(".textLayer span").length > 20`);
  await page.send("Animation.enable");
  await page.send("Animation.setPlaybackRate", { playbackRate: 1 });
  await pointer(640, 420);
  await sleep(800);
  helper = spawn(PROGRAM, ["--library", library, "wait", paper, "--seconds", "300"], { env, stdio: "ignore" });
  await page.until("a helper that listens", `document.querySelector("#talk").innerText.includes("is ready")`);
  line("Open a paper and read it. You go first.");
  begin = Date.now();
  runs = true;
  const camera = film();
  await wait(2.4);
  await move($("#words"));
  line("Say or write what you took from it, in your own words.");
  await page.js(`document.querySelector("#words").focus()`);
  for (let i = 0; i < SAID.length; i += 2) {
    await page.js(`const w = document.querySelector("#words"); w.value = ${JSON.stringify(SAID)}.slice(0, ${i + 2}); w.dispatchEvent(new Event("input")); w.scrollTop = 1e6`);
    await wait(0.062);
  }
  await wait(0.4);
  await click($("#send"));
  await wait(1.2);
  run(["add", paper], NOTES);
  run(["reply", paper], "Your first point holds, see n1. The second is the other way round, see n2. The third is not in the paper, see n3.");
  line("Each point is checked against the paper itself.");
  await page.until("the notes", `document.querySelectorAll(".note").length === 4`);
  await wait(2);
  await click(`[...document.querySelectorAll("button")].find(b => b.innerText.startsWith("Show the 4"))`);
  await wait(0.8);
  await click(`[...document.querySelectorAll("#side-tabs button")].find(b => b.textContent === "Notes")`);
  await wait(0.8);
  await click($("#n1 .link"));
  line("Every statement leads to its sentence in the PDF.");
  await wait(2.4);
  await click($("#n2 .link"));
  await wait(2.6);
  await still("reading");
  await click($("#n3 .link"));
  line("You see what is not in the paper, and what you missed.");
  await wait(2);
  await click($("#n4 .link"));
  await wait(2.4);
  run(["propose", paper], IDEAS);
  line("Then you keep what you understood.");
  await page.until("the proposals", `document.querySelectorAll(".proposal").length === 2`);
  await wait(1.6);
  await click($(".proposal .main"));
  await page.until("one proposal", `document.querySelectorAll(".proposal").length === 1`);
  await wait(1);
  await click($(".proposal .main"));
  await page.until("no proposal", `document.querySelector("#proposals").hidden`);
  await wait(1);
  await click($(".home"));
  line("It becomes a part of your own map.");
  await sleep(700);
  await pointer(860, 690);
  await wait(4.2);
  await still("map");
  runs = false;
  await camera;

  // A folder with two papers
  helper.kill();
  await print("second.html", "Sample 2026.pdf");
  const project = run(["open", folder, "--no-window"]);
  run(["say", project], PROJECT.said);
  run(["wait", project, "--seconds", "1"]);
  run(["add", project], PROJECT.notes);
  run(["reply", project], PROJECT.reply);
  await page.go(`${base}/read/${project}`);
  await page.until("both papers", `document.querySelectorAll(".tab").length === 2 && document.querySelectorAll(".note").length === 2`);
  await page.js(`document.querySelectorAll("#n1 .link")[2].click()`);
  await page.until("the sentence of the second paper", `document.querySelector(".tab.on").innerText.startsWith("Sample") && document.querySelector(".marks .on")`);
  await sleep(1500);
  writeFileSync(join(out, "project.png"), await page.look());

  // Both papers side by side, with a link between two sentences, and a comment with the answer below it
  await page.click("#papers");
  await page.until("the column of papers", `document.querySelectorAll(".row").length === 2`);
  await page.js(`[...document.querySelectorAll(".row")].find(r => r.innerText.includes("Example 2025")).querySelector(".beside").click()`);
  await page.click("#papers");
  await page.click("#alone");
  await page.until("two papers", `document.querySelectorAll(".pane").length === 2 && [...document.querySelectorAll(".pane")].every(p => p.querySelectorAll(".textLayer span").length > 20)`);
  await page.js(`document.querySelectorAll(".pane .scroller").forEach(s => { s.scrollTop = 0; })`);
  await sleep(1500);
  await page.js(`
    const { change } = await import("/web/remarks/state.js");
    const passage = async (paper, words) => {
      const span = [...document.querySelectorAll(".textLayer span")].find(s => !s.children.length && s.textContent.includes(words)), page = span.closest(".page"), a = span.getBoundingClientRect(), b = page.getBoundingClientRect();
      const { sentence } = await change("sentence", { paper, page: Number(page.dataset.pageNumber), x: (a.left + a.width / 2 - b.left) / b.width, y: (a.top + a.height / 2 - b.top) / b.height });
      return { paper, page: sentence.page, rects: sentence.rects, text: sentence.text };
    };
    const lid = await passage("papers/example-2025", "by 46 percent"), still = await passage("papers/sample-2026", "by 44 percent"), wind = await passage("papers/sample-2026", "by 31 percent");
    await change("bridge", { from: lid, to: still });
    await change("comment", { about: wind, words: "In wind only the wall counts. The lid does nothing." })`);
  run(["answer", project], PROJECT.answer);
  await page.until("the line and the comment", `document.querySelectorAll("#bridges path").length === 1 && document.querySelector(".pane .remark .answer")`);
  await sleep(2500);
  writeFileSync(join(out, "together.png"), await page.look());
  if (page.errors.length) throw new Error(page.errors.join("\n"));

  // The lines below the window, as pictures
  await page.size(WIDE, LINE, SCALE);
  for (const [i, text] of lines.entries()) {
    await page.go(`data:text/html,${encodeURIComponent(`<meta charset="utf-8"><body style="margin:0;height:${LINE}px;background:#10202b;color:#f4f8f9;display:grid;place-items:center;font:500 27px Avenir Next,system-ui,sans-serif">${text}`)}`);
    await sleep(250);
    writeFileSync(join(home, `line${i}.png`), await page.look());
  }

  // The same time for every picture, then the two files: one that shows itself on the page, and one with every detail
  const end = shots.at(-1).at, above = [], below = [];
  for (let i = 0, k = 0; i / RATE < end; i++) {
    while (k + 1 < shots.length && shots[k + 1].at <= i / RATE) k++;
    above.push(shots[k].file);
    below.push(join(home, `line${shots[k].line}.png`));
  }
  const list = (name, files) => {
    writeFileSync(join(home, name), files.map(f => `file '${f}'\nduration ${1 / RATE}`).join("\n"));
    return ["-f", "concat", "-safe", "0", "-i", join(home, name)];
  };
  tool("ffmpeg", ["-y", "-loglevel", "error", ...list("above", above), ...list("below", below), "-filter_complex", "[0][1]vstack", "-r", String(RATE),
    "-c:v", "libx264", "-crf", "20", "-preset", "slow", "-pix_fmt", "yuv420p", "-movflags", "+faststart", join(out, "film.mp4")]);
  console.log(tool("python", [join(ROOT, "tools/film/moving.py"), join(out, "film.mp4"), join(out, "film.webp")]));
  console.log(`${shots.length} pictures were taken for ${end.toFixed(1)} s, ${(shots.length / end).toFixed(0)} for each second`);
} finally {
  await page.close();
  helper?.kill();
  server?.kill();
  rmSync(home, { recursive: true, force: true, maxRetries: 5 });
}
process.exit();
