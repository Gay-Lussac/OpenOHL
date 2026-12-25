#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""The manual as the applications ship it: the book's sources without the
parts for developers.

Standard library only; run from the repository root:

    python3 -I tools/shipped_book.py OUT [--png]
        writes OUT/book.toml, OUT/docs and what builds them (theme/,
        tools/mdbook_formulas.py): the book's sources as shipped,
        then `mdbook build OUT -d <book>` builds the shipped book
    python3 -I tools/shipped_book.py --check
        the same into a temporary folder, then checks that every relative
        link and image of the shipped pages resolves inside it (the full
        check runs this)

Decided 2026-12-09 (the applications' size): the shipped manual leaves out
the summary's parts **Design** and **Development** (the design goals, the
architecture, the roadmap, the architecture decision records, the decision
log and the developers' pages) — they stay in the repository and in the
book built from it. A link of a shipped page into a page left out, or to a
file outside docs/ (e.g. the repository's ROADMAP.md), goes to that page in
the public repository instead (where it lives); the introduction says so.
A file beside the pages (an image, a schema) is left out only when no
shipped page names it and a page left out does, or when it lies in a
folder of pages left out (development/, adr/) and no shipped page names it.

With --png every PNG of the copy is recompressed losslessly (the same
pixels, smaller file): with oxipng where installed, else with this
script's own recompression (the image data deflated again at the highest
level, kept only where smaller; 2026-12-09: 36.9 MB of PNGs to 25.0 MB in
half a minute, the same pixels). The repository's images are never
changed.
"""

import concurrent.futures
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

DOCS = "docs"
REPO = "https://github.com/Gay-Lussac/OpenOHL/blob/main/"
LEFT_OUT_PARTS = ("Design", "Development")
PART = re.compile(r"^#\s+(.*?)\s*$")
ENTRY = re.compile(r"\]\(([^)#\s]+)(?:#[^)]*)?\)")
# A Markdown link or image, or an HTML href / src (the target in group 2).
TARGET = re.compile(
    r"(\]\()([^)\s]+)((?:\s+\"[^\"]*\")?\))|((?:href|src)=\")([^\"]+)(\")")


def is_relative(target):
    return not (re.match(r"^[a-z][a-z0-9+.-]*:", target) or target.startswith(("/", "#")))


def summary_split(root):
    """The summary's lines without the parts left out, and the pages it
    then names."""
    kept, pages, skipping = [], set(), False
    with open(os.path.join(root, DOCS, "SUMMARY.md"), encoding="utf-8") as f:
        for n, line in enumerate(f):
            m = PART.match(line)
            if m and n > 0:
                skipping = m.group(1).startswith(LEFT_OUT_PARTS)
            if skipping:
                continue
            kept.append(line)
            for e in ENTRY.finditer(line):
                pages.add(os.path.normpath(e.group(1)))
    while kept and not kept[-1].strip():
        kept.pop()
    return kept, pages


def all_files(root):
    base = os.path.join(root, DOCS)
    for d, dirs, files in os.walk(base):
        dirs.sort()
        for f in sorted(files):
            yield os.path.relpath(os.path.join(d, f), base)


def targets(text):
    """Every relative target named in a page's text (code spans and
    fenced blocks included: a file only named there is still kept)."""
    for m in TARGET.finditer(text):
        t = m.group(2) or m.group(5)
        if is_relative(t):
            yield t.partition("#")[0]


def resolve(page, target):
    """`target` of page `page` (both relative to docs/), normalised."""
    return os.path.normpath(os.path.join(os.path.dirname(page), target))


def rewrite(page, text, left_out):
    """Links of `page` into a page left out, or out of docs/, to the public
    repository; code spans and fenced blocks unchanged."""
    out, fence = [], False

    def fix(m):
        pre, t, post = (m.group(1), m.group(2), m.group(3)) if m.group(1) else (
            m.group(4), m.group(5), m.group(6))
        if not is_relative(t):
            return m.group(0)
        file_part, hash_, anchor = t.partition("#")
        if not file_part:
            return m.group(0)
        dest = resolve(page, file_part)
        if dest.startswith(".."):
            url = REPO + os.path.normpath(os.path.join(DOCS, dest)).replace(os.sep, "/")
        elif dest in left_out:
            url = REPO + DOCS + "/" + dest.replace(os.sep, "/")
        else:
            return m.group(0)
        return pre + url + hash_ + anchor + post

    for line in text.splitlines(keepends=True):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
            out.append(line)
            continue
        if fence:
            out.append(line)
            continue
        parts = re.split(r"(`[^`]*`)", line)
        out.append("".join(p if p.startswith("`") else TARGET.sub(fix, p) for p in parts))
    return "".join(out)


def stage(root, out):
    """Writes the shipped sources into `out`; returns (pages kept, pages
    left out, files left out)."""
    kept_summary, kept = summary_split(root)
    files = list(all_files(root))
    pages = [f for f in files if f.endswith(".md") and f != "SUMMARY.md"]
    left_out = {p for p in pages if p not in kept}
    left_dirs = {p.split(os.sep)[0] + os.sep for p in left_out if os.sep in p}
    left_dirs = {d for d in left_dirs if not any(k.startswith(d) for k in kept)}
    named_kept, named_left = set(), set()
    for p in pages:
        with open(os.path.join(root, DOCS, p), encoding="utf-8") as f:
            names = {resolve(p, t) for t in targets(f.read())}
        (named_left if p in left_out else named_kept).update(names)
    dropped = set()
    for f in files:
        if f.endswith(".md"):
            continue
        if f in named_kept:
            continue
        if f in named_left or any(f.startswith(d) for d in left_dirs):
            dropped.add(f)
    docs = os.path.join(out, DOCS)
    for f in files:
        if f in left_out or f in dropped:
            continue
        src, dst = os.path.join(root, DOCS, f), os.path.join(docs, f)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        if f == "SUMMARY.md":
            with open(dst, "w", encoding="utf-8") as w:
                w.write("".join(kept_summary))
        elif f.endswith(".md"):
            with open(src, encoding="utf-8") as r:
                text = r.read()
            with open(dst, "w", encoding="utf-8") as w:
                w.write(rewrite(f, text, left_out))
        else:
            shutil.copy2(src, dst)
    # What mdBook builds it with: its settings, the head of every page and
    # the program that hands the formulas through.
    for f in ("book.toml", "theme/head.hbs", "tools/mdbook_formulas.py"):
        dst = os.path.join(out, f)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(os.path.join(root, f), dst)
    return kept, left_out, dropped


# --- lossless PNG recompression ---------------------------------------------

def png_recompress(path):
    """The image data deflated again at the highest level (the same
    filtered rows, so the same pixels); written only where smaller."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return
    chunks, pos, idat = [], 8, []
    while pos + 8 <= len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if kind == b"IDAT":
            idat.append(body)
            if not any(k == b"IDAT" for k, _ in chunks):
                chunks.append((b"IDAT", None))
        else:
            chunks.append((kind, body))
    try:
        raw = zlib.decompress(b"".join(idat))
    except zlib.error:
        return
    best = None
    for strategy in (zlib.Z_DEFAULT_STRATEGY, zlib.Z_FILTERED):
        c = zlib.compressobj(9, zlib.DEFLATED, 15, 9, strategy)
        z = c.compress(raw) + c.flush()
        if best is None or len(z) < len(best):
            best = z
    out = bytearray(data[:8])
    for kind, body in chunks:
        if kind == b"IDAT":
            body = best
        out += struct.pack(">I", len(body)) + kind + body
        out += struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
    if len(out) < len(data):
        with open(path, "wb") as f:
            f.write(out)


