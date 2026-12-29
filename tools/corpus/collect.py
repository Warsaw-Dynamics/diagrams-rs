#!/usr/bin/env -S python3 -I
"""Collects the diagram corpus into <diagram-refs>/corpus, outside the repository (licences vary).

Usage: collect.py <diagram-refs> <graphviz.gitlab.io checkout> [search|fetch|docs|validate ...]
Stages are cached and can be re-run; "validate" writes manifest.json and invalid.json.
"""
import collections, concurrent.futures as futures, hashlib, html, json, pathlib, posixpath, re, subprocess, sys
import tempfile, threading, time, urllib.error, urllib.parse, urllib.request

AGENT = "corpus-fetch/1.0"
MAX_BYTES = 256 * 1024
PUML_PER_REPO, DOT_PER_REPO = 12, 4
PER_OWNER_AND_FAMILY, PER_FAMILY = 4, 150
# PlantUML's own repositories are GPL; the corpus takes its documentation only.
EXCLUDED = re.compile(r"/(plantuml|graphviz|plantuml-mit|pdiff)$|^github.com/plantuml/", re.I)
PUML, DOT = r"\.(puml|plantuml|pu|wsd)$", r"\.(dot|gv)$"
RARE = [r"^@startgantt", r"^@startmindmap", r"^@startwbs", r"^@startjson", r"^@startyaml", r"^@startsalt", r"^@startnwdiag",
        r"^@startebnf", r"^@startregex", r"^@startchen", r"^(robust|concise) ", r"^\(\*\) *-+>", r"^object ", r"^\s*nwdiag *\{",
        r"!include .*C4_Container", r"^!(unquoted )?procedure", r"^!function", r"^archimate ", r"^\s*usecase "]
GUIDE = ("sequence-diagram use-case-diagram class-diagram object-diagram activity-diagram-legacy activity-diagram-beta "
         "component-diagram deployment-diagram state-diagram timing-diagram json yaml nwdiag salt archimate-diagram "
         "gantt-diagram chronology-diagram mindmap-diagram wbs-diagram ebnf regex ie-diagram er-diagram creole sprite "
         "skinparam style-evolution preprocessing unicode stdlib color handwritten hide-and-remove "
         "chart-diagram files-diagram ascii-math ditaa link arrow layout-engines theme commons").split()


def get(url, timeout=60):
    request = urllib.request.Request(url, headers={"User-Agent": AGENT})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return response.read(MAX_BYTES + 1)


def try_get(url):
    for attempt in range(3):
        try:
            return get(url)
        except urllib.error.HTTPError as error:
            if error.code not in (429, 500, 502, 503):
                return None
        except OSError:
            pass
        time.sleep(3 * (attempt + 1))
    return None


def sourcegraph(query):
    parameters = urllib.parse.urlencode({"v": "V3", "q": query + " patternType:regexp count:20000 timeout:60s"})
    request = urllib.request.Request("https://sourcegraph.com/.api/search/stream?" + parameters, headers={"User-Agent": AGENT})
    found, event = [], ""
    try:
        with urllib.request.urlopen(request, timeout=100) as response:
            for raw in response:
                line = raw.decode("utf-8", "replace").rstrip("\n")
                if line.startswith("event: "):
                    event = line[7:]
                elif line.startswith("data: ") and event == "matches":
                    found += json.loads(line[6:])
    except OSError as error:
        print(f"search {query[:80]}: {error}", flush=True)
    time.sleep(1)
    print(f"search {query[:80]}: {len(found)} matches", flush=True)
    return [m for m in found if m["repository"].startswith("github.com/") and not EXCLUDED.search(m["repository"])]


def list_paths(repos, extension):
    batches = ["|".join(map(re.escape, repos[start:start + 25])) for start in range(0, len(repos), 25)]
    with futures.ThreadPoolExecutor(3) as pool:
        for matches in pool.map(lambda names: sourcegraph(f"type:path archived:yes repo:^({names})$ file:{extension}"), batches):
            yield from map(located, matches)


def located(match):
    return match["repository"], match.get("commit") or "HEAD", match["path"]


