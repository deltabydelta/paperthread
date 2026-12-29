// Draws the map: ideas as circles, papers, projects and topics as squares, links as lines that show their
// reason under the pointer, and dotted lines between papers that are linked or where one cites the other. It can be moved and zoomed.
import { $, ask, shape } from "./common.js";
import { layout } from "./layout.js";

const KINDS = { papers: "paper", projects: "project", topics: "topic" };
const LINE = 19, LETTER = 7.7, WIDTH = 20;       // of a label: height of a line, width of a letter, letters in a line
let nodes = [], edges = [], places = {}, chosen = null, pick = () => {};
let view = { x: 0, y: 0, scale: 1 }, whole = true;       // whole: the reader has not moved the map

function wrap(title) {
  const lines = [""];
  for (const word of title.split(/\s+/)) {
    const last = lines.at(-1);
    if (last && (last + " " + word).length > WIDTH) lines.push(word);
    else lines[lines.length - 1] = last ? `${last} ${word}` : word;
  }
  return lines.length <= 3 ? lines : [...lines.slice(0, 2), `${lines[2].slice(0, WIDTH - 1)}…`];
}

function parts({ readings, ideas }) {
  const degree = new Map(ideas.map(i => [i.name, 0]));
  const between = [], seen = new Set();
  for (const idea of ideas) {
    for (const l of idea.links) {
      const pair = [idea.name, l.to].sort().join("\n");
      if (seen.has(pair)) continue;
      seen.add(pair);
      between.push({ from: `ideas/${idea.name}`, to: `ideas/${l.to}`, why: l.why });
      for (const end of [idea.name, l.to]) degree.set(end, (degree.get(end) ?? 0) + 1);
    }
  }
  const used = new Set();                 // the papers, projects and topics that are on the map
  for (const idea of ideas) {
    for (const source of new Set(idea.entries.map(e => e.source).filter(Boolean))) {
      used.add(source);
      between.push({ from: `ideas/${idea.name}`, to: source });
    }
  }
  // papers that belong together, once the reader has worked on both: fetched ones and those of a project would bury the ideas
  const worked = new Set(readings.filter(r => !(r.only_cited || r.only_in_project) || used.has(r.path)).map(r => r.path));
  for (const r of readings.filter(r => worked.has(r.path))) {
    for (const other of [...r.cites, ...r.beside].filter(path => worked.has(path))) {
      const pair = [r.path, other].sort().join("\n");
      if (seen.has(pair)) continue;
      seen.add(pair);
      used.add(r.path).add(other);
      between.push({ from: r.path, to: other, cites: true });
    }
  }
  const marks = [...ideas.map(i => ({ id: `ideas/${i.name}`, kind: "idea", title: i.title, r: 13 + 3 * Math.min(degree.get(i.name), 6),
      unchecked: !i.entries.some(e => e.checks.length) })),
    ...readings.filter(r => used.has(r.path)).map(r => ({ id: r.path, kind: KINDS[r.shelf], title: r.title, r: 10 }))];
  for (const n of marks) {
    n.lines = wrap(n.title);
    n.w = Math.max(2 * n.r, LETTER * Math.max(...n.lines.map(l => l.length)));
    n.h = 2 * n.r + 6 + LINE * n.lines.length;
  }
  return [marks, between];
}

// ---------------------------------------------------------------- drawing

function drawNode(n) {
  const square = (x, y) => shape("rect", { x: x - n.r, y: y - n.r, width: 2 * n.r, height: 2 * n.r, rx: 3 });
  const mark = n.kind === "idea" ? shape("circle", { r: n.r }) : n.kind === "project" ? shape("g", {}, square(3, -3), square(-2, 2)) : square(0, 0);
  const label = shape("text", { "text-anchor": "middle" },
    ...n.lines.map((l, i) => { const t = shape("tspan", { x: 0, y: n.r + LINE * (i + 1) - 1 }); t.textContent = l; return t; }));
  const title = shape("title");
  title.textContent = n.title;
  const g = shape("g", { class: `node ${n.kind}${n.unchecked ? " unchecked" : ""}`, tabindex: 0, role: "button", "aria-label": n.title, "data-id": n.id }, title, mark, label);
  g.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(n.id); } });
  return g;
}

function position() {
  for (const n of nodes) n.node.setAttribute("transform", `translate(${places[n.id].join(" ")})`);
  for (const e of edges) {
    const [[x1, y1], [x2, y2]] = [places[e.from], places[e.to]];
    for (const line of [e.line, e.touch].filter(Boolean)) {
      for (const [k, v] of Object.entries({ x1, y1, x2, y2 })) line.setAttribute(k, v);
    }
    e.reason?.setAttribute("transform", `translate(${(x1 + x2) / 2} ${(y1 + y2) / 2})`);
  }
}

function reason(why) {
  const lines = [""];
  for (const word of why.split(/\s+/)) {
    if ((lines.at(-1) + " " + word).length > 32 && lines.at(-1)) lines.push(word);
    else lines[lines.length - 1] = `${lines.at(-1)} ${word}`.trim();
  }
  const width = 14 + 7.1 * Math.max(...lines.map(l => l.length)), height = 10 + 17 * lines.length;
  return shape("g", { class: "reason" }, shape("rect", { x: -width / 2, y: -height / 2, width, height, rx: 5 }),
    shape("text", { "text-anchor": "middle" }, ...lines.map((l, i) => {
      const t = shape("tspan", { x: 0, y: -height / 2 + 17 * (i + 1) + 1 });
      t.textContent = l;
      return t;
    })));
}

