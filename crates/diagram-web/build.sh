#!/usr/bin/env bash
# Builds pkg/ (two WASM modules, the fonts and the licences that go with them) and npm/ (the package for npm).
# wasm-opt of Binaryen makes the modules smaller. It is taken from the PATH or from WASM_OPT; without it they work as well.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$root"

# what every current browser has
wasm_features=(--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals
  --enable-multivalue --enable-reference-types)
wasm_opt="${WASM_OPT:-wasm-opt}"
target_dir="${CARGO_TARGET_DIR:-target}/web"
# names of folders of the machine that builds stay out of the modules
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=home --remap-path-prefix=$root=."

# build_module <file name> <cargo arguments>...
build_module() {
  local name="$1"
  shift
  cargo build --locked --profile web --target wasm32-unknown-unknown --target-dir "$target_dir" -p diagram-web --lib "$@"
  local built="$target_dir/wasm32-unknown-unknown/web/diagram_web.wasm"
  if command -v "$wasm_opt" > /dev/null; then
    "$wasm_opt" -Oz "${wasm_features[@]}" "$built" -o "$here/pkg/$name"
  else
    echo "$name: wasm-opt not found, so the module stays larger than it needs to be" >&2
    cp "$built" "$here/pkg/$name"
  fi
  if grep -qaF "$HOME" "$here/pkg/$name"; then
    echo "$name names the folder $HOME of this machine" >&2
    return 1
  fi
}

copy_licences() {
  local licences="$here/pkg/licenses"
  cp LICENSE LICENSE-EXCEPTION.md THIRD-PARTY-NOTICES.md "$licences/"
  cp crates/diagram-web/fonts/*.txt "$licences/"
  cp crates/graphviz-layout/LICENSE "$licences/graphviz-layout-LICENSE"
  cp crates/graphviz-layout/NOTICE "$licences/graphviz-layout-NOTICE"
  # the Eclipse Public License asks for the source of the Graphviz translation
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -cf - -C crates graphviz-layout \
    | gzip -9n > "$licences/graphviz-layout-source.tar.gz"
}

rm -rf "$here/pkg" "$here/npm"
mkdir -p "$here/pkg/fonts" "$here/pkg/licenses"
build_module diagram_web.wasm
build_module diagram_web_dot.wasm --no-default-features --features dot
cp crates/diagram-web/fonts/*.ttf "$here/pkg/fonts/"
copy_licences
if command -v node > /dev/null; then
  node crates/diagram-web/assemble-package.mjs
else
  echo "node not found, so there is no npm package" >&2
fi
ls -l "$here"/pkg/*.wasm