def topic_repos():
    for page in range(1, 9):
        url = f"https://api.github.com/search/repositories?q=topic:plantuml+size:<30000&sort=updated&per_page=100&page={page}"
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": AGENT}), timeout=60) as response:
                yield from (f"github.com/{item['full_name']}" for item in json.load(response)["items"])
        except OSError as error:
            print(f"topic page {page}: {error}", flush=True)
        time.sleep(7)


def list_clone(repo):
    with tempfile.TemporaryDirectory() as folder:
        environment = {"PATH": "/usr/bin:/bin", "GIT_TERMINAL_PROMPT": "0", "HOME": folder}
        clone = ["git", "clone", "-q", "--depth", "1", "--filter=blob:none", "--no-checkout", f"https://{repo}.git", "r"]
        if subprocess.run(clone, cwd=folder, env=environment, capture_output=True, timeout=120).returncode:
            return []
        run = lambda *arguments: subprocess.run(["git", "-C", "r", *arguments], cwd=folder, env=environment,
                                                capture_output=True, timeout=60).stdout.decode("utf-8", "replace")
        commit = run("rev-parse", "HEAD").strip()
        paths = run("ls-tree", "-r", "-z", "--name-only", "HEAD").split("\0")
    return [(repo, commit, path) for path in paths if re.search(PUML + "|" + DOT, path)]


def list_clone_or_nothing(repo):
    try:
        return list_clone(repo)
    except (OSError, subprocess.SubprocessError):
        return []


def sample(found):
    """A few files of each repository, chosen by hash so that a re-run chooses the same."""
    per_repo, picked = collections.Counter(), []
    for repo, commit, path in sorted(set(found), key=lambda f: hashlib.sha256(f"{f[0]}/{f[2]}".encode()).digest()):
        is_dot = bool(re.search(DOT, path))
        if per_repo[repo, is_dot] < (DOT_PER_REPO if is_dot else PUML_PER_REPO):
            per_repo[repo, is_dot] += 1
            picked.append((repo, commit, path))
    return picked


def search(corpus):
    # a few repositories hold most .puml files and would fill a plain listing, so it goes repository by repository
    repos = {m["repository"] for archived in ("archived:no", "archived:only")
             for m in sourcegraph(f"type:path {archived} file:{PUML} select:repo")}
    found = [*list_paths(sorted(repos), PUML), *map(located, sourcegraph(f"type:path file:{DOT}"))]
    indexed = {repo for repo, _, _ in found}
    topical = [repo for repo in topic_repos() if repo not in indexed and not EXCLUDED.search(repo)]
    with futures.ThreadPoolExecutor(4) as pool:
        found += [file for files in pool.map(list_clone_or_nothing, topical) for file in files]
    print(f"{len(topical)} topical repositories, {len(found)} files listed", flush=True)
    rare = [(m["repository"], m["commit"], m["path"]) for pattern in RARE
            for m in sourcegraph(f"type:file archived:yes file:{PUML} /{pattern}/") if m.get("commit")]
    candidates = list(dict.fromkeys(sample(found) + sample(rare)))
    (corpus / "candidates.json").write_text(
        json.dumps([{"repo": r, "commit": c, "path": p} for r, c, p in candidates], indent=1))
    print(f"{len(candidates)} candidates from {len({r for r, _, _ in candidates})} repositories")


def raw_url(repo, commit, path):
    return f"https://raw.githubusercontent.com/{repo.removeprefix('github.com/')}/{commit}/{urllib.parse.quote(path)}"


def included_paths(text, path):
    for target in re.findall(r"^\s*!(?:include|include_many|include_once|includesub|import)\s+([^\s<][^\n]*)", text, re.M):
        target = target.split("!")[0].strip().strip("\"'")
        if "://" in target or "$" in target or "%" in target or target.startswith("/"):
            continue
        resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), target))
        if not resolved.startswith("..") and "\\" not in resolved:
            yield resolved