def recompress_pngs(folder):
    pngs = [os.path.join(d, f) for d, _, fs in os.walk(folder) for f in fs
            if f.lower().endswith(".png")]
    before = sum(os.path.getsize(p) for p in pngs)
    tool = shutil.which("oxipng")

    def one(p):
        if tool:
            subprocess.run([tool, "-q", "-o", "2", p], check=True)
        else:
            png_recompress(p)

    # A few at a time (OPENOHL_PNG_JOBS, default 4): the machine stays
    # usable while it packages.
    jobs = max(1, int(os.environ.get("OPENOHL_PNG_JOBS", "4")))
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        list(pool.map(one, pngs))
    after = sum(os.path.getsize(p) for p in pngs)
    how = os.path.basename(tool) if tool else "deflate level 9"
    print(f"PNGs: {len(pngs)}, {before / 1e6:.1f} MB -> {after / 1e6:.1f} MB ({how})")


# --- the check ---------------------------------------------------------------

def check(root):
    faults = []
    with tempfile.TemporaryDirectory() as out:
        kept, left_out, dropped = stage(root, out)
        docs = os.path.join(out, DOCS)
        for p in sorted(kept):
            path = os.path.join(docs, p)
            if not os.path.exists(path):
                faults.append(f"{p}: in the shipped summary, not in the copy")
                continue
            with open(path, encoding="utf-8") as f:
                text = f.read()
            text = re.sub(r"```.*?```", "", text, flags=re.S)
            text = re.sub(r"`[^`]*`", "", text)
            for t in targets(text):
                if not t:
                    continue
                dest = resolve(p, t)
                if dest.startswith("..") or not os.path.exists(os.path.join(docs, dest)):
                    faults.append(f"docs/{p}: {t} is not in the shipped book")
        for f in left_out:
            if not (f.startswith(("development" + os.sep, "adr" + os.sep))
                    or os.sep not in f):
                faults.append(f"docs/{f}: left out of the shipped book (not in a "
                              f"part it leaves out)")
    for line in faults:
        print(line)
    print(f"shipped book: {len(kept)} pages, {len(left_out)} left out, "
          f"{len(dropped)} files left out, {len(faults)} faults")
    return 1 if faults else 0


def main(argv):
    root = os.getcwd()
    if argv[1:] == ["--check"]:
        return check(root)
    args = [a for a in argv[1:] if a != "--png"]
    if len(args) != 1:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    out = args[0]
    if os.path.exists(os.path.join(out, DOCS)):
        shutil.rmtree(os.path.join(out, DOCS))
    os.makedirs(out, exist_ok=True)
    kept, left_out, dropped = stage(root, out)
    print(f"shipped book: {len(kept)} pages, {len(left_out)} pages and "
          f"{len(dropped)} files left out")
    if "--png" in argv:
        recompress_pngs(os.path.join(out, DOCS))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
