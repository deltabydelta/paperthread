// Finds a place for every idea and paper on the map. The same map always gives the same picture, and what has a place
// already keeps it: a map is only worth remembering when things stay where they were.

const GAP = 26;            // free space between two labels
const PULL = 0.04, REST = 150, PUSH = 26000, CENTRE = 0.004;
const ROUNDS = 420;

/**
 * nodes: [{ id, w, h }] with the size of the mark and its label together. edges: [{ from, to }].
 * places: { id: [x, y] } for the nodes that have a place. Gives { id: [x, y] } for all.
 */
export function layout(nodes, edges, places = {}) {
  const at = new Map(), fixed = new Set();
  const neighbours = new Map(nodes.map(n => [n.id, []]));
  const ties = edges.filter(e => neighbours.has(e.from) && neighbours.has(e.to) && e.from !== e.to);
  for (const { from, to } of ties) { neighbours.get(from).push(to); neighbours.get(to).push(from); }
  for (const n of nodes) {
    if (!places[n.id]) continue;
    at.set(n.id, [...places[n.id]]);
    fixed.add(n.id);
  }
  // new ones begin beside what they are linked to, or else on a spiral around the middle
  nodes.forEach((n, i) => {
    if (at.has(n.id)) return;
    const known = neighbours.get(n.id).filter(m => fixed.has(m)).map(m => at.get(m));
    const turn = i * 2.399963, far = known.length ? 90 : 46 * Math.sqrt(i + 1) + (fixed.size ? 260 : 0);
    const middle = known.length ? mean(known) : [0, 0];
    at.set(n.id, [middle[0] + far * Math.cos(turn), middle[1] + far * Math.sin(turn)]);
  });
  const free = nodes.filter(n => !fixed.has(n.id));
  if (!free.length) return Object.fromEntries(at);

  for (let round = 0; round < ROUNDS; round++) {
    const heat = 40 * (1 - round / ROUNDS) + 0.5;
    const force = new Map(free.map(n => [n.id, [0, 0]]));
    for (const n of free) {
      const [x, y] = at.get(n.id), f = force.get(n.id);
      for (const m of nodes) {
        if (m === n) continue;
        const [u, v] = at.get(m.id);
        let dx = x - u, dy = y - v;
        if (!dx && !dy) dx = n.id < m.id ? -1 : 1;
        const d2 = dx * dx + dy * dy;
        f[0] += (PUSH * dx) / (d2 * Math.sqrt(d2) ** 0.5 + 60);
        f[1] += (PUSH * dy) / (d2 * Math.sqrt(d2) ** 0.5 + 60);
      }
      f[0] -= x * CENTRE * 10;
      f[1] -= y * CENTRE * 14;       // a window is wider than high
    }
    for (const { from, to } of ties) {
      const [a, b] = [at.get(from), at.get(to)];
      const dx = b[0] - a[0], dy = b[1] - a[1], d = Math.hypot(dx, dy) || 1, s = (PULL * (d - REST) * 6) / d;
      if (force.has(from)) { force.get(from)[0] += s * dx; force.get(from)[1] += s * dy; }
      if (force.has(to)) { force.get(to)[0] -= s * dx; force.get(to)[1] -= s * dy; }
    }
    for (const n of free) {
      const f = force.get(n.id), size = Math.hypot(...f) || 1, by = Math.min(size, heat) / size;
      const p = at.get(n.id);
      p[0] += f[0] * by;
      p[1] += f[1] * by;
    }
    if (round > ROUNDS * 0.5) separate(nodes, at, fixed);
  }
  for (let i = 0; i < 200 && separate(nodes, at, fixed); i++);
  return Object.fromEntries([...at].map(([id, p]) => [id, p.map(Math.round)]));
}

/** Pushes overlapping labels apart. True if something had to move. */
function separate(nodes, at, fixed) {
  let moved = false;
  for (let i = 0; i < nodes.length; i++) {
    for (let j = i + 1; j < nodes.length; j++) {
      const [n, m] = [nodes[i], nodes[j]];
      if (fixed.has(n.id) && fixed.has(m.id)) continue;
      const [a, b] = [at.get(n.id), at.get(m.id)];
      const dx = b[0] - a[0], dy = b[1] - a[1];
      const ox = (n.w + m.w) / 2 + GAP - Math.abs(dx), oy = (n.h + m.h) / 2 + GAP - Math.abs(dy);
      if (ox <= 0 || oy <= 0) continue;
      const k = ox < oy ? 0 : 1, by = Math.min(ox, oy) + 0.5, way = (k ? dy : dx) < 0 ? -1 : 1;
      const share = fixed.has(n.id) ? [0, 1] : fixed.has(m.id) ? [1, 0] : [0.5, 0.5];
      a[k] -= way * by * share[0];
      b[k] += way * by * share[1];
      moved = true;
    }
  }
  return moved;
}

const mean = points => [0, 1].map(k => points.reduce((s, p) => s + p[k], 0) / points.length);
