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
left in a page's text; a file of KaTeX, in the sources or the book, that is
not the released one (its long lines are let through by the scan for
private names); a row break before a letter or a sign (`\\\\alpha`:
a backslash too many); a formula KaTeX does not read. KaTeX runs with node,
else with the JavaScript of macOS; with neither the last line says that
this was not checked.
"""

import hashlib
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

# The files of KaTeX 0.16.9 as released (docs/formulas/katex), by SHA-256.
KATEX = {
    "766ccc1f306c885aa45542a9846bbd0a505b27a0374f146778171c2254ce18e3": "LICENSE.txt",
    "0cdd387c9590a1a9f9794560022dbb59654a7d86f187aa0c81495ad42d3a7308": "fonts/KaTeX_AMS-Regular.woff2",
    "de7701e42cf1f4cf0b766c03fb27977207eee2f4fd5d76fa82188406da43ea4c": "fonts/KaTeX_Caligraphic-Bold.woff2",
    "5d53e70ad607c2352162dec9e0923fb54ecdafaccbf604cd8dcf7d00facb989b": "fonts/KaTeX_Caligraphic-Regular.woff2",
    "74444efd593c005e3f4573b44524704c0af0a937fe911cca9e94068d0d140d3f": "fonts/KaTeX_Fraktur-Bold.woff2",
    "51814d270d06ff0255dba0799994fa4d8c84d11f09951d47595f4abb1f3602dc": "fonts/KaTeX_Fraktur-Regular.woff2",
    "0f60d1b897938ec918c8ce073092411baf9438f6739465693ff18b0f9d20b021": "fonts/KaTeX_Main-Bold.woff2",
    "99cd42a3c072d918f2f44984a807cf7aa16e13545fd0875fc07c6c65f99e715b": "fonts/KaTeX_Main-BoldItalic.woff2",
    "97479ca6cce906abc961ecac96faa5f9ca2e61b8e7670d475826bcdee9a7c267": "fonts/KaTeX_Main-Italic.woff2",
    "c2342cd8b869e01752a9321dc17213fc40d4d04c79688c1d43f2cf316abd7866": "fonts/KaTeX_Main-Regular.woff2",
    "dc47344dbb6cb5b655c8460d561f4df5f501b90c804ad3c6cec65fe322351ab1": "fonts/KaTeX_Math-BoldItalic.woff2",
    "7af58c5ec8f132a2ddde9027c6d7814decce4d3b822a11192a42a20e2e973264": "fonts/KaTeX_Math-Italic.woff2",
    "e99ae51144bf1232efcc1bfe5add36262c6866b0faab24fa75740e1b98577a62": "fonts/KaTeX_SansSerif-Bold.woff2",
    "00b26ac825e2095056396e0553b8ac26d3f8ad158c3826e28b4c45b385c4714a": "fonts/KaTeX_SansSerif-Italic.woff2",
    "68e8c73ef42afd3ccec58bf0fba302cce448938e7fc020a5e31f8a952eee1342": "fonts/KaTeX_SansSerif-Regular.woff2",
    "036d4e95149b69ff9bcc0cd55771efeb25ffa3947293e69acd78d5ac328c684b": "fonts/KaTeX_Script-Regular.woff2",
    "6b47c40166b6dbe21a5dfca7718413f2147fd2399be1ba605d8ad39cedf25dfe": "fonts/KaTeX_Size1-Regular.woff2",
    "d04c54219f9eaec6d4d4fd42dfb28785975a4794d6b2fc71e566b9cd6db842dd": "fonts/KaTeX_Size2-Regular.woff2",
    "73d591271b1604960cb10bb90fee021670af7297017e0e98480b332d11f51995": "fonts/KaTeX_Size3-Regular.woff2",
    "a4af7d414440a1c1790825cfb700cf9cf43b0f2c4b04f0ebc523011ad9853ec0": "fonts/KaTeX_Size4-Regular.woff2",
    "71d517d67827787cfabdf186914cc3358eda539e37931941f2b2fd4a21f68c0b": "fonts/KaTeX_Typewriter-Regular.woff2",
    "505d5f829022bb7b4f24dfee0aa1141cd7bba67afe411d1240335f820960b5c3": "katex.min.css",
    "dc84b296ec3e884de093158f760fd9d45b6c7abe58b5381557f4e138f46a58ae": "katex.min.js",
}
CHANGED = "compare with the released KaTeX and look through it for private names"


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


def released(folder):
    """The files of `folder` that are not KaTeX's as pinned in KATEX."""
    want = {name: digest for digest, name in KATEX.items()}
    there = {f.relative_to(folder).as_posix(): f for f in folder.rglob("*") if f.is_file()}
    faults = [f"{folder / name} is missing" for name in sorted(want.keys() - there.keys())]
    for name, f in sorted(there.items()):
        if hashlib.sha256(f.read_bytes()).hexdigest() != want.get(name):
            faults.append(f"{f} is not the file pinned here: {CHANGED}")
    return faults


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
    for folder in (docs, book):
        faults += released(folder / "formulas" / "katex")
    library = book / "formulas" / "katex" / "katex.min.js"
    engine = shutil.which("node") or (JSC if os.access(JSC, os.X_OK) else None)
    if library.is_file() and engine:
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
    with tempfile.TemporaryDirectory() as d:
        real = Path(__file__).resolve().parent.parent / "docs" / "formulas" / "katex"
        copy = Path(d) / "katex"
        shutil.copytree(real, copy)
        assert not released(copy), released(copy)
        with open(copy / "katex.min.js", "ab") as f:
            f.write(b" ")
        (copy / "new.js").write_text("x", "utf-8")
        (copy / "LICENSE.txt").unlink()
        said = released(copy)
        assert len(said) == 3 and sum(CHANGED in s for s in said) == 2, said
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
