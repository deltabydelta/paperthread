// What the program knows about the references of the open papers, and everything that a page can ask it to do with them.
// `main` is the paper that is read, or the project: then its papers are those that lie "beside" it.
// It draws nothing: the views ask to be told with `onChange`.
import { ask, openSite, send } from "../common.js";

const views = new Map();        // path -> the references of that paper, as the program sends them
const listeners = [];
let evidence, main = "", tell = () => {};

export const onChange = listener => listeners.push(listener);
const changed = path => listeners.forEach(listener => listener(path));

/** Tells the reader something. It stays until the next action. */
export const say = text => tell(text);
export const mainPaper = () => main;
export const isProject = () => main.startsWith("projects/");
export const shownPaper = () => evidence.current;
/** The references of a paper, or of the one that is shown. */
export const referencesOf = (path = evidence.current) => views.get(path);
export const progressOf = path => referencesOf(path)?.progress;
/** Is the program looking for this entry now? */
export const isWanted = entry => !!progressOf()?.now.includes(entry.text);

/** A short name such as "Smith 2020". */
export function nameOf(path) {
  const all = [...views.values()].flatMap(v => [...v.beside, ...v.cited_by, ...v.entries.map(e => e.paper).filter(Boolean)]);
  return all.find(p => p.path === path)?.label ?? path.replace("papers/", "");
}

function keep(path, view) {
  views.set(path, view);
  const here = numbers => numbers.some(n => view.entries.find(e => e.number === n)?.status === "here");
  evidence.citations(path, [
    ...view.places.map(p => ({ page: p.page, rects: p.rects, entries: [p.entry], here: here([p.entry]) })),
    ...view.marks.map(m => ({ ...m, here: here(m.entries) }))]);
  changed(path);
}

const load = async path => keep(path, await ask(`/api/${path}/references`));

export async function setUp(options) {
  ({ evidence, main, tell } = options);
  await load(main);
  if (isProject() && evidence.current) await load(evidence.current);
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
  const other = evidence.current;
  if (other !== main && views.has(other)) await follow(other, (await ask(`/api/${other}`)).cited);
}

/** Another paper is shown now. The first PDF can be ready before `setUp`, which then loads what belongs to it. */
export const turned = async path => { if (views.has(path)) changed(path); else if (evidence) await load(path); };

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

/** Opens a paper of the library as a tab beside the one that is read, or puts it into the project. */
export async function openBeside(path) {
  if (path !== main && !views.get(main).beside.some(p => p.path === path)) await act("beside", { path }, main);
  evidence.turnTo(path);
}

/** Closes a tab and ends the link of the two papers. A project gives the paper up and shows another one. */
export async function putAway(path) {
  const left = isProject() ? views.get(main).beside.find(p => p.path !== path).path : main;
  if (evidence.current === path) await evidence.turnTo(left);
  evidence.forget(path);
  await act("apart", { path }, main);
}

/** A document of the reader: for an entry of the paper that is shown, or with entry 0 only to lie beside the main one. */
export async function addFile(file, entry = 0) {
  tell(`Adding ${file.name}.`);
  const path = entry ? evidence.current : main;
  const now = await send(`/api/${path}/attach?${new URLSearchParams({ name: file.name, entry })}`, file).finally(() => tell(null));
  keep(path, now);
  return openBeside(now.path);
}
