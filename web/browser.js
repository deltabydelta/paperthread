// The bar above a site in the built in browser. The site itself is a view of its own, which this page never touches.
import { $, ask, button } from "./common.js";

const box = $("address"), search = $("search"), importer = $("import");

function says({ opening, importing, imported, problem, pdf, loading, wanted }) {
  if (imported) return ["Imported. You can go on to the next paper, or close this window.", button("Close", () => act("close"))];
  if (importing) return ["Importing the PDF."];
  if (opening) return ["Waiting for the PDF. It is imported as soon as it shows. If the site asks you something, answer it below. If it shows a button for the PDF, press that."];
  if (problem) return [problem];
  if (pdf) return ["This page has the PDF."];
  if (loading) return ["Loading."];
  return [wanted ? `Looking for: ${wanted}` : "Open the PDF of a paper, then import it."];
}

function draw(seen) {
  if (document.activeElement !== box) box.value = seen.url;
  if (document.activeElement !== search) search.value = seen.search;
  importer.disabled = !seen.pdf || seen.importing || !!seen.imported;
  $("state").replaceChildren(...says(seen));
  $("state").classList.toggle("problem", !!seen.problem && !seen.importing);
}

async function act(name, order = {}) {
  try { draw(await ask(`/api/browser/${name}`, order)); } catch { /* the window is closing */ }
}

for (const name of ["back", "forward", "reload", "import"]) $(name).onclick = () => act(name);
$("go").onsubmit = event => { event.preventDefault(); box.blur(); act("go", { to: box.value }); };
box.onfocus = () => box.select();
search.onchange = () => { search.blur(); act("search", { with: search.value }); };

// macOS lays the title of the window over this view, so only a part of it may be seen
const measure = () => act("room", { height: innerHeight });
addEventListener("resize", measure);
measure();

const look = async () => { try { draw(await ask("/api/browser")); } catch { /* the next look may work */ } };
look();
setInterval(look, 700);
