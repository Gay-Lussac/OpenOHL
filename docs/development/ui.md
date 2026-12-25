# Desktop app conventions

Rules every page, menu and window of the desktop app (`crates/ohl-app`)
follows. A change that breaks one needs a reason written next to it.
The check and calculation windows follow, besides, the [check pages'
design guidelines](check-pages.md).

## Names

Every label, tooltip, message and help text uses the terms of the
[Glossary](../user-guide/glossary.md), the same in both applications, the
command line and the manual (decided 2026-10-21). A new object gets
its glossary entry (term, meaning, the names it replaces, German) in the
same change. After renaming a heading, run `python3 -I
tools/check_doc_links.py`: mdbook does not check anchors.

A formula is written in plain TeX between `\\(` and `\\)`, on a line of
its own between `\\[` and `\\]`: one backslash for a command, two for a new
row. It reaches the page as it is written; after `mdbook build`, `python3 -I
tools/check_formulas.py` says which one does not, or is not read.

## Menus

- **Menus of options stay open while boxes are ticked.** Display options,
  layers, snaps, classes, lines shown — anything where a user may tick
  several boxes in a row — is made with `crate::menu::options_menu`: a
  tick never closes it; only a click outside it, or a command, does.
  Commands in such a menu close it themselves (`ui.close()`), as every
  menu command does. A plain `ui.menu_button` closes on any click inside
  and is only for menus of commands.
- Commands of the menus are `menu::Command`s where they can be, so the
  quick bar can hold them.

## Display preferences

- What a user shows (layers, surfaces, LiDAR classes, colours, notes on
  the wires…) is that user's own: kept in `ViewPrefs`, per project file on
  their computer, never in the project nor sent to a server.
- What changes results (the surface the checks use, rules, cases) belongs
  to the project and goes through the session (logged, undoable).

## Notes on views

- Text written in a view next to an object uses the object's colour, with
  no box around it; notes that would overlap one already written are left
  out (the nearest first in the 3D view).

## Errors and reports in windows

- Every error, list of errors or report shown in a window goes through
  `crate::menu::error_label` (red) or `crate::menu::message`: short text
  is shown as it is, long text (over 300 characters or 4 lines) scrolls in
  a box of fixed height. A window must never grow beyond the screen: its
  Close / OK / Cancel buttons always stay in reach.
- Many files failing for the same reason are reported once, with the
  number of files and a few of their names, not one line per file.
- What cannot work is refused before a job starts (e.g. ECW files without
  a converter), not reported once per file after.

## Tool windows

The windows a tool opens when something is clicked, and each tool's page
in the user guide, follow [Tool pages: design guidelines](tool-pages.md)
(decided 2026-11-14; both applications; the shared code
`ohl_ui::tool_window`): one plain sentence at the top with a (?) and a
**User guide ↗** button, a visible (?) where help was only on hover, one
button row (the action first, Cancel last), Escape cancels, a deletion
takes no Enter, a section per tool named as the tool.

## Help pages

What the page a window's help button opens must say — every control in
the window's order with its unit, default, range, effect (illustrated)
and theory link, every result column, a screenshot — is in
[Help pages](help-pages.md) (decided 2026-12-06), for every window of the
three applications; the state of each window:
[Help review (2026-12-06)](help-review-2026-12-06.md).
