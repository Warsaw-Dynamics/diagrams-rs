import { openRenderer } from "./renderer.js";

export { embedFonts } from "./fonts.js";

/** Starts a renderer for DOT alone, from a much smaller WASM file, in a Web Worker of its own. */
export function createDiagramRenderer({ baseUrl } = {}) {
  return openRenderer({
    wasmUrl: baseUrl === undefined
      ? new URL("./pkg/diagram_web_dot.wasm", import.meta.url)
      : new URL("pkg/diagram_web_dot.wasm", new URL(baseUrl, document.baseURI)),
    baseUrl,
  });
}
