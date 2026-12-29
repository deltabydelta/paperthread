// The list of all references of the paper that is shown, and the button that imports them all.
import { $, button, count, make } from "../common.js";
import { item } from "./item.js";
import { act, onChange, openBeside, progressOf, referencesOf, shownPaper } from "./state.js";

const panel = $("list"), opener = $("references");
let drawn = "";              // nothing is drawn again without a reason, or an open abstract would fold

function head({ entries }) {
  const number = kind => entries.filter(e => e.status === kind).length;
  const facts = [[number("here"), "in your library"], [number("by_hand"), "need a manual import"], [number("unknown"), "not found"]]
    .filter(([n]) => n).map(([n, words]) => `${n} ${words}`).join(", ");
  const now = progressOf(), node = make("header", {}, make("h2", { textContent: count(entries.length, "reference", "references") }));
  if (facts) node.append(make("p", { className: "quiet", textContent: `${facts}.` }));
  if (now?.now.length) {
    node.append(make("progress", { max: now.total, value: now.done, ariaLabel: "References looked for" }),
      make("p", { className: "quiet", textContent: `${now.done} of ${now.total} looked for. You can go on reading.` }),
      make("p", { className: "choices" }, button("Stop", () => act("stop"))));
    return node;
  }
  if (now?.trouble) node.append(make("p", { className: "problem", textContent: now.trouble }));
  if (number("here") < entries.length) {
    node.append(make("p", { className: "choices" }, button("Import all references", () => act("get-all"), "main")),
      make("p", { className: "quiet", textContent: "Free papers are saved in your library and linked here. For the others you keep the abstract and the address of their page." }));
  }
  return node;
}

function draw() {
  const view = referencesOf();
  opener.hidden = !view?.entries.length;
  opener.textContent = `References ${view?.entries.length ?? 0}`;
  if (!view || panel.hidden) return;
  const { stamp, progress, entries, cited_by } = view, now = JSON.stringify([shownPaper(), stamp, progress, entries.length, cited_by]);
  if (now === drawn) return;
  drawn = now;
  const place = panel.scrollTop;
  const citing = cited_by.flatMap((p, i) => [i ? ", " : "", button(p.label, () => openBeside(p.path), "plain")]);
  panel.replaceChildren(head(view), ...(citing.length ? [make("p", {}, "Cited by ", ...citing)] : []),
    make("ol", { className: "references" }, ...entries.map(e => item(e, false))));
  panel.scrollTop = place;
}

function toggle(on) {
  panel.hidden = !on;
  opener.setAttribute("aria-expanded", on);
  drawn = "";
  draw();
  (on ? panel : opener).focus();
}

opener.onclick = () => toggle(panel.hidden);
panel.addEventListener("keydown", e => { if (e.key === "Escape") toggle(false); });
onChange(draw);
