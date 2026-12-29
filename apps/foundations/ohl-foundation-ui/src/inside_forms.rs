// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a foundation has inside, as the panel asks for it: how the leg is
//! held in the concrete, and the reinforcement
//! ([`ohl_foundation_model::steel`]). Every field may stay empty: what is not
//! given is said, never filled in.

use ohl_foundation_model::foundation::PAIRS_SINCE_VERSION;
use ohl_foundation_model::{laps, parts, steel};

use crate::forms::{
    Either, Field, GPA, KG_M3, Kind, MM, MM2, MPA, NOT_GIVEN, Part, Rows, Same, Sub, open,
};

const fn mm(key: &'static str, label: &'static str, help: &'static str) -> Part {
    Part::One(open(key, label, Kind::Quantity(&MM), NOT_GIVEN, help))
}

const fn number(key: &'static str, label: &'static str, help: &'static str) -> Part {
    Part::One(open(key, label, Kind::Number, NOT_GIVEN, help))
}

const fn size(key: &'static str, label: &'static str, help: &'static str) -> Field {
    open(key, label, Kind::Quantity(&MM), NOT_GIVEN, help)
}

const fn count(key: &'static str, label: &'static str, help: &'static str) -> Field {
    open(key, label, Kind::Number, NOT_GIVEN, help)
}

const fn table(
    key: &'static str,
    title: &'static str,
    help: &'static str,
    inline: bool,
    parts: &'static [Part],
) -> Part {
    Part::Sub(Sub {
        key,
        title,
        help,
        inline,
        parts,
    })
}

/// The name of an entry of the library of foundation parts.
pub(crate) const fn entry(help: &'static str) -> Part {
    Part::One(open("entry", "Entry", Kind::Text, "none", help))
}

const STEEL_ENTRY: Part = entry(
    "A reinforcing steel of the library of foundation parts, by its id: its grade and strengths \
     count here where none is typed below",
);
const MATERIAL: Part = Part::One(open(
    "material",
    "Its steel",
    Kind::Text,
    "none",
    "A material of the cross-section library, by its id: its yield strength counts here where none \
     is typed below",
));
const GRADE: Part = Part::One(open(
    "grade",
    "Grade of the steel",
    Kind::Text,
    NOT_GIVEN,
    "In words, as in the list of bars. The calculation does not read it",
));
/// Read by a design code's plugin and, of a cleat, by the calculation.
const fn strength(key: &'static str, label: &'static str, help: &'static str) -> Part {
    Part::One(open(key, label, Kind::Quantity(&MPA), NOT_GIVEN, help))
}

const YIELD: Part = strength(
    "yield_strength",
    "Yield strength",
    "As the grade's document says or as tested. It goes to a design code's plugin; the calculation \
     does not read it",
);
/// Of bars.
const BREAKS: Part = strength(
    "tensile_strength",
    "Tensile strength",
    "Where the bars break. For a design code's plugin; the calculation does not read it",
);
/// Of a small plate.
const ITS_YIELD: Part = strength(
    "yield_strength",
    "Yield strength",
    "Of its steel, for a design code's plugin; the calculation does not read it",
);
const TENSILE: Part = strength(
    "tensile_strength",
    "Tensile strength",
    "Where the bolts break. For a design code's plugin; the calculation does not read it",
);
const COVER: Part = mm(
    "cover",
    "Cover",
    "Concrete over the outermost bar, the links where there are some",
);
const LAP: Part = mm(
    "lap",
    "To close it",
    "Hooks or a lap: the length of bar more than once round. Not given: not counted, and said",
);

/// What is said of laps along the bars.
const PIECE: Part = mm(
    "piece",
    "Longest piece",
    "The longest a bar is in one piece, as it is delivered or can be laid. Longer ones are lapped. \
     Not given: every bar is calculated in one piece from end to end, NOT ON THE SAFE SIDE where \
     it is lapped",
);
const PIECE_LAP: Part = mm(
    "piece_lap",
    "Lap of two pieces",
    "How far two pieces of a bar lie beside each other. The bond needed there is calculated where \
     the bar pulls most; how long a lap must be a design code says. Its length is added to what \
     the foundation takes",
);

/// What the steel starts with in a new foundation: its usual density, a
/// physical value, no standard's limit. Written into the file, to be seen
/// and changed; a file without it stays as it is.
pub(crate) const USUAL_DENSITY: (&str, &str) = ("steel.density", "7850 kg/m3");

