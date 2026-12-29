// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a foundation's file and a ground's hold, as the panel asks for it:
//! every key with its name, its help and what may be written there. The rules
//! a value has to keep are the model's (`problems`), not repeated here; a test
//! holds the keys against the model's own.

use ohl_core::units::{Angle, Area, Density, Force, ForcePerLength, Length, Stress};
use ohl_foundation_model::foundation::PAIRS_SINCE_VERSION;
use ohl_foundation_model::steel::STEEL_SINCE_VERSION;
use ohl_foundation_model::units::{BendingStiffness, ForcePerVolume};
use toml_edit::{Array, Value};

use crate::inside_forms as inside;

/// A quantity as it is typed: a number with a unit, or alone in the unit
/// that stands beside the field.
pub(crate) struct Unit {
    /// Written where a number comes alone.
    pub usual: &'static str,
    /// That of a number without a unit in a file.
    si: &'static str,
    read: fn(&str) -> Result<(), String>,
}

macro_rules! unit {
    ($name:ident, $quantity:ty, $usual:literal, $si:literal) => {
        pub(crate) const $name: Unit = Unit {
            usual: $usual,
            si: $si,
            read: |t| (t.parse::<$quantity>().map(|_| ())).map_err(|e| e.to_string()),
        };
    };
}

unit!(M, Length, "m", "m");
unit!(MM, Length, "mm", "m");
unit!(MM2, Area, "mm2", "m2");
unit!(DEG, Angle, "deg", "rad");
unit!(KG_M3, Density, "kg/m3", "kg/m3");
unit!(KPA, Stress, "kPa", "Pa");
unit!(MPA, Stress, "MPa", "Pa");
unit!(GPA, Stress, "GPa", "Pa");
unit!(KN, Force, "kN", "N");
unit!(KN_M, ForcePerLength, "kN/m", "N/m");
unit!(KN_M3, ForcePerVolume, "kN/m3", "N/m3");
unit!(MN_M3, ForcePerVolume, "MN/m3", "N/m3");
unit!(MN_M2, BendingStiffness, "MN m2", "N m2");

/// A length in m.
pub(crate) fn length() -> Kind {
    Kind::Quantity(&M)
}

/// A choice: what is written, and in words.
pub(crate) type Choice = (&'static str, &'static str);

