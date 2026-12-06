# Help pages: what every page must do

*Built, in active development (not approved yet).* The pattern every help
page of OHL-Design follows (the review begun 2026-12-06; the [Electric
field](../user-guide/electric-field.md) and [Magnetic
field](../user-guide/magnetic-field.md) pages are its first pair).
**Decision (2026-12-06):** "the help explains clearly and with
illustration what happens for every parameter … and the theory follows.
This applies for any other place."

For **each window, table, dialog or tool** with a help entry ((?), a
section's *user guide ↗*, Help, F1, a menu's *Help…*):

1. **The page it opens describes it there.** The file and anchor the code
   opens (`help::open_section(page, anchor)`, the `GUIDE` constants and
   `FieldPage::guide()`-style anchors in `crates/ohl-app/src`) hold that
   window's own settings — not "see elsewhere". `tools/check_doc_links.py`
   checks that every anchor the app opens exists.
2. **What it does, and a screenshot** of the window (taken as the docs'
   screenshots are: `USER=tester`; every PNG looked at before it is
   committed), under `docs/images/<topic>/`.
3. **Every control in the window's order**: the name as shown, unit,
   default, range, what it does, **what changes in the results** when it
   changes — drawn where it is geometric or physical (an SVG made by a
   script in `tools/`, readable in the light and the dark theme, or a
   before/after screenshot) — and a link to **its theory section**.
4. **Every result column** explained: what, unit, how it is computed
   (theory link).
5. **The theory follows**: `docs/theory/<topic>.md` has a section per
   parameter or group, with the method, formula and source (from the
   documents themselves, with section and page; primary sources), and
   the **Conservative** / **Simplification** / **NOT ON THE SAFE SIDE**
   marks — every NOT ON THE SAFE SIDE says what is left out, why it can be
   unsafe and what makes it safe ([Staying on the safe side](safe-side.md)).
   Its anchors stay stable so the user guide's links land.
6. **Keep what is right, fill the gaps, no duplication**: a setting two
   windows share is explained once and linked at its exact anchor; each
   page still names the control and says in one line what it does.
7. **No change of behaviour** while documenting: where the code and the
   docs disagree, the docs say what the code does and the disagreement
   goes to the open questions with a recommendation; only a plain bug in
   the help's wiring (a wrong page or anchor opened) is fixed, with a test.

Related: [Check pages](check-pages.md) (how a check window is laid out),
[Tool pages](tool-pages.md), [Desktop app conventions](ui.md).
