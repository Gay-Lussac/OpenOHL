// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the steel defined inside a foundation comes to under a structure: where
//! it lies, what is in the same place, the concrete over it, what all of it
//! takes. By geometry from the measures given; no verdict. The panel and the
//! command line show the same.

use std::collections::HashSet;

use ohl_document::{Column, Document, Table};
pub use ohl_foundation_calc::column::feet_higher;
use ohl_foundation_calc::feet::Places;
use ohl_foundation_calc::report::with_places;
use ohl_foundation_model::bodies::Body;
use ohl_foundation_model::clash::{Clash, Clashes, Cover, alike};
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Inside, Profiles, What};
use ohl_foundation_model::problem::Problem;
use ohl_foundation_model::quantities::Quantities;
use ohl_foundation_model::steel::{InsideParts, mm};

/// How much less than the cover given is said, m.
const SHORT: f64 = 0.0005;

/// All of it.
pub struct SteelInside {
    /// Where every bar and piece lies.
    pub inside: Inside,
    /// What is in the same place, alike together.
    pub clashes: Vec<Clashes>,
    /// Where each clash is, by the foot it is under.
    pub places: Vec<(Option<usize>, [f64; 3])>,
    /// The least concrete over each kind.
    pub covers: Vec<Cover>,
    /// The covers given, by kind, m.
    pub given: Vec<(What, f64)>,
    /// What all of it takes.
    pub quantities: Quantities,
    /// What is said at a field or a table.
    pub said: Vec<Problem>,
    /// How its concrete is called.
    pub called: Corners,
    /// What clashes.
    parts: HashSet<(Option<usize>, What, usize)>,
}

/// The cover given for `what`, and the way to it.
fn cover_given(p: &InsideParts, what: What) -> Option<(f64, String)> {
    use What::{AboveAcross, AboveAlong, BelowAcross, BelowAlong, Link, Starter, Upright};
    let base = p.base;
    let (given, table) = match what {
        Upright | Link if base == "block" => (p.cage?.cover, "bars"),
        Upright | Starter | Link => (p.cage?.cover, "chimney_bars"),
        BelowAlong | BelowAcross | AboveAlong | AboveAcross => (p.pad?.cover, "pad_bars"),
        _ => return None,
    };
    Some((given?.si(), format!("{base}.{table}.cover")))
}

/// The table `what` is defined in.
fn table_of(p: &InsideParts, what: What) -> String {
    let base = p.base;
    let table = match what {
        What::Stub => "stub",
        What::Cleat | What::CleatBolt => "stub.cleat.0",
        What::EndPlate => "stub.end_plate",
        What::BasePlate | What::Grout => "base_plate",
        What::AnchorBolt | What::BoltEnd => "base_plate.bolts",
        What::ShearKey => "base_plate.shear_key",
        What::Upright | What::Link if base == "block" => "bars",
        What::Upright | What::Starter | What::Link => "chimney_bars",
        What::BelowAlong => "pad_bars.below_along",
        What::BelowAcross => "pad_bars.below_across",
        What::AboveAlong => "pad_bars.above_along",
        What::AboveAcross => "pad_bars.above_across",
        What::BeamAbove => return "frame.bars.above".into(),
        What::BeamBelow => return "frame.bars.below".into(),
        What::BeamLink => return "frame.bars.links".into(),
        What::Ring => "pile_head_bars",
    };
    format!("{base}.{table}")
}

fn problem(at: String, text: String) -> Problem {
    Problem {
        at,
        with: Vec::new(),
        of: String::new(),
        text,
    }
}

/// Under which foot, in words.
pub fn of_foot(k: Option<usize>, feet: usize) -> String {
    match k {
        Some(k) if feet > 1 => format!(", foot {}", k + 1),
        _ => String::new(),
    }
}

/// `c` in words.
pub fn clash_words(c: &Clashes, feet: usize) -> String {
    let [a, b] = c.what.map(What::words);
    let [(_, m), (_, n)] = c.worst.parts;
    let times = if c.number == 1 {
        "once".to_owned()
    } else {
        format!("{} times", c.number)
    };
    let of_beam = |w: What| matches!(w, What::BeamAbove | What::BeamBelow);
    let what_to_do = if c.what.into_iter().all(of_beam) {
        "; say which beams' bars lie over the others' (page Measures, *Lie over the others*)"
    } else {
        ""
    };
    format!(
        "{a} runs into {b}: {times}, at most {} deep (numbers {m} and {n}{}){what_to_do}",
        mm(c.worst.by),
        of_foot(c.worst.foot, feet)
    )
}

/// What `f` takes under `feet`, each `higher` above its surface than given
/// ([`feet_higher`]), as every program of OpenOHL counts it.
pub fn quantities(
    f: &FoundationType,
    feet: &[[f64; 3]],
    higher: &[f64],
    profiles: &Profiles,
) -> Quantities {
    taken(f, feet, higher, profiles).2
}

