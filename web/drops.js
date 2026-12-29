// A file or a folder can be dropped anywhere on a page.
import { openFile } from "./common.js";
import { openFolder, readFolder } from "./folder.js";

/** A folder opens as a project. A file opens as a paper, unless `take(file, target)` does something else with it. */
export function takeDrops(tell, take = openFile) {
  const has = e => [...(e.dataTransfer?.types ?? [])].includes("Files");
  addEventListener("dragover", e => {
    if (!has(e)) return;
    e.preventDefault();
    document.body.classList.add("dropping");
  });
  addEventListener("dragleave", e => { if (!e.relatedTarget) document.body.classList.remove("dropping"); });
  addEventListener("drop", async e => {
    if (!has(e)) return;
    e.preventDefault();
    document.body.classList.remove("dropping");
    const { files: [file], items: [item] } = e.dataTransfer, entry = item?.webkitGetAsEntry?.();
    if (!file) return;
    tell(`Opening ${file.name}.`, "calm");
    try {
      if (entry?.isDirectory) await openFolder(await readFolder(entry), tell);
      else await take(file, e.target);
    } catch (problem) { tell(problem.message); }
  });
}
