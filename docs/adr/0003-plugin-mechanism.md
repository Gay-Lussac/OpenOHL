# ADR-0003: Plugin mechanism

- **Status:** Accepted
- **Date:** 2026-10-01

## Context
Anyone must be able to add calculations, design codes, checks, formats, reports and GUI tools without forking. Plugins may run on a shared server (ADR-0005), so they must be safe.

## Options considered
1. Native dynamic libraries (`.dll`/`.so`) — Rust has no stable ABI; plugins would break on each compiler/version change; no sandbox.
2. Python only — easy but slow in hot paths, no sandbox.
3. **WASM Component Model + Python + in-tree Rust.**

## Decision
| Tier | Use | Notes |
|---|---|---|
| WASM components | Third-party calculations, design codes, checks, solvers, formats | **Stable public ABI** defined in versioned WIT packages (e.g. `ohl:cable-model@1.0`); any language (Rust, C/C++, Zig, Go…); sandboxed |
| Python (PyO3) | Scripts, reports, importers/exporters, automation | Not intended for hot loops |
| Native Rust | First-party engines inside this repository | Compiled in; no dynamic loading |

- Manifest `ohl-plugin.toml`: name, version, target SDK version, extension points, requested permissions (file system, network). Deny by default.
- Extension points: `cable_models`, `wire_loads`, `insulator_assemblies`, `design_codes`, `importers`, `exporters`, `checks`, `reports`, `solvers`, `commands`, `gui_tools`.
- Traceability: the project records the plugin name + version that produced each result.
- Server mode: plugins run on the server; the server advertises the required plugin set to joining clients; only admins install plugins on a server.
  - **Built (2026-12-08, in active development, not approved yet):** the
    required plugin set and its check. Each project served (and each line
    of a network) keeps the plugins it requires — name, version and
    content hash (SHA-256 of the installed plugin's files) —, proposed
    from what the project names and changed only by an admin; the server
    refuses a join whose plugins do not match, makes a user read-only
    when a change of the set leaves them unmatched, refuses an edit
    naming a plugin outside the set, and refuses an offline working
    set's return worked on with other plugins
    ([user guide](../user-guide/server.md#the-plugin-set),
    [decisions](../development/decisions.md#2026-12-08-decided-and-built-the-plugin-set-o17)).
    The plugin interface (WIT) and the manifest are unchanged.
  - **Not built:** running plugins on the server (sandboxed, installed by
    an admin). **Decision (2026-12-08):** "Point 3 is kept for later" —
    its own plan first (ROADMAP O17). Until then every calculation runs
    on the users' computers, with the plugins the set requires.

## Consequences
- WIT interfaces become a public contract: semantic versioning and compatibility tests required.
- Slight call overhead for WASM plugins vs native; acceptable, measured in benchmarks.
