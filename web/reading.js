// Notes on the left, the evidence on the right, and a thread from a statement to what it rests on.
import { $, ask, make, placeWords, smooth, teller, verdict } from "./common.js";
import { setUpDivider } from "./divider.js";
import { takeDrops } from "./drops.js";
import { onEscape } from "./escape.js";
import { drawProposals, setUpProposals } from "./proposals.js";
import { rename } from "./rename.js";
import "./settings.js";
import { keyFor, onKey, onKeys, written } from "./shortcuts.js";
import { isShown, setUpSide, tellNews, turnTo } from "./side.js";
import { drawTalk, setUpTalk } from "./talk.js";

const POLL_MS = 2000, BRIEF = 3500;
const API = location.pathname.replace(/^\/read\//, "/api/");
const PATH = location.pathname.replace(/^\/read\//, "");
const [SHELF] = PATH.split("/");
const HAS_PDFS = SHELF !== "topics";
const CHECKED = "Each point you make will appear here, checked against the paper and linked to the sentence it rests on. What you missed comes after that.";
const TEXTS = {
  papers: {
    welcome: ["Read the paper first.", "Then write or say in the conversation what you took from it. Your own words are best, in any order.",
      CHECKED, "You can also ask a question while you read."],
    ask: "What did you take from the paper? Or ask a question.", done: "I am done with this paper", starting: "reading the paper too", whole: "the paper",
  },
  projects: {
    welcome: ["Read the papers first.", "Then write or say in the conversation what you took from them, in your own words and in any order. The helper begins with the paper on the screen. For others, name them or say “all papers”.",
      CHECKED.replace("the paper", "the papers"), "You can also ask a question, for example where two papers disagree."],
    ask: "What did you take from the papers? Or ask a question.", done: "I am done with this project", starting: "looking at the papers too", whole: "the papers",
  },
  topics: {
    welcome: ["Say what you know.", "Explain the topic in the conversation, in your own words, as you would to a friend. It does not have to be complete.",
      "Each point you make will appear here, checked and linked to something you can read. What is missing comes after that.", "You can also begin with a question."],
    ask: "What do you know about it? Or ask a question.", done: "I am done for now", starting: "getting ready",
  },
};
const TEXT = TEXTS[SHELF];
const SECTIONS = [["said", "What you said"], ["missed", "What you missed"],
                  ["question", "Your questions"], ["summary", "In plain language"]];

let links = [];        // every link in reading order: {key, noteId, button, type, and the link itself}
let active = null;     // key of the chosen link
let drawn = "";        // the notes now on the page, as text
let seen = null;       // stamps of notes already shown, null before the first load
let ready = false;     // the evidence can be shown
let helper = "the helper";   // the name of the model that is chosen now
let evidence;          // the right side: the panes of papers, or the sources of a topic
let references = null, remarks = null;       // what belongs to papers, null for a topic

// ---------------------------------------------------------------- choosing a link

/** Shows on both sides which link is chosen, and moves nothing. */
function mark(key) {
  active = key;
  for (const l of links) l.button.setAttribute("aria-current", String(l.key === key));
  evidence.setLinks(links, active);
  moveThread();
}

function choose(key, { from = "notes" } = {}) {
  mark(key);
  const link = links.find(l => l.key === key);
  if (!link) return;
  remarks?.letGo();
  history.replaceState(null, "", "#" + link.noteId);
  if (from !== "evidence" && !link.lost) evidence.show(link);
  if (from === "notes") return;
  turnTo("notes");
  link.button.scrollIntoView({ block: "center", behavior: smooth() });
}

function step(by) {
  if (!links.length) return;
  const i = links.findIndex(l => l.key === active);
  const next = i < 0 ? (by > 0 ? 0 : links.length - 1) : Math.min(Math.max(i + by, 0), links.length - 1);
  choose(links[next].key, { from: "keys" });
}

onKey("next", () => step(1));
onKey("previous", () => step(-1));
onKeys(() => {
  const keys = ["next", "previous"].filter(keyFor).flatMap((name, i) => [i ? " or " : "", make("kbd", { textContent: written(name) })]);
  $("keys").replaceChildren("Press ", ...(keys.length ? [...keys, " to step through the links, "] : []), make("kbd", { textContent: "Esc" }), " to let go.");
});
onKey("write", () => { turnTo("conversation"); $("words").focus(); });
onKey("speak", () => { turnTo("conversation"); $("speak").click(); });
onEscape("chosen", () => { const was = active !== null; if (was) choose(null); return was; });

function showNote(id) {
  turnTo("notes");
  document.getElementById(id)?.scrollIntoView({ block: "start", behavior: smooth() });
  const link = links.find(l => l.noteId === id);
  if (link) choose(link.key);
}

function openFromAddress() {
  const id = location.hash.slice(1), ofNote = links.filter(l => l.noteId === id);
  const link = ofNote.find(l => l.key === active) ?? ofNote[0];       // the reader may have chosen another one of this note already
  if (link && ready) choose(link.key, { from: "address" });
  else if (/^n\d+$/.test(id)) {
    turnTo("notes");
    document.getElementById(id)?.scrollIntoView({ block: "start" });
  }
}
addEventListener("hashchange", openFromAddress);

// ---------------------------------------------------------------- the thread

function placeThread() {
  const svg = $("thread");
  const link = links.find(l => l.key === active);
  const end = link && isShown("notes") && evidence.place(link);
  svg.classList.toggle("shown", !!end);
  if (!end) return;
  const notes = $("notes").getBoundingClientRect(), from = link.button.getBoundingClientRect();
  const within = (v, box) => Math.min(Math.max(v, box.top + 6), box.bottom - 6);
  const start = { x: from.right, y: from.top + Math.min(from.height / 2, 24) };
  const s = within(start.y, notes), t = within(end.y, end.frame), ex = Math.max(end.x, end.frame.left + 6);
  const bend = Math.max((ex - start.x) * 0.45, 30);
  $("thread-line").setAttribute("d", `M${start.x} ${s}C${start.x + bend} ${s} ${ex - bend} ${t} ${ex} ${t}`);
  for (const [id, x, y] of [["thread-start", start.x, s], ["thread-end", ex, t]]) {
    $(id).setAttribute("cx", x);
    $(id).setAttribute("cy", y);
  }
  svg.classList.toggle("away", s !== start.y || t !== end.y);   // one end is scrolled out of sight
}

let waiting = false;
function moveThread() {
  if (waiting) return;
  waiting = true;
  requestAnimationFrame(() => { waiting = false; placeThread(); remarks?.drawTies(); });
}
$("notes").addEventListener("scroll", moveThread, { passive: true });
addEventListener("resize", moveThread);

// ---------------------------------------------------------------- the notes

function linkButton(link, key, noteId, sources) {
  const inside = link.type === "source"
    ? [make("span", { className: "spot", textContent: sources.get(link.id)?.title ?? link.id }), make("span", { className: "at", textContent: link.id })]
    : placeWords(link, link.paper && references.nameOf(link.paper));
  const button = make("button", { type: "button", className: "link", onclick: () => choose(key) }, ...inside);
  links.push({ ...link, key, noteId, button });
  return button;
}

function pointItem(point, id, note, sources) {
  const text = make("p", { textContent: point.text });
  const spots = (point.links ?? []).map((l, i) => linkButton(l, `${id}.${i}`, note.id, sources));
  if (!point.outside) return make("li", {}, text, ...spots);
  const who = note.by ?? "the helper";
  const whose = !HAS_PDFS ? `No source yet: added by ${who}`
    : spots.length ? `Not said in ${TEXT.whole}: worked out by ${who} from` : `Not from ${TEXT.whole}: added by ${who}`;
  return make("li", { className: "outside" }, text, make("small", { textContent: whose }), ...spots);
}

function times({ term, count, pages, papers }) {
  return `“${term}” ${count === 0 ? "not found" : papers ? `found in ${papers.map(references.nameOf).join(", ")}` : `found on page ${pages.join(", ")}`}`;
}

function noteArticle(note, isNew, sources) {
  const title = note.kind === "said" ? `“${note.heading}”` : note.heading;
  return make("article", { className: "note", id: note.id },
    make("h3", {}, make("span", { className: "note-name", textContent: note.id }), title, isNew ? make("span", { className: "new", textContent: "New" }) : null),
    verdict(note.verdict, SHELF === "projects"),
    make("ul", { className: "points" }, ...note.points.map((p, i) => pointItem(p, `${note.id}.${i}`, note, sources))),
    note.searched?.length ? make("p", { className: "searched",
      textContent: `Searched ${SHELF === "projects" ? "all papers" : "the whole text"}: ${note.searched.map(times).join("; ")}.` }) : null);
}

function drawNotes({ notes, sources }) {
  const stamp = n => n.id + n.added;
  const fresh = seen ? notes.filter(n => !seen.has(stamp(n))) : [];
  seen = new Set(notes.map(stamp));
  links = [];
  const known = new Map(sources.map(s => [s.id, s]));
  $("sections").replaceChildren(...SECTIONS.flatMap(([kind, title]) => {
    const chosen = notes.filter(n => n.kind === kind);
    return chosen.length ? [make("section", {}, make("h2", { textContent: title }),
      ...chosen.map(n => noteArticle(n, fresh.includes(n), known)))] : [];
  }));
  $("empty").hidden = notes.length > 0;
  $("keys").hidden = links.length === 0;
  const button = $("fresh");
  if (fresh.length) {
    tellNews("notes");
    button.textContent = fresh.length === 1 ? "Show the new note" : `Show the ${fresh.length} new notes`;
    button.onclick = () => {
      document.getElementById(fresh[0].id).scrollIntoView({ block: "start", behavior: smooth() });
      button.hidden = true;
    };
  }
  button.hidden = fresh.length === 0;
  mark(links.some(l => l.key === active) ? active : null);
}

function drawKept(ideas) {
  $("kept").hidden = ideas.length === 0;
  $("kept").replaceChildren(make("h2", { textContent: "On your map" }), make("ul", { className: "names" },
    ...ideas.map(i => make("li", {}, make("a", { href: `/#${encodeURIComponent(i.name)}`, textContent: i.title })))));
}

function welcome() {
  $("empty").replaceChildren(...TEXT.welcome.map((t, i) => make("p", { className: i ? "" : "empty-lead", textContent: t })));
  $("words").placeholder = TEXT.ask;
  $("done").textContent = TEXT.done;
}

const complain = teller($("problem"));

let lastAsked = 0, lost = true;      // lost: the page has no answer of the program
async function refresh() {
  const mine = ++lastAsked;
  let now;
  try {
    now = await ask(API);
  } catch {
    lost = true;
    return complain("This page has lost its connection to the program. Everything is saved. Open Paperthread again to go on.");
  }
  if (mine !== lastAsked) return;                 // a later answer is on its way
  if (lost) complain(null);                       // what an action has to say stays
  lost = false;
  document.title = now.reading.title;
  $("title").textContent = now.reading.title;
  $("made-from").hidden = !now.reading.made_from;
  $("made-from").textContent = `Made from ${now.reading.made_from}. Its layout can differ here.`;
  evidence.fill?.(now.sources);
  const named = now.notes.flatMap(n => n.points).flatMap(p => p.links ?? []).map(l => l.paper && references.nameOf(l.paper));
  const text = JSON.stringify([now.notes, now.sources, named]);        // a paper can get another name
  if (text !== drawn) {
    const place = $("notes").scrollTop;
    drawNotes(now);
    $("notes").scrollTop = place;
    if (!drawn) openFromAddress();
    drawn = text;
  }
  drawProposals(now.proposals);
  drawKept(now.ideas);
  helper = now.engine.name;
  drawTalk(now, new Map([...now.notes.map(n => [n.id, () => showNote(n.id)]), ...(remarks?.named() ?? [])]));
  if (!references) return;
  evidence.follows(PATH, now.reading.version);
  if (await remarks.refresh(now.remarks)) await references.reload();       // the same stamp tells of new names and of another PDF
  await references.refresh(now.cited);
}

$("title").addEventListener("contextmenu", e => {
  e.preventDefault();
  rename({ path: PATH, title: $("title").textContent, box: $("title").getBoundingClientRect(), renamed: refresh });
});

// ---------------------------------------------------------------- how the room is shared

const desk = $("desk"), side = $("side");
setUpDivider({ id: "divider", on: desk, value: "--split", keep: "split", less: "ArrowLeft", more: "ArrowRight",
  share: e => 100 * e.clientX / innerWidth, now: () => 100 * side.offsetWidth / innerWidth });
setUpDivider({ id: "height", on: side, value: "--talk", keep: "talk", less: "ArrowDown", more: "ArrowUp",
  share: e => { const box = side.getBoundingClientRect(); return 100 * (box.bottom - e.clientY) / box.height; },
  now: () => 100 * $("talk").offsetHeight / side.offsetHeight });
setUpSide(moveThread, HAS_PDFS);           // after the lines: they measure how both parts share the side
new ResizeObserver(moveThread).observe($("notes"));

// ---------------------------------------------------------------- start

const pane = { moved: moveThread, pick: link => choose(link.key, { from: "evidence" }) };

/** Everything that belongs to the pages of papers. */
async function openPapers() {
  const says = teller($("says"));
  let leaving = 0, edit = null;
  /** What the reader is told stays until the next action, or with "brief" some seconds. */
  const tell = (what, manner) => {
    clearTimeout(leaving);
    $("notice").hidden = !what;
    says(what, manner === "brief" ? "calm" : manner);
    if (manner === "brief") leaving = setTimeout(tell, BRIEF);
  };
  $("heard").onclick = () => tell(null);
  const [view, state, { openPanes }, { showCard }, bridges, comments, marks, answers] = await Promise.all([ask(`${API}/references`), import("./references/state.js"),
    import("./panes.js"), import("./references/card.js"), import("./remarks/bridges.js"), import("./remarks/comments.js"), import("./remarks/state.js"),
    import("./remarks/answers.js")]);
  const known = view.beside.map(p => p.path), main = SHELF === "projects" ? known[0] : PATH;      // a project begins with the first of its papers
  const several = () => state.papers().length > 1;
  references = state;
  marks.setUp({ reading: PATH, tell });
  evidence = openPanes({ ...pane, main, nameOf: state.nameOf, pinned: state.pinned, several,
    spots: path => [...comments.commentSpots(path), ...bridges.bridgeSpots(path), ...answers.proofSpots(path)], ink: marks.inkOf, cite: showCard,
    opened: p => { comments.putComments(p); state.opened(p.path).catch(problem => tell(problem.message)); },
    turned: state.turned, chose: () => { if (!edit?.takesWords()) bridges.placeKnob(); }, ready: () => { ready = true; openFromAddress(); } });
  await state.setUp({ view, evidence, main: PATH, tell });
  answers.setUpAnswers({ evidence, nameOf: state.nameOf, chose: () => mark(null) });
  comments.setUpComments(evidence);
  bridges.setUpBridges({ evidence, several });
  remarks = { refresh: marks.refresh, drawTies: bridges.drawTies, letGo: answers.letGo, named: comments.named };
  const [{ setUpPapers }, tabs, list, editing, marked, history] = await Promise.all([import("./references/papers.js"), import("./references/tabs.js"),
    import("./remarks/list.js"), import("./remarks/edit.js"), import("./marked.js"), import("./remarks/history.js"), import("./references/list.js")]);
  setUpPapers(tabs.drawTabs);
  tabs.setUpTabs();
  list.setUpList({ go: evidence.show, nameOf: state.nameOf });
  editing.setUpEdit(evidence);
  edit = editing;
  history.setUpHistory();
  marked.setUpMarked({ evidence, room: $("panes"), api: API, helper: () => helper, sent: () => { turnTo("conversation"); return refresh(); } });
  takeDrops(tell, (file, target) => state.addFile(file, target.closest("[data-entry]")?.dataset.entry));
  const places = view.pinned.filter(path => path === PATH || known.includes(path));
  evidence.start(places.length ? places : [main]).catch(e => tell(`The PDF could not be shown: ${e.message}`));
  if (!main) tell("The library has none of the papers of this project any more. You can add others above the empty page.");
}

welcome();
setUpTalk({ api: API, refresh, showPassage: about => evidence.show({ ...about, type: "quote" }), shown: () => evidence?.current, starting: TEXT.starting });
setUpProposals({ api: API, refresh, showNote });
if (HAS_PDFS) await openPapers();
else {
  evidence = (await import("./sources.js")).openSources(pane);
  ready = true;
  takeDrops(complain);
}
await refresh();
setInterval(refresh, POLL_MS);
