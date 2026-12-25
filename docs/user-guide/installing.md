# Installing

OpenOHL is pre-alpha: built, in active development (not approved yet).
Every result must be checked by a qualified engineer. There are two ways
to get it: the **release files** of a version, or **building it from the
sources**. Both give the same programs:

| Program | What it is | See |
|---|---|---|
| `ohl-design` | OHL-Design, the line application | [OHL-Design](desktop-app.md) |
| `ohl-structure` | OHL-Structure, the structure application (OHL-Design starts it from its own folder) | [OHL-Structure](structure-app.md) |
| `ohl-foundations` | OHL-Foundations: what a structure stands on (the other two start it from their own folder; in active development) | [OHL-Foundations](foundations-app.md) |
| `ohl` | the command line: every calculation without a window | [Getting started](getting-started.md#command-line-tool) |

## The release files

The releases are on the repository's page,
[github.com/Gay-Lussac/OpenOHL › Releases](https://github.com/Gay-Lussac/OpenOHL/releases).
A version's notes say which files it has (a pre-release may have only
some of them). They are the files of
[Making a release](../development/releases.md):

| File | For | What it holds |
|---|---|---|
| `OpenOHL-<version>-macos-<arch>.dmg` | macOS 11 or later; `<arch>` the kind of processor (`arm64` Apple silicon, `x86_64` Intel, `universal` both) | **OHL-Design.app** and **OHL-Structure.app**, and a link to Applications |
| `OpenOHL-<version>-macos-<arch>-cli.tar.gz` | macOS, the command line on its own | `ohl`, the examples, the shipped libraries, the bundled design-code plugins, `LICENSE`, `THIRD-PARTY-NOTICES.txt`, `README.md` |
| `OpenOHL-<tag>-windows-x86_64.msi` | Windows (64-bit), the installer | the three programs and what they look for beside them (below) |
| `OpenOHL-<tag>-windows-x86_64.zip` | Windows, without an installer | the same folder |
| `OpenOHL-<tag>-linux-x86_64.tar.gz` | Linux (64-bit) | the same folder |

**What every build holds beside the programs** — they look for it in
their own folder: the shipped libraries (`libraries/`, in `libraries/start`
those [to start with](section-library.md#the-libraries-to-start-with)), the examples
(`examples/`), the bundled design-code plugins (`plugins/codes`, the
structure checks by ASCE 10-97 and SIA 263:2013, see
[Plugins](desktop-app.md#plugins)), **the manual** — the built book
(`book/`), which **Help** and every window's **user guide ↗** open
offline; without the design documents and the development guide, which
it links in the [public repository](https://github.com/Gay-Lussac/OpenOHL/tree/main/docs)
(2026-12-09; before, the Markdown sources in `docs/` came too: the
programs read them only where the book is missing, a build from the
sources) — the licence (`LICENSE`) and `THIRD-PARTY-NOTICES.txt`: every
library, font and script of others in the build, with its licence (**Help ›
About**, in OHL-Foundations **Help**: **Libraries of others and their
licences…**). The manual sets its formulas itself, without the internet. On
macOS all of it is inside each
application (`Contents/Resources`).

**Not in the release files: the Python console.** The release builds of
OHL-Design are made without it (File › Plugins › Python console is not
offered): the console needs the very Python version it was built with on
your computer. Build from the sources to have it (below), or on macOS
`tools/package-macos.sh --python`.

### macOS

1. Open the `.dmg` and drag **OHL-Design** and **OHL-Structure** onto
   **Applications**.
2. The first start of each: the applications are signed *ad hoc* only (no
   Apple developer certificate), so macOS refuses a double-click the first
   time. **Right-click › Open** (then **Open**), or System Settings ›
   Privacy & Security › **Open anyway**. Later starts are ordinary.
3. The command line: unpack the `-cli.tar.gz` anywhere and run `ohl`
   from that folder (or put the folder on your `PATH`).

### Windows

- **The installer** (`.msi`): installs for all users into
  `C:\Program Files\OpenOHL` (the folder can be changed; administrator
  rights needed), puts OHL-Design and OHL-Structure into the Start menu,
  opens `.ohl` files (projects) with OHL-Design and `.ohls` files
  (structures) with OHL-Structure, and offers **Add the ohl command line
  to PATH** (ticked unless you untick it). It is listed and removed under
  Settings › Apps; a newer version replaces an older one. Without
  questions: `msiexec /i OpenOHL-<tag>-windows-x86_64.msi /qn`.
- **The zip**: unpack it anywhere and start `ohl-design.exe`.
- **Not signed**: Windows shows *Windows protected your PC* (Microsoft
  Defender SmartScreen) at the first start: **More info › Run anyway**.
  The warning says only that Windows cannot tell who made the file;
  compare the file's SHA-256 with the one GitHub shows for it to be sure.
  Organisations may block unsigned programs: an administrator then
  installs it.
- The examples are installed where ordinary users cannot write: copy an
  example's folder to your documents before you work on it.
- A console window opens beside each application (they are built as
  console programs; a known gap).
- **Graphics**: the applications use DirectX 12, and OpenGL where it is
  missing. Vulkan is not tried on its own (built 2026-12-17, in active
  development, not approved yet): a faulty Vulkan driver ends the program
  before its window opens.
- **An application closes at once, without a message** (versions up to
  v0.0.3 try Vulkan first): type `setx WGPU_BACKEND dx12` once in a
  terminal, close the terminal and start the application again. If the 3D
  view then looks wrong, `gl` in place of `dx12`. The variable decides in
  every version: `dx12`, `gl` or `vulkan`. What Windows noted of such an
  end: `Get-EventLog Application -Source "Application Error" -Newest 2 |
  fl Message` in PowerShell; please send it with your report.

### Linux

Unpack the `.tar.gz` anywhere and start `ohl-design` in that folder
(`ohl-structure`, `ohl-foundations` and `ohl` beside it).

### Your settings

Settings, the files opened recently and the plugins installed for you are
kept in the application's data folder of your user account, not beside
the programs: a new version installed over an old one keeps them (see
[OHL-Design](desktop-app.md)).

## Building from the sources

Needs a Rust toolchain from [rustup](https://rustup.rs) (stable, at least
the version in `Cargo.toml`'s `rust-version`, 1.96). From the top of the
source tree:

```bash
cargo build --release -p ohl-app -p ohl-structure-app -p ohl-foundation-app   # the applications, side by side
cargo run --release -p ohl-app                          # OHL-Design on its start page
cargo run -p ohl-cli -- info                            # the command line
```

- Build **the applications** together: OHL-Design starts OHL-Structure
  (**Edit** on a structure) and OHL-Foundations from the folder it runs from.
- On macOS, double-click **Start OHL-Design.command** or **Start
  OHL-Structure.command** at the top of the source tree: they build and
  start the application on its start page. The first start after a code
  change compiles for a few minutes; later starts take seconds.
- **The manual** opened by Help: `cargo install mdbook` once (building
  needs Python 3 too, for the formulas), then
  `mdbook build` (into `target/book/`); without it, Help opens the
  Markdown pages. On macOS, **Open the manual.command** does both.
- **The Python console** is built in by default (feature `python`): it
  uses the Python 3.10 or later found when building. `--no-default-features`
  builds OHL-Design without it.
- **The bundled design-code plugins** (`plugins/codes/asce10` and
  `plugins/codes/sia263`) are WebAssembly: `rustup target add
  wasm32-wasip2` once, then `cargo build --release --target
  wasm32-wasip2` in each folder. Without them both applications say at
  start that they are missing, and every structure check naming them is
  refused (never checked by another code in their place).
- **The Python module** `ohl`: `pip install ./crates/ohl-py`
  ([Getting started](getting-started.md#python)).

Next: [Getting started](getting-started.md), or the tutorial
[Start from scratch — your first line](../tutorial/index.md).
