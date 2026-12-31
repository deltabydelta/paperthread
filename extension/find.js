// What a page says about a paper: its title, and where its PDF is. It runs in the page, and its value is the answer.
// The extension uses it, and so does the browser inside Paperthread (crates/app/src/browser.rs), which adds a word of its
// own: so this has to stay one expression, without a semicolon at its end.
//
// Sites for scholars name the title and the PDF of a paper in the head of its page. Some have a page of their own that
// shows the PDF in a frame, and its address says nothing about a PDF. The frame itself knows what it holds.
(() => { try {
  const PDF = /\.pdf($|[?#])/i, READER = /\/(e?pdf|pdfdirect|pdfft)([\/?]|$)/i;
  const named = name => document.querySelector(`meta[name="${name}"]`)?.content ?? "";
  const whole = address => address ? new URL(address, location.href).href : "";
  const isShown = e => { try { return e.contentDocument?.contentType === "application/pdf"; } catch { return false; } };
  const frames = [...document.querySelectorAll("iframe, embed, object")].map(e => ({ e, address: e.src || e.data || "" })).filter(f => /^https?:/.test(f.address));
  const framed = frames.find(({ e }) => isShown(e) || e.type === "application/pdf") ?? frames.find(({ address }) => PDF.test(address))
    ?? frames.find(({ address }) => READER.test(address));
  const links = new Map();              // address -> the words of the link
  for (const a of document.querySelectorAll("a[href]")) {
    const address = String(a.href).split("#")[0];
    if (/^https?:/.test(address) && (PDF.test(address) || READER.test(address)) && !links.has(address)) links.set(address, a.textContent.trim().replace(/\s+/g, " ").slice(0, 80));
  }
  return { kind: document.contentType, url: location.href, title: named("citation_title") || document.title,
           pdf: whole(named("citation_pdf_url")), framed: framed?.address ?? "", links: [...links].slice(0, 20) };
} catch { return {}; } })()
