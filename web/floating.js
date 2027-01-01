// A small sheet beside a place on the page: the card of a reference, a menu, a question.
import { make } from "./common.js";
import { onEscape } from "./escape.js";

let shown = null;       // only one at a time

export function floating(className, closed = () => {}) {
  const sheet = make("div", { className: `floating ${className}`, hidden: true, tabIndex: -1 });
  document.body.append(sheet);
  const self = {
    fill: (...children) => { const at = sheet.scrollTop; sheet.replaceChildren(...children.filter(Boolean)); sheet.scrollTop = at; },
    /** `box` is what it belongs to. It goes below, or above when there is more room. */
    show(box) {
      if (shown !== self) shown?.close();
      shown = self;
      sheet.hidden = false;
      const below = innerHeight - box.bottom - 16, above = box.top - 16, up = below < 260 && above > below;
      sheet.style.maxHeight = `${Math.max(up ? above : below, 160)}px`;
      sheet.style.left = `${Math.max(8, Math.min(box.left, innerWidth - sheet.offsetWidth - 8))}px`;
      Object.assign(sheet.style, up ? { top: "auto", bottom: `${innerHeight - box.top + 8}px` } : { top: `${box.bottom + 8}px`, bottom: "auto" });
      self.focus();
    },
    close() {
      if (sheet.hidden) return;
      sheet.hidden = true;
      if (shown === self) shown = null;
      closed();
    },
    /** After its content has changed, so that the keys go on to work. */
    focus: () => sheet.focus({ preventScroll: true }),
    get isOpen() { return !sheet.hidden; },
  };
  return self;
}

export const closeFloating = () => { const was = !!shown; shown?.close(); return was; };
addEventListener("pointerdown", e => { if (shown && !e.target.closest(".floating")) shown.close(); }, true);
onEscape("sheet", closeFloating);