/** Draws everything and says whether there was anything to draw. */
export function drawMap(overview) {
  [nodes, edges] = parts(overview);
  const had = nodes.every(n => places[n.id]);
  places = layout(nodes, edges, places);
  if (!had) save();
  for (const n of nodes) n.node = drawNode(n);
  for (const e of edges) {
    e.line = shape("line", { class: e.cites ? "cites" : e.why === undefined ? "from" : "link" });
    if (!e.why) continue;
    e.reason = reason(e.why);
    e.touch = shape("line", { class: "touch" });
    e.touch.addEventListener("pointerenter", () => e.reason.classList.add("shown"));
    e.touch.addEventListener("pointerleave", () => e.reason.classList.remove("shown"));
  }
  $("edges").replaceChildren(...edges.flatMap(e => [e.line, e.touch].filter(Boolean)));
  $("reasons").replaceChildren(...edges.filter(e => e.reason).map(e => e.reason));
  $("nodes").replaceChildren(...nodes.map(n => n.node));
  position();
  highlight(chosen);
  if (whole) showAll();
  return nodes.length > 0;
}

/** Brings out one idea or paper with everything it is linked to. */
export function highlight(id) {
  chosen = nodes.some(n => n.id === id) ? id : null;
  const near = new Set([chosen]);
  for (const e of edges) {
    const mine = chosen !== null && (e.from === chosen || e.to === chosen);
    if (mine) near.add(e.from).add(e.to);
    e.line.classList.toggle("on", mine);
  }
  for (const n of nodes) {
    n.node.classList.toggle("on", n.id === chosen);
    n.node.classList.toggle("far", chosen !== null && !near.has(n.id));
  }
}

// ---------------------------------------------------------------- moving and zooming

const svg = $("graph");

function apply() { $("world").setAttribute("transform", `translate(${view.x} ${view.y}) scale(${view.scale})`); }

function zoom(by, x = svg.clientWidth / 2, y = svg.clientHeight / 2) {
  const scale = Math.min(Math.max(view.scale * by, 0.15), 3), k = scale / view.scale;
  view = { x: x - (x - view.x) * k, y: y - (y - view.y) * k, scale };
  whole = false;
  apply();
}

export function showAll() {
  if (!nodes.length) return;
  const xs = nodes.flatMap(n => [places[n.id][0] - n.w / 2, places[n.id][0] + n.w / 2]);
  const ys = nodes.flatMap(n => [places[n.id][1] - n.r, places[n.id][1] - n.r + n.h]);
  const [l, r, t, b] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const scale = Math.min((svg.clientWidth - 90) / (r - l), (svg.clientHeight - 130) / (b - t), 1.25);
  whole = true;
  view = { x: svg.clientWidth / 2 - ((l + r) / 2) * scale, y: svg.clientHeight / 2 - ((t + b) / 2) * scale, scale };
  apply();
}

function save() { ask("/api/map", places).catch(() => {}); }        // the map still works when this fails

export async function setUpMap(picked) {
  pick = picked;
  places = await ask("/api/map");
  new ResizeObserver(() => { if (whole) showAll(); }).observe(svg);
  svg.addEventListener("wheel", e => {
    e.preventDefault();
    const box = svg.getBoundingClientRect();
    if (e.ctrlKey || e.metaKey) return zoom(Math.exp(-e.deltaY * 0.01), e.clientX - box.left, e.clientY - box.top);
    view.x -= e.deltaX;
    view.y -= e.deltaY;
    whole = false;
    apply();
  }, { passive: false });

  svg.addEventListener("pointerdown", e => {
    if (e.button !== 0) return;
    const node = nodes.find(n => n.node.contains(e.target));
    const start = [e.clientX, e.clientY], from = node ? [...places[node.id]] : [view.x, view.y];
    let moved = false;
    svg.setPointerCapture(e.pointerId);
    const move = m => {
      const [dx, dy] = [m.clientX - start[0], m.clientY - start[1]];
      if (!moved && Math.hypot(dx, dy) < 4) return;
      moved = true;
      if (node) { places[node.id] = [from[0] + dx / view.scale, from[1] + dy / view.scale]; position(); }
      else { view.x = from[0] + dx; view.y = from[1] + dy; whole = false; apply(); }
    };
    svg.addEventListener("pointermove", move);
    svg.addEventListener("lostpointercapture", () => {
      svg.removeEventListener("pointermove", move);
      if (!moved) pick(node?.id ?? null);
      else if (node) { places[node.id] = places[node.id].map(Math.round); save(); }
    }, { once: true });
  });

  $("closer").onclick = () => zoom(1.25);
  $("farther").onclick = () => zoom(0.8);
  $("whole").onclick = showAll;
  $("arrange").onclick = () => { places = layout(nodes, edges); position(); save(); showAll(); };
}
