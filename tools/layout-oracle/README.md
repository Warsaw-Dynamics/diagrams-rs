# layout-oracle

Compares `graphviz-layout` with the original `dot`, stage by stage and number by number.

```
cargo build --release -p layout-oracle
O=<diagram-refs>/oracle
target/release/layout-oracle dump --corpus <diagram-refs>/corpus --family dot --dot $O/oracle/dot --out $O/dumps/corpus
target/release/layout-oracle compare --corpus <diagram-refs>/corpus --family dot --dumps $O/dumps/corpus --json new.json --baseline old.json
```

`--help` lists the options. The corpus, the dumps and the builds stay outside the repository, in `diagram-refs` (see
[the corpus runner](../corpus/README.md)). This crate has no code from Graphviz; the patch to `dot` that writes the
dumps is in [`crates/graphviz-layout/oracle`](../../crates/graphviz-layout/oracle), under the EPL.

## Building the original

`crates/graphviz-layout/oracle/build.sh <graphviz-16.1.0.tar.xz> <diagram-refs>/oracle` builds two programs, both called `dot`
because Graphviz takes the default engine from its own name:

- `oracle/dot` writes a dump to the file named by `GV_ORACLE_DUMP` and otherwise behaves like the original.
- `reference/dot` is the unchanged source. Its machine code is byte for byte that of `diagram-refs/bin/dot`.

## Dump format

One JSON file for each run. `src/format.rs` has the types, and every dump parses with unknown fields denied.

```
{"format": 1, "graphviz": "16.1.0", "graphs": [
  {"engine": "dot", "input": {...},
   "components": [{"init": {...}, "rank": {...}, "mincross": {...}, "position": {...}, "splines": {...}}],
   "final": {...}}]}
```

- A file can hold several graphs. `engine` is the layout engine the graph asked for; only `dot` has components.
- `input` is the graph as cgraph read it, before `graph_init` (the `dot` program itself declares the node attribute
  `label` with the default `\N` for every graph): declared attributes with their defaults, in the
  order of declaration (it decides what the copied graph for flat edges reads), then nodes, edges and nested subgraphs with the attributes that differ from the defaults. Nodes and edges are
  in creation order, which is cgraph's order. An adapter can build its graph from this and needs no DOT parser.
- A **node** is its position in `input.nodes`; a node the layout made itself (`newrank`) is its name. An **edge** is its
  position in `input.edges`. A **cluster** is listed before its children; `parent` is a position in that list.
- `components` has one entry for each run of `dotLayout`: one normally, one for each component with `pack` or
  `packmode`, none for a graph without nodes. A stage is missing when the original stopped before its end (`phase`, or
  an error); then `final` is what it left behind, without postprocessing.
- Lengths are points and the y axis points up. `width_in` and `height_in` are the same sizes in inches, as Graphviz
  stores them. With `rankdir=LR` every stage but `final` is in the rotated system; `final` is after
  `dotneato_postprocess`.
- Numbers are `%.17g`, so they read back to the same double. Infinities and NaN are the strings `"inf"`, `"-inf"` and
  `"nan"`. Text that is not UTF-8 is `{"hex": "..."}`; an HTML-like attribute value is `{"html": "..."}`.
- Boxes are `[ll.x, ll.y, ur.x, ur.y]`, points `[x, y]`, `border` is indexed by `BOTTOM_IX`, `RIGHT_IX`, `TOP_IX`, `LEFT_IX`.

| Stage | Taken after | Content |
|---|---|---|
| `init` | `dot_init_node_edge` | node sizes, `lw`, `rw`, `ht`, labels, shapes; edge `minlen`, `weight`, `xpenalty`, ports, label sizes |
| `rank` | `dot_rank` | rank of every node, `minlen` and `weight` again, rank range, label and border of clusters |
| `mincross` | `dot_mincross` | the nodes of every rank in order, virtual ones too; for a cluster `[first order, count]` per rank |
| `position` | `dot_position` | coordinates of all of those, `ht1`, `ht2`, `pht1`, `pht2` of ranks, boxes of clusters and the graph |
| `splines` | `dot_splines`, `dot_compoundEdges` | Bézier points, arrow ends (`sp`, `ep`) and flags, label positions |
| `final` | `dotneato_postprocess` | the same for the finished layout, all components together |