def fetch_file(files, repo, commit, path, depth=0):
    if ".." in path.split("/"):
        return
    local = files / repo.removeprefix("github.com/") / path
    if local.exists():
        return
    body = try_get(raw_url(repo, commit, path))
    if body is None or len(body) > MAX_BYTES:
        return
    local.parent.mkdir(parents=True, exist_ok=True)
    local.write_bytes(body)
    if depth < 5 and not path.endswith((".dot", ".gv")):
        for include in included_paths(body.decode("utf-8", "replace"), path):
            fetch_file(files, repo, commit, include, depth + 1)


LICENCES = [("Apache-2.0", "Apache License"), ("AGPL", "GNU AFFERO GENERAL"), ("LGPL", "GNU LESSER GENERAL"),
            ("GPL", "GNU GENERAL PUBLIC"), ("MPL-2.0", "Mozilla Public License"), ("EPL", "Eclipse Public License"),
            ("CC", "Creative Commons"), ("Unlicense", "This is free and unencumbered"), ("BSD", "Redistribution and use"),
            ("ISC", "Permission to use, copy, modify, and"), ("MIT", "Permission is hereby granted, free of charge")]


def find_licence(repo, commit):
    for name in ("LICENSE", "LICENSE.md", "LICENSE.txt", "COPYING"):
        body = try_get(raw_url(repo, commit, name))
        if body:
            text = body.decode("utf-8", "replace")
            return next((label for label, needle in LICENCES if needle.lower() in text.lower()), "other (see " + name + ")")
    return "unknown"


def fetch(corpus):
    candidates = json.loads((corpus / "candidates.json").read_text())
    with futures.ThreadPoolExecutor(8) as pool:
        list(pool.map(lambda c: fetch_file(corpus / "files", c["repo"], c["commit"], c["path"]), candidates))
        repos = sorted({(c["repo"], c["commit"]) for c in candidates})
        licences = dict(zip([r for r, _ in repos], pool.map(lambda r: find_licence(*r), repos)))
    (corpus / "licences.json").write_text(json.dumps(licences, indent=1))


def docs(corpus, gvsite, refs):
    entries, files = [], corpus / "files"

    def add(relative, body, source, licence):
        target = files / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(body)
        entries.append({"path": relative, "source": source, "licence": licence})

    for page in GUIDE:
        url = f"https://plantuml.com/{page}"
        text = (try_get_page(url) or b"").decode("utf-8", "replace")
        examples = [html.unescape(e) for e in re.findall(r"<textarea[^>]*>(.*?)</textarea>", text, re.S)]
        for number, example in enumerate(e for e in examples if e.lstrip().startswith("@start")):
            add(f"_plantuml-guide/{page}/{number:03}.puml", example.encode(), url, "unknown (plantuml.com documentation)")
        print(f"guide {page}: {len(examples)} examples", flush=True)
        time.sleep(1.5)
    base = "https://gitlab.com/graphviz/graphviz.gitlab.io/-/blob/main/"
    for source in sorted(gvsite.glob("content/en/Gallery/**/*.gv.txt")) + sorted(gvsite.glob("static/**/*.gv")):
        relative = source.relative_to(gvsite)
        add(f"_graphviz-site/{str(relative).removesuffix('.txt')}", source.read_bytes(), base + str(relative), "EPL-2.0")
    for page in sorted(gvsite.glob("content/en/docs/**/*.md")):
        relative = page.relative_to(gvsite)
        blocks = re.findall(r"\{\{< dot_card[^>]*>\}\}\n(.*?)\{\{< /dot_card", page.read_text(), re.S)
        for number, block in enumerate(blocks):
            add(f"_graphviz-site/{relative.with_suffix('')}-{number}.gv", block.encode(), base + str(relative), "EPL-2.0")
    for folder in ("tests", "graphs"):
        for source in sorted((refs / "graphviz" / folder).rglob("*")):
            if source.is_file() and source.suffix in (".gv", ".dot") and source.stat().st_size <= MAX_BYTES:
                relative = source.relative_to(refs / "graphviz")
                url = f"https://gitlab.com/graphviz/graphviz/-/blob/main/{relative}"
                add(f"_graphviz-repo/{relative}", source.read_bytes(), url, "EPL-2.0")
    (corpus / "docs.json").write_text(json.dumps(entries, indent=1))


