// Tests in WebKit what Chrome cannot show: node tools/webkit.mjs
// The Mac app draws its pages with WebKit. It forgets things that Chrome keeps, for example a file input that nothing holds
// while the person still looks for the file. Needs a Mac with a screen and its command line tools. Run cargo build first.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pdf } from "./sample.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const PROGRAM = process.env.PAPERTHREAD ?? join(ROOT, "target/debug/paperthread");
const THINKING = 5;                  // seconds until the person has found the file
const home = mkdtempSync(join(tmpdir(), "paperthread-webkit-"));
const library = join(home, "knowledge");
const nowhere = "http://127.0.0.1:9";   // no register and no local model is asked
const env = { ...process.env, PAPERTHREAD_REGISTERS: nowhere, OLLAMA_HOST: nowhere, HOME: home, XDG_CACHE_HOME: join(home, "cache"), PAPERTHREAD_WEB: join(ROOT, "web") };

function viewer() {
  const [source, built] = [join(ROOT, "tools/webkit.swift"), join(ROOT, "target/tools/webkit")];
  const age = path => statSync(path, { throwIfNoEntry: false })?.mtimeMs ?? 0;
  if (age(built) < age(source)) {
    mkdirSync(join(ROOT, "target/tools"), { recursive: true });
    const done = spawnSync("swiftc", ["-O", source, "-o", built], { encoding: "utf8" });
    if (done.status !== 0) throw new Error(`swiftc: ${done.stderr ?? done.error}`);
  }
  return built;
}

function run(...args) {
  const done = spawnSync(PROGRAM, ["--library", library, ...args], { env, encoding: "utf8" });
  if (done.status !== 0) throw new Error(`${args.join(" ")}: ${done.stderr}`);
  return done.stdout.trim();
}

const paper = (name, ...lines) => {
  const file = join(home, `${name}.pdf`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, pdf([lines.map((t, i) => [70, 760 - 18 * i, t])]), "latin1");
  return file;
};

const press = (...labels) => `for (const label of ${JSON.stringify(labels)}) {
  let found;
  for (let i = 0; !found && i < 200; i++) {
    found = [...document.querySelectorAll("button")].find(b => b.textContent.trim() === label && b.offsetWidth);
    if (!found) await new Promise(r => setTimeout(r, 50));
  }
  if (!found) throw new Error("no button " + label);
  found.click();
}`;

const webkit = viewer();
const server = spawn(PROGRAM, ["--library", library, "serve"], { env, stdio: ["ignore", "pipe", "inherit"] });
const start = new URL(await new Promise(r => server.stdout.once("data", d => r(String(d).trim()))));
const at = page => { const url = new URL(start); url.pathname = page; return url.href; };

let wrong = 0;
function check(what, page, file, pressing, condition) {
  const said = spawnSync(webkit, [at(page), file, String(THINKING), pressing, condition], { encoding: "utf8" }).stdout.trim();
  if (said !== "ok") wrong++;
  console.log(said === "ok" ? `  ok  ${what}` : `  WRONG  ${what}: ${said}`);
}

try {
  const open = run("open", paper("Citing 2021", "Flow was measured in glass tubes [1].", "References",
    "[1] A. Smith, Flow in long and very narrow glass tubes, J. Flow 12 (2019) 34."), "--no-window");
  check("a file that is chosen slowly on the start page opens", "/", paper("Slow 2022", "This paper was chosen after some seconds."),
    press("Open a file"), `location.pathname.startsWith("/read/papers/slow")`);
  check("a file that is chosen slowly lies beside the open paper", `/read/${open}`, paper("Beside 2023", "This one was put beside the other."),
    press("+ Add", "Choose a file"), `document.querySelector(".tabs")?.innerText.includes("Beside 2023")`);
  const folder = dirname(paper("Two papers/First 2020", "This is the first of two papers."));
  paper("Two papers/inside/Second 2021", "This is the second one, in a folder of its own.");
  check("a folder that is chosen slowly opens as a project", "/", folder, press("Open a folder"),
    `location.pathname === "/read/projects/two-papers" && document.querySelectorAll(".tab").length === 2`);
  const pulled = dirname(paper("Pulled papers/Third 2022", "This is the first of the papers that were dropped."));
  paper("Pulled papers/inside/Fourth 2023", "This is the other one of them.");
  check("a folder that is dropped opens as a project", "/", pulled, "drop",
    `location.pathname === "/read/projects/pulled-papers" && document.querySelectorAll(".tab").length === 2`);
} finally {
  server.kill();
  await new Promise(r => setTimeout(r, 300));
  rmSync(home, { recursive: true, force: true, maxRetries: 5 });
}
if (wrong) process.exit(1);
