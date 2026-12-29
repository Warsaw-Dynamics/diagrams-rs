/** The font files. Written out one by one, because bundlers find only whole names. build.sh puts them there. */
const FONTS = {
  "NotoSans-Regular": new URL("./pkg/fonts/NotoSans-Regular.ttf", import.meta.url),
  "NotoSans-Bold": new URL("./pkg/fonts/NotoSans-Bold.ttf", import.meta.url),
  "NotoSans-Italic": new URL("./pkg/fonts/NotoSans-Italic.ttf", import.meta.url),
  "NotoSans-BoldItalic": new URL("./pkg/fonts/NotoSans-BoldItalic.ttf", import.meta.url),
  "LiberationSans-Regular": new URL("./pkg/fonts/LiberationSans-Regular.ttf", import.meta.url),
  "LiberationSans-Bold": new URL("./pkg/fonts/LiberationSans-Bold.ttf", import.meta.url),
  "LiberationSans-Italic": new URL("./pkg/fonts/LiberationSans-Italic.ttf", import.meta.url),
  "LiberationSans-BoldItalic": new URL("./pkg/fonts/LiberationSans-BoldItalic.ttf", import.meta.url),
  "LiberationSerif-Regular": new URL("./pkg/fonts/LiberationSerif-Regular.ttf", import.meta.url),
  "LiberationSerif-Bold": new URL("./pkg/fonts/LiberationSerif-Bold.ttf", import.meta.url),
  "LiberationSerif-Italic": new URL("./pkg/fonts/LiberationSerif-Italic.ttf", import.meta.url),
  "LiberationSerif-BoldItalic": new URL("./pkg/fonts/LiberationSerif-BoldItalic.ttf", import.meta.url),
  "LiberationMono-Regular": new URL("./pkg/fonts/LiberationMono-Regular.ttf", import.meta.url),
  "LiberationMono-Bold": new URL("./pkg/fonts/LiberationMono-Bold.ttf", import.meta.url),
  "LiberationMono-Italic": new URL("./pkg/fonts/LiberationMono-Italic.ttf", import.meta.url),
  "LiberationMono-BoldItalic": new URL("./pkg/fonts/LiberationMono-BoldItalic.ttf", import.meta.url),
};

/** The font file family for a family name in our SVGs. Liberation's letters are as wide as those of the names here. */
const FILES = new Map([
  ["noto sans", "NotoSans"],
  ["arial", "LiberationSans"],
  ["helvetica", "LiberationSans"],
  ["liberation sans", "LiberationSans"],
  ["times", "LiberationSerif"],
  ["times-roman", "LiberationSerif"],
  ["times new roman", "LiberationSerif"],
  ["liberation serif", "LiberationSerif"],
  ["courier", "LiberationMono"],
  ["courier new", "LiberationMono"],
  ["liberation mono", "LiberationMono"],
]);

const loaded = new Map();

async function readAsDataUrl(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`cannot fetch font ${url}: HTTP ${response.status}`);
  const blob = new Blob([await response.arrayBuffer()], { type: "font/ttf" });
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

function loadFont(url) {
  if (!loaded.has(url)) {
    const font = readAsDataUrl(url);
    font.catch(() => loaded.delete(url));
    loaded.set(url, font);
  }
  return loaded.get(url);
}

/** The faces an SVG text needs: of each list of families the first one that we have. */
function findFaces(svg) {
  const faces = new Map();
  for (const text of new DOMParser().parseFromString(svg, "image/svg+xml").querySelectorAll("[font-family]")) {
    const names = text.getAttribute("font-family").split(",").map((name) => name.trim().replace(/^["']|["']$/g, ""));
    const name = names.find((each) => FILES.has(each.toLowerCase()));
    if (name === undefined) continue;
    const weight = text.getAttribute("font-weight") ?? "400";
    const isBold = weight === "bold" || Number(weight) >= 600;
    const isItalic = /italic|oblique/.test(text.getAttribute("font-style") ?? "");
    const style = `${isBold ? "Bold" : ""}${isItalic ? "Italic" : ""}` || "Regular";
    faces.set(`${name}/${style}`, { name, isBold, isItalic, file: `${FILES.get(name.toLowerCase())}-${style}` });
  }
  return [...faces.values()];
}

function locate(file, baseUrl) {
  if (baseUrl === undefined) return FONTS[file].href;
  return new URL(`pkg/fonts/${file}.ttf`, new URL(baseUrl, document.baseURI)).href;
}

/** Puts the fonts of an SVG into it, so that it looks the same where they are not installed. */
export async function embedFonts(svg, { baseUrl } = {}) {
  const rules = await Promise.all(findFaces(svg).map(async ({ name, isBold, isItalic, file }) =>
    `@font-face{font-family:"${name}";font-weight:${isBold ? 700 : 400};font-style:${isItalic ? "italic" : "normal"};` +
    `src:url(${await loadFont(locate(file, baseUrl))})}`));
  const start = svg.indexOf(">", svg.indexOf("<svg")) + 1;
  return `${svg.slice(0, start)}<style>${rules.join("")}</style>${svg.slice(start)}`;
}
