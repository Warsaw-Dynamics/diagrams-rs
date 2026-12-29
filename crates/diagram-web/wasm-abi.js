const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });

/** Calls the exports of one instance of diagram_web.wasm. */
export function createEngine(wasm) {
  if (!(wasm.memory instanceof WebAssembly.Memory)) {
    throw new Error("diagram WASM does not export memory");
  }

  function withInput(bytes, use) {
    const pointer = wasm.diagram_alloc(bytes.length);
    if (pointer === 0) {
      throw new Error(`diagram input of ${bytes.length} bytes is empty or too large`);
    }
    new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
    const result = use(pointer, bytes.length);
    wasm.diagram_free(pointer, bytes.length);
    return result;
  }

  const copy = (pointer, length) => new Uint8Array(wasm.memory.buffer, pointer, length).slice();

  return Object.freeze({
    /** Returns { ok, data, info }: SVG text or an error message, and what is known about the diagram. */
    render(request) {
      const handle = withInput(encoder.encode(JSON.stringify(request)), wasm.diagram_render);
      const ok = !wasm.diagram_output_is_error(handle);
      const bytes = copy(wasm.diagram_output_data(handle), wasm.diagram_output_len(handle));
      const info = JSON.parse(decoder.decode(copy(wasm.diagram_info_data(handle), wasm.diagram_info_len(handle))));
      wasm.diagram_output_free(handle);
      return { ok, data: decoder.decode(bytes), info };
    },
  });
}
