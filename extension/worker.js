// Gets the PDF and hands it to the program Paperthread on this computer. It goes on when the popup is closed.
//
// The PDF is fetched in the page itself, so the login of the reader counts. It goes to no other place.
const PROGRAM = "io.github.deltabydelta.paperthread";
const PIECE = 6_000_000;                // bytes. The browser hands over at most 64 MB at a time

const jobs = new Map();                 // tab -> what the popup has to say about it: {state, ...}
const popups = new Set();               // the open ones, each with the tab that it asks about

const BADGE = { done: ["✓", "#0f7a58"], failed: ["!", "#bb2d22"] };

function tell(tab, job) {
  const [text, color] = BADGE[job.state] ?? ["…", "#1c5cc0"], open = [...popups].filter(p => p.tab === tab);
  chrome.action.setBadgeText({ tabId: tab, text }).catch(() => {});             // the tab can be gone
  chrome.action.setBadgeBackgroundColor({ tabId: tab, color }).catch(() => {});
  for (const popup of open) popup.port.postMessage(job);
  if (open.length && BADGE[job.state]) jobs.delete(tab);                        // the reader knows how it ended
  else jobs.set(tab, job);
}

/** A talk with the program. It answers one order after the other. */
function talk() {
  const port = chrome.runtime.connectNative(PROGRAM);
  let waiting = null, ended = null;
  port.onMessage.addListener(answer => { const { good, bad } = waiting; waiting = null; "problem" in answer ? bad(new Error(answer.problem)) : good(answer.ok); });
  port.onDisconnect.addListener(() => {
    const why = chrome.runtime.lastError?.message ?? "";
    ended = /not found|forbidden/i.test(why) ? Object.assign(new Error(why), { absent: true }) : new Error("Paperthread has stopped. Please try again.");
    waiting?.bad(ended);
  });
  return {
    ask: (ask, more = {}) => new Promise((good, bad) => {
      if (ended) return bad(ended);
      waiting = { good, bad };
      port.postMessage({ ask, ...more });
    }),
    end: () => port.disconnect(),
  };
}

// ---- in the page

/** Keeps the PDF in the page and says how long it is, or why it did not come. The copy that is shown is taken first. */
async function hold(address) {
  let why = "elsewhere";
  for (const cache of ["force-cache", "reload"]) {
    try {
      const answer = await fetch(address, { credentials: "include", cache }), file = await answer.blob();
      if (answer.ok && (await file.slice(0, 1024).text()).includes("%PDF")) { globalThis.paperthread = file; return { size: file.size }; }
      why = answer.ok ? "page" : "refused";
    } catch { /* another site, and it lets no other page read its files */ }
  }
  return { why };
}
const piece = (from, to) => new Promise(done => {
  const reader = new FileReader();
  reader.onload = () => done(reader.result.slice(reader.result.indexOf(",") + 1));
  reader.readAsDataURL(globalThis.paperthread.slice(from, to));
});
const forget = () => { delete globalThis.paperthread; };

const WHY = {
  refused: "The site did not give the PDF to this page.",
  page: "The site sent a web page in place of the PDF. You may have to log in there first.",
  elsewhere: "The PDF is on another site.",
};

async function bring({ tab, address, ...paper }) {
  const inPage = async (func, ...args) => {
    const [answer] = await chrome.scripting.executeScript({ target: { tabId: tab }, func, args }).catch(() => []);
    if (answer?.result === undefined || answer.result === null) throw new Error("The tab shows another page now. Press the button there again.");
    return answer.result;
  };
  const paperthread = talk();           // first, because it also keeps this worker awake
  try {
    tell(tab, { state: "getting" });
    await paperthread.ask("projects");
    const { size, why } = await inPage(hold, address);
    if (why) return tell(tab, { state: "failed", why: WHY[why], open: address });
    for (let from = 0; from < size; from += PIECE) {
      await paperthread.ask("part", { data: await inPage(piece, from, from + PIECE) });
      tell(tab, { state: "getting", share: Math.min(1, (from + PIECE) / size) });
    }
    chrome.scripting.executeScript({ target: { tabId: tab }, func: forget }).catch(() => {});
    tell(tab, { state: "saving" });
    tell(tab, { state: "done", ...await paperthread.ask("import", paper) });
  } catch (problem) {
    tell(tab, problem.absent ? { state: "absent" } : { state: "failed", problem: problem.message });
  } finally { paperthread.end(); }
}

// ---- the popup

/** One question to the program for the popup. */
async function answer(port, ask, more, good) {
  const paperthread = talk();
  try { port.postMessage(good(await paperthread.ask(ask, more))); }
  catch (problem) { port.postMessage(problem.absent ? { state: "absent" } : { state: "failed", problem: problem.message }); }
  paperthread.end();
}

chrome.runtime.onConnect.addListener(port => {
  const popup = { port, tab: null };
  popups.add(popup);
  port.onDisconnect.addListener(() => popups.delete(popup));
  port.onMessage.addListener(({ ask, ...order }) => {
    if (ask === "import") return bring(order);
    if (ask === "show") return answer(port, "show", { path: order.path }, () => ({ state: "shown" }));
    popup.tab = order.tab;
    const job = jobs.get(order.tab);
    return job ? tell(order.tab, job) : answer(port, "projects", {}, projects => ({ state: "ready", ...projects }));
  });
});

// another page in the tab: how the last one ended is no longer of interest
chrome.tabs.onUpdated.addListener((tab, { status }) => { if (status === "loading" && BADGE[jobs.get(tab)?.state]) jobs.delete(tab); });
chrome.tabs.onRemoved.addListener(tab => jobs.delete(tab));
