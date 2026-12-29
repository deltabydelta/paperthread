// node --test tools/layout.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { layout } from "../web/layout.js";

const overlap = (a, b, p) => Math.abs(p[a.id][0] - p[b.id][0]) < (a.w + b.w) / 2 && Math.abs(p[a.id][1] - p[b.id][1]) < (a.h + b.h) / 2;

/** Ideas in groups, as they come from reading: most links stay inside a group. */
function example(n) {
  const nodes = [...Array(n)].map((_, i) => ({ id: `idea ${i}`, w: 90 + (i * 37) % 70, h: 50 + (i % 3) * 19 }));
  const edges = nodes.slice(1).map((m, i) => ({ from: m.id, to: `idea ${i % 9 === 8 ? (i * 7) % (i + 1) : i - (i % 9)}` })).filter(e => e.from !== e.to);
  return [nodes, edges];
}

for (const n of [1, 2, 12, 60, 200]) {
  test(`${n} marks have room and links are short`, () => {
    const [nodes, edges] = example(n), start = performance.now(), p = layout(nodes, edges);
    const took = performance.now() - start;
    assert.equal(Object.keys(p).length, n);
    assert.ok(Object.values(p).flat().every(Number.isFinite));
    const bad = nodes.flatMap((a, i) => nodes.slice(i + 1).filter(b => overlap(a, b, p)));
    assert.equal(bad.length, 0);
    assert.ok(took < 3000, `${took} ms`);
    if (n < 12) return;
    const length = (a, b) => Math.hypot(p[a][0] - p[b][0], p[a][1] - p[b][1]);
    const mean = l => l.reduce((s, v) => s + v, 0) / l.length;
    const linked = mean(edges.map(e => length(e.from, e.to))), any = mean(nodes.flatMap((a, i) => nodes.slice(i + 1).map(b => length(a.id, b.id))));
    assert.ok(linked < 0.6 * any, `linked ones are near each other: ${linked} against ${any}`);
  });
}

test("the same map gives the same picture", () => {
  assert.deepEqual(layout(...example(40)), layout(...example(40)));
});

test("what has a place keeps it, and a new idea lands beside its neighbour", () => {
  const [nodes, edges] = example(30), before = layout(nodes, edges);
  const fresh = { id: "new", w: 100, h: 60 };
  const after = layout([...nodes, fresh], [...edges, { from: "new", to: "idea 4" }], before);
  for (const n of nodes) assert.deepEqual(after[n.id], before[n.id]);
  assert.ok(Math.hypot(after.new[0] - before["idea 4"][0], after.new[1] - before["idea 4"][1]) < 700);
  assert.ok(nodes.every(n => !overlap(n, fresh, after)));
});
