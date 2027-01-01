// May a script start Chrome? Security software on a computer of an employer can take a browser that a program starts for an attack.
// So nothing does it by itself, and never where the file .claude/no-browser-tests says so.
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";

const LOCK = join(resolve(import.meta.dirname, ".."), ".claude/no-browser-tests");

export function mayStartABrowser(lock = LOCK, wish = process.env.BROWSER_TESTS) {
  if (existsSync(lock)) throw new Error("This would start Chrome, and .claude/no-browser-tests forbids that on this computer.");
  if (wish !== "yes") throw new Error("This would start Chrome. Security software can take that for an attack. Set BROWSER_TESTS=yes if you may do it on this computer.");
}