/// The steel of all.
pub(crate) const STEEL: Part = table(
    "steel",
    "Steel",
    "Of the bars, plates and bolts",
    false,
    &[
        Part::One(open(
            "density",
            "Density",
            Kind::Quantity(&KG_M3),
            NOT_GIVEN,
            "For their weight. A new foundation starts with 7850 kg/m3, the usual density of \
             steel; change it where yours differs. A profile of the section library has its own \
             there. Not given: lengths and no weights",
        )),
        Part::One(open(
            "elasticity",
            "Modulus of elasticity",
            Kind::Quantity(&GPA),
            NOT_GIVEN,
            "With the concrete's it says how a base plate that opens on one side shares its load \
             between its bolts and the concrete. Not given: such a load case has no answer",
        )),
    ],
);

/// The leg set in the concrete.
pub(crate) const STUB: Part = table(
    "stub",
    "Stub of the leg",
    "The leg goes on into the concrete. What it bears by: cleats bolted on its flanges, a plate at \
     its end. It starts where the structure's foot is, on the line of the leg",
    false,
    &[
        Part::One(open(
            "section",
            "Profile",
            Kind::Text,
            "the leg's own",
            "Its name in the section library. Not given: the leg's own profile, read from the \
             structure",
        )),
        mm(
            "length",
            "Length in the concrete",
            "Along the stub, from the top of the chimney to its end",
        ),
        Part::One(open(
            "follows",
            "It goes",
            Kind::Choice(&[
                ("leg", "on with the leg's slope"),
                ("upright", "straight down"),
            ]),
            NOT_GIVEN,
            "On with the slope of the leg above it, or bent at the top and straight down",
        )),
        table(
            "end_plate",
            "Plate at its end",
            "Across the end of the stub",
            true,
            &[
                mm("length", "Along the line", "Its side along the line"),
                mm("width", "Across the line", "Its side across the line"),
                mm("thickness", "Thickness", "Of the plate"),
                MATERIAL,
                ITS_YIELD,
            ],
        ),
        Part::One(open(
            "bond",
            "Bond counted on",
            Kind::Quantity(&MPA),
            "none",
            "What the concrete holds on the stub's sides, taken off the leg's force before the \
             cleats and the plate get the rest. Not given: they carry all of it, which is the \
             safe side: bond breaks before cleats have moved enough to bear",
        )),
        strength(
            "yield_strength",
            "Yield strength",
            "Of the stub, for a design code's plugin; the calculation does not read it",
        ),
        Part::Rows(Rows {
            key: "cleat",
            title: "Cleats",
            one: "cleat",
            help: "Short angles bolted on the stub's flanges: one leg flat on the flange, its \
                   longer one, pointing up; the other stands out and bears on the concrete",
            parts: CLEAT,
        }),
    ],
);

const CLEAT: &[Part] = &[
    Part::One(open(
        "section",
        "Profile",
        Kind::Text,
        NOT_GIVEN,
        "The name of an angle in the section library",
    )),
    mm(
        "length",
        "Length",
        "Along the flange it is on; its middle on the middle of the flange",
    ),
    Part::One(open(
        "on",
        "On the flange",
        Kind::Choice(&[
            ("both", "both, one on each"),
            ("along", "along the line"),
            ("across", "across the line"),
        ]),
        NOT_GIVEN,
        "The flange of the stub that lies along the line, the one across it, or one cleat on each",
    )),
    mm(
        "depth",
        "Depth",
        "Of the underside of its leg that stands out, below the top of the concrete, along the stub",
    ),
    Part::One(open(
        "number",
        "Below each other",
        Kind::Number,
        "1",
        "How many alike below each other",
    )),
    mm(
        "spacing",
        "Spacing",
        "From one to the next below it. Only for more than one",
    ),
    number(
        "bolts",
        "Bolts in each",
        "Beside each other, evenly along the cleat",
    ),
    Part::One(open(
        "bolt",
        "Which bolts",
        Kind::Text,
        "none",
        "A bolt of the structures' bolt library, by its id: its diameter, grade and strengths count \
         here where none is typed below",
    )),
    mm("bolt_diameter", "Their diameter", "Of the shank"),
    Part::One(open(
        "bolt_grade",
        "Their grade",
        Kind::Text,
        NOT_GIVEN,
        "In words, 8.8. The calculation does not read it",
    )),
    strength(
        "bolt_yield_strength",
        "Yield strength of the bolts",
        "For a design code's plugin; the calculation does not read it",
    ),
    strength(
        "bolt_tensile_strength",
        "Tensile strength of the bolts",
        "Where they break. For a design code's plugin; the calculation does not read it",
    ),
    strength(
        "yield_strength",
        "Yield strength of the cleat",
        "How much of its leg that stands out presses is found with it. Not given: that of the \
         section library",
    ),
];