/// Its bodies, the steel inside them and what all of it comes to.
fn taken(
    f: &FoundationType,
    feet: &[[f64; 3]],
    higher: &[f64],
    profiles: &Profiles,
) -> (Vec<Body>, Inside, Quantities) {
    let bodies = f.bodies_higher(feet, higher, None);
    let inside = f.inside_of(feet, &bodies, profiles);
    let quantities = f.quantities_of(feet.len(), &bodies, &inside);
    (bodies, inside, quantities)
}

impl SteelInside {
    /// What `f` comes to under `feet` in `ground`, where a chimney down a slope
    /// is longer (none: nothing of the steel is given).
    pub fn of(
        f: &FoundationType,
        feet: &[[f64; 3]],
        ground: Option<&GroundProfile>,
        profiles: &Profiles,
    ) -> Option<Self> {
        if !f.has_inside() || feet.is_empty() {
            return None;
        }
        let higher = feet_higher(f, ground, feet);
        let (bodies, inside, quantities) = taken(f, feet, &higher, profiles);
        let all: Vec<Clash> = inside.clashes();
        let covers = inside.covers(&bodies);
        let clashes = alike(&all);
        let p = f.inside_parts();
        let mut said = Vec::new();
        for c in &clashes {
            // (At what is defined later in the file: what was typed last.)
            let at = c.what.map(|w| table_of(&p, w));
            let text = clash_words(c, feet.len());
            said.push(problem(at[0].clone(), text.clone()));
            if at[1] != at[0] {
                said.push(problem(at[1].clone(), text));
            }
        }
        for c in &covers {
            let where_ = of_foot(c.of.0, feet.len());
            if let Some((given, at)) = cover_given(&p, c.what) {
                if c.least < given - SHORT {
                    said.push(problem(
                        at,
                        format!(
                            "{} number {}{where_}: only {} of concrete over it",
                            c.what.words(),
                            c.of.1,
                            mm(c.least.max(0.0))
                        ),
                    ));
                }
            } else if c.least < 0.0 {
                said.push(problem(
                    table_of(&p, c.what),
                    format!(
                        "{} number {}{where_} stands out of the concrete by {}",
                        c.what.words(),
                        c.of.1,
                        mm(-c.least)
                    ),
                ));
            }
        }
        for (what, diameter) in thickest(&inside) {
            if let Some((given, at)) = cover_given(&p, what)
                && given < diameter - 1e-9
            {
                said.push(problem(
                    at,
                    format!(
                        "less than the diameter of the {} it covers, {}",
                        what.words(),
                        mm(diameter)
                    ),
                ));
            }
        }
        let parts = (all.iter())
            .flat_map(|c| {
                c.parts
                    .into_iter()
                    // (A slab's bars clash with a foot's.)
                    .flat_map(|(w, n)| [(c.foot, w, n), (None, w, n)])
            })
            .collect();
        let given = (covers.iter())
            .filter_map(|c| Some((c.what, cover_given(&p, c.what)?.0)))
            .collect();
        Some(Self {
            places: all.iter().map(|c| (c.foot, c.at)).collect(),
            given,
            inside,
            clashes,
            covers,
            quantities,
            said,
            called: Corners::of(f),
            parts,
        })
    }

    /// Whether bar or piece `nr` of `what` under `foot` runs into something.
    pub fn clashes(&self, foot: Option<usize>, what: What, nr: usize) -> bool {
        self.parts.contains(&(foot, what, nr))
    }
}

/// The outermost kinds of bar with their diameter, m.
fn thickest(inside: &Inside) -> Vec<(What, f64)> {
    let mut out: Vec<(What, f64)> = Vec::new();
    for b in &inside.bars {
        if !out.iter().any(|o| o.0 == b.what) {
            out.push((b.what, b.diameter));
        }
    }
    out
}

/// A length to the centimetre.
fn metres(v: f64) -> String {
    format!("{v:.2}")
}

fn kg(v: Option<f64>) -> String {
    v.map_or_else(|| "not known".to_owned(), |v| format!("{v:.1}"))
}

fn grade(g: &str) -> String {
    if g.is_empty() {
        "not given".to_owned()
    } else {
        g.to_owned()
    }
}

