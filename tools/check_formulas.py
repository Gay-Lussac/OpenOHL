#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Checks that every formula of the manual reaches the built book as it is
written, and that KaTeX reads it.

    python3 -I tools/check_formulas.py [BOOK] [DOCS]
    python3 -I tools/check_formulas.py --test

BOOK: the built book (target/book), DOCS: its sources (docs). Standard
library only. Fails on: a formula of a page's source that is not in the
built page, sign for sign; a control character in a page; `\\\\(` or `$...$`
left in a page's text; a row break before a letter or a sign (`\\\\alpha`:
a backslash too many); a formula KaTeX does not read. KaTeX runs with node,
else with the JavaScript of macOS; with neither the last line says that
this was not checked.
"""

import html.parser
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import mdbook_formulas  # noqa: E402

JSC = "/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc"
TWICE = re.compile(r"(?<!\\)(?:\\\\)+(?=[A-Za-z,;!%{}])")
CONTROL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]")
VOID = {"area", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}


class Page(html.parser.HTMLParser):
    """The formulas and the other text of a built page."""

    def __init__(self):
        super().__init__()
        self.open = []
        self.formulas = []
        self.text = []

    def handle_starttag(self, tag, attrs):
        if tag in VOID:
            return
        if self.open and self.open[-1] == "formula":
            self.formulas[-1] += f"<{tag}>"
        is_formula = tag == "span" and ("class", "formula") in attrs
        if is_formula:
            self.formulas.append("")
        self.open.append("formula" if is_formula else tag)

    def handle_endtag(self, tag):
        name = "formula" if tag == "span" and "formula" in self.open[-1:] else tag
        if name in self.open:
            while self.open.pop() != name:
                pass

    def handle_data(self, data):
        if "formula" in self.open:
            self.formulas[-1] += data
        elif not {"code", "pre", "script", "style"} & set(self.open):
            self.text.append(data)


def compare(name, source, built):
    """What is wrong with page `name`: its formulas and the faults."""
    faults = []
    m = CONTROL.search(source)
    if m:
        faults.append(f"{name}:{source.count(chr(10), 0, m.start()) + 1}: a control character")
    try:
        want = mdbook_formulas.formulas(source)
    except mdbook_formulas.Fault as e:
        return [], faults + [f"{name}: {e}"]
    page = Page()
    page.feed(built)
    lines = [source.count("\n", 0, a) + 1 for a, _, _ in want]
    want = [f for _, _, f in want]
    for line, f in zip(lines, want):
        if TWICE.search(f):
            faults.append(f"{name}:{line}: a backslash too many: {f}")
    if page.formulas != want:
        k = next((k for k, (a, b) in enumerate(zip(page.formulas, want)) if a != b), min(len(want), len(page.formulas)))
        faults.append(f"{name}:{(lines + [0])[k]}: not as written: {(want + ['(none)'])[k]}")
    rest = "".join(page.text)
    for m in re.finditer(r"\\[()\[\]]|\$[A-Za-z\\][^$\n]{0,60}\$", rest):
        faults.append(f"{name}: a formula left as text: {rest[max(0, m.start() - 20):m.end() + 30]!r}")
    return [(name, line, f) for line, f in zip(lines, want)], faults


def katex(engine, library, formulas):
    """The formulas KaTeX does not read."""
    script = (
        "var module = {exports: {}}, exports = module.exports;\n"
        + library.read_text("utf-8")
        + "\nvar K = module.exports.render ? module.exports : katex, out = [], all = "
        + json.dumps([f for _, _, f in formulas])
        + """;
for (var i = 0; i < all.length; i++) {
  try {
    K.renderToString(all[i].slice(2, -2), {displayMode: all[i][1] === "[", throwOnError: true, strict: false});
  } catch (e) { out.push([i, String(e.message)]); }
}
(typeof console === "object" && typeof process === "object" ? console.log : print)(JSON.stringify([all.length, out]));
"""
    )
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "formulas.js")
        Path(path).write_text(script, "utf-8")
        run = subprocess.run([engine, path], capture_output=True, text=True, timeout=120)
    if run.returncode != 0:
        return [f"KaTeX did not run: {run.stderr.strip()[-300:]}"]
    count, unread = json.loads(run.stdout.strip().splitlines()[-1])
    assert count == len(formulas)
    return [f"{formulas[i][0]}:{formulas[i][1]}: KaTeX: {why}" for i, why in unread]


def check(book, docs):
    summary = (docs / "SUMMARY.md").read_text("utf-8")
    pages = [m for m in re.findall(r"\]\(([^)#\s]+\.md)\)", summary)]
    formulas, faults = [], []
    for name in dict.fromkeys(pages):
        built = book / re.sub(r"README$", "index", name[:-3])
        built = built.with_name(built.name + ".html")
        if not built.is_file():
            faults.append(f"{name}: not in {book}")
            continue
        f, wrong = compare(name, (docs / name).read_text("utf-8"), built.read_text("utf-8"))
        formulas += f
        faults += wrong
    library = book / "formulas" / "katex" / "katex.min.js"
    engine = shutil.which("node") or (JSC if os.access(JSC, os.X_OK) else None)
    if not library.is_file():
        faults.append(f"{library} is missing")
    elif engine:
        faults += katex(engine, library, formulas)
    return len(formulas), faults, engine


def test():
    def built(source):
        """As mdBook writes the page, near enough: the references read."""
        return "<p>" + mdbook_formulas.page(source) + "</p>"

    good = "a \\\\( a_1\\,b_2 \\\\) b \\\\[ \\begin{pmatrix} 1 \\\\ 2\\end{pmatrix} \\\\] `\\\\( no \\\\)` \\( c \\)"
    f, wrong = compare("p", good, built(good).replace("`\\\\( no \\\\)`", "<code>\\( no \\)</code>"))
    assert [x[2] for x in f] == ["\\(a_1\\,b_2\\)", "\\[\\begin{pmatrix} 1 \\\\ 2\\end{pmatrix}\\]", "\\(c\\)"], f
    assert not wrong, wrong
    for bad, page in [
        ("\\\\( a\\,b \\\\)", '<span class="formula">\\(a,b\\)</span>'),
        ("\\\\( a_1 b_2 \\\\)", '<span class="formula">\\(a<em>1 b</em>2\\)</span>'),
        ("\\\\( a \\\\)", "(a)"),
        ("x", "\\(a\\)"),
        ("x", "$W_s$"),
        ("x \x08eta", "x"),
        ("\\\\( a \\\\\\\\alpha \\\\)", None),
        ("\\\\( \x08eta \\\\)", None),
        ("\\\\( a\n\nb \\\\)", None),
        ("\\\\( a", None),
    ]:
        try:
            page = page if page is not None else built(bad)
        except mdbook_formulas.Fault:
            page = ""
        assert compare("p", bad, page)[1], bad
    table = "| a | b |\n|---|---|\n| \\\\( |x| \\\\) | 2 |"
    assert "|x|" not in mdbook_formulas.page(table)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    root = Path(__file__).resolve().parent.parent
    book = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target" / "book"
    docs = Path(sys.argv[2]) if len(sys.argv) > 2 else root / "docs"
    count, faults, engine = check(book, docs)
    for f in faults:
        print(f)
    how = f"read by KaTeX ({Path(engine).name})" if engine else "NOT tried with KaTeX: no node here"
    print(f"{count} formulas as written, {how}" if not faults else f"{len(faults)} faults in {count} formulas")
    sys.exit(1 if faults else 0)


if __name__ == "__main__":
    main()
