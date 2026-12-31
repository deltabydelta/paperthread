// What the program knows about the references of the open papers, and everything that a page can ask it to do with them.
// `main` is the paper that is read, or the project: then its papers are those that lie "beside" it.
// It draws nothing: the views ask to be told with `onChange`.
import { $, ask, button, count, openSite, send } from "../common.js";

const views = new Map();        // path -> the references of that paper, as the program sends them
const listeners = [];
let evidence, main = "", tell = () => {};

export const onChange = listener => listeners.push(listener);
const changed = path => listeners.forEach(listener => listener(path));

/** Tells the reader something. It stays until the next action. */
export const say = (...what) => tell(...what);
export const mainPaper = () => main;
export const isProject = () => main.startsWith("projects/");
/** The paper that the reader uses now. */
export const shownPaper = () => evidence.current;
/** All papers on the screen. */
export const shownPapers = () => evidence.panes.map(p => p.path);
/** The papers of the project, or the paper that is read and those beside it. */
export const papers = () => (isProject() ? [] : [{ path: main, label: "This paper", title: $("title").textContent }]).concat(views.get(main).beside);
/** The papers with the places 1, 2 and 3. A place that is free is null. */
export const pinned = () => views.get(main)?.pinned ?? [];
/** The paper that is read stays, and so does the last one of a project. */
export const canPutAway = path => path !== main && papers().length > 1 && papers().some(p => p.path === path);
/** The references of a paper, or of the one that is shown. */
export const referencesOf = (path = evidence.current) => views.get(path);
export const progressOf = path => referencesOf(path)?.progress;
/** Is the program looking for this entry now? */
export const isWanted = entry => !!progressOf()?.now.includes(entry.text);

/** A short name such as "Smith 2020". */
export function nameOf(path) {
  if (path === main) return $("title").textContent;
  const all = [...views.values()].flatMap(v => [...v.beside, ...v.cited_by, ...v.entries.map(e => e.paper).filter(Boolean)]);
  return all.find(p => p.path === path)?.label ?? path.replace("papers/", "");
}

function keep(path, view) {
  views.set(path, view);
  for (const p of view.beside) evidence.follows(p.path, p.version);
  const here = numbers => numbers.some(n => view.entries.find(e => e.number === n)?.status === "here");
  evidence.citations(path, [
    ...view.places.map(p => ({ page: p.page, rects: p.rects, entries: [p.entry], here: here([p.entry]) })),
    ...view.marks.map(m => ({ ...m, here: here(m.entries) }))]);
  changed(path);
}

const load = async path => keep(path, await ask(`/api/${path}/references`));

/** `view` are the references of the main paper. */
export async function setUp({ view, ...options }) {
  ({ evidence, main, tell } = options);
  keep(main, view);
}

/** Names, places or PDFs of papers have changed. */
export async function reload() {
  const known = [...views.keys()];
  await load(main);
  await Promise.all(known.filter(path => path !== main).map(path => load(path).catch(() => views.delete(path))));
  evidence.drawHeads();
}

/** Called with every new state of the main paper. The stamp changes when something came in. */
export async function refresh(cited) {
  const follow = async (path, now) => {
    const view = views.get(path);
    if (view?.stamp !== now.stamp) return load(path);
    if (JSON.stringify(view.progress) === JSON.stringify(now.progress)) return null;
    view.progress = now.progress;
    return changed(path);
  };
  await follow(main, cited);
  for (const other of shownPapers()) if (other && other !== main && views.has(other)) await follow(other, (await ask(`/api/${other}`)).cited);
}

/** A paper stands in a pane now. */
export const opened = async path => { if (!views.has(path)) await load(path); };
/** The reader uses another paper now. */
export const turned = path => { if (views.has(main)) changed(path); };

// ---------------------------------------------------------------- what can be done

/** One of the actions that `server/references.rs` knows. A refusal is said on the page, and the answer is null. */
export async function act(action, order = {}, path = evidence.current) {
  try {
    const now = await ask(`/api/${path}/references/${action}`, order);
    tell(null);
    keep(path, now);
    return now;
  } catch (problem) { tell(problem.message); }
  return null;
}

/** Shows the site of a work, or what a search of the web finds. Without words a search can begin. */
export const visit = async (order, path) => openSite((await act("visit", order, path))?.url);

/** Shows a paper that the reader chose. */
export const openPaper = path => evidence.turnTo(path);
/** Shows it beside the papers that are on the screen. */
export const putBeside = path => evidence.beside(path);

/** Links a paper of the library with the one that is read, or puts it into the project, and shows it. */
export async function openBeside(path) {
  if (path !== main && !views.get(main).beside.some(p => p.path === path)) await act("beside", { path }, main);
  openPaper(path);
}

/** Ends the link of the two papers. A project gives the paper up and shows another one. */
export async function putAway(path) {
  const left = isProject() ? views.get(main).beside.find(p => p.path !== path).path : main;
  evidence.leave(path, left);
  await act("apart", { path }, main);
}

/** Gives a paper the place 1, 2 or 3, or with 0 none. */
export async function pin(path, place) {
  if (await act("pin", { path, place }, main)) evidence.drawHeads();
}

const marks = n => count(n, "mark", "marks");

/** Another PDF for a paper, which keeps its place, its name, its notes and everything on its pages. */
export async function replacePdf(path, file) {
  tell(`Putting ${file.name} in the place of the old PDF.`, "calm");
  try {
    const { moved, lost } = await send(`/api/${path}/replace?${new URLSearchParams({ name: file.name })}`, file);
    await reload();
    const what = [`${nameOf(path)} has the new PDF now.`, moved ? `${marks(moved)} moved to the same words in it.` : "",
      lost ? `${marks(lost)} could not be found in it. Nothing is lost, see Comments.` : ""].filter(Boolean).join(" ");
    tell([`${what} `, button("Take the old PDF back", () => takeBack(path))], "calm");
  } catch (problem) { tell(problem.message); }
}

async function takeBack(path) {
  try {
    await ask(`/api/${path}/take-back`, {});
    await reload();
    tell(`${nameOf(path)} has its old PDF again.`, "calm");
  } catch (problem) { tell(problem.message); }
}

/** A document of the reader: for an entry of the paper that is shown, or with entry 0 only to lie beside the main one. */
export async function addFile(file, entry = 0) {
  tell(`Adding ${file.name}.`);
  const path = entry ? evidence.current : main;
  const now = await send(`/api/${path}/attach?${new URLSearchParams({ name: file.name, entry })}`, file).finally(() => tell(null));
  keep(path, now);
  return openBeside(now.path);
}
