# Where the programs go online

**Decision (2026-12-25):** "the help pages should be packed in the plugin
not from the internet... the app should have as little as possible
accesss to the internet". Built, in active development (not approved
yet).

A program computes, draws and shows its manual from what is on the
computer. This page lists every place where one goes online: who starts
it, and to where. `tools/check_internet.py` (part of `tools/check.sh`)
reads the tables marked *checked* and fails when the code does more than
they say.

## What goes online

| Program | When | To where |
|---|---|---|
| OHL-Design | the user joins a server or a country network, and while joined | the address of the invitation (QUIC, encrypted, the server known by its fingerprint) |
| OHL-Design, OHL-Server (the admin app) | the user signs in to a network with the organisation's account | the identity provider the network names: its sign-in page in the browser, whose answer comes back to this computer only (`127.0.0.1`), and the program itself for the provider's addresses and the token (again when joining anew) |
| OHL-Server (the admin app) | an admin joins a server, and while joined | the address of the invitation, as OHL-Design |
| OHL-Server | a map background is shown on its map | the map server whose address an admin entered; none is set at first |
| `ohl serve`, *Host this project* | a user starts a server | it waits for connections on the address and port given; its web page (when asked for) is served by itself and connects to it only |
| the server of a network | while it runs | its PostgreSQL database |
| the server of a network | a user signs in with the organisation's account | the identity provider an admin set: its keys, at most every 30 s |
| `ohl network …`, `ohl serve --database` | a user runs the command | the PostgreSQL database named |
| every program | the reader clicks a web or mail address in the manual or in a plugin's help page | that address, in the browser |

Nothing else but the file named
[at the end](#pages-that-load-something-from-the-internet): no search for
updates, no use statistics, no error reports, no fonts, maps or libraries
fetched. OHL-Structure and OHL-Foundations do not go online.

**Plugins.** A WebAssembly plugin has no network at all: one that asks for
it (`network = true`) is refused. A Python plugin, once allowed, and what
is typed in the Python console are not held back: they may do what the user
may, so allow only those you trust. What a plugin's help page shows comes from the
plugin's folder ([Help pages](plugins.md#help-pages)).

**Building** the programs downloads the Rust libraries (`cargo`), and the
workflows on GitHub what they build with. `tools/check.sh` downloads
nothing.

## Libraries that can go online

Checked: a library for the network used by a crate that is not here, or
one that comes in through another library, fails the check.

| Crate | Library | Used for |
|---|---|---|
| `ohl-server` | `quinn` | the connection between the applications and a server |
| `ohl-server` | `rustls` | its encryption |
| `ohl-server` | `tokio` | the server's connections |
| `ohl-server` | `tokio-rustls` | the web page's encryption |
| `ohl-server` | `tokio-tungstenite` | the web page's connection |
| `ohl-server` | `ureq` | the identity provider |
| `ohl-server` | `postgres` | tests only |
| `ohl-server-app` | `ureq` | the map background an admin sets |
| `ohl-store-pg` | `postgres` | a network's database |
| `ohl-store-pg` | `rustls` | its encryption |
| `wasmtime-wasi` | `tokio` | the plugins' clock and waits; the plugins get no network |
| `wasm-bindgen-futures` | `tokio` | not built into the programs |
| `accesskit_unix` | `zbus` | screen readers on Linux, on this computer |
| `atspi-common` | `zbus` | the same |
| `atspi-proxies` | `zbus` | the same |

Also checked: only these crates open a connection themselves with the
standard library: `ohl-server`, `ohl-server-app`, `ohl-store-pg`,
`ohl-app` and `ohl-cli` (the last two: addresses for the server they start
or join).

## Pages that load something from the internet

Checked: no page the programs ship or write loads a script, a style, a
font or a picture from the internet, but this one:

| File | What | State |
|---|---|---|
| `README.md` | the badges at its top | a text file; it is a page only on the repository's site |

The manual sets its formulas with the copy of KaTeX shipped with it
(`docs/formulas`, since 2026-12-25), and the head of each of its pages
(`theme/head.hbs`) forbids the browser anything from elsewhere.

The 3D page `ohl line --html` writes draws with its own code
(`crates/ohl-line/src/viewer.js`, since 2026-12-25; before, it loaded the
library three.js from a public server when it was opened). It holds its
data and its script and works without the internet; its head forbids the
browser anything from elsewhere and any script but that one. **A page
written before that date still asks that server**: write it anew.
