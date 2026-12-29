export type Language = "auto" | "plantuml" | "dot";

export interface RendererOptions {
  /** Where the files of this package lie, when not beside this module. Relative to the page. Ends with a slash. */
  baseUrl?: string | URL;
}

export interface SvgOptions {
  format?: "svg";
  /** Default "auto": found from the source. */
  language?: Language;
  /** Which diagram of a source that holds several, from 0. */
  diagram?: number;
  scheme?: "light" | "dark";
}

export interface PngOptions extends Omit<SvgOptions, "format"> {
  format: "png";
  /** Pixels for each pixel of the picture, 1 by default. The PNG has at most 4096 on each axis and is made smaller to fit. */
  scale?: number;
}

export interface DiagramInfo {
  language: "plantuml" | "dot";
  /** Such as "sequence" or "digraph"; empty when nothing was drawn. */
  family: string;
  /** What was left out of the picture, or drawn in another way. */
  diagnostics: string[];
  /** The titles of all diagrams of the source. */
  diagrams: string[];
}

export interface Drawn<Data> {
  data: Data;
  info: DiagramInfo;
}

/** What a failed render rejects with. */
export interface DiagramError extends Error {
  info?: DiagramInfo;
}

export interface DiagramRenderer {
  /** Resolves to SVG text. Rejects with a DiagramError, also after 10 seconds. */
  render(source: string, options?: SvgOptions): Promise<Drawn<string>>;
  /** Resolves to the bytes of a PNG file. */
  render(source: string, options: PngOptions): Promise<Drawn<Uint8Array<ArrayBuffer>>>;
  /** Ends the worker. Renders that still run reject. */
  close(): void;
}

/** Starts a PlantUML and DOT renderer in a Web Worker of its own. */
export function createDiagramRenderer(options?: RendererOptions): Promise<DiagramRenderer>;

/** Puts the fonts of an SVG into it, so that it looks the same where they are not installed. */
export function embedFonts(svg: string, options?: RendererOptions): Promise<string>;
