// Chrome or Brave without a window and with the extension in it, for its checks and for the pictures of the store.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { pageOf, sleep } from "./chrome.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const BROWSERS = process.platform === "darwin" ? {
  Chrome: ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "Library/Application Support/Google/Chrome"],
  Brave: ["/Applications/Brave Browser.app/Contents/MacOS/Brave Browser", "Library/Application Support/BraveSoftware/Brave-Browser"],
} : { Chrome: ["/usr/bin/google-chrome", ".config/google-chrome"], Brave: ["/usr/bin/brave-browser", ".config/BraveSoftware/Brave-Browser"] };

/** The browsers of this computer: [name, [program, the folder below the home folder where it keeps its things]]. */
export const browsers = () => Object.entries(BROWSERS).filter(([, [program]]) => existsSync(program));

/**
 * Starts a browser with the extension, through a pipe: only so does it load one for a test. `env` has a home folder of its own.
 * Without a `profile` it takes the usual folder below that home. `extension` is the folder to load.
 */
export async function start(program, { profile, env, pictures, scale = 1, extension = join(ROOT, "extension") }) {
  // Without the mock the system asks the person at the computer for a keychain, because this home folder has none.
  const browser = spawn(program, ["--headless=new", "--use-mock-keychain", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", ...(profile ? [`--user-data-dir=${profile}`] : []),
    "--no-first-run", `--screen-info={${1600 * scale}x${1000 * scale}}`, "--window-size=1280,800", `--force-device-scale-factor=${scale}`, "about:blank"], { env, stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
  const [, , , to, from] = browser.stdio, open = new Map(), errors = [];
  let next = 0, rest = Buffer.alloc(0);
  from.on("data", data => {
    rest = Buffer.concat([rest, data]);
    for (let end; (end = rest.indexOf(0)) >= 0; rest = rest.subarray(end + 1)) {
      const m = JSON.parse(rest.subarray(0, end));
      if (m.id) { const [good, bad] = open.get(m.id); open.delete(m.id); m.error ? bad(new Error(m.error.message)) : good(m.result); }
      if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    }
  });
  const sender = sessionId => (method, params = {}) => new Promise((good, bad) => { open.set(++next, [good, bad]); to.write(`${JSON.stringify({ id: next, method, params, sessionId })}\0`); });
  const send = sender(), ALL = [{}];
  await sleep(3000);
  const { id } = await send("Extensions.loadUnpacked", { path: extension });
  const attach = async targetId => {
    const page = pageOf(sender((await send("Target.attachToTarget", { targetId, flatten: true })).sessionId), errors, pictures);
    await page.send("Runtime.enable");
    return page;
  };
  const targets = async filter => (await send("Target.getTargets", { filter })).targetInfos;
  return {
    id, errors,
    /** A new tab. */
    async tab(url) {
      const { targetId } = await send("Target.createTarget", { url: "about:blank" }), page = await attach(targetId);
      await page.send("Page.enable");
      page.goTo = async address => { await page.go(address); await page.until(address, `location.href === ${JSON.stringify(address)} && document.readyState === "complete"`); await sleep(300); };
      if (url) await page.goTo(url);
      return Object.assign(page, { targetId });
    },
    /** Presses the button of the extension in the tab that is in front, and gives the popup. */
    async press(tab) {
      await send("Target.activateTarget", { targetId: tab.targetId });
      const { url } = (await targets(ALL)).find(t => t.targetId === tab.targetId), before = new Set((await targets(ALL)).map(t => t.targetId));
      const own = (await targets([{ type: "tab" }])).filter(t => t.url === url).at(-1) ?? (await targets([{ type: "tab" }])).at(-1);
      await send("Extensions.triggerAction", { id, targetId: own.targetId });
      for (let i = 0; i < 100; i++) {
        const popup = (await targets(ALL)).find(t => t.url === `chrome-extension://${id}/popup.html` && !before.has(t.targetId));
        if (popup) return Object.assign(await attach(popup.targetId), { closed: async () => !(await targets(ALL)).some(t => t.targetId === popup.targetId) });
        await sleep(100);
      }
      throw new Error("the button opened nothing");
    },
    badge: async () => {
      const worker = (await targets(ALL)).find(t => t.type === "service_worker" && t.url.includes(id));
      if (!worker) return null;
      return (await attach(worker.targetId)).js(`const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true }); return chrome.action.getBadgeText({ tabId: tab.id })`);
    },
    async end() { await send("Browser.close").catch(() => {}); browser.kill(); await sleep(500); },
  };
}