def try_get_page(url):
    global MAX_BYTES
    limit, MAX_BYTES = MAX_BYTES, 8 * 1024 * 1024
    try:
        return try_get(url)
    finally:
        MAX_BYTES = limit


STARTS = {"gantt": "gantt", "mindmap": "mindmap", "wbs": "wbs", "json": "json", "yaml": "yaml", "salt": "salt",
          "nwdiag": "nwdiag", "ebnf": "ebnf", "regex": "regex", "chen": "chen", "dot": "dot-in-puml"}


def classify_dot(text):
    rules = [("dot-html", r"=\s*<\s*<|<table"), ("dot-record", r"shape\s*=\s*\"?M?record"),
             ("dot-cluster", r"subgraph\s+\"?cluster"), ("dot-undirected", r"^\s*(strict\s+)?graph\b")]
    return next((family for family, rule in rules if re.search(rule, text, re.I | re.M)), "dot-digraph")


def classify_puml(text):
    start = re.search(r"@start(\w+)", text).group(1).lower()
    if start != "uml":
        return STARTS.get(start, "other")
    if re.search(r"!include(url)?\s.*C4_|!include\s+<C4/", text):
        return "c4"
    if re.search(r"^\s*!(unquoted\s+|final\s+)*(procedure|function|definelong|foreach|while)\b", text, re.M | re.I):
        return "preprocessor"
    if re.search(r"^\s*!(include|import)", text, re.M):
        return "include"
    body = re.sub(r"(?ms)^\s*/'.*?'/|^\s*'.*?$|^\s*note\b[^:\n]*$.*?^\s*end ?note|^\s*skinparam\s[^\n]*\{.*?\}", "", text)
    rules = [
        ("salt", r"^\s*salt\s*$"), ("nwdiag", r"^\s*nwdiag\s*\{"),
        ("timing", r"^\s*(robust|concise|binary|clock|analog)\s"),
        ("activity-old", r"\(\*(top)?\)\s*-"),
        ("activity", r"^\s*(#\w+)?:[^\n]*[;|<>/\]}]\s*$|^\s*:[^;:]*;\s*$|^\s*(start|stop)\s*$"),
        ("state", r"\[\*\]|^\s*state\s"),
        ("sequence", r"^\s*(participant|autonumber|activate|alt|loop|opt|par|box)\b"),
        ("other", r"^\s*archimate\s"),
        ("class", r"^\s*((abstract|static)\s+)?(class|interface|enum|annotation|entity\s+\S+(\s+as\s+\S+)?\s*(<<.*>>)?\s*\{)|^\s*abstract\s|<\|[-.]|[-.]\|>"),
        ("object", r"^\s*(object|map)\s"),
        ("usecase", r"^\s*usecase\b|\([A-Za-z][^()\n]*\)\s*([-.]|as\b|$)|[-.]>\s*\([^)]+\)"),
        ("deployment", r"^\s*(node|artifact|cloud|storage|folder|frame|stack|queue|file|card|agent|hexagon)\s"),
        ("component", r"^\s*(component|package|rectangle|interface|database)\b|^\s*\[[^\]*]+\]"),
        ("sequence", r"[-.]+(>>?|\\\\|//|x|o)|<<?[-.]+"),
    ]
    return next((family for family, rule in rules if re.search(rule, body, re.M)), "other")


def normalised(body):
    return b"\n".join(line.rstrip() for line in body.replace(b"\r\n", b"\n").strip().split(b"\n"))


def run_original(refs, corpus, entry):
    source, stem = corpus / "files" / entry["path"], refs / "originals" / entry["sha256"]
    stem.parent.mkdir(exist_ok=True)
    if stem.with_suffix(".svg").exists():
        return None
    if entry["family"].startswith("dot-") and entry["path"].endswith((".dot", ".gv")):
        command = ["timeout", "-k", "5", "60", refs / "bin/dot", "-Tsvg", "-o", stem.with_suffix(".svg"), source]
        result = subprocess.run(command, capture_output=True, cwd=source.parent, stdin=subprocess.DEVNULL)
    else:
        script = pathlib.Path(__file__).resolve().parent / "plantuml-original.sh"
        result = subprocess.run([script, refs, corpus / "files", source, stem], capture_output=True)
    if result.returncode == 0 and stem.with_suffix(".svg").exists():
        return None
    stem.with_suffix(".svg").unlink(missing_ok=True)
    message = result.stderr.decode("utf-8", "replace").strip().replace(str(corpus / "files"), "")
    return f"original exited with {result.returncode}: {message[-400:]}"


