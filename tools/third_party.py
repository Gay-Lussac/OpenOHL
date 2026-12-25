#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Writes the notices of the software of others that the packages hold.

    python3 -I tools/third_party.py OUT --target TRIPLE [--target ...]
        [--python] [--book BOOK]
    python3 -I tools/third_party.py --test

OUT: the file, THIRD-PARTY-NOTICES.txt in the packages beside LICENSE.
--target: the systems the programs are built for; --python: OHL-Design with
its Python console; --book: the built manual shipped with them, whose
script, style and fonts are listed too. The data of others in the libraries to
start with (DATA) are listed always. Standard library only, and no
download: cargo is asked offline, the texts come from the libraries' sources
as cargo keeps them (after a build, or `cargo fetch --locked`) and from the
Rust toolchain's own list of its standard library.

Listed: every library linked into the programs PROGRAMS and the plugins
PLUGINS (cargo tree as they are built: what they use, and what builds it,
since some of that writes code into them; not what only tests them), with
its version, its licence as it names it, its copyright lines and its
licence texts, each text once. A library that brings no text is said so
there, and printed. Nothing is filled in for it: the licence it names is
given in its standard words, marked as such, where the toolchain or another
library brings them.
"""

import argparse
import hashlib
import html
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ["ohl-app", "ohl-structure-app", "ohl-foundation-app", "ohl-cli"]
PLUGINS = ["plugins/codes/asce10", "plugins/codes/sia263"]
TEXT = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)", re.I)
NO_TEXT = {".rs", ".py", ".js", ".json", ".toml", ".html", ".sh", ".c", ".h", ".yml", ".yaml", ".hpp", ".lock"}
COPYRIGHT = re.compile(r"^[\s/*#>-]*((?:portions\s+)?(?:copyright\b|\(c\)\s|©).*?)[\s*/]*$", re.I)
WIDTH = 78


def run(*command, cwd=ROOT):
    r = subprocess.run(command, cwd=cwd, capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        sys.exit(f"{' '.join(command)}\n{r.stderr.strip()[-1500:]}")
    return r.stdout


class Part:
    """One library, font or script in the packages."""

    def __init__(self, name, version, licence, where="", authors=(), used="the programs"):
        self.name, self.version, self.licence, self.where = name, version, licence, where
        self.authors, self.used = list(authors), {used}
        self.copyright, self.texts, self.note = [], [], ""

    def add(self, file, text):
        """A text it brings: its copyright lines apart from the words others
        share."""
        lines, body = split(text)
        self.copyright += [c for c in lines if c not in self.copyright]
        if body:
            self.texts.append((file, body))


def split(text):
    """The copyright lines of a licence text and the rest of it. A text that
    names its own (the Apache licence's `[yyyy]`, a list of parts) and a
    long one stay whole."""
    text = "\n".join(line.rstrip() for line in text.replace("\r\n", "\n").replace("\f", "\n").split("\n")).strip("\n")
    lines = [m[1].strip() for line in text.split("\n") if (m := COPYRIGHT.match(line)) and names(m[1])]
    if len(text) > 4000:
        return lines, text
    rest = [line for line in text.split("\n") if not ((m := COPYRIGHT.match(line)) and m[1].strip() in lines)]
    return lines, re.sub(r"\n{3,}", "\n\n", "\n".join(rest)).strip("\n")


def names(line):
    """Whether a line that begins like a copyright line names somebody: not
    a clause "(c)" of a licence, nor the blank a licence shows as example."""
    if re.search(r"yyyy|<|\{|\[year", line) and "@" not in line:
        return False
    return bool(re.search(r"\d{4}", line) if line.lower().startswith("(c)") else re.search(r"\d{4}|\(c\)|©", line, re.I))


def same(text):
    """What two copies of one text have in common: its words."""
    return hashlib.sha256(" ".join(text.lower().split()).encode()).hexdigest()


def linked(folder, args, targets, used, parts):
    """Adds the libraries `cargo tree` names for `args` to `parts`. Asked for
    these systems and this one (which builds) alone: a computer keeps the
    sources of no others."""
    host = re.search(r"host: (\S+)", run("rustc", "-vV"))[1]
    filters = [x for t in dict.fromkeys([*targets, host]) for x in ("--filter-platform", t)]
    meta = json.loads(run("cargo", "metadata", "--offline", "--locked", "--format-version", "1", *filters, cwd=folder))
    known = {(p["name"], p["version"]): p for p in meta["packages"]}
    for a in args:
        out = run("cargo", "tree", "--offline", "--locked", "-e", "normal,build", "--prefix", "none",
                  "--no-dedupe", "-f", "{p}", *a, cwd=folder)
        for line in set(out.splitlines()):
            words = line.split()
            if len(words) < 2:
                continue
            p = known[(words[0], words[1].lstrip("v"))]
            if p["source"] is None:
                continue
            key = (p["name"], p["version"])
            if key in parts:
                parts[key].used.add(used)
                continue
            part = parts[key] = Part(p["name"], p["version"], p["license"] or f"see {p['license_file']}",
                                     p["repository"] or p["homepage"] or "", p["authors"], used)
            base = Path(p["manifest_path"]).parent
            for f in texts_of(base, p["license_file"]):
                part.add(f.relative_to(base).as_posix(), f.read_text("utf-8", "replace"))
            for f in sorted([*base.rglob("*.ttf"), *base.rglob("*.otf")]):
                if c := font_copyright(f.read_bytes()):
                    part.copyright.append(f"{f.name}: {c}")


def texts_of(base, named):
    """The licence texts in a library's sources, those of what it holds of
    others too (beside a font, the text of its name)."""
    out = set()
    for d, dirs, files in os.walk(base):
        dirs[:] = sorted(x for x in dirs if x not in {".git", "target", "node_modules"})
        inside = re.match(r"licen[cs]es?$", Path(d).name, re.I)
        for f in files:
            path = Path(d) / f
            font = path.suffix.lower() == ".txt" and {path.stem + ".ttf", path.stem + ".otf"} & set(files)
            if (font or TEXT.match(f) or TEXT.search(path.stem) and path.suffix.lower() in {".txt", ".md", ""} or inside) and (
                path.suffix.lower() not in NO_TEXT and path.stat().st_size < 1 << 20
            ):
                out.add(path)
    if named and (base / named).is_file():
        out.add(base / named)
    return sorted(out)


def font_copyright(data):
    """The copyright line a font (TrueType, OpenType) carries, "" for none."""
    for k in range(int.from_bytes(data[4:6])):
        entry = data[12 + 16 * k : 28 + 16 * k]
        if entry[:4] != b"name":
            continue
        at = int.from_bytes(entry[8:12])
        words = at + int.from_bytes(data[at + 4 : at + 6])
        for r in range(int.from_bytes(data[at + 2 : at + 4])):
            platform, _, _, kind, length, offset = (
                int.from_bytes(data[at + 6 + 12 * r + i : at + 8 + 12 * r + i]) for i in range(0, 12, 2))
            if kind == 0:
                text = data[words + offset : words + offset + length]
                return " ".join(text.decode("mac_roman" if platform == 1 else "utf-16-be", "replace").split())
    return ""


def standard_library(parts):
    """Rust's own standard library, by the list its toolchain brings."""
    listed = toolchain() / "COPYRIGHT-library.html"
    if not listed.is_file():
        sys.exit(f"{listed} is missing: the Rust toolchain's list of what its standard library holds")
    tree, _, libraries = listed.read_text("utf-8").partition('id="out-of-tree-dependencies"')

    def words(markup):
        return html.unescape(re.sub(r"<[^>]+>", "", markup)).strip()

    def after(what, markup):
        return [words(m) for m in re.findall(rf"<b>{what}:</b>(.*?)</p>", markup, re.S)]

    version = run("rustc", "--version").split()[1]
    std = parts[("Rust standard library", version)] = Part(
        "Rust standard library", version, " AND ".join(dict.fromkeys(f"({x})" for x in after("License", tree))),
        "https://github.com/rust-lang/rust")
    std.copyright = list(dict.fromkeys("Copyright " + c for c in after("Copyright", tree)))
    count = 0
    for block in libraries.split("<h3>")[1:]:
        title, _, rest = block.partition("</h3>")
        m = re.search(r"([\w-]+?)-(\d+\.\d[\w.+-]*)", title)
        if not m:
            sys.exit(f"{listed}: a library whose name does not read: {title}")
        count += 1
        if m.groups() in parts:
            parts[m.groups()].used.add("Rust's standard library")
            continue
        part = parts[m.groups()] = Part(*m.groups(), (after("License", rest) or [""])[0],
                                        (after("URL", rest) or [""])[0], after("Authors", rest),
                                        "Rust's standard library")
        for file, text in re.findall(r"<summary><code>(.*?)</code></summary>\s*<pre>(.*?)</pre>", rest, re.S):
            part.add(words(file), html.unescape(text))
    if not count or not std.copyright:
        sys.exit(f"{listed} does not read as this tool knows it")


def toolchain():
    return Path(run("rustc", "--print", "sysroot").strip()) / "share" / "doc" / "rust"


# The scripts mdBook brings, and what the head of each names.
SCRIPTS = {"highlight": "BSD-3-Clause", "elasticlunr": "MIT", "mark": "MIT", "clipboard": "MIT"}
# mdBook's own, with the index it writes of our text.
MDBOOK = {"book", "searcher", "searchindex", "toc"}


def manual(book, parts):
    """What the built manual holds of others."""
    version = run("mdbook", "--version").split()[-1].lstrip("v")
    here = "the manual"
    m = parts[("mdBook", version)] = Part("mdBook (the pages' frame, style and scripts)", version, "MPL-2.0",
                                          "https://github.com/rust-lang/mdBook", used=here)
    m.add("LICENSE-MPL-2.0", (ROOT / "LICENSE-MPL-2.0").read_text("utf-8"))
    unknown = []
    for f in sorted(book.glob("*.js")):
        name = re.split(r"[-.]", f.name)[0]
        if name in MDBOOK:
            continue
        text = f.read_text("utf-8")
        head = re.match(r"\s*/\*[!*]*(.*?)\*/", text, re.S)
        if name not in SCRIPTS or not head:
            unknown.append(f.name)
            continue
        lines = [x.strip(" *\t") for x in head[1].splitlines() if x.strip(" *\t")]
        v = re.search(r"\b\d+\.\d+\.\d+\b", head[1])
        part = parts[(name, "book")] = Part(f"{name}.js", v[0] if v else "", SCRIPTS[name],
                                            (re.search(r"https?://\S+", head[1]) or [""])[0], used=here)
        part.copyright = [x for x in lines if re.search(r"copyright|©", x, re.I)]
        part.note = "the head of its file: " + "; ".join(lines)
    icons = re.search(r"Font Awesome Free ([\d.]+) by .*?(?=-->|\*/)", (book / "index.html").read_text("utf-8"), re.S)
    if icons:
        part = parts[("Font Awesome", "book")] = Part("Font Awesome Free (icons)", icons[1], "CC-BY-4.0",
                                                      "https://fontawesome.com", used=here)
        part.note = "as its files say: " + " ".join(icons[0].split())
    for f in sorted((book / "fonts").glob("*LICENSE*")):
        name = f.name.split("-LICENSE")[0].replace("-", " ").title()
        text = f.read_text("utf-8")
        licence = "OFL-1.1" if "SIL OPEN FONT LICENSE" in text.upper() else "Apache-2.0" if "Apache License" in text else ""
        part = parts[(name, "book")] = Part(f"{name} (font)", "", licence, used=here)
        part.add(f.name, text)
    named = {n.replace(" ", "") for n, v in parts if v == "book"}
    for f in sorted((book / "fonts").glob("*.woff2")):
        if not any(f.name.replace("-", "").startswith(n.lower()) for n in named):
            unknown.append(f"fonts/{f.name}")
    katex = book / "formulas" / "katex"
    v = re.search(r'version:"([\d.]+)"', (katex / "katex.min.js").read_text("utf-8"))
    part = parts[("KaTeX", v[1])] = Part("KaTeX, with its fonts", v[1], "MIT", "https://katex.org", used=here)
    part.add("LICENSE.txt", (katex / "LICENSE.txt").read_text("utf-8"))
    if unknown:
        sys.exit("in the manual, but not known to tools/third_party.py: " + ", ".join(unknown))


# The words that show which licence a text is, for those the toolchain has no
# copy of.
TITLE = {"BSL-1.0": "boost software license", "Zlib": "this software is provided 'as-is'", "Unlicense": "this is free and unencumbered",
         "BSD-3-Clause": "neither the name", "CC0-1.0": "cc0 1.0 universal"}


def standard(expression, parts):
    """The standard words of the licences `expression` names: (id, text)."""
    out = []
    folder = toolchain() / "licenses"
    for name in dict.fromkeys(re.findall(r"[A-Za-z0-9][\w.-]*", expression)):
        if name in {"OR", "AND", "WITH"}:
            continue
        if (folder / f"{name}.txt").is_file():
            out.append((name, (folder / f"{name}.txt").read_text("utf-8")))
        elif name == "MPL-2.0":
            out.append((name, (ROOT / "LICENSE-MPL-2.0").read_text("utf-8")))
        elif name == "LLVM-exception" or name not in TITLE:
            continue
        else:
            for p in parts:
                if re.sub(r"[()]", "", p.licence) != name:
                    continue
                t = next((t for _, t in p.texts if TITLE[name] in " ".join(t.lower().split())), None)
                if t:
                    out.append((name, t))
                    break
    return out


def written(parts):
    """The file, and the libraries that bring no text."""
    parts = sorted(parts.values(), key=lambda p: (p.name.lower(), p.version))
    numbers, texts, bare, unnamed = {}, [], [], []

    def number(text, of):
        k = same(text)
        if k not in numbers:
            numbers[k] = len(numbers) + 1
            texts.append((of, text))
        return numbers[k]

    body = []
    for p in parts:
        body += ["-" * WIDTH, f"{p.name} {p.version}".strip(), f"  Licence: {p.licence or 'not named'}"]
        if p.where:
            body.append(f"  {p.where}")
        body.append(f"  In: {', '.join(sorted(p.used))}")
        if p.note:
            body.append(f"  {p.note}")
        body += [f"  {c}" for c in p.copyright]
        if p.texts:
            listed = dict.fromkeys(f"{number(t, f'{p.name} {p.version}'.strip())} ({file})" for file, t in p.texts)
            body.append("  Texts: " + ", ".join(listed))
        else:
            words = [(n, number(t, f"standard words of {n}")) for n, t in standard(p.licence, parts)]
            if p.used != {"the manual"} and p.name != "Rust standard library":
                bare.append(p)
                if p.authors:
                    body.append(f"  Authors, as it names them: {', '.join(p.authors)}")
            body.append("  It brings no licence text of its own; the standard words of the licence it names: "
                        + (", ".join(f"{k} ({n})" for n, k in words) or "not here, see its address"))
            # (What a script of the manual says itself is in its note.)
            if not words and not p.note:
                unnamed.append(p)
        if not p.licence:
            unnamed.append(p)
    head = f"""NOTICES OF THE SOFTWARE OF OTHERS IN OPENOHL

OpenOHL itself is under the GNU Affero General Public License v3.0 or later:
see LICENSE. The programs, the plugins and the manual shipped with them hold
the {len(parts)} parts below, each under its own licence, which stays as it is.
A part may offer more than one licence ("OR"); all the texts it brings are
here. The texts stand once each, numbered, after the list; copyright lines
taken out of a short text stand with the part.

Written by tools/third_party.py from the sources of the parts.
"""
    out = [head] + body + ["-" * WIDTH, ""]
    for k, (of, text) in enumerate(texts, 1):
        out += ["=" * WIDTH, f"Text {k} (from {of})", "=" * WIDTH, "", text, ""]
    return "\n".join(out) + "\n", parts, len(texts), bare, unnamed


# Values of others in libraries/start, which every package holds.
STARTED = ROOT / "libraries" / "start"
DATA = [
    ("Blueprints (values in the libraries to start with)", "at ee03e45eaaa6, 2026-12-14", "MIT",
     "https://github.com/Blueprints-org/blueprints", ["Copyright © 2025 Blueprints"], "Blueprints-MIT.txt"),
    ("BOLTS (values in the libraries to start with)", "at 05a2acd1f777, 2022-11-02", "LGPL-2.1-or-later",
     "https://github.com/boltsparts/BOLTS_archive",
     ["Copyright © 2016 Bernd Hahnebach (angles, channels)", "Copyright © 2013 Johannes Reinhardt (bolts, nuts)"],
     "LGPL-2.1.txt"),
]


def data(parts):
    """The values of others in the libraries: not software, but passed on
    with the same notices."""
    files = {f: f.read_text("utf-8") for f in sorted(STARTED.rglob("*.ohl*"))}
    for name, version, licence, where, copyright, text in DATA:
        short = name.split(" (")[0]
        of = [f.relative_to(STARTED).as_posix() for f, t in files.items() if re.search(rf"\b{short}\b", t)]
        if not of:
            sys.exit(f"tools/third_party.py: no library in {STARTED} names {short}")
        part = parts[(name, version)] = Part(name, version, licence, where, used="the libraries to start with")
        part.copyright = list(copyright)
        part.note = "Changed for OpenOHL on 2026-12-25. In libraries/start: " + ", ".join(of)
        part.texts = [(text, (STARTED / "licences" / text).read_text("utf-8").strip("\n"))]


def gather(targets, python, book):
    parts = {}
    data(parts)
    programs = [["-p", p, "--target", t] + (["--no-default-features"] if p == "ohl-app" and not python else [])
                for p in PROGRAMS for t in targets]
    linked(ROOT, programs, targets, "the programs", parts)
    for d in PLUGINS:
        linked(ROOT / d, [["--target", "wasm32-wasip2"]], ["wasm32-wasip2"], f"the plugin {Path(d).name}", parts)
    standard_library(parts)
    if book:
        manual(book, parts)
    return parts


def test():
    mit = "MIT License\n\nCopyright (c) 2020 A. Person\n\nPermission is hereby granted"
    lines, body = split(mit)
    assert lines == ["Copyright (c) 2020 A. Person"] and "Person" not in body
    other = split(mit.replace("A. Person", "B").replace("\n", "\r\n"))
    assert other[0] == ["Copyright (c) 2020 B"] and same(other[1]) == same(body)
    keep = "The above copyright notice shall be included in all copies"
    assert split(keep) == ([], keep)
    clause = "(c) You must retain, in the Source form"
    assert split(clause) == ([], clause)
    whole = "Copyright [yyyy] [name]\n" + "x" * 5000
    assert split(whole) == ([], whole)
    a, b, c = Part("a", "1", "MIT", authors=["X"]), Part("b", "1", "MIT"), Part("c", "1", "Odd-1.0")
    a.add("LICENSE", mit)
    b.add("LICENSE", mit.replace("A. Person", "B"))
    text, parts, texts, bare, unnamed = written({1: a, 2: b, 3: c})
    assert (len(parts), texts, [p.name for p in bare], [p.name for p in unnamed]) == (3, 1, ["c"], ["c"]), text
    assert "A. Person" in text and text.count("Permission is hereby granted") == 1
    kept = {}
    data(kept)
    text, *_, bare, unnamed = written(kept)
    assert len(kept) == len(DATA) and not bare and not unnamed, text
    assert "© 2013 Johannes Reinhardt" in text and "Version 2.1, February 1999" in text
    assert "Copyright © 2025 Blueprints" in text and "metric-bolts.ohlb" in text
    with tempfile.TemporaryDirectory() as d:
        for f in ("LICENSE-MIT", "src/license.rs", "vendor/x/COPYING", "fonts/OFL.txt", "README.md", "licenses/a.txt",
                  "fonts/A.ttf", "fonts/A.txt", "fonts/b.txt"):
            (Path(d) / f).parent.mkdir(parents=True, exist_ok=True)
            (Path(d) / f).write_text("x", "utf-8")
        found = [f.relative_to(d).as_posix() for f in texts_of(Path(d), None)]
        assert found == ["LICENSE-MIT", "fonts/A.txt", "fonts/OFL.txt", "licenses/a.txt", "vendor/x/COPYING"], found
    word = "© A".encode("utf-16-be")
    record = b"".join(x.to_bytes(2) for x in (0, 1, 18, 3, 1, 0x409, 0, len(word), 0))
    font = b"\0\1\0\0\0\1" + bytes(6) + b"name" + bytes(4) + (28).to_bytes(4) + bytes(4) + record + word
    assert font_copyright(font) == "© A" and font_copyright(b"") == ""
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    a = argparse.ArgumentParser(description="The notices of the software of others in the packages.")
    a.add_argument("out", type=Path)
    a.add_argument("--target", action="append", required=True)
    a.add_argument("--python", action="store_true")
    a.add_argument("--book", type=Path)
    a = a.parse_args()
    text, parts, texts, bare, unnamed = written(gather(a.target, a.python, a.book))
    a.out.write_text(text, "utf-8", newline="\n")
    print(f"{a.out}: {len(parts)} parts, {texts} texts, {len(text.encode()) / 1e6:.1f} MB; "
          f"{len(bare)} bring no licence text of their own:")
    print("  " + ", ".join(f"{p.name} {p.version}" for p in bare))
    if unnamed:
        sys.exit("no licence, or none whose words are at hand: "
                 + ", ".join(f"{p.name} {p.version} ({p.licence})" for p in unnamed))


if __name__ == "__main__":
    main()
