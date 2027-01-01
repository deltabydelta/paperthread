// Tests the pages in a real browser without a window: node tools/pages.mjs [folder for pictures]
// Needs Node 22 or later and Google Chrome (or CHROME=/path/to/a/chromium). Builds nothing: run cargo build first.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "./chrome.mjs";
import { pdf } from "./sample.mjs";
import { COMMAND, SHIFT, text, trial } from "./trial.mjs";

const PAPER = pdf([
  text(["Flow in branching tubes", "", "We measured the pressure along a tree of glass tubes at steady flow.",
    "Most of the pressure was lost in the tubes thinner than one millimetre.", "", "Methods",
    "Water at 20 degrees flowed through the tree at twelve settings of the pump.",
    "The radius of every tube was measured with a microscope."]),
  text(["Results", "", "Halving the radius raised the resistance of a tube fifteen to seventeen times.",
    "The tubes thinner than one millimetre held 81 percent of the total resistance.",
    "Two trees with equal volume differed in resistance by a factor of three.", "", "Limits",
    "All tubes were stiff, and the flow did not pulse."])]);

const CITING = pdf([
  text(["A review of trees", "", "Flow was measured in glass tubes [1]. The PULSE method came later [2, 3].",
    "Others looked at lungs, and nobody has compared them so far.", "", "References",
    "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34.",
    "[2] B. Jones, Pressure in trees that branch many times, J. Flow 13 (2020) 1.",
    "[3] C. Lee, A book that no register knows at all, Some Press (2001)."])]);

const NOTES = { notes: [
  { kind: "said", heading: "The thin tubes hold most of the resistance.", verdict: "correct",
    points: [{ text: "Yes. They hold 81 percent of it.", quotes: ["The tubes thinner than one millimetre held 81 percent of the total resistance"] }] },
  { kind: "said", heading: "Half the radius means twice the resistance.", verdict: "wrong",
    points: [{ text: "It is about sixteen times, much more than twice.", quotes: ["Halving the radius raised the resistance of a tube fifteen to seventeen times"] },
      { text: "Sixteen is two to the fourth power, which is Poiseuille's law.", outside: true }] },
  { kind: "said", heading: "They also tested pulsing flow.", verdict: "not_in_paper", searched: ["pulsatile", "pulse"],
    points: [{ text: "They say themselves that it did not pulse.", quotes: ["All tubes were stiff, and the flow did not pulse"] }] },
  { kind: "missed", heading: "Equal volume does not mean equal resistance.",
    points: [{ text: "Two trees with the same volume differed three times.", quotes: ["Two trees with equal volume differed in resistance by a factor of three"] }] }] };

/** On purpose, see below. */
const REFUSALS = ["name=Too+short.txt", "name=old.doc", "name=scan.pdf"];