def gather(corpus):
    licences = json.loads((corpus / "licences.json").read_text())
    for c in json.loads((corpus / "candidates.json").read_text()):
        slug = c["repo"].removeprefix("github.com/")
        url = f"https://{c['repo']}/blob/{c['commit']}/{urllib.parse.quote(c['path'])}"
        yield {"path": f"{slug}/{c['path']}", "source": url, "licence": licences.get(c["repo"], "unknown")}
    yield from json.loads((corpus / "docs.json").read_text())


def static_problem(entry, text):
    if entry["path"].endswith((".dot", ".gv")):
        return None
    return None if re.search(r"^\s*@start\w+", text, re.M) else "no @start line (an include fragment)"


def balance(entries):
    """Limits what one owner and one family contribute; the documentation collections are kept whole."""
    per_owner, per_family, kept = collections.Counter(), collections.Counter(), []
    for entry in sorted(entries, key=lambda e: e["sha256"]):
        owner, family = entry["path"].split("/")[0], entry["family"]
        if owner.startswith("_") and owner != "_graphviz-repo":
            kept.append(entry)
            continue
        limit = PER_FAMILY if owner == "_graphviz-repo" else PER_OWNER_AND_FAMILY
        if per_owner[owner, family] < limit and per_family[family] < PER_FAMILY:
            per_owner[owner, family] += 1
            per_family[family] += 1
            kept.append(entry)
    return kept


def validate(corpus, refs):
    seen, entries, invalid, duplicates = set(), [], [], 0
    for entry in gather(corpus):
        source = corpus / "files" / entry["path"]
        if not source.is_file():
            continue
        body = source.read_bytes()
        key = hashlib.sha256(normalised(body)).hexdigest()
        if key in seen:
            duplicates += 1
            continue
        seen.add(key)
        entry |= {"sha256": hashlib.sha256(body).hexdigest(), "bytes": len(body)}
        text = body.decode("utf-8", "replace")
        problem = static_problem(entry, text)
        if problem:
            invalid.append(entry | {"reason": problem})
            continue
        is_dot = entry["path"].endswith((".dot", ".gv"))
        entries.append(entry | {"family": classify_dot(text) if is_dot else classify_puml(text)})
    entries = balance(entries)
    done, lock = [0], threading.Lock()

    def check(entry):
        problem = run_original(refs, corpus, entry)
        with lock:
            done[0] += 1
            if done[0] % 200 == 0:
                print(f"validated {done[0]} of {len(entries)}", flush=True)
        return problem

    with futures.ThreadPoolExecutor(12) as pool:
        problems = list(pool.map(check, entries))
    invalid += [e | {"reason": p} for e, p in zip(entries, problems) if p]
    valid = [e for e, p in zip(entries, problems) if p is None]
    (corpus / "manifest.json").write_text(json.dumps(valid, indent=1, ensure_ascii=False))
    (corpus / "invalid.json").write_text(json.dumps(invalid, indent=1, ensure_ascii=False))
    print(f"valid {len(valid)}, invalid {len(invalid)}, duplicates {duplicates}")
    for family, count in sorted(collections.Counter(e["family"] for e in valid).items()):
        print(f"{family:16}{count:6}")


def main():
    refs, gvsite = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    corpus = refs / "corpus"
    corpus.mkdir(parents=True, exist_ok=True)
    stages = {"search": lambda: search(corpus), "fetch": lambda: fetch(corpus),
              "docs": lambda: docs(corpus, gvsite, refs), "validate": lambda: validate(corpus, refs)}
    for name in sys.argv[3:] or stages:
        stages[name]()


main()
