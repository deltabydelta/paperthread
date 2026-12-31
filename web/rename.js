// Another name for a paper, a project or a topic. Its address stays, so nothing that leads to it breaks.
import { ask, make } from "./common.js";
import { floating } from "./floating.js";

const sheet = floating("rename");

/** `box` is the place that the sheet belongs to. `renamed()` is called when the new name is saved. */
export function rename({ path, title, box, renamed }) {
  const name = make("input", { value: title, ariaLabel: "The new name", autocomplete: "off", spellcheck: false });
  const hint = make("p", { className: "hint", role: "status" });
  const form = make("form", { className: "seek" }, name, make("button", { className: "main", textContent: "Rename" }));
  form.onsubmit = async e => {
    e.preventDefault();
    try {
      if (name.value.trim() !== title) await ask(`/api/${path}/rename`, { title: name.value });
      sheet.close();
      await renamed();
    } catch (problem) { hint.textContent = problem.message; }
  };
  sheet.fill(form, hint);
  sheet.show(box);
  name.select();
  name.focus();
}
