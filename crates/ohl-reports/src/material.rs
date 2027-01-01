// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The material per structure (roadmap O34): the bill of parts
//! ([`ohl_bom::parts`]) as a printable page — the parts of every
//! structure with where each comes from, and the parts of all of them
//! added up. Quantities and masses are the bill's own; no prices.

use std::collections::{BTreeMap, BTreeSet};

use ohl_bom::parts::{NOT_IN_LIBRARY, PartTotal, PartsBill, quantity_text};
use ohl_document::{Block, Column, Document, Flag, Judgement, Table};
use ohl_line::{Line, Point};

use crate::{Report, gis, opt};

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line, its structure types resolved.
    pub line: &'a Line,
    /// Its bill of parts.
    pub bill: &'a PartsBill,
    /// The structures taken, by id (none: every one).
    pub structures: Option<&'a BTreeSet<String>>,
    /// Where the parts library comes from, in words.
    pub library: &'a str,
    /// What the library's items refer to that it does not hold.
    pub missing: &'a [String],
    /// Each structure on a printed page of its own.
    pub page_each: bool,
}

/// One structure's material.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureMaterial {
    /// Its id.
    pub structure: String,
    /// Its type (empty: none).
    pub structure_type: String,
    /// Its extension (empty: none).
    pub extension: String,
    /// Its routes.
    pub routes: Vec<String>,
    /// Where it stands.
    pub position: Point,
    /// Its parts, by id.
    pub parts: Vec<PartTotal>,
    /// Per part of `parts`: where it comes from, with how many.
    pub from: Vec<String>,
    /// What is not counted at it, and why.
    pub not_counted: Vec<String>,
}

impl StructureMaterial {
    /// Its mass, kg, and how many of its parts give none.
    pub fn mass(&self) -> (f64, usize) {
        mass(&self.parts)
    }
}

/// The mass of `parts`, kg, and how many of them give none.
fn mass(parts: &[PartTotal]) -> (f64, usize) {
    (
        parts.iter().filter_map(|p| p.mass_kg).sum(),
        parts.iter().filter(|p| p.mass_kg.is_none()).count(),
    )
}

/// The material of the structures taken.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Material {
    /// The structures, in the line's order.
    pub structures: Vec<StructureMaterial>,
    /// The parts of all of them added up, by id.
    pub totals: Vec<PartTotal>,
    /// What is not counted anywhere, or at every structure alike.
    pub not_counted: Vec<String>,
}

/// The material of the structures of `inp`.
///
/// Expected cost: linear in the bill's rows.
pub fn material(inp: &Inputs<'_>) -> Material {
    let ids: Vec<String> = inp
        .line
        .structures
        .iter()
        .filter(|s| inp.structures.is_none_or(|t| t.contains(&s.id)))
        .map(|s| s.id.clone())
        .collect();
    let bill = inp.bill.for_structures(&ids);
    let mut parts: BTreeMap<String, Vec<PartTotal>> = BTreeMap::new();
    for (structure, total) in bill.per_structure() {
        parts.entry(structure).or_default().push(total);
    }
    let mut from: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    for r in &bill.rows {
        let via = if r.via.is_empty() {
            String::new()
        } else {
            format!(", in {}", r.via.join(" ➡ "))
        };
        from.entry((&r.structure, &r.part))
            .or_default()
            .push(format!("{} ({}{via})", quantity_text(r.quantity), r.source));
    }
    let mut notes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut not_counted: Vec<String> = inp
        .missing
        .iter()
        .map(|m| format!("NOT COUNTED — parts library: {m}"))
        .collect();
    for n in &bill.notes {
        let words = match crate::warns(&n.text) {
            true => n.text.clone(),
            false => format!("NOT COUNTED — {}", n.text),
        };
        match &n.structure {
            Some(s) => notes.entry(s).or_default().push(words),
            None => not_counted.push(words),
        }
    }
    let routes = inp.line.structure_routes();
    let versions = ohl_loads::route_types::TypeVersions::of(inp.line);
    let taken: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    let structures = inp
        .line
        .structures
        .iter()
        .filter(|s| taken.contains(s.id.as_str()))
        .map(|s| {
            let parts = parts.remove(&s.id).unwrap_or_default();
            StructureMaterial {
                structure: s.id.clone(),
                structure_type: versions.type_of(s).unwrap_or_default().to_owned(),
                extension: s.extension.clone().unwrap_or_default(),
                routes: routes.get(&s.id).cloned().unwrap_or_default(),
                position: s.position,
                from: parts
                    .iter()
                    .map(|p| {
                        from.get(&(s.id.as_str(), p.part.as_str()))
                            .map_or(String::new(), |f| f.join("; "))
                    })
                    .collect(),
                parts,
                not_counted: notes.remove(s.id.as_str()).unwrap_or_default(),
            }
        })
        .collect();
    Material {
        structures,
        totals: bill.totals,
        not_counted,
    }
}

