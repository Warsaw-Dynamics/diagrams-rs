#!/usr/bin/env -S python3 -I
"""Collects the DOT that the original PlantUML sends to Graphviz into <diagram-refs>/svek-corpus.

Usage: collect-svek.py <diagram-refs>

A wrapper takes the place of dot: it keeps what PlantUML writes to it and then runs the real one. That finds every
graph of a diagram, also those of nested states, which overwrite each other with PlantUML's own -debugsvek.
Corpus files are untrusted, so PlantUML runs with the limits of tools/corpus/plantuml-original.sh.
"""
import collections, concurrent.futures as futures, hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile

FAMILIES = "class object component deployment usecase state c4 include chen activity-old".split()
WRAPPER = """#!/bin/bash
case " $* " in *" -V "*) exec "$REAL_DOT" "$@" ;; esac
kept=$(mktemp "$KEEP/$(date +%s%N)-XXXXXX.part")
cat > "$kept"
mv "$kept" "${kept%.part}.dot"
exec "$REAL_DOT" "$@" < "${kept%.part}.dot"
"""


def java_home():
    shown = subprocess.run(["java", "-XshowSettings:properties", "-version"], capture_output=True, text=True).stderr
    return next(line.split("=", 1)[1].strip() for line in shown.splitlines() if line.strip().startswith("java.home ="))


def capture(refs, java, wrapper, entry):
    source = refs / "corpus/files" / entry["path"]
    with tempfile.TemporaryDirectory() as keep:
        environment = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "PLANTUML_SECURITY_PROFILE": "ALLOWLIST",
                       "REAL_DOT": str(refs / "bin/dot"), "KEEP": keep}
        command = ["timeout", "-k", "5", "90", f"{java}/bin/java", "-Djava.awt.headless=true", "-Xmx1g",
                   "-XX:+UseSerialGC", f"-Dplantuml.allowlist.path={refs / 'corpus/files'}",
                   "-Dplantuml.allowlist.url=https://raw.githubusercontent.com/", "-DPLANTUML_LIMIT_SIZE=8192",
                   "-jar", str(refs / "plantuml-mit.jar"), "-graphvizdot", str(wrapper), "-charset", "UTF-8",
                   "-tsvg", "-pipe"]
        with source.open("rb") as text:
            status = subprocess.run(command, stdin=text, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                    cwd=source.parent, env=environment).returncode
        graphs = [path.read_bytes() for path in sorted(pathlib.Path(keep).glob("*.dot"))]
    return entry, status, graphs


def store(out, seen, entry, graphs):
    """Writes the graphs of one file that no file before it had, and returns their manifest entries."""
    entries = []
    for number, text in enumerate(graphs):
        digest = hashlib.sha256(text).hexdigest()
        if digest in seen:
            continue
        seen.add(digest)
        path = f"{entry['path']}/{number}.dot"
        target = out / "files" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(text)
        entries.append({"path": path, "family": f"svek-{entry['family']}", "from": entry["path"], "source": entry["source"],
                        "licence": entry["licence"], "sha256": digest, "bytes": len(text)})
    return entries


def main(refs):
    out = refs / "svek-corpus"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    corpus = json.loads((refs / "corpus/manifest.json").read_text())
    entries = [entry for entry in corpus if entry["family"] in FAMILIES]
    java, seen, manifest, without = java_home(), set(), [], []
    with tempfile.TemporaryDirectory() as folder, futures.ThreadPoolExecutor(8) as pool:
        wrapper = pathlib.Path(folder) / "dot"
        wrapper.write_text(WRAPPER)
        wrapper.chmod(0o755)
        for entry, status, graphs in pool.map(lambda entry: capture(refs, java, wrapper, entry), entries):
            manifest += store(out, seen, entry, graphs)
            if not graphs or status:
                without.append({"path": entry["path"], "family": entry["family"], "status": status, "graphs": len(graphs)})
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1))
    (out / "without.json").write_text(json.dumps(without, indent=1))
    print(len(entries), "PlantUML files,", len(manifest), "distinct graphs", collections.Counter(e["family"] for e in manifest))
    print(len(without), "files without a graph or with a failure, see without.json")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]).resolve())