A place in a rank is `{"node": n}`, `{"edge": e, "has_label": ...}` for a virtual node of edge `e` (the first one when
edges are merged), or `{"flat_label": e}` for the space kept for the label of a flat edge whose ends are not neighbours.
Those spaces appear in `position` only, because `flat_edges` runs there; it can add a rank -1. `expand_leaves` runs there
too, so a rank can hold more nodes than after `mincross`.

A `detail` object holds what helps to find a mistake but is not part of a stage's result: text spans, polygon
vertices, record fields, the cells of HTML-like tables. It is compared only when our side supplies it.

## Comparing

A file agrees when every number of `final` is within 0.01 pt; the count after `=` is of those equal in every bit, where
0 and -0 differ. The report names the first stage that differs and the first item in it. `src/layout.rs` is the only file
that calls `graphviz-layout`; a stage it leaves out is reported as missing and does not hide the ones after it. Crashes,
errors and timeouts cost one file only.

`compare --actual DIR` takes other dumps instead of our crate. That is how the comparison itself was tested: the dumps
against themselves (all bits equal), and 1,960 dumps with one number changed at random by a little more and a little less
than the tolerance. Every change was found in its stage and nowhere else, and none below the tolerance was reported.

## PlantUML's graphs

`collect-svek.py <diagram-refs>` runs the original PlantUML over the corpus families that use Graphviz and keeps every
DOT text it sends, in `diagram-refs/svek-corpus`: 1,172 different graphs from 1,273 files, with a `manifest.json` like the
corpus's. `without.json` lists the 143 files that give none: diagrams with fewer than two entities, sequence and new
activity diagrams, `help`, and files that ask for the Smetana layout. PlantUML measured its texts with this machine's
fonts, so collecting again elsewhere gives other sizes.

## Facts about the reference

Measured on the machine that built it: x86-64, Ubuntu, GCC 15.2.0, glibc 2.43.

**Arithmetic.** `-O2` and nothing else that matters: no `-march`, no `-ffast-math`. The binary has no FMA or AVX
instruction, so every operation rounds to a double on its own. `NDEBUG` is not set: a failing `assert` aborts.

**libm.** By folder:

| Folder | Functions |
|---|---|
| dotgen | `ceil fmax fmin hypot round` |
| common | `acos atan2 ceil cos exp floor fmax fmin fmod hypot sin sincos sqrt tan` |
| pathplan | `atan2 cbrt cos hypot` |
| ortho | `ceil fmax fmin hypot log2 round` |
| pack, label | `ceil floor fmax fmin log2 round sqrt` |

