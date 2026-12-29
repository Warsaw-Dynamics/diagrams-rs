import type { DiagramRenderer, RendererOptions } from "./diagram.js";

export * from "./diagram.js";

/** Starts a renderer for DOT alone, from a much smaller WASM file, in a Web Worker of its own. */
export function createDiagramRenderer(options?: RendererOptions): Promise<DiagramRenderer>;