/// How the values are defined.
pub fn definitions(inp: &Inputs<'_>) -> Vec<String> {
    vec![
        format!(
            "Parts library: {}. The quantities and masses are those of Bill of materials: parts.",
            inp.library
        ),
        "Per structure: the parts of its structure type, of its extension and of the insulator \
         assemblies its wires hang on; a part from several of them is one row, with how many come \
         from where."
            .into(),
        "Mass: quantity × the mass the library gives for one; a part that gives none is counted, \
         without its mass."
            .into(),
        "Not in it: the wires and jumpers, the spacers, dampers and other hardware along the \
         spans, the drums (Bill of materials), the foundations (Bill of materials: parts › \
         Foundations), prices."
            .into(),
    ]
}

/// What it holds, in one line.
pub fn verdict(m: &Material) -> String {
    let (kg, without) = mass(&m.totals);
    let mut out = format!(
        "{} structures, {} different parts, {:.1} kg",
        m.structures.len(),
        m.totals.len(),
        kg
    );
    if without > 0 {
        out.push_str(&format!(" without {without} parts that give no mass"));
    }
    out.push('.');
    let open = m
        .structures
        .iter()
        .filter(|s| !s.not_counted.is_empty())
        .count();
    if open > 0 {
        out.push_str(&format!(
            " NOT COUNTED in full: {open} structures, said at each."
        ));
    }
    if !m.not_counted.is_empty() {
        out.push_str(" NOT COUNTED for several structures: see the top of the report.");
    }
    out
}

/// How it is judged: values only where everything is counted.
pub fn judged(m: &Material) -> Judgement {
    if m.not_counted.is_empty() && m.structures.iter().all(|s| s.not_counted.is_empty()) {
        Judgement::ValuesOnly
    } else {
        Judgement::NotAllChecked
    }
}