/// A plate on anchor bolts.
pub(crate) const BASE_PLATE: Part = table(
    "base_plate",
    "Base plate",
    "A plate on anchor bolts, on grout over the top of the concrete, the structure's foot in its \
     middle",
    false,
    &[
        Part::Either(Either {
            label: "Plate",
            help: "Rectangular, its sides along and across the line, or round",
            options: &[
                (
                    "rectangular",
                    &[
                        size("length", "Along the line", "Its side along the line"),
                        size("width", "Across the line", "Its side across the line"),
                    ],
                ),
                (
                    "round",
                    &[size("diameter", "Diameter", "Of the round plate")],
                ),
            ],
        }),
        mm("thickness", "Thickness", "Of the plate"),
        MATERIAL,
        YIELD,
        Part::One(open(
            "grout",
            "Grout under it",
            Kind::Quantity(&MM),
            "none",
            "Its thickness between the concrete and the plate",
        )),
        table(
            "bolts",
            "Anchor bolts",
            "Upright in the concrete, all alike",
            false,
            BOLTS,
        ),
        table(
            "shear_key",
            "Shear key",
            "A block of steel under the plate, down into the concrete, against a push aside",
            true,
            &[
                mm("length", "Along the line", "Its side along the line"),
                mm("width", "Across the line", "Its side across the line"),
                mm(
                    "depth",
                    "In the concrete",
                    "Down from the top of the concrete",
                ),
                MATERIAL,
                ITS_YIELD,
            ],
        ),
    ],
);

const BOLTS: &[Part] = &[
    Part::Either(Either {
        label: "Where",
        help: "Evenly on a circle; in rows round the edge of a rectangle; or one by one",
        options: &[
            (
                "in rows",
                &[
                    count(
                        "along",
                        "Number along the line",
                        "On each side along the line",
                    ),
                    count(
                        "across",
                        "Number across the line",
                        "On each side across the line. 2 and 2: one in each corner. Only the edge \
                         of the rectangle has bolts",
                    ),
                    size(
                        "spacing_along",
                        "Spacing along the line",
                        "From one to the next, middle to middle",
                    ),
                    size(
                        "spacing_across",
                        "Spacing across the line",
                        "From one to the next, middle to middle",
                    ),
                ],
            ),
            (
                "on a circle",
                &[
                    count(
                        "number",
                        "Number",
                        "Evenly round the circle, none ahead of it",
                    ),
                    size("circle", "Diameter of the circle", "Middle to middle"),
                ],
            ),
            (
                "one by one",
                &[open(
                    "at",
                    "Bolts",
                    Kind::Heads(&MM),
                    NOT_GIVEN,
                    "From the middle of the plate: across the line, then along it, in mm; one \
                     after the other with a semicolon between: 140, 140; 140, -140. Under the leg \
                     ahead on the right, mirrored under the others",
                )],
            ),
        ],
    }),
    entry(
        "An anchor bolt of the library of foundation parts, by its id: its measures, strengths and \
         end count here where none is typed below",
    ),
    mm("diameter", "Diameter", "Of the bolt in the concrete"),
    Part::One(open(
        "thread_area",
        "Area in the thread",
        Kind::Quantity(&MM2),
        "0.6 of the shank",
        "The area that carries in the bolt's thread, as its data sheet or its standard says. Not \
         given: 0.6 of the shank's area, that at the root of a coarse thread, on the safe side",
    )),
    GRADE,
    YIELD,
    TENSILE,
    mm(
        "length",
        "Length in the concrete",
        "From the top of the concrete to the end",
    ),
    Part::One(open(
        "end",
        "Held at the end by",
        Kind::Choice(&[("plate", "a plate"), ("nut", "a nut"), ("hook", "a hook")]),
        NOT_GIVEN,
        "What the bolt pulls on the concrete with",
    )),
    mm(
        "end_size",
        "Size of the end",
        "The side of the plate, the width of the nut across its flats, or the length of the hook",
    ),
    mm(
        "end_thickness",
        "Thickness of the end",
        "Of the plate, or the height of the nut",
    ),
];

