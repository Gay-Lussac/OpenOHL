// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a library of foundation parts holds, as its page asks for it
//! ([`crate::forms`] for what a table of these is). The rules a value has to
//! keep are the model's (`ohl_foundation_model::parts`).

use ohl_foundation_model::parts::List;

use crate::forms::{
    Choice, Either, Field, GPA, KG_M3, KN, Kind, MM, MM2, MPA, NOT_GIVEN, Part, Rows, Sub, needed,
    open,
};

const fn one(key: &'static str, label: &'static str, kind: Kind, help: &'static str) -> Part {
    Part::One(open(key, label, kind, NOT_GIVEN, help))
}

/// Where the values of an entry come from.
const ORIGINS: &[Choice] = &[
    ("standard", "a class of a standard"),
    ("maker", "its maker's data sheet"),
    ("test", "a test"),
    ("typical", "typical value"),
    ("assumed", "assumed"),
    ("example", "invented, an example"),
];

const ID: Part = Part::One(needed(
    "id",
    "Id",
    Kind::Text,
    "What foundations name it by: letters, digits, - _ and a point. Only one entry of a project has \
     it. Changed, the foundations that name the old one find nothing",
));
const NAME: Part = one("name", "Name", Kind::Text, "In words, for the lists");
const ORIGIN: Part = Part::One(needed(
    "origin",
    "Values from",
    Kind::Choice(ORIGINS),
    "Typical and assumed values have still to be confirmed and are marked so in every result. With \
     invented ones every result says first that it is for no real foundation",
));
const SOURCE: Part = Part::One(needed(
    "source",
    "Document",
    Kind::Text,
    "Which data sheet, approval or standard, of which date",
));
const NOTE: Part = one("note", "Note", Kind::Text, "What else is to be known of it");

const YIELD: Field = open(
    "yield_strength",
    "Yield strength",
    Kind::Quantity(&MPA),
    NOT_GIVEN,
    "As its document says",
);
const TENSILE: Field = open(
    "tensile_strength",
    "Tensile strength",
    Kind::Quantity(&MPA),
    NOT_GIVEN,
    "Where it breaks",
);
const ELASTICITY: Field = open(
    "elasticity",
    "Elasticity of the steel",
    Kind::Quantity(&GPA),
    NOT_GIVEN,
    "Its modulus. It counts for all steel of a foundation, where every entry used there says the \
     same",
);
const DENSITY: Field = open(
    "density",
    "Density of the steel",
    Kind::Quantity(&KG_M3),
    NOT_GIVEN,
    "For its weight, as the modulus for all steel of a foundation",
);

const CONCRETE: &[Part] = &[
    ID,
    NAME,
    ORIGIN,
    SOURCE,
    one(
        "class",
        "Class",
        Kind::Text,
        "The word for it, for a design code's plugin",
    ),
    one(
        "strength",
        "Compressive strength",
        Kind::Quantity(&MPA),
        "On cylinders",
    ),
    one(
        "elasticity",
        "Modulus of elasticity",
        Kind::Quantity(&GPA),
        "With the aggregate used: a class alone does not say it",
    ),
    one(
        "density",
        "Density",
        Kind::Quantity(&KG_M3),
        "With its reinforcement",
    ),
    one(
        "largest_aggregate",
        "Largest aggregate",
        Kind::Quantity(&MM),
        "The size of the largest stones",
    ),
    NOTE,
];

const REINFORCEMENT: &[Part] = &[
    ID,
    NAME,
    ORIGIN,
    SOURCE,
    one(
        "grade",
        "Grade",
        Kind::Text,
        "The word for it, as in the list of bars",
    ),
    Part::One(YIELD),
    Part::One(TENSILE),
    Part::One(ELASTICITY),
    Part::One(DENSITY),
    one(
        "diameters",
        "Bars there are",
        Kind::Several(&MM),
        "Their diameters with commas between: 10 mm, 12 mm. A foundation with another one says so; \
         it is calculated all the same",
    ),
    NOTE,
];

