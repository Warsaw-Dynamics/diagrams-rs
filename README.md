# diagrams-rs

PlantUML and Graphviz DOT diagrams in Rust. Text in, SVG out. No Java, no `dot`, no server, no files and no processes. The same
code runs in the browser and in Node as a WebAssembly module.

| `docs/order.puml` | `docs/pipeline.dot` |
|---|---|
| ![A sequence diagram](docs/order.svg) | ![A graph with clusters](docs/pipeline.svg) |

Both pictures were drawn by this code.

This project is not affiliated with PlantUML or Graphviz and not endorsed by them.

**Licence:** GNU AGPL version 3 with an additional permission, see [LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).
`crates/graphviz-layout` is under the EPL 2.0. [More below](#licence).

## Rust

The crates are not on crates.io yet, so take them from Git:

```toml
[dependencies]
diagram-plantuml = { git = "https://github.com/Warsaw-Dynamics/diagrams-rs" }
diagram-dot = { git = "https://github.com/Warsaw-Dynamics/diagrams-rs" }
```

PlantUML:

```rust
use diagram_plantuml::{RenderOptions, render};

let drawn = render("@startuml\nAlice -> Bob : hello\n@enduml", &RenderOptions::default())?;
std::fs::write("hello.svg", drawn.svg)?;
```

DOT:

```rust
use diagram_dot::{RenderOptions, render};

let drawn = render("digraph { a -> b }", &RenderOptions::default())?;
std::fs::write("graph.svg", drawn.svg)?;
```

- `render_scene` returns shapes instead of SVG, for programs that paint themselves.
- `list_diagrams` and `list_graphs` name the diagrams of a source that holds several.
- `RenderOptions` has limits for size, work and time, a way to cancel, dark colours, your own text measurement, and a resolver for
  `!include`. Without a resolver nothing is read.
- `drawn.diagnostics` says what was left out of the picture.

From the command line:

```sh
cargo run --release -p diagram-plantuml --example puml_to_svg -- docs/order.puml > order.svg
cargo run --release -p diagram-dot --example dot_to_svg -- docs/pipeline.dot > pipeline.svg
```

## Browser and Node

```sh
rustup target add wasm32-unknown-unknown
crates/diagram-web/build.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory crates/diagram-web
```

Open <http://127.0.0.1:8000/> for a page with an editor beside the diagram. In a page of your own:

```js
import { createDiagramRenderer } from "./diagram.js";

const renderer = await createDiagramRenderer();
const { data: svg } = await renderer.render("digraph { a -> b }");
const { data: png } = await renderer.render("@startuml\nAlice -> Bob\n@enduml", { format: "png" });
```

[crates/diagram-web](crates/diagram-web/README.md) has the details, and the package for npm.

## Crates

| Crate | What it does |
|---|---|
| `diagram-plantuml` | draws PlantUML |
| `diagram-dot` | draws DOT; does not need `diagram-plantuml` |
| `diagram-web` | the WebAssembly module and its JavaScript |
| `diagram-scene` | shapes, SVG, text widths, limits: what the crates above share |
| `graphviz-layout` | the layout of `dot`, translated from Graphviz 16.1.0 |
| `diagram-layout` | a layered layout of our own, for DOT graphs that ask for another engine than `dot` |

## How close it is to the originals

Measured in December 2026 with `tools/layout-oracle` and `tools/corpus` on 3,292 PlantUML and DOT files from public repositories and
manuals. The files belong to others and are not in this repository.

- **Layout of graphs:** all 1,960 graphs that were compared equal `dot` 16.1.0 in every bit, at each stage of the layout. They are 788
  DOT files and 1,172 graphs that PlantUML sends to `dot`. Both sides used the same text sizes.
- **PlantUML pictures:** in 2,093 of 2,323 every text, line and shape is within 0.01 px of where PlantUML MIT 1.2026.9 draws it. In
  2,001 of these the colours, line styles, fonts and order are equal too. The original ran with Noto Sans, Noto Serif and DejaVu
  Sans Mono. With other fonts it draws other sizes.
- **Files drawn:** 3,199 of 3,292. Most of the other 93 need a file they include, or are not diagrams.

Not done:

- The layout engines `neato`, `fdp`, `sfdp`, `circo` and `twopi`. Such graphs are laid out from top to bottom, with a remark.
- `!pragma layout smetana` of PlantUML, an older Graphviz. The layout above is used instead.
- Formulas. They are shown as text.
- Ditaa pictures have no original to compare with. The MIT edition of PlantUML draws none.

Tested on Linux, and in Chromium. Other systems and browsers should work and are untested.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md). `tools/plantuml-grammar-gen` writes the parsers from their grammars.

## Licence

Copyright (c) 2026 Warsaw Dynamics.

- Our code: GNU Affero General Public License, version 3 only ([LICENSE](LICENSE)), with an additional permission to combine it with
  `graphviz-layout` ([LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md)).
- `crates/graphviz-layout`: Eclipse Public License 2.0 ([LICENSE](crates/graphviz-layout/LICENSE),
  [NOTICE](crates/graphviz-layout/NOTICE)).
- `crates/diagram-plantuml` has translations of PlantUML's MIT edition, which stay under the MIT License.
- Fonts, themes, icons, colours and Rust crates of others: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

The pictures you draw are yours.
