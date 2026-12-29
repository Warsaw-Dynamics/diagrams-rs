#!/usr/bin/env -S python3 -I
"""Renders the PlantUML files of the corpus with the original to <diagram-refs>/oracle/plantuml-svg.

Usage: collect-svg.py <diagram-refs> [family...]

Every file gives <path>.svg, and index.json keeps the exit status of the original by path: non-zero when it draws
its error picture. Corpus files are untrusted, so PlantUML runs with the limits of plantuml-original.sh and without
any host to load from.
"""
import concurrent.futures as futures, json, pathlib, subprocess, sys


def java_home():
    shown = subprocess.run(["java", "-XshowSettings:properties", "-version"], capture_output=True, text=True).stderr
    return next(line.split("=", 1)[1].strip() for line in shown.splitlines() if line.strip().startswith("java.home ="))


def render(refs, java, out, path):
    source = refs / "corpus/files" / path
    target = out / (path + ".svg")
    target.parent.mkdir(parents=True, exist_ok=True)
    environment = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "PLANTUML_SECURITY_PROFILE": "ALLOWLIST"}
    command = ["timeout", "-k", "5", "90", f"{java}/bin/java", "-Djava.awt.headless=true", "-Xmx1g",
               "-XX:+UseSerialGC", f"-Dplantuml.allowlist.path={refs / 'corpus/files'}", "-DPLANTUML_LIMIT_SIZE=8192",
               "-jar", str(refs / "plantuml-mit.jar"), "-graphvizdot", str(refs / "bin/dot"), "-charset", "UTF-8",
               "-tsvg", "-pipe", "-pipeimageindex", "0"]
    with source.open("rb") as text, target.open("wb") as picture:
        status = subprocess.run(command, stdin=text, stdout=picture, stderr=subprocess.DEVNULL, cwd=source.parent,
                                env=environment).returncode
    return path, status


def main(refs, families):
    out = refs / "oracle/plantuml-svg"
    out.mkdir(parents=True, exist_ok=True)
    corpus = json.loads((refs / "corpus/manifest.json").read_text())
    paths = [entry["path"] for entry in corpus
             if not entry["family"].startswith("dot") and (not families or entry["family"] in families)]
    index_file = out / "index.json"
    index = json.loads(index_file.read_text()) if index_file.exists() else {}
    java = java_home()
    with futures.ThreadPoolExecutor(8) as pool:
        index |= dict(pool.map(lambda path: render(refs, java, out, path), paths))
    index_file.write_text(json.dumps(dict(sorted(index.items())), indent=0))
    print(f"{len(paths)} rendered, {sum(1 for path in paths if index[path])} of them rejected by the original")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]).resolve(), sys.argv[2:])
