#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""Fails when the programs could go online in a place that
docs/development/internet-access.md does not list (2026-12-25).

    python3 -I tools/check_internet.py [TREE]
    python3 -I tools/check_internet.py --test

Reads the files git knows (nothing is built or fetched):
1. Cargo.lock and the manifests: which crate uses a library for the
   network, directly or through another library;
2. the Rust sources: which crate opens a connection with the standard
   library or starts a program that downloads;
3. every page, style, script, picture and source that writes one: what it
   would load from the internet when it is opened. A link to click is not
   meant.
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

PAGE = "docs/development/internet-access.md"

# Libraries that open connections (or whose only use is to).
NETWORK = set(
    """actix-web async-io async-net async-std async-tungstenite attohttpc axum
    curl curl-sys ehttp fastwebsockets ftp git2 gix h2 h3 hickory-client
    hickory-resolver http-client hyper hyper-util isahc lettre libp2p
    libssh2-sys minreq mysql native-tls object_store openssl openssl-sys
    paho-mqtt poem postgres quinn redis reqwest rocket rumqttc russh rustls
    rusoto_core self_update sentry smol sqlx ssh2 suppaftp surf tiny_http
    tokio tokio-native-tls tokio-postgres tokio-rustls tokio-tungstenite
    tonic trust-dns-resolver tungstenite ureq walkers warp
    wasmtime-wasi-http websocket zbus""".split()
)
# What those libraries are made of: they may use each other.
INSIDE = NETWORK | {"quinn-proto", "quinn-udp", "tokio-postgres-rustls", "tokio-util"}
# These use a library's part for programs, not for the network.
LOCAL = {("async-process", "async-io"), ("async-signal", "async-io")}

SOCKETS = re.compile(
    r"\b(TcpStream|TcpListener|UdpSocket|ToSocketAddrs)\b|\b(std|tokio)::net::"
    r"|Command::new\(\s*\"(curl|wget|ftp|ssh|scp|nc)\""
)
SOCKET_WORDS = ["Tcp", "Udp", "ToSocketAddrs", "net::", "Command"]
PYTHON = re.compile(r"^\s*(?:import|from)\s+(urllib|requests|socket|http|ftplib|aiohttp|httpx)\b", re.M)

FAR = r"(?:https?:)?//(?!127\.0\.0\.1|localhost)[\w{$]"
LOADS = [
    (re.compile(p, re.I | re.M), what)
    for p, what in [
        (r"<script[^>]{0,300}?\bsrc\s*=\s*\\?[\"']?" + FAR, "a script"),
        (r"<link[^>]{0,300}?\bhref\s*=\s*\\?[\"']?" + FAR, "a style or font"),
        (
            r"<(?:img|iframe|image|use|video|audio|source|embed|object|feImage)\b[^>]{0,400}?"
            r"\b(?:src|href|data|srcset)\s*=\s*\\?[\"']?" + FAR,
            "a picture or frame",
        ),
        (r"\burl\(\s*\\?[\"']?" + FAR, "a style's font or picture"),
        (r"@import\s+(?:url\()?\\?[\"']" + FAR, "a style"),
        (r"\bimport\b[^;\n]{0,200}?[\"']" + FAR, "a script"),
        (r"\"(?:imports|three)\"\s*:\s*[{\s]*(?:\"[^\"]*\"\s*:\s*)?\"" + FAR, "a script"),
        (r"\b(?:fetch|importScripts|EventSource|WebSocket)\(\s*[\"'`](?:https?|wss?)://[\w.-]+\.", "data"),
        (r"\.src\s*=\s*[\"'`]" + FAR + r"|\bnew\s+(?:Shared)?Worker\(\s*[\"'`]" + FAR, "a script or picture"),
        (r"!\[[^\]\n]*\]\(\s*<?" + FAR, "a picture"),
        (r"\b(?:cdnjs\.|cdn\.|unpkg\.com|fonts\.googleapis|fonts\.gstatic)", "a public server's file"),
        (r"^\s*mathjax-support\s*=\s*true", "the formulas' script"),
    ]
]
# Without one of these there is nothing to look for.
NEAR = ["http:", "https:", "ws:", "wss:", '"//', "'//", "(//", "=//", "cdn", "unpkg", "fonts.g", "mathjax"]
ENDINGS = {".rs", ".js", ".mjs", ".html", ".htm", ".css", ".svg", ".md", ".py", ".toml", ".hbs"}


def rows(text, heading):
    """The first two cells of the rows of the table under `heading`."""
    part = text.split(f"\n## {heading}\n", 1)
    if len(part) < 2:
        sys.exit(f"{PAGE}: no section \"{heading}\"")
    out = []
    for line in part[1].split("\n## ")[0].splitlines():
        cells = [c.strip().strip("`") for c in line.strip().strip("|").split("|")]
        if line.startswith("|") and len(cells) > 1 and not set(cells[0]) <= {"-"}:
            out.append((cells[0], cells[1]))
    return out[1:]


def libraries(lock, own):
    """(crate, network library) for each crate of Cargo.lock using one that
    is not a network library itself; `own`: the tree's crates."""
    out = set()
    for p in tomllib.loads(lock).get("package", []):
        for d in p.get("dependencies", []):
            pair = (p["name"], d.split(" ")[0])
            if pair[1] in NETWORK and pair not in LOCAL and (pair[0] in own or pair[0] not in INSIDE):
                out.add(pair)
    return out