Rust's `std` calls the same glibc: 5 million random inputs gave the same bits for `acos atan2 cbrt cos exp fmax fmin fmod
hypot log2 round sin sincos tan`. On macOS, Windows and WASM the last bit can differ. Two things do differ:

- `(int)` of a double out of range or NaN gives `INT_MIN` here (undefined in C); Rust's `as i32` saturates and turns NaN
  into 0. `ROUND` has such a cast.
- `fmax` and `fmin` of 0 and -0 return the first argument here, `f64::max` and `f64::min` returned the second. The C
  macros `MAX` and `MIN` are a third variant: `a > b ? a : b`.

`atof` and `strtod` accept a number with anything after it, leading spaces, hexadecimal, `inf` and `nan`; `str::parse`
does not.

**qsort.** glibc 2.43 sorts by merging: elements that compare equal keep their order. Checked with element sizes 8 to 64
on 35,880 small arrays and up to 10 million pointers. glibc falls back to an unstable sort only when it cannot get the
memory. `slice::sort_by` is stable as well and gives the same result, but it can panic when a comparison is not a total
order (NaN). `LIST_SORT` and `gv_sort` are `qsort` too. Where ties can matter:

| Sort | Compares | Ties stay in the order of |
|---|---|---|
| ns.c `TB_balance` | rank | the node list |
| dotsplines.c `edgecmp` | type, rank span, x span, `AGSEQ` of the main edge, ports, graph type, `AGSEQ` | the edge list |
| dotsplines.c `edgelblcmpfn` | label size | the group of flat edges |
| ortho.c `edgecmp` | length, an `int` | nodes, then their out edges |
| pack.c `cmpf`, `acmpf`, `ucmpf` | perimeter, height + width, user value | the components |

`ordercmpf`, `nodeposcmpf` and `edgeidcmpf` in mincross.c compare values that are unique or interchangeable.
No order depends on addresses:

- `edgecmp` seems to compare the addresses of two labels, but `et0 == FLATEDGE` is never true there: `et0` has just been
  masked with `GRAPHTYPEMASK` (192) and `FLATEDGE` is 2. The compiler drops the branch; leave it out.
- rank.c sorts edges by address, only to free each once.
- cgraph uses the address of a name as its ID, but nodes, edges and subgraphs are walked by `AGSEQ`.

**Random numbers.** For `dot` only ortho/partition.c: `srand48(173)` before each decomposition, then `drand48` for a
permutation. That is `x = 173 << 16 | 0x330E`, then `x = (x * 0x5DEECE66D + 11) mod 2^48` and `x / 2^48`; a million
values matched. `mincross` uses none, and nothing depends on time. (`rand` is used by neato, fdp and sfdp.)

**Oddities of the original program.** `-Tplain` prints freed memory instead of some HTML-like labels, so its output
changes from run to run; `-Txdot` crashes on one corpus file (google/fiddle graphviz_test.dot). Neither touches the
layout. The dump run uses SVG and DOT output.

## What the corpus uses

Outside `dot` are 23 of the 811 files, by their `layout` attribute: neato 9, fdp 5, twopi 3, patchwork 3, circo 2,
osage 1. `compare` lists them as "other engine". They are `_graphviz-site/content/en/Gallery/neato/*` (8),
`Gallery/twopi/*` (2), `Gallery/undirected/fdpclust.gv`, `docs/layouts/{osage,patchwork}-0.gv`,
`docs/attrs/{orientation-0,start-0,start-1,sep-0,sep-1,oneblock-0,oneblock-1,area-0}.gv`, `_graphviz-repo/tests/14.dot`
and `ThorFuchs/.../patchwork/advanced-disk-usage.dot`. Attributes such as `overlap`, `len` or `pos` in the other files
have no effect in `dot`.

| Files that use | dot corpus (788) | PlantUML's (1,172) |
|---|---|---|
| labels on edges | 219 | 648 |
| HTML-like node labels | 140 | 84 |
| ports; of those, sides chosen by the layout | 132; 98 | 69; 69 |
| flat edges; with a label between distant ends | 82; 5 | 475; 34 |
| `splines=ortho`, `line`, `curved`, `polyline`, `false` | 15, 10, 5, 0, 5 | 53, 0, 0, 14, 0 |
| `rankdir` LR, RL or BT | 191 | 154 |
| `rank=same` or another `rank` | 93 | 18 |
| `compound`; `lhead` or `ltail` | 41; 14 | 0; 0 |
| `newrank`, `concentrate`, `ordering`, `group`, `TBbalance` | 13, 9, 14, 5, 4 | 2, 0, 0, 0, 0 |
| `size`, `ratio` | 57, 19 | 0, 0 |
| several packed components | 6 | 0 |
| `headlabel`, `taillabel`, `xlabel` on edges | 14, 14, 10 | 86, 47, 33 |
| `searchsize`, `remincross` | 1, 3 | all |

Fourteen files name pictures the corpus does not have; the original warns and lays them out without. In
`_graphviz-repo/tests/2784.dot` the original gives up in `dot_splines`, so `splines` is missing. One file is in Latin-1
(`tests/graphs/b34.gv`). The largest graphs have about 2,100 nodes and edges.

To compare a single C function, link a small driver against the static libraries in
`diagram-refs/oracle/work-reference/build`; the headers are in `work-reference/src/graphviz-16.1.0/lib`.
