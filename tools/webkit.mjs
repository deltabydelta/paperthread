// Tests in WebKit what Chrome cannot show: node tools/webkit.mjs [folder for pictures]
// The Mac app draws its pages with WebKit. It forgets things that Chrome keeps, for example a file input that nothing holds
// while the person still looks for the file. Needs a Mac with a screen and its command line tools. Run cargo build first.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pdf } from "./sample.mjs";
import { ENDS } from "./trial.mjs";
import { viewer } from "./viewer.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
const THINKING = 5;                  // seconds until the person has found the file
const home = mkdtempSync(join(tmpdir(), "paperthread-webkit-"));
const library = join(home, "knowledge");
const nowhere = "http://127.0.0.1:9";   // no register and no local model is asked
const env = { ...process.env, PAPERTHREAD_REGISTERS: nowhere, OLLAMA_HOST: nowhere, HOME: home, XDG_CACHE_HOME: join(home, "cache"), PAPERTHREAD_WEB: process.env.PAPERTHREAD_WEB ?? join(ROOT, "web") };

function run(...args) {
  const done = spawnSync(PROGRAM, ["--library", library, ...args], { env, encoding: "utf8" });
  if (done.status !== 0) throw new Error(`${args.join(" ")}: ${done.stderr}`);
  return done.stdout.trim();
}

const paper = (name, ...lines) => {
  const file = join(home, `${name}.pdf`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, pdf([lines.map((t, i) => [70, 760 - 18 * i, t])]), "latin1");
  return file;
};

const press = (...labels) => `for (const label of ${JSON.stringify(labels)}) {
  let found;
  for (let i = 0; !found && i < 200; i++) {
    found = [...document.querySelectorAll("button")].find(b => b.textContent.trim() === label && b.offsetWidth);
    if (!found) await new Promise(r => setTimeout(r, 50));
  }
  if (!found) throw new Error("no button " + label);
  found.click();
}`;

const NO_FILE = "/";
/** What a script needs that marks, types and draws. */
const HANDS = `const hand = wish => webkit.messageHandlers.hand.postMessage(wish), wait = ms => new Promise(r => setTimeout(r, ms));
  const until = async test => { for (let i = 0; i < 300; i++) { const found = test(); if (found) return found; await wait(50); } throw new Error("waited in vain for " + test); };
  const span = (words, n = 0) => [...document.querySelectorAll(".pane")[n]?.querySelectorAll(".textLayer span") ?? []].find(s => s.textContent.includes(words) && !s.children.length);
  const place = (words, n) => { const b = span(words, n).getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom]; };
  const mark = async words => {
    const [x0, y0, x1, y1] = (${ENDS})(words);
    hand({ mouse: "down", x: x0, y: y0 });
    for (const k of [0.3, 0.6, 1]) { await wait(30); hand({ mouse: "move", x: x0 + k * (x1 - x0), y: y0 + k * (y1 - y0) }); }
    await wait(30); hand({ mouse: "up", x: x1, y: y1 });
    await until(() => document.querySelector(".marking i"));
  };`;

const webkit = viewer();
const server = spawn(PROGRAM, ["--library", library, "serve"], { env, stdio: ["ignore", "pipe", "inherit"] });
const start = new URL(await new Promise(r => server.stdout.once("data", d => r(String(d).trim()))));
const at = page => { const url = new URL(start); url.pathname = page; return url.href; };

const pictures = process.argv[2] && resolve(process.argv[2]);
if (pictures) mkdirSync(pictures, { recursive: true });
let wrong = 0, count = 0;
function check(what, page, file, pressing, condition) {
  const keep = pictures ? { PICTURE: join(pictures, `webkit-${++count}.png`) } : {};
  const said = spawnSync(webkit, [at(page), file, String(THINKING), pressing, condition], { encoding: "utf8", env: { ...process.env, ...keep } }).stdout.trim();
  if (said !== "ok") wrong++;
  console.log(said === "ok" ? `  ok  ${what}` : `  WRONG  ${what}: ${said}`);
}

