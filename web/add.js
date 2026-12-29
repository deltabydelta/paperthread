// The ways to bring in a document besides dropping it: a file, the web, and a text that is pasted or written here.
import { button, chooseFile, make } from "./common.js";
import { floating } from "./floating.js";

const LONGEST_NAME = 60;
const sheet = floating("paste");

/** For a text without a title: the beginning of its first line. */
function nameOf(text) {
  const line = text.trim().split("\n")[0].replace(/^#+\s*/, "").trim();
  return line.length <= LONGEST_NAME ? line : `${line.slice(0, LONGEST_NAME).replace(/\s+\S*$/, "")}…`;
}

const looksLikeMarkdown = text => /^(#{1,6} |```)|\*\*\S[^*\n]*\*\*/m.test(text);

function writeText(take) {
  const title = make("input", { placeholder: "Title, if you want one", ariaLabel: "Title", autocomplete: "off" });
  const text = make("textarea", { rows: 9, placeholder: "Paste or write the text here", ariaLabel: "The text" });
  const markdown = make("input", { type: "checkbox", onchange: () => { markdown.dataset.chosen = "yes"; } });
  const hint = make("p", { className: "hint", role: "status" });
  const save = make("button", { className: "main", textContent: "Add this text" });
  text.oninput = () => { if (!markdown.dataset.chosen) markdown.checked = looksLikeMarkdown(text.value); };
  const form = make("form", {}, title, text,
    make("label", { className: "quiet" }, markdown, " It has Markdown signs for headings, lists and bold words"),
    make("p", { className: "choices" }, save), hint);
  form.onsubmit = async event => {
    event.preventDefault();
    if (!text.value.trim()) return text.focus();
    [save.disabled, hint.textContent] = [true, ""];
    try {
      await take(new File([text.value], `${title.value.trim() || nameOf(text.value)}.${markdown.checked ? "md" : "txt"}`));
      form.reset();
      delete markdown.dataset.chosen;
      sheet.close();
    } catch (problem) { hint.textContent = problem.message; }
    save.disabled = false;
  };
  return { form, text };
}

/** Three buttons. `take(file)` gets the document and may refuse it with an Error, `web()` opens the built in browser. */
export function waysToAdd({ take, web, tell, label = "Choose a file" }) {
  let paper = null;              // stays as it is when the sheet closes, so nothing that was written is lost
  const file = button(label, () => chooseFile(f => take(f).catch(problem => tell(problem.message))), "main");
  const paste = button("Paste a text", () => {
    paper ??= writeText(take);
    sheet.fill(paper.form);
    sheet.show(paste.getBoundingClientRect());
    paper.text.focus();
  });
  file.title = "PDF, Word, PowerPoint, Markdown or any text file";
  return [file, button("Find it on the web", web), paste];
}
