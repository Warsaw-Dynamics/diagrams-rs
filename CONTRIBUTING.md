# Contributing

Run these before you send a change:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
crates/diagram-web/build.sh && node --test crates/diagram-web/smoke.test.mjs
```

After a change of a grammar in `crates/diagram-plantuml/src/parser/grammar`, write the parsers again and commit them:

```sh
cd tools/plantuml-grammar-gen && cargo run --locked -- generate --root "$(git rev-parse --show-toplevel)"
```

## Where code may come from

- Code of Graphviz goes into `crates/graphviz-layout` only, under the EPL, and nothing under the AGPL goes there.
- PlantUML may be followed only in its MIT edition. Add the Java file, its hash and its credits to
  `crates/diagram-plantuml/provenance/plantuml-mit-1.2026.9.json`.
- Examples and test sources are written by you, not copied from other projects.
- Whatever else comes from others is named in `THIRD-PARTY-NOTICES.md`.

Contributions are accepted under the licence of the folder they change, with the permission in
[LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).

## Guideline

`crates/graphviz-layout` has rules of its own, in its `DESIGN.md`.

**Types and state.** Use the current idioms of the language. Use `Option` and `Result` instead of special values. Do not mutate
state where it can be avoided, keep collections unmodifiable, and prefer composition.

**Errors.** Do not steer a program with errors. Fail early. A message says what failed and names the value, so that it makes sense
in a log. Check inputs and refuse unreasonable ones: these crates draw text from strangers and must not panic, hang or use
memory without a limit.

**Functions.** One level of abstraction for each. Fewer than 20 statements, at most 3 parameters, no nesting deeper than 3 levels,
no boolean parameters. Return early. Prefer conditions without a negation.

**Names.** Functions start with a verb, except accessors. No negations in names. Constants are written as such only when they are
fixed at compile time.

**Comments.** A doc comment says what a thing does, in a line or two. Other comments say why, or what the code cannot show. Nothing
that repeats the code.

**Tests.** They are called `should_…` and have three parts: `// given`, `// when`, `// then`.