impl SteelInside {
    /// What it takes as tables: the bars, by diameter, the other steel, the
    /// concrete.
    pub fn tables(&self) -> Vec<(&'static str, Table)> {
        let q = &self.quantities;
        let (text, num) = (Column::text, Column::num);
        let mut bars = Table::new(vec![
            text("Bars"),
            num("\u{d8}, mm"),
            text("Grade"),
            num("Number"),
            num("Each, m"),
            num("Bends each"),
            num("All, m"),
            num("Weight, kg"),
        ]);
        for b in &q.bars {
            let laps = match b.laps {
                0 => String::new(),
                1 => ", 1 lap in each".into(),
                n => format!(", {n} laps in each"),
            };
            bars.row(vec![
                format!("{}{laps}", b.what.words()),
                mm(b.diameter).trim_end_matches(" mm").to_owned(),
                grade(&b.grade),
                b.number.to_string(),
                metres(b.each),
                b.bends.to_string(),
                metres(b.length()),
                kg(b.mass),
            ]);
        }
        let mut by = Table::new(vec![
            num("\u{d8}, mm"),
            text("Grade"),
            num("Length, m"),
            num("Bends"),
            num("Weight, kg"),
        ]);
        for d in q.by_diameter() {
            by.row(vec![
                mm(d.diameter).trim_end_matches(" mm").to_owned(),
                grade(&d.grade),
                metres(d.length),
                d.bends.to_string(),
                kg(d.mass),
            ]);
        }
        let mut pieces = Table::new(vec![
            text("Other steel"),
            text("Of"),
            num("Number"),
            num("Each, m"),
            num("Weight, kg"),
        ]);
        for p in &q.pieces {
            pieces.row(vec![
                p.what.words().to_owned(),
                p.made_of.clone(),
                p.number.to_string(),
                p.each.map_or(String::new(), metres),
                kg(p.mass),
            ]);
        }
        let mut concrete = Table::new(vec![
            text("Concrete"),
            num("Number"),
            num("Volume, m\u{b3}"),
            num("Formwork, m\u{b2}"),
        ]);
        for c in &q.concrete {
            concrete.row(vec![
                self.called.said(c.part.words()),
                c.number.to_string(),
                metres(c.volume),
                metres(c.formwork),
            ]);
        }
        concrete.row(vec![
            "all".into(),
            String::new(),
            metres(q.volume()),
            metres(q.formwork()),
        ]);
        if q.grout > 0.0 {
            concrete.row(vec![
                "grout".into(),
                String::new(),
                format!("{:.4}", q.grout),
                String::new(),
            ]);
        }
        let mut out = vec![
            ("Bars", bars),
            ("Bars by diameter", by),
            ("Other steel", pieces),
            ("Concrete", concrete),
        ];
        out.retain(|t| !t.1.rows.is_empty());
        out
    }

    /// The tables one below the other, and what is not in them.
    pub fn csv(&self) -> String {
        let mut out = String::new();
        for (_, t) in self.tables() {
            out.push_str(&t.csv());
            out.push('\n');
        }
        for n in &self.quantities.not_counted {
            out.push_str(&ohl_core::text::csv_field(&format!("Not counted: {n}")));
            out.push('\n');
        }
        out
    }
}

/// What the numbers of all this are.
pub const HOW: &str = "By geometry from the measures given, no verdict. A clash is two pieces of \
     steel in the same place by more than 1 mm; bars tied to each other touch. Bends are taken \
     sharp: a bar bent with a radius is a little shorter. Nothing here says that the steel is \
     enough.";

/// The part of a report on the steel inside `f` under `feet` in `ground`:
/// nothing where nothing of it is given.
pub fn in_report(
    doc: &mut Document,
    f: &FoundationType,
    feet: &[[f64; 3]],
    ground: &GroundProfile,
    profiles: &Profiles,
) {
    let Some(s) = SteelInside::of(f, feet, Some(ground), profiles) else {
        return;
    };
    let from = doc.blocks.len();
    doc.h2("The steel inside and what the foundation takes");
    doc.para(HOW);
    let n = s.quantities.feet;
    if s.clashes.is_empty() {
        doc.para("No clash found.");
    } else {
        doc.para("In the same place:");
        doc.list(s.clashes.iter().map(|c| clash_words(c, n)).collect());
    }
    if !s.covers.is_empty() {
        let mut t = Table::new(vec![
            Column::text("Concrete over"),
            Column::num("Least, mm"),
            Column::num("Given, mm"),
            Column::text("At"),
        ]);
        let short = |v: f64| mm(v).trim_end_matches(" mm").to_owned();
        for c in &s.covers {
            let given = s.given.iter().find(|g| g.0 == c.what).map(|g| g.1);
            t.row_flagged(
                vec![
                    c.what.words().to_owned(),
                    short(c.least),
                    given.map_or(String::new(), short),
                    format!("number {}{}", c.of.1, of_foot(c.of.0, n)),
                ],
                c.least < given.unwrap_or(0.0) - SHORT,
            );
        }
        doc.table(t);
    }
    if n > 1 {
        doc.para(format!("Quantities, all {n} feet together:"));
    }
    for (_, t) in s.tables() {
        doc.table(t);
    }
    if !s.quantities.not_counted.is_empty() {
        doc.para("Not counted:");
        doc.list(s.quantities.not_counted.clone());
    }
    if !s.inside.open.is_empty() {
        doc.para("Not given:");
        doc.list(
            s.inside
                .open
                .iter()
                .map(|o| format!("{}: {}", o.at, o.text))
                .collect(),
        );
    }
    with_places(&mut doc.blocks[from..], &Places::of_foundation(f));
}
