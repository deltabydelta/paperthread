// A line between two parts of the page. The reader pulls it, or moves it with the arrow keys, and its place is kept.
import { $ } from "./common.js";

const LEAST = 10, MOST = 80;      // percent; what a part needs at least is in the style

/**
 * `id` is the line. The style value `value` on the element `on` gets the share in percent, and `keep` is its name in the
 * browser's store. `share(event)` is the share that a pointer asks for, `now()` the one that is on the page.
 * `less` and `more` are the arrow keys.
 */
export function setUpDivider({ id, on, value, keep, share, now, less, more }) {
  const line = $(id);
  const tell = percent => line.setAttribute("aria-valuenow", Math.round(percent));

  function put(percent) {
    const p = Math.min(Math.max(percent, LEAST), MOST);
    on.style.setProperty(value, `${p}%`);
    on.classList.add(`own-${keep}`);
    localStorage.setItem(keep, p);
    tell(p);
  }

  const kept = Number(localStorage.getItem(keep));
  if (kept) put(kept);
  else tell(now());
  line.ariaValueMin = LEAST;
  line.ariaValueMax = MOST;
  line.addEventListener("pointerdown", e => {
    line.setPointerCapture(e.pointerId);
    const held = now() - share(e);        // the line is not taken exactly at its edge
    const move = m => put(share(m) + held);
    line.addEventListener("pointermove", move);
    line.addEventListener("lostpointercapture", () => line.removeEventListener("pointermove", move), { once: true });
  });
  line.addEventListener("keydown", e => {
    const by = { [less]: -2, [more]: 2 }[e.key];
    if (!by) return;
    e.preventDefault();
    put(now() + by);
  });
}