const BEND_RADIUS: Part = Part::One(open(
    "bend_radius",
    "Radius of the bends",
    Kind::Quantity(&MM),
    "sharp corners",
    "Inside every bend and hook of these bars. Not given: drawn and counted sharp in their corners, \
     a little too long, and no hooks",
));

const fn turn(key: &'static str) -> Part {
    Part::One(open(
        key,
        "Turned",
        Kind::Choice(&[
            ("bend", "square to the bar: a bend"),
            ("hook", "back beside itself: a hook"),
        ]),
        "a bend",
        "What the bent end is. A hook goes round half a circle: it needs the radius of the bends",
    ))
}

const LINKS: Part = table(
    "links",
    "Links",
    "Round the bars, all alike",
    true,
    &[
        mm("diameter", "Diameter", "Of the bar"),
        mm(
            "spacing",
            "Spacing",
            "At most, from one to the next: as many as keep it, evenly",
        ),
        LAP,
    ],
);

const UPRIGHT: Part = number(
    "number",
    "Upright bars",
    "Evenly round it. Round a square 4, 8, 12, \u{2026}: one in each corner and as many on \
         every side",
);
const UPRIGHT_DIAMETER: Part = mm("diameter", "Their diameter", "Of the upright bars");

/// What the tool Set bars asks for.
pub(crate) const SET_CAGE: &[Part] = &[COVER, UPRIGHT, UPRIGHT_DIAMETER, STEEL_ENTRY, GRADE, LINKS];

const CAGE: &[Part] = &[
    COVER,
    STEEL_ENTRY,
    GRADE,
    YIELD,
    BREAKS,
    UPRIGHT,
    UPRIGHT_DIAMETER,
    Part::One(open(
        "into_pad",
        "Into the pad",
        Kind::Quantity(&MM),
        "down to its lower bars",
        "How far the upright bars go below the top of the pad. Not given: they stand on the pad's \
         lower bars",
    )),
    Part::One(open(
        "foot",
        "Bent end at the bottom",
        Kind::Quantity(&MM),
        "none",
        "The length of the end bent level, pointing outwards",
    )),
    Part::One(open(
        "head",
        "Bent end at the top",
        Kind::Quantity(&MM),
        "none",
        "Its length from the last corner, pointing inwards. It holds the bars where they take over \
         from the stub or the anchor bolts",
    )),
    turn("head_as"),
    Part::One(open(
        "lap",
        "Starter bars, up beside them",
        Kind::Quantity(&MM),
        "none: the bars go into the pad",
        "Bars as thick are cast into the pad and stand out of it so far, inside the upright bars, \
         which start on the pad",
    )),
    PIECE,
    PIECE_LAP,
    BEND_RADIUS,
    LINKS,
];

/// The bars of a chimney.
pub(crate) const CHIMNEY_BARS: Part = table(
    "chimney_bars",
    "Bars of the chimney",
    "Upright bars round it, and links round them. The upright ones end one cover below the top",
    false,
    CAGE,
);

/// The bars of a block.
pub(crate) const BLOCK_BARS: Part = table(
    "bars",
    "Bars of the block",
    "Upright bars round it, and links round them. The upright ones end one cover below the top and \
     above the underside",
    false,
    CAGE,
);

const MAT: &[Part] = &[
    mm("diameter", "Diameter", "Of the bar"),
    Part::Either(Either {
        label: "How many",
        help: "By their spacing, or by their number; spread evenly over the pad less its cover",
        options: &[
            (
                "spacing",
                &[size(
                    "spacing",
                    "Spacing",
                    "At most, from one to the next: as many as keep it, evenly",
                )],
            ),
            (
                "number",
                &[count("number", "Number", "Of bars beside each other")],
            ),
        ],
    }),
    Part::One(open(
        "bent",
        "Bent ends",
        Kind::Quantity(&MM),
        "none",
        "The length of both ends bent into the pad: up from the lower bars, down from the upper \
         ones; from the last corner",
    )),
    turn("bent_as"),
];

