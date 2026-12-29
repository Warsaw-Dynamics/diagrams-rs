# diagram-corpus

Measures the diagram crates against real files. The corpus lives outside the repository, in a folder called
`diagram-refs` here, because the licences of its files vary.

```
cargo build -p diagram-corpus
target/debug/diagram-corpus run --corpus <diagram-refs>/corpus --json new.json --baseline old.json
target/debug/diagram-corpus run --corpus fixtures/corpus --family sequence --png /tmp/out
target/debug/diagram-corpus sheet --corpus <diagram-refs>/corpus --refs <diagram-refs> --out /tmp/sheets --family class --only rendered
```

`fuzz --corpus <corpus> --out /tmp/fuzz --seed 1 --count 50` renders damaged copies of every file, the same ones for the
same seed, and keeps those that crash, overrun their timeout or give broken numbers.

`coordinates --corpus <corpus> --refs <diagram-refs>` compares the coordinates of our PlantUML pictures with those of the
original's SVG files, which `collect-svg.py <diagram-refs>` renders into `diagram-refs/oracle/plantuml-svg` with this
machine's fonts. Texts, rectangles, ellipses, lines, polygons and curves are paired by kind and words, each picture's
page included, and the report counts the files that agree within 0.01, 0.5 and 2 px; a file with a missing or extra shape
never agrees. `--stdlib` works as for `svek`. `--path` with one file shows its differences, `--baseline` what changed since a saved `--json`.
The column "look" counts the exact files whose shapes also have the same colours, line widths and dashes, fonts and order
of painting; below the table stand the most frequent differences. Places are equal however the two painters write them:

- a rectangle, polygon or closed path with the same corners, wherever it starts; corners at most 0.02 px off the straight
  line between their neighbours do not count (but all do where there are 60 or more, in outlines drawn by hand), and a
  shape painted twice counts once;
- curved outlines with the same bounds;
- a single letter and an outline at its place;
- words that follow each other on a line, with a gap of at most about two spaces, and the same line as one text;
- single letters whatever their width, as the original does not tell it, and with or without a painted ground;
- the ground of a marked text as a rectangle or as a filter;
- wavy underlines that start at the same x, whatever their length and height;
- a line of many points with or without paint inside it, as long as it stays within 2 px of its ends' line;
- an image and shapes drawn inside its box, because one of the two pictures may have a sprite as pixels and the other as
  outlines, or a diagram inside another one as a picture.

`svek --refs <diagram-refs>` compares the DOT graph we make of each PlantUML source with the one PlantUML sent to dot
(`svek-corpus` in `diagram-refs`): first the order of nodes, groups and lines with their attributes, then the sizes
as well. `places --refs <diagram-refs>` compares the places of texts and all points of links in the first diagram of each
source with the original picture; `--out` keeps our pictures. `--stdlib DIR` lets both use PlantUML's own libraries, which
`UnpackStdlib.java` unpacks from `plantuml-mit.jar`. Both count per family, and
`--json` keeps the first difference of each file. `FontWidths.java` writes the text widths of the fonts Java used for
the originals to `noto.bin` and `serif.bin` in `crates/diagram-scene/src/measure`, the built-in measurements.
`LetterOutlines.java` writes the outlines of the letters in class icons to `crates/diagram-plantuml/src/graphs/letters.txt`.

`scene --corpus <corpus> --refs <diagram-refs> --family dot` compares what we draw for DOT files with the SVG of `bin/dot`,
mark by mark in painting order: place and size within 0.01 pt, colours, line widths, dashes, texts and their style.
Rounding in the SVG adds up to 0.0101 per scale. Both sides use the text sizes dot estimates without fonts.

`--help` lists the options. Every file renders in a child process with a timeout, so an abort or a hang costs one
file. The report has the counts per family, the most frequent rejection reasons and the first words of the rejected
lines. `src/engine.rs` holds the only call into the diagram crates.

`diagram-refs` holds:

- `plantuml-mit.jar` and `bin/dot`, the originals. `dot` is `dot_static` built as `crates/graphviz-layout/oracle/build.sh` does,
  with expat added for HTML-like labels. It has no pango or cairo: text widths are estimates and there is no PNG
  output, so `sheet` paints its SVG with resvg.
- `corpus/manifest.json` (path, source, licence, sha256, family), `corpus/invalid.json` (files the original rejects,
  with the reason) and `corpus/files/<owner>/<repository>/<path>`, so that relative includes resolve.
- `svek-corpus/manifest.json` and `svek-corpus/files/<source>/<n>.dot`, the graphs PlantUML sent to dot.
- `originals/<sha256>.png|.svg`, the original tools' pictures.

`collect.py <diagram-refs> <graphviz.gitlab.io checkout> [search|fetch|docs|validate]` builds the corpus.
`plantuml-original.sh` renders one file with the original PlantUML, in its allowlist mode.

`fixtures/corpus/<family>/` has our own small files, one or more for each family.
