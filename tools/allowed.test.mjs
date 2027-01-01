import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { mayStartABrowser } from "./allowed.mjs";

test("no browser starts without a wish, and a lock is stronger than a wish", () => {
  const folder = mkdtempSync(join(tmpdir(), "test-output-")), lock = join(folder, "lock");
  assert.throws(() => mayStartABrowser(lock, undefined), /BROWSER_TESTS=yes/);
  mayStartABrowser(lock, "yes");
  writeFileSync(lock, "");
  assert.throws(() => mayStartABrowser(lock, "yes"), /forbids/);
  rmSync(folder, { recursive: true });
});

test("every script that can start a browser asks first", () => {
  for (const file of readdirSync(import.meta.dirname).filter(f => f.endsWith(".mjs") && !f.endsWith(".test.mjs"))) {
    const code = readFileSync(join(import.meta.dirname, file), "utf8");
    if (code.includes("--headless")) assert.match(code, /mayStartABrowser\(\)/, file);
  }
});

test("the checks before a commit and a release start no browser", () => {
  for (const file of ["check.sh", "release_mac.sh"]) {
    const ran = readFileSync(join(import.meta.dirname, file), "utf8").split("\n").filter(line => !line.startsWith("#")).join("\n");
    assert.doesNotMatch(ran, /check_browser|(pages|papers|steady|film)\.mjs/, file);
  }
});
