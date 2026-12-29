import { readFile } from "node:fs/promises";
import { createEngine } from "./wasm-abi.js";

/**
 * Starts a PlantUML and DOT renderer for Node. It draws SVG on the calling thread, which waits; nothing stops a diagram
 * that takes long, so draw those of strangers in a worker thread that can be ended.
 */
export async function createDiagramRenderer({ baseUrl = import.meta.url } = {}) {
  const module = await WebAssembly.compile(await readFile(new URL("pkg/diagram_web.wasm", baseUrl)));
  const start = async () => createEngine((await WebAssembly.instantiate(module, {})).exports);
  let engine = await start();
  let isClosed = false;
  return Object.freeze({
    /** Returns { data, info } as the renderer for browsers does; `data` is always SVG text. */
    async render(source, { language = "auto", diagram = 0, scheme = "light" } = {}) {
      if (isClosed) throw new Error("diagram renderer is closed");
      const now = Math.floor(Date.now() / 1000);
      const drawn = await draw({ source, language, diagram, scheme, now });
      if (drawn.ok) return { data: drawn.data, info: drawn.info };
      throw Object.assign(new Error(drawn.data), { info: drawn.info });
    },
    close() {
      isClosed = true;
      engine = undefined;
    },
  });

  async function draw(request) {
    try {
      return engine.render(request);
    } catch (error) {
      if (!(error instanceof WebAssembly.RuntimeError || error instanceof RangeError)) throw error;
      // its memory may be broken after a crash
      engine = await start();
      throw new Error(`the diagram engine crashed and was restarted: ${error.message}`, { cause: error });
    }
  }
}
