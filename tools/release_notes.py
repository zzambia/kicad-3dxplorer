#!/usr/bin/env python3
"""Release helper for the GitHub workflow (.github/workflows/release.yml).

    python tools/release_notes.py v0.5.1            print that version's CHANGELOG section
    python tools/release_notes.py --check v0.5.1    fail unless the tag matches Cargo.toml
                                                    (and warn if the README badge is behind)

Runs from the repository root, with the standard library only.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def cargo_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    package = text.split("[package]", 1)[1].split("\n[", 1)[0]
    m = re.search(r'^version\s*=\s*"([^"]+)"', package, re.M)
    if not m:
        sys.exit("no version in Cargo.toml")
    return m.group(1)


def tag_version(tag: str) -> str:
    m = re.fullmatch(r"v(\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?)", tag.strip())
    if not m:
        sys.exit(f"tag {tag!r} is not of the form vMAJOR.MINOR.PATCH")
    return m.group(1)


def notes(version: str) -> str:
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    # A section starts with "## 0.5.1 — date" and ends at the next "## ".
    m = re.search(rf"^## {re.escape(version)}\b.*?$\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not m or not m.group(1).strip():
        return f"KiCad 3Dxplorer {version}.\n\nSee CHANGELOG.md for details.\n"
    return m.group(1).strip() + "\n"


def main() -> None:
    args = sys.argv[1:]
    check = "--check" in args
    args = [a for a in args if a != "--check"]
    if len(args) != 1:
        sys.exit(__doc__)
    version = tag_version(args[0])
    if check:
        cargo = cargo_version()
        if cargo != version:
            sys.exit(f"tag v{version} does not match Cargo.toml version {cargo}")
        print(f"tag v{version} matches Cargo.toml")
        # The README's release badge is written by hand: warn when it is behind.
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        badge = re.search(r"img\.shields\.io/badge/release-v([0-9][^-?\s]*)-", readme)
        if not badge:
            print("::warning::no release badge found in README.md")
        elif badge.group(1) != version:
            print(f"::warning::README.md release badge says v{badge.group(1)}, the tag is v{version}")
    else:
        # UTF-8 whatever the console's code page (the notes contain Δ, —, …).
        sys.stdout.buffer.write(notes(version).encode("utf-8"))


if __name__ == "__main__":
    main()
