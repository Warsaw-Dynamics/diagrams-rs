# {{name}}

PlantUML and Graphviz DOT diagrams in the browser and in Node. A WebAssembly module draws them: no Java, no Graphviz, no server.
Not affiliated with PlantUML or Graphviz.

**Licence:** GNU AGPL version 3 with an additional permission (`LICENSE`, `LICENSE-EXCEPTION.md`). The part that is translated from
Graphviz is under the EPL 2.0, the fonts under the OFL 1.1, and parts from PlantUML and others under the MIT and Apache licences
(`THIRD-PARTY-NOTICES.md`). If people use your changed version over a network, the AGPL asks you to offer them its source.

```sh
npm install {{name}}
```

## Browser

```js
import { createDiagramRenderer, embedFonts } from "{{name}}";

const renderer = await createDiagramRenderer();
const { data, info } = await renderer.render("@startuml\nAlice -> Bob : hello\n@enduml");
image.src = URL.createObjectURL(new Blob([await embedFonts(data)], { type: "image/svg+xml" }));

const png = await renderer.render("digraph { a -> b }", { format: "png", scale: 2 }); // png.data: Uint8Array
renderer.close();
```

- `language` is `"auto"` (the default), `"plantuml"` or `"dot"`. `diagram` picks one of a source that holds several. `scheme` is
  `"light"` or `"dark"`.
- `info` has the `language`, the `family` (`sequence`, `digraph`, …), `diagnostics` about what was left out, and the titles of all
  `diagrams`. A failed render rejects with an `Error` that has the `info` too, when there is any.
- `embedFonts` puts the fonts that an SVG needs into it. Without it the texts take the fonts of whoever shows the picture, which can
  be wider or narrower than their boxes. A PNG always has the right fonts.
- Show diagrams of strangers in an `<img>`, as above, not as inline SVG.

Without a bundler, import `diagram.js` from the folder of this package:

```html
<script type="module">
  import { createDiagramRenderer } from "/node_modules/{{name}}/diagram.js";
</script>
```

A page with a Content Security Policy needs `script-src 'wasm-unsafe-eval'`, and `img-src blob:` for PNG.

## DOT alone

`{{name}}/dot` has the same functions with a module of less than a third of the size:

```js
import { createDiagramRenderer } from "{{name}}/dot";
```

## Vite and webpack

A production build finds the worker, the module and the fonts by itself. The development server of Vite must not bundle the package
in advance:

```js
// vite.config.js
export default { optimizeDeps: { exclude: ["{{name}}"] } };
```

To keep the files elsewhere, copy this package there and say where:
`createDiagramRenderer({ baseUrl: "/assets/diagrams/" })` and `embedFonts(svg, { baseUrl: "/assets/diagrams/" })`.

## Node

```js
import { writeFile } from "node:fs/promises";
import { createDiagramRenderer } from "{{name}}/node";

const renderer = await createDiagramRenderer();
const { data } = await renderer.render("digraph { a -> b }");
await writeFile("graph.svg", data);
```

SVG only. It draws on the calling thread and has no time limit, so draw what strangers send in a worker thread that you can end.

## Sizes

| | Size | gzip | brotli |
|---|---|---|---|
| PlantUML and DOT | 4.65 MB | 1.76 MB | 1.34 MB |
| DOT alone | 1.36 MB | 0.57 MB | 0.45 MB |

Fonts have 0.3 to 0.5 MB each. They load only when `embedFonts` or a PNG needs them.

## Limits

- A source has at most 256 KiB, an SVG 16 MiB. A PNG has at most 4096 pixels on each axis; a larger picture is made smaller.
- In the browser a diagram that takes more than 10 seconds is stopped, and the renderer starts again.
- `!include` of files and images from files are left out, with a remark in `diagnostics`. C4-PlantUML and many themes are built in.
- Graphs for `neato`, `fdp`, `sfdp`, `circo` and `twopi` are laid out as `dot` does. Formulas are shown as text.

## Source

The source of exactly this version is <https://github.com/Warsaw-Dynamics/diagrams-rs/tree/v{{version}}>. The source of the part under
the EPL is also in this package: `pkg/licenses/graphviz-layout-source.tar.gz`.
