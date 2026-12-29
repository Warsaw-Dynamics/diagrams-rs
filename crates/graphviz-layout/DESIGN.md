# Design of graphviz-layout

## Goal

For the same DOT input and the same text sizes, every coordinate equals the one of `dot` in Graphviz 16.1.0: node sizes and
centres, cluster boxes, label positions, edge splines, arrow ends and the bounding box. The reference is built without pango,
so text sizes come from Graphviz's own tables (`textspan_lut.c`) and do not depend on installed fonts. `tools/layout-oracle`
compares the two after every stage.

Not translated: neato, fdp, sfdp, circo, twopi, osage, patchwork, and Graphviz's image output.

## Licence

- This crate is a derivative of Graphviz: EPL-2.0. It holds all translated code, and no other crate here does. Every file
  starts with the notice of its C original.
- It does not depend on the other crates of the repository; they use its public interface.
- It is translated from Graphviz's C sources alone, not from ports of them to other languages.

## How it is translated

- Function by function, with the C names in snake_case and the C file named in the module, so that the two can be read side by
  side. The coding guideline on immutability, function length and parameter count does not hold here: a faithful order of
  operations matters more. Clippy has to pass; lints that fight the translation are allowed for the crate.
- The same operations in the same order on the same types: `double` is `f64`, `float` is `f32`, C casts truncate, `ROUND` is
  as defined in the C code. No algebraic simplification, no `mul_add`.
- Iteration order is part of the algorithm: cgraph's order of nodes and edges, the `elist` order, `qsort` with ties. Ties come
  out as with glibc.
- C pointers become typed indices into arenas. No `unsafe`, no `Rc` cycles.
- C bugs that change coordinates are reproduced, with a comment.
- No panic, abort, endless loop or deep recursion for any input. Steps that can fail return `Result`, long loops poll a cancel
  callback, and recursion on input size is a loop or has a limit.

## Modules

| Module | C original |
|---|---|
| `graph`, `model` | cgraph (what the order and the attributes need), common/types.h |
| `ns` | common/ns.c |
| `dotgen` | lib/dotgen |
| `text`, `label`, `html`, `shapes`, `arrows` | common/textspan*.c, labels.c, htmltable.c, shapes.c, arrows.c, utils.c |
| `pathplan`, `ortho`, `xlabels`, `route` | lib/pathplan, lib/ortho, lib/label, common/routespl.c, splines.c |
| `pack`, `postproc` | lib/pack, common/postproc.c |
| `emit` | what common/emit.c calculates before it paints |

`oracle/` has the change of Graphviz that writes the state of a layout after each stage.
