// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tables' columns: name, width, how each is edited, help.

use super::*;

pub(super) const STRUCTURES: &[Column] = &[
    (
        "id",
        120.0,
        Yes,
        "unique id (renaming: sections, jumpers and routes follow)",
    ),
    (
        "type",
        110.0,
        Yes,
        "structure type id (empty: strings given)",
    ),
    (
        "extension",
        80.0,
        Yes,
        "extension of the type (empty: none)",
    ),
    (
        "orientation °",
        90.0,
        Yes,
        "cross-arm direction, degrees counter-clockwise from east",
    ),
    ("E", 110.0, Yes, "base easting, m"),
    ("N", 110.0, Yes, "base northing, m"),
    (
        "z",
        80.0,
        Yes,
        "base height, m (new rows, empty: on the ground)",
    ),
    (
        "strings",
        60.0,
        Derived,
        "attachment points (Strings table)",
    ),
    ("sections", 60.0, Derived, "sections through it"),
    (
        "routes",
        140.0,
        Yes,
        "the routes it is on: from the alignments it stands on (dimmed), or ticked — needed when it stands on no alignment",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
    (
        "soil ρ Ω·m",
        90.0,
        Yes,
        "the soil resistivity measured at it, Ω·m; the line parameters take on each span the geometric mean of its two structures' (one measured: that one); empty: not measured (the line's)",
    ),
    (
        "earthing Ω",
        85.0,
        Yes,
        "the resistance of its earthing (footing) to remote earth, Ω: the current it leads from the earth wires into the ground (Magnetic field, earth wires through the structures); empty: the line's (Line parameters), else 10 Ω assumed",
    ),
    // What it stands on (decided 2026-12-23): links, nothing calculated.
    (
        "foundation",
        100.0,
        Yes,
        "the foundation type it stands on: the id a file of the project's foundations says (made in OHL-Structure, Foundation); empty: not said. No result of the line is calculated from it",
    ),
    (
        "ground",
        100.0,
        Yes,
        "the ground there: the id a file of the project's grounds says; empty: not said. Another ground typed here is not confirmed: confirm it in the structure's window",
    ),
    (
        "stands on",
        190.0,
        Derived,
        "what is to be known of the two: an id no file or more than one file of the project says (nothing is taken then), how far from the structure the ground was taken, and whether it was confirmed for this structure where it stands now (within 1 m)",
    ),
    // Its local conditions (decided 2026-11-03), taken by a check with Use
    // local conditions ticked; empty: the weather cases as written.
    (
        "wind static",
        80.0,
        Yes,
        "local conditions: the factor on the weather cases' wind for strength — the wires' wind on its spans in the structure loads, string checks, wire tensions, ice shedding and galloping, and the wind on its own body (wind bands, members, pole) in the structure loads — with Use local conditions ticked or a load case's own; a span takes the worst (or the mean) of its two structures' (Project › Criteria › Calculation options); empty: 1",
    ),
    (
        "wind clearance",
        90.0,
        Yes,
        "local conditions: the factor on the weather cases' wind for clearances — the swing of the wires, strings and jumpers on its spans in the clearance checks (internal clearances, clearances, distance between conductors, safety volumes, vegetation, lightning) — with Use local conditions ticked; empty: 1",
    ),
    (
        "wire ice",
        65.0,
        Yes,
        "local conditions: the factor on the weather cases' ice (and wet snow) on the wires of its spans, in every check with Use local conditions ticked; empty: 1",
    ),
    (
        "structure ice mm",
        95.0,
        Yes,
        "local conditions: ice on its members, mm: taken by the load cases giving the structures' local ice (Load cases library › Ice and snow on the structures)",
    ),
    (
        "snow s_k kN/m²",
        115.0,
        Yes,
        "local conditions: the snow on the ground there, s_k, kN/m² (given; empty: from h0 by SIA 261 (10) when h0 is given): taken by the load cases with snow on the structures (Load cases library › Ice and snow on the structures)",
    ),
    (
        "snow h0 m",
        75.0,
        Yes,
        "local conditions: the reference altitude h0 for SIA 261's snow on the ground (5.2.6), m: its altitude with the regional correction of SIA 261 Annex D",
    ),
    (
        "wind study Pa",
        105.0,
        Yes,
        "local conditions: the wind pressure a wind study gives at this structure for the conductors' distances to it, Pa: Internal clearances with Use local conditions ticked checks it in the wind study's cases at this pressure (raised to the check's least) in place of the case's; empty: none",
    ),
    // Its structure groups and their load cases (decided 2026-11-15):
    // made in Project › Structures › Load cases per group.
    (
        "load cases",
        150.0,
        Derived,
        "its structure groups and the load cases of the library they give it: the groups, how many cases and which (the union of its groups'; \"no group: every case\"; \"none: takes no load case\": its groups tick none — no loads are computed and no structure check is made for it, said so in the results); set in Project › Structures › Load cases per group",
    ),
];

/// The Sections table's column of the initial tension worked back
/// (roadmap O22 item 3): filled for the rows drawn only
/// ([`super::page::InitialTensions`]).
pub(crate) const INITIAL_COLUMN: &str = "initial kN";

/// The Sections table's column of the bimetallic model (roadmap O22
/// item 1, [`crate::wire_models`]).
pub(crate) const BIMETALLIC_COLUMN: &str = "bimetallic";

pub(super) const SECTIONS: &[Column] = &[
    ("id", 90.0, Yes, "unique id"),
    ("cable", 170.0, Yes, "wire type id from the wire library"),
    (
        "circuit",
        150.0,
        Yes,
        "circuit name (the same on the sections of its conductor path)",
    ),
    ("phase", 50.0, Yes, "phase label"),
    (
        "system",
        140.0,
        Yes,
        "electrical system id (empty: from the jumpers, or earthed)",
    ),
    ("bundle", 55.0, Yes, "subconductors"),
    ("spacing m", 70.0, Yes, "subconductor spacing"),
    (
        "bundle angle °",
        90.0,
        Yes,
        "rotation of the bundle, degrees counter-clockwise looking ahead; 0: the two highest subconductors level (a triple bundle: two side by side above one)",
    ),
    ("status", 95.0, Yes, "in the blocks (rolling) or clipped in"),
    (
        "condition",
        120.0,
        Yes,
        "tension · catenary constant · sag, ruling span · sag, span N (clipped: N lengths); add \
         \", after creep\" or \", after load\" for a value that holds in that condition (the \
         initial stringing is worked back from it and is higher); give the value too",
    ),
    (
        "value",
        85.0,
        Yes,
        "the condition's value with its unit in the cell: a tension in kN, a catenary constant or a sag in m (typed without a unit: the condition's; clipped: empty)",
    ),
    (
        "temp °C",
        65.0,
        Yes,
        "temperature of the condition (or of the lengths)",
    ),
    (
        INITIAL_COLUMN,
        80.0,
        Derived,
        "the initial horizontal tension worked back from a value given after creep or after load, or by catenary constant, kN — the one the loads on the structures follow from, as `ohl line` says it (hover: its line); worked out for the rows shown only, in the background (… meanwhile); empty: strung to an initial tension or sag, or clipped in",
    ),
    (
        "points",
        320.0,
        Yes,
        "structure set:phase, in order, separated by commas",
    ),
    (
        "display cases",
        160.0,
        Yes,
        "weather cases it is drawn in, by name, separated by ; — the first gives its own conditions in the case \"Each section's own case (Sections table)\"; the others are drawn beside it (empty: the case shown). Saved with the line",
    ),
    (
        "display °C",
        70.0,
        Yes,
        "its conductor temperature for display, °C (e.g. at the time of a scan): replaces the temperature of its first display case in its own conditions — of still air without ice when it has none. Saved with the line",
    ),
    (
        "H kN",
        65.0,
        Yes,
        "horizontal tension of the first span in each display case (\"above RTS\" where a span's tension at its most tensioned support exceeds the wire's rated tensile strength; \"not solved\": Properties of its spans says why) — type a target (one number: in the first display case): the condition giving it is found",
    ),
    (
        "max sag m",
        75.0,
        Yes,
        "largest sag of its spans in each display case (\"not solved\": Properties of its spans says why) — type a target (one number: in the first display case): the condition giving it is found",
    ),
    (
        "calculation",
        100.0,
        Yes,
        "wire condition (Initial, after Creep, after Load, Max Sag of the two) and method (RS: ruling span, FE: finite elements); Creep and Load use Project › Criteria › Creep-Stretch",
    ),
    (
        BIMETALLIC_COLUMN,
        210.0,
        Derived,
        "the bimetallic model its wire is computed with above the knee point (the wire type's, else the line's): compression without limit (the default: the largest hot sag), limited to a stress, bird cage or gap type — those three NOT ON THE SAFE SIDE for the sag; the default past the knee in a case drawn: NOT ON THE SAFE SIDE for the tension. Hover: the whole note, as the command line says it; empty: no core",
    ),
    (
        "colour",
        100.0,
        Yes,
        "display colour #rrggbb (empty: its phase's); typed for one section, every section of its conductor path takes it",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
    (
        "local winds",
        130.0,
        Yes,
        "local winds: spans whose wind is the weather case's times a factor, in every case with wind (e.g. 2–4: 1.2; 6: 0.7 — spans counted from 1, a run a–b); empty: the case's wind everywhere (with Use local conditions ticked: its structures'). Typed over many rows, each section takes it",
    ),
    (
        "local ice",
        110.0,
        Yes,
        "local ice: spans whose ice (and wet snow) is the weather case's times a factor, in every case with ice (e.g. 3: 1.5 — the format of local winds); empty: the case's ice (with Use local conditions ticked: its structures' wire ice). Typed over many rows, each section takes it",
    ),
    (
        "scanned",
        230.0,
        Derived,
        "when its wires were scanned: the first and last time stamp of the LiDAR points of the wire classes over its spans, in this computer's local time (or \"no time stamps\"), as last read by Checks › As-built wires › Time of scan — to set its display °C at the scan's condition; empty: not read",
    ),
];

pub(super) const INSULATORS: &[Column] = &[
    (
        "label",
        150.0,
        New,
        "the library label: strings carry it (their weight, wind area and stiffness come from here)",
    ),
    ("name", 180.0, Yes, "what it is, in words"),
    (
        "kind",
        90.0,
        Yes,
        "suspension (one string), strain (a dead end), two strings (to one wire point: legs = 2 in the file; v_string still read) or post (a post insulator standing on its point, holding its wire point at its top: length is its height)",
    ),
    (
        "length",
        75.0,
        Yes,
        "m, top to wire point: the strings with this label take it (their wire points move; two strings to one wire point: where both meet)",
    ),
    (
        "weight",
        75.0,
        Yes,
        "N, the whole assembly (two strings: shared by them)",
    ),
    ("wind area", 95.0, Yes, "m², the area the wind blows on"),
    ("stiffness", 95.0, Yes, "N, axial stiffness EA"),
    (
        "half width",
        95.0,
        Yes,
        "m, two strings to one wire point: across from the centre to each one's top",
    ),
    (
        "max load",
        85.0,
        Yes,
        "N, the tension it is rated for (two strings: each one's) — strings with this label take it unless they give their own; checked by Checks › String checks; empty: not given",
    ),
    (
        "max swing",
        95.0,
        Yes,
        "°, the swing from straight down it may take, any direction (taken by its strings; checked by Checks › String checks); empty: not given",
    ),
    (
        "max across",
        100.0,
        Yes,
        "°, the swing across the line it may take (taken by its strings; checked by Checks › String checks); empty: not given",
    ),
    (
        "max along",
        95.0,
        Yes,
        "°, the swing along the line it may take (taken by its strings; checked by Checks › String checks); empty: not given",
    ),
    ("source", 160.0, Yes, "where its values come from"),
    (
        "used",
        50.0,
        Derived,
        "strings with this label in the model (the structures' own and their types')",
    ),
    (
        "swing across",
        85.0,
        Yes,
        "free or blocked: whether its shapes (String shapes) turn with the string's swing across the line; blocked: they keep their still-air angle (the internal clearances)",
    ),
    (
        "swing along",
        85.0,
        Yes,
        "free or blocked: whether its shapes turn with the string's swing along the line",
    ),
    (
        "twist",
        70.0,
        Yes,
        "free or blocked: about the string's axis; free: its shapes' across axis is across the conductor at the wire point, blocked: the structure's",
    ),
    (
        "strings",
        60.0,
        Yes,
        "several strings in one assembly (1 to 4): the line's string stands for all of them, on their middle; each string carries a copy of its shapes (a shared one: once)",
    ),
    (
        "arrangement",
        90.0,
        Yes,
        "several strings: across (side by side across the line), along (one behind the other) or triangle (three)",
    ),
    (
        "spacing",
        80.0,
        Yes,
        "m, between the strings' axes (several strings); empty: one string",
    ),
    (
        "shapes",
        55.0,
        Derived,
        "its volumes: edited in Project › Structures › String shapes",
    ),
    (
        "cantilever",
        95.0,
        Yes,
        "N, a post's rated load across it at its top (the data sheet's cantilever load); empty: not given",
    ),
    (
        "compression",
        105.0,
        Yes,
        "N, a post's rated load in compression along it; empty: not given",
    ),
    (
        "ratings",
        120.0,
        Yes,
        "what its ratings (max load, cantilever, compression) are: failing load (the data sheet's specified mechanical failing load, divided by the rule's strength factor in String checks) or design value (already divided by the material factor, compared as given); empty: not stated, read as failing loads",
    ),
    (
        "ice diameter",
        100.0,
        Yes,
        "mm, a post's diameter over its sheds, for the ice on it in the cases with ice; empty: no ice on the post, said NOT ON THE SAFE SIDE there",
    ),
    (
        "deflection",
        90.0,
        Yes,
        "mm, how far a post's top moves across it under the deflection load (its data sheet's): its top gives way as a spring; empty: rigid, NOT ON THE SAFE SIDE for distances at its top",
    ),
    (
        "deflection load",
        120.0,
        Yes,
        "N, the load across a post at its top its deflection is given for; given with it",
    ),
];

pub(super) const STRING_SHAPES: &[Column] = &[
    (
        "library label",
        150.0,
        New,
        "the insulator assembly carrying it (Insulator assemblies table): every string with that label has it; a line's string may override it by name",
    ),
    ("shape", 130.0, Yes, "its name, unique on the assembly"),
    (
        "kind",
        80.0,
        Yes,
        "sphere, cylinder, box, cone or torus (a grading ring)",
    ),
    (
        "state",
        90.0,
        Yes,
        "grounded (at the structure's potential: top fittings, a tower-side horn), electrified (at the line's: the clamp, a line-side horn, a corona ring, the yoke) or insulated (the insulator itself: drawn, not a clearance target)",
    ),
    (
        "at",
        70.0,
        Yes,
        "its centre along the string from its top: a fraction of the length (0 the top, 1 the wire point), or metres with m (0.3 m)",
    ),
    (
        "diameter",
        85.0,
        Yes,
        "m: sphere, cylinder; a cone's at its end nearer the top; a torus's outer diameter",
    ),
    (
        "end diameter",
        110.0,
        Yes,
        "m: a cone's at its end nearer the wire point (0: a point)",
    ),
    (
        "length",
        75.0,
        Yes,
        "m, on the string's axis: cylinder, cone, box",
    ),
    ("width", 70.0, Yes, "m, a box's across"),
    ("depth", 70.0, Yes, "m, a box's along"),
    (
        "tube",
        65.0,
        Yes,
        "m, a torus's tube diameter (less than half its diameter)",
    ),
    (
        "offset across",
        115.0,
        Yes,
        "m, its centre off the string's axis, across (an arcing horn beside it)",
    ),
    (
        "offset along",
        110.0,
        Yes,
        "m, its centre off the string's axis, along",
    ),
    (
        "shared",
        60.0,
        Yes,
        "yes: one for an assembly of several strings, on its axis (a yoke plate); else one on each string",
    ),
];

pub(super) const STRINGS: &[Column] = &[
    ("structure", 110.0, New, "the structure it hangs on"),
    ("string", 90.0, Yes, "its label on the structure"),
    (
        "from",
        90.0,
        Yes,
        "its top: a point of the structure, or another string's wire point",
    ),
    ("to", 90.0, Yes, "its wire point"),
    (
        "sets",
        60.0,
        Derived,
        "the sets (wire ends) hanging on it and the strings joined to it",
    ),
    ("length m", 65.0, Derived, "from its top to its wire point"),
    ("weight N", 75.0, Yes, "its weight"),
    (
        "library label",
        110.0,
        Yes,
        "its entry among the insulator assemblies (Project › Structures › Insulator assemblies table: its weight, wind area and stiffness come from there); empty: its own values, all its entry gave with them — a label is given when applied",
    ),
    (
        "compression N",
        90.0,
        Yes,
        "compression it may take (empty: tension only; beyond it: flagged). Shown dimmed: a post's, from its assembly",
    ),
    (
        "clamp",
        80.0,
        Yes,
        "suspension: the wire runs through, the string hangs; strain: a tension string at a dead end, lined up with its conductor. Shown dimmed: from where it is (a section ends at its set), not set on the string",
    ),
    (
        "wind area m²",
        80.0,
        Yes,
        "area the wind blows on, half at each end (empty: its assembly's, if any)",
    ),
    (
        "max load N",
        85.0,
        Yes,
        "the tension it is rated for — checked by Checks › String checks; empty: not given. Shown dimmed: its assembly's",
    ),
    (
        "max swing °",
        80.0,
        Yes,
        "the swing from straight down it may take, any direction — checked by Checks › String checks; empty: not given. Shown dimmed: its assembly's",
    ),
    (
        "max across °",
        85.0,
        Yes,
        "the swing across the line it may take, either side — checked by Checks › String checks; empty: not given. Shown dimmed: its assembly's",
    ),
    (
        "max along °",
        80.0,
        Yes,
        "the swing along the line it may take, either way — checked by Checks › String checks; empty: not given. Shown dimmed: its assembly's",
    ),
    (
        "ratings",
        100.0,
        Yes,
        "what its ratings (max load, compression; a post's cantilever) are: failing load (the data sheet's specified mechanical failing load, divided by the rule's strength factor in String checks) or design value (already divided by the material factor, compared as given); empty: not stated, read as failing loads. Shown dimmed: the kind it takes with its assembly's ratings. Where it takes ratings of both, String checks takes them together: a design value only where every rating taken says so",
    ),
    (
        "exit angle °",
        90.0,
        Yes,
        "a post's: the angle from the horizontal its clamp holds a jumper at, -90 to 90 (negative: down); empty: level",
    ),
    (
        "exit direction °",
        110.0,
        Yes,
        "a post's: its clamp's direction in plan, in the structure's axes (0 ahead along the line, 90 to the right). It also holds the clamp of a jumper passing through in that line; empty: towards the jumper's other end, and a clamp a jumper passes through turns freely",
    ),
    (
        "deflection mm",
        95.0,
        Yes,
        "a fixed post's: how far its top moves across it under the deflection load (its data sheet's): its top gives way as a spring; empty: its assembly's, else rigid (NOT ON THE SAFE SIDE for distances at its top). Shown dimmed: its assembly's",
    ),
    (
        "deflection load N",
        120.0,
        Yes,
        "the load across a fixed post at its top its deflection is given for; given with it. Shown dimmed: its assembly's",
    ),
    (
        "sections",
        60.0,
        Derived,
        "sections through its wire points",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
];

pub(super) const SPACERS: &[Column] = &[
    ("id", 90.0, Derived, "unique id"),
    ("a", 150.0, Derived, "one end: section, span point"),
    ("b", 150.0, Derived, "the other end: section, span point"),
    (
        "insulator",
        150.0,
        Yes,
        "insulator assembly id (empty: its own values)",
    ),
    (
        "length m",
        75.0,
        Yes,
        "its length (empty: the distance between its ends where the wires hang at stringing)",
    ),
    ("weight N", 70.0, Yes, "weight (half at each end)"),
    ("wind area m²", 85.0, Yes, "area the wind blows on"),
    ("EA N", 90.0, Yes, "axial stiffness (empty: the default)"),
    (
        "compression N",
        95.0,
        Yes,
        "compression it may take, flagged beyond (empty: tension only)",
    ),
    (
        "force N",
        75.0,
        Derived,
        "axial force in the case shown (tension positive)",
    ),
    (
        "state",
        110.0,
        Derived,
        "in the case shown: ok, slack, or over its compression limit",
    ),
    ("description", 200.0, Yes, "what it is"),
];

pub(super) const SPAN_OBJECTS: &[Column] = &[
    ("on", 100.0, Derived, "its section, or its jumper"),
    (
        "span",
        45.0,
        Derived,
        "span of the section (1 = first; — on a jumper)",
    ),
    (
        "kind",
        110.0,
        Derived,
        "a bare point, a point with its object (body, tap clamp, spacer clamp or clamp, its library type), or a spread between two points",
    ),
    (
        "label",
        90.0,
        Yes,
        "label (a point's: relabelled, its spreads, spacers and taps follow)",
    ),
    (
        "at",
        110.0,
        Yes,
        "a point on a span: a fraction (0.25), a distance from the back structure (120 m) or a station as shown along the span's alignment (st. 1520 m: its start station and equations; one in a gap of the equations is refused); on a jumper: a fraction, a length along it (3 m along) or a distance from its from clamp (2.5 m); a spread: the point it starts at",
    ),
    ("end", 80.0, Yes, "a spread: the point it ends at"),
    (
        "load",
        70.0,
        Yes,
        "an object's weight, N (one object's when on each subconductor); a spread's load, N/m",
    ),
    (
        "shape",
        70.0,
        Yes,
        "an object's shape: point, sphere, cylinder, box or areas",
    ),
    (
        "size 1",
        60.0,
        Yes,
        "sphere and cylinder: diameter, m; box: along, m; areas: wind area, m²",
    ),
    (
        "size 2",
        60.0,
        Yes,
        "cylinder: length, m; box: across, m; areas: ice surface, m²",
    ),
    ("size 3", 60.0, Yes, "box: height, m"),
    (
        "axis",
        60.0,
        Yes,
        "a cylinder's axis: along (the wire), across (the line) or vertical",
    ),
    ("drag", 50.0, Yes, "drag coefficient (empty: 1)"),
    (
        "load on",
        70.0,
        Yes,
        "on the whole bundle (bundle, empty) or on each subconductor (each): a spread's load, or an object's weight, ice and wind — one on each subconductor, drawn on each",
    ),
];

pub(super) const LOAD_TYPES: &[Column] = &[
    ("id", 120.0, New, "unique id"),
    (
        "source",
        70.0,
        Derived,
        "shipped template, or the project's own (a template changed here becomes the project's)",
    ),
    ("name", 150.0, Yes, "name shown"),
    (
        "kind",
        90.0,
        Yes,
        "body, tap clamp (a jumper starts there), spacer clamp (an interphase spacer's end), \
         clamp (either) or spread",
    ),
    (
        "weight N",
        70.0,
        Yes,
        "a body's or a clamp's weight (one object's when on each subconductor)",
    ),
    ("shape", 70.0, Yes, "point, sphere, cylinder, box or areas"),
    (
        "size 1",
        60.0,
        Yes,
        "sphere and cylinder: diameter, m; box: along, m; areas: wind area, m²",
    ),
    (
        "size 2",
        60.0,
        Yes,
        "cylinder: length, m; box: across, m; areas: ice surface, m²",
    ),
    ("size 3", 60.0, Yes, "box: height, m"),
    (
        "axis",
        60.0,
        Yes,
        "a cylinder's axis: along, across or vertical",
    ),
    ("drag", 50.0, Yes, "drag coefficient (empty: 1)"),
    (
        "clamp length m",
        90.0,
        Yes,
        "a clamp's length along the wire",
    ),
    ("load N/m", 70.0, Yes, "a spread type's load"),
    ("description", 200.0, Yes, "what it is"),
    (
        "load on",
        70.0,
        Yes,
        "on the whole bundle (bundle, empty) or on each subconductor (each): a spread's load, or a \
         body's or clamp's weight, ice and wind — one on each subconductor, drawn on each",
    ),
];

pub(super) const JUMPERS: &[Column] = &[
    ("id", 110.0, Yes, "unique id"),
    ("from", 150.0, Yes, "structure set:phase"),
    ("to", 150.0, Yes, "structure set:phase"),
    (
        "cable",
        170.0,
        Yes,
        "wire type id (new rows, empty: the section's at from)",
    ),
    ("length m", 75.0, Yes, "length (or give a sag)"),
    ("sag m", 65.0, Yes, "sag (or give a length)"),
    ("temp °C", 65.0, Yes, "temperature of the length or sag"),
    ("bundle", 60.0, Yes, "subconductors (empty: its section's)"),
    (
        "spacing m",
        70.0,
        Yes,
        "subconductor spacing (empty: its section's)",
    ),
    (
        "EI N·m²",
        70.0,
        Yes,
        "bending stiffness (empty: estimated from the wire type with the factor; 0: hinged ends)",
    ),
    (
        "EI factor",
        65.0,
        Yes,
        "estimated EI: this share of the wire's solid-bar stiffness, 0–1 (empty: its route's, else the line's default)",
    ),
    (
        "angle from °",
        75.0,
        Yes,
        "leaves the clamp at from at this angle from its tension string, turned towards the load (empty: its route's, else the line's default)",
    ),
    (
        "angle to °",
        75.0,
        Yes,
        "leaves the clamp at to at this angle from its tension string, turned towards the load (empty: its route's, else the line's default)",
    ),
    (
        "rigid",
        50.0,
        Yes,
        "yes: a rigid jumper (tube or bar), straight between its clamps — no length or sag",
    ),
    (
        "helping strings",
        200.0,
        Derived,
        "the suspension strings and posts holding it, in order: structure, wire point, where along (share of the length), clamp length (edit them in the jumper's Edit form)",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
];

pub(super) const SYSTEMS: &[Column] = &[
    (
        "id",
        160.0,
        Yes,
        "unique id (renaming: the sections follow)",
    ),
    ("name", 200.0, Yes, "name"),
    ("kind", 50.0, Yes, "AC or DC"),
    ("kV", 70.0, Yes, "nominal voltage"),
    (
        "max kV",
        70.0,
        Yes,
        "highest operating voltage, kV between phases (DC: pole to earth), at least the nominal; empty: not given. Your value: none is filled in. Used by the electric field and the conductor surface gradient (Checks › Fields): with it they are computed at this voltage; without it at the nominal, which gives a lower field and is said as not on the safe side in their results. No other check reads it today",
    ),
    (
        "insulation",
        80.0,
        Yes,
        "insulation level of the system: high or low; empty: high (the default, shown grey). The line's own value (not a plugin's column). Read by the internal clearances (Checks › Internal clearances): a rule with the condition insulation low or high applies only to the conductors of the systems of that level, so a system's level decides which rule's distance its conductors are measured against; rules without the condition take every conductor. No other check reads it, and no values of a standard are attached to it",
    ),
    ("Hz", 60.0, Yes, "frequency (AC; empty: none)"),
    (
        "phases",
        160.0,
        Yes,
        "phase labels, e.g. L1 L2 L3 (angles kept by position)",
    ),
    (
        "line codes",
        110.0,
        Yes,
        "how each phase is drawn when wires are coloured by system, in the order of the phases, separated by spaces: - solid, else its dots and dashes repeated (e.g. - .- .--); empty: by place",
    ),
    (
        "colour",
        100.0,
        Yes,
        "display colour #rrggbb when wires are coloured by system (Project › Sections › Display options); empty: by its place",
    ),
    ("sections", 70.0, Derived, "sections given this system"),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
    (
        "owner",
        120.0,
        Yes,
        "who owns it (free text; the phase plan's table of circuits)",
    ),
    (
        "number",
        90.0,
        Yes,
        "its number in the owner's register (free text; the phase plan's table of circuits)",
    ),
    (
        "A",
        70.0,
        Yes,
        "operating current, A rms in each phase (shared by a bundle's subconductors; empty: none): its circuits' current by default in Checks › Thermal rating (the temperature at a current, the clearance at it) and in the Magnetic field, where a current typed there overrides it",
    ),
];

pub(super) const ALIGNMENTS: &[Column] = &[
    (
        "alignment",
        120.0,
        Yes,
        "unique id (renaming: nothing else changes)",
    ),
    ("name", 140.0, Yes, "display name"),
    (
        "route",
        120.0,
        Yes,
        "the route it belongs to (one; required — none yet: create one above)",
    ),
    (
        "#",
        45.0,
        Yes,
        "order of the alignments (along their routes); 3.5 goes between 3 and 4",
    ),
    (
        "points",
        60.0,
        Derived,
        "its points (Alignment points table)",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
    (
        "start station",
        100.0,
        Yes,
        "the station of its first point, m (1250 or 1+250; empty: 0): every station shown and typed along it starts there",
    ),
    (
        "station equations",
        200.0,
        Yes,
        "breaks in its stationing, back = ahead, in order along it: 1250 = 1300; 2000 = 1900 (where the station shown reaches 1250 it goes on from 1300)",
    ),
];

pub(super) const POINTS: &[Column] = &[
    (
        "alignment",
        120.0,
        Yes,
        "the alignment of this row (a point on several has a row on each); another moves it there, none takes it off (it stays)",
    ),
    (
        "#",
        45.0,
        Yes,
        "its place on that alignment; 3.5 goes between 3 and 4",
    ),
    (
        "point",
        70.0,
        New,
        "its id; a new row with an existing id puts that point on the alignment too (shared: a junction)",
    ),
    ("E", 110.0, Yes, "easting, m"),
    ("N", 110.0, Yes, "northing, m"),
    ("z", 80.0, Yes, "height, m"),
    (
        "structure",
        120.0,
        Yes,
        "tied under this structure (it follows it); empty: free",
    ),
    (
        "also on",
        140.0,
        Derived,
        "the other alignments it is on, with its place there",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
];

pub(super) const ROUTES: &[Column] = &[
    (
        "route",
        120.0,
        Yes,
        "unique id (renaming: its alignments and structures follow)",
    ),
    ("name", 160.0, Yes, "display name"),
    (
        "alignments",
        200.0,
        Derived,
        "its alignments, in order (Alignments table: their route)",
    ),
    ("structures", 80.0, Derived, "structures on it"),
    ("sections", 70.0, Derived, "sections on it"),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
];

pub(super) const CIRCUIT_LIST: &[Column] = &[
    (
        "id",
        110.0,
        Yes,
        "unique id (--circuits takes it or the name)",
    ),
    (
        "name",
        140.0,
        Yes,
        "unique name, what its sections give (renaming: they follow). Circuits are not merged: they become one only when connected (a jumper, a wire strung through)",
    ),
    (
        "system",
        110.0,
        Yes,
        "the electrical system its conductor paths are of (empty: not said); a path of another system is refused",
    ),
    (
        "members",
        200.0,
        Yes,
        "its conductor paths, each by its first section (as the Conductor paths table); a section typed takes its whole path. A path in another circuit: take it out there in the same Apply, or use Assign to circuit in Properties. Two paths of one phase that are not connected are refused",
    ),
    ("phases", 90.0, Derived, "its conductor paths' phases"),
    ("sections", 200.0, Derived, "its sections"),
    (
        "notes",
        260.0,
        Derived,
        "no conductor path (allowed), or what contradicts the connections (files written before)",
    ),
    (
        "description",
        220.0,
        Yes,
        "what it is, in words (free text)",
    ),
];

pub(super) const CIRCUITS: &[Column] = &[
    (
        "path",
        70.0,
        Derived,
        "one per conductor path: sections joined by jumpers or a shared attachment (counted from the connections)",
    ),
    (
        "circuit",
        110.0,
        Yes,
        "the name of the circuit it is in, for all its sections (\"mixed: …\" when they differ; empty: none). A new name makes a circuit (Circuits table); a circuit's other path of the same phase, not connected, is refused",
    ),
    (
        "phase",
        70.0,
        Yes,
        "phase label, for all its sections (\"mixed: …\" when they differ)",
    ),
    (
        "system",
        110.0,
        Yes,
        "electrical system, for all its sections (empty: earthed)",
    ),
    (
        "starts",
        150.0,
        Yes,
        "its ends that are starts (power flows in): tick them; at least one start and one end; ⬌ swaps starts and ends",
    ),
    (
        "ends",
        200.0,
        Derived,
        "its other ends (power flows out), along it; a conductor path with taps has several",
    ),
    ("sections", 240.0, Derived, "its sections, from its starts"),
    ("jumpers", 200.0, Derived, "its jumpers, from its starts"),
    (
        "colour",
        100.0,
        Yes,
        "display colour #rrggbb for all its sections (and its jumpers with their own colour); empty: their phases' (\"mixed: …\" when they differ)",
    ),
];

// Columns of the weather case table (as in the criteria tables of other
// line design programs: name, then the unit; every row the same widths).
pub(super) const W_ORDER: usize = 0;
pub(super) const W_NAME: usize = 1;
pub(super) const W_DESCRIPTION: usize = 2;
pub(super) const W_TAGS: usize = 3;
pub(super) const W_Q: usize = 4;
pub(crate) const W_VELOCITY: usize = 5;
pub(super) const W_PRESSURE: usize = 6;
pub(super) const W_ICE: usize = 7;
pub(super) const W_ICE_DENSITY: usize = 8;
pub(super) const W_ICE_LOAD: usize = 9;
pub(super) const W_TEMP: usize = 10;
pub(super) const W_AMBIENT: usize = 11;
pub(super) const W_DIRECTION: usize = 12;
pub(super) const W_ICE_LOAD_MIN: usize = 13;

pub(super) const WEATHER: &[Column] = &[
    (
        "#\n ",
        40.0,
        Yes,
        "order in the file; 2.5 goes between 2 and 3",
    ),
    ("Name\n ", 170.0, Yes, "unique name"),
    ("Description\n ", 190.0, Yes, "free text"),
    (
        "Tags\n ",
        130.0,
        Yes,
        "comma separated, e.g. clearance, loads",
    ),
    (
        "Air density factor\nPa/(m/s)²",
        120.0,
        Yes,
        "Q: the wind pressure of a velocity V is Q·V² (empty: 0.613, air at 15 °C at sea level)",
    ),
    (
        "Wind velocity\nm/s",
        95.0,
        Yes,
        "V = √(P / Q); typed in, the pressure becomes Q·V²",
    ),
    (
        "Wind pressure\nPa",
        95.0,
        Yes,
        "on the projected (iced) diameter; what the loads use",
    ),
    (
        "Ice thickness\nmm",
        95.0,
        Yes,
        "radial ice thickness (0: none)",
    ),
    (
        "Ice density\nkg/m³",
        90.0,
        Yes,
        "empty: glaze ice (913) with a thickness; with a load: the iced diameter for the wind",
    ),
    (
        "Ice load\nN/m",
        80.0,
        Yes,
        "or: ice load per length (instead of a thickness; empty: none)",
    ),
    ("Wire temp\n°C", 80.0, Yes, "wire temperature"),
    (
        "Ambient temp\n°C",
        90.0,
        Yes,
        "air temperature, for ratings (empty: not given)",
    ),
    (
        "Wind direction\n° from",
        100.0,
        Yes,
        "where the wind comes from, relative to the line: 0 ahead, 90 right, 180 behind, 270 left \
         (clockwise; or ahead, right, back, left). Empty, 90 or 270: across, every span the full \
         pressure (drawn as given: without a direction from the right, 90°; the other side \
         is a case of its own)",
    ),
    (
        "Least local ice\nN/m",
        100.0,
        Yes,
        "with an ice load: a local ice factor below 1 (a structure's or a span's) never takes the \
         load under this, e.g. a design code's minimum. Empty: no limit",
    ),
];