/// What may be written at a key.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Text,
    Quantity(&'static Unit),
    Number,
    Choice(&'static [Choice]),
    /// Yes or no, in words.
    YesNo([&'static str; 2]),
    /// The heads of piles or bolts, two lengths each: "0.7 m, 0.7 m; 0.7 m,
    /// -0.7 m".
    Heads(&'static Unit),
    /// Points of a line, how far and how high: "-20 m, 8 m; 0 m, 0 m".
    Points(&'static Unit),
    /// So many numbers, and what they are, in words.
    Numbers(usize, &'static str),
    /// Numbers in a list, each in a field of its own.
    Each(&'static Each),
    /// Any number of them in a list: "10 mm, 12 mm".
    Several(&'static Unit),
}

/// Numbers in a list as they are shown one by one.
pub(crate) struct Each {
    /// Their names, with the unit they are shown in.
    pub names: &'static [&'static str],
    /// So many of that unit are one of the file's.
    pub times: f64,
}

impl Each {
    /// The numbers of `value` as they are shown.
    pub fn shown(&self, value: &toml::Value) -> Vec<String> {
        (value.as_array().into_iter().flatten())
            .map(|v| {
                let number = v.as_float().or(v.as_integer().map(|i| i as f64));
                // (What the unit makes of a tenth stays a tenth.)
                number.map_or_else(
                    || plain(v),
                    |n| ((n * self.times * 1e6).round() / 1e6).to_string(),
                )
            })
            .collect()
    }

    /// `all` as the file has them; the error names the one that does not
    /// read.
    pub fn read(&self, all: &[String]) -> Result<Value, String> {
        let one = |t: &String| match t.trim() {
            "" => Ok(0.0),
            t => ohl_core::units::parse_finite(t).map_err(|e| point(t, e)),
        };
        let all: Vec<f64> = all.iter().map(one).collect::<Result<_, _>>()?;
        let all = all.iter().map(|v| (v / self.times * 1e9).round() / 1e9);
        Ok(Array::from_iter(all).into())
    }
}

/// One key.
pub(crate) struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// What stands in the empty box; none: it is needed.
    pub without: Option<&'static str>,
    /// Whether it has an origin and a source of its own.
    pub given: bool,
}

/// One of several keys instead of each other.
pub(crate) struct Either {
    pub label: &'static str,
    pub help: &'static str,
    /// Each: its name and its keys (none: nothing is given).
    pub options: &'static [(&'static str, &'static [Field])],
}

/// A table in a table.
pub(crate) struct Sub {
    pub key: &'static str,
    pub title: &'static str,
    pub help: &'static str,
    /// Written in one line.
    pub inline: bool,
    pub parts: &'static [Part],
}

/// Rows of tables alike.
pub(crate) struct Rows {
    pub key: &'static str,
    pub title: &'static str,
    /// One of them.
    pub one: &'static str,
    pub help: &'static str,
    pub parts: &'static [Part],
}

/// What a table holds.
pub(crate) enum Part {
    One(Field),
    Either(Either),
    Sub(Sub),
    Rows(Rows),
    /// Buttons that make one of its tables like another.
    Same(&'static [Same]),
}

/// A button that makes tables like others beside them.
pub(crate) struct Same {
    pub label: &'static str,
    pub help: &'static str,
    /// From which to which.
    pub pairs: &'static [(&'static str, &'static str)],
}

pub(crate) const fn needed(
    key: &'static str,
    label: &'static str,
    kind: Kind,
    help: &'static str,
) -> Field {
    Field {
        key,
        label,
        help,
        kind,
        without: None,
        given: false,
    }
}

pub(crate) const fn open(
    key: &'static str,
    label: &'static str,
    kind: Kind,
    without: &'static str,
    help: &'static str,
) -> Field {
    Field {
        key,
        label,
        help,
        kind,
        without: Some(without),
        given: false,
    }
}

/// With its origin.
const fn given(f: Field) -> Field {
    Field { given: true, ..f }
}

pub(crate) const NOT_GIVEN: &str = "not given";

/// Where a value comes from, as the model has it.
pub(crate) const ORIGINS: &[Choice] = &[
    ("test", "test"),
    ("report", "ground report"),
    ("records", "records"),
    ("map", "map or another place"),
    ("typical", "typical value"),
    ("assumed", "assumed"),
];

/// What stands beside a value that has still to be confirmed.
pub(crate) const TO_CONFIRM: &str = "to be confirmed";

/// Whether a value of `origin` has still to be confirmed.
pub(crate) fn to_confirm(origin: &str) -> bool {
    matches!(origin, "map" | "typical" | "assumed")
}

/// An origin in words.
pub(crate) fn origin_words(origin: &str) -> &str {
    (ORIGINS.iter().find(|o| o.0 == origin)).map_or(origin, |o| o.1)
}

const ORIGIN_HELP: &str = "Where the values come from: a test at the site, a ground report, plans \
     or records of an existing foundation; a map, a typical value or an assumption have still to \
     be confirmed at the site and are marked so wherever they show";

const FORMAT: Field = open("format", "", Kind::Text, NOT_GIVEN, "");
const VERSION: Field = open("version", "", Kind::Number, NOT_GIVEN, "");

/// Keys no field is shown for: written by the program.
pub(crate) const UNSHOWN: [&str; 2] = ["format", "version"];

const ID: Field = needed(
    "id",
    "Id",
    Kind::Text,
    "A short name of its own (S12-pad): results and reports name it so",
);
const NAME: Field = open(
    "name",
    "Name",
    Kind::Text,
    NOT_GIVEN,
    "What it is, in words",
);

/// The shapes a foundation can have: its table and its name.
pub(crate) const SHAPES: [(&str, &str); 4] = [
    ("embedded", "Pole in the ground"),
    ("block", "Block"),
    ("footing", "Pad under each leg"),
    ("slab", "Slab under all legs"),
];

/// A foundation's file.
pub(crate) const FOUNDATION: &[Part] = &[
    Part::One(FORMAT),
    Part::One(VERSION),
    Part::One(ID),
    Part::One(NAME),
    Part::One(open(
        "source",
        "Drawing or record",
        Kind::Text,
        NOT_GIVEN,
        "What the measures are from",
    )),
    Part::Sub(Sub {
        key: "embedded",
        title: SHAPES[0].1,
        help: "A pole set in the ground itself, under a structure with one foot",
        inline: false,
        parts: EMBEDDED,
    }),
    Part::Sub(Sub {
        key: "block",
        title: SHAPES[1].1,
        help: "One block of concrete under a structure with one foot",
        inline: false,
        parts: BLOCK,
    }),
    Part::Sub(Sub {
        key: "footing",
        title: SHAPES[2].1,
        help: "A pad with a chimney under each leg of a pylon, all alike. The pit above the pad is \
               filled again",
        inline: false,
        parts: FOOTING,
    }),
    Part::Sub(Sub {
        key: "slab",
        title: SHAPES[3].1,
        help: "One pad under all four legs with a chimney under each, calculated as one stiff body",
        inline: false,
        parts: SLAB,
    }),
    Part::Sub(Sub {
        key: "frame",
        title: "Beams between the footings",
        help: "A beam along each side ties the four footings of a pylon to a closed frame, or two \
               beams tie them two by two, all alike. With feet as wide as the beams and on the \
               ground they bear by the beams alone. Not calculated together with micropiles yet",
        inline: false,
        parts: FRAME,
    }),
    Part::Sub(Sub {
        key: "concrete",
        title: "Concrete",
        help: "Of the block, pads, chimneys and slab",
        inline: false,
        parts: &[
            inside::entry(
                "A concrete of the library of foundation parts, by its id: its values count here \
                 where none is typed below",
            ),
            Part::One(open(
                "density",
                "Density",
                Kind::Quantity(&KG_M3),
                NOT_GIVEN,
                "With its reinforcement. Without it the weight of the foundation is not known, and \
                 the methods that need it say so",
            )),
            Part::One(open(
                "elasticity",
                "Modulus of elasticity",
                Kind::Quantity(&GPA),
                NOT_GIVEN,
                "With the steel's it says how a base plate that opens on one side shares its load \
                 between its bolts and the concrete. The beams of a frame have their own",
            )),
            Part::One(open(
                "strength",
                "Compressive strength",
                Kind::Quantity(&MPA),
                NOT_GIVEN,
                "On cylinders, as tested or as the class says. Only for the comparison of anchor \
                 bolts near a face with published tests; nothing else reads it",
            )),
            Part::One(open(
                "largest_aggregate",
                "Largest aggregate",
                Kind::Quantity(&MM),
                NOT_GIVEN,
                "The size of the largest stones. For a design code's plugin; the calculation does \
                 not read it",
            )),
            Part::One(open(
                "class",
                "Class",
                Kind::Text,
                NOT_GIVEN,
                "Words for a design code's plugin. The calculation does not read it",
            )),
        ],
    }),
    inside::STEEL,
];

const POLE_DEPTH: Field = needed(
    "depth",
    "Depth",
    Kind::Quantity(&M),
    "The pole's end below the surface",
);
const POLE_DIAMETER: Field = open(
    "diameter",
    "Diameter of the pole",
    Kind::Quantity(&M),
    "the structure's",
    "In the ground, the smallest where it changes. Not given: the structure's at its ground \
         line",
);
const HOLE: Field = open(
    "hole_diameter",
    "Diameter of the hole",
    Kind::Quantity(&M),
    "as the pole",
    "Not given: driven, or as wide as the pole",
);

const EMBEDDED: &[Part] = &[
    Part::One(POLE_DEPTH),
    Part::One(POLE_DIAMETER),
    Part::One(HOLE),
    Part::One(open(
        "fill",
        "Filled with",
        Kind::Choice(&[
            ("excavated", "the ground dug out, tamped"),
            ("gravel", "gravel or stones, tamped"),
            ("concrete", "concrete"),
        ]),
        NOT_GIVEN,
        "What the hole round the pole is filled with",
    )),
    Part::Rows(Rows {
        key: "bending_stiffness",
        title: "Bending stiffness of the pole",
        one: "depth",
        help: "The pole's own bending stiffness by depth, in a straight line between two depths; \
               one alone holds all the way, a depth given twice is a step. None: the structure's \
               at its ground line, where its pole has an elasticity",
        parts: &[
            Part::One(open(
                "at",
                "Depth",
                Kind::Quantity(&M),
                "0 m",
                "Below the surface. Not given: at the surface",
            )),
            Part::One(needed(
                "value",
                "Stiffness E\u{b7}I",
                Kind::Quantity(&MN_M2),
                "The modulus of elasticity times the second moment of area there",
            )),
        ],
    }),
];

const DEPTH_HELP: &str = "The underside below the surface";
const DEPTH: Field = needed("depth", "Depth", Kind::Quantity(&M), DEPTH_HELP);
const ABOVE: Field = open(
    "above_ground",
    "Above ground",
    Kind::Quantity(&M),
    "0 m",
    "How far the top stands above the surface. Not given: level with it",
);
const CONTACT: Field = open(
    "contact",
    "Its sides stand against",
    Kind::Choice(&[
        ("cast_against_ground", "the ground as it stands"),
        ("backfilled", "a pit filled again"),
    ]),
    NOT_GIVEN,
    "Concrete cast against undisturbed ground is held by more than one in a pit filled again. Not \
     given: said in the result",
);

const IN_PLAN: Either = Either {
    label: "In plan",
    help: "Rectangular, its sides along and across the line, or round",
    options: &[
        (
            "rectangular",
            &[
                needed(
                    "length",
                    "Along the line",
                    Kind::Quantity(&M),
                    "Its side along the line",
                ),
                needed(
                    "width",
                    "Across the line",
                    Kind::Quantity(&M),
                    "Its side across the line",
                ),
            ],
        ),
        (
            "round",
            &[needed(
                "diameter",
                "Diameter",
                Kind::Quantity(&M),
                "Of the round block",
            )],
        ),
    ],
};

const BLOCK: &[Part] = &[
    Part::Either(IN_PLAN),
    Part::One(DEPTH),
    Part::One(ABOVE),
    Part::One(CONTACT),
    Part::Sub(Sub {
        key: "socket",
        title: "Hole for the pole",
        help: "The hole in the block a pole stands in. Its concrete is not weighed",
        inline: true,
        parts: &[
            Part::One(needed(
                "depth",
                "Depth",
                Kind::Quantity(&M),
                "Below the top of the block",
            )),
            Part::One(needed(
                "diameter",
                "Diameter",
                Kind::Quantity(&M),
                "Of the hole",
            )),
        ],
    }),
    inside::BASE_PLATE,
    inside::BLOCK_BARS,
];

const LENGTH: Field = needed(
    "length",
    "Pad along the line",
    Kind::Quantity(&M),
    "The pad's side along the line",
);
const WIDTH: Field = needed(
    "width",
    "Pad across the line",
    Kind::Quantity(&M),
    "The pad's side across the line",
);
const PAD_HEIGHT: Field = needed(
    "pad_height",
    "Height of the pad",
    Kind::Quantity(&M),
    "Its concrete from the underside to its top",
);
const CHIMNEY: Either = Either {
    label: "Chimney",
    help: "What leads from the pad up to the leg: square or round",
    options: &[
        (
            "square",
            &[needed(
                "chimney_width",
                "Its side",
                Kind::Quantity(&M),
                "The side of the square chimney",
            )],
        ),
        (
            "round",
            &[needed(
                "chimney_diameter",
                "Its diameter",
                Kind::Quantity(&M),
                "Of the round chimney",
            )],
        ),
    ],
};
const ANCHORAGE: Field = open(
    "anchorage",
    "The leg is held by",
    Kind::Choice(&[
        ("stub", "a stub set in the concrete"),
        ("base_plate", "a base plate on anchor bolts"),
    ]),
    NOT_GIVEN,
    "The word alone, for a design code's plugin. Defined below, the stub or the base plate says it \
     itself. The anchorage is not calculated",
);
const FILL: Sub = Sub {
    key: "fill",
    title: "Fill of the pit",
    help: "The ground filled back above the pad. Without its own values the ground's beside are \
           taken, and the result says that this is not on the safe side",
    inline: false,
    parts: &[
        Part::One(needed(
            "origin",
            "Values from",
            Kind::Choice(ORIGINS),
            ORIGIN_HELP,
        )),
        Part::One(open(
            "source",
            "Document",
            Kind::Text,
            NOT_GIVEN,
            "The document they are in",
        )),
        Part::One(given(needed(
            "weight",
            "Weight",
            Kind::Quantity(&KN_M3),
            "Per volume, above the groundwater",
        ))),
        Part::One(given(open(
            "weight_saturated",
            "Weight, saturated",
            Kind::Quantity(&KN_M3),
            "as above the water",
            "Per volume, full of water, without buoyancy. Not given: as above the water, which is \
             less, on the safe side",
        ))),
        Part::One(given(needed(
            "friction_angle",
            "Angle of friction",
            Kind::Quantity(&DEG),
            "The effective one, \u{3c6}'",
        ))),
    ],
};
const PAD_CARRIES: Field = open(
    "pad_carries",
    "The ground under the pad",
    Kind::YesNo(["carries its share", "is not counted on"]),
    "carries its share",
    "Not counted on: the micropiles hold the whole load, for soft ground that settles away or a \
     pad on fill. Asks for micropiles",
);
const PILES: Rows = Rows {
    key: "pile",
    title: "Micropiles",
    one: "row",
    help: "Rows of piles alike under the pad: a drilled hole, a steel bar, a casing round its \
           upper part where there is one, grout. Written as they stand under the leg ahead on the \
           right, mirrored under the others. What the ground holds on them is the ground's bond \
           strength",
    parts: PILE,
};

const FOOTING: &[Part] = &[
    Part::One(LENGTH),
    Part::One(WIDTH),
    Part::One(PAD_HEIGHT),
    Part::Either(CHIMNEY),
    Part::One(DEPTH),
    Part::One(ABOVE),
    Part::One(CONTACT),
    Part::One(ANCHORAGE),
    Part::One(PAD_CARRIES),
    Part::Sub(FILL),
    Part::Rows(PILES),
    inside::STUB,
    inside::BASE_PLATE,
    inside::CHIMNEY_BARS,
    inside::PAD_BARS,
    inside::PILE_HEAD_BARS,
];

const SLAB: &[Part] = &[
    Part::One(LENGTH),
    Part::One(WIDTH),
    Part::One(PAD_HEIGHT),
    Part::Either(CHIMNEY),
    Part::One(DEPTH),
    Part::One(ABOVE),
    Part::One(CONTACT),
    Part::One(ANCHORAGE),
    Part::One(PAD_CARRIES),
    Part::Sub(FILL),
    Part::Rows(PILES),
    inside::STUB,
    inside::BASE_PLATE,
    inside::CHIMNEY_BARS,
    inside::PAD_BARS,
    inside::PILE_HEAD_BARS,
];

const TIES: Field = open(
    "ties",
    "The beams tie",
    Kind::Choice(&[
        ("all", "all four feet"),
        ("along", "the feet along the line, two by two"),
        ("across", "the feet across the line, two by two"),
    ]),
    "all four feet",
    "Two by two each pair stands by itself: nothing goes from one to the other, and a pair is \
     held against tipping sideways by the width of its beam alone",
);
const BEAM_WIDTH: Field = needed(
    "width",
    "Width of a beam",
    Kind::Quantity(&M),
    "No wider than the pads",
);
const BEAM_HEIGHT: Field = needed(
    "height",
    "Its height",
    Kind::Quantity(&M),
    "From its underside to its top",
);
const BEAM_UNDERSIDE: Field = needed(
    "underside",
    "Its underside",
    Kind::Quantity(&M),
    "Below the surface, no deeper than the pads",
);

const FRAME: &[Part] = &[
    Part::One(TIES),
    Part::One(BEAM_WIDTH),
    Part::One(BEAM_HEIGHT),
    Part::One(BEAM_UNDERSIDE),
    Part::One(needed(
        "on_ground",
        "The beams lie on",
        Kind::YesNo(["ground that carries", "a gap or soft fill"]),
        "Ground that carries takes part of the load, and has to stay there. Calculate the other \
         one too",
    )),
    Part::One(needed(
        "origin",
        "Values from",
        Kind::Choice(ORIGINS),
        ORIGIN_HELP,
    )),
    Part::One(open(
        "source",
        "Document",
        Kind::Text,
        NOT_GIVEN,
        "The document they are in",
    )),
    Part::One(given(open(
        "elasticity",
        "Elasticity of the concrete",
        Kind::Quantity(&GPA),
        NOT_GIVEN,
        "Its modulus, uncracked. Without it the frame is not calculated",
    ))),
    Part::One(given(open(
        "cracked_share",
        "Stiffness left once cracked",
        Kind::Number,
        NOT_GIVEN,
        "As a share of the uncracked bending stiffness, above 0 to 1. Not given: calculated \
         uncracked only, which is not on the safe side",
    ))),
    inside::BEAM_BARS,
];

const PILE_HEADS: Field = needed(
    "at",
    "Heads",
    Kind::Heads(&M),
    "From the middle of the pad: across the line, then along it; one pile after the other with \
         a semicolon between: 0.7 m, 0.7 m; 0.7 m, -0.7 m. Under the leg ahead on the right; \
         positive points away from the middle of the structure",
);
const PILE_RAKE: Field = open(
    "rake",
    "Leans by",
    Kind::Quantity(&DEG),
    "0 deg, upright",
    "Off the upright. Not given: upright",
);
const PILE_TOWARDS: Field = open(
    "towards",
    "Leans towards",
    Kind::Quantity(&DEG),
    NOT_GIVEN,
    "The way the toe goes, from the line ahead, clockwise seen from above: 90 deg is outwards \
         across the line. Only for piles that lean",
);
const PILE_LENGTH: Field = needed(
    "length",
    "Length",
    Kind::Quantity(&M),
    "Along the pile, from the pad's underside to its toe",
);
const PILE_HOLE: Field = needed(
    "diameter",
    "Diameter of the hole",
    Kind::Quantity(&MM),
    "The drilled hole's",
);

const PILE_NAME: Part = Part::One(open(
    "name",
    "Name",
    Kind::Text,
    NOT_GIVEN,
    "Results name the row so",
));
const PILE_BOND: Part = Part::One(needed(
    "bond_length",
    "Bond length",
    Kind::Quantity(&M),
    "Its lowest part, that holds in the ground",
));
const PILE_ENTRY: Part = inside::entry(
    "A micropile of the library of foundation parts, by its id: its hole, bar, casing and \
         grout count here where nothing is typed below. How far down its casing goes is typed here",
);
const PILE_BAR: Part = Part::Either(Either {
    label: "Bar",
    help: "By its diameter, or by its area where its thread or a hole in it counts",
    options: &[
        (
            "by its diameter",
            &[needed(
                "bar_diameter",
                "Diameter of the bar",
                Kind::Quantity(&MM),
                "Less what rusts away",
            )],
        ),
        (
            "by its area",
            &[needed(
                "bar_area",
                "Area of the bar",
                Kind::Quantity(&MM2),
                "Less what rusts away",
            )],
        ),
    ],
});

const PILE_YIELD: Part = Part::One(open(
    "bar_yield",
    "Yield strength of the bar",
    Kind::Quantity(&MPA),
    NOT_GIVEN,
    "Without it the steel's strength is not calculated",
));
const PILE_TENSILE: Part = Part::One(open(
    "bar_tensile",
    "Tensile strength of the bar",
    Kind::Quantity(&MPA),
    NOT_GIVEN,
    "Where it breaks. For a design code's plugin; the calculation does not read it",
));
const PILE_ELASTICITY: Part = Part::One(open(
    "elasticity",
    "Elasticity of the steel",
    Kind::Quantity(&GPA),
    NOT_GIVEN,
    "Of the bar and the casing. Without it how the piles share the load is not calculated",
));
const PILE_GROUT: Part = Part::One(open(
    "grout_strength",
    "Strength of the grout",
    Kind::Quantity(&MPA),
    NOT_GIVEN,
    "In compression. Not given: only the steel carries a push, on the safe side",
));
const PILE_GROUT_ELASTICITY: Part = Part::One(open(
    "grout_elasticity",
    "Elasticity of the grout",
    Kind::Quantity(&GPA),
    NOT_GIVEN,
    "Not given: only the steel is stiff",
));
const PILE_CASING: Part = Part::Sub(Sub {
    key: "casing",
    title: "Casing",
    help: "A steel tube that stays round the upper part, from the head down. Its measures less \
           what rusts away",
    inline: true,
    parts: &[
        Part::One(needed(
            "diameter",
            "Outer diameter",
            Kind::Quantity(&MM),
            "Of the tube",
        )),
        Part::One(needed("wall", "Wall", Kind::Quantity(&MM), "Its thickness")),
        Part::One(needed(
            "length",
            "Length",
            Kind::Quantity(&M),
            "From the pad's underside down",
        )),
        Part::One(needed(
            "yield",
            "Yield strength",
            Kind::Quantity(&MPA),
            "Of its steel",
        )),
        Part::One(open(
            "threaded",
            "Its pieces",
            Kind::YesNo(["are screwed together", "are not screwed together"]),
            "not known",
            "A thread leaves half the wall for bending",
        )),
    ],
});

/// What piles set together have in common: asked for once, for all the rows
/// they become.
pub(crate) const PILE_ALIKE: &[Part] = &[
    PILE_NAME,
    PILE_ENTRY,
    Part::One(PILE_LENGTH),
    PILE_BOND,
    Part::One(PILE_HOLE),
    PILE_BAR,
    PILE_YIELD,
    PILE_TENSILE,
    PILE_ELASTICITY,
    PILE_GROUT,
    PILE_GROUT_ELASTICITY,
    PILE_CASING,
];

const PILE: &[Part] = &[
    PILE_NAME,
    Part::One(PILE_HEADS),
    Part::One(PILE_RAKE),
    Part::One(PILE_TOWARDS),
    Part::One(PILE_LENGTH),
    PILE_BOND,
    PILE_ENTRY,
    Part::One(PILE_HOLE),
    PILE_BAR,
    PILE_YIELD,
    PILE_TENSILE,
    Part::One(open(
        "bar_outside",
        "Width of a hollow bar",
        Kind::Quantity(&MM),
        "a solid bar",
        "Outside, over its thread. For the drawing only: what carries is its area",
    )),
    Part::One(open(
        "bar_inside",
        "Its hole",
        Kind::Quantity(&MM),
        "none",
        "The diameter of the hole in the bar. For the drawing only",
    )),
    PILE_ELASTICITY,
    PILE_GROUT,
    PILE_GROUT_ELASTICITY,
    Part::One(open(
        "head",
        "Its head in the pad",
        Kind::Choice(&[
            ("fixed", "turns only with the pad"),
            ("hinged", "turns freely"),
        ]),
        "not known",
        "Not known: both are calculated and the worse counts, which can cost a factor of three in \
         the moment. That it is held has to be shown",
    )),
    PILE_CASING,
    crate::parts_forms::STATED_LOADS,
    Part::Sub(Sub {
        key: "tested",
        title: "Load test",
        help: "What a pile of this kind held at most in the same ground, and its force over the \
               movement of its head. It counts instead of the ground's bond strength and of the \
               stiffness worked out",
        inline: true,
        parts: &[
            Part::One(needed(
                "origin",
                "Values from",
                Kind::Choice(ORIGINS),
                ORIGIN_HELP,
            )),
            Part::One(open(
                "source",
                "Document",
                Kind::Text,
                NOT_GIVEN,
                "The document they are in",
            )),
            Part::One(open(
                "pull",
                "Held, pulled",
                Kind::Quantity(&KN),
                NOT_GIVEN,
                "At most",
            )),
            Part::One(open(
                "push",
                "Held, pushed",
                Kind::Quantity(&KN),
                NOT_GIVEN,
                "At most",
            )),
            Part::One(open(
                "stiffness",
                "Stiffness",
                Kind::Quantity(&KN_M),
                NOT_GIVEN,
                "Its force over the movement of its head",
            )),
        ],
    }),
];

/// A ground's file.
pub(crate) const GROUND: &[Part] = &[
    Part::One(FORMAT),
    Part::One(VERSION),
    Part::One(ID),
    Part::One(NAME),
    Part::One(needed(
        "origin",
        "Values from",
        Kind::Choice(ORIGINS),
        "Of every value without an origin of its own: a test at the site, a ground report, records \
         of an existing foundation; a map, a typical value or an assumption have still to be \
         confirmed at the site and are marked so wherever they show",
    )),
    Part::One(open(
        "source",
        "Document",
        Kind::Text,
        NOT_GIVEN,
        "The document they are in",
    )),
    Part::One(open(
        "position",
        "Position",
        Kind::Numbers(3, "three numbers: east, north, height"),
        NOT_GIVEN,
        "Where it was taken: east, north and height of the surface in m, with commas between",
    )),
    Part::One(open(
        "crs",
        "Its coordinate system",
        Kind::Text,
        "the line's",
        "Of the position, named as the line names its own, EPSG:2056. In another system than the \
         line's, how far it is from a structure is not known",
    )),
    Part::One(given(open(
        "slope",
        "Slope of the surface",
        Kind::Quantity(&DEG),
        NOT_GIVEN,
        "The steepest at the site, 0 deg where it is level. Ground falling away carries and holds \
         less, whichever way the loads act. Not given: taken as level, and the result says so",
    ))),
    Part::One(given(open(
        "slope_direction",
        "It falls towards",
        Kind::Quantity(&DEG),
        NOT_GIVEN,
        FALLS,
    ))),
    Part::One(given(open(
        "level_beside",
        "Level downhill",
        Kind::Quantity(&M),
        "none",
        "How far from the foundation's edge the ground is level before it falls away. None: the \
         slope starts under it. Far enough, and the ground carries and holds as level ground does",
    ))),
    Part::One(given(open(
        "level_uphill",
        "Level uphill",
        Kind::Quantity(&M),
        "none",
        "How far from the foundation's edge the ground is level before it rises. None: it rises at \
         once. With the one downhill given too, the ground uphill pushes the foundation less",
    ))),
    Part::One(given(open(
        "not_counted_to",
        "Not counted down to",
        Kind::Quantity(&M),
        "all of it counts",
        "Frost, ploughing, a trench to come: the surface is taken there",
    ))),
    Part::One(given(open(
        "dug_away_to",
        "May be dug away down to",
        Kind::Quantity(&M),
        NOT_GIVEN,
        "The ground beside a footing helps against sliding and tipping only below this depth; \
         0 m: all of it stays. Not given: the depth not counted; neither: the ground beside is \
         not counted against them",
    ))),
    Part::One(given(open(
        "strength_left",
        "Strength left after a slip",
        Kind::Number,
        "it has not slipped",
        "The share of its strength the ground has once it has slipped, above 0 and up to 1: of \
         the tangent of the friction angles, the cohesion, the undrained, bond and rock strengths \
         and the friction beside the foundation; the weight and the stiffness stay. From a test on \
         ground that has slipped, or a load test on the moved foundation. The foundation is \
         calculated with it, and feet that give stand on it. Not given with feet that have moved: \
         all of the strength, NOT ON THE SAFE SIDE",
    ))),
    Part::One(given(open(
        "borders_within",
        "Borders known to within",
        Kind::Quantity(&M),
        "0.5 m",
        "The borders between the layers may lie so much higher or lower than given: a soft layer \
         beside a micropile is taken thicker by it above and below, and its casing as ending so \
         much higher, when it is looked at whether the pile buckles. 0 m only where both are known",
    ))),
    Part::Sub(Sub {
        key: "surface",
        title: "The surface along its fall",
        help: "For the slope as a whole only: how the ground goes on uphill and downhill of the \
               structure's middle. Not given: taken as level all round, and said",
        inline: false,
        parts: &[
            Part::Either(Either {
                label: "Given by",
                help: "How far it goes on at the slope above, or points of it. Steeper below the \
                       foundation (an edge, a cut, the bank of a stream) is worse than the slope \
                       at the structure: then give points",
                options: &[
                    (
                        "how far it goes on",
                        &[
                            needed(
                                "downhill",
                                "Downhill",
                                Kind::Quantity(&M),
                                "How far downhill it falls at the slope of the surface, measured \
                                 level; the ground is taken as level beyond",
                            ),
                            needed(
                                "uphill",
                                "Uphill",
                                Kind::Quantity(&M),
                                "How far uphill it rises at that slope, measured level; level \
                                 beyond",
                            ),
                        ],
                    ),
                    (
                        "points",
                        &[needed(
                            "points",
                            "Points, uphill first",
                            Kind::Points(&M),
                            "Each: how far from the structure's middle, downhill above 0 and \
                             uphill below 0, and how high; semicolons between them. Straight \
                             between the points, level beyond the first and the last. Give the \
                             surface down to where it is level or to a stream's bed",
                        )],
                    ),
                ],
            }),
            Part::One(open(
                "origin",
                "Values from",
                Kind::Choice(ORIGINS),
                "as the ground's",
                "Of the surface along its fall",
            )),
            Part::One(open(
                "source",
                "Document",
                Kind::Text,
                "the ground's",
                "The document it is in: a survey, a map",
            )),
        ],
    }),
    Part::Sub(Sub {
        key: "site_check",
        title: "Checked on site",
        help: "Who looked at the ground on site, and when. Not given: said in the result",
        inline: false,
        parts: &[
            Part::One(needed("by", "By", Kind::Text, "Who looked at it")),
            Part::One(needed("date", "Date", Kind::Text, "When")),
        ],
    }),
    Part::Sub(Sub {
        key: "water",
        title: "Groundwater",
        help: "Not given: taken at the surface, on the safe side, and said",
        inline: false,
        parts: &[
            Part::Either(Either {
                label: "Groundwater",
                help: "Found, by the depth of its highest level, or none found down to a depth: \
                       below that one it is taken to stand there",
                options: &[
                    (
                        "found",
                        &[given(needed(
                            "depth",
                            "Its depth",
                            Kind::Quantity(&M),
                            "Of its highest level below the surface",
                        ))],
                    ),
                    (
                        "none found",
                        &[given(needed(
                            "none_down_to",
                            "Looked for down to",
                            Kind::Quantity(&M),
                            "The depth down to which none was found",
                        ))],
                    ),
                ],
            }),
            Part::One(given(open(
                "slope",
                "It slopes by",
                Kind::Quantity(&DEG),
                ALONG,
                "By itself, where it was found: 0 deg is level. It then stands at its own depth \
                 under each foot",
            ))),
            Part::One(given(open(
                "slope_direction",
                "It falls towards",
                Kind::Quantity(&DEG),
                NOT_GIVEN,
                FALLS,
            ))),
            Part::One(open(
                "floods",
                "The site is flooded",
                Kind::YesNo(["frequently", "not frequently"]),
                "not frequently",
                "Frequently: the water is taken at the surface",
            )),
        ],
    }),
    Part::Rows(Rows {
        key: "layer",
        title: "Layers",
        one: "layer",
        help: "From the surface down. A value not given is missing, not zero: a method that needs \
               it is not calculated and names it",
        parts: LAYER,
    }),
    Part::Rows(Rows {
        key: "borehole",
        title: "Boreholes",
        one: "borehole",
        help: "Where the layers were found, one borehole a column. Between them every underside is \
               taken straight; outside them the nearest place is carried on level, and that is \
               said. None: the layers have their depths themselves",
        parts: BOREHOLE,
    }),
];

/// A borehole's keys; its layers' depths have a row each in the table.
pub(crate) const BOREHOLE: &[Part] = &[
    Part::One(needed("name", "Name", Kind::Text, "As the report has it")),
    Part::Either(Either {
        label: "Place",
        help: "In metres from the middle of the one structure, or by coordinates for a ground \
               several structures stand on",
        options: &[
            (
                "from the structure",
                &[needed(
                    "at",
                    "Right, ahead, m",
                    Kind::Numbers(2, "two numbers: right of the line, ahead"),
                    "Right of the line and ahead of the structure's middle, with a comma between",
                )],
            ),
            (
                "by coordinates",
                &[needed(
                    "position",
                    "East, north, m",
                    Kind::Numbers(2, "two numbers: east, north"),
                    "In the coordinate system of the ground, with a comma between. The structure's \
                     own place and direction are the line's",
                )],
            ),
        ],
    }),
    Part::One(open(
        "surface",
        "Height of the surface",
        Kind::Quantity(&M),
        NOT_GIVEN,
        "Of the ground at the borehole, at all of them or at none. Where the line's terrain, or \
         the slope given, does not run straight between them, the layers are taken along with the \
         surface and at their heights, the weaker one at every depth",
    )),
    Part::Either(Either {
        label: "Groundwater",
        help: "Found, or none down to a depth. Neither: not known there, taken at the surface",
        options: &[
            (
                "found",
                &[open(
                    "water",
                    "Groundwater at",
                    Kind::Quantity(&M),
                    NOT_GIVEN,
                    "The depth of its highest level. Neither this nor the next: not known, taken \
                     at the surface",
                )],
            ),
            (
                "none found",
                &[open(
                    "no_water_to",
                    "No water down to",
                    Kind::Quantity(&M),
                    NOT_GIVEN,
                    "The depth down to which none was found",
                )],
            ),
        ],
    }),
    Part::One(open(
        "date",
        "Date",
        Kind::Text,
        NOT_GIVEN,
        "When it was made",
    )),
    Part::One(open(
        "origin",
        "Values from",
        Kind::Choice(ORIGINS),
        "as the ground's",
        "Of its depths",
    )),
    Part::One(open(
        "source",
        "Document",
        Kind::Text,
        "the ground's",
        "The document it is in",
    )),
    Part::Rows(Rows {
        key: "layer",
        title: "Layers found",
        one: "layer",
        help: "The depth of each one's underside. The lowest is the end of the borehole. Empty: \
               the layer is not there, or lies below the end",
        parts: &[
            Part::One(needed("name", "Layer", Kind::Text, "One of the ground's")),
            Part::One(needed(
                "to",
                "Down to",
                Kind::Quantity(&M),
                "The depth of its underside below the surface there",
            )),
        ],
    }),
];

/// What the measured movements are counted from.
const SINCE: &[Choice] = &[
    ("erection", "its erection"),
    ("bolting", "its place, before it was bolted"),
    ("first_survey", "a first survey"),
];

/// As OHL-Design has them, in mm; the file in m.
const MOVED: Kind = Kind::Each(&Each {
    names: &["Across, mm", "Ahead, mm", "Up, mm"],
    times: 1e3,
});
const TILTED: Kind = Kind::Each(&Each {
    names: &["Tilt right, \u{b0}", "Tilt ahead, \u{b0}"],
    times: 1.0,
});

/// The measured movements of a structure's feet.
pub(crate) const MEASURED: &[Part] = &[
    Part::One(FORMAT),
    Part::One(VERSION),
    Part::One(open(
        "structure",
        "Structure",
        Kind::Text,
        NOT_GIVEN,
        "Whose feet they are, in words: they belong to one structure at its place, not to a type",
    )),
    Part::One(open(
        "since",
        "Counted from",
        Kind::Choice(SINCE),
        "its erection",
        "From its erection: they strain the structure. From its place, before it was bolted: feet \
         that stood off already then; the structure was fitted to them and nothing is strained. \
         From a first survey: what moved before that is not known, NOT ON THE SAFE SIDE",
    )),
    Part::One(open(
        "surveyed_under",
        "Load case that day",
        Kind::Text,
        "its own weight",
        "The load case the structure stood under when it was measured, by its name; empty: its own \
         weight alone. Counts where the feet give as well: a part of what was measured is then \
         what the ground gave under those loads",
    )),
    Part::Sub(Sub {
        key: "movements",
        title: "Movements",
        help: "As a line keeps them: how far each foot stands off where it was designed to be",
        inline: false,
        parts: &[
            Part::One(open(
                "source",
                "Measured by",
                Kind::Text,
                NOT_GIVEN,
                "Where they come from: a levelling, a scan, \u{2026}",
            )),
            Part::One(open(
                "date",
                "On",
                Kind::Text,
                NOT_GIVEN,
                "The day, 2026-05-04. Only the movement up to that day is in it",
            )),
            Part::Rows(Rows {
                key: "feet",
                title: "Feet",
                one: "foot",
                help: "A foot not here has not moved",
                parts: &[
                    Part::One(needed(
                        "joint",
                        "Foot",
                        Kind::Text,
                        "Its support joint; base: a pole's; all: every foot alike, the structure \
                         moved as one body",
                    )),
                    Part::One(open(
                        "translation",
                        "Shift",
                        MOVED,
                        "0",
                        "How far the foot moved: across to the right of the line, ahead along it, \
                         up; one that has settled by 25 mm: -25 up. The file has it in m",
                    )),
                    Part::One(open(
                        "tilt_deg",
                        "Tilt",
                        TILTED,
                        "0",
                        "How far its axis leans, to the right of the line and ahead. It counts at a \
                         foot held against turning, as a pole's",
                    )),
                ],
            }),
        ],
    }),
    Part::Rows(Rows {
        key: "measured_at",
        title: "Measured on the concrete",
        one: "point",
        help: "A foot measured on its concrete and not on the steel: where. With the foot's tilt \
               the steel moves otherwise than that point. A foot not here was measured on the \
               steel",
        parts: &[
            Part::One(needed(
                "joint",
                "Foot",
                Kind::Text,
                "One of the feet above, by its name there",
            )),
            Part::One(needed(
                "point",
                "Point",
                MOVED,
                "Where it was measured, from the foot's joint: across to the right of the line, \
                 ahead, up. The file has it in m",
            )),
        ],
    }),
];

/// Said for a plane of the ground without a slope of its own.
const ALONG: &str = "along with the surface";
const FALLS: &str = "From the line ahead, clockwise seen from above: 90 deg is to the right of it";

const LAYER: &[Part] = &[
    Part::One(needed("name", "Name", Kind::Text, "Of the ground in it")),
    Part::One(open(
        "to",
        "Down to",
        Kind::Quantity(&M),
        "goes on",
        "The depth of its underside below the surface, in the middle of the structure. Of the last \
         layer: how deep the ground was looked at. It goes on below that in the calculation, and \
         the result says so where the foundation counts deeper. With boreholes it stands with \
         each of them, not here",
    )),
    Part::One(given(open(
        "slope",
        "Underside slopes by",
        Kind::Quantity(&DEG),
        ALONG,
        "By itself: 0 deg is level. The layer then lies otherwise under each foot, and each is \
         calculated in its own. Where it crosses the underside above, the layer ends",
    ))),
    Part::One(given(open(
        "slope_direction",
        "Underside falls towards",
        Kind::Quantity(&DEG),
        NOT_GIVEN,
        FALLS,
    ))),
    Part::One(given(open(
        "weight",
        "Weight",
        Kind::Quantity(&KN_M3),
        NOT_GIVEN,
        "Per volume, above the groundwater. Every method needs it",
    ))),
    Part::One(given(open(
        "weight_saturated",
        "Weight, saturated",
        Kind::Quantity(&KN_M3),
        "as above the water",
        "Per volume, full of water, without buoyancy. Not given: as above the water, which is \
         less, on the safe side where the weight holds",
    ))),
    Part::One(given(open(
        "friction_angle",
        "Angle of friction",
        Kind::Quantity(&DEG),
        NOT_GIVEN,
        "The effective one, \u{3c6}'. For sand and gravel, and for clay in the long run",
    ))),
    Part::One(given(open(
        "cohesion",
        "Cohesion",
        Kind::Quantity(&KPA),
        NOT_GIVEN,
        "The effective one, c'",
    ))),
    Part::One(given(open(
        "undrained_strength",
        "Undrained shear strength",
        Kind::Quantity(&KPA),
        NOT_GIVEN,
        "Of clay loaded faster than its water gets out, c_u",
    ))),
    Part::One(given(open(
        "stiffness",
        "Stiffness",
        Kind::Quantity(&MPA),
        NOT_GIVEN,
        "In one-dimensional compression, for the pressure the loads bring. With Poisson's ratio: \
         how far a footing settles and tilts",
    ))),
    Part::One(given(open(
        "stiffness_upper",
        "Stiffness, highest",
        Kind::Quantity(&MPA),
        NOT_GIVEN,
        "The highest to be expected, the stiffness above then being the lowest. Asked for by beams \
         between footings only",
    ))),
    Part::One(given(open(
        "poisson_ratio",
        "Poisson's ratio",
        Kind::Number,
        NOT_GIVEN,
        "Of the drained ground, from 0 to below 0.5",
    ))),
    Part::One(given(open(
        "subgrade_at_2m",
        "Subgrade modulus at 2 m",
        Kind::Quantity(&MN_M3),
        NOT_GIVEN,
        "How stiffly the ground pushes back per movement, at 2 m depth, growing with the depth in \
         proportion. This one or the one below",
    ))),
    Part::One(given(open(
        "subgrade_constant",
        "Subgrade modulus, constant",
        Kind::Quantity(&MN_M3),
        NOT_GIVEN,
        "The same at every depth of the layer. This one or the one above",
    ))),
    Part::One(given(open(
        "rock_strength",
        "Strength of rock",
        Kind::Quantity(&MPA),
        NOT_GIVEN,
        "In compression, for a layer of rock",
    ))),
    Part::One(given(open(
        "bond_strength",
        "Bond on a micropile",
        Kind::Quantity(&KPA),
        NOT_GIVEN,
        "The most it holds on the grout, per area of the drilled hole's side. Best from a load \
         test at the site",
    ))),
];

/// A value of a file as it stands in its field.
pub(crate) fn shown(kind: Kind, value: &toml::Value) -> String {
    let list = |v: &toml::Value, one: &dyn Fn(&toml::Value) -> String, between: &str| {
        (v.as_array().into_iter().flatten().map(one))
            .collect::<Vec<_>>()
            .join(between)
    };
    match (kind, value) {
        (Kind::Quantity(u), toml::Value::Integer(_) | toml::Value::Float(_)) => {
            format!("{} {}", plain(value), u.si)
        }
        (Kind::Heads(u) | Kind::Points(u), _) => list(
            value,
            &|head| list(head, &|v| shown(Kind::Quantity(u), v), ", "),
            "; ",
        ),
        (Kind::Numbers(..), _) => list(value, &plain, ", "),
        (Kind::Several(u), _) => list(value, &|v| shown(Kind::Quantity(u), v), ", "),
        (Kind::Each(e), _) => e.shown(value).join(", "),
        _ => plain(value),
    }
}

fn plain(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// What is typed in a field, as it is written into the file; `before`: what
/// stood there, whose unit a number alone takes.
pub(crate) fn read(kind: Kind, text: &str, before: &str) -> Result<Value, String> {
    let text = text.trim();
    match kind {
        Kind::Text | Kind::Choice(_) => Ok(text.into()),
        Kind::YesNo(_) => (text.parse::<bool>())
            .map(Value::from)
            .map_err(|_| format!("\"{text}\" is not true or false")),
        Kind::Number => number(text),
        Kind::Quantity(u) => quantity(u, text, before).map(Value::from),
        Kind::Heads(u) | Kind::Points(u) => {
            let mut heads = Array::new();
            for head in text.split(';').filter(|h| !h.trim().is_empty()) {
                let two: Vec<&str> = head.split(',').collect();
                let [across, along] = two[..] else {
                    if matches!(kind, Kind::Points(_)) {
                        return Err(format!(
                            "\"{}\": each is two lengths, how far downhill and how high: 12 m, \
                             -4 m",
                            head.trim()
                        ));
                    }
                    return Err(format!(
                        "\"{}\": each is two lengths, across the line and along it: {} {unit}, 0 \
                         {unit}",
                        head.trim(),
                        if u.usual == "m" { "0.7" } else { "140" },
                        unit = u.usual
                    ));
                };
                let mut at = Array::new();
                for v in [across, along] {
                    at.push(quantity(u, v.trim(), "")?);
                }
                heads.push(at);
            }
            Ok(heads.into())
        }
        Kind::Numbers(n, what) => {
            let all: Result<Vec<Value>, String> = text.split(',').map(number).collect();
            let all = all?;
            if all.len() != n {
                return Err(what.into());
            }
            Ok(Array::from_iter(all).into())
        }
        Kind::Several(u) => {
            let mut all = Array::new();
            for one in text.split(',').filter(|t| !t.trim().is_empty()) {
                all.push(quantity(u, one.trim(), "")?);
            }
            Ok(all.into())
        }
        Kind::Each(e) => {
            let all: Vec<String> = text.split(',').map(str::to_owned).collect();
            if all.len() != e.names.len() {
                return Err(format!("{} numbers: {}", e.names.len(), e.names.join("; ")));
            }
            e.read(&all)
        }
    }
}

fn number(text: &str) -> Result<Value, String> {
    if let Ok(v) = text.trim().parse::<i64>() {
        return Ok(v.into());
    }
    let v = ohl_core::units::parse_finite(text).map_err(|e| point(text, e))?;
    Ok(v.into())
}

/// An error, with a hint where a comma stands for the point.
fn point(text: &str, e: String) -> String {
    if text.contains(',') {
        format!("{e} (a point, not a comma)")
    } else {
        e
    }
}

fn quantity(u: &Unit, text: &str, before: &str) -> Result<String, String> {
    let unit = before
        .split_once(char::is_whitespace)
        .map_or(u.usual, |(_, unit)| unit.trim());
    let text = match ohl_core::units::parse_finite(text) {
        Ok(_) => format!("{text} {unit}"),
        Err(_) => text.to_owned(),
    };
    (u.read)(&text).map_err(|e| point(&text, format!("{e}; for example 1 {}", u.usual)))?;
    Ok(text)
}

/// What stands for a needed value nobody gave while the others are looked
/// at (never shown and never written).
pub(crate) fn stand_in(kind: Kind) -> toml::Value {
    match kind {
        Kind::Text => "-".into(),
        Kind::Quantity(_) | Kind::Number => 1.0.into(),
        Kind::Choice(all) => all[0].0.into(),
        Kind::YesNo(_) => true.into(),
        Kind::Heads(_) | Kind::Points(_) => toml::Value::Array(vec![vec![0.0; 2].into()]),
        Kind::Numbers(n, _) => vec![0.0; n].into(),
        Kind::Each(e) => vec![0.0; e.names.len()].into(),
        Kind::Several(_) => vec![1.0].into(),
    }
}

/// The field at `way` below `parts`.
pub(crate) fn field(parts: &'static [Part], way: &str) -> Option<&'static Field> {
    let (key, rest) = match way.split_once('.') {
        Some((key, rest)) => (key, Some(rest)),
        None => (way, None),
    };
    parts.iter().find_map(|p| match (p, rest) {
        (Part::One(f), None) => (f.key == key).then_some(f),
        (Part::Either(e), None) => (e.options.iter()).flat_map(|o| o.1).find(|f| f.key == key),
        (Part::Sub(s), Some(rest)) if s.key == key => field(s.parts, rest),
        // (The row's number is left out.)
        (Part::Rows(r), Some(rest)) if r.key == key => field(r.parts, rest.split_once('.')?.1),
        _ => None,
    })
}

/// The title of the part the field at `way` stands in, where that is a part of
/// its own below the file's or the shape's (none: it is one of theirs, or in a
/// row, which has its number).
/// `by_beams`: as [`heading_of`].
pub(crate) fn part_of(parts: &'static [Part], way: &str, by_beams: bool) -> Option<&'static str> {
    let steps: Vec<&str> = way.split('.').collect();
    let (_, tables) = steps.split_last()?;
    let mut parts = parts;
    let mut title = None;
    for (k, key) in tables.iter().enumerate() {
        let sub = parts.iter().find_map(|p| match p {
            Part::Sub(s) if s.key == *key => Some(s),
            _ => None,
        })?;
        parts = sub.parts;
        let shape = k == 0 && NEW.iter().any(|n| n.shape == *key);
        title = (!shape && !sub.title.is_empty()).then_some(heading_of(sub, by_beams).0);
    }
    title
}

/// `si` as a text in the unit of `before`, what stood there, else in the
/// usual one of `kind`; `kind` a length or an angle.
pub(crate) fn typed_as(kind: Kind, si: f64, before: &str) -> Option<String> {
    let Kind::Quantity(u) = kind else {
        return None;
    };
    let one = |unit: &str| -> Option<f64> {
        let text = format!("1 {unit}");
        (text.parse::<Length>().map(Length::si).ok())
            .or_else(|| text.parse::<Angle>().map(Angle::si).ok())
    };
    let there = (before.split_once(char::is_whitespace)).map(|(_, unit)| unit.trim());
    let (unit, size) = (there.into_iter().chain([u.usual])).find_map(|u| Some((u, one(u)?)))?;
    // (What the unit makes of a tenth stays a tenth.)
    let number = (si / size * 1e6).round() / 1e6;
    Some(format!("{number} {unit}"))
}

/// A new foundation's text: its shape, with not one measure.
pub(crate) fn new_foundation(shape: &str, more: &[&str]) -> String {
    // (A pole in the ground itself has neither concrete nor steel in it.)
    let concrete = shape != "embedded";
    let pairs = more.iter().any(|m| m.contains("\nties = "));
    let version = match (pairs, concrete) {
        (true, _) => PAIRS_SINCE_VERSION,
        (_, true) => STEEL_SINCE_VERSION,
        _ => 1,
    };
    let mut t = format!("format = \"ohl-foundation\"\nversion = {version}\n\n[{shape}]\n");
    for m in more {
        t += &format!("\n{m}\n");
    }
    if concrete {
        t += &format!(
            "\n[concrete]\n\n[steel]\ndensity = \"{}\"  # the usual density of steel\n",
            inside::USUAL_DENSITY.1
        );
    }
    t
}

/// A new ground's text: one layer, without a value.
pub(crate) const NEW_GROUND: &str = "format = \"ohl-ground\"\nversion = 1\n\n[[layer]]\n";

/// New measured movements' text: one foot, without a value.
pub(crate) const NEW_MEASURED: &str =
    "format = \"ohl-foot-movements\"\nversion = 1\n\n[movements]\n\n[[movements.feet]]\n";

/// A new foundation to choose: its name, when it is used (as practice, no
/// rule), its shape and what comes with it.
pub(crate) struct New {
    pub name: &'static str,
    pub when: &'static str,
    pub shape: &'static str,
    pub more: &'static [&'static str],
}

/// The beams of a frame that lies on the ground, its feet as wide as they are.
const TIED_ON_GROUND: &str = "[frame]\non_ground = true";
const TWO_BY_TWO: &str = "[frame]\nties = \"along\"\non_ground = true";

/// The new foundations to choose from, the usual ones of a pylon first.
pub(crate) const NEW: [New; 8] = [
    New {
        name: "One footing for each foot",
        when: "Each leg on its own pad and chimney: the usual one where the ground carries and \
               the legs stand far apart",
        shape: "footing",
        more: &["[footing.fill]"],
    },
    New {
        name: "Feet tied two by two",
        when: "A wide beam from one foot to the next holds the concrete, no pad below: used where \
               two feet share a pull or stand close together",
        shape: "footing",
        more: &[TWO_BY_TWO],
    },
    New {
        name: "All four feet tied",
        when: "Four wide beams, a leg on each corner, no pad below: used where the feet must not \
               move against each other",
        shape: "footing",
        more: &[TIED_ON_GROUND],
    },
    New {
        name: "Pads tied by beams",
        when: "A pad under each leg, and thin beams between them that keep them apart",
        shape: "footing",
        more: &["[footing.fill]", "[frame]"],
    },
    New {
        name: "Slab under all legs",
        when: "One plate under a narrow pylon, or on soft ground",
        shape: "slab",
        more: &["[slab.fill]"],
    },
    New {
        name: "Pads on micropiles",
        when: "Where the ground that carries lies deep, or there is no room for a large pit",
        shape: "footing",
        more: &["[footing.fill]", "[[footing.pile]]"],
    },
    New {
        name: "Pole in the ground",
        when: "A pole set in a drilled hole that is filled again",
        shape: "embedded",
        more: &[],
    },
    New {
        name: "Block",
        when: "One block of concrete round the foot of a pole",
        shape: "block",
        more: &[],
    },
];

impl New {
    /// Whether beams tie its feet.
    pub fn framed(&self) -> bool {
        self.more.iter().any(|m| m.starts_with("[frame]"))
    }

    /// Whether its beams alone bear it: its feet are as they are, and only
    /// the beams are asked for.
    pub fn by_its_beams(&self) -> bool {
        self.framed() && !self.more.contains(&"[frame]")
    }
}

/// The two parts of a foundation its beams alone bear, as its page shows them:
/// key, title and help.
const BY_BEAMS: [(&str, &str, &str); 2] = [
    (
        "frame",
        "Beams from foot to foot",
        "The foundation itself: wide beams on the ground that tie the feet and hold the concrete. \
         What their width is on one side of a chimney stands out as a cantilever",
    ),
    (
        "footing",
        "Chimney and corner on each foot",
        "The chimney under each leg, and the corner below it where the beams meet, as wide, as \
         high and as deep as they are",
    ),
];

/// Title and help of `s`; `by_beams`: in a foundation its beams alone bear.
pub(crate) fn heading_of(s: &Sub, by_beams: bool) -> (&'static str, &'static str) {
    (BY_BEAMS.iter())
        .find(|b| by_beams && b.0 == s.key)
        .map_or((s.title, s.help), |b| (b.1, b.2))
}

/// The measures of a foot that bears by its beams, and those of the beam they
/// are the same as.
pub(crate) const AS_THE_BEAM: [[&str; 2]; 4] = [
    ["footing.width", "frame.width"],
    ["footing.length", "frame.width"],
    ["footing.pad_height", "frame.height"],
    ["footing.depth", "frame.underside"],
];

/// The measures of a shape: the table they are in, its title (none: the
/// shape's own) and its fields.
pub(crate) type Sizes = (&'static str, Option<&'static str>, &'static [Part]);

const PAD_SIZES: &[Part] = &[
    Part::One(WIDTH),
    Part::One(LENGTH),
    Part::One(DEPTH),
    Part::One(PAD_HEIGHT),
    Part::Either(CHIMNEY),
    Part::One(ABOVE),
];
const PAIR_SIZES: &[Part] = &[
    Part::One(TIES),
    Part::One(BEAM_WIDTH),
    Part::One(BEAM_UNDERSIDE),
    Part::One(BEAM_HEIGHT),
];
const CHIMNEY_SIZES: &[Part] = &[Part::Either(CHIMNEY), Part::One(ABOVE)];
const PILE_SIZES: &[Part] = &[
    Part::One(PILE_HEADS),
    Part::One(PILE_LENGTH),
    Part::One(PILE_HOLE),
    Part::One(PILE_RAKE),
    Part::One(PILE_TOWARDS),
];

/// The measures the shape at `k` of [`NEW`] is seen by, in the order they are
/// asked for.
pub(crate) fn sizes(k: usize) -> Vec<Sizes> {
    let new = &NEW[k.min(NEW.len() - 1)];
    let (shape, more) = (new.shape, new.more);
    if new.by_its_beams() {
        let beams: &'static [Part] = if more.contains(&TWO_BY_TWO) {
            PAIR_SIZES
        } else {
            &PAIR_SIZES[1..]
        };
        return vec![
            ("frame", Some(BY_BEAMS[0].1), beams),
            ("footing", Some("Chimney on each foot"), CHIMNEY_SIZES),
        ];
    }
    let own: &'static [Part] = match shape {
        "embedded" => &[
            Part::One(POLE_DEPTH),
            Part::One(POLE_DIAMETER),
            Part::One(HOLE),
        ],
        "block" => &[Part::Either(IN_PLAN), Part::One(DEPTH), Part::One(ABOVE)],
        _ => PAD_SIZES,
    };
    let mut out: Vec<Sizes> = vec![(shape, None, own)];
    if more.contains(&"[frame]") {
        out.push((
            "frame",
            Some("Beams between the footings"),
            &[
                Part::One(BEAM_WIDTH),
                Part::One(BEAM_UNDERSIDE),
                Part::One(BEAM_HEIGHT),
            ],
        ));
    }
    if more.contains(&"[[footing.pile]]") {
        out.push((
            "footing.pile.0",
            Some("Micropiles, the first row"),
            PILE_SIZES,
        ));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ohl_foundation_model::foundation::FoundationType;
    use ohl_foundation_model::ground::GroundProfile;
    use ohl_foundation_model::origin::Origin;

    /// The keys of `parts`.
    pub(crate) fn keys(parts: &[Part]) -> Vec<&'static str> {
        (parts.iter())
            .flat_map(|p| match p {
                Part::One(f) => vec![f.key],
                Part::Either(e) => (e.options.iter())
                    .flat_map(|o| o.1.iter().map(|f| f.key))
                    .collect(),
                Part::Sub(s) => vec![s.key],
                Part::Rows(r) => vec![r.key],
                Part::Same(_) => vec![],
            })
            .collect()
    }

    /// The keys the model knows in the table of `text` that holds `zz`, as
    /// its own refusal lists them.
    pub(crate) fn known(error: &str) -> Vec<String> {
        let (_, list) = (error.split_once("expected one of "))
            .or_else(|| error.split_once("expected "))
            .unwrap_or_else(|| panic!("{error}"));
        (list.lines().next().unwrap().split('`'))
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    /// The way to the first row of `way`.
    fn row_of(way: &str, rows: &[&str]) -> String {
        match way.rsplit_once('.') {
            Some((_, last)) if rows.contains(&last) => format!("{way}.0"),
            _ => way.to_owned(),
        }
    }

    /// Goes through the tables of `parts`, `zz` put into each.
    fn held_against(parts: &[Part], way: &str, parse: &dyn Fn(&str) -> String) {
        let text = |way: &str, rows: &[&str]| {
            let mut head = String::new();
            let mut at = String::new();
            for step in way.split('.').filter(|s| !s.is_empty()) {
                at = if at.is_empty() {
                    step.to_owned()
                } else {
                    format!("{at}.{step}")
                };
                head += &if rows.contains(&step) {
                    format!("[[{at}]]\n")
                } else {
                    format!("[{at}]\n")
                };
            }
            format!("{head}zz = 1\n")
        };
        let rows = [
            "pile",
            "cleat",
            "layer",
            "bending_stiffness",
            "feet",
            "measured_at",
            "borehole",
            "stated_load",
        ];
        let mut theirs = known(&parse(&text(way, &rows)));
        let mut ours: Vec<String> = keys(parts).into_iter().map(str::to_owned).collect();
        // (The name of an entry is taken out before the model reads the rest.)
        if let Some((name, _)) = ohl_foundation_model::parts::name_key(&row_of(way, &rows)) {
            theirs.push(name.to_owned());
        }
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs, "[{way}]");
        for p in parts {
            let (key, parts) = match p {
                Part::Sub(s) => (s.key, s.parts),
                Part::Rows(r) => (r.key, r.parts),
                _ => continue,
            };
            let way = if way.is_empty() {
                key.to_owned()
            } else {
                format!("{way}.{key}")
            };
            held_against(parts, &way, parse);
        }
    }

    #[test]
    fn every_key_of_the_model_has_its_field() {
        held_against(FOUNDATION, "", &|t| {
            toml::from_str::<FoundationType>(t).unwrap_err().to_string()
        });
        held_against(GROUND, "", &|t| {
            toml::from_str::<GroundProfile>(t).unwrap_err().to_string()
        });
        held_against(MEASURED, "", &|t| {
            toml::from_str::<ohl_foundation_link::FootMovements>(t)
                .unwrap_err()
                .to_string()
        });
    }

    #[test]
    fn the_origins_are_the_models() {
        #[derive(serde::Deserialize)]
        struct One {
            o: Origin,
        }
        for (key, words) in ORIGINS {
            let o = toml::from_str::<One>(&format!("o = \"{key}\"")).unwrap().o;
            assert!(o.words().starts_with(words), "{key}: {}", o.words());
            assert_eq!(to_confirm(key), o.to_confirm());
        }
    }

    #[test]
    fn a_number_alone_takes_the_unit_that_stands_there() {
        let q = |u, text, before| read(Kind::Quantity(u), text, before).map(|v| v.to_string());
        assert_eq!(q(&M, "2.4", "").as_deref(), Ok("\"2.4 m\""));
        assert_eq!(q(&M, "2400", "300 mm").as_deref(), Ok("\"2400 mm\""));
        assert_eq!(q(&M, "2.4 m", "300 mm").as_deref(), Ok("\"2.4 m\""));
        assert_eq!(q(&MN_M2, "25", "").as_deref(), Ok("\"25 MN m2\""));
        let e = q(&M, "2,4", "").unwrap_err();
        assert!(e.contains("a point, not a comma"), "{e}");
        assert!(q(&M, "2 kN", "").is_err() && q(&M, "deep", "").is_err());
        let heads = read(Kind::Heads(&M), "0.7, 0; 0.7 m, -700 mm", "").unwrap();
        assert_eq!(
            heads.to_string(),
            "[[\"0.7 m\", \"0 m\"], [\"0.7 m\", \"-700 mm\"]]"
        );
        assert!(read(Kind::Heads(&M), "0.7 m", "").is_err());
        // And shown again as typed.
        let t: toml::Table = toml::from_str(&format!("at = {heads}\nd = 2.5\n")).unwrap();
        assert_eq!(
            shown(Kind::Heads(&M), &t["at"]),
            "0.7 m, 0 m; 0.7 m, -700 mm"
        );
        assert_eq!(shown(Kind::Quantity(&M), &t["d"]), "2.5 m");
    }

    /// A size dragged is written in the unit its field had.
    #[test]
    fn a_size_keeps_the_unit_that_stands_there() {
        let m = |si, before| typed_as(Kind::Quantity(&M), si, before);
        assert_eq!(m(2.45, "2.4 m").as_deref(), Some("2.45 m"));
        assert_eq!(m(2.45, "2400 mm").as_deref(), Some("2450 mm"));
        assert_eq!(m(0.3, "").as_deref(), Some("0.3 m"));
        let lean = typed_as(Kind::Quantity(&DEG), 0.3_f64, "15 deg").unwrap();
        assert!(
            lean.starts_with("17.18") && lean.ends_with(" deg"),
            "{lean}"
        );
        let way = "footing.pile.1.casing.wall";
        assert_eq!(field(FOUNDATION, way).unwrap().label, "Wall");
        assert_eq!(
            field(FOUNDATION, "block.diameter").unwrap().label,
            "Diameter"
        );
        assert!(field(FOUNDATION, "block").is_none());
    }

    /// Movements in mm, the file in m; what is not typed is 0.
    #[test]
    fn a_movement_is_shown_in_millimetres() {
        let Kind::Each(e) = MOVED else { panic!() };
        let v: toml::Value = "a = [0, 0.0125, -0.025]"
            .parse::<toml::Table>()
            .unwrap()
            .remove("a")
            .unwrap();
        assert_eq!(e.shown(&v), ["0", "12.5", "-25"]);
        let typed = ["", "12.5", " -25 "].map(str::to_owned);
        assert_eq!(e.read(&typed).unwrap().to_string(), "[0.0, 0.0125, -0.025]");
        assert!(e.read(&["1,5".to_owned()]).is_err());
        assert_eq!(shown(MOVED, &v), "0, 12.5, -25");
        assert_eq!(
            read(MOVED, "0, 12.5, -25", "").unwrap().to_string(),
            "[0.0, 0.0125, -0.025]"
        );
    }

    /// Empty but for the steel's usual density: no value that could pass for
    /// the user's own.
    #[test]
    fn a_new_one_has_no_value() {
        for new in &NEW {
            let New {
                name, shape, more, ..
            } = *new;
            let t: toml::Table = new_foundation(shape, more).parse().unwrap();
            // The steel's usual density alone, to be seen and changed.
            let steel = (t.get("steel")).map(|s| s["density"].as_str());
            let usual = Some(inside::USUAL_DENSITY.1);
            assert_eq!(steel, (shape != "embedded").then_some(usual), "{name}");
            let mut t = t;
            // (That it lies on the ground and which feet it ties is what the
            // name says, not a measure.)
            if let Some(f) = t.get_mut("frame").and_then(toml::Value::as_table_mut) {
                let said = ["on_ground", "ties"].map(|k| f.remove(k).is_some());
                assert_eq!(said, [new.by_its_beams(), name.contains("two by two")]);
            }
            for (key, v) in t.iter().filter(|(k, _)| *k != "steel") {
                let empty = |v: &toml::Value| match v {
                    toml::Value::Table(t) => t.values().all(|v| match v {
                        toml::Value::Table(t) => t.is_empty(),
                        toml::Value::Array(a) => a
                            .iter()
                            .all(|r| r.as_table().is_some_and(toml::Table::is_empty)),
                        _ => false,
                    }),
                    _ => false,
                };
                assert!(UNSHOWN.contains(&key.as_str()) || empty(v), "{name}: {key}");
            }
        }
    }

    /// The fields and tables of `parts` with the way to each, and their names.
    fn named(parts: &[Part], at: &str) -> Vec<(String, &'static str)> {
        let way = |key: &str| format!("{at}.{key}");
        let mut out = Vec::new();
        for p in parts {
            match p {
                Part::One(f) => out.push((way(f.key), f.label)),
                Part::Either(e) => {
                    let fields = e.options.iter().flat_map(|o| o.1);
                    out.extend(fields.map(|f| (way(f.key), f.label)));
                }
                Part::Sub(Sub {
                    key, title, parts, ..
                })
                | Part::Rows(Rows {
                    key, title, parts, ..
                }) => {
                    out.push((way(key), title));
                    out.extend(named(parts, &way(key)));
                }
                Part::Same(_) => {}
            }
        }
        out
    }

    /// The texts in the sources below `dir`, their comments and tests left
    /// out and broken lines joined.
    fn texts(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if path.is_dir() {
                texts(&path, out);
            } else if name.ends_with(".rs") && !name.contains("tests") {
                let all = std::fs::read_to_string(&path).unwrap();
                let code = all.split("\nmod tests {").next().unwrap();
                let code = code.lines().filter(|l| !l.trim_start().starts_with("//"));
                let joined = code.fold(String::new(), |t, l| match t.strip_suffix('\\') {
                    Some(before) => format!("{before}{}", l.trim_start()),
                    None => format!("{t}\n{l}"),
                });
                out.push((name, joined));
            }
        }
    }

    /// A note of the calculation names a field as its page here does, the key
    /// in the file behind: "(page Ground layers, *Stiffness, highest*:
    /// `stiffness_upper`)". A field renamed here is one renamed there.
    #[test]
    fn the_notes_name_the_fields_as_the_pages_do() {
        let pages = [
            ("Measures", named(FOUNDATION, "")),
            ("Ground layers", named(GROUND, "")),
            ("Moved feet", named(MEASURED, "")),
        ];
        let calc =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ohl-foundation-calc/src");
        let mut all = Vec::new();
        texts(&calc, &mut all);
        let mut found = 0;
        for (file, text) in &all {
            // (What is left of the text once every field named was taken out.)
            let mut left = String::new();
            let mut rest = text.as_str();
            while let Some((before, after)) = rest.split_once("page ") {
                left += before;
                rest = after;
                let page = pages
                    .iter()
                    .find(|p| after.starts_with(&format!("{}, *", p.0)));
                let Some((page, fields)) = page else { continue };
                rest = &after[page.len()..];
                while let Some((name, after)) =
                    (rest.strip_prefix(", *")).and_then(|r| r.split_once('*'))
                {
                    rest = after;
                    let key = (rest.strip_prefix(": `"))
                        .or_else(|| rest.strip_prefix(", `"))
                        .and_then(|r| r.split_once('`'));
                    let Some((key, after)) = key else {
                        panic!("{file}: {page}, {name}: no key");
                    };
                    rest = after;
                    // (`head = "fixed"`; `[steel] elasticity`: with the name of
                    // the table, as each has one.)
                    let key = key.split(" = ").next().unwrap();
                    let (table, field) = match key.strip_prefix('[').and_then(|k| k.split_once(']'))
                    {
                        Some((t, f)) => (t, f.trim_start()),
                        None => ("", key),
                    };
                    let is = |way: &str| {
                        let end = format!(".{way}");
                        fields.iter().any(|(w, n)| w.ends_with(&end) && *n == name)
                    };
                    let way = [table, field].into_iter().filter(|s| !s.is_empty());
                    let way = way.collect::<Vec<_>>().join(".");
                    let there = fields.iter().any(|(w, _)| w.ends_with(&format!(".{way}")));
                    assert!(
                        is(&way) || !table.is_empty() && there && is(table),
                        "{file}: page {page} has no {name:?} with the key {key}"
                    );
                    found += 1;
                }
            }
            left += rest;
            let bare = left.lines().find(|l| l.contains('`'));
            assert!(bare.is_none(), "{file}: a key without its field: {bare:?}");
        }
        assert!(found > 50, "{found}");
    }
}