/// A part's keys (a supplier's code, …) in words.
fn keys(p: &PartTotal) -> String {
    p.keys
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The columns of a list of parts, after `first`.
fn part_columns(first: &[&str], last: &[Column]) -> Vec<Column> {
    first
        .iter()
        .map(|c| Column::text(*c))
        .chain([
            Column::text("Part"),
            Column::text("Description"),
            Column::num("Quantity"),
            Column::text("Unit"),
            Column::num("Mass (kg)"),
        ])
        .chain(last.iter().cloned())
        .collect()
}

/// A part's cells of [`part_columns`].
fn part_cells(p: &PartTotal) -> Vec<String> {
    vec![
        p.part.clone(),
        if p.missing {
            NOT_IN_LIBRARY.to_owned()
        } else {
            p.description.clone()
        },
        quantity_text(p.quantity),
        p.unit.clone(),
        opt(p.mass_kg, 3),
    ]
}

/// Every structure's parts, a row per structure and part.
pub fn table(m: &Material) -> Table {
    let mut t = Table::new(part_columns(
        &["Structure", "Type", "Extension", "Routes"],
        &[Column::text("From"), Column::text("Keys")],
    ));
    for s in &m.structures {
        for (p, from) in s.parts.iter().zip(&s.from) {
            let mut cells = vec![
                s.structure.clone(),
                s.structure_type.clone(),
                s.extension.clone(),
                s.routes.join("; "),
            ];
            cells.extend(part_cells(p));
            cells.extend([from.clone(), keys(p)]);
            t.row_flagged(cells, not_counted(p.missing));
        }
    }
    t
}

/// The flag of a row not counted (in full).
fn not_counted(is: bool) -> Flag {
    if is {
        Flag::Note("not counted")
    } else {
        Flag::None
    }
}

/// The parts added up.
pub fn totals_table(m: &Material) -> Table {
    let mut t = Table::new(part_columns(
        &[],
        &[Column::num("Structures"), Column::text("Keys")],
    ));
    for p in &m.totals {
        let mut cells = part_cells(p);
        cells.extend([p.structures.len().to_string(), keys(p)]);
        t.row_flagged(cells, not_counted(p.missing));
    }
    t
}

/// A row per structure: how many parts, its mass, what is not counted.
pub fn structures_table(m: &Material) -> Table {
    let mut t = Table::new(vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::text("Extension"),
        Column::text("Routes"),
        Column::num("Different parts"),
        Column::num("Mass (kg)"),
        Column::text("Note"),
    ]);
    for s in &m.structures {
        let (kg, without) = s.mass();
        let mut note = s.not_counted.clone();
        if without > 0 {
            note.push(format!("{without} parts give no mass"));
        }
        t.row_flagged(
            vec![
                s.structure.clone(),
                s.structure_type.clone(),
                s.extension.clone(),
                s.routes.join("; "),
                s.parts.len().to_string(),
                format!("{kg:.3}"),
                note.join("; "),
            ],
            not_counted(!s.not_counted.is_empty()),
        );
    }
    t
}

/// The report of `m`, made from `inp`.
pub fn report(inp: &Inputs<'_>, m: &Material, title: &str, date: &str) -> Report {
    let mut d = Document::new("Material per structure", title, date);
    let not_safe = not_safe(m);
    let words = crate::head_line(&verdict(m), &not_safe);
    crate::head(&mut d, judged(m), words.clone(), &not_safe);
    d.h2("What it holds");
    d.list(definitions(inp));
    d.h2("All structures");
    d.table(totals_table(m));
    d.h2("Structure by structure");
    for s in &m.structures {
        if inp.page_each {
            d.blocks.push(Block::PageBreak);
        }
        d.h3(&s.structure);
        let mut of = vec![if s.structure_type.is_empty() {
            "no structure type".to_owned()
        } else {
            format!("Type {}", s.structure_type)
        }];
        if !s.extension.is_empty() {
            of.push(format!("extension {}", s.extension));
        }
        if !s.routes.is_empty() {
            of.push(format!("route {}", s.routes.join("; ")));
        }
        let (kg, without) = s.mass();
        of.push(format!("{kg:.1} kg"));
        if without > 0 {
            of.push(format!("{without} parts give no mass"));
        }
        d.para(of.join(" · "));
        if !s.not_counted.is_empty() {
            d.list(s.not_counted.clone());
        }
        if s.parts.is_empty() {
            d.para("No part.");
            continue;
        }
        let mut t = Table::new(part_columns(&[], &[Column::text("From")]));
        for (p, from) in s.parts.iter().zip(&s.from) {
            let mut cells = part_cells(p);
            cells.push(from.clone());
            t.row_flagged(cells, not_counted(p.missing));
        }
        d.table(t);
    }
    Report {
        document: d,
        table: table(m),
        others: vec![
            ("structures", structures_table(m).into()),
            ("totals", totals_table(m).into()),
        ],
        layers: Some(gis::material_layers(m).into()),
        verdict: words,
        not_safe,
        notes: definitions(inp),
    }
}

/// The most notes of single structures that stand under the head line (every
/// one stands at its structure in the page and in the table of the
/// structures); one not on the safe side or not checked always does.
const SAID: usize = 20;

