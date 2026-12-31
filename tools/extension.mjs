// Tries the extension in every one of its browsers that this computer has, without a window: pages of papers with and
// without a login, a tab that shows a PDF, a page with nothing, and a program that is not there.
// Usage: node tools/extension.mjs [folder for pictures]        PAPERTHREAD=/path/to/the/program to try a packed one
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { sleep } from "./chrome.mjs";
import { browsers, start } from "./extended.mjs";
import { pdf } from "./sample.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
// A packed app brings its own copy, and that is the one that its reader gives to the browser.
const PACKED = join(dirname(PROGRAM), "../Resources/extension"), extension = existsSync(PACKED) ? PACKED : join(ROOT, "extension");
const pictures = process.argv[2] && resolve(process.argv[2]);

let passed = 0;
function check(what, good) {
  if (!good) throw new Error(`wrong: ${what}`);
  passed++;
  console.log(`  ok  ${what}`);
}

// ---- a site with papers

const PAPER = words => Buffer.from(pdf([[[70, 760, words], [70, 720, "We measured the flow in narrow tubes of glass."]]]), "latin1");
const BIG = Buffer.concat([PAPER("A long paper with many pictures"), Buffer.alloc(14_000_000, "%\n")]);        // three pieces
const html = (title, head = "", body = "") => `<!doctype html><title>${title}</title><meta http-equiv="Content-Security-Policy" content="connect-src 'none'">${head}<h1>${title}</h1>${body}`;
const meta = (title, address) => `<meta name="citation_title" content="${title}"><meta name="citation_pdf_url" content="${address}">`;

function site(other = "") {
  const server = createServer((request, answer) => {
    const { pathname } = new URL(request.url, "http://x"), known = /reader=yes/.test(request.headers.cookie ?? "");
    const page = text => { answer.setHeader("content-type", "text/html; charset=utf-8"); answer.end(text); };
    const file = data => { answer.setHeader("content-type", "application/pdf"); answer.end(data); };
    if (pathname === "/login") answer.setHeader("set-cookie", "reader=yes; Path=/; HttpOnly");
    const pages = {
      "/login": () => page(html("Welcome")),
      "/tubes": () => page(html("Journal of Flow", meta("Flow in long and very narrow glass tubes", "/files/tubes.pdf"))),
      "/files/tubes.pdf": () => known ? file(PAPER("Flow in long and very narrow glass tubes")) : page(html("Please log in")),
      "/files/long.pdf": () => file(BIG),
      "/two": () => page(html("Two papers", "", `<a href="/files/long.pdf">Full text</a> <a href="/files/tubes.pdf#page=2">Supplement</a> <a href="/tubes">Page</a>`)),
      "/nothing": () => page(html("A page about gardens")),
      "/elsewhere": () => page(html("Kept elsewhere", meta("Pressure in trees that branch many times", `${other}/files/long.pdf`))),
      "/frame": () => page(html("Reader", "", `<iframe src="/files/long.pdf"></iframe>`)),
    };
    if (pages[pathname]) return pages[pathname]();
    answer.statusCode = 404;
    answer.end();
  });
  return new Promise(r => server.listen(0, "127.0.0.1", () => { server.unref(); r(`http://127.0.0.1:${server.address().port}`); }));
}

// ---- what a reader does

const SAID = `(document.querySelector("#say:not([hidden])")?.innerText ?? "")`;

