#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Hands the manual's formulas through mdBook as they are written.

mdBook runs it while it builds the book (book.toml,
[preprocessor.formulas]); standard library only. Markdown would take a
backslash before a sign out of a formula and make `_..._` italics: each
formula goes into a <span class="formula">, every sign of it written as a
character reference, which Markdown leaves alone. docs/formulas/formulas.js
sets it in the browser.

A formula is \\\\( ... \\\\) in the text and \\\\[ ... \\\\] on a line of its own
(one backslash does too), plain TeX between; not in code. One that is not
closed, runs over an empty line or holds a control character stops the
build with its page and line.
"""

import json
import re
import sys

OPEN = re.compile(r"(?<!\\)\\{1,2}([(\[])")
FENCE = re.compile(r"^[ >]*(`{3,}|~{3,})")
CLOSED_BY = {"(": ")", "[": "]"}


class Fault(Exception):
    """What is wrong with a formula, and in which line."""


def code(text):
    """The parts of `text` that are code: (from, to)."""
    out = []
    at = 0
    fence = None
    for line in text.splitlines(keepends=True):
        m = FENCE.match(line)
        if fence:
            if m and m[1][0] == fence[1][0] and len(m[1]) >= len(fence[1]) and not line[m.end():].strip():
                out.append((fence[0], at + len(line)))
                fence = None
        elif m and not ("`" in line[m.end():] and m[1][0] == "`"):
            fence = (at, m[1])
        at += len(line)
    if fence:
        out.append((fence[0], at))
    # Code in the text: runs of backticks of one length, in one paragraph.
    spans = []
    last = 0
    for a, b in out + [(len(text), len(text))]:
        for part in re.finditer(r"(?:[^\n]*\S[^\n]*(?:\n|$))+", text[last:a]):
            runs = list(re.finditer(r"`+", part[0]))
            k = 0
            while k < len(runs):
                j = next((j for j in range(k + 1, len(runs)) if len(runs[j][0]) == len(runs[k][0])), None)
                if j is None:
                    k += 1
                    continue
                spans.append((last + part.start() + runs[k].start(), last + part.start() + runs[j].end()))
                k = j + 1
        last = b
    return sorted(out + spans)


def formulas(text):
    """Every formula of a Markdown page: (from, to, its text with the
    delimiters \\( \\) or \\[ \\])."""
    out = []
    parts = code(text)
    at = 0
    while m := OPEN.search(text, at):
        inside = next((b for a, b in parts if a <= m.start() < b), None)
        if inside:
            at = inside
            continue
        line = text.count("\n", 0, m.start()) + 1
        shut = CLOSED_BY[m[1]]
        end = re.compile(r"(?<!\\)\\{1,2}" + re.escape(shut)).search(text, m.end())
        body = text[m.end():end.start()] if end else ""
        if not end or re.search(r"\n[ >]*\n", body):
            raise Fault(f"line {line}: a formula opened with \\{m[1]} is not closed in its paragraph "
                        f"(a bracket that is none: &#{ord(m[1])};)")
        if OPEN.search(body.replace("\\\\[", "")):
            raise Fault(f"line {line}: a formula inside a formula")
        if re.search(r"[\x00-\x09\x0b-\x1f\x7f]", body):
            raise Fault(f"line {line}: a control character in a formula (a backslash read as \\b, \\t ...)")
        # A formula over two lines of a quotation: without its marks.
        start = text.rfind("\n", 0, m.start()) + 1
        if text[start:m.start()].lstrip().startswith(">"):
            body = re.sub(r"\n[ >]*", " ", body)
        body = " ".join(body.split())
        out.append((m.start(), end.end(), f"\\{m[1]}{body}\\{shut}"))
        at = end.end()
    return out


def shown(formula):
    """A formula as the page holds it."""
    signs = "".join(c if c.isalnum() or c == " " or ord(c) > 126 else f"&#{ord(c)};" for c in formula)
    return f'<span class="formula">{signs}</span>'


def page(text):
    """A Markdown page with its formulas handed through."""
    out = []
    at = 0
    for a, b, formula in formulas(text):
        out += [text[at:a], shown(formula)]
        at = b
    return "".join(out) + text[at:]


def chapters(value):
    """Every chapter in the book as mdBook gives it."""
    if isinstance(value, list):
        for v in value:
            yield from chapters(v)
    elif isinstance(value, dict):
        if isinstance(value.get("Chapter"), dict):
            yield value["Chapter"]
            yield from chapters(value["Chapter"].get("sub_items", []))
        else:
            for v in value.values():
                yield from chapters(v)


def main():
    if sys.argv[1:2] == ["supports"]:
        sys.exit(0 if sys.argv[2:] == ["html"] else 1)
    _, book = json.loads(sys.stdin.buffer.read())
    faults = []
    for c in chapters(book):
        try:
            c["content"] = page(c["content"])
        except Fault as e:
            faults.append(f"{c.get('source_path') or c.get('path')}, {e}")
    if faults:
        sys.exit("formulas of the manual:\n" + "\n".join(faults))
    sys.stdout.buffer.write(json.dumps(book).encode())


if __name__ == "__main__":
    main()
