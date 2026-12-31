// What a pressed key is called: "mod+shift+z". "mod" is Command on a Mac and Ctrl elsewhere, so that a setting holds for both.

const HELD = ["Shift", "Control", "Alt", "Meta", "CapsLock", "Fn", "Dead", "Process", "Unidentified"];
/** Keys that the system, the clipboard or the writing needs. */
const KEPT = ["q", "w", "h", "m", "c", "v", "x", "a"].map(key => `mod+${key}`);
const ALONE = /^(shift\+)?(.|f\d+)$/;               // without Command, Ctrl or Option only a sign or F1 to F12
const NEVER = /(^|\+)(enter|escape|tab)$/;
const SIGNS = { "=": "+", space: "Space", arrowup: "↑", arrowdown: "↓", arrowleft: "←", arrowright: "→", backspace: "⌫", delete: "⌦", pageup: "Page Up", pagedown: "Page Down", home: "Home", end: "End" };

/** The name of the key that `e` reports, or null while only Shift or another key to hold is down. */
export function keyOf(e, isMac) {
  // A letter is the one that the keyboard of the reader prints. Its place decides where that is no Latin letter, and with
  // Option, which makes another sign of it. A number is always its place: some keyboards print it only with Shift.
  const [, kind, place] = /^(Key|Digit)(.)$/.exec(e.code) ?? [];
  let key = e.key === " " ? "space" : e.key.toLowerCase(), { shiftKey } = e;
  if (kind === "Digit" || (kind === "Key" && (e.altKey || !/^[a-z]$/.test(key)))) key = place.toLowerCase();
  else if (HELD.includes(e.key)) return null;
  if (key === "+") [key, shiftKey] = ["=", false];              // on many keyboards one key, with and without Shift
  return [(isMac ? e.metaKey : e.ctrlKey) && "mod", isMac && e.ctrlKey && "ctrl", e.altKey && "alt", shiftKey && "shift", key].filter(Boolean).join("+");
}

/** May the reader give this key to something? */
export const isAllowed = key => !KEPT.includes(key) && !NEVER.test(key) && (ALONE.test(key) || /(mod|ctrl|alt)\+/.test(key));

/** Does the key also count in a box in which the reader writes? */
export const worksInBox = key => /(mod|ctrl)\+|^f\d+$/.test(key);

/** As it stands on the keys: "⇧⌘Z", or "Ctrl+Shift+Z". */
export function writtenAs(key, isMac) {
  if (!key) return "";
  const held = key.split("+"), last = held.pop(), sign = SIGNS[last] ?? last.toUpperCase();
  if (!isMac) return [...held.map(h => ({ mod: "Ctrl", alt: "Alt", shift: "Shift", ctrl: "Ctrl" })[h]), sign].join("+");
  return ["ctrl", "alt", "shift", "mod"].filter(h => held.includes(h)).map(h => ({ ctrl: "⌃", alt: "⌥", shift: "⇧", mod: "⌘" })[h]).join("") + sign;
}
