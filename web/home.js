// The start page: everything that was read and understood on the left, the map on the right.
import { waysToAdd } from "./add.js";
import { $, ask, count, day, facts, make, openFile, openSite, takeDrops, verdict } from "./common.js";
import { setUpEngine } from "./engine.js";
import { drawMap, highlight, setUpMap } from "./map.js";

let overview = { readings: [], ideas: [] }, drawn = "";

function tell(text) {
  $("problem").hidden = !text;
  $("problem").textContent = text ?? "";
}

const readingOf = path => overview.readings.find(r => r.path === path);
const ideaOf = name => overview.ideas.find(i => i.name === name);
const toIdea = (name, title) => make("a", { href: `#${encodeURIComponent(name)}`, textContent: title });

// ---------------------------------------------------------------- the lists

function readingRow(r) {
  return make("li", {}, make("a", { href: `/read/${r.path}` }, r.title, make("small", { textContent: facts(r) }),
    r.waiting ? make("strong", { textContent: r.waiting === 1 ? "1 idea waits for you" : `${r.waiting} ideas wait for you` }) : null));
}

function ideaRow(i) {
  const link = toIdea(i.name, i.title);
  link.append(make("small", { textContent: i.entries[0]?.words ?? "" }));
  return make("li", {}, link);
}

function drawLists() {
  const wanted = $("filter").value.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = text => wanted.every(w => text.toLowerCase().includes(w));
  const readings = overview.readings.filter(r => fits(r.title)).sort((a, b) => b.waiting - a.waiting || b.opened.localeCompare(a.opened));
  const ideas = overview.ideas.filter(i => fits(`${i.title} ${i.entries.map(e => e.words).join(" ")} ${i.questions.map(q => q.text).join(" ")}`));
  const fetched = readings.filter(r => r.only_cited).map(readingRow);
  const lists = [["Papers", readings.filter(r => r.shelf === "papers" && !r.only_cited).map(readingRow)],
                 ["Topics", readings.filter(r => r.shelf === "topics").map(readingRow)],
                 ["Ideas", ideas.map(ideaRow)]].filter(([, rows]) => rows.length);
  $("lists").replaceChildren(...lists.flatMap(([title, rows]) => [make("h2", { textContent: title }), make("ul", { className: "rows" }, ...rows)]));
  if (fetched.length) $("lists").append(make("details", { open: wanted.length > 0 },
    make("summary", { textContent: `${count(fetched.length, "fetched reference", "fetched references")}, not read yet` }),
    make("ul", { className: "rows" }, ...fetched)));
  else if (!lists.length && wanted.length) $("lists").replaceChildren(make("p", { className: "quiet", textContent: "Nothing was found." }));
  $("filter").hidden = overview.readings.length + overview.ideas.length < 6;
}

// ---------------------------------------------------------------- one idea

/** A link is saved with one of the two ideas and counts for both. */
function tiesOf(idea) {
  const back = overview.ideas.flatMap(i => i.links.filter(l => l.to === idea.name).map(l => ({ to: i.name, why: l.why })));
  return [...idea.links, ...back].map(t => ({ ...t, title: ideaOf(t.to).title })).sort((a, b) => a.title.localeCompare(b.title));
}

const back = () => make("a", { className: "home", href: "#", textContent: "All papers and ideas" });

function origin(entry) {
  if (!entry.source) return make("p", { className: "quiet", textContent: `You wrote this here on ${day(entry.at)}. Nobody has checked it.` });
  return make("p", { className: "quiet" }, "From ", make("a", { href: `/read/${entry.source}`, textContent: readingOf(entry.source).title }), `, ${day(entry.at)}`);
}

function checks(entry) {
  if (!entry.checks.length) return null;
  return make("ul", { className: "checks" }, ...entry.checks.map(c => make("li", {},
    make("a", { href: `/read/${entry.source}#${c.note}`, textContent: c.heading }), verdict(c.verdict))));
}

/** Changes the idea and shows the result. */
function change(idea, action, problem) {
  return async order => {
    try {
      overview = await ask(`/api/ideas/${encodeURIComponent(idea.name)}/${action}`, order);
      draw();
    } catch (e) { problem.textContent = e.message; }
  };
}

