// The small program of tools/webkit.swift, which shows a page in the engine of the Mac app. It is built when it is needed.
import { spawnSync } from "node:child_process";
import { mkdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");

/** The path of the program. */
export function viewer() {
  const [source, built] = [join(ROOT, "tools/webkit.swift"), join(ROOT, "target/tools/webkit")];
  const age = path => statSync(path, { throwIfNoEntry: false })?.mtimeMs ?? 0;
  if (age(built) < age(source)) {
    mkdirSync(join(ROOT, "target/tools"), { recursive: true });
    const done = spawnSync("swiftc", ["-O", source, "-o", built], { encoding: "utf8" });
    if (done.status !== 0) throw new Error(`swiftc: ${done.stderr ?? done.error}`);
  }
  return built;
}
