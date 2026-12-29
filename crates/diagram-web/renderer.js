import { embedFonts } from "./fonts.js";
import { drawPng } from "./png.js";

const START_SECONDS = 30;
const RENDER_SECONDS = 10;

/** Browsers start no worker from another origin, such as a CDN, but let a local one import it. */
function importWorker(url) {
  const code = new Blob([`import ${JSON.stringify(String(url))};`], { type: "text/javascript" });
  const local = URL.createObjectURL(code);
  const worker = new Worker(local, { type: "module" });
  setTimeout(() => URL.revokeObjectURL(local), START_SECONDS * 1000);
  return worker;
}

function openWorker(baseUrl) {
  if (baseUrl !== undefined) return importWorker(new URL("diagram-worker.js", new URL(baseUrl, document.baseURI)));
  try {
    // bundlers look for exactly this expression
    return new Worker(new URL("./diagram-worker.js", import.meta.url), { type: "module" });
  } catch (error) {
    if (error.name !== "SecurityError") throw error;
    const here = import.meta.url;
    return importWorker(new URL("diagram-worker.js", here));
  }
}

/** Starts a renderer with the module at `wasmUrl`. `baseUrl` is where the caller keeps the files of this package. */
export async function openRenderer({ wasmUrl, baseUrl }) {
  if (typeof Worker === "undefined") {
    throw new Error("diagrams are drawn in a Web Worker, which is missing here; Node has an entry point of its own");
  }
  const pending = new Map();
  let worker;
  let nextId = 0;
  let isClosed = false;

  function stop(error) {
    worker.terminate();
    for (const request of pending.values()) {
      clearTimeout(request.timer);
      request.reject(error);
    }
    pending.clear();
  }

  function send(message, seconds) {
    const id = ++nextId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        stop(new Error(`the diagram took more than ${seconds} seconds`));
        start().catch(() => {});
      }, seconds * 1000);
      pending.set(id, { resolve, reject, timer });
      worker.postMessage({ id, ...message });
    });
  }

  function start() {
    worker = openWorker(baseUrl);
    worker.onmessage = ({ data }) => {
      const request = pending.get(data.id);
      if (request === undefined) return;
      pending.delete(data.id);
      clearTimeout(request.timer);
      if (data.ok) request.resolve({ data: data.data, info: data.info });
      else request.reject(Object.assign(new Error(data.data), { info: data.info }));
    };
    worker.onerror = (event) => stop(new Error(`diagram worker failed: ${event.message}`));
    return send({ type: "init", wasmUrl: wasmUrl.href }, START_SECONDS);
  }

  await start();
  return Object.freeze({
    /**
     * Returns { data, info }: SVG text or PNG bytes, and the language, family, diagnostics and diagrams of the source.
     * language: "auto", "plantuml" or "dot"; diagram: which one of a source that holds several; scheme: "light" or "dark";
     * scale: how many pixels of a PNG stand for one of the picture. An error may have an `info` too.
     */
    async render(source, { format = "svg", language = "auto", diagram = 0, scheme = "light", scale = 1 } = {}) {
      if (isClosed) throw new Error("diagram renderer is closed");
      if (format !== "svg" && format !== "png") throw new Error(`unknown format ${JSON.stringify(format)}: use "svg" or "png"`);
      const now = Math.floor(Date.now() / 1000);
      const drawn = await send({ type: "render", request: { source, language, diagram, scheme, now } }, RENDER_SECONDS);
      if (format === "svg") return drawn;
      return { data: await drawPng(await embedFonts(drawn.data, { baseUrl }), scale), info: drawn.info };
    },
    close() {
      isClosed = true;
      stop(new Error("diagram renderer is closed"));
    },
  });
}
