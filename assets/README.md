# Artwork

- `brand/`: the OpenOHL mark (`openohl-mark.svg`, `openohl-mark-plain.svg`
  without its background), the wordmark (light and dark), and the
  application icons `ohl-design-icon.svg`, `ohl-structure-icon.svg` and
  `ohl-foundations-icon.svg`.
  `review-sheet.svg` shows everything on one page.
- `icons/tools/`: the tool icons, 24 × 24, drawn with lines in
  `currentColor` (they take the text colour, light or dark theme).

## Where the applications use them

The applications build these files in (read when they are compiled):
**replacing a file with another of the same name and format** (an SVG,
the same size; tool icons drawn in `currentColor`) **updates the
applications at the next build** — nothing else to change. They are
drawn with resvg in the program (`crates/ohl-app/src/icons.rs`,
`apps/structure/ohl-structure-app/src/icons.rs`); the tests check that
every file parses.

| File | Used in |
|---|---|
| `brand/ohl-design-icon.svg` | OHL-Design's window (and Dock / taskbar) icon |
| `brand/ohl-structure-icon.svg` | OHL-Structure's window (and Dock / taskbar) icon |
| `brand/ohl-foundations-icon.svg` | OHL-Foundations' window (and Dock / taskbar) icon (2026-12-23, a first drawing: redraw at will) |
| `brand/ohl-server-icon.svg` | OHL-Server's window (and Dock / taskbar) icon (2026-11-28, a first drawing: redraw at will) |
| `brand/openohl-mark.svg` | both start pages (above the name), OHL-Design's Help menu, OHL-Structure's About window |
| `icons/tools/select.svg` … `replace.svg`, `measure-*.svg`, `follow.svg`, `note.svg` (24 files: select, move, delete, goto, edit, add-structure, add-string, add-post, string-wire, add-alignment, new-alignment, edit-alignment, add-jumper, on-span, link, replace, measure-distance, measure-height, measure-stations, measure-wires, measure-clearance, measure-object, follow, note) | OHL-Design's tools: the hotbar slots, the inventory, the Tools menu, the quick bar (`link.svg`: the Link tool, also OHL-Structure's Link button); `select`, `move`, `delete`, `link` and `add-string` (One string) also OHL-Structure's hotbar and inventory |
| `icons/tools/add-joint.svg` | OHL-Structure: Body › Add a joint; Add joint (Joints and Members panels); Joint (Extensions panel) |
| `icons/tools/add-member.svg` | OHL-Structure: Body › Member between the two joints; Member (Joints and Members panels, Extensions panel) |
| `icons/tools/point-on-joint.svg` | OHL-Structure: Body › Point on the joint; Point here |
| `icons/tools/generator.svg` | OHL-Structure: Body › Generators… |
| `icons/tools/symmetry.svg` | OHL-Structure: Body › Symmetry ›; symmetry (Joints and Members panels) |
| `icons/tools/support.svg` | OHL-Structure: Design › Supports… |
| `icons/tools/add-bolt.svg`, `move-bolt.svg`, `remove-bolt.svg`, `member-end.svg` | OHL-Structure: the Detail view's toolbar (Add bolt, Move bolt, Remove bolt, Member end; its Edit slot uses `edit.svg`) |
| `icons/tools/paint-member.svg` | OHL-Structure's inventory: Paint a member |
| `icons/tools/add-point.svg`, `two-strings.svg`, `insert-joint.svg` | OHL-Structure's hotbar and inventory: Add point, Two strings to one wire point, Insert a joint on a member (with `add-joint`, `add-member`, `symmetry` there too) |

The other files (the wordmarks, `openohl-mark-plain.svg`,
`review-sheet.svg`) are for the website and documents. No `.icns` or
`.ico` file is kept here: the packaging makes them from the two
application icons when it runs (`tools/package-macos.sh` for macOS,
`packaging/windows/make_assets.py` for the Windows installer; the
latter reads only simple SVGs, see its first lines).

All are drawn by `make_icons.py` (Python, no dependencies):

```sh
python3 -I assets/make_icons.py .
```

Colours: blue `#0a6cdc`, dark blue `#0d4f9e`, ink `#0b1f3a`, yellow
`#ffd36b`.
