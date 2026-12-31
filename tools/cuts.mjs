// Measures on real papers whether the gaps for comments open cleanly: node tools/cuts.mjs <folder of PDFs>
// Every line of every page is cut once, as if a comment stood below it. It counts the words of which one end would move
// without the other, and the letters that a cut goes through. Run it before and after a change of web/gaps.js.
import { resolve } from "node:path";
import { trial } from "./trial.mjs";

const folder = resolve(process.argv.splice(2, 1)[0] ?? ".");
await trial(async ({ page, run, check, base }) => {
  const project = run(["open", folder, "--no-window"]).match(/projects\/\S+/)[0];
  await page.go(`${base}/read/${project}`);
  await page.until("the papers", `document.querySelector(".textLayer span")`);
  const papers = await page.js(`return (await import("/web/references/state.js")).papers().map(p => p.path)`), sum = { cuts: 0, torn: 0, through: 0 };
  for (const path of papers) {
    const found = await page.js(`const { pdfOf, cutOf } = await import("/web/pdfs.js"), { inkOf, layOut } = await import("/web/gaps.js");
      const pdf = await pdfOf(${JSON.stringify(path)}), said = []; let cuts = 0, torn = 0, through = 0;
      for (let n = 1; n <= pdf.numPages; n++) {
        const sheet = await pdf.getPage(n), whole = sheet.getViewport({ scale: 1 }), view = sheet.getViewport({ scale: 900 / whole.width }), canvas = document.createElement("canvas");
        [canvas.width, canvas.height] = [Math.round(view.width), Math.round(view.height)];
        const context = canvas.getContext("2d", { willReadFrequently: true });
        await sheet.render({ canvas, canvasContext: context, viewport: view }).promise;
        const ink = inkOf(context.getImageData(0, 0, canvas.width, canvas.height));
        const lines = (await sheet.getTextContent()).items.filter(i => i.str?.trim() && Math.abs(i.transform[1]) < 0.01 && i.width > 0).map(i => {
          const [x, y] = whole.convertToViewportPoint(i.transform[4], i.transform[5]), tall = Math.hypot(i.transform[2], i.transform[3]);
          return { words: i.str, box: [x / whole.width, (y - 0.75 * tall) / whole.height, (x + i.width) / whole.width, (y + 0.1 * tall) / whole.height] };
        }).filter(({ box }) => box.every(v => v >= 0 && v <= 1));
        for (const { words, box } of lines) {
          if (box[2] - box[0] < 0.1) continue;
          const cut = await cutOf(${JSON.stringify(path)}, n, box), { shift } = layOut([{ cut, room: 0.1 }]);
          cuts++;
          for (const o of lines) {
            const y = (o.box[1] + o.box[3]) / 2;
            if (shift(o.box[0] + 0.001, y) !== shift(o.box[2] - 0.001, y)) { torn++; said.push("page " + n + ", below «" + words.slice(0, 40) + "»: tears «" + o.words.slice(0, 40) + "»"); }
          }
          let letters = 0;
          for (const [a, b, at] of cut.strips) {
            const y = Math.round(at * ink.height);
            for (let x = Math.round(a * ink.width); y > 0 && y < ink.height && x < Math.round(b * ink.width); x++) letters += ink.dark(x, y - 1, x + 1, y) && ink.dark(x, y, x + 1, y + 1) ? 1 : 0;
          }
          if (letters) through++;
          if (letters > 20) said.push("page " + n + ", below «" + words.slice(0, 40) + "»: goes through " + letters + " points of ink");
        }
      }
      return { cuts, torn, through, said };`);
    console.log(`${path}: ${found.cuts} cuts, ${found.torn} torn words, ${found.through} cuts touch a letter`);
    found.said.forEach(s => console.log(`    ${s}`));
    for (const k in sum) sum[k] += found[k];
  }
  check(`${sum.cuts} cuts, ${sum.torn} torn words, ${sum.through} cuts touch a letter`, sum.cuts > 0);
});
