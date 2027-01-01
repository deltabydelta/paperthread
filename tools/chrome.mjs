// A Chrome without a window, for the tests of the pages and for the film. Needs Node 22 or later and Google Chrome (or
// CHROME=/path/to/a/chromium).
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { mayStartABrowser } from "./allowed.mjs";

const CHROME = process.env.CHROME ?? (process.platform === "darwin"
  ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : "google-chrome");
export const sleep = ms => new Promise(r => setTimeout(r, ms));

/** `home` is a folder for its profile. Pictures go into the folder `pictures`, or nowhere. */
export async function browser(home, pictures) {
  mayStartABrowser();
  const chrome = spawn(CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${join(home, "chrome")}`,
    "--no-first-run", "--window-size=1440,900", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  const url = await new Promise((good, bad) => {
    let said = "";
    chrome.stderr.on("data", d => { said += d; const m = said.match(/ws:\/\/\S+/); if (m) good(m[0]); });
    chrome.on("exit", () => bad(new Error(`Chrome ended: ${said}`)));
  });
  const socket = new WebSocket(url);
  await new Promise(r => socket.addEventListener("open", r));
  let next = 0, session;
  const open = new Map(), errors = [];
  socket.addEventListener("message", ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) { const [good, bad] = open.get(m.id); open.delete(m.id); return m.error ? bad(new Error(m.error.message)) : good(m.result); }
    if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    if (m.method === "Log.entryAdded" && m.params.entry.level === "error") errors.push(`${m.params.entry.text} ${m.params.entry.url ?? ""}`);
  });
  const send = (method, params = {}) => new Promise((good, bad) => {
    open.set(++next, [good, bad]);
    socket.send(JSON.stringify({ id: next, method, params, sessionId: session }));
  });
  await sleep(4000);                            // in its first seconds Chrome cancels requests of a page, about one start in four
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  ({ sessionId: session } = await send("Target.attachToTarget", { targetId, flatten: true }));
  await send("Page.enable"); await send("Runtime.enable"); await send("Log.enable");
  const page = pageOf(send, errors, pictures);
  return Object.assign(page, { async close() { await send("Browser.close").catch(() => {}); chrome.kill(); } });
}

/** What a test does with a page. `send` gives an order to it. */
function pageOf(send, errors, pictures) {
  const page = {
    errors, send,
    async go(url) { await send("Page.navigate", { url }); },
    async js(code) {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression: `(async () => { ${code} })()`, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    },
    async until(what, code) {
      for (let i = 0; i < 300; i++) {           // half a minute: a busy computer is slow
        if (await page.js(`return ${code}`).catch(() => false)) return;
        await sleep(100);
      }
      await page.picture("failed");
      throw new Error(`did not happen: ${what}`);
    },
    click: selector => page.js(`document.querySelector(${JSON.stringify(selector)}).click()`),
    size: (width, height, scale = 1) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false }),
    look: async () => Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"),
    async picture(name) {
      if (!pictures) return;
      mkdirSync(pictures, { recursive: true });
      writeFileSync(join(pictures, `${name}.png`), await page.look());
    },
  };
  return page;
}
