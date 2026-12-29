#!/usr/bin/env bash
# Part of graphviz-layout, available under the Eclipse Public License v2.0: https://www.eclipse.org/legal/epl-2.0/
# Builds the instrumented <out>/oracle/dot and an unchanged <out>/reference/dot from the release archive
# graphviz-16.1.0.tar.xz, which https://graphviz.org/download/source/ offers.
# The name has to be "dot": Graphviz takes the default layout engine from argv[0].
set -eu
if [ $# -ne 2 ]; then
    echo "usage: build.sh <graphviz-16.1.0.tar.xz> <out, outside the repository>" >&2
    exit 2
fi
archive=$(realpath "$1") out=$(realpath -m "$2") here=$(dirname "$(realpath "$0")")
echo "0f661718f3e5268dc3bad0fb53ab646605d26db70f4080799aff1dc2f61783c3  $archive" | sha256sum --check --quiet
export CFLAGS=-O2 CXXFLAGS=-O2

# The folders are laid out as for diagram-refs/bin/dot: warnings contain the path of the C file relative to build/.
build() {
    local name=$1 work=$out/work-$1
    rm -rf "$work"
    mkdir -p "$work/build" "$work/src"
    tar -xJf "$archive" -C "$work/src"
    if [ "$name" = oracle ]; then
        patch -s -d "$work/src/graphviz-16.1.0" -p1 < "$here/oracle.patch"
        cp "$here/oracle_dump.c" "$work/src/graphviz-16.1.0/lib/gvc/"
    fi
    (cd "$work/build" && ../src/graphviz-16.1.0/configure --disable-shared --enable-static --disable-ltdl \
        --disable-swig --disable-tcl --disable-man-pdfs --without-pangocairo --without-freetype2 --without-libgd \
        --without-gts --without-webp --without-gtk --without-x && make "-j${CARGO_BUILD_JOBS:-8}") \
        > "$out/build-$name.log" 2>&1 || { tail -20 "$out/build-$name.log" >&2; exit 1; }
    mkdir -p "$out/$name"
    cp "$work/build/cmd/dot/dot_static" "$out/$name/dot"
}
build reference
build oracle
