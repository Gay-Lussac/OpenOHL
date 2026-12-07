# Help pages: what every window's page must say

How the manual describes **every window, table, dialog and tool** of
OpenOHL's applications (OHL-Design, OHL-Structure, OHL-Server), so that the
help "really describes everything in detail on the page it's on"
(decided 2026-12-06: "I want to be sure that the help explains clearly
and with illustration what happens for every parameter ... and have the
theory follow. This applies for any other place."). It extends the
[check pages](check-pages.md) (§ 6) and [tool pages](tool-pages.md)
(§ 3) guidelines, which say how such a page is laid out for those two
kinds of window, and the [desktop app conventions](ui.md). The state of
every window against it: [Help review (2026-12-06)](help-review-2026-12-06.md).
Built, in active development (not approved yet).

## 1. The page a window opens

- Every window with a help entry — a **user guide ↗** (or *How it works:
  user guide ↗*, *Title: user guide ↗*), a **(?)** that names a page, a
  menu's *Help…* — opens **one page at one section**: OHL-Design
  `help::open_section(page, anchor)` (the `GUIDE` constants, the
  `anchors` modules, `tool_ui::guide`), OHL-Structure and OHL-Server
  `help::open_section`, `help::tool_intro`.
- **That section describes that window.** Its own settings are explained
  there, not "see elsewhere". Where two windows share a setting, the text
  lives once and the other page links to it **at the exact anchor** — and
  still names the control and says in one line what it does.
- A window without a help entry gets one when its page is written; until
  then the review lists it as a gap.
- The page and anchor are checked: `tools/check_doc_links.py` (every
  `help::heading` of a file with a `GUIDE`, every `("user-guide/…",
  "anchor")` pair and `open_section("user-guide/…", "anchor")` in the
  three applications), and the windows' own tests that read the page
  (`each_guide_button_opens_a_heading_of_the_page`,
  `every_tool_has_its_section`, …).

## 2. What the section holds, in this order

1. **What it does**: one or two sentences, in the
   [Glossary](../user-guide/glossary.md)'s words.
2. **A screenshot of the window** — rendered by a test as the docs'
   pictures are (made as `USER=tester`, every PNG looked at before it is
   committed), under `docs/images/<topic>/`; alt text naming what is in
   it.
3. **Every control, in the window's order** — a table or a list with:
   - the **name as shown** (exactly the label);
   - its **unit**, **default** and **allowed range**;
   - **what it does**, and **what changes in the results when it
     changes**;
   - an **illustration** where the effect is geometric or physical: a
     drawing (SVG preferred, under `docs/images/<topic>/`, made by a
     script kept in `tools/` or drawn plainly) or a before/after
     screenshot;
   - a link to **its theory section**.
4. **Every result column and output**: what it is, its unit, how it is
   computed (→ theory link).
5. **Good to know**: what it refuses and why, what is conservative and
   what is *NOT ON THE SAFE SIDE* (linked to the theory's marks), the
   same thing on the command line.

## 3. The theory follows

`docs/theory/<topic>.md` has a section for each parameter or group of
parameters the window offers: the method, the formula, its source (cited
from the documents in the project's reference library, never from
memory; primary sources, not vendor notes), and the **Conservative** /
**Simplification** / **NOT ON THE SAFE SIDE** marks — every *NOT ON THE
SAFE SIDE* says what is left out, why it can be unsafe and what makes it
safe ([Staying on the safe side](safe-side.md)). Its headings stay
stable so the user guide's links land; it links back to the window's
section.

## 4. Writing it

- **Keep what is right; fill the gaps.** Short sentences; no duplication.
- **Never change behaviour while documenting.** Where the code and the
  page disagree, the page says what the code does, and the disagreement
  is listed as an open question with a recommendation. A wrong page or
  anchor opened by the code is a help-wiring bug: fixed, with a test.
- Public text: the example line's names only; status *built, in active
  development (not approved yet)*; decisions as **Decision (date):**
  "words".
- A window's behaviour changed means its section changed in the same
  commit.

## 5. Checking a page

For each window: open it from the program and press its help button —
the section shown is the window's; every control of the window is named
on it, in order, with unit, default, range, effect and theory link;
every result column explained; the screenshot matches the window as it
is now; `python3 -I tools/check_doc_links.py` passes.