/// What is not counted, and what the bill says is not on the safe side.
fn not_safe(m: &Material) -> Vec<String> {
    let each = || m.structures.iter().flat_map(|s| &s.not_counted);
    let (mut out, mut said) = (m.not_counted.clone(), 0);
    for n in each() {
        said += 1;
        if said <= SAID || crate::warns(n) {
            out.push(n.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use ohl_bom::parts::{PartsLibrary, parts_bill};

    use super::*;
    use crate::tests::root;

    fn made() -> (Line, PartsBill) {
        let ex = root().join("examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
        let types = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
        let ins = ohl_structures::InsulatorLibrary::load_dir(&ex.join("Insulators")).unwrap();
        let line = line.resolve(&types, &ins).unwrap();
        let bill = parts_bill(&line, &PartsLibrary::load(&ex).unwrap());
        (line, bill)
    }

    fn inputs<'a>(line: &'a Line, bill: &'a PartsBill) -> Inputs<'a> {
        Inputs {
            line,
            bill,
            structures: None,
            library: "parts.ohlparts",
            missing: &[],
            page_each: false,
        }
    }

    /// The page holds the bill's numbers: every structure's parts, added
    /// up they are the totals; where a part comes from adds up to it.
    #[test]
    fn the_bills_own_numbers() {
        let (line, bill) = made();
        let m = material(&inputs(&line, &bill));
        assert_eq!(m.structures.len(), line.structures.len());
        assert_eq!(m.totals, bill.totals);
        let per: Vec<(String, PartTotal)> = m
            .structures
            .iter()
            .flat_map(|s| s.parts.iter().map(|p| (s.structure.clone(), p.clone())))
            .collect();
        assert_eq!(per, bill.per_structure());
        assert!(!per.is_empty());
        let mut sums: BTreeMap<&str, f64> = BTreeMap::new();
        for (s, p) in &per {
            *sums.entry(&p.part).or_default() += p.quantity;
            let rows: f64 = bill
                .rows
                .iter()
                .filter(|r| r.structure == *s && r.part == p.part)
                .map(|r| r.quantity)
                .sum();
            assert!((rows - p.quantity).abs() < 1e-9);
        }
        for t in &m.totals {
            assert!((sums[t.part.as_str()] - t.quantity).abs() < 1e-9, "{t:?}");
        }
        let r = report(&inputs(&line, &bill), &m, "Example", "2026-12-25");
        assert_eq!(r.table.rows.len(), per.len());
        let html = r.document.html();
        assert!(!html.contains("http"));
        for s in &line.structures {
            assert!(html.contains(&format!("<h3>{}</h3>", s.id)));
        }
        assert_eq!(
            r.layers.unwrap().get()[0].layer.features.len(),
            line.structures.len()
        );
    }

    /// Only the structures taken, their totals only; what the library does
    /// not hold is said first and the headline is not a plain one.
    #[test]
    fn a_part_of_the_line_and_what_is_not_counted() {
        let (line, bill) = made();
        let one: BTreeSet<String> = [line.structures[1].id.clone()].into();
        let inp = Inputs {
            structures: Some(&one),
            page_each: true,
            ..inputs(&line, &bill)
        };
        let m = material(&inp);
        assert_eq!(m.structures.len(), 1);
        assert_eq!(
            m.totals,
            bill.for_structures(&[line.structures[1].id.clone()]).totals
        );
        let page = report(&inp, &m, "Example", "2026-12-25").document;
        assert_eq!(
            page.blocks
                .iter()
                .filter(|b| **b == Block::PageBreak)
                .count(),
            1
        );

        let none = parts_bill(&line, &PartsLibrary::default());
        let inp = inputs(&line, &none);
        let m = material(&inp);
        assert!(m.totals.is_empty());
        assert_eq!(judged(&m), Judgement::NotAllChecked);
        assert!(
            verdict(&m).contains("NOT COUNTED in full"),
            "{}",
            verdict(&m)
        );
        assert!(m.structures.iter().any(|s| {
            s.not_counted
                .iter()
                .any(|n| n.contains("not in the parts library"))
        }));
        let r = report(&inp, &m, "Example", "2026-12-25");
        assert!(r.not_safe.iter().all(|n| n.starts_with("NOT COUNTED")));
    }
}