try {
  const open = run("open", paper("Citing 2021", "Flow was measured in glass tubes [1].", "References",
    "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."), "--no-window");
  check("a file that is chosen slowly on the start page opens", "/", paper("Slow 2022", "This paper was chosen after some seconds."),
    press("Open a file"), `location.pathname.startsWith("/read/papers/slow")`);
  check("a file that is chosen slowly lies beside the open paper", `/read/${open}`, paper("Beside 2023", "This one was put beside the other."),
    press("+ Add", "Choose a file"), `document.querySelector(".tabs")?.innerText.includes("Beside 2023")`);
  const folder = dirname(paper("Two papers/First 2020", "This is the first of two papers."));
  paper("Two papers/inside/Second 2021", "This is the second one, in a folder of its own.");
  check("a folder that is chosen slowly opens as a project", "/", folder, press("Open a folder"),
    `location.pathname === "/read/projects/two-papers" && document.querySelectorAll(".tab").length === 2`);
  const pulled = dirname(paper("Pulled papers/Third 2022", "This is the first of the papers that were dropped."));
  paper("Pulled papers/inside/Fourth 2023", "This is the other one of them.");
  check("a folder that is dropped opens as a project", "/", pulled, "drop",
    `location.pathname === "/read/projects/pulled-papers" && document.querySelectorAll(".tab").length === 2`);
  const lines = ["Pressure in a tree of tubes", "We measured the pressure in every tube.", "The thin tubes held most of it.", "Then the pump was set to a pulse.", "Nobody had measured this before."];
  const read = run("open", paper("Tree 2024", ...lines), "--no-window");
  check("Command+I opens a comment on the marked words, Command+Enter saves it, and it stands between the lines", `/read/${read}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held"));
    const [, before] = place("Then the pump was set");
    await mark("thin tubes held");
    hand({ key: "i", command: true });
    const box = await until(() => document.activeElement.matches(".remark textarea") && document.activeElement);
    box.value = "So the thin ones decide."; box.dispatchEvent(new Event("input", { bubbles: true }));
    hand({ key: "\\r", command: true });
    await until(() => document.querySelector(".remark-words") && !document.querySelector(".remark[data-writing]") && document.querySelector(".composed"));
    await wait(600);
    const [, after] = place("Then the pump was set"), gap = document.querySelector(".remark").getBoundingClientRect(), c = document.querySelector(".composed"), b = c.getBoundingClientRect(), k = c.width / b.width;
    const ink = (x0, y0, x1, y1) => { const d = c.getContext("2d").getImageData((x0 - b.left) * k, (y0 - b.top) * k, (x1 - x0) * k, (y1 - y0) * k).data; let n = 0; for (let i = 0; i < d.length; i += 4) n += d[i] < 128; return n; };
    const line = span("Then the pump was set").getBoundingClientRect();
    window.good = after - before > gap.height && line.top > gap.bottom && ink(line.left, line.top, line.right, line.bottom) > 50 && ink(gap.left, gap.top, gap.right, gap.bottom) === 0;`, `window.good`);
  check("the pen writes on the page, and Command+Z takes the line back", `/read/${read}`, NO_FILE, `${HANDS}
    await until(() => span("Nobody had measured") && document.querySelector(".composed"));
    document.querySelector("#edit").click();
    const [x, , , y] = place("Nobody had measured");
    const draw = async down => { hand({ mouse: "down", x, y: y + down }); for (const d of [20, 60, 100, 140]) { await wait(30); hand({ mouse: "move", x: x + d, y: y + down }); } await wait(30); hand({ mouse: "up", x: x + 140, y: y + down }); };
    const lines = n => until(() => document.querySelectorAll(".ink path").length === n && !document.querySelector("#hand path"));
    await draw(2); await lines(1);
    await draw(40); await lines(2);
    hand({ key: "z", command: true });
    await lines(1);
    const line = document.querySelector(".ink path").getBoundingClientRect();
    window.good = Math.abs(line.top - y - 2) < 4 && !document.querySelector(".marking");`, `window.good`);
  check("the highlighter colors words, and words can be typed on the page", `/read/${read}`, NO_FILE, `${HANDS}
    await until(() => span("Nobody had measured") && document.querySelector(".composed"));
    document.querySelector("#edit").click();
    const take = name => document.querySelector('#edit-bar button[aria-label="' + name + '"]').click();
    take("Highlighter");
    const row = span("Nobody had measured").getBoundingClientRect(), y = (row.top + row.bottom) / 2;
    hand({ mouse: "down", x: row.left + 2, y }); for (const x of [row.left + 40, row.left + 90, row.right - 2]) { await wait(30); hand({ mouse: "move", x, y }); } await wait(30); hand({ mouse: "up", x: row.right - 2, y });
    await until(() => document.querySelector(".felts i") && !document.querySelector(".marking i"));
    const felt = document.querySelector(".felts i").getBoundingClientRect(), isOnWords = Math.abs(felt.left - row.left) < 5 && Math.abs(felt.right - row.right) < 8 && felt.top < y && felt.bottom > y;
    take("Text");
    const x = row.left + 40, down = row.bottom + 90;
    hand({ mouse: "down", x, y: down }); await wait(30); hand({ mouse: "up", x, y: down });
    await until(() => document.activeElement.matches(".typing textarea"));
    document.activeElement.value = "Ask the lab"; document.activeElement.dispatchEvent(new Event("input", { bubbles: true }));
    hand({ key: "\\r" });
    await until(() => document.querySelector(".typed") && !document.querySelector(".typing"));
    const typed = document.querySelector(".typed").getBoundingClientRect();
    window.good = isOnWords && Math.abs(typed.left - x) < 4 && typed.top < down && typed.bottom > down && typed.width > 40;`, `window.good`);
  const two = run("open", dirname(paper("Two trees/Alpha 2001", ...lines)), "--no-window").match(/projects\/\S+/)[0];
  run("open", paper("Beta 2002", ...lines.map(l => l + " So they say.")), "--no-window");
  check("the knob links two papers that stand side by side", `/read/${two}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held"));
    const { openBeside, putBeside, shownPaper } = await import("/web/references/state.js"), first = shownPaper();
    document.querySelector("#alone").click();
    await openBeside("papers/beta-2002");
    await until(() => span("So they say"));
    await putBeside(first);
    await until(() => document.querySelectorAll(".pane")[1]?.querySelector(".textLayer span"));
    await wait(600);
    await mark("thin tubes held");
    const knob = (await until(() => document.querySelector(".knob:not([hidden])"))).getBoundingClientRect(), [l, t, r, u] = place("Nobody had measured", 1);
    const from = [knob.left + knob.width / 2, knob.top + knob.height / 2], to = [l + 60, (t + u) / 2];
    hand({ mouse: "down", x: from[0], y: from[1] });
    for (const k of [0.2, 0.5, 0.8, 1]) { await wait(60); hand({ mouse: "move", x: from[0] + k * (to[0] - from[0]), y: from[1] + k * (to[1] - from[1]) }); }
    await wait(200); hand({ mouse: "up", x: to[0], y: to[1] });
    await until(() => document.querySelectorAll("#bridges path").length === 1);
    await wait(1200);
    window.good = true;`, `window.good`);
  check("a right click on a linked sentence can remove the link, and Command+Z brings it back", `/read/${two}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held") && document.querySelector(".marks .bridge"));
    await wait(600);
    const linked = document.querySelector(".marks .bridge").getBoundingClientRect();
    hand({ mouse: "right", x: linked.left + 0.4 * linked.width, y: linked.top + linked.height / 2 });
    (await until(() => [...document.querySelectorAll(".menu button")].find(b => b.textContent === "Remove this link"))).click();
    await until(() => !document.querySelector(".marks .bridge"));
    hand({ key: "z", command: true });
    await until(() => document.querySelector(".marks .bridge"));
    window.good = true;`, `window.good`);
  for (let i = 10; i < 70; i++) paper(`Sixty trees/Tree ${i}`, `This is tree ${i}.`, "It has narrow tubes.");
  const many = run("open", join(home, "Sixty trees"), "--no-window").match(/projects\/\S+/)[0];
  check("in a column of sixty papers a click leaves the list where the reader has scrolled it", `/read/${many}`, NO_FILE, `${HANDS}
    await until(() => document.querySelectorAll(".row").length === 60 && span("This is tree"));
    await wait(600);
    const column = document.querySelector("#shelf"), rows = [...document.querySelectorAll(".row")];
    for (const n of [40, 57, 24]) {
      column.scrollTop = rows[n].offsetTop - 300;
      await wait(200);
      const name = rows[n].querySelector(".name"), before = column.scrollTop, b = name.getBoundingClientRect(), x = b.left + 40, y = b.top + b.height / 2;
      hand({ mouse: "down", x, y }); await wait(40); hand({ mouse: "up", x, y });
      await until(() => rows[n].classList.contains("on") && span("This is tree " + name.title.slice(5) + "."));
      await wait(400);
      if (before < 200 || column.scrollTop !== before) throw new Error("the list went from " + before + " to " + column.scrollTop);
    }
    window.good = true;`, `window.good`);
  check("a drag marks the words that it covers, and Command+C copies them", `/read/${two}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held"));
    await wait(600);
    navigator.clipboard.writeText = async text => { window.copied = text; };       // the clipboard of the person is left alone
    await mark("pressure in every");
    hand({ key: "c", command: true });
    await until(() => window.copied);
    window.good = window.copied === "pressure in every" && getSelection().isCollapsed;`, `window.good`);
  check("Esc drops a marking under the hand, and lets marked words go", `/read/${two}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held"));
    await wait(600);
    const marked = () => !!document.querySelector(".marking i"), escape = async () => { hand({ key: "\\u001b" }); await until(() => !marked()); };
    const [x0, y0, x1, y1] = (${ENDS})("pressure in every");
    hand({ mouse: "down", x: x0, y: y0 }); await wait(30);
    hand({ mouse: "move", x: (x0 + x1) / 2, y: y0 }); await until(marked);
    await escape();
    hand({ mouse: "move", x: x1, y: y1 }); await wait(60); hand({ mouse: "up", x: x1, y: y1 }); await wait(400);
    const stays = !marked();
    await mark("pressure in every");
    await escape();
    window.good = stays;`, `window.good`);
  check("Command+L begins a link and Esc gives it up; the settings open with Command and the comma, take a new key, and Esc closes them", `/read/${two}`, NO_FILE, `${HANDS}
    await until(() => span("The thin tubes held"));
    await wait(600);
    const waits = () => /sentence/.test(document.querySelector("#says").textContent) && !document.querySelector("#notice").hidden;
    const settings = () => document.querySelector("dialog.settings[open]"), row = () => [...document.querySelectorAll(".key-row")].find(r => r.firstChild.textContent === "Link them to another sentence");
    await mark("pressure in every");
    hand({ key: "l", command: true }); await until(waits);
    hand({ key: "\u001b" }); await until(() => !waits());
    hand({ key: ",", command: true }); await until(settings);
    row().querySelector(".cap").click();
    hand({ key: "\u001b" }); await until(() => !document.querySelector(".cap.waits"));
    if (!settings()) throw new Error("the first Esc closed the settings too");
    row().querySelector(".cap").click();
    hand({ key: "u", command: true }); await until(() => row().querySelector(".cap").textContent === "⌘U");
    hand({ key: "\u001b" }); await until(() => !settings());
    await mark("pressure in every");
    hand({ key: "u", command: true }); await until(waits);
    window.good = true;`, `window.good`);
} finally {
  server.kill();
  await new Promise(r => setTimeout(r, 300));
  rmSync(home, { recursive: true, force: true, maxRetries: 5 });
}
if (wrong) process.exit(1);
