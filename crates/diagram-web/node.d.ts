import type { Drawn, SvgOptions } from "./diagram.js";

export type { DiagramError, DiagramInfo, Drawn, Language, SvgOptions } from "./diagram.js";

export interface NodeRendererOptions {
  /** A file: URL of the folder with the files of this package, when not this module's own. Ends with a slash. */
  baseUrl?: string | URL;
}

export interface NodeDiagramRenderer {
  /** Resolves to SVG text; rejects with a DiagramError. Holds the thread while it draws, without a time limit. */
  render(source: string, options?: Omit<SvgOptions, "format">): Promise<Drawn<string>>;
  close(): void;
}

/** Starts a PlantUML and DOT renderer for Node. */
export function createDiagramRenderer(options?: NodeRendererOptions): Promise<NodeDiagramRenderer>;
