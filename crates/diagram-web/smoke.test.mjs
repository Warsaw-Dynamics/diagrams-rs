import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { EXAMPLES } from "./examples.js";
import { createDiagramRenderer } from "./node.js";
import { createEngine } from "./wasm-abi.js";

async function load(name) {
  const module = fs.readFileSync(new URL(`./pkg/${name}`, import.meta.url));
  return (await WebAssembly.instantiate(module, {})).instance.exports;
}

const wasm = await load("diagram_web.wasm");
const engine = createEngine(wasm);

test("should_release_buffers_at_different_sizes", () => {
  // given
  const lengths = [1, 2, 3, 16, 20, 32, 33, 34, 35, 100];

  // when
  for (const length of lengths) {
    const pointer = wasm.diagram_alloc(length);
    assert.notEqual(pointer, 0);
    wasm.diagram_free(pointer, length);
  }

  // then
  assert.ok(wasm.diagram_alloc(2 * 1024 * 1024 + 1) === 0);
});

test("should_render_every_plantuml_fixture_to_svg", () => {
  // given
  const directory = fileURLToPath(new URL("../../fixtures/plantuml/", import.meta.url));
  const fixtures = fs.readdirSync(directory).filter((name) => name.endsWith(".puml"));
  assert.equal(fixtures.length, 58);

  // when
  const results = fixtures.map((name) =>
    [name, engine.render({ source: fs.readFileSync(path.join(directory, name), "utf8") })]);

  // then
  for (const [name, result] of results) {
    assert.ok(result.ok, `${name}: ${result.data}`);
    assert.match(result.data, /<svg\b/, name);
  }
});

test("should_render_every_example_of_the_page_without_remarks", () => {
  for (const { title, source } of EXAMPLES) {
    // when
    const result = engine.render({ source });

    // then
    assert.ok(result.ok, `${title}: ${result.data}`);
    assert.deepEqual(result.info.diagnostics, [], title);
  }
});

test("should_report_invalid_source", () => {
  // when
  const failed = engine.render({ source: "@startuml\nAlice ->\n@enduml" });

  // then
  assert.ok(!failed.ok);
  assert.match(failed.data, /invalid diagram source/);
  assert.equal(failed.info.language, "plantuml");
});

test("should_draw_the_same_graph_with_the_module_for_dot_alone", async () => {
  // given
  const small = createEngine(await load("diagram_web_dot.wasm"));
  const graph = "digraph { a -> b [label=go] }";

  // when
  const drawn = small.render({ source: graph });
  const refused = small.render({ source: "@startuml\nAlice -> Bob\n@enduml" });

  // then
  assert.ok(drawn.ok, drawn.data);
  assert.equal(drawn.data, engine.render({ source: graph }).data);
  assert.ok(!refused.ok);
  assert.match(refused.data, /this build cannot draw plantuml diagrams/);
});

test("should_render_in_node_until_closed", async () => {
  // given
  const renderer = await createDiagramRenderer();

  // when
  const { data, info } = await renderer.render("@startuml\nAlice -> Bob : hello\n@enduml");
  const failure = await renderer.render("digraph { a -> ").catch((error) => error);
  renderer.close();

  // then
  assert.match(data, /hello/);
  assert.equal(info.family, "sequence");
  assert.equal(failure.info.language, "dot");
  await assert.rejects(renderer.render("digraph { a }"), /closed/);
});
