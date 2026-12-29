// The Speak button. The page records, a program on this computer writes the words down, and the words land in the box,
// where they can be corrected before they are sent. The sound is not kept.
const RATE = 16000;             // samples per second, what speech recognition wants
const LONGEST = 30 * 60;        // seconds
const TROUBLE = {
  NotAllowedError: "The microphone is not allowed. Allow it for Paperthread in the settings of your system, or in your browser, then press Speak again.",
  NotFoundError: "No microphone was found.",
};

/** One channel of sound as a WAV file. */
function wav(samples) {
  const view = new DataView(new ArrayBuffer(44 + 2 * samples.length));
  const text = (at, s) => [...s].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
  text(0, "RIFF"); view.setUint32(4, 36 + 2 * samples.length, true); text(8, "WAVEfmt ");
  view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, RATE, true); view.setUint32(28, 2 * RATE, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
  text(36, "data"); view.setUint32(40, 2 * samples.length, true);
  samples.forEach((v, i) => view.setInt16(44 + 2 * i, Math.max(-1, Math.min(1, v)) * 32767, true));
  return view.buffer;
}

const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** Wires a button to a text box. Returns { stop }, which ends a running recording and waits for its words. */
export function speechInto({ button, box, tell }) {
  let recorder = null, kept = null;       // kept: a recording that could not be written down yet

  function show(label, pressed = false) {
    button.setAttribute("aria-pressed", String(pressed));
    button.querySelector("span").textContent = label;
    box.classList.toggle("hearing", pressed);
  }

  async function begin() {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    const mine = new MediaRecorder(stream), pieces = [], started = performance.now();
    const say = () => {
      const seconds = (performance.now() - started) / 1000;
      tell(`Listening, ${clock(seconds)}. Press Stop when you have finished.`);
      if (seconds >= LONGEST) stop();
    };
    mine.ondataavailable = e => pieces.push(e.data);
    mine.finished = new Promise(done => {
      mine.onstop = () => {
        clearInterval(ticking);
        stream.getTracks().forEach(t => t.stop());
        done(new Blob(pieces, { type: mine.mimeType }));
      };
    });
    const ticking = setInterval(say, 1000);
    mine.start();
    recorder = mine;
    show("Stop", true);
    say();
  }

  async function writeDown() {
    show("Speak");
    button.disabled = true;
    tell("Writing it down.");
    try {
      const sound = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(await kept.arrayBuffer());
      const answer = await fetch(`/api/speech?language=${encodeURIComponent(navigator.language)}`, { method: "POST", headers: { "Content-Type": "audio/wav" }, body: wav(sound.getChannelData(0)) });
      if (!answer.ok) throw new Error(await answer.text());
      const { text } = await answer.json();
      kept = null;
      if (text) {
        box.value = (box.value.trim() ? box.value.trimEnd() + " " : "") + text;
        box.dispatchEvent(new Event("input"));
      }
      tell(text ? "Read it over and correct it if needed, then send it." : "I heard no words. Check that the right microphone is chosen.");
    } catch (problem) {
      show("Try again");
      tell(`Your recording is kept, but it was not written down. ${problem.message}`);
      throw problem;
    } finally {
      button.disabled = false;
    }
  }

  async function stop() {
    if (!recorder) return;
    const mine = recorder;
    recorder = null;
    mine.stop();
    kept = await mine.finished;
    await writeDown();
  }

  if (!navigator.mediaDevices) button.hidden = true;     // this window has no microphone
  button.addEventListener("click", async () => {
    try {
      await (recorder ? stop() : kept ? writeDown() : begin());
    } catch (problem) {
      if (!kept) tell(TROUBLE[problem.name] ?? `Recording did not start. ${problem.message}`);
    }
  });
  return { stop };
}
