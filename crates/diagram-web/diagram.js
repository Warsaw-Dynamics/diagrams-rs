import { openRenderer } from "./renderer.js";

export { embedFonts } from "./fonts.js";

/** Starts a PlantUML and DOT renderer in a Web Worker of its own. */
export function createDiagramRenderer({ baseUrl } = {}) {
  return openRenderer({
    wasmUrl: baseUrl === undefined
      ? new URL("./pkg/diagram_web.wasm", import.meta.url)
      : new URL("pkg/diagram_web.wasm", new URL(baseUrl, document.baseURI)),
    baseUrl,
  });
}
