// Makes the pictures for the Chrome Web Store (docs/store) and for the README: node tools/store.mjs
// Builds nothing: run cargo build first. The popup and the program are real. The paper is invented, and the page around the
// popup is drawn.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { sleep } from "./chrome.mjs";
import { browsers, start } from "./extended.mjs";

const ROOT = resolve(import.meta.dirname, ".."), PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
const out = join(ROOT, "docs/store"), home = mkdtempSync(join(tmpdir(), "paperthread-extension-")), profile = join(home, "chrome");
const env = { ...process.env, HOME: home, CFFIXED_USER_HOME: home, PAPERTHREAD_LIBRARY: join(home, "knowledge"), PAPERTHREAD_WINDOW: "hidden" };
const tool = (name, words) => { const done = spawnSync(name, words, { env, encoding: "utf8" }); if (done.status) throw new Error(`${name} ${words[0]}: ${done.stderr}`); return done.stdout; };
const PROJECTS = { "Tea and heat": 6, "Cups and lids": 4, "Steam": 3, "Things that cool down": 9, "Reading club": 5 };

tool(PROGRAM, ["connect", profile]);
const browser = await start(browsers()[0][1][0], { profile, env, scale: 2 });
try {
  const tab = await browser.tab(`file://${join(ROOT, "tools/film/paper.html")}`);
  const paper = Buffer.from((await tab.send("Page.printToPDF", { preferCSSPageSize: true, printBackground: true })).data, "base64");
  for (const [title, count] of Object.entries(PROJECTS)) {
    mkdirSync(join(home, title));
    for (let i = 1; i <= count; i++) writeFileSync(join(home, title, `${title} ${i}.pdf`), Buffer.concat([paper, Buffer.from(`\n% ${title} ${i}\n`)]));
    tool(PROGRAM, ["open", join(home, title), "--no-window"]);
  }
  const server = createServer((_, answer) => { answer.setHeader("content-type", "application/pdf"); answer.end(paper); });
  await new Promise(r => server.listen(0, "127.0.0.1", r));
  server.unref();
  await tab.goTo(`http://127.0.0.1:${server.address().port}/warm-tea.pdf`);
  await sleep(1500);

  const shown = async popup => {
    await sleep(600);
    return `data:image/png;base64,${(await popup.look()).toString("base64")}`;
  };
  const popup = await browser.press(tab);
  await popup.until("the question", `!document.getElementById("choose").hidden`);
  await popup.js(`document.activeElement.blur(); [...document.querySelectorAll("#projects label")].find(l => l.innerText.includes("Tea and heat")).click(); document.activeElement.blur(); document.getElementById("projects").scrollTop = 0`);
  const question = await shown(popup);
  await popup.click("#import");
  await popup.until("the end", `document.getElementById("say").innerText.includes("It is in")`);
  const end = await shown(popup);

  // the first page of the paper as the tab shows it
  const sheet = join(home, "sheet.png");
  tool(PROGRAM, ["open", join(home, "Tea and heat", "Tea and heat 1.pdf"), "--no-window"]);
  spawnSync("pdftoppm", ["-png", "-r", "150", "-singlefile", join(home, "Tea and heat", "Tea and heat 1.pdf"), sheet.slice(0, -4)]);
  const data = file => `data:image/png;base64,${readFileSync(file).toString("base64")}`;
  const icon = data(join(ROOT, "extension/icons/128.png"));
  const STYLE = `* { box-sizing: border-box } body { margin: 0; width: 1280px; height: 800px; overflow: hidden; position: relative; background: #3b464d; font: 400 17px/1.45 "Avenir Next", sans-serif; color: #14232b }
    header { height: 60px; background: #e4eaed; display: flex; align-items: center; gap: 14px; padding: 0 20px } header p { flex: 1; margin: 0; background: #fff; border-radius: 18px; padding: 6px 18px; color: #4c5f69 }
    header img { width: 38px; margin: -5px; padding: 0 } header span { padding: 5px; border-radius: 9px; background: #c9d6dd; display: flex } .sheet { position: absolute; top: 84px; left: 150px; width: 700px; box-shadow: 0 2px 14px #0007 }
    .popup { position: absolute; top: 66px; right: 14px; width: 418px; border-radius: 10px; box-shadow: 0 12px 40px #000a; outline: 1px solid #0003 }`;
  const page = await browser.tab();
  const draw = async (name, html, width = 1280, height = 800, scale = 1) => {
    writeFileSync(join(home, "page.html"), `<!doctype html><meta charset="utf-8">${html}`);
    await page.goTo(`file://${join(home, "page.html")}`);
    await page.size(width, height, scale);
    await sleep(500);
    writeFileSync(join(out, `${name}.png`), await page.look());
  };
  const scene = popup => `<style>${STYLE}</style><header><p>kitchen-physics.example/warm-tea.pdf</p><span><img src="${icon}"></span></header><img class="sheet" src="${data(sheet)}"><img class="popup" src="${popup}">`;
  mkdirSync(out, { recursive: true });
  await draw("1", scene(question));
  await draw("2", scene(end));
  writeFileSync(join(home, "project.png"), readFileSync(join(ROOT, "docs/pictures/project.png")));
  await draw("3", `<style>body { margin: 0 } img { width: 1280px; height: 800px; display: block }</style><img src="${data(join(home, "project.png"))}">`);
  await draw("tile", `<style>body { margin: 0; width: 440px; height: 280px; background: #f6f9fa; font: 500 21px/1.4 "Avenir Next", sans-serif; color: #14232b; display: grid; align-content: center; justify-items: center; gap: 12px; text-align: center } img { width: 128px } b { font-size: 30px; font-weight: 600 } p { margin: 0 }</style><img src="${icon}"><p><b>Import to Paperthread</b><br>Your PDF, in the right project</p>`, 440, 280);
  await draw("../pictures/extension", scene(question), 1280, 800, 1.5);
  console.log("The pictures are in docs/store and docs/pictures/extension.png. Look at them.");
} finally {
  await browser.end();
  rmSync(home, { recursive: true, force: true, maxRetries: 5 });
}
