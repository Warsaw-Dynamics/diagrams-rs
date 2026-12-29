import { createDiagramRenderer } from "./diagram.js";
import { EXAMPLES } from "./examples.js";
import { embedFonts } from "./fonts.js";

const TYPING_PAUSE_MS = 150;
const ZOOM_STEP = 1.25;
const MAX_FILE_BYTES = 256 * 1024;

const element = (id) => document.getElementById(id);
const [source, picture, stage, message, facts] = ["source", "picture", "stage", "message", "facts"].map(element);
const [example, language, diagram, file] = ["example", "language", "diagram", "file"].map(element);

let renderer;
let size = { width: 0, height: 0 };
/** undefined: as large as fits */
let zoom;

function showZoom() {
  const style = getComputedStyle(stage);
  const room = {
    width: stage.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight),
    height: stage.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom),
  };
  const scale = zoom ?? Math.min(1, room.width / size.width, room.height / size.height);
  picture.style.width = `${size.width * scale}px`;
  picture.style.height = `${size.height * scale}px`;
  element("zoom").textContent = `${Math.round(scale * 100)} %`;
  element("fit").setAttribute("aria-pressed", String(zoom === undefined));
  return scale;
}

function changeZoom(factor) {
  zoom = Math.min(8, Math.max(0.05, showZoom() * factor));
  showZoom();
}

function showDiagrams(titles) {
  const chosen = Math.max(0, diagram.selectedIndex);
  diagram.replaceChildren(...titles.map((title, index) => new Option(title, index)));
  diagram.selectedIndex = Math.min(chosen, titles.length - 1);
  diagram.hidden = titles.length < 2;
}

async function showPicture(svg) {
  const [, width, height] = /<svg[^>]* width="([\d.]+)"[^>]* height="([\d.]+)"/.exec(svg) ?? [];
  const next = new Image();
  next.src = URL.createObjectURL(new Blob([await embedFonts(svg)], { type: "image/svg+xml" }));
  await next.decode();
  const old = picture.src;
  size = { width: Number(width ?? next.naturalWidth), height: Number(height ?? next.naturalHeight) };
  picture.src = next.src;
  picture.hidden = false;
  if (old) URL.revokeObjectURL(old);
  showZoom();
}

const choices = () => ({ language: language.value, diagram: Math.max(0, diagram.selectedIndex) });

async function draw() {
  if (source.value.trim() === "") {
    picture.hidden = true;
    showDiagrams([]);
    message.textContent = "";
    facts.textContent = "Type or open a diagram";
    return;
  }
  const begin = performance.now();
  try {
    const { data, info } = await renderer.render(source.value, choices());
    const time = performance.now() - begin;
    await showPicture(data);
    showDiagrams(info.diagrams);
    picture.classList.remove("old");
    message.textContent = info.diagnostics.join("\n");
    const name = info.language === "dot" ? "DOT" : "PlantUML";
    facts.textContent = `${name}, ${info.family} · ${size.width} × ${size.height} · ${time.toFixed(0)} ms`;
  } catch (error) {
    if (error.info) showDiagrams(error.info.diagrams);
    // the last good picture stays, paler
    picture.classList.add("old");
    message.textContent = error.message;
    facts.textContent = "";
  }
}

/** Draws the newest text; what was typed meanwhile is drawn once after it. */
let running;
let isOutdated = false;
async function redraw() {
  isOutdated = true;
  if (running) return running;
  running = (async () => {
    while (isOutdated) {
      isOutdated = false;
      await draw();
    }
  })();
  await running;
  running = undefined;
}

function setSource(text) {
  source.value = text;
  diagram.replaceChildren();
  zoom = undefined;
  return redraw();
}

async function save(format) {
  try {
    const { data } = await renderer.render(source.value, { ...choices(), format });
    const type = format === "svg" ? "image/svg+xml" : "image/png";
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([format === "svg" ? await embedFonts(data) : data], { type }));
    link.download = `diagram.${format}`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  } catch (error) {
    message.textContent = error.message;
  }
}

async function openFile(chosen) {
  if (chosen === undefined) return;
  if (chosen.size > MAX_FILE_BYTES) {
    message.textContent = `${chosen.name} has ${chosen.size} bytes; at most ${MAX_FILE_BYTES} can be drawn`;
    return;
  }
  await setSource(await chosen.text());
}

let typing;
source.addEventListener("input", () => {
  clearTimeout(typing);
  typing = setTimeout(redraw, TYPING_PAUSE_MS);
});
example.replaceChildren(...EXAMPLES.map(({ title }) => new Option(title)));
example.addEventListener("change", () => {
  language.value = "auto";
  setSource(EXAMPLES[example.selectedIndex].source);
});
language.addEventListener("change", redraw);
diagram.addEventListener("change", redraw);
file.addEventListener("change", () => openFile(file.files[0]));
document.addEventListener("dragover", (event) => event.preventDefault());
document.addEventListener("drop", (event) => {
  event.preventDefault();
  openFile(event.dataTransfer.files[0]);
});
element("larger").addEventListener("click", () => changeZoom(ZOOM_STEP));
element("smaller").addEventListener("click", () => changeZoom(1 / ZOOM_STEP));
element("fit").addEventListener("click", () => {
  zoom = undefined;
  showZoom();
});
stage.addEventListener("wheel", (event) => {
  if (!event.ctrlKey) return;
  event.preventDefault();
  changeZoom(event.deltaY < 0 ? 1.1 : 1 / 1.1);
}, { passive: false });
new ResizeObserver(() => {
  if (!picture.hidden) showZoom();
}).observe(stage);
element("svg").addEventListener("click", () => save("svg"));
element("png").addEventListener("click", () => save("png"));

message.textContent = "Loading…";
try {
  renderer = await createDiagramRenderer();
  await setSource(EXAMPLES[0].source);
} catch (error) {
  message.textContent = error.message;
}
