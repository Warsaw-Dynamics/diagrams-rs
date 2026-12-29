# diagram-web

PlantUML and DOT in the browser and in Node, from WebAssembly. No server draws anything. `index.html` is a page to try it: an
editor beside the diagram, which is redrawn while typing.

```sh
rustup target add wasm32-unknown-unknown
crates/diagram-web/build.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory crates/diagram-web
```

Open <http://127.0.0.1:8000/>. It has to be served over HTTP; browsers load neither module workers nor WASM from `file://`.

`build.sh` makes:

| File in `pkg/` | Size | gzip | brotli |
|---|---|---|---|
| `diagram_web.wasm`, PlantUML and DOT | 4.65 MB | 1.76 MB | 1.34 MB |
| `diagram_web_dot.wasm`, DOT alone | 1.36 MB | 0.57 MB | 0.45 MB |

These sizes need `wasm-opt` of [Binaryen](https://github.com/WebAssembly/binaryen), from the `PATH` or named by `WASM_OPT`. Without
it the build says so, and the modules are larger. The fonts have 6.5 MB more; a page loads only those that a diagram uses.

The Cargo features `plantuml` and `dot` choose the languages of the module. Both are on by default.

## Use it

[package-readme.md](package-readme.md) shows the interface, which is the same without npm: import `diagram.js` (both languages) or
`dot.js` (DOT alone) in a browser, and `node.js` in Node. `pkg/` has to stay beside them.

The module draws SVG only. For a PNG the browser paints that SVG, with its fonts in it, on a canvas (`png.js`).

## Check it

`node --test crates/diagram-web/smoke.test.mjs` checks both modules, all PlantUML fixtures and the examples of the page.

`node crates/diagram-web/compare-native.mjs <folder with diagrams> <scratch folder>` draws every diagram with the module and with the
same code built natively. On 8,166 files (December 2026, without `1652.dot`, which takes minutes) the results were the same, with pictures equal up to
0.001, except four: `2095_1.dot` and `2343.dot`, for which the native build ran out of its 10 seconds, and `2620.dot` and
`grdradial_node.gv`, where some coordinates differ. The likely cause of the last two is the last digit of functions such as `sin`,
which the two builds calculate differently; nobody has traced it.

## The npm package

`build.sh` puts it together in `npm/`; `npm pack ./crates/diagram-web/npm` packs it. Its name stands in `package.json` alone. The
workflow `publish-npm.yml` publishes it for a tag such as `v0.1.0`, once npm trusts this repository.

## What to ship

`pkg/licenses` belongs to every copy of a module. It has all licences and the source of `graphviz-layout`, which the Eclipse Public
License asks for. The GNU AGPL asks for the source of the rest: this repository at the tag of the version, and your changes.
