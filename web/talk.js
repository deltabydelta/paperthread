// The reader's words, the helper's answers, and what the page says about the helper.
import { $, ask, make, sendsWithEnter } from "./common.js";
import { tellNews } from "./side.js";
import { speechInto } from "./speech.js";

const box = $("words"), lines = $("lines");
const draft = `draft ${location.pathname}`;
let drawn = "", openPassage = () => {}, shownPaper = () => undefined, starting = "";

// ---------------------------------------------------------------- the state of the helper

const length = seconds => (seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min`);

function describe({ talk, engine, proposals }) {
  const name = talk.state === "none" ? engine.name : talk.name || engine.name;
  switch (talk.state) {
    case "starting": return `${name} is ${starting}. You can already write.`;
    case "waiting": return `${name} is ready.`;
    case "working": return `${name} is checking what you said, ${length(talk.seconds)} so far. New notes appear as soon as they are ready.`;
    case "done":
      if (talk.running) return `You are done. ${name} is collecting the ideas for your map.`;
      return proposals.length ? "You are done. The ideas for your map stand in the notes. Decide what goes on it."
        : "You are done. Everything is saved.";
    default:
      if (talk.trouble) return `${name} could not work. Everything you wrote is kept. It said:`;
      if (talk.running) return `${name} is finishing its last work and then goes on with you.`;
      return engine.starts ? `${name} starts when you write.`
        : "Nobody is listening now. What you send is kept until a helper from your chat reads it.";
  }
}

// ---------------------------------------------------------------- the conversation

function line(message, known, name) {
  const text = make("p");
  message.text.split(/\b([nN]\d+|c\d+)\b/).forEach((part, k) => {        // every second part is a name. "N3" comes from some models
    const id = part.toLowerCase(), lead = k % 2 && known.get(id);
    text.append(lead ? make("button", { type: "button", className: "to-note", textContent: id, onclick: lead }) : part);
  });
  const { about } = message;
  if (about) text.prepend(make("button", { type: "button", className: "passage", title: `Page ${about.page}`, textContent: about.text, onclick: () => openPassage(about) }));
  return make("li", { className: message.from },
    make("b", { textContent: message.from === "reader" ? "You" : message.by ?? name }), text);
}

/** `known` says where a name in the conversation leads to: "n3" to that note, "c2" to that comment. */
export function drawTalk(now, known) {
  const { talk, engine } = now, state = describe(now);
  if ($("state").textContent !== state) $("state").textContent = state;
  const trouble = talk.state === "none" && talk.trouble;
  $("talk").dataset.helper = trouble ? "trouble" : talk.state;
  $("trouble").hidden = !trouble;
  if (trouble && $("trouble").textContent !== talk.trouble) {
    $("trouble").textContent = talk.trouble;
    tellNews("conversation");
  }
  $("again").hidden = !(trouble && engine.starts) && talk.state !== "done";
  $("again").textContent = trouble ? "Start again" : "Go on";
  $("writing").hidden = talk.state === "done";
  const stamp = JSON.stringify([talk.messages, [...known.keys()]]);
  if (stamp === drawn) return;
  if (drawn && talk.messages.length > lines.children.length && talk.messages.at(-1).from !== "reader") tellNews("conversation");
  drawn = stamp;
  lines.replaceChildren(...talk.messages.map(m => line(m, known, engine.name)));
  lines.hidden = talk.messages.length === 0;
  lines.scrollTop = lines.scrollHeight;
}

// ---------------------------------------------------------------- writing and sending

function fit() {
  Object.assign(box.style, { flex: "none", height: "auto" });     // measured by its words, not by the room it was given
  Object.assign(box.style, { height: `${box.scrollHeight + 2}px`, flex: "" });
  $("send").disabled = !box.value.trim();
}

const tell = text => { $("hint").textContent = text; };

export function setUpTalk({ api, refresh, showPassage, shown, starting: does }) {
  openPassage = showPassage;
  shownPaper = shown;
  starting = does;
  const speech = speechInto({ button: $("speak"), box, tell });
  box.value = localStorage.getItem(draft) ?? "";
  box.addEventListener("input", () => { localStorage.setItem(draft, box.value); fit(); });
  sendsWithEnter(box, $("talk"));
  new ResizeObserver(fit).observe($("talk"));
  let atEnd = true;       // what was said last stays in view when the room changes
  lines.addEventListener("scroll", () => { atEnd = lines.scrollHeight - lines.scrollTop - lines.clientHeight < 8; }, { passive: true });
  new ResizeObserver(() => { if (atEnd) lines.scrollTop = lines.scrollHeight; }).observe(lines);

  let sending = false;     // a second Enter comes before the box is empty
  $("talk").addEventListener("submit", async e => {
    e.preventDefault();
    if (sending) return;
    sending = true;
    try { await send(); } finally { sending = false; }
  });
  async function send() {
    try { await speech.stop(); } catch { return; }      // the recording is kept and the hint says so
    const text = box.value.trim();
    if (!text) return;
    $("send").disabled = true;
    try {
      await ask(`${api}/say`, { text, shown: shownPaper() });
      box.value = "";
      localStorage.removeItem(draft);
      tell("");
      await refresh();
    } catch (problem) {
      tell(`This was not sent, your words are still in the box. ${problem.message}`);
    }
    fit();
  }

  $("again").onclick = async () => {
    try { await ask(`${api}/begin`, {}); } catch { /* the page shows what went wrong */ }
    await refresh();
  };

  const sure = on => { $("really").hidden = !on; $("done").hidden = on; };
  $("done").onclick = () => { sure(true); $("finish").focus(); };
  $("stay").onclick = () => { sure(false); $("done").focus(); };
  $("finish").onclick = async () => {
    try {
      await speech.stop();
      if (box.value.trim()) return tell("There are words in the box that you have not sent. Send or delete them first.");
      await ask(`${api}/done`, {});
      sure(false);
      await refresh();
    } catch (problem) { tell(`That did not work. ${problem.message}`); }
  };
  fit();
}
