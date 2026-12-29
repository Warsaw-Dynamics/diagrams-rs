import { createEngine } from "./wasm-abi.js";

let module;
let engine;

async function restart() {
  engine = createEngine((await WebAssembly.instantiate(module, {})).exports);
}

async function initialize({ wasmUrl }) {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`cannot fetch ${wasmUrl}: HTTP ${response.status}`);
  module = await WebAssembly.compile(await response.arrayBuffer());
  await restart();
  return { ok: true };
}

async function render(request) {
  if (engine === undefined) throw new Error("diagram worker is not initialized");
  try {
    return engine.render(request);
  } catch (error) {
    if (!(error instanceof WebAssembly.RuntimeError || error instanceof RangeError)) throw error;
    // its memory may be broken after a crash
    await restart();
    throw new Error(`the diagram engine crashed and was restarted: ${error.message}`);
  }
}

// one after the other, as they come
let last = Promise.resolve();

self.onmessage = ({ data: { id, type, ...data } }) => {
  last = last.then(async () => {
    try {
      self.postMessage({ id, ...(await (type === "init" ? initialize(data) : render(data.request))) });
    } catch (error) {
      self.postMessage({ id, ok: false, data: String(error?.message ?? error) });
    }
  });
};
