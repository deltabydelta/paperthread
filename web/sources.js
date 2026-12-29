// Books and papers for a topic, in place of the PDF. Like paper.js it can: draw, show, place.
import { $, make, smooth } from "./common.js";

export function openSources({ pick, moved }) {
  const pane = $("sources");
  let links = [], active = null, drawn = "";
  pane.hidden = false;
  pane.addEventListener("scroll", moved, { passive: true });
  new ResizeObserver(moved).observe(pane);
  const card = id => document.getElementById(`source-${id}`);

  function source(s) {
    const about = [s.authors, s.year].filter(Boolean).join(", ");
    const node = make("article", { className: "source", id: `source-${s.id}` },
      make("h3", {}, make("a", { href: s.url, target: "_blank", rel: "noopener noreferrer", textContent: s.title })),
      about ? make("p", { className: "about", textContent: about }) : null,
      make("p", { textContent: s.why }),
      make("p", { className: s.confirmed ? "sure" : "unsure-source",
        textContent: s.confirmed ? "The title was found at this address." : "Not confirmed: the title was not found at this address." }));
    node.addEventListener("click", e => {
      const mine = links.filter(l => l.id === s.id);
      const next = mine[(mine.findIndex(l => l.key === active) + 1) % mine.length];
      if (next && !e.target.closest("a")) pick(next);
    });
    return node;
  }

  return {
    opened: Promise.resolve(),
    fill(sources) {
      const now = JSON.stringify(sources);
      if (now === drawn) return;
      drawn = now;
      pane.replaceChildren(make("h2", { textContent: "Books and papers" }),
        ...(sources.length ? sources.map(source) : [make("p", { className: "quiet",
          textContent: "Nothing yet. What supports or corrects your words will be listed here. You can ask for something to read." })]));
    },
    draw(all, chosen) {
      links = all;
      active = chosen;
      const id = links.find(l => l.key === active)?.id;
      for (const node of pane.querySelectorAll(".source")) node.classList.toggle("on", node.id === `source-${id}`);
    },
    show(link) { card(link.id)?.scrollIntoView({ block: "nearest", behavior: smooth() }); },
    place(link) {
      const box = card(link.id)?.getBoundingClientRect();
      return box ? { x: box.left - 4, y: box.top + 26, frame: pane.getBoundingClientRect() } : null;
    },
  };
}
