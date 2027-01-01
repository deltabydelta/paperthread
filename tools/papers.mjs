// Tests what a reader does with the pages of papers, in a real browser without a window: comments between the lines, linked
// sentences, several papers at once, the pen, and another PDF for a paper. Usage: node tools/papers.mjs [folder for pictures]
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "./chrome.mjs";
import { pdf } from "./sample.mjs";
import { COMMAND, SHIFT, trial } from "./trial.mjs";

const LEFT = ["Pressure in a tree of tubes", "We measured the pressure in every", "tube of a tree that was made of glass.", "The thin tubes held most of it.", "Then the pump was set to a pulse.",
  "The loss grew by one fifth with it.", "Nobody had measured this before.", "The tree had nine orders of tubes.", "Each order was half as wide as the", "one before it, and twice as many."];
const RIGHT = ["Limits of this work", "All of the tubes were stiff, so they", "did not widen when the pulse came.", "A real vessel would give way a little.", "The water had no cells in it.",
  "Blood is thicker at a slow flow.", "We therefore cannot say how large", "the loss would be in a living lung.", "The next tree will be made of rubber", "and will be filled with blood."];
/** A page with two columns and a line over both of them at the bottom. `down` moves everything, as in another edition. */
const columns = (down = 0, ...above) => [...above.map((t, i) => [60, 780 - 18 * i, t]), ...LEFT.map((t, i) => [60, 760 - down - 18 * i, t]), ...RIGHT.map((t, i) => [320, 760 - down - 18 * i, t]),
  [60, 520 - down, "This line goes over both of the columns and stands far below the text of each of them."]];
const sentences = (name, n) => Array.from({ length: 30 }, (_, i) => [70, 760 - 22 * i, `${name}, page ${n + 1}: this is sentence number ${i + 1} about tubes.`]);
const plain = name => pdf([0, 1, 2].map(n => sentences(name, n)));

