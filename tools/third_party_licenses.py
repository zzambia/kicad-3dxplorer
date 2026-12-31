#!/usr/bin/env python3
"""Write the list of third-party Rust libraries and their licences into README.md.

    python tools/third_party_licenses.py           update README.md
    python tools/third_party_licenses.py --check   fail if README.md is out of date

It asks Cargo for every library the program is built with (normal and build
dependencies, not test-only ones) on each platform a release is made for, and
groups them by licence between the markers
<!-- third-party-licenses:start --> and <!-- third-party-licenses:end -->.
Runs from the repository root, with the standard library only.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGETS = ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc", "aarch64-apple-darwin"]
START, END = "<!-- third-party-licenses:start -->", "<!-- third-party-licenses:end -->"
# Order of the usual licences inside an "A OR B" choice.
ORDER = ["MIT", "Apache-2.0", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Unlicense", "BSL-1.0", "CC0-1.0", "MIT-0"]


def libraries() -> dict:
    """{(name, version): licence} over all release targets."""
    found = {}
    for target in TARGETS:
        out = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
            cwd=ROOT, capture_output=True, check=True,
        ).stdout
        meta = json.loads(out)
        packages = {p["id"]: p for p in meta["packages"]}
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        root = meta["resolve"]["root"]
        seen, todo = set(), [root]
        while todo:
            node = todo.pop()
            if node in seen:
                continue
            seen.add(node)
            for dep in nodes[node]["deps"]:
                if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                    todo.append(dep["pkg"])
        for pid in seen:
            if pid == root:
                continue
            p = packages[pid]
            found[(p["name"], p["version"])] = p.get("license") or "see the library's licence file"
    return found


def canonical(expr: str) -> str:
    """The same choice of licences always written the same way."""
    expr = re.sub(r"\s+", " ", re.sub(r"\s*/\s*", " OR ", expr)).strip()
    if re.fullmatch(r"[\w.\-]+( OR [\w.\-]+)*", expr):
        parts = sorted(set(expr.split(" OR ")), key=lambda x: (ORDER.index(x) if x in ORDER else len(ORDER), x))
        return " OR ".join(parts)
    return expr


def section() -> str:
    groups = defaultdict(set)
    for (name, _), lic in libraries().items():
        groups[canonical(lic)].add(name)
    total = sum(len(v) for v in groups.values())
    lines = [
        START,
        f"The program is built with {total} Rust libraries (crates, counting indirect",
        "ones; `Cargo.lock` gives their exact versions). Each keeps its own licence;",
        "where a library offers a choice (\"A OR B\"), either applies. Written by",
        "`tools/third_party_licenses.py`.",
        "",
        "| Licence | Libraries |",
        "|---|---|",
    ]
    for lic, names in sorted(groups.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        lines.append(f"| {lic} | {', '.join(sorted(names, key=str.lower))} |")
    lines.append(END)
    return "\n".join(lines)


def main() -> None:
    readme = ROOT / "README.md"
    text = readme.read_text(encoding="utf-8")
    if START not in text or END not in text:
        sys.exit(f"README.md has no {START} … {END} markers")
    new = text[: text.index(START)] + section() + text[text.index(END) + len(END):]
    if "--check" in sys.argv[1:]:
        if new != text:
            sys.exit("README.md: the third-party licence list is out of date; run tools/third_party_licenses.py")
        print("third-party licence list is up to date")
    elif new != text:
        readme.write_text(new, encoding="utf-8")
        print("README.md updated")
    else:
        print("README.md already up to date")


if __name__ == "__main__":
    main()