def loads(name, text):
    """What file `name` would load from the internet: (line, what)."""
    out = []
    text = text.replace("https://www.gnu.org/licenses/", "")
    small = text.lower()
    if not any(n in small for n in NEAR):
        return out
    for pattern, what in LOADS:
        if what.startswith("the formulas") != name.endswith("book.toml"):
            continue
        for m in pattern.finditer(text):
            out.append((text.count("\n", 0, m.start()) + 1, what))
    return sorted(set(out))


def check(tree):
    files = subprocess.run(
        ["git", "-C", str(tree), "ls-files", "-z", "-c", "-o", "--exclude-standard"],
        check=True,
        capture_output=True,
    ).stdout.decode().split("\0")
    files = [f for f in files if f and (tree / f).is_file()]
    page = (tree / PAGE).read_text("utf-8")
    wrong = []

    crates = {}  # folder → name
    for f in files:
        if f.endswith("Cargo.toml"):
            name = tomllib.loads((tree / f).read_text("utf-8")).get("package", {}).get("name")
            if name:
                crates[f[: -len("Cargo.toml")]] = name

    listed = set(rows(page, "Libraries that can go online"))
    used = set()
    for f in files:
        if Path(f).name == "Cargo.lock":
            used |= {(c, l) for c, l in libraries((tree / f).read_text("utf-8"), set(crates.values()))}
    for c, l in sorted(used - listed):
        wrong.append(f"crate {c} uses {l}, a library for the network")
    for c, l in sorted(listed - used):
        wrong.append(f"{PAGE} lists {c} with {l}, which it does not use (any more)")

    said = page.split("standard library:", 1)[-1].split("(the last two", 1)[0]
    sockets = set(re.findall(r"`([\w-]+)`", said))
    known = {f for f, _ in rows(page, "Pages that load something from the internet")}
    met = set()
    for f in files:
        if Path(f).suffix not in ENDINGS or f == "tools/check_internet.py":
            continue
        text = (tree / f).read_text("utf-8", "replace")
        if f.endswith(".rs"):
            home = max((d for d in crates if f.startswith(d)), key=len, default="")
            m = any(n in text for n in SOCKET_WORDS) and SOCKETS.search(text)
            if m and crates.get(home) not in sockets:
                wrong.append(f"{f}: {m[0]} (crate {crates.get(home)} is not listed)")
        if f.endswith(".py"):
            m = PYTHON.search(text)
            if m:
                wrong.append(f"{f}: uses {m[1]}")
        # (A word about a public server in a text is not a page loading it.)
        found = loads(f, text)
        if f.endswith(".md"):
            found = [x for x in found if x[1] != "a public server's file"]
        if f in known:
            met |= {f} if found else set()
            continue
        # Tests hold pages that must not work.
        if re.search(r"(^|/)tests?(/|\.rs$)|_tests\.rs$", f):
            continue
        if f.endswith(".rs"):
            cut = text.find("\n#[cfg(test)]\nmod ")
            found = [x for x in found if cut < 0 or x[0] <= text.count("\n", 0, cut)]
        wrong += [f"{f}:{line}: loads {what} from the internet" for line, what in found]
    for f in sorted(known - met):
        wrong.append(f"{PAGE} lists {f}, which loads nothing from the internet (any more)")
    return wrong


def test():
    far = [
        ("a.html", '<script src="https://x.org/a.js"></script>'),
        ("a.html", '<link rel="stylesheet" href="//x.org/a.css">'),
        ("a.html", "<img alt='' src='http://x.org/a.png'>"),
        ("a.css", "@font-face { src: url(https://x.org/a.woff) }"),
        ("a.js", 'import * as T from "https://x.org/t.js";'),
        ("a.js", "fetch('https://x.org/a.json')"),
        ("a.js", 'const s = document.createElement("script"); s.src = "https://x.org/a.js";'),
        ("a.js", "new Worker('https://x.org/a.js')"),
        ("a.rs", 'const P: &str = "<script src=\\"https://x.org/a.js\\"></script>";'),
        ("a.md", "![a](https://x.org/a.png)"),
        ("a.svg", '<image href="https://x.org/a.png"/>'),
        ("book.toml", "[output.html]\nmathjax-support = true"),
    ]
    near = [
        ("a.html", '<a href="https://x.org">x</a> <script src="a.js"></script> <img src="a.png">'),
        ("a.svg", '<svg xmlns="http://www.w3.org/2000/svg"><use href="#a"/></svg>'),
        ("a.md", "[a](https://x.org) ![a](images/a.png)"),
        ("a.js", "new WebSocket(`wss://${location.host}/ws`); fetch(url)"),
        ("a.js", 'a.href = "https://x.org"; picture.src = "a.png"; // see https://x.org'),
    ]
    for name, text in far:
        assert loads(name, text), (name, text)
    for name, text in near:
        assert not loads(name, text), (name, text, loads(name, text))
    lock = (
        '[[package]]\nname = "mine"\nversion = "1"\ndependencies = ["ureq 3.0.0", "serde"]\n'
        '[[package]]\nname = "plot"\nversion = "1"\ndependencies = ["reqwest"]\n'
        '[[package]]\nname = "reqwest"\nversion = "1"\ndependencies = ["hyper"]\n'
    )
    assert libraries(lock, {"mine"}) == {("mine", "ureq"), ("plot", "reqwest")}
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    tree = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)
    wrong = check(tree)
    for w in wrong:
        print(w)
    if wrong:
        print(f"See {PAGE}: the programs go online only where it says.")
        sys.exit(1)
    print("ok")


if __name__ == "__main__":
    main()