const PAD_COVER: Part = mm(
    "cover",
    "Cover",
    "Concrete over the bars next to the face, below, above and on the sides",
);
const BELOW_ALONG: Part = table(
    "below_along",
    "Below, along the line",
    "The lower bars that run along the line",
    true,
    MAT,
);
const BELOW_ACROSS: Part = table(
    "below_across",
    "Below, across the line",
    "The lower bars that run across the line",
    true,
    MAT,
);
const ABOVE_ALONG: Part = table(
    "above_along",
    "Above, along the line",
    "The upper bars that run along the line",
    true,
    MAT,
);
const ABOVE_ACROSS: Part = table(
    "above_across",
    "Above, across the line",
    "The upper bars that run across the line",
    true,
    MAT,
);

/// What the tool Set bars asks for in the pad's lower half.
pub(crate) const SET_BELOW: &[Part] = &[
    PAD_COVER,
    STEEL_ENTRY,
    GRADE,
    BELOW_ALONG,
    BELOW_ACROSS,
    Part::Same(&[Same {
        label: "Across as along",
        help: "The bars across the line like those along it",
        pairs: &[("below_along", "below_across")],
    }]),
];
/// And in its upper half.
pub(crate) const SET_ABOVE: &[Part] = &[
    PAD_COVER,
    STEEL_ENTRY,
    GRADE,
    ABOVE_ALONG,
    ABOVE_ACROSS,
    Part::Same(&[
        Same {
            label: "Across as along",
            help: "The bars across the line like those along it",
            pairs: &[("above_along", "above_across")],
        },
        Same {
            label: "Above as below",
            help: "The upper bars like the lower ones",
            pairs: &[
                ("below_along", "above_along"),
                ("below_across", "above_across"),
            ],
        },
    ]),
];

/// The bars of a pad or a slab.
pub(crate) const PAD_BARS: Part = table(
    "pad_bars",
    "Bars of the pad",
    "In four layers: below and above, along and across the line. Give one and copy it to the \
     others",
    false,
    &[
        PAD_COVER,
        STEEL_ENTRY,
        GRADE,
        YIELD,
        BREAKS,
        Part::One(open(
            "outside",
            "Next to the face",
            Kind::Choice(&[
                ("along", "the bars along the line"),
                ("across", "the bars across the line"),
            ]),
            "the bars along the line",
            "Which of two layers has only the cover over it; the other lies inside it",
        )),
        PIECE,
        PIECE_LAP,
        BEND_RADIUS,
        BELOW_ALONG,
        BELOW_ACROSS,
        ABOVE_ALONG,
        ABOVE_ACROSS,
        Part::Same(&[
            Same {
                label: "Across as along",
                help: "The bars across the line like those along it, below and above",
                pairs: &[
                    ("below_along", "below_across"),
                    ("above_along", "above_across"),
                ],
            },
            Same {
                label: "Above as below",
                help: "The upper bars like the lower ones",
                pairs: &[
                    ("below_along", "above_along"),
                    ("below_across", "above_across"),
                ],
            },
        ]),
    ],
);

const ROW: &[Part] = &[
    number(
        "number",
        "Number",
        "Beside each other, one in each corner of the links",
    ),
    mm("diameter", "Diameter", "Of the bar"),
];

const INTO: Part = mm(
    "into",
    "Into the footings",
    "How far the bars go on at each end into the pad or the chimney",
);
const UPPER: Part = table("above", "Upper bars", "Along the beam", true, ROW);
const LOWER: Part = table("below", "Lower bars", "Along the beam", true, ROW);
const BELOW_AS_ABOVE: Part = Part::Same(&[Same {
    label: "Below as above",
    help: "The lower bars like the upper ones",
    pairs: &[("above", "below")],
}]);

/// What the tool Set bars asks for in the beams.
pub(crate) const SET_BEAMS: &[Part] = &[
    COVER,
    INTO,
    STEEL_ENTRY,
    GRADE,
    UPPER,
    LOWER,
    LINKS,
    BELOW_AS_ABOVE,
];

