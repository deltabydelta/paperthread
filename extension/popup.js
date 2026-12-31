// The question of the button: which project gets the PDF of this page?
const $ = id => document.getElementById(id);
const GET = "https://github.com/deltabydelta/paperthread#install", FEW = 6;
const make = (tag, props = {}, ...children) => { const node = Object.assign(document.createElement(tag), props); node.append(...children); return node; };
const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
const worker = chrome.runtime.connect();
let projects = [], page = null, chosen = localStorage.getItem("project");

// ---- what the page has

const last = address => { try { return decodeURIComponent(new URL(address).pathname.split("/").filter(Boolean).at(-1) ?? ""); } catch { return ""; } };

/** The PDFs of the page, the surest first, and the name of the paper. Null: the browser lets nobody look at this page. */
async function look() {
  try {
    const [{ result }] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ["find.js"] });
    if (!result?.url) return null;
    const isPdf = result.kind === "application/pdf";
    const sure = [isPdf ? result.url : "", result.framed, result.pdf !== result.url ? result.pdf : ""].filter(Boolean);
    const pdfs = sure.length ? [[sure[0], ""]] : result.links;
    // a tab with a PDF often knows no more than a number, so Paperthread reads the title from the first page
    return { pdfs, name: isPdf ? "" : result.title.trim() };
  } catch { return null; }
}

// ---- the form

const way = () => document.querySelector("[name=way]:checked")?.value;

function drawProjects() {
  const words = $("seek").value.toLowerCase().split(/\s+/).filter(Boolean);
  const found = projects.filter(p => words.every(w => p.title.toLowerCase().includes(w)));
  $("projects").replaceChildren(...found.map(p => make("label", {},
    make("input", { type: "radio", name: "project", value: p.path, checked: p.path === chosen, onchange: () => { chosen = p.path; $("problem").hidden = true; } }),
    make("span", {}, p.title, make("small", { textContent: p.papers === 1 ? "1 paper" : `${p.papers} papers` })))));
  if (!found.length) $("projects").append(make("p", { className: "quiet", textContent: "No project has these words." }));
}

function turn(to) {
  document.querySelector(`[name=way][value=${to}]`).checked = true;
  $("have").hidden = to !== "project";
  $("title").hidden = to !== "new";
  $("problem").hidden = true;
}

function ask() {
  if (!page?.pdfs.length) return none();
  if (!projects.some(p => p.path === chosen)) chosen = projects[0]?.path;
  $("name").value = page.name;
  $("which-line").hidden = page.pdfs.length < 2;
  $("which").replaceChildren(...page.pdfs.map(([address, words]) => make("option", { value: address, textContent: words ? `${words} (${last(address)})` : last(address) })));
  $("seek").hidden = projects.length <= FEW;
  document.querySelector("[name=way][value=project]").disabled = !projects.length;
  drawProjects();
  turn(projects.length ? "project" : "new");
  show("choose");
  document.querySelector("#projects :checked")?.closest("label").scrollIntoView({ block: "nearest" });
  (projects.length ? $("import") : $("title")).focus();
}
$("seek").oninput = drawProjects;
for (const input of document.querySelectorAll("[name=way]")) input.onchange = () => { turn(input.value); if (input.value === "new") $("title").focus(); };
$("name").onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); $("choose").requestSubmit(); } };
$("choose").onsubmit = e => {
  e.preventDefault();
  const title = $("title").value.trim(), complain = text => { $("problem").textContent = text; $("problem").hidden = false; };
  if (way() === "new" && !title) { complain("Give the new project a name."); return $("title").focus(); }
  if (way() === "new" && projects.some(p => p.title.toLowerCase() === title.toLowerCase())) return complain("You have a project with this name. Choose it in the list, or take another name.");
  worker.postMessage({ ask: "import", tab: tab.id, address: $("which").value, name: $("name").value.trim(), file: last($("which").value).replace(/\.pdf$/i, ""), into: way() === "new" ? { new: title } : { project: chosen } });
};

// ---- what is said

const show = id => { for (const part of ["look", "choose", "say"]) $(part).hidden = part !== id; };
function say(...what) { $("say").replaceChildren(...what); show("say"); }
const press = (textContent, onclick, className = "") => make("button", { type: "button", textContent, onclick, className });
const actions = (...buttons) => make("div", { className: "actions" }, ...buttons);
const visit = url => { chrome.tabs.create({ url }); close(); };

const none = () => say(make("h1", { textContent: "No PDF on this page" }), make("p", { textContent: page ? "Open the PDF itself in this tab, then press the button again."
  : "The browser lets no plugin look at this page. Download the PDF and add it in Paperthread with + Add." }));

const SAY = {
  ready: ({ projects: all }) => { projects = all; ask(); },
  absent: () => say(make("h1", { textContent: "Paperthread was not found" }),
    make("p", { textContent: "Open Paperthread once on this computer, so that your browser learns where it is. Then press the button again. It has to be version 0.8.0 or later." }),
    actions(press("Get Paperthread", () => visit(GET), "main"))),
  getting: ({ share }) => say(make("h1", { textContent: "Getting the PDF" }), make("progress", share ? { value: share } : {}), make("p", { className: "quiet", textContent: "You can close this and read on." })),
  saving: () => say(make("h1", { textContent: "Saving it in Paperthread" }), make("progress")),
  done: ({ title, called, project, known }) => {
    localStorage.setItem("project", project);
    say(make("h1", { className: "good", textContent: `It is in ${called}` }), make("p", { className: "title", textContent: title }),
      ...(known ? [make("p", { className: "quiet", textContent: "It was in your library already, with this name." })] : []),
      actions(press("Open in Paperthread", () => { say(make("h1", { textContent: "Opening Paperthread" }), make("progress")); worker.postMessage({ ask: "show", path: project }); }, "main"), press("Done", () => close())));
  },
  shown: () => close(),
  failed: ({ problem, why, open }) => open
    ? say(make("h1", { textContent: "Open the PDF first" }), make("p", { textContent: `${why} When you see the PDF in this tab, press the Paperthread button again.` }),
      actions(press("Open the PDF", () => { chrome.tabs.update(tab.id, { url: open }); close(); }, "main"), press("Try again", begin)))
    : say(make("p", { className: "problem", textContent: problem }), actions(press("Try again", begin))),
};
worker.onMessage.addListener(job => SAY[job.state](job));

async function begin() {
  show("look");
  page = await look();
  worker.postMessage({ ask: "begin", tab: tab.id });
}
begin();
