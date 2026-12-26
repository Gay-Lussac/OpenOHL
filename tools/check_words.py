#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Fails when a text of the programs has a gap of several spaces inside a
sentence (2026-12-26): what a text written over several lines of the source
keeps of their indentation when a line does not end with a backslash.

    python3 -I tools/check_words.py [TREE]
    python3 -I tools/check_words.py --test

Reads the string literals of the Rust sources git knows in crates/, apps/
and plugins/, as they are printed. A gap: GAP spaces or more, or the end of a
source line with its indentation, after WORDS words of the same line.
Indentation after a line's end written `\\n` is meant, and so are raw strings
(`r"…"`: files and code) and statements for a database. Other places meant so are in MEANT, with the reason.
"""

import re
import subprocess
import sys
from pathlib import Path

GAP = 4
WORDS = 3

# (file, words of the text): why the text's gaps stay. One that is not there
# any more fails too.
MEANT = {
    ("crates/ohl-line/src/validate.rs", "holds a tap clamp"): "known: a core crate, to repair",
    ("crates/ohl-line/src/validate_reference.rs", "holds a tap clamp"): "known: as validate.rs",
    ("crates/ohl-plugins/src/settings.rs", "not sandboxed"): "known: a core crate, to repair",
    ("crates/ohl-plugins/src/sdk.rs", "fn describe()"): "a plugin's source",
    ("crates/ohl-app/src/tests/foundations_placed.rs", "flown along"): "a table on the console",
    ("crates/ohl-drawing/src/sheet_tests.rs", "|E    (T1"): "an empty field of a title block",
}

# What a source is made of, as far as strings go: comments, raw strings,
# strings, characters.
PARTS = re.compile(
    r"""//[^\n]*|/\*.*?\*/"""
    r"""|(?<![A-Za-z0-9_])[bc]?r(?P<h>\#*)".*?"(?P=h)"""
    r"""|"(?P<text>(?:[^"\\]|\\.)*)\""""
    r"""|'(?:\\[^\n']+|\\'|[^\\'\n])'""",
    re.S,
)
JOINED = re.compile(r"\\\n\s*")
HOLE = re.compile(r"(?<=\S)(?: {%d,}|[ \t]*\n[ \t]+)(?=\S)" % GAP)
WORD = re.compile(r"[^\W\d_]{2,}")
# Statements for a database, written over several lines.
SQL = re.compile(
    r"\b(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|PRAGMA|VALUES|WHERE|FROM|JOIN|BEGIN"
    r"|IS NULL)\s"
)
FOLDERS = ("crates", "apps", "plugins")


def gaps(source):
    """The gaps in `source`'s texts: (line, words before, words after,
    the text)."""
    for part in PARTS.finditer(source):
        text = part["text"]
        if text is None or ("    " not in text and "\n" not in text):
            continue
        if SQL.search(text):
            continue
        text = JOINED.sub("", text)
        for hole in HOLE.finditer(text):
            before = re.split(r"\\n|\n", text[: hole.start()])[-1]
            # (After `\n`: a new line's indentation.)
            if len(WORD.findall(before)) < WORDS:
                continue
            after = re.split(r"\\n|\n", text[hole.end() :])[0]
            yield source.count("\n", 0, part.start()) + 1, before, after, text


def meant(file, text):
    """The place in MEANT it is, if any."""
    return next((k for k in MEANT if k[0] == file and k[1] in text), None)


def check(tree):
    listed = subprocess.run(
        ["git", "-C", tree, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--"]
        + [f"{f}/*.rs" for f in FOLDERS],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    faults, seen = [], set()
    for file in filter(None, listed.split("\0")):
        path = Path(tree, file)
        if not path.is_file():
            continue
        for line, before, after, text in gaps(path.read_text(encoding="utf-8")):
            place = meant(file, text)
            if place:
                seen.add(place)
            else:
                faults.append(f"{file}:{line}: …{before[-40:]}␣␣␣{after[:40]}…")
    faults += [f"{f}: “{w}” is in MEANT and not there" for f, w in MEANT if (f, w) not in seen]
    return faults


def test():
    def found(source):
        return [(line, before) for line, before, _, _ in gaps(source)]

    lost = 'say("the wire did not solve,        so it is not drawn");'
    assert found(lost) == [(1, "the wire did not solve,")]
    assert found('\nsay("the wire did not solve,\n        so it is not drawn");') == [
        (2, "the wire did not solve,")
    ]
    for good in [
        'say("the wire did not solve, \\\n        so it is not drawn");',
        'say("the wire did not solve:\\n        the reason");',
        'say("point        joint        offset");',
        'say(r#"the wire did not solve,        so "it" is not drawn"#);',
        'run("SELECT the, wires, that\n        FROM the_line");',
        "// \"the wire did not solve,        so it is not drawn\"",
        "/* \"the wire did not solve,        so */ let a = '\"'; let b = 'c'; // \"",
        "fn f<'a>(x: &'a str) { say(\"a\"); say(\"b\") }        // the wire did not",
    ]:
        assert found(good) == [], good
    # A quote as a character does not turn the texts inside out.
    assert found("let q = '\"'; let r = '\\''; " + lost) == [(1, "the wire did not solve,")]


def main():
    if sys.argv[1:] == ["--test"]:
        test()
        print("check_words: tests pass")
        return 0
    tree = sys.argv[1] if len(sys.argv) > 1 else str(Path(__file__).resolve().parent.parent)
    faults = check(tree)
    for f in faults:
        print(f)
    print(f"texts with a gap in their words: {len(faults)}; {len(MEANT)} meant")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