async function tryIt(name, [program, folder]) {
  console.log(`${name}, with ${extension}`);
  const home = mkdtempSync(join(tmpdir(), "paperthread-extension-")), library = join(home, "knowledge");
  const env = { ...process.env, HOME: home, CFFIXED_USER_HOME: home, XDG_CACHE_HOME: join(home, "cache"), PAPERTHREAD_LIBRARY: library, PAPERTHREAD_WEB: join(ROOT, "web"), PAPERTHREAD_WINDOW: "hidden" };
  const run = (args, input = "") => {
    const done = spawnSync(PROGRAM, args, { env, input, encoding: "utf8" });
    if (done.status !== 0) throw new Error(`${args.join(" ")}: ${done.stderr}`);
    return done.stdout.trim();
  };
  const windows = () => spawnSync("pgrep", ["-f", `paperthread .*${library}$`], { encoding: "utf8" }).stdout.trim().split("\n").filter(Boolean).map(Number);
  const address = await site(await site());
  // Chrome takes its own folder from the system and not from HOME; one that is named for it holds the file of the program too
  const profile = name === "Chrome" ? join(home, "chrome") : null;
  mkdirSync(join(home, folder), { recursive: true });
  const browser = await start(program, { profile, env, pictures, extension });
  try {
    const tab = await browser.tab(`${address}/tubes`);

    let popup = await browser.press(tab);
    await popup.until("a word about the missing program", `${SAID}.includes("was not found")`);
    await popup.picture(`${name}-absent`);
    check("it says that Paperthread is not on this computer", (await popup.js(`return ${SAID}`)).includes("Open Paperthread once"));

    run(profile ? ["connect", profile] : ["connect"]);
    popup = await browser.press(tab);
    await popup.until("the question", `!document.getElementById("choose").hidden`);
    check("the paper has the title of its page", await popup.js(`return document.getElementById("name").value`) === "Flow in long and very narrow glass tubes");
    check("without a project it asks for the name of a new one", await popup.js(`return !document.getElementById("title").hidden && document.querySelector("[value=project]").disabled`));
    await popup.click("#import");
    check("a project without a name is refused", (await popup.js(`return document.getElementById("problem").innerText`)).includes("name"));
    await popup.js(`document.getElementById("title").value = "Narrow tubes"`);
    await popup.click("#import");
    await popup.until("the word about the login", `${SAID}.includes("log in")`);
    await popup.picture(`${name}-login`);
    check("a login page is not taken for the paper", run(["list"]) === "" || !run(["list"]).includes("papers/"));

    await tab.goTo(`${address}/login`);
    await tab.goTo(`${address}/tubes`);
    popup = await browser.press(tab);
    await popup.until("the question again", `!document.getElementById("choose").hidden`);
    await popup.picture(`${name}-new`);
    await popup.js(`document.getElementById("title").value = "Narrow tubes"`);
    await popup.click("#import");
    await popup.until("the first paper", `${SAID}.includes("It is in Narrow tubes")`);
    await popup.picture(`${name}-done`);
    check("the paper behind the login is in the new project", run(["papers", "projects/narrow-tubes"]).includes("Flow in long and very narrow glass tubes"));
    check("the button shows that it is done", await browser.badge() === "✓");
    if (!process.env.PAPERTHREAD) {                      // a packed program would show its window
      await popup.js(`[...document.querySelectorAll("#say button")].find(b => b.innerText === "Open in Paperthread").click()`);
      for (let i = 0; i < 150 && !await popup.closed(); i++) await sleep(100);
      check("the popup closes when Paperthread is open", await popup.closed());
      await sleep(3000);
      check("the window of Paperthread stays when the talk with the browser is over", windows().length === 1);
      windows().forEach(pid => process.kill(pid));
    }

    for (const title of ["Trees", "Pumps", "Valves", "Rivers", "Rooms of glass", "Pipes"]) {
      mkdirSync(join(home, title));
      writeFileSync(join(home, title, `${title} 2001.pdf`), PAPER(`About ${title}`));
      run(["open", join(home, title), "--no-window"]);
    }
    const pages = spawn(PROGRAM, ["serve"], { env, stdio: ["ignore", "pipe", "inherit"] });
    try {
      const own = new URL(await new Promise(r => pages.stdout.once("data", d => r(String(d).trim()))));
      const reading = await browser.tab();
      await reading.go(own.href);
      await reading.until("the map", `location.pathname === "/"`);
      await reading.go(`${own.origin}/read/projects/narrow-tubes`);
      await reading.until("the open project", `document.querySelector(".pdfViewer .page")`);

      await tab.goTo(`${address}/files/long.pdf`);
      popup = await browser.press(tab);
      await popup.until("the question for a tab with a PDF", `!document.getElementById("choose").hidden`);
      check("the last project is chosen already", await popup.js(`return document.querySelector("#projects :checked").closest("label").innerText.includes("Narrow tubes")`));
      check("the title of a PDF is read from the PDF, so its name is empty", await popup.js(`return document.getElementById("name").value`) === "");
      await popup.js(`const s = document.getElementById("seek"); s.value = "gla"; s.dispatchEvent(new Event("input"))`);
      check("words find a project", await popup.js(`return document.querySelectorAll("#projects label").length`) === 1);
      await popup.js(`const s = document.getElementById("seek"); s.value = ""; s.dispatchEvent(new Event("input"))`);
      await popup.picture(`${name}-have`);
      await popup.js(`document.getElementById("name").value = "A long paper"`);
      await popup.click("#import");
      await popup.js(`window.close()`);                   // the reader goes on reading
      await reading.until("the new paper in the open project", `document.body.innerText.includes("A long paper")`);
      check("a big PDF arrives in pieces after the popup is closed, and the open project shows it", true);
      popup = await browser.press(tab);
      await popup.until("how it ended", `${SAID}.includes("It is in Narrow tubes")`);
      check("the next look says how it ended", true);
      popup = await browser.press(tab);
      await popup.until("the question for the next one", `!document.getElementById("choose").hidden`);
      check("and the one after that asks again", true);
    } finally { pages.kill(); }

    await tab.goTo(`${address}/two`);
    popup = await browser.press(tab);
    await popup.until("two PDFs", `document.querySelectorAll("#which option").length === 2 && !document.getElementById("which-line").hidden`);
    check("a page with two PDFs lets the reader choose", (await popup.js(`return document.getElementById("which").innerText`)).includes("Full text (long.pdf)"));
    await sleep(500);
    const [page, room] = await popup.js(`return [document.documentElement.scrollHeight, innerHeight]`);
    check(`the question fits into the popup (${page} in ${room})`, page <= room);
    await popup.picture(`${name}-two`);

    await tab.goTo(`${address}/frame`);
    popup = await browser.press(tab);
    await popup.until("the PDF in a frame", `document.getElementById("which").value.endsWith("/files/long.pdf")`);
    check("a PDF inside a page is found", true);

    await tab.goTo(`${address}/elsewhere`);
    popup = await browser.press(tab);
    await popup.until("the question", `!document.getElementById("choose").hidden`);
    await popup.click("#import");
    await popup.until("the way to the other site", `${SAID}.includes("another site")`);
    await popup.picture(`${name}-elsewhere`);
    await popup.js(`[...document.querySelectorAll("#say button")].find(b => b.innerText === "Open the PDF").click()`);
    for (let i = 0; i < 50 && !(await tab.js(`return location.href`).catch(() => "")).endsWith("long.pdf"); i++) await sleep(100);
    check("its button opens the PDF in the tab", (await tab.js(`return location.href`)).endsWith("/files/long.pdf"));
    await sleep(500);
    popup = await browser.press(tab);
    await popup.until("the question there", `!document.getElementById("choose").hidden`);
    await popup.click("#import");
    await popup.until("the known paper", `${SAID}.includes("in your library already")`);
    check("there it comes in, and a paper that the library has is not taken twice", run(["list"]).split("\n").filter(l => l.includes("A long paper")).length === 1);

    await tab.goTo(`${address}/nothing`);
    popup = await browser.press(tab);
    await popup.until("nothing to import", `${SAID}.includes("No PDF on this page")`);
    await popup.picture(`${name}-nothing`);
    check("a page without a PDF says so", true);
    // macOS stops a library that was unpacked by a program that a browser has started, and asks the reader about it
    const unpacked = readdirSync(home, { recursive: true }).filter(f => /pdfium/.test(f) && !f.startsWith("chrome/"));
    check(`nothing that has to be loaded was unpacked ${unpacked.join(" ")}`, unpacked.length === 0);
    check(`no error in the extension ${browser.errors.join("; ")}`, browser.errors.length === 0);
  } finally {
    await browser.end();
    windows().forEach(pid => process.kill(pid));
    rmSync(home, { recursive: true, force: true, maxRetries: 5 });
  }
}

try {
  const here = browsers();
  if (!here.length) console.log("neither Chrome nor Brave is on this computer: nothing was tried");
  for (const [name, places] of here) await tryIt(name, places);
  console.log(`${passed} checks passed`);
} catch (problem) {
  console.error(`FAILED ${problem.stack}`);
  process.exitCode = 1;
}
