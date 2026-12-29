#!/usr/bin/env bash
# Renders the first diagram of a .puml file with the original PlantUML: <stem>.png and <stem>.svg.
# Exits with PlantUML's status (non-zero when it rejects the file). Corpus files are untrusted, so the
# original sees an empty environment, only the files below the given root and only GitHub's raw host.
set -u
if [ $# -ne 4 ]; then
    echo "usage: plantuml-original.sh <diagram-refs> <include-root> <input.puml> <output-stem>" >&2
    exit 2
fi
refs=$1 root=$2 input=$(realpath "$3") stem=$(realpath -m "$4")
java_home=$(java -XshowSettings:properties -version 2>&1 | sed -n 's/^ *java\.home = //p')
render() {
    (cd "$(dirname "$input")" && exec env -i PATH=/usr/bin:/bin LANG=C.UTF-8 \
        PLANTUML_SECURITY_PROFILE=ALLOWLIST \
        timeout -k 5 60 "$java_home/bin/java" -Djava.awt.headless=true -Xmx1g -XX:+UseSerialGC \
        -Dplantuml.allowlist.path="$root" \
        -Dplantuml.allowlist.url="https://raw.githubusercontent.com/" \
        -DPLANTUML_LIMIT_SIZE=8192 \
        -jar "$refs/plantuml-mit.jar" -graphvizdot "$refs/bin/dot" -charset UTF-8 \
        "-t$1" -pipe -pipeimageindex 0) < "$input" > "$stem.$1.part"
    local status=$?
    if [ -s "$stem.$1.part" ]; then mv "$stem.$1.part" "$stem.$1"; else rm -f "$stem.$1.part"; fi
    return $status
}
render png || exit $?
render svg