/// The bars of the beams between footings.
pub(crate) const BEAM_BARS: Part = table(
    "bars",
    "Bars of the beams",
    "Upper and lower bars along each beam, and links round them; all four beams alike",
    false,
    &[
        COVER,
        STEEL_ENTRY,
        GRADE,
        YIELD,
        BREAKS,
        INTO,
        Part::One(open(
            "bent",
            "Bent ends there",
            Kind::Quantity(&MM),
            "none",
            "The length of both ends of the bars, from the last corner: the upper ones bent down, \
             the lower ones up",
        )),
        PIECE,
        PIECE_LAP,
        turn("bent_as"),
        BEND_RADIUS,
        Part::One(open(
            "higher",
            "Lie over the others",
            Kind::Choice(&[
                ("along", "the bars of the beams along the line"),
                ("across", "the bars of the beams across the line"),
            ]),
            "none: all at the same height",
            "Where two beams meet, the bars of which lie over those of the other, above and \
             below; with none they run into each other there",
        )),
        UPPER,
        LOWER,
        LINKS,
        BELOW_AS_ABOVE,
    ],
);

/// The rings round the heads of micropiles.
pub(crate) const PILE_HEAD_BARS: Part = table(
    "pile_head_bars",
    "Rings round the heads of the micropiles",
    "Closed rings in the pad round the line of each pile, against its concrete bursting",
    false,
    &[
        STEEL_ENTRY,
        GRADE,
        YIELD,
        BREAKS,
        number("number", "Rings above each other", "Round each pile"),
        mm("diameter", "Diameter of the bar", "Of the ring's bar"),
        mm("ring", "Diameter of the ring", "To the middle of the bar"),
        mm(
            "first",
            "The lowest",
            "Above the underside of the pad, to the middle of the bar",
        ),
        mm("spacing", "Spacing", "From one to the next above it"),
        LAP,
    ],
);

/// Whether a part of these that is not there is offered in the table `t` at
/// `way` (none: it is none of these).
pub(crate) fn offered(way: &str, key: &str, t: &toml::Table) -> Option<bool> {
    let has = |k: &str| t.contains_key(k);
    Some(match (way, key) {
        ("", "steel") => steel::STEEL_TABLES
            .iter()
            .any(|w| crate::picked::at(t, w).is_some()),
        ("footing" | "slab", "stub") => !has("base_plate"),
        ("footing" | "slab", "base_plate") => !has("stub"),
        // (What is defined says it.)
        ("footing" | "slab", "anchorage") => has(key) || !(has("stub") || has("base_plate")),
        ("footing" | "slab", "pile_head_bars") => has("pile"),
        ("block", "base_plate") => !has("socket"),
        ("block", "socket") => !has("base_plate"),
        ("block.bars", "into_pad" | "lap") => has(key),
        ("footing.chimney_bars" | "slab.chimney_bars", "piece" | "piece_lap") => has(key),
        _ => return None,
    })
}

/// Raises the file's version where what it holds now needs it, and puts it back
/// where that is not there any more: a file without it stays as older programs
/// read it. `before`: the version it needed.
pub(crate) fn keep_version(d: &mut toml_edit::DocumentMut, before: u32) {
    let now = version_of(d);
    let version = d.get("version").and_then(toml_edit::Item::as_integer);
    let Some(version) = version.and_then(|v| u32::try_from(v).ok()) else {
        return;
    };
    if version < now || now < before && version == before {
        // (A version of a file always can be written where one stood.)
        let _ = crate::tree::set(d, "version", i64::from(now).into());
    }
}

/// The first version of a file that can hold what the text does.
pub(crate) fn version_of(d: &toml_edit::DocumentMut) -> u32 {
    let values: toml::Table = d.to_string().parse().unwrap_or_default();
    let has = |w: &&str| crate::picked::at(&values, w).is_some();
    if has(&"frame.ties") {
        PAIRS_SINCE_VERSION
    } else if laps::needs_version(&values) {
        laps::LAPS_SINCE_VERSION
    } else if parts::needs_version(&values) {
        parts::PARTS_SINCE_VERSION
    } else if steel::STEEL_TABLES.iter().any(has) {
        steel::STEEL_SINCE_VERSION
    } else if has(&"borders_within") {
        ohl_foundation_model::ground::BORDERS_SINCE_VERSION
    } else if has(&"surface") {
        // (Of a ground: along its fall.)
        ohl_foundation_model::ground::SURFACE_SINCE_VERSION
    } else {
        1
    }
}