function ideaPage(idea) {
  const [now, ...before] = idea.entries;
  const problem = make("p", { className: "hint", role: "status" });
  const words = make("textarea", { value: now.words, rows: 4, hidden: true, ariaLabel: "Your words" });
  const text = make("p", { className: "words", textContent: now.words });
  const edit = make("button", { type: "button", textContent: "Change the words" });
  edit.onclick = () => {
    if (words.hidden) {
      [words.hidden, text.hidden, edit.textContent] = [false, true, "Save the words"];
      words.focus();
    } else if (words.value.trim() === now.words) {
      [words.hidden, text.hidden, edit.textContent] = [true, false, "Change the words"];
    } else change(idea, "reword", problem)({ words: words.value });
  };
  const ties = tiesOf(idea);
  const others = overview.ideas.filter(i => i.name !== idea.name && !ties.some(t => t.to === i.name));
  const to = make("select", { ariaLabel: "The other idea" }, ...others.map(i => make("option", { value: i.name, textContent: i.title })));
  const why = make("input", { placeholder: "Why do they belong together?", ariaLabel: "The reason", autocomplete: "off" });
  const link = make("form", { className: "new-link" }, to, why, make("button", { type: "submit", textContent: "Link" }));
  link.onsubmit = e => { e.preventDefault(); change(idea, "link", problem)({ to: to.value, why: why.value }); };
  const remove = make("button", { type: "button", className: "plain", textContent: "Take it off the map" });
  remove.onclick = () => {
    if (remove.dataset.sure) return change(idea, "remove", problem)({});
    remove.dataset.sure = "yes";
    remove.textContent = "Yes, take it off the map";
  };
  return [back(), make("h1", { textContent: idea.title }), text, words, origin(now), checks(now),
    make("p", { className: "choices" }, edit), problem,
    make("h2", { textContent: "Linked ideas" }),
    ties.length ? make("ul", { className: "ties" }, ...ties.map(t => make("li", {}, toIdea(t.to, t.title),
      make("p", { textContent: t.why }), make("button", { type: "button", className: "plain", textContent: "Remove the link",
        onclick: () => change(idea, "unlink", problem)({ to: t.to }) }))))
      : make("p", { className: "quiet", textContent: "None yet." }),
    others.length ? link : null,
    ...(idea.questions.length ? [make("h2", { textContent: "Still open" }), make("ul", { className: "questions" },
      ...idea.questions.map(q => make("li", { textContent: q.text })))] : []),
    ...(before.length ? [make("h2", { textContent: "What you thought before" }), ...before.map(e => make("div", { className: "before" },
      make("p", { textContent: e.words }), origin(e)))] : []),
    make("p", { className: "last" }, remove)];
}

function readingPage(r) {
  const ideas = overview.ideas.filter(i => i.entries.some(e => e.source === r.path));
  const list = (title, rows) => rows.length ? [make("h2", { textContent: title }), make("ul", { className: "rows" }, ...rows)] : [];
  return [back(), make("h1", { textContent: r.title }), make("p", { className: "quiet", textContent: `${facts(r)}, opened ${day(r.opened)}` }),
    make("p", { className: "choices" }, make("a", { className: "button main", href: `/read/${r.path}`,
      textContent: r.shelf === "papers" ? "Open the paper" : "Open the topic" })),
    ...list("Ideas from it", ideas.map(ideaRow)),
    ...list("Linked with", r.beside.map(readingOf).filter(Boolean).map(readingRow)),
    ...list("It cites", r.cites.map(path => readingOf(path)).filter(Boolean).map(readingRow)),
    ...list("It is cited by", overview.readings.filter(o => o.cites.includes(r.path)).map(readingRow))];
}

// ---------------------------------------------------------------- the page

function draw() {
  const id = decodeURIComponent(location.hash.slice(1));
  const [idea, reading] = [ideaOf(id), readingOf(id)];
  const page = idea ? ideaPage(idea) : reading ? readingPage(reading) : null;
  $("all").hidden = !!page;
  $("one").hidden = !page;
  $("one").replaceChildren(...(page ?? []).filter(Boolean));
  document.title = idea?.title ?? reading?.title ?? "Paperthread";
  const text = JSON.stringify(overview);
  if (text !== drawn) {
    drawn = text;
    drawLists();
    const empty = !drawMap(overview);
    $("map-empty").hidden = !empty;
    $("legend").hidden = $("map-tools").hidden = empty;
  }
  highlight(idea ? `ideas/${idea.name}` : reading ? reading.path : null);
}

addEventListener("hashchange", () => { $("shelf").scrollTop = 0; draw(); });

$("ways").replaceChildren(...waysToAdd({
  label: "Open a file", tell,
  take: file => { tell(`Opening ${file.name}.`); return openFile(file).catch(problem => { tell(null); throw problem; }); },
  web: async () => { try { openSite((await ask("/api/visit", { words: "" })).url); } catch (problem) { tell(problem.message); } },
}));
$("topic").onclick = () => { $("topic-form").hidden = !$("topic-form").hidden; $("topic-title").focus(); };
$("topic-form").onsubmit = async e => {
  e.preventDefault();
  try { location.href = `/read/${(await ask("/api/topic", { title: $("topic-title").value })).path}`; } catch (p) { tell(p.message); }
};
$("filter").oninput = drawLists;
takeDrops(tell);

async function load() {
  try {
    overview = await ask("/api/overview");
    if (JSON.stringify(overview) !== drawn && !$("one").contains(document.activeElement)) draw();
  } catch {
    tell("This page has lost its connection to the program. Everything is saved. Open Paperthread again to go on.");
  }
}

await setUpMap(id => { location.hash = id === null ? "" : encodeURIComponent(id.replace(/^ideas\//, "")); });
await load();
draw();
addEventListener("focus", load);
await setUpEngine(tell);
