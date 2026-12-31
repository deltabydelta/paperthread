// What a pressed key is called, and how it is written for the reader.
import assert from "node:assert/strict";
import { test } from "node:test";
import { isAllowed, keyOf, writtenAs } from "../web/keys.js";

/** A key as the browser reports it: "L" with { metaKey: true } and so on. */
const pressed = (key, code, held = {}) => ({ key, code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...held });

test("Command on a Mac and Ctrl elsewhere are the same key", () => {
  assert.equal(keyOf(pressed("l", "KeyL", { metaKey: true }), true), "mod+l");
  assert.equal(keyOf(pressed("l", "KeyL", { ctrlKey: true }), false), "mod+l");
  assert.equal(keyOf(pressed("l", "KeyL", { ctrlKey: true }), true), "ctrl+l");
});

test("the order of what is held never matters", () => {
  assert.equal(keyOf(pressed("Z", "KeyZ", { shiftKey: true, metaKey: true }), true), "mod+shift+z");
  assert.equal(keyOf(pressed("Å", "KeyA", { shiftKey: true, altKey: true, metaKey: true, ctrlKey: true }), true), "mod+ctrl+alt+shift+a");
});

test("letters follow the keyboard of the reader, and their place where the keyboard prints no Latin letter", () => {
  assert.equal(keyOf(pressed("z", "KeyY", { metaKey: true }), true), "mod+z");          // a German keyboard
  assert.equal(keyOf(pressed("д", "KeyL", { metaKey: true }), true), "mod+l");          // a Russian one
  assert.equal(keyOf(pressed("Dead", "KeyE", { altKey: true }), true), "alt+e");
});

test("numbers are numbers, also with Shift and on a French keyboard", () => {
  assert.equal(keyOf(pressed("&", "Digit1", { metaKey: true }), true), "mod+1");
  assert.equal(keyOf(pressed("!", "Digit1", { shiftKey: true }), true), "shift+1");
});

test("plus and the key that it shares are one", () => {
  assert.equal(keyOf(pressed("=", "Equal", { metaKey: true }), true), "mod+=");
  assert.equal(keyOf(pressed("+", "Equal", { metaKey: true, shiftKey: true }), true), "mod+=");
  assert.equal(writtenAs("mod+=", true), "⌘+");
});

test("a key that is only held is none yet", () => {
  for (const key of ["Shift", "Meta", "Control", "Alt", "CapsLock"]) assert.equal(keyOf(pressed(key, `${key}Left`), true), null, key);
});

test("they are written as on the keys", () => {
  assert.equal(writtenAs("mod+shift+z", true), "⇧⌘Z");
  assert.equal(writtenAs("mod+shift+z", false), "Ctrl+Shift+Z");
  assert.equal(writtenAs("mod+ctrl+alt+f5", true), "⌃⌥⌘F5");
  assert.equal(writtenAs("j", true), "J");
  assert.equal(writtenAs("", true), "");
});

test("keys that the system or the writing needs are not given away", () => {
  for (const key of ["mod+q", "mod+w", "mod+h", "mod+m", "mod+c", "mod+v", "mod+x", "mod+a", "mod+enter", "enter", "shift+enter", "tab", "space", "arrowdown", "backspace", "escape", "mod+escape"]) assert.equal(isAllowed(key), false, key);
  for (const key of ["mod+l", "j", "shift+j", "f5", "mod+shift+c", "alt+arrowdown", "mod+[", "?"]) assert.equal(isAllowed(key), true, key);
});
