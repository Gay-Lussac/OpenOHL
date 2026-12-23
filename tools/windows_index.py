#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""The manual's page *Windows by title*, made from the help review's
coverage tables.

Standard library only; run from the repository root:

    python3 -I tools/windows_index.py           writes the page
    python3 -I tools/windows_index.py --check   says whether it is current
                                                (the full check runs this)

Reads docs/development/help-review-2026-12-06.md: under each application's
heading (`## OHL-Design`, `## OHL-Structure`, `## OHL-Foundations`,
`## OHL-Server`), every row of
its tables — the window's title as shown, where it is opened from and the
section its help opens — and writes docs/user-guide/windows-by-title.md:
one row per window, sorted by title, with its application, menu path and a
link to its section (decided 2026-12-09, the help review's gap M1-b). The
links are the table's, made relative to the page; the link check checks
them.
"""

import os
import re
import sys

REVIEW = os.path.join("docs", "development", "help-review-2026-12-06.md")
PAGE = os.path.join("docs", "user-guide", "windows-by-title.md")
APPS = ("OHL-Design", "OHL-Structure", "OHL-Foundations", "OHL-Server")
LINK = re.compile(r"\]\(([^)\s]+)\)")

HEAD = """# Windows by title

*Built, in active development (not approved yet).* Every window, table and
dialog of the applications by its title as shown, with where it is
opened from and its section of this manual (each window's **user guide ↗**
button opens the same section). Made from the help review's coverage
tables by `tools/windows_index.py`; do not edit by hand.

| Window | Application | Opened from | Its section |
|---|---|---|---|
"""


def cells(line):
    """A table row's cells (a `|` inside a link or code kept)."""
    out, cur, depth, code = [], "", 0, False
    for ch in line.strip()[1:]:
        if ch == "`":
            code = not code
        elif ch in "[(" and not code:
            depth += 1
        elif ch in "])" and not code:
            depth = max(0, depth - 1)
        if ch == "|" and depth == 0 and not code:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    return out


def relink(text):
    """The review's links (relative to docs/development/) made relative to
    docs/user-guide/."""
    def fix(m):
        target = m.group(1)
        if re.match(r"^[a-z][a-z0-9+.-]*:", target) or target.startswith("#"):
            return m.group(0)
        file_part, hash_, anchor = target.partition("#")
        dest = os.path.normpath(os.path.join("docs", "development", file_part))
        rel = os.path.relpath(dest, os.path.join("docs", "user-guide"))
        return "](" + rel.replace(os.sep, "/") + hash_ + anchor + ")"
    return LINK.sub(fix, text)


def rows():
    app, header, out = None, None, []
    with open(REVIEW, encoding="utf-8") as f:
        for line in f:
            if line.startswith("## "):
                name = line[3:].strip()
                app = name if name in APPS else None
                header = None
                continue
            if app is None or not line.startswith("|"):
                header = None if not line.startswith("|") else header
                continue
            c = cells(line)
            if header is None:
                header = c
                continue
            if set("".join(c)) <= set("-: "):
                continue
            try:
                window = c[header.index("Window")]
                opened = c[header.index("Opened from")]
                helps = c[header.index("Help opens")]
            except (ValueError, IndexError):
                continue
            if not window:
                continue
            out.append((window, app, opened, relink(helps)))
    out.sort(key=lambda r: (r[0].lower(), APPS.index(r[1])))
    return out


def page():
    return HEAD + "".join(
        f"| {w} | {a} | {o} | {h} |\n" for w, a, o, h in rows())


def main(argv):
    text = page()
    if argv[1:] == ["--check"]:
        try:
            with open(PAGE, encoding="utf-8") as f:
                current = f.read()
        except FileNotFoundError:
            current = ""
        if current != text:
            print(f"{PAGE} is not current: python3 -I tools/windows_index.py")
            return 1
        print(f"{PAGE}: current ({text.count(chr(10)) - HEAD.count(chr(10))} windows)")
        return 0
    with open(PAGE, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"wrote {PAGE}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