await trial(async ({ page, run, check, home, library, folderOf, base, mouse, pressAt, at, press, type, mark, choose }) => {
  await page.until("the empty map", `!document.querySelector("#map-empty").hidden`);
  check("the key leaves the address", (await page.js("return location.search")) === "");
  await page.picture("1-empty");

  run(["engine", "use", "chat"]);
  const example = join(home, "Example 2021.pdf");
  writeFileSync(example, PAPER);
  const paper = run(["open", example, "--no-window"]), topic = run(["topic", "How blood finds its way", "--no-window"]);
  await page.go(`${base}/read/${paper}`);
  await page.until("the PDF", `document.querySelectorAll(".textLayer span").length > 5`);
  check("the reader goes first", await page.js(`return document.querySelector("#empty").innerText.includes("Read the paper first.")`));
  await page.picture("2-first");
  const said = () => page.js(`return document.querySelector("#lines").children.length`), inBox = () => page.js(`return document.querySelector("#words").value`);
  await page.js(`document.querySelector("#words").focus()`);
  await type("Enter");
  check("Enter in an empty box does nothing", await said() === 0 && await inBox() === "");
  await page.send("Input.insertText", { text: "The thin tubes hold" });
  await type("Enter", SHIFT);
  await page.send("Input.insertText", { text: "most of the resistance." });
  check("Shift and Enter make a new line", await said() === 0 && await inBox() === "The thin tubes hold\nmost of the resistance.");
  await page.js(`document.querySelector("#words").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", keyCode: 229, bubbles: true, cancelable: true }))`);
  await sleep(300);
  check("Enter that only chooses a word, as in Chinese, sends nothing", await said() === 0);
  await page.js(`const w = document.querySelector("#words"); w.value = "The thin tubes hold most of the resistance."; w.dispatchEvent(new Event("input"))`);
  await Promise.all([type("Enter"), type("Enter")]);
  await page.until("the sent words", `document.querySelector("#lines").innerText.includes("thin tubes")`);
  await sleep(300);
  check("Enter sends, and only once when it is pressed twice", await said() === 1 && await inBox() === "");
  check("the helper hears them", run(["wait", paper, "--seconds", "5"]).includes("The thin tubes hold most of the resistance."));
  run(["add", paper], NOTES);
  run(["reply", paper], "One of your points holds, see n1. The second is the other way round, see n2.");
  await page.until("the notes", `document.querySelectorAll(".note").length === 4`);
  check("every quote is marked in the PDF", await page.js(`return document.querySelectorAll(".marks i").length >= 4`));
  await page.click("#n2 .link");
  await sleep(900);
  check("the thread is drawn", await page.js(`return document.querySelector("#thread").classList.contains("shown")`));
  check("the thread ends at the sentence", await page.js(`
    const end = document.querySelector("#thread-end"), mark = document.querySelector(".marks .on").getBoundingClientRect();
    return Math.abs(end.getAttribute("cy") - (mark.top + mark.height / 2)) < 3 && Math.abs(end.getAttribute("cx") - mark.left + 5) < 3`));
  check("the mark lies on the words of the quote", await page.js(`
    const mark = document.querySelector(".marks .on").getBoundingClientRect();
    const span = [...document.querySelectorAll(".textLayer span")].find(s => s.textContent.startsWith("Halving the radius")).getBoundingClientRect();
    return Math.abs(mark.left - span.left) < 4 && Math.abs(mark.top + mark.height / 2 - span.top - span.height / 2) < 5`));
  await page.picture("3-notes");
  const chosen = () => page.js(`return [getSelection().isCollapsed, !!document.querySelector('.link[aria-current="true"]')].join()`);
  await page.js(`document.activeElement.blur(); getSelection().selectAllChildren(document.querySelector("#n2 h3, #n2 h2, #n2"))`);
  const steps = [await chosen()];
  for (let i = 0; i < 2; i++) { await type("Escape"); steps.push(await chosen()); }
  check("Esc lets go words marked in a note, and only the next Esc the chosen link", steps.join(" ") === "false,true true,true true,false");
  check("a note's name in the talk is part of the line", await page.js(`return document.querySelector("#lines .to-note").offsetHeight < 30`));
  await page.js(`document.querySelector("#lines .to-note").click()`);
  check("a note's name in the talk leads to it", (await page.js("return location.hash")) === "#n1");

  // the way back to the map, and the height of the talk
  await page.js(`document.querySelector("#notes").scrollTop = 1e6`);
  check("Your map stays in view", await page.js(`const a = document.querySelector(".home"), r = a.getBoundingClientRect(); return a.contains(document.elementFromPoint(r.left + 30, r.top + r.height / 2))`));
  const tall = () => page.js(`return document.querySelector("#talk").offsetHeight`);
  const drag = async by => {
    const [x, y] = await page.js(`const r = document.querySelector("#height").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]`);
    await mouse("mousePressed", x, y); await mouse("mouseMoved", x, y + by / 2); await mouse("mouseMoved", x, y + by); await mouse("mouseReleased", x, y + by);
    await sleep(200);
  };
  for (let i = 0; i < 12; i++) run(["reply", paper], `Line ${i} of a longer talk about the resistance of thin tubes.`);
  await page.until("a longer talk", `document.querySelectorAll("#lines li").length === 14`);
  const before = await tall();
  await drag(-200);
  const after = await tall();
  check("the talk grows as far as its edge is pulled", Math.abs(after - before - 200) <= 1);
  const lastLine = `(() => { const l = document.querySelector("#lines"), r = document.querySelector("#lines li:last-child").getBoundingClientRect(), b = l.getBoundingClientRect(); return r.bottom <= b.bottom + 1 && r.top >= b.top; })()`;
  check("the room goes to what was said, and its end stays in view", await page.js(`return document.querySelector("#lines").offsetHeight > 380 && ${lastLine}`));
  await page.picture("3b-talk-tall");
  await page.go(`${base}/read/${paper}`);
  await page.until("the talk after a new start", `document.querySelectorAll("#lines li").length === 14`);
  check("the height is kept", Math.abs(await tall() - after) <= 2);
  const boxHeight = () => page.js(`return document.querySelector("#words").offsetHeight`);
  check(`the writing box takes no more than its words need ${await boxHeight()}`, await boxHeight() < 80);
  await page.js(`document.querySelector("#height").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }))`);
  check("the arrow keys move the edge too", await tall() < after - 5);
  await drag(900);
  check("the smallest talk still has its writing box", await page.js(`const b = document.querySelector("#send").getBoundingClientRect(); return document.querySelector("#talk").offsetHeight < 330
    && b.bottom <= innerHeight && document.querySelector("#words").offsetHeight >= 60`));
  await page.picture("3c-talk-small");
  await drag(-900);
  check("the largest talk leaves room for the notes", await page.js(`return document.querySelector("#notes").offsetHeight >= 80`));
  await page.js(`localStorage.removeItem("talk")`);
  await page.go(`${base}/read/${paper}`);
  await page.until("the notes again", `document.querySelectorAll(".note").length === 4`);

  // the whole side for the notes or for the conversation
  const tabOf = name => `[...document.querySelectorAll("#side-tabs button")].find(b => b.textContent === ${JSON.stringify(name)})`;
  const turnTo = async name => { await page.js(`${tabOf(name)}.click()`); await sleep(300); };
  const isNews = name => page.js(`return "news" in ${tabOf(name)}.dataset`);
  const alone = selector => `(() => { const part = document.querySelector("${selector}"), r = part.getBoundingClientRect(), bar = document.querySelector(".side-bar").getBoundingClientRect();
    return Math.abs(r.top - bar.bottom) <= 1 && Math.abs(r.bottom - innerHeight) <= 1 && part.contains(document.elementFromPoint(r.left + 20, r.top + r.height / 2))
      && !document.querySelector("#height").offsetHeight; })()`;
  const isDrawn = `document.querySelector("#thread").classList.contains("shown")`;
  const shared = await tall();
  await page.click("#n2 .link");
  await page.until("the thread to the second note", isDrawn);
  await turnTo("Conversation");
  check("the conversation can have the whole side", await page.js(`return ${alone("#talk")} && document.querySelector("#lines").offsetHeight > 600 && ${lastLine}`));
  check("no thread comes from notes that nobody sees", !await page.js(`return ${isDrawn}`));
  await page.picture("3d-conversation-alone");
  run(["add", paper], { notes: [{ kind: "question", heading: "How many settings had the pump?", points: [{ text: "Twelve.", quotes: ["Water at 20 degrees flowed through the tree at twelve settings of the pump"] }] }] });
  await page.until("a sign for the new note", `"news" in ${tabOf("Notes")}.dataset`);
  check("a new note does not take the reader away", await page.js(`return ${alone("#talk")}`));
  await page.picture("3g-news");
  await page.go(`${base}/read/${paper}`);
  await page.until("the talk once more", `document.querySelectorAll("#lines li").length === 14`);
  check("the choice is kept", await page.js(`return ${alone("#talk")}`));
  await page.js(`document.querySelector("#lines .to-note").click()`);
  await page.until("the thread to the named note", isDrawn);
  check("a note's name turns to the notes", await page.js(`const n = document.querySelector("#n1").getBoundingClientRect(); return ${alone("#notes")} && n.top >= 0 && n.top < innerHeight / 2`));
  await page.picture("3e-notes-alone");
  await page.js(`const n = document.querySelector("#notes"); let last;      // the soft scroll to the note has to end first
    do { last = n.scrollTop; await new Promise(r => setTimeout(r, 200)); } while (n.scrollTop !== last); n.scrollTop = 120`);
  run(["reply", paper], "The pump had twelve settings, see n5.");
  await page.until("a sign for the answer", `"news" in ${tabOf("Conversation")}.dataset`);
  await turnTo("Conversation");
  check("a sign goes when the reader looks", !await isNews("Conversation") && await page.js(`return ${lastLine}`));
  await turnTo("Notes");
  check("the notes stay where they were left", await page.js(`return document.querySelector("#notes").scrollTop`) === 120);
  await turnTo("Conversation");
  const [markX, markY] = await page.js(`const r = document.querySelector(".marks .on").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]`);
  await mouse("mousePressed", markX, markY); await mouse("mouseReleased", markX, markY);
  await sleep(300);
  check("a marked sentence turns to its note", await page.js(`return ${alone("#notes")} && ${isDrawn}`));
  await turnTo("Both");
  check("both parts share the side as before", await tall() === shared && await page.js(`return document.querySelector("#height").offsetHeight === 10 && document.querySelector("#notes").offsetHeight > 200`));

  // the names of the notes: the reader finds a note by looking for the name that the helper writes
  run(["add", paper, "--reader-asked"], { notes: [{ kind: "summary", heading: "Thin tubes decide.", points: [{ text: "Water met most resistance there.", quotes: ["Water at 20 degrees flowed through the tree at"] }] }] });
  await page.until("six notes", `document.querySelectorAll(".note").length === 6`);
  run(["remove", paper, "n5"]);
  await page.until("five notes", `document.querySelectorAll(".note").length === 5`);
  const names = await page.js(`return [...document.querySelectorAll(".note")].map(n => n.id + "=" + n.querySelector("h3").firstChild.textContent).join()`);
  check("every note begins with its own name, also after one is removed", names === "n1=n1,n2=n2,n3=n3,n4=n4,n6=n6");
  run(["reply", paper], "In short, see N6.");
  await page.until("the last line", `document.querySelector("#lines").lastElementChild.innerText.includes("In short")`);
  check("a name in a capital leads there too, and is written like the one at the note", await page.js(`
    const link = document.querySelector("#lines").lastElementChild.querySelector(".to-note");
    link.click();
    return link.textContent === "n6" && location.hash === "#n6" && document.querySelector(location.hash + " h3").firstChild.textContent === link.textContent`));
  await page.picture("3f-names");
  run(["remove", paper, "n6"]);
  await page.until("four notes again", `document.querySelectorAll(".note").length === 4`);

  run(["propose", paper], { ideas: [
    { title: "Thin vessels set the resistance", words: "The thin tubes hold most of the resistance.", notes: ["n1", "n2"], questions: ["Does this hold when the flow pulses?"] },
    { title: "Volume says little about resistance", words: "The same volume can have another resistance.", notes: ["n4", "n1"],
      links: [{ to: "Thin vessels set the resistance", why: "The volume sits in the wide tubes, the resistance in the thin ones." }] }] });
  await page.until("the proposals", `document.querySelectorAll(".proposal").length === 2`);
  await sleep(600);
  await page.picture("4-proposals");
  check("nothing covers the heading of the ideas", await page.js(`const h = document.querySelector("#proposals h2").getBoundingClientRect();
    return document.elementFromPoint(h.left + 20, h.top + h.height / 2).tagName === "H2"`));
  await page.picture("4-proposals");
  await page.js(`const w = document.querySelector(".proposal textarea"); w.value = "Thin tubes make almost all of the resistance."; w.dispatchEvent(new Event("input"));
    document.querySelector(".proposal .main").click()`);
  await page.until("the first idea kept", `document.querySelectorAll(".proposal").length === 1`);
  await page.click(".proposal .main");
  await page.until("both ideas kept", `document.querySelector("#proposals").hidden && document.querySelectorAll("#kept li").length === 2`);
  check("my own words were kept", run(["ideas"]).includes("Thin tubes make almost all of the resistance."));
  await page.click("#done");
  await page.click("#finish");
  await page.until("the end", `document.querySelector("#writing").hidden && document.querySelector("#state").innerText.startsWith("You are done")`);
  await page.click("#again");
  await page.until("going on", `!document.querySelector("#writing").hidden`);

  // a topic with a source
  const file = join(library, topic, "sources.json");
  writeFileSync(file, JSON.stringify([
    { id: "s1", title: "Vascular physiology, a first course", authors: "A. Example", year: 2015, url: "https://example.org/a", why: "Chapter 2 explains the fourth power with one drawing.", confirmed: true },
    { id: "s2", title: "Notes on flow", url: "https://example.org/b", why: "Short exercises.", confirmed: false }]));
  await page.go(`${base}/read/${topic}`);
  await page.until("the sources", `document.querySelectorAll(".source").length === 2`);
  await page.js(`const w = document.querySelector("#words"); w.value = "Blood goes where the resistance is low."; w.dispatchEvent(new Event("input")); document.querySelector("#send").click()`);
  await page.until("the sent words", `!document.querySelector("#lines").hidden`);
  run(["add", topic], { notes: [{ kind: "said", heading: "Blood goes where the resistance is low.", verdict: "partly",
    points: [{ text: "More goes there, but every open vessel gets its share.", sources: ["s1"] }, { text: "Example: two tubes with resistance 1 and 3 share the flow as 3 to 1.", outside: true }] }] });
  await page.until("the note", `document.querySelectorAll(".note").length === 1`);
  await page.click(".note .link");
  await sleep(400);
  check("a source is brought out", await page.js(`return document.querySelector("#source-s1").classList.contains("on") && document.querySelector("#thread").classList.contains("shown")`));
  await page.picture("5-topic");
  run(["propose", topic], { ideas: [{ title: "Flow divides by resistance", words: "Blood goes where the resistance is low.", notes: ["n1"],
    links: [{ to: "Thin vessels set the resistance", why: "The thin vessels decide the resistance of each way." }] }] });
  await page.until("the proposal", `document.querySelectorAll(".proposal").length === 1`);
  await page.click(".proposal .main");
  await page.until("the idea kept", `document.querySelector("#proposals").hidden`);

  // the map
  await page.go(`${base}/`);
  await page.until("the map", `document.querySelectorAll(".node").length === 5`);
  check("three ideas and two links", await page.js(`return document.querySelectorAll(".node.idea").length === 3 && document.querySelectorAll("#edges .link").length === 2`));
  await page.picture("6-map");
  await page.js(`document.querySelector('.node[data-id="ideas/thin-vessels-set-the-resistance"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))`);
  await page.until("the idea's page", `!document.querySelector("#one").hidden`);
  check("the idea shows its links from both sides", await page.js(`return [...document.querySelectorAll("#one .ties a")].map(a => a.textContent).join()`)
    === "Flow divides by resistance,Volume says little about resistance");
  check("a link of an idea can be clicked", await page.js(`const a = document.querySelector("#one .ties a"), b = a.getBoundingClientRect(); return document.elementFromPoint(b.left + 5, b.top + b.height / 2) === a`));
  check("the idea shows its checks and questions", await page.js(`const t = document.querySelector("#one").innerText;
    return t.includes("Not correct") && t.includes("Does this hold when the flow pulses?")`));
  await page.picture("7-idea");
  const changing = () => page.js(`const b = [...document.querySelectorAll("#one button")]; return b.some(b => b.textContent === "Save the words")`);
  await page.js(`[...document.querySelectorAll("#one button")].find(b => b.textContent === "Change the words").click(); document.activeElement.value = "Words that I give up"`);
  const began = await changing();
  await type("Escape");
  check("Esc gives up a change of an idea", began && !await changing() && await page.js(`return document.querySelector("#one textarea").value !== "Words that I give up" && document.querySelector("#one textarea").hidden`));
  await page.js(`const b = [...document.querySelectorAll("#one button")].find(b => b.textContent === "Change the words"); b.click();
    document.querySelector("#one textarea").value = "The thinner the vessel, the more it counts."; b.click()`);
  await page.until("the new words", `document.querySelector("#one .words")?.innerText.startsWith("The thinner the vessel")`);
  check("the earlier words stay", await page.js(`return document.querySelector("#one").innerText.includes("Thin tubes make almost all")`));
  check("unchecked words say so", await page.js(`return document.querySelector("#one").innerText.includes("Nobody has checked it.")`));

  // a node can be moved, and stays there
  const middle = await page.js(`const b = document.querySelector('.node[data-id="${topic}"] rect').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]`);
  await mouse("mousePressed", ...middle); await mouse("mouseMoved", middle[0] + 30, middle[1] - 40); await mouse("mouseMoved", middle[0] + 60, middle[1] - 80);
  await mouse("mouseReleased", middle[0] + 60, middle[1] - 80);
  await sleep(300);
  const place = `document.querySelector('.node[data-id="${topic}"]').getAttribute("transform")`;
  const moved = await page.js(`return ${place}`);
  await page.go(`${base}/`);
  await page.until("the map again", `document.querySelectorAll(".node").length === 5`);
  const inView = `[...document.querySelectorAll(".node")].every(n => { const b = n.getBoundingClientRect(), m = document.querySelector("#map").getBoundingClientRect();
    return b.left >= m.left && b.right <= m.right && b.top >= m.top && b.bottom <= m.bottom; })`;
  check("the whole map is in view", await page.js(`return ${inView}`));
  check("a moved mark stays where it was put", (await page.js(`return ${place}`)) === moved);

  // references
  const citing = join(home, "Review 2024.pdf");
  writeFileSync(citing, CITING);
  const review = run(["open", citing, "--no-window"]);
  await page.go(`${base}/read/${review}`);
  await page.until("the citations", `document.querySelectorAll(".marks .cite").length === 2`);
  check("a PDF that is ready before its references does no harm", await page.js(`
    const early = await import("/web/references/state.js?not-set-up-yet"); early.turned(${JSON.stringify(review)}); return true`));
  const small = [await tall(), await boxHeight()];
  await drag(-200);
  check("without a conversation the writing box gets the room", await boxHeight() > small[1] + 150);
  await drag(200);
  check(`and gives it back ${await boxHeight()}`, Math.abs(await tall() - small[0]) <= 1 && Math.abs(await boxHeight() - small[1]) <= 1);
  await turnTo("Conversation");
  check("the writing box is in reach before anything was said", await page.js(`const b = document.querySelector("#send").getBoundingClientRect(); return ${alone("#talk")} && b.bottom <= innerHeight`));
  await page.picture("3f-conversation-empty");
  await turnTo("Both");
  await page.js(`localStorage.removeItem("talk"); document.querySelector(".side").classList.remove("own-talk")`);
  await press(".marks .cite", 0);
  await page.until("the card", `!document.querySelector(".card").hidden`);
  check("a citation shows the words of its reference", await page.js(`return document.querySelector(".card").innerText.includes("Flow in long and very narrow glass tubes")`));
  await page.js(`[...document.querySelectorAll(".card button")].find(b => b.textContent === "Get it").click()`);
  await page.until("the free paper", `document.querySelector(".card .reference.here")`);
  check("its abstract stands in the card", await page.js(`return document.querySelector(".card .abstract").innerText === "We measured the flow in narrow tubes."`));
  check("the citation shows that the paper is there", await page.js(`return document.querySelectorAll(".marks .cite.here").length === 1`));
  await page.picture("10-card");
  await page.click(".card .main");
  await page.until("the cited paper", `[...document.querySelectorAll(".textLayer span")].some(s => s.textContent.startsWith("We measured the flow in narrow"))`);
  await page.until("its tab beside the paper", `document.querySelector(".tab.on").innerText.startsWith("Smith 2019")`);
  await page.picture("11-beside");
  await page.click(".tab button");
  await page.until("the first paper again", `document.querySelectorAll(".marks .cite").length === 2`);

  // another paper of the library beside this one
  const offered = `[...document.querySelectorAll(".pick li button")].map(b => b.firstChild.textContent)`;
  await page.click("#tabs .more");
  await page.until("the papers to choose from", `document.querySelector(".pick li")`);
  check("+ Add offers the papers that are not open here", await page.js(`return ${offered}.join()`) === "Example 2021");
  check("a file, the web and a text can be added too", await page.js(`return [...document.querySelectorAll(".pick .choices button")].map(b => b.textContent).join()`)
    === "Choose a file,Find it on the web,Paste a text");
  await page.picture("17-pick");
  const seek = words => page.js(`const i = document.querySelector(".pick input"); i.value = ${JSON.stringify(words)}; i.dispatchEvent(new Event("input")); return ${offered}.length`);
  check("words narrow the papers down", await seek("nowhere") === 0 && await seek("2021 exam") === 1);
  await page.click(".pick li button");
  await page.until("the chosen paper", `[...document.querySelectorAll(".textLayer span")].some(s => s.textContent.startsWith("Flow in branching tubes"))`);
  await page.until("its tab as the chosen one", `document.querySelector(".tab.on button").title === "Example 2021"`);
  check("the chosen paper lies beside this one", await page.js(`return document.querySelector(".pick").hidden && document.querySelectorAll(".tab").length === 3`));
  await page.click("#tabs .more");
  await page.until("the answer when all are open", `document.querySelector(".pick").innerText.includes("Every paper of your library is open here.")`);
  await page.js(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  // a link counts for both papers, and ends for both
  await page.go(`${base}/read/${paper}`);
  await page.until("the link seen from the other paper", `[...document.querySelectorAll(".tab button")].some(b => b.title === "Review 2024")`);
  await page.go(`${base}/#${encodeURIComponent(paper)}`);
  await page.until("the page of the paper", `document.querySelector("#one h1")?.textContent === "Example 2021"`);
  check("the start page names it too", await page.js(`return document.querySelector("#one").innerText.includes("Linked with") && document.querySelector("#one").innerText.includes("Review 2024")
    && document.querySelectorAll("#edges .cites").length === 1`));
  await page.go(`${base}/read/${paper}`);
  await page.until("the tab again", `document.querySelectorAll(".tab").length === 2`);
  await page.click(".tab .close");
  await page.until("one paper alone", `document.querySelectorAll(".tab").length === 1`);
  await page.go(`${base}/read/${review}`);
  await page.until("the first paper once more", `document.querySelectorAll(".tab").length === 2 && document.querySelectorAll(".marks .cite").length === 2`);

  // everything stays in the window, however small it is and however many papers lie there
  const fitted = `(() => { const s = document.querySelector(".scroller"), box = s.getBoundingClientRect(), page = document.querySelector(".page").offsetWidth;
    return box.right <= innerWidth + 1 && Math.abs(s.clientWidth - 40 - page) <= 2; })()`;
  const inReach = `[...document.querySelectorAll(".bar button, .side-bar :is(a, button), #speak, #send, #done")].filter(b => !b.closest("[hidden]")).filter(b => { const r = b.getBoundingClientRect();
    return !b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)) || r.right > innerWidth + 1; }).map(b => b.ariaLabel ?? b.innerText.trim())`;
  const long = join(home, "Resistance of a tree of tubes that nobody could give a shorter name 2022.pdf");
  writeFileSync(long, pdf(Array.from({ length: 30 }, (_, i) => text([`Page ${i + 1} of a long paper about trees of tubes`]))));
  for (const other of [paper, run(["open", long, "--no-window"])])
    await page.js(`await (await import("/web/references/state.js")).openBeside(${JSON.stringify(other)})`);
  await page.until("four papers", `document.querySelectorAll(".tab").length === 4 && document.querySelector(".textLayer")?.textContent.includes("Page 1 of a long paper")`);
  for (const [width, notes] of [[1440, 40], [1440, 65], [1100, 40], [900, 40], [830, 65], [830, 20], [760, 40]]) {
    await page.size(width, 900);
    await page.js(`document.querySelector("#desk").style.setProperty("--split", "${notes}%")`);
    await page.until(`the page fits a window of ${width} with ${notes} percent notes`, fitted);
    const hidden = await page.js(`return ${inReach}`);
    check(`every tool is in reach at ${width} with ${notes} percent notes ${hidden.join(", ")}`, hidden.length === 0);
    await page.picture(`20-width-${width}-${notes}`);
  }
  const places = `const box = s => document.querySelector(s).getBoundingClientRect(), n = box("#side"), p = box(".paper")`;
  check("in a narrow window the paper stands below the notes", await page.js(`${places}; return p.top >= n.bottom - 1 && p.width === innerWidth`));
  await page.click("#alone");
  check("there it can have the whole window as well", await page.js(`${places}; return p.height === innerHeight && p.width === innerWidth`));
  await page.picture("20-width-760-alone");
  await page.click("#alone");
  await page.size(1440, 900);
  await page.js(`document.querySelector("#desk").style.setProperty("--split", "40%")`);
  for (const left of [3, 2]) {
    await page.click(".tab:last-of-type .close");
    await page.until(`${left} papers`, `document.querySelectorAll(".tab").length === ${left}`);
  }

  // a text that is pasted
  await page.click("#tabs .more");
  await page.until("the ways to add", `document.querySelector(".pick .choices")`);
  await page.js(`[...document.querySelectorAll(".pick button")].find(b => b.textContent === "Paste a text").click()`);
  const paste = words => page.js(`const t = document.querySelector(".paste textarea"); t.value = ${JSON.stringify(words)}; t.dispatchEvent(new Event("input")); document.querySelector(".paste form").requestSubmit()`);
  await paste("Too short");
  await page.until("the refusal in the sheet", `document.querySelector(".paste .hint").textContent.includes("five words")`);
  check("a refused text stays in the sheet", await page.js(`return !document.querySelector(".paste").hidden && document.querySelector(".paste textarea").value === "Too short"`));
  await paste("# Flow notes\n\nThe **flow** was steady in all of the tubes.");
  await page.until("the pasted text", `document.querySelector(".tab.on button").title === "Flow notes" && [...document.querySelectorAll(".textLayer span")].some(s => s.textContent.includes("was steady"))`);
  check("Markdown signs are understood", await page.js(`return document.querySelector(".paste").hidden && !document.querySelector(".textLayer").textContent.includes("*")`));
  await page.picture("18-pasted");
  await page.click(".tab.on .close");
  await page.until("the review alone with its reference", `document.querySelectorAll(".tab").length === 2 && document.querySelectorAll(".marks .cite").length === 2`);

  // a refusal says what to do, and stays long enough to be read
  await page.js(`const files = new DataTransfer(); files.items.add(new File([new Uint8Array([0xD0, 0xCF, 0x11, 0xE0, 1])], "old.doc"));
    document.querySelector(".scroller").dispatchEvent(new DragEvent("drop", { dataTransfer: files, bubbles: true, cancelable: true }))`);
  await page.until("the refusal", `document.querySelector("#says").textContent.includes(".docx")`);
  await sleep(2600);
  check("the refusal stays", await page.js(`return !document.querySelector("#notice").hidden && document.querySelector("#says").textContent.includes(".docx")`));

  await page.click("#references");
  await page.js(`[...document.querySelectorAll("#list button")].find(b => b.textContent === "Import all references").click()`);
  await page.until("all references", `document.querySelector("#list .by_hand") && document.querySelector("#list .unknown") && !document.querySelector("#list progress")`);
  check("what is not free needs a hand and has its abstract", await page.js(`const e = document.querySelector("#list .by_hand");
    return e.innerText.includes("Needs a manual import") && e.querySelector(".abstract").textContent.includes("trees of glass")`));
  await page.picture("12-list");
  await page.click("#references");

  // words that the reader marks
  const ask = async words => { const [x, y] = await mark(words); await pressAt(x + 5, y + 5, "right"); };
  await ask("PULSE method");
  await page.picture("13-menu");
  await choose("Find this reference");
  check("words before a citation lead to it", await page.js(`return document.querySelector(".card").innerText.includes("Pressure in trees that branch many times")`));
  await page.js(`[...document.querySelectorAll(".card button")].find(b => b.textContent === "Link them to 2").click()`);
  await page.until("the link on the words", `document.querySelectorAll(".marks .cite").length === 3`);
  await page.js(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  check("Escape closes the card", await page.js(`return document.querySelector(".card").hidden`));
  // the dictionary, which needs no model
  const inCard = words => `document.querySelector(".meaning:not([hidden])")?.innerText.includes(${JSON.stringify(words)})`;
  await ask("nobody has compared them");
  await choose("Explain these words");
  await page.until("what the words mean", inCard("examine and note the similarities or differences"));
  check("each word has its meaning, the word of a form and Chinese", await page.js(`const all = [...document.querySelectorAll(".meaning article")];
    return all.map(a => a.querySelector("h3").firstChild.textContent.trim()).join() === "nobody,compared,compare" || all.map(a => a.querySelector("h3").firstChild.textContent.trim()).join() === "nobody,compare"`));
  check("and the Chinese beside it", await page.js(`return document.querySelector(".meaning [lang=zh]").textContent.includes("人") && ${inCard("比较")}`));
  await page.picture("13-dictionary");
  await page.js(`[...document.querySelectorAll(".meaning button")].find(b => b.textContent === "Hide the Chinese").click()`);
  check("a reader without Chinese hides it", await page.js(`return !document.querySelector(".meaning [lang=zh]") && !!document.querySelector(".meaning article")`));
  await type("Escape");
  await ask("PULSE method");
  await choose("Explain these words");
  await page.until("the meaning of method", inCard("a way of doing something"));
  check("and it stays hidden", await page.js(`return !document.querySelector(".meaning [lang=zh]")`));
  await page.js(`[...document.querySelectorAll(".meaning button")].find(b => b.textContent === "Show Chinese").click()`);
  check("until it is wanted again", await page.js(`return ${inCard("方法")}`));
  await page.js(`[...document.querySelectorAll(".meaning button")].find(b => b.textContent.startsWith("Ask ")).click()`);
  check("what the dictionary cannot say is a question to the model", await page.js(`return document.querySelector(".meaning").hidden && document.querySelector(".question blockquote").textContent === "PULSE method"`));
  await type("Escape");

  await turnTo("Notes");
  await ask("nobody has compared them");
  await choose("Ask");
  await page.picture("14-ask");
  await page.js(`const w = document.querySelector(".question textarea"); w.value = "Is that still true?"; document.querySelector(".question form").requestSubmit()`);
  await page.until("the question in the talk", `document.querySelector("#lines .passage")?.textContent === "nobody has compared them"`);
  check("a question about marked words turns to the conversation", await page.js(`return ${alone("#talk")}`));
  await turnTo("Both");
  check("the helper hears which words it is about", run(["wait", review, "--seconds", "5"]).includes('is about these words on page 1: "nobody has compared them"'));

  // papers that cite each other
  await page.go(`${base}/`);
  await page.until("the map once more", `document.querySelectorAll(".node").length === 5`);
  check("a paper that was only fetched has a folded place of its own", await page.js(`const group = document.querySelector("#lists details");
    return !group.open && group.querySelector("summary").textContent === "1 fetched reference, not read yet" && group.innerHTML.includes("very narrow glass tubes")`));
  await page.js(`document.querySelector("#lists details").open = true`);
  await page.click("#lists details a");
  await page.until("the fetched paper", `document.querySelectorAll(".textLayer span").length > 1`);
  await page.js(`const w = document.querySelector("#words"); w.value = "Narrow tubes slow the flow."; w.dispatchEvent(new Event("input")); document.querySelector("#send").click()`);
  await page.until("the first words about it", `document.querySelector("#lines")?.textContent.includes("Narrow tubes slow the flow.")`);
  await page.go(`${base}/`);
  await page.until("both papers on the map", `document.querySelectorAll(".node").length === 7`);
  check("a line joins papers that cite each other", await page.js(`return document.querySelectorAll("#edges .cites").length === 1 && !document.querySelector("#lists details")`));
  await page.js(`location.hash = encodeURIComponent(${JSON.stringify(review)})`);
  await page.until("the page of the review", `document.querySelector("#one h1")?.textContent === "Review 2024"`);
  check("it names the papers it cites", await page.js(`return document.querySelector("#one").innerText.includes("It cites") && document.querySelector("#one").innerText.includes("very narrow glass tubes")`));
  await page.picture("16-cites");
  await page.go(`${base}/`);
  await page.until("the map at last", `document.querySelectorAll(".node").length === 7`);

  // a text from the start page
  await page.js(`[...document.querySelectorAll("#ways button")].find(b => b.textContent === "Paste a text").click()`);
  await page.picture("19-paste");
  await paste("Costs were 5 * 3 * 2 dollars in every month.");
  await page.until("the text as a paper", `location.pathname.startsWith("/read/papers/costs-were") && document.querySelector(".textLayer")?.textContent.includes("5 * 3 * 2 dollars")`);
  await page.until("where it came from", `document.querySelector("#made-from").textContent.startsWith("Made from Costs were 5")`);
  await page.go(`${base}/`);
  await page.until("the start page", `document.querySelectorAll(".node").length === 7`);

  // a folder of PDFs as one project
  const trees = folderOf("Trees and tubes", { "10 Jones 2021.pdf": ["Tubes that pulse", "", "A pulse raised the loss in thin tubes by one fifth."],
    "2 Smith 2020.pdf": ["Tubes at rest", "", "Without a pulse the thin tubes held most of the resistance."],
    "old/Lee 2019.pdf": ["A first tree", "", "The first tree of glass had only nine tubes in it."],
    "scan.pdf": ["7"], ".hidden.pdf": ["Nobody should ever see this hidden paper."] });
  writeFileSync(join(trees, "list.txt"), "This is a list and no paper.");
  /** Presses the button and answers the window that asks for a folder. */
  const pickFolder = async folder => {
    await page.js(`HTMLInputElement.prototype.click = function () { window.asking = this; };
      [...document.querySelectorAll("#ways button")].find(b => b.textContent === "Open a folder").click()`);
    const { result } = await page.send("Runtime.evaluate", { expression: "window.asking" });
    await page.send("DOM.setFileInputFiles", { files: [folder], objectId: result.objectId });
  };
  const told = `document.querySelector("#problem").innerText`, pressed = name => page.js(`[...document.querySelectorAll("#problem button")].find(b => b.textContent === ${JSON.stringify(name)}).click()`);
  await pickFolder(folderOf("Empty", { "old/.hidden.pdf": ["Nobody should ever see this hidden paper."] }));
  await page.until("the answer to a folder without a PDF", `${told}.includes("There is no PDF in")`);
  await pickFolder(folderOf("Many", Object.fromEntries(Array.from({ length: 31 }, (_, i) => [`${i}.pdf`, [`Paper ${i} of a very large folder`]]))));
  await page.until("the question about a large folder", `${told}.includes("This folder has 31 PDFs, 1 MB together")`);
  await page.picture("21-many");
  await pressed("Not now");
  await page.js(`(await import("/web/common.js")).teller(document.querySelector("#problem"))("Adding 3 of 12: 10 Jones 2021.pdf", "calm")`);
  await page.picture("21-busy");
  await page.js(`(await import("/web/common.js")).teller(document.querySelector("#problem"))(null)`);
  check("a large folder is only added when the reader says so", await page.js(`return document.querySelector("#problem").hidden`) && !run(["list"]).includes("very large"));
  await pickFolder(trees);
  await page.until("what became of the folder", `${told}.includes("3 of 4 PDFs are in the project")`);
  check("a scan is named with the reason", await page.js(`return ${told}.includes("scan.pdf has no readable text")`));
  await page.picture("22-folder");
  await pressed("Open the project");
  await page.until("the project", `location.pathname === "/read/projects/trees-and-tubes" && document.querySelector(".textLayer")?.textContent.includes("Tubes at rest")`);
  const project = "projects/trees-and-tubes", tabNames = () => page.js(`return [...document.querySelectorAll(".tab button:first-child")].map(b => b.textContent).join()`);
  await page.until("its tabs", `document.querySelectorAll(".tab").length === 3`);
  check("every paper has a tab, in the order of the folder", await tabNames() === "2 Smith 2020,10 Jones 2021,Lee 2019");
  check("the reader goes first here too", await page.js(`return document.querySelector("#empty").innerText.startsWith("Read the papers first.") && document.querySelector("#done").textContent === "I am done with this project"`));
  await page.picture("23-project");
  await page.js(`const w = document.querySelector("#words"); w.value = "Thin tubes matter in both papers."; w.dispatchEvent(new Event("input")); document.querySelector("#send").click()`);
  await page.until("the words about the project", `document.querySelector("#lines").innerText.includes("in both papers")`);
  check("the helper hears which paper is on the screen", run(["wait", project, "--seconds", "5"]).includes("[m1] was written with papers/2-smith-2020 on the screen"));
  const quoted = (words, paper) => ({ text: words, paper });
  run(["add", project], { notes: [
    { kind: "said", heading: "Thin tubes matter in both papers.", verdict: "correct", points: [
      { text: "Smith 2020 found it without a pulse.", quotes: [quoted("Without a pulse the thin tubes held most of the resistance", "papers/2-smith-2020")] },
      { text: "Jones 2021 found it with a pulse.", quotes: [quoted("A pulse raised the loss in thin tubes by one fifth", "papers/10-jones-2021")] }] },
    { kind: "said", heading: "They tested blood.", verdict: "not_in_paper", searched: ["blood", "pulse"], points: [{ text: "Lee 2019 used glass, and names no fluid.",
      quotes: [quoted("The first tree of glass had only nine tubes in it", "papers/lee-2019")] },
      { text: "Pictures of such trees stand at https://example.org/collections/glass/trees-of-tubes-and-other-old-models.", outside: true }] }] });
  await page.until("the notes of the project", `document.querySelectorAll(".note").length === 2`);
  check("each statement says which paper it rests on", await page.js(`return [...document.querySelectorAll(".link .at")].map(a => a.textContent).join("; ")`)
    === "2 Smith 2020, page 1; 10 Jones 2021, page 1; Lee 2019, page 1");
  check("a search names the papers that have the word", await page.js(`return document.querySelector("#n2").innerText.includes("Not in the papers")
    && document.querySelector("#n2 .searched").textContent === "Searched all papers: “blood” not found; “pulse” found in 2 Smith 2020, 10 Jones 2021."`));
  await page.js(`document.querySelectorAll("#n1 .link")[1].click()`);
  await page.until("the other paper with its sentence", `document.querySelector(".tab.on").innerText.startsWith("10 Jones") && document.querySelector(".marks .on") && ${isDrawn}`);
  await page.picture("24-two-papers");
  check("a link that is chosen stays chosen when the page looks at its address again, as it does when the PDF is ready", await page.js(`
    dispatchEvent(new HashChangeEvent("hashchange"));
    return document.querySelectorAll("#n1 .link")[1].getAttribute("aria-current") === "true"`));
  // a paper with a long name, and little room for the notes
  const longName = "A first tree of glass tubes and what it can say about the flow in every tree that came after it", rename = title => page.js(`await (await import("/web/common.js")).ask("/api/papers/lee-2019/rename", { title: ${JSON.stringify(title)} })`);
  await rename(longName);
  await page.until("the long name at its link", `[...document.querySelectorAll(".link .at")].some(a => a.textContent.startsWith(${JSON.stringify(longName)}))`);
  for (const share of ["10%", "40%", "70%"]) {
    check(`every line of the notes ends inside its panel (${share})`, await page.js(`document.querySelector("#desk").style.setProperty("--split", ${JSON.stringify(share)});
      const notes = document.querySelector("#notes"), edge = notes.getBoundingClientRect().left + notes.clientWidth - parseFloat(getComputedStyle(notes).paddingRight) + 1, lines = document.createRange();
      lines.selectNodeContents(document.querySelector("#sections"));
      return notes.scrollWidth <= notes.clientWidth && [...lines.getClientRects()].every(r => r.right <= edge)`));
    if (share !== "70%") await page.picture(`29-notes-${parseInt(share)}`);
  }
  await page.js(`document.querySelector("#desk").style.removeProperty("--split")`);
  await rename("Lee 2019");
  await page.until("the short name again", `[...document.querySelectorAll(".link .at")].some(a => a.textContent.startsWith("Lee 2019"))`);
  await page.js(`[...document.querySelectorAll(".tab")].at(-1).querySelector(".close").click()`);
  await page.until("two papers in the project", `document.querySelectorAll(".tab").length === 2`);
  await page.js(`document.querySelectorAll("#n2 .link")[0].click()`);
  await page.until("the sentence in the paper that was taken out", `document.querySelector(".textLayer")?.textContent.includes("only nine tubes") && document.querySelector(".marks .on")`);
  await page.click(".tab .close");
  await page.until("one paper in the project", `document.querySelectorAll(".tab").length === 1`);
  check("the last paper stays", await page.js(`return !document.querySelector(".tab .close")`) && await tabNames() === "10 Jones 2021");
  await page.click("#tabs .more");
  await page.until("the papers for the project", `document.querySelector(".pick li")`);
  await page.js(`[...document.querySelectorAll(".pick li button")].find(b => b.firstChild.textContent === "Review 2024").click()`);
  await page.until("the citations of a paper in a project", `document.querySelectorAll(".tab").length === 2 && document.querySelectorAll(".marks .cite").length === 3`);
  run(["propose", project], { ideas: [{ title: "Thin tubes matter always", words: "Thin tubes matter in both papers.", notes: ["n1"] }] });
  await page.until("the idea from two papers", `document.querySelectorAll(".proposal").length === 1`);
  await page.click(".proposal .main");
  await page.until("the idea kept", `document.querySelector("#proposals").hidden`);

  await page.go(`${base}/`);
  await page.until("the project on the map", `document.querySelectorAll(".node.project").length === 1`);
  check("the start page has a list of projects, and the papers of a project are folded", await page.js(`const h = [...document.querySelectorAll("#lists h2")].find(h => h.textContent === "Projects");
    return h.nextSibling.innerText.includes("2 papers, 2 notes") && [...document.querySelectorAll("#lists summary")].some(s => s.textContent === "1 paper of a project, not read alone")`));
  await page.picture("25-start");
  await page.js(`location.hash = encodeURIComponent(${JSON.stringify(project)})`);
  await page.until("the page of the project", `document.querySelector("#one h1")?.textContent === "Trees and tubes"`);
  check("it lists its papers", await page.js(`const t = document.querySelector("#one").innerText; return t.includes("Its papers") && t.includes("10 Jones 2021") && t.includes("Open the project")`));

  // a folder that is dropped, with more papers than there is room for tabs
  const ten = folderOf("Ten papers", Object.fromEntries(Array.from({ length: 10 }, (_, i) => [`Paper ${i + 1}.pdf`, [`This is paper ${i + 1} of the ten`]])));
  for (const type of ["dragEnter", "dragOver", "dragOver", "drop"]) {
    await page.send("Input.dispatchDragEvent", { type, x: 300, y: 300, data: { items: [], files: [ten], dragOperationsMask: 1 } });
    await sleep(300);                      // Chrome drops only where the page has agreed to take it
  }
  await page.until("the dropped folder as a project", `location.pathname === "/read/projects/ten-papers" && document.querySelector(".papers .row")`);
  await page.until("the list of papers", `document.querySelectorAll(".papers .row").length === 10`);
  check("many papers have a list of their own from the beginning", await tabNames() === "Paper 1" && await page.js(`return document.querySelector("#papers").ariaExpanded === "true"`));
  await page.picture("26-many-papers");
  await page.js(`[...document.querySelectorAll(".row .name")].find(b => b.textContent === "Paper 7").click()`);
  await page.until("the seventh paper", `document.querySelector(".textLayer")?.textContent.includes("paper 7 of the ten") && document.querySelector(".tab.on").innerText.startsWith("Paper 7")`);
  await page.go(`${base}/`);
  await page.until("the start page again", `document.querySelectorAll(".node").length === 9`);

  // the settings: keys that the reader chooses
  const isSet = `!!document.querySelector("dialog.settings[open]")`, keyRow = words => `[...document.querySelectorAll(".key-row")].find(r => r.firstChild.textContent === ${JSON.stringify(words)})`;
  const cap = words => page.js(`return ${keyRow(words)}.querySelector(".cap").textContent`), set = async (words, ...key) => { await page.js(`${keyRow(words)}.querySelector(".cap").click()`); await type(...key); await sleep(150); };
  const word = () => page.js(`return document.querySelector(".settings .told").textContent`), mac = process.platform === "darwin", shows = (name, key) => cap(name).then(c => c === (mac ? `⌘${key}` : `Ctrl+${key}`));
  const [FIND, OPEN] = ["Find an idea or a paper on the start page", "Open a file, or add a paper"];
  await page.click("#settings");
  await page.until("the settings", isSet);
  check("the settings show the key of every function", await shows(FIND, "F") && await shows(OPEN, "O") && await page.js(`return document.querySelectorAll(".key-row .cap").length > 25`));
  await page.picture("27-settings");
  await set(FIND, "g", COMMAND);
  check("a click on a key and another key change it", await shows(FIND, "G"));
  await set(OPEN, "g", COMMAND);
  check("a key that something else had moves, and the reader is told", await shows(OPEN, "G") && await cap(FIND) === "No key" && (await word()).includes(FIND));
  await set(OPEN, "c", COMMAND);
  check("a key that the system needs is not taken, and another one can be pressed", await cap(OPEN) === "Press a key" && (await word()).includes(mac ? "⌘C" : "Ctrl+C"));
  await type("Escape");
  check("Esc leaves a key as it was, and the settings stay", await shows(OPEN, "G") && await page.js(`return ${isSet}`));
  await page.js(`${keyRow(OPEN)}.querySelector(".first").click()`);
  await sleep(150);
  check("one key can go back to how it was", await shows(OPEN, "O"));
  await set(FIND, "g", COMMAND);
  await type("Escape");
  check("the next Esc closes the settings", !await page.js(`return ${isSet}`));
  const seeks = async () => { await page.js(`document.activeElement.blur()`); await type("g", COMMAND); return page.js(`return document.activeElement.id === "filter"`); };
  const isFound = await seeks();
  await page.go(`${base}/`);
  await page.until("the start page once more", `document.querySelectorAll(".node").length === 9`);
  await sleep(300);
  check("the new key works, and also after a new start", isFound && await seeks());
  await type(",", COMMAND);
  await page.until("the settings by their key", isSet);
  await page.click(".settings .all-back");
  await sleep(150);
  check("all keys can go back", await shows(FIND, "F") && await page.js(`return !document.querySelector(".key-row .first")`));
  await page.click(".settings .close");

  await page.click("#topic");
  const isOpen = await page.js(`return !document.querySelector("#topic-form").hidden && document.activeElement.id === "topic-title"`);
  await type("Escape");
  check("Esc closes the form of a topic", isOpen && await page.js(`return document.querySelector("#topic-form").hidden`));

  // another model
  await page.js(`const c = document.querySelector("#engine-choice"); c.value = "local 0"; c.dispatchEvent(new Event("change"))`);
  await page.until("a model of this computer", `document.querySelector("#problem").textContent === "Saved."`);
  check("it helps from now on", run(["engine"]).startsWith("In use: small:2b") && await page.js(`return !document.querySelector(".service")
    && document.querySelector("#engine-choice").selectedOptions[0].textContent === "small:2b, on this computer"`));
  await page.js(`const c = document.querySelector("#engine-choice"); c.value = "service"; c.dispatchEvent(new Event("change"))`);
  await page.until("the form for a model", `document.querySelector(".service [name=url]")`);
  await page.js(`document.querySelector(".service").scrollIntoView()`);
  await page.picture("8-model");
  await page.js(`const f = document.querySelector(".service"); f.url.value = "http://localhost:11434/v1"; f.model.value = "small"; f.key.value = "secret";
    f.requestSubmit()`);
  await page.until("the model is saved", `document.querySelector(".service [name=key]").placeholder.startsWith("saved")`);
  check("the key is not shown again", await page.js(`return document.querySelector(".service [name=key]").value === "" && !document.body.innerHTML.includes("secret")`));
  check("the model is chosen", run(["engine"]).startsWith("In use: small"));

  await page.size(760, 900);
  await sleep(300);
  await page.picture("9-narrow");
  check("the map follows the window", await page.js(`return ${inView}`));
  check("nothing hangs over the edge", await page.js("return document.documentElement.scrollWidth <= innerWidth"));

  // the bar of the built in browser, with an answer put in: only the real window has a site to show (tools/browser.py)
  const errors = page.errors.length;
  await page.size(1180, 92);
  await page.go(`${base}/web/browser.html`);
  const bar = seen => page.js(`window.fetch = async () => new Response(JSON.stringify(${JSON.stringify({ url: "https://journal.example/paper",
    search: "google", wanted: "A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34.", ...seen })}))`);
  await bar({ pdf: "https://journal.example/x.pdf" });
  await page.until("the bar with a PDF", `!document.getElementById("import").disabled`);
  await page.picture("15-bar");
  await page.js(`window.asked = []; const answer = window.fetch; window.fetch = (url, order) => { if (order?.body) window.asked.push([url, order.body]); return answer(); }`);
  await page.js(`const s = document.querySelector("#search"); s.value = "google"; s.dispatchEvent(new Event("change"))`);
  check("the reader can turn to Google", await page.js(`return window.asked.join()`) === '/api/browser/search,{"with":"google"}');
  check("the bar fits its place", await page.js("return document.documentElement.scrollHeight <= 92 && document.querySelector('#search').value === 'google'"));
  await bar({ pdf: "https://journal.example/x.pdf", imported: "papers/x" });
  await page.until("the bar after the import", `document.getElementById("state").innerText.startsWith("Imported")`);
  check("nothing is imported twice", await page.js(`return document.getElementById("import").disabled`));
  page.errors.length = errors;          // without a window the program refuses to look
}, REFUSALS);
