// A folder of PDFs becomes one project: one conversation and one set of notes over all its papers. The program keeps a copy
// of each paper, and the folder stays as it is.
import { ask, button, make, send } from "./common.js";

const MANY = 30;               // more papers than this come in only when the reader says so
let chooser = null;            // held here, see chooseFile in common.js

/** Its path inside the folder. Hidden files and folders are left out. */
const isPaper = path => /\.pdf$/i.test(path) && !path.split("/").some(part => part.startsWith("."));

/** `papers` are pairs of the path inside the folder and the file. */
const folder = (name, papers) => ({ name, files: papers.filter(([path]) => isPaper(path))
  .sort(([a], [b]) => a.localeCompare(b, undefined, { numeric: true })).map(([, file]) => file) });

/** Lets the reader pick a folder in the file window. */
export function chooseFolder(take) {
  chooser = make("input", { type: "file", webkitdirectory: true });
  chooser.onchange = () => {
    const files = [...chooser.files];
    take(folder(files[0]?.webkitRelativePath.split("/")[0], files.map(f => [f.webkitRelativePath, f])));
  };
  chooser.click();
}

/** Everything in a folder that was dropped, also in the folders inside it. */
export async function readFolder(dropped) {
  const papers = [];
  async function look(entry, path) {
    if (entry.isFile) return void papers.push([path, await new Promise((done, failed) => entry.file(done, failed))]);
    const reader = entry.createReader(), next = () => new Promise((done, failed) => reader.readEntries(done, failed));
    for (let some = await next(); some.length; some = await next())      // it hands over about a hundred at a time
      for (const inside of some) if (inside.isDirectory || isPaper(inside.name)) await look(inside, `${path}/${inside.name}`);
  }
  await look(dropped, dropped.name);
  return folder(dropped.name, papers);
}

const megabytes = files => Math.ceil(files.reduce((sum, file) => sum + file.size, 0) / 1e6);

const isSure = (files, tell) => new Promise(answer => tell([`This folder has ${files.length} PDFs, ${megabytes(files)} MB together. Each one is copied into your library.`,
  make("span", { className: "choices" }, button("Add them all", () => answer(true), "main"), button("Not now", () => answer(false)))], "calm"));

const reasons = problems => make("ul", {}, ...problems.map(textContent => make("li", { textContent })));

/** Brings in one paper after the other and opens the project. `tell` shows how far it is, and which files could not be read. */
export async function openFolder({ name, files }, tell) {
  if (!files.length) return tell(name ? `There is no PDF in the folder “${name}”.` : "There is no PDF in this folder.");
  if (files.length > MANY && !await isSure(files, tell)) return tell(null);
  const papers = [], problems = [];
  for (const [i, file] of files.entries()) {
    tell(`Adding ${i + 1} of ${files.length}: ${file.name}`, "calm");
    try {
      papers.push((await send(`/api/paper?name=${encodeURIComponent(file.name)}`, file)).path);
    } catch (problem) {
      problems.push(problem instanceof TypeError ? `${file.name} could not be read.` : problem.message);   // a TypeError is the browser's own
    }
  }
  if (!papers.length) return tell(["No PDF of this folder could be added.", reasons(problems)]);
  const { path } = await ask("/api/project", { title: name, papers });
  const open = () => { location.href = `/read/${path}`; };
  if (!problems.length) return open();
  return tell([`${papers.length} of ${files.length} PDFs are in the project. These could not be added:`, reasons(problems),
    make("span", { className: "choices" }, button("Open the project", open, "main"))]);
}