/// The loads a data sheet states for a micropile, in a foundation too.
pub(crate) const STATED_LOADS: Part = Part::Rows(Rows {
    key: "stated_load",
    title: "Loads its data sheet states",
    one: "load",
    help: "What the maker's sheet or an approval says such a pile or its bar takes. Shown beside \
           what is calculated and handed to a design code's plugin, never in place of either",
    parts: &[
        Part::One(needed(
            "what",
            "Kind",
            Kind::Choice(&[
                ("yield", "the steel begins to yield"),
                ("characteristic", "characteristic, before any factor"),
                ("permitted", "permitted, factors taken off"),
            ]),
            "Sheets give all three, and they are not the same",
        )),
        one(
            "pull",
            "Pulled",
            Kind::Quantity(&KN),
            "The load along the pile",
        ),
        one(
            "push",
            "Pushed",
            Kind::Quantity(&KN),
            "The load along the pile",
        ),
        one(
            "condition",
            "For",
            Kind::Text,
            "What it holds for: the bar alone, so much grout round it",
        ),
        one(
            "source",
            "Document",
            Kind::Text,
            "Which sheet or approval, of which date",
        ),
    ],
});

const MICROPILE: &[Part] = &[
    ID,
    NAME,
    ORIGIN,
    SOURCE,
    one(
        "drill_diameter",
        "Diameter of the hole",
        Kind::Quantity(&MM),
        "The drilled hole's",
    ),
    Part::Either(Either {
        label: "Bar",
        help: "By the area its data sheet gives, or a plain bar by its diameter",
        options: &[
            (
                "by its area",
                &[open(
                    "bar_area",
                    "Area of the bar",
                    Kind::Quantity(&MM2),
                    NOT_GIVEN,
                    "The one of its data sheet, new. A hollow bar with a thread has less than the \
                     ring between its diameters: worked out from them it would be too much",
                )],
            ),
            (
                "by its diameter",
                &[open(
                    "bar_diameter",
                    "Diameter of the bar",
                    Kind::Quantity(&MM),
                    NOT_GIVEN,
                    "Of a plain solid bar: the full circle carries",
                )],
            ),
        ],
    }),
    one(
        "bar_outside",
        "Width of a hollow bar",
        Kind::Quantity(&MM),
        "Outside, over its thread. For the drawing only: what carries is its area",
    ),
    one(
        "bar_inside",
        "Its hole",
        Kind::Quantity(&MM),
        "The diameter of the hole in the bar. For the drawing only",
    ),
    one(
        "bar_yield",
        "Yield strength of the bar",
        Kind::Quantity(&MPA),
        "As its data sheet says",
    ),
    one(
        "bar_tensile",
        "Tensile strength of the bar",
        Kind::Quantity(&MPA),
        "Where it breaks",
    ),
    one(
        "elasticity",
        "Elasticity of the steel",
        Kind::Quantity(&GPA),
        "Of the bar and the casing",
    ),
    one(
        "grout_strength",
        "Strength of the grout",
        Kind::Quantity(&MPA),
        "In compression",
    ),
    one(
        "grout_elasticity",
        "Elasticity of the grout",
        Kind::Quantity(&GPA),
        "Its modulus",
    ),
    NOTE,
    Part::Sub(Sub {
        key: "casing",
        title: "Casing",
        help: "A steel tube that stays round the upper part. How far down it goes is each \
               foundation's own",
        inline: true,
        parts: &[
            Part::One(needed(
                "diameter",
                "Outer diameter",
                Kind::Quantity(&MM),
                "Of the tube",
            )),
            Part::One(needed(
                "wall",
                "Wall",
                Kind::Quantity(&MM),
                "Its thickness, new",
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
    }),
    STATED_LOADS,
];

const ANCHOR_BOLT: &[Part] = &[
    ID,
    NAME,
    ORIGIN,
    SOURCE,
    one(
        "diameter",
        "Diameter",
        Kind::Quantity(&MM),
        "Of the bolt in the concrete",
    ),
    one(
        "thread_area",
        "Area in the thread",
        Kind::Quantity(&MM2),
        "The one that carries there, as its document says. Not given: 0.6 of the shank's, on the \
         safe side",
    ),
    one("grade", "Grade", Kind::Text, "The word for its steel"),
    Part::One(YIELD),
    Part::One(TENSILE),
    Part::One(ELASTICITY),
    Part::One(DENSITY),
    one(
        "end",
        "Held at the end by",
        Kind::Choice(&[("plate", "a plate"), ("nut", "a nut"), ("hook", "a hook")]),
        "What the bolt pulls on the concrete with",
    ),
    one(
        "end_size",
        "Size of the end",
        Kind::Quantity(&MM),
        "The side of the plate, the width of the nut across its flats, or the length of the hook",
    ),
    one(
        "end_thickness",
        "Thickness of the end",
        Kind::Quantity(&MM),
        "Of the plate, or the height of the nut",
    ),
    NOTE,
];

/// The fields of an entry of `list` (none: it is of another library).
pub(crate) const fn of(list: List) -> &'static [Part] {
    match list {
        List::Concrete => CONCRETE,
        List::Reinforcement => REINFORCEMENT,
        List::Micropile => MICROPILE,
        List::AnchorBolt => ANCHOR_BOLT,
        List::Bolt | List::Material => &[],
    }
}

/// What a list holds.
pub(crate) const fn help(list: List) -> &'static str {
    match list {
        List::Concrete => "For the concrete of a foundation",
        List::Reinforcement => "For the bars in chimneys, pads, blocks and beams",
        List::Micropile => "Hole, bar, casing and grout of a pile. Its length is each foundation's",
        List::AnchorBolt => "For base plates. Their pattern and length are each foundation's",
        List::Bolt | List::Material => "",
    }
}

const fn rows(list: List, key: &'static str, title: &'static str) -> Part {
    Part::Rows(Rows {
        key,
        title,
        one: "entry",
        help: help(list),
        parts: of(list),
    })
}

/// A library's file.
pub(crate) const LIBRARY: &[Part] = &[
    one("format", "", Kind::Text, ""),
    one("version", "", Kind::Number, ""),
    one("name", "Name", Kind::Text, "Of the library"),
    one("note", "Note", Kind::Text, "On the library"),
    rows(List::Concrete, "concrete", "Concrete"),
    rows(List::Reinforcement, "reinforcement", "Reinforcing steel"),
    rows(List::Micropile, "micropile", "Micropiles"),
    rows(List::AnchorBolt, "anchor_bolt", "Anchor bolts"),
];

/// The name of a list.
pub(crate) fn title(list: List) -> &'static str {
    (LIBRARY.iter())
        .find_map(|p| match p {
            Part::Rows(r) if r.key == list.key() => Some(r.title),
            _ => None,
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::tests::{keys, known};
    use ohl_foundation_model::parts::{Entry, EntryOrigin};

    #[test]
    fn every_key_of_an_entry_has_its_field() {
        for list in List::OWN {
            let text = "id = \"a\"\norigin = \"example\"\nsource = \"s\"\nzz = 1\n";
            let e = Entry::read(list, &toml::from_str(text).unwrap()).unwrap_err();
            let mut theirs = known(&e);
            theirs.extend(["id", "name", "origin", "source", "note"].map(str::to_owned));
            let mut ours: Vec<String> = keys(of(list)).into_iter().map(str::to_owned).collect();
            theirs.sort();
            ours.sort();
            assert_eq!(ours, theirs, "{}", list.key());
            assert!(!title(list).is_empty() && !help(list).is_empty());
        }
        let ours: Vec<&str> = ORIGINS.iter().map(|c| c.0).collect();
        assert_eq!(ours, EntryOrigin::ALL.map(|o| o.0));
    }
}
