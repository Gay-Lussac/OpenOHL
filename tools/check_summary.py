#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Check that the book's table of contents holds every page once.

Standard library only; run from the repository root:

    python3 -I tools/check_summary.py

Every Markdown page under docs/ (but docs/SUMMARY.md itself) must be
linked from docs/SUMMARY.md exactly once: a page missing is not in the
book (an orphan, reached only by a link, absent from the book's search
and its order); a page listed twice appears twice. Every page the summary
names must exist. And the manual keeps its order (decided 2026-12-06: "a
complete manual of the software in the end so that people can use it"):
the parts Getting started, Tutorial, Workflows, the reference of each
application, Theory manual, Validation and Glossary, in that order.
Prints each fault; exits 1 if there is any.
"""

import os
import re
import sys

DOCS = "docs"
ENTRY = re.compile(r"^\s*-\s*\[[^\]]*\]\(([^)#\s]+)(?:#[^)]*)?\)|^\[[^\]]*\]\(([^)#\s]+)\)")
PART = re.compile(r"^#\s+(.*?)\s*$")

# The manual's parts, in order: each a prefix of a part title of the summary.
ORDER = [
    "Getting started",
    "Tutorial",
    "Workflows",
    "Reference: OHL-Design",
    "Reference: OHL-Structure",
    "Reference: OHL-Foundations",
    "Reference: OHL-Server",
    "Theory manual",
    "Validation",
    "Glossary",
]


def main():
    summary = os.path.join(DOCS, "SUMMARY.md")
    listed = {}
    parts = []
    faults = []
    with open(summary, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            m = PART.match(line)
            if m and n > 1:
                parts.append(m.group(1))
                continue
            m = ENTRY.match(line)
            if not m:
                continue
            page = os.path.normpath(m.group(1) or m.group(2))
            listed.setdefault(page, []).append(n)
    for page, lines in sorted(listed.items()):
        if not os.path.isfile(os.path.join(DOCS, page)):
            faults.append(f"SUMMARY.md:{lines[0]}: {page} does not exist")
        if len(lines) > 1:
            faults.append(f"SUMMARY.md:{','.join(map(str, lines))}: {page} listed {len(lines)} times")
    for root, _, files in os.walk(DOCS):
        for name in sorted(files):
            if not name.endswith(".md"):
                continue
            page = os.path.normpath(os.path.relpath(os.path.join(root, name), DOCS))
            if page == "SUMMARY.md":
                continue
            if page not in listed:
                faults.append(f"{os.path.join(DOCS, page)}: not in SUMMARY.md (an orphan page)")
    at = []
    for want in ORDER:
        hit = [i for i, p in enumerate(parts) if p.startswith(want)]
        if not hit:
            faults.append(f"SUMMARY.md: no part named {want!r}")
        else:
            at.append((hit[0], want))
    if [w for _, w in sorted(at)] != [w for _, w in at]:
        faults.append(
            "SUMMARY.md: the parts are not in the manual's order: " + ", ".join(ORDER)
        )
    for f in faults:
        print(f)
    print(f"{len(listed)} pages in the summary, {len(faults)} fault(s)")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