await trial(async ({ page, run, check, home, folderOf, base, mouse, pull, press, pressAt, pressRight, at, type, write, mark, choose }) => {
  const shown = (words, n = 0) => `document.querySelectorAll(".pane")[${n}]?.querySelector(".textLayer")?.textContent.includes(${JSON.stringify(words)})`;
  const boxOf = words => page.js(`const s = [...document.querySelectorAll(".textLayer span")].find(s => s.textContent.includes(${JSON.stringify(words)})).getBoundingClientRect(); return [s.left, s.top, s.right, s.bottom]`);
  const comment = async (words, text) => {
    await mark(words);
    await type("i", COMMAND);
    await page.until("the box of a comment", `document.querySelector(".remark textarea") && document.activeElement === document.querySelector(".remark textarea")`);
    await write(text);
  };
  const settled = `!document.querySelector(".remark[data-writing]")`;

  // ---------------------------------------------------------------- a comment between the lines
  const tree = join(home, "Tree 2021.pdf");
  writeFileSync(tree, pdf([columns(), sentences("Tree", 1)]));
  const paper = run(["open", tree, "--no-window"]);
  await page.go(`${base}/read/${paper}`);
  await page.until("the paper", shown("Limits of this work"));
  const [, line, , lineEnd] = await boxOf("The thin tubes held most"), [, next] = await boxOf("Then the pump was set"), [, other] = await boxOf("The water had no cells"), [, across] = await boxOf("This line goes over both");
  await comment("tubes held most of it", "So the thin ones decide.");
  await write("\n");
  await type("Enter", SHIFT);
  await write("The wide ones hardly count.");
  await sleep(300);
  const remark = () => page.js(`const r = document.querySelector(".remark").getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]`);
  await type("Enter");
  await page.until("the comment on the page", `document.querySelector(".remark-words") && ${settled}`);
  await sleep(400);
  const box = await remark(), [, moved] = await boxOf("Then the pump was set");
  check("a comment stands right below its line", box[1] >= lineEnd - 3 && box[1] - lineEnd < 20 && Math.abs((await boxOf("The thin tubes held most"))[1] - line) < 1);
  check("the column opens for it", moved - next > box[3] - box[1] && moved > box[3]);
  check("the other column stays", Math.abs((await boxOf("The water had no cells"))[1] - other) < 1);
  check("a line over both columns makes room too", Math.abs((await boxOf("This line goes over both"))[1] - across - (moved - next)) < 1.5);
  check("it has the width of its column", box[2] < (await boxOf("The water had no cells"))[0]);
  check("the picture of the page has moved with its text", await page.js(`const c = document.querySelector(".composed"), b = c.getBoundingClientRect(), context = c.getContext("2d");
    const ink = (x0, y0, x1, y1) => { const k = c.width / b.width, d = context.getImageData((x0 - b.left) * k, (y0 - b.top) * k, (x1 - x0) * k, (y1 - y0) * k).data; let n = 0; for (let i = 0; i < d.length; i += 4) n += d[i] < 128; return n / (d.length / 4); };
    const span = [...document.querySelectorAll(".textLayer span")].find(s => s.textContent.includes("Then the pump was set")).getBoundingClientRect(), gap = document.querySelector(".remark").getBoundingClientRect();
    return ink(span.left, span.top, span.right, span.bottom) > 0.04 && ink(gap.left, gap.top, gap.right, gap.bottom) === 0`));
  await page.picture("p1-comment");
  /** What Command and C copies. The clipboard of the person who runs this is left alone. */
  const copied = async () => {
    await page.js(`navigator.clipboard.writeText = async text => { window.copied = text; }`);
    await type("c", COMMAND);
    return page.js(`return window.copied`);
  };
  const place = async words => { await mark(words); return copied(); };
  check("words below the gap can still be marked", await place("Then the pump was set") === "Then the pump was set");
  // a hand that is not exact: it begins in the white before a word, and ends at the edge of the next one
  const [x0, y0, x1, y1] = await boxOf("The tree had nine orders"), letter = (x1 - x0) / "The tree had nine orders of tubes.".length;
  await pull([x0 - 5, y0 + 4], [x0 + 40, y0 + 6], [x0 + 13.6 * letter, y1 - 4]);
  check("a word that the hand only touches is not marked", await copied() === "The tree had");
  await pull([x0 + 5 * letter, y0 + 4], [x0 + 40, y0 + 30], [x0 + 3 * letter, y1 + 9]);
  check("words over a line end are marked as one reads them", await copied() === "tree had nine orders of tubes. Each");
  const clicks = async (n, x, y) => { for (let k = 1; k <= n; k++) for (const kind of ["mousePressed", "mouseReleased"]) await page.send("Input.dispatchMouseEvent", { type: kind, x, y, button: "left", buttons: 1, clickCount: k }); await sleep(100); };
  await clicks(2, x0 + 6 * letter, y0 + 6);
  check("two clicks mark a word", await copied() === "tree");
  await clicks(3, x0 + 6 * letter, y0 + 6);
  check("three clicks mark a sentence", await copied() === "The tree had nine orders of tubes.");
  await page.send("Input.dispatchMouseEvent", { type: "mousePressed", x: x0 + 6 * letter, y: y1 + 8, button: "left", buttons: 1, clickCount: 1, modifiers: SHIFT });
  await page.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x0 + 6 * letter, y: y1 + 8, button: "left", buttons: 1, clickCount: 1, modifiers: SHIFT });
  await sleep(100);
  check("a click with Shift marks on to there", await copied() === "The tree had nine orders of tubes. Each order");
  await pressAt(x0 + 6 * letter, y0 + 6);
  check("a click lets the words go", await page.js(`return !document.querySelector(".marking")`));

  check("the helper reads it with the words that it is about", run(["notes", paper]).includes("So the thin ones decide."));

  await page.go(`${base}/read/${paper}`);
  await page.until("the comment after a new start", `document.querySelector(".remark-words")?.textContent.includes("The wide ones hardly count.") && document.querySelector(".composed")`);
  await comment("Blood is thicker at a slow", "Not at these speeds.");
  await pressAt(...(await boxOf("Limits of this work")).slice(0, 2).map(v => v + 5));
  await page.until("a comment that was left with a click", `document.querySelectorAll(".remark-words").length === 2 && ${settled}`);
  check("a click elsewhere keeps the words", await page.js(`return [...document.querySelectorAll(".remark-words")].some(p => p.textContent === "Not at these speeds.")`));
  await comment("Nobody had measured this", "An idea that I give up");
  await page.js(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", keyCode: 229, isComposing: true, bubbles: true, cancelable: true }))`);
  check("an Esc that only gives up a word, as when writing Chinese, leaves the comment", await page.js(`return document.activeElement.value === "An idea that I give up"`));
  await type("Escape");
  await page.until("no third comment", `document.querySelectorAll(".remark").length === 2`);
  check("Escape gives up a new comment", true);
  await sleep(300);
  // a comment on a sentence that already has moved
  await comment("Each order was half as wide", "Murray's law would say 0.79.");
  check("the button Save names its keys", await page.js(`return document.querySelector(".remark form kbd").textContent`) === (process.platform === "darwin" ? "⌘ Enter" : "Ctrl Enter"));
  await type("Enter", COMMAND);
  await page.until("three comments", `document.querySelectorAll(".remark-words").length === 3 && ${settled}`);
  await sleep(400);
  const [, orderTop, , orderEnd] = await boxOf("Each order was half as wide"), third = await page.js(`return [...document.querySelectorAll(".remark")].find(r => r.textContent.includes("Murray")).getBoundingClientRect().top`);
  check("a comment below another one finds its line too", third >= orderEnd - 3 && third - orderEnd < 20 && orderTop > 0);
  await page.picture("p2-comments");
  await page.js(`[...document.querySelectorAll(".remark")].find(r => r.textContent.includes("Murray")).querySelector(".remark-words").click()`);
  await page.until("the box again", `document.activeElement === document.querySelector(".remark textarea")`);
  await page.js(`document.activeElement.select()`);
  await write("Murray's law would say 0.79, not 0.5.");
  await type("Enter");
  await page.until("the new words", `[...document.querySelectorAll(".remark-words")].some(p => p.textContent.endsWith("not 0.5."))`);
  check("a comment can be changed in its place", run(["notes", paper]).includes("not 0.5."));
  await page.js(`document.querySelector('#side-tabs [value="comments"]').click()`);
  check("all comments stand in one list", await page.js(`return document.querySelectorAll("#comments .remark-row").length`) === 3);
  await page.picture("p3-list");

  // ---------------------------------------------------------------- the answer of the helper below a comment
  await page.js(`document.querySelector('#side-tabs [value="notes"]').click()`);
  const answered = (comment, verdict, text, quote) => run(["answer", paper], { comment, verdict, points: [{ text, quotes: [quote] }] });
  answered("c1", "partly", "The thin tubes held most of it. How much the wide ones held is not said.", "The thin tubes held most of it.");
  const answer = `document.querySelector(".pane .remark .answer")`;
  await page.until("the answer on the page", answer);
  await sleep(400);
  check("the answer stands below the words of the comment, which stay as they were", await page.js(`const words = ${answer}.closest(".remark").querySelector(".remark-words"), a = ${answer};
    return words.textContent.endsWith("The wide ones hardly count.") && a.getBoundingClientRect().top >= words.getBoundingClientRect().bottom && a.querySelector(".verdict").textContent === "Partly correct" && a.textContent.includes("is not said.")`));
  const [, , , cardEnd] = await page.js(`const r = ${answer}.closest(".remark").getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]`);
  check("the page makes room for it", (await boxOf("Then the pump was set"))[1] > cardEnd);
  check("a dot tells of it on the part with the comments", await page.js(`return "news" in document.querySelector('#side-tabs [value="comments"]').dataset`));
  await page.picture("p3a-answer");
  const proof = () => page.js(`return document.querySelectorAll(".marks .evidence.on").length`);
  const unlit = await proof();
  await page.js(`${answer}.querySelector(".link").click()`);
  await sleep(300);
  const isLit = await proof();
  await page.picture("p3b-proof");
  await type("Escape");
  await sleep(100);
  check("its link lights the sentence in the paper, and Esc lets it go", unlit === 0 && isLit > 0 && await proof() === 0);
  // the helper calls a comment by its name, so the name stands beside the words and is a link in the conversation
  run(["reply", paper], "Only c1 holds in part. C1 and c9 are no comments.");
  await page.js(`document.querySelector('#side-tabs [value="conversation"]').click()`);
  await page.until("the name of the comment in the conversation", `document.querySelector("#lines .to-note")`);
  await page.js(`document.querySelector(".pane .scroller").scrollTop = 1e6`);
  await sleep(300);
  const gone = await page.js(`return document.querySelector(".pane .remark").getBoundingClientRect().bottom`);
  check("the name of a comment in the conversation is a link, and nothing else is", await page.js(`return [...document.querySelectorAll("#lines .to-note")].map(b => b.textContent).join()`) === "c1" && gone < 100);
  await page.js(`document.querySelector("#lines .to-note").click()`);
  await sleep(900);
  check("it leads to the comment, which shows the same name", await page.js(`const r = document.querySelector(".pane .remark"); return r.getBoundingClientRect().top > 100 && r.querySelector(".note-name").textContent === "c1"`));
  await page.picture("p3d-name");
  await page.js(`document.querySelector('#side-tabs [value="comments"]').click()`);
  check("the list of comments has it too", await page.js(`return document.querySelector("#comments .answer .verdict").textContent`) === "Partly correct");
  await page.picture("p3c-list");
  await page.js(`${answer}.closest(".remark").querySelector(".remark-words").click()`);
  await page.until("the box of the first comment", `document.activeElement === document.querySelector(".remark textarea")`);
  await page.js(`document.activeElement.select()`);
  await write("The thin ones hold most.");
  await type("Enter");
  await page.until("a word that the answer is older", `${settled} && ${answer}?.textContent.includes("before you changed")`);
  check("an answer to earlier words says so", true);
  await page.js(`${answer}.querySelector(".close").click()`);
  await page.until("no answer", `!${answer}`);
  await sleep(500);
  const left = await page.js(`return [document.querySelector(".remark-words").textContent, document.querySelector("#undo").title]`);
  check(`the answer can be removed, and the comment stays (${left.join(" | ")})`, left[0] === "The thin ones hold most." && left[1].includes("the removal of an answer"));
  await page.click("#undo");
  await page.until("the answer again", answer);
  await page.click("#undo");
  await page.until("the earlier words", `document.querySelector(".remark-words").textContent.endsWith("hardly count.")`);
  check("undo brings it back, and it fits the earlier words again", await page.js(`return !${answer}.textContent.includes("before you changed")`));

  await page.js(`[...document.querySelectorAll("#comments button")].find(b => b.textContent === "Fold all on the pages").click()`);
  await sleep(400);
  check("folded comments take one line", await page.js(`return [...document.querySelectorAll(".remark")].every(r => r.classList.contains("folded") && r.offsetHeight < 34)`));
  await page.js(`[...document.querySelectorAll("#comments button")].find(b => b.textContent === "Unfold all on the pages").click()`);
  const removeOf = words => page.js(`const b = [...document.querySelectorAll(".remark")].find(r => r.textContent.includes(${JSON.stringify(words)})).querySelectorAll(".remark-tools button")[2]; b.click()`);
  const removing = () => page.js(`return [...document.querySelectorAll(".remark-tools button")].map(b => b.textContent).filter(t => t.includes("emove")).join()`);
  await removeOf("not 0.5.");
  const asks = await removing();
  await type("Escape");
  check("Esc takes the question back whether to remove it", asks.includes("Yes, remove it") && !(await removing()).includes("Yes"));
  await removeOf("not 0.5."); await removeOf("not 0.5.");
  await page.until("two comments", `document.querySelectorAll(".remark").length === 2 && document.querySelectorAll("#comments .remark-row").length === 2`);
  check("a comment can be removed, after a second press", !run(["notes", paper]).includes("Murray"));

  // ---------------------------------------------------------------- the pen
  await sleep(500);
  const under = await boxOf("The tree had nine orders");
  await page.click("#edit");
  await sleep(200);
  check("the page stays where it is when the pen is taken", Math.abs((await boxOf("The tree had nine orders"))[1] - under[1]) < 1);
  await pull([under[0], under[3] + 2], [under[0] + 60, under[3] + 4], [under[0] + 150, under[3] + 2]);
  await page.until("a line of the pen", `document.querySelectorAll(".ink path").length === 1 && !document.querySelector("#hand path")`);
  const inkTop = () => page.js(`return document.querySelector(".ink path").getBoundingClientRect().top`);
  check("a line stays where it was drawn", Math.abs(await inkTop() - under[3] - 2) < 4);
  await pull([under[0], under[3] + 30], [under[0] + 60, under[3] + 60]);
  await page.until("two lines", `document.querySelectorAll(".ink path").length === 2`);
  await page.click("#undo");
  await page.until("one line", `document.querySelectorAll(".ink path").length === 1`);
  await page.picture("p4-pen");
  await clicks(2, under[0] + 60, under[3] - 6);
  await page.until("two dots of the pen", `document.querySelectorAll(".ink path").length === 3`);
  check("writing marks no words, also not two quick dots", await page.js(`return !document.querySelector(".marking")`));
  await page.click("#undo");
  await page.click("#undo");
  await page.until("the one line", `document.querySelectorAll(".ink path").length === 1`);
  await page.click("#edit");
  const before = await inkTop(), shiftOf = async () => (await boxOf("The tree had nine orders"))[3] - under[3];
  await page.js(`[...document.querySelectorAll(".remark")].find(r => r.textContent.includes("thin ones")).querySelectorAll(".remark-tools button")[1].click()`);
  await sleep(400);
  check("ink moves with the words when a gap closes", Math.abs(await inkTop() - before - await shiftOf()) < 2 && await shiftOf() < -5);
  await page.click("#edit");
  await page.js(`[...document.querySelectorAll("#edit-bar button")].find(b => b.textContent === "Eraser").click()`);
  const now = await boxOf("The tree had nine orders");
  await pull([now[0] + 60, now[3] - 12], [now[0] + 60, now[3] + 14]);
  await page.until("no line", `document.querySelectorAll(".ink path").length === 0`);
  check("the eraser takes a line away", true);
  await page.click("#edit");

  // ---------------------------------------------------------------- the other tools of the edit mode
  const has = (selector, n) => `document.querySelectorAll(${JSON.stringify(selector)}).length === ${n}`;
  const sweep = async words => { const [x0, y0, x1, y1] = await boxOf(words), y = (y0 + y1) / 2; await pull([x0 + 2, y], [(x0 + x1) / 2, y], [x1 - 2, y]); };
  const take = name => page.js(`[...document.querySelectorAll("#edit-bar button")].find(b => (b.ariaLabel ?? b.textContent) === ${JSON.stringify(name)}).click()`);
  const rectOf = (selector, n = 0) => page.js(`const b = document.querySelectorAll(${JSON.stringify(selector)})[${n}].getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom]`);
  const [remarksBefore, rowBefore] = [await page.js(`return document.querySelectorAll(".remark").length`), await boxOf("Nobody had measured")];
  await page.click("#edit");
  const [barLeft, barTop, barRight] = await rectOf("#edit-bar"), [mainLeft, , mainRight, mainBottom] = await rectOf(".paper > .bar");
  check("the edit mode has a line of its own below the bar", Math.abs(barTop - mainBottom) < 1.5 && barLeft === mainLeft && barRight === mainRight
    && await page.js(`return [...document.querySelectorAll("#edit-bar .together button")].map(b => b.textContent).join()`) === "Pen,Highlighter,Text,Eraser");
  await page.size(900, 900);
  await sleep(300);
  check("in a narrow pane everything of it can still be reached", await page.js(`const bar = document.querySelector("#edit-bar"), end = bar.getBoundingClientRect().right; return bar.getBoundingClientRect().width < 560 && [...bar.querySelectorAll("button")].every(b => b.getBoundingClientRect().right <= end && b.getBoundingClientRect().width > 20)`));
  await page.picture("p4a-narrow");
  await page.size(1440, 900);
  await sleep(300);
  await take("Highlighter");
  await sweep("Nobody had measured");
  await page.until("highlighted words", `${has(".felts i", 1)} && !document.querySelector(".marking i")`);
  const felt = await rectOf(".felts i"), words = await boxOf("Nobody had measured");
  check("the highlighter colors the words that the hand went over", Math.abs(felt[0] - words[0]) < 4 && Math.abs(felt[2] - words[2]) < 6 && felt[1] < (words[1] + words[3]) / 2 && felt[3] > (words[1] + words[3]) / 2);
  check("it leaves no comment, no link and no question behind", await page.js(`return document.querySelectorAll(".remark").length`) === remarksBefore && await page.js(`return !document.querySelector(".menu:not([hidden])") && [...document.querySelectorAll(".knob")].every(k => k.hidden)`));
  await take("Pink");
  await sweep("We therefore cannot say");
  await page.until("a second highlight", has(".felts i", 2));
  const colorOf = (selector, n = 0) => page.js(`return getComputedStyle(document.querySelectorAll(${JSON.stringify(selector)})[${n}]).backgroundColor`);
  check("the reader chooses the color", await colorOf(".felts i", 0) !== await colorOf(".felts i", 1));
  await page.click("#undo");
  await page.until("one highlight", has(".felts i", 1));
  await page.click("#redo");
  await page.until("both highlights", has(".felts i", 2));

  await take("Text");
  await take("Red");
  const free = [words[0] + 30, (await boxOf("This line goes over both"))[3] + 60];
  await pressAt(...free);
  await page.until("a box on the page", `document.activeElement.matches(".typing textarea")`);
  await write("Ask the lab");
  await type("Enter", SHIFT);
  await write("about the glass");
  await page.picture("p4b-edit");
  await type("Enter");
  await page.until("typed words", `${has(".typed", 1)} && ${has(".typing", 0)}`);
  const typed = await rectOf(".typed");
  check("words can be typed where the reader clicks", await page.js(`return document.querySelector(".typed").textContent`) === "Ask the lab\nabout the glass" && Math.abs(typed[0] - free[0]) < 3 && typed[1] < free[1] && typed[3] > free[1]);
  await pressAt(typed[0] + 10, typed[1] + 8);
  await page.until("the box with the words", `document.activeElement.matches(".typing textarea") && document.activeElement.value.startsWith("Ask the lab")`);
  await type("Escape");
  check("Esc leaves typed words as they were, and the edit mode stays", await page.js(`return ${has(".typing", 0)} && !document.querySelector(".typed").hidden && document.body.classList.contains("editing")`));
  await pressAt(typed[0] + 10, typed[1] + 8);
  await page.js(`document.activeElement.value = "Ask Kim"`);
  await pressAt(free[0] + 200, free[1] + 60);
  await page.until("the other words", `document.querySelector(".typed")?.textContent === "Ask Kim" && ${has(".typing", 0)}`);
  check("a click beside the box saves it, and opens no other", true);
  await page.click("#undo");
  await page.until("the words before", `document.querySelector(".typed").textContent.startsWith("Ask the lab")`);
  await page.picture("p4c-marks");
  check("the helper is told what was highlighted and typed", ["They highlighted, on", "They typed on"].every(t => run(["notes", paper]).includes(t)));

  await take("Eraser");
  await pull([typed[0] + 5, typed[1] - 4], [typed[0] + 8, typed[3] + 4]);
  await page.until("no typed words", has(".typed", 0));
  await pull([words[0] + 30, words[1] - 4], [words[0] + 30, words[3] + 4]);
  await page.until("one highlight less", has(".felts i", 1));
  check("the eraser takes highlights and typed words away", true);
  await take("Done");
  check("Done ends the edit mode, and the page is where it was", await page.js(`return document.querySelector("#edit-bar").hidden`) && Math.abs((await boxOf("Nobody had measured"))[1] - rowBefore[1]) < 1);
  await mark("measured this before");
  await sleep(300);
  check("in the reading mode marked words are only marked", await page.js(`return ${has(".felts i", 1)} && !!document.querySelector(".marking i")`));
  await type("h");
  await page.until("words highlighted with a key", `${has(".felts i", 2)} && !document.querySelector(".marking i")`);
  check("the key H highlights them at once, without the edit mode", await page.js(`return !document.body.classList.contains("editing")`));
  await page.click("#undo");
  await page.until("the highlight is gone", has(".felts i", 1));
  await type("h");
  const isTaken = await page.js(`return document.body.classList.contains("editing") && document.body.dataset.tool === "highlighter"`);
  await sweep("We therefore cannot say");
  await page.until("a highlight over the other", has(".felts i", 2));
  await take("Eraser");
  await sweep("We therefore cannot say");
  await page.until("both are gone", has(".felts i", 0));
  check("without marked words the key takes the highlighter", isTaken);
  await type("Escape");

  // ---------------------------------------------------------------- another PDF for the paper
  const full = pdf([columns(40, "The full text, with a page more than before"), sentences("Tree", 1), sentences("Appendix", 2)]);
  writeFileSync(join(home, "full.pdf"), full, "latin1");
  await page.js(`const { replacePdf } = await import("/web/references/state.js"); await replacePdf(${JSON.stringify(paper)}, new File([Uint8Array.from(atob("${Buffer.from(full, "latin1").toString("base64")}"), c => c.charCodeAt(0))], "Tree, full text.pdf"))`);
  await page.until("the full text", `${shown("The full text, with a page more")} && document.querySelectorAll(".remark").length === 2 && document.querySelector(".composed")`);
  check("the reader hears what became of the marks", await page.js(`return document.querySelector("#says").textContent.includes("3 marks moved to the same words in it.")`));
  await sleep(600);
  const said = await page.js(`const m = document.querySelector(".marks .said").getBoundingClientRect(); return m.top + m.height / 2`), [, top, , bottom] = await boxOf("The thin tubes held most");
  check("a comment has moved to the same words", said > top - 2 && said < bottom + 4);
  await page.picture("p5-full-text");
  await page.js(`[...document.querySelectorAll("#notice button")].find(b => b.textContent === "Take the old PDF back").click()`);
  await page.until("the old text", `${shown("Limits of this work")} && !${shown("The full text, with a page more")} && document.querySelector("#says").textContent.includes("old PDF again")`);
  check("the old PDF can come back", await page.js(`return document.querySelectorAll(".page").length`) === 2);

  // ---------------------------------------------------------------- several papers and the links between them
  const names = ["Alpha 2001", "Beta 2002", "Gamma 2003", "Delta 2004", "Epsilon 2005"], folder = folderOf("Links", { "x.pdf": ["A paper that only makes the folder, with some words"] });
  for (const name of names) writeFileSync(join(folder, `${name}.pdf`), plain(name));
  const project = run(["open", folder, "--no-window"]).match(/projects\/\S+/)[0];
  await page.js(`localStorage.clear()`);
  await page.go(`${base}/read/${project}`);
  await page.until("the first paper of the project", shown("Alpha 2001, page 1"));
  const panes = () => page.js(`return [...document.querySelectorAll(".pane")].map(p => p.querySelector(".pane-head span")?.textContent ?? "one").join()`), row = name => `[...document.querySelectorAll(".row")].find(r => r.querySelector(".name").firstChild.textContent === ${JSON.stringify(name)})`;
  await page.click("#papers");
  await page.click("#alone");
  await page.until("the column of papers", `document.querySelectorAll(".row").length === 6`);
  await page.js(`${row("Beta 2002")}.querySelector(".beside").click()`);
  await page.until("two papers", `${shown("Beta 2002, page 1", 1)} && document.querySelectorAll(".pane").length === 2`);
  check("a paper can stand beside another one", await panes() === "Alpha 2001,Beta 2002");
  await sleep(500);
  const word = (n, words) => page.js(`const s = [...document.querySelectorAll(".pane")[${n}].querySelectorAll(".textLayer span")].find(s => s.textContent.includes(${JSON.stringify(words)})).getBoundingClientRect(); return [s.left + 60, s.top + s.height / 2]`);
  const lines = n => `document.querySelectorAll("#bridges path").length === ${n}`;
  // with the knob
  await mark("Alpha 2001, page 1: this is sentence number 3");
  await page.until("the knob", `!document.querySelector(".knob").hidden`);
  await pull(await at(".knob"), await word(1, "sentence number 5 "), await word(1, "sentence number 6 "));
  await page.until("a line between both sentences", lines(1));
  check("pulling the knob links two sentences", run(["notes", project]).includes("sentence number 6"));
  await page.picture("p6-linked");
  // with the menu and a click
  const [x, y] = await mark("Alpha 2001, page 1: this is sentence number 9");
  await pressAt(x + 5, y + 4, "right");
  await choose("Link it to another sentence");
  await page.until("what to do next", `document.querySelector("#says").textContent.includes("Now click the other sentence")`);
  await pressAt(...await word(1, "sentence number 12 "));
  await page.until("a second line", lines(2));
  check("a click on the other sentence links too", await page.js(`return document.querySelector("#notice").hidden && !document.body.classList.contains("linking")`));
  // with the keys, given up once and then made and taken back
  const waits = `document.querySelector("#says").textContent.includes("Now click the other sentence")`;
  const [tenX, tenY] = await mark("Alpha 2001, page 1: this is sentence number 10");
  await pressAt(tenX + 5, tenY + 4, "right");
  check("the menu names the keys", await page.js(`return [...document.querySelectorAll(".menu button")].map(b => b.textContent).join()`) .then(t => ["I", "L", "J"].every(k => t.includes(process.platform === "darwin" ? `(⌘${k})` : `(Ctrl+${k})`))));
  await type("Escape");
  await type("l", COMMAND);
  await page.until("the link that waits", waits);
  await type("Escape");
  check("Esc gives up a link that waits", !await page.js(`return ${waits} || document.body.classList.contains("linking")`));
  await mark("Alpha 2001, page 1: this is sentence number 10");
  await type("l", COMMAND);
  await page.until("the link that waits again", waits);
  await pressAt(...await word(1, "sentence number 10 "));
  await page.until("a line made with the keys", lines(3));
  check("Command and L links the marked words, and Command and Z takes that back", true);
  await type("z", COMMAND);
  await page.until("two lines", lines(2));
  // with the pen
  await page.click("#edit");
  await pull(await word(0, "sentence number 15 "), await word(0, "sentence number 14 "), await word(1, "sentence number 14 "), await word(1, "sentence number 16 "));
  await page.until("a third line", lines(3));
  check("a line of the pen from paper to paper links, and leaves no ink", await page.js(`return document.querySelectorAll(".ink path").length`) === 0);
  await page.click("#edit");

  // taking a link away, and taking that back
  const says = text => `document.querySelector("#says").textContent.includes(${JSON.stringify(text)})`, disabled = id => page.js(`return document.querySelector("#${id}").disabled`);
  await page.click("#undo");
  await page.until("two lines", lines(2));
  await page.click("#redo");
  await page.until("three lines", `${lines(3)} && ${says("Done again: the new link")}`);
  check("a link can be undone and done again", await disabled("redo") && !await disabled("undo"));
  const first = await word(0, "sentence number 3 ");
  await pressAt(...first, "right");
  check("a right click on a linked sentence offers to remove the link", await page.js(`return [...document.querySelectorAll(".menu button")].map(b => b.textContent).join()`) === "Go to the linked sentence,Remove this link");
  await page.picture("p6b-remove");
  await choose("Remove this link");
  await page.until("two lines after the menu", lines(2));
  await type("z", COMMAND);
  await page.until("the link again", lines(3));
  await mark("Alpha 2001, page 1: this is sentence number 3");
  await pressAt(...first, "right");
  check("so it does while its words are marked", await page.js(`const all = [...document.querySelectorAll(".menu button")].map(b => b.textContent); return all.some(t => t.startsWith("Leave a comment")) && all.at(-1) === "Remove this link"`));
  await type("Escape");
  await page.js(`document.querySelector("#bridges path").dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: 700, clientY: 300 }))`);
  await choose("Remove this link");
  await page.until("two lines after a click on the line", lines(2));
  await type("z", COMMAND);
  await page.until("the link once more", lines(3));
  await type("z", COMMAND | SHIFT);
  await page.until("redo with the keys", lines(2));
  await page.click("#undo");
  await page.until("three lines again", lines(3));
  await page.js(`document.querySelector('#side-tabs [value="comments"]').click()`);
  await page.click(".both-ends .plain");
  await page.until("two lines after the list", `${lines(2)} && document.querySelectorAll(".both-ends").length === 2`);
  await page.click("#undo");
  await page.until("all three", lines(3));
  check("a link can be removed at its line and in the list, and every way can be undone", true);
  // the same words may be linked with more than one sentence
  await mark("Alpha 2001, page 1: this is sentence number 3");
  await pressAt(...first, "right");
  await choose("Link it to another sentence");
  const [endX, endY] = await word(1, "sentence number 20 ");
  await pull([endX, endY], [endX + 50, endY], [endX + 100, endY]);
  await page.until("four lines", lines(4));
  check("marked words can be the other end", await page.js(`return [...document.querySelectorAll(".both-ends q")].some(q => /^page 1: this is sentence\b/.test(q.textContent) || (q.textContent.includes("this is sentence") && !q.textContent.includes("about tubes") && !q.textContent.startsWith("Alpha")))`));
  await pressAt(...first, "right");
  const last = await page.js(`return [...document.querySelectorAll(".both-ends")].at(-1).querySelectorAll("q")[1].textContent`);
  await choose(`Remove the link to “${last}`);
  await page.until("the other three", lines(3));
  check("of two links at the same words the right one goes", await page.js(`return ![...document.querySelectorAll(".both-ends")].some(l => l.querySelectorAll("q")[1].textContent === ${JSON.stringify(last)})`));
  await page.js(`document.querySelector('#side-tabs [value="both"]').click()`);

  // Esc cancels what the hand is doing, one thing at a time
  const hold = async (...points) => { await mouse("mousePressed", ...points[0]); for (const p of points.slice(1)) await mouse("mouseMoved", ...p); };
  const letGo = async (...points) => { for (const p of points) await mouse("mouseMoved", ...p); await mouse("mouseReleased", ...points.at(-1)); await sleep(400); };
  const sentence = (n, k) => word(n, `sentence number ${k} `), isMarked = () => page.js(`return !!document.querySelector(".marking i")`);
  await hold(await sentence(0, 17), await sentence(0, 18));
  await page.until("words below the hand", `document.querySelector(".marking i")`);
  await type("Escape");
  await letGo(await sentence(0, 19), await sentence(0, 18));
  check("Esc in the middle of a drag marks nothing", !await isMarked());
  await mark("Alpha 2001, page 1: this is sentence number 17");
  await hold(await at(".knob"), await sentence(1, 12), await sentence(1, 13));
  await page.until("the line that is pulled", `document.querySelector("#hand .rope")`);
  await type("Escape");
  const isGone = await page.js(`return !document.querySelector("#hand .rope")`);
  await letGo(await sentence(1, 14), await sentence(1, 15));
  check("Esc gives up a link that is being pulled, and the words stay marked", isGone && await isMarked() && await page.js(`return ${lines(3)} && document.querySelectorAll(".both-ends").length === 3 && !document.querySelector("#hand .rope")`));
  await type("Escape");
  check("the next Esc lets the words go", !await isMarked());
  await page.click("#edit");
  await hold(await sentence(0, 17), await sentence(0, 18));
  await page.until("a line of the pen", `document.querySelector("#hand .trail")?.getAttribute("d")`);
  await type("Escape");
  await letGo(await sentence(0, 19), await sentence(0, 20));
  check("Esc drops the line that the pen is drawing, and the pen stays", await page.js(`return !document.querySelector(".ink path") && !document.querySelector("#hand .trail") && document.body.classList.contains("editing")`));
  await type("Escape");
  check("the next Esc puts the pen away", await page.js(`return !document.body.classList.contains("editing")`));

  // keys for what the buttons do
  const showsNow = () => page.js(`return document.querySelector("#side").dataset.shows + (document.querySelector("#desk").classList.contains("alone") ? " alone" : "")`), seenNow = [];
  for (const key of ["1", "4", "b", "2", "3"]) { await type(key, COMMAND); seenNow.push(await showsNow()); }
  check("the left side turns with Command and a number, and hides with Command and B", seenNow.join() === "notes,comments,comments alone,conversation,both");
  await type("k", COMMAND);
  await write("j and d are letters here");
  await type("d");
  check("in a box plain keys are only letters", await page.js(`return document.activeElement.id === "words" && document.activeElement.value.startsWith("j and d") && !document.body.classList.contains("editing")`));
  await type("d", COMMAND);
  const isPen = await page.js(`return document.body.classList.contains("editing")`);
  await type("d", COMMAND);
  check("Command and D takes the pen and puts it away", isPen && await page.js(`return !document.body.classList.contains("editing")`));
  await page.js(`const w = document.querySelector("#words"); w.value = ""; w.dispatchEvent(new Event("input")); w.blur()`);
  check("the title of a button names its key", await page.js(`return document.querySelector("#edit").title.endsWith(${JSON.stringify(process.platform === "darwin" ? "(⌘D)" : "(Ctrl+D)")})`));

  // the main source, a jump, and the way back
  const scrollOf = n => page.js(`return document.querySelectorAll(".pane .scroller")[${n}].scrollTop`), scroll = (n, to) => page.js(`document.querySelectorAll(".pane .scroller")[${n}].scrollTop = ${to}`);
  await page.js(`${row("Alpha 2001")}.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 1200, clientY: 200 }))`);
  await choose("Make it my main source");
  await page.until("its place", `document.querySelector(".pane .place")?.textContent === "1"`);
  await scroll(1, 1300);
  await sleep(300);
  const bridgeAt = (n, k) => page.js(`const m = document.querySelectorAll(".pane")[${n}].querySelectorAll(".marks .bridge")[${k}].getBoundingClientRect(); return [m.left + 30, m.top + m.height / 2]`);
  await pressAt(...await bridgeAt(0, 0));
  await page.until("the jump", `document.querySelectorAll(".pane .scroller")[1].scrollTop < 300 && ${lines(3)}`);
  check("a linked sentence leads to the other one", await page.js(`return document.querySelector("#back").innerText.trim() === "Back to main source" && !document.querySelector("#back").disabled`));
  await sleep(900);
  await page.picture("p7-jump");
  await page.click("#back");
  await page.until("the place before the jump", `Math.abs(document.querySelectorAll(".pane .scroller")[1].scrollTop - 1300) < 3 && document.querySelector("#back").disabled`);
  check("the way back leads to the exact place", Math.abs(await scrollOf(1) - 1300) < 3 && await panes() === "Alpha 2001,Beta 2002");

  // a link into a paper that is not on the screen
  const bridge = (from, to, n, m) => page.js(`const { change } = await import("/web/remarks/state.js");
    const end = async (paper, y) => (await change("sentence", { paper, page: 2, x: 0.3, y })).sentence;
    await change("bridge", { from: await end("papers/${from}", ${n}), to: await end("papers/${to}", ${m}) })`);
  await bridge("beta-2002", "gamma-2003", 0.2, 0.3);
  await bridge("gamma-2003", "delta-2004", 0.5, 0.3);
  await scroll(1, await page.js(`return document.querySelectorAll(".pane")[1].querySelectorAll(".page")[1].offsetTop`));
  await sleep(500);
  await pressAt(...await bridgeAt(1, 3));
  await page.until("the third paper", `${shown("Gamma 2003, page 1", 0)} || ${shown("Gamma 2003, page 1", 1)} || ${shown("Gamma 2003, page 1", 2)}`);
  await sleep(900);
  check("a link never takes the main source away, nor the paper it comes from", await panes() === "Alpha 2001,Beta 2002,Gamma 2003");
  await page.picture("p8-third");
  await pressAt(...await page.js(`const p = [...document.querySelectorAll(".pane")][2], m = [...p.querySelectorAll(".marks .bridge")].map(b => b.getBoundingClientRect()).find(b => b.top > p.getBoundingClientRect().top + 60 && b.bottom < innerHeight - 10); return m ? [m.left + 30, m.top + m.height / 2] : [0, 0]`));
  await sleep(900);
  await page.click("#back");
  await page.until("the two papers again", `document.querySelectorAll(".pane").length === 2 && ${shown("Alpha 2001", 0)} && ${shown("Beta 2002", 1)}`);
  check("the way back from there shows the papers as they were", await panes() === "Alpha 2001,Beta 2002");

  // three places
  for (const [name, item] of [["Gamma 2003", "Make it my second paper"], ["Delta 2004", "Make it my third paper"]]) {
    await page.js(`${row(name)}.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 1200, clientY: 200 }))`);
    await choose(item);
    await sleep(400);
  }
  check("the button names all places", await page.js(`return document.querySelector("#back").innerText.trim()`) === "Back to my papers");
  await page.click("#back");
  await page.until("the three papers", `document.querySelectorAll(".pane").length === 3 && ${shown("Delta 2004", 2)}`);
  check("three papers have their places", await panes() === "Alpha 2001,Gamma 2003,Delta 2004" && await page.js(`return [...document.querySelectorAll(".pane .place")].map(b => b.textContent).join("")`) === "123");
  const arranged = async () => page.js(`return [...document.querySelectorAll(".pane")].map(p => { const b = p.getBoundingClientRect(); return [Math.round(b.left / 100), Math.round(b.top / 100)].join(":"); }).join(" ")`), places = new Set();
  for (const how of ["row", "column", "large"]) { await page.js(`document.querySelector("#arrange [value=${how}]").click()`); await sleep(500); places.add(await arranged()); await page.picture(`p9-${how}`); }
  check("they stand beside each other, above each other, or one large and two small", places.size === 3);
  await page.go(`${base}/read/${project}`);
  await page.until("the three papers after a new start", `document.querySelectorAll(".pane").length === 3 && ${shown("Alpha 2001", 0)} && ${shown("Delta 2004", 2)}`);
  check("a reading begins with its places", await panes() === "Alpha 2001,Gamma 2003,Delta 2004");
  // evidence of a note does not take the main source away
  run(["add", project], { notes: [{ kind: "question", heading: "Which one?", points: [{ text: "This one.", quotes: [{ text: "Epsilon 2005, page 2: this is sentence number 20 about tubes", paper: "papers/epsilon-2005" }, { text: "Alpha 2001, page 1: this is sentence number 12 about tubes", paper: "papers/alpha-2001" }] }] }] });
  await page.until("the note", `document.querySelectorAll(".note").length === 1`);
  await page.click(".note .link");
  await page.until("its paper", `[...document.querySelectorAll(".pane-head span")].some(s => s.textContent === "Epsilon 2005") && document.querySelector(".marks .on")`);
  check("evidence takes no place of the main source", (await panes()).startsWith("Alpha 2001,") && await page.js(`return document.querySelectorAll(".pane").length`) === 3);
  await page.until("the thread to it", `document.querySelector("#thread").classList.contains("shown")`);
  await page.picture("p10-evidence");
  // the highlights of the notes can go, what the reader has made stays
  const lights = () => page.js(`const n = s => document.querySelectorAll(".marks " + s).length; return { evidence: n(".evidence"), on: n(".evidence.on"), own: n(".bridge") + n(".said") }`);
  await page.js(`document.querySelectorAll(".link")[0].click()`);
  await page.until("the first sentence", `document.querySelector(".marks .evidence.on")`);
  const lit = await lights();
  await page.click("#highlights");
  const dimmed = await lights();
  check("without highlights only the chosen sentence is marked, and links and comments stay", lit.evidence > lit.on && lit.own > 0 && dimmed.evidence === lit.on && dimmed.own === lit.own
    && await page.js(`return document.querySelector("#highlights").ariaPressed`) === "false");
  await page.js(`document.activeElement.blur()`);
  await type("Escape");
  const none = await lights();
  await page.js(`document.querySelectorAll(".link")[1].click()`);
  await page.until("the other sentence, although the highlights are off", `document.querySelector(".marks .evidence.on")`);
  await page.picture("p10b-highlights-off");
  await type("Escape");
  check("Esc hides it again", none.evidence === 0 && (await lights()).evidence === 0);
  await page.go(`${base}/read/${project}`);
  await page.until("the project again", `document.querySelectorAll(".link").length === 2 && document.querySelector(".textLayer span") && document.querySelector(".marks .bridge")`);
  const stay = await lights();
  await type("h", COMMAND + SHIFT);
  check("the choice is kept, and a key brings all highlights back", stay.evidence === 0 && (await lights()).evidence > 0);

  // ---------------------------------------------------------------- names
  await pressRight(".row .name", 4);
  await choose("Rename");
  await page.js(`document.querySelector(".rename input").value = "Epsilon, the best one"; document.querySelector(".rename form").requestSubmit()`);
  await page.until("the new name", `[...document.querySelectorAll(".row .name")].some(b => b.textContent.startsWith("Epsilon, the best one"))`);
  check("a paper gets another name", run(["list"]).includes("Epsilon, the best one"));
  await page.go(`${base}/`);
  await page.until("the start page", `document.querySelectorAll("#lists .rows a").length > 1`);
  await page.js(`[...document.querySelectorAll("#lists li")].find(l => l.textContent.startsWith("Links")).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 100, clientY: 300 }))`);
  await choose("Rename");
  await page.picture("p11-rename");
  await page.js(`document.querySelector(".rename input").value = "Links between tubes"; document.querySelector(".rename form").requestSubmit()`);
  await page.until("the new name of the project", `[...document.querySelectorAll("#lists li")].some(l => l.textContent.startsWith("Links between tubes"))`);
  check("a project gets another name, and its address stays", run(["list"]).includes(`${project}  Links between tubes`));
});
