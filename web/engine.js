// The choice of who helps, at the foot of the start page.
import { $, ask, make } from "./common.js";

let tell = () => {};

const NO_MODEL = "Ollama has no model yet that can help here. A small one that works is gemma4:e2b-it-qat (4.3 GB). "
  + "Get it once with this command: ollama pull gemma4:e2b-it-qat";

/** `asking`: the reader wants to give the address of a model. */
function draw(engine, asking = !!engine.service && !engine.local.some(m => m.chosen)) {
  const { service, local, asleep } = engine, known = engine.known.some(k => k.chosen);
  const choice = make("select", { id: "engine-choice" },
    ...(known || service ? [] : [make("option", { value: "", selected: true,
      textContent: `${engine.name}, your own command` })]),
    ...engine.known.map(k => make("option", { value: k.key, selected: k.chosen && !asking,
      disabled: !k.installed && !k.chosen, textContent: k.installed ? k.about : `${k.about}, not installed` })),
    ...local.map((m, i) => make("option", { value: `local ${i}`, selected: m.chosen && !asking, textContent: `${m.name}, on this computer` })),
    asleep ? make("option", { value: "wake", textContent: "A model on this computer (starts Ollama)" }) : null,
    make("option", { value: "service", selected: asking, textContent: "Any other model, by its address" }));
  const choose = async (order, done = () => "Saved.") => {
    try {
      const now = await ask("/api/engine", order);
      draw(now);
      tell(done(now));
    } catch (e) { tell(e.message); }
  };
  choice.onchange = () => {
    if (choice.value === "service") return draw(engine, true);
    if (choice.value === "wake") {
      tell("Starting Ollama.");
      return choose({ engine: "wake" }, now => now.local.length ? "Your own models are in the list now. Choose one." : NO_MODEL);
    }
    const own = local.find((_, i) => choice.value === `local ${i}`);
    return choose(own ? { engine: "service", url: own.url, model: own.name } : { engine: choice.value });
  };
  $("engine").replaceChildren(make("label", { htmlFor: "engine-choice", textContent: "Who helps you" }), choice,
    ...(asking ? [serviceForm(service, choose)] : []),
    make("small", { textContent: "The helper reads the paper and your words, so they go to the company that runs it. "
      + "A model on this computer keeps them here and needs no internet. Keep patient data, unpublished work and confidential documents out of Paperthread." }));
}

function serviceForm(service, choose) {
  const field = (name, label, more) => make("label", { textContent: label }, make("input", { name, ...more }));
  const form = make("form", { className: "service" },
    field("url", "Address", { value: service?.url ?? "", required: true, spellcheck: false,
      placeholder: "https://api.openai.com/v1" }),
    field("model", "Model", { value: service?.model ?? "", required: true, spellcheck: false,
      placeholder: "the name that the service uses" }),
    field("key", "Key", { type: "password", autocomplete: "off",
      placeholder: service?.key ? "saved, leave empty to keep it" : "leave empty if it needs none" }),
    make("button", { textContent: "Use this model" }));
  form.onsubmit = e => {
    e.preventDefault();
    choose({ engine: "service", ...Object.fromEntries(new FormData(form)) });
  };
  return form;
}

export async function setUpEngine(say) {
  tell = say;
  draw(await ask("/api/engine"));
}
