// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The equipment fixed to a line's structures (`[[equipment]]` of their types,
//! [`ohl_structures::equipment`]) in its bill of materials: how many of each
//! name and weight, on which structures (2026-12-27). No price: a cost file
//! has none for it. Its weight is no part of a structure's steel.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ohl_line::{Line, Structure};
use ohl_structures::{StructureLibrary, StructureType};
use serde::Serialize;

/// One piece of a structure type.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its name (none given: its place in the type's list).
    pub name: String,
    /// It has a name of its own.
    pub named: bool,
    /// Its weight with its brackets, N (none: not given).
    pub weight: Option<f64>,
}

/// The pieces of `t`.
pub fn pieces(t: &StructureType) -> Vec<Piece> {
    let named = |l: &Option<String>| l.as_deref().is_some_and(|l| !l.trim().is_empty());
    (t.equipment.iter().enumerate())
        .map(|(k, e)| Piece {
            name: e.name(k),
            named: named(&e.label),
            weight: e.weight.map(|w| w.si()),
        })
        .collect()
}

/// Pieces of one name and weight.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EquipmentCount {
    /// Their name; of pieces without one the structure type's too.
    pub item: String,
    /// The weight of one, N (none: not given).
    pub weight_n: Option<f64>,
    /// How many.
    pub count: usize,
    /// The structures they are on.
    pub structures: Vec<String>,
}

impl EquipmentCount {
    /// Name and weight, as a row of the bill says them.
    pub fn words(&self) -> String {
        match self.weight_n {
            Some(w) => format!("{}, {} each", self.item, kilonewtons(w)),
            None => format!("{}, weight not given", self.item),
        }
    }
}

/// A weight in N as kN, to the newton.
pub fn kilonewtons(newtons: f64) -> String {
    format!("{} kN", newtons.round() / 1000.0)
}

/// The pieces on each structure of a line that has some, by its id.
#[derive(Debug, Clone, Default)]
pub struct OfLine {
    on: HashMap<String, Arc<[Piece]>>,
}

impl OfLine {
    /// Those `pieces_of` gives.
    pub fn new(line: &Line, pieces_of: impl Fn(&Structure) -> Option<Arc<[Piece]>>) -> Self {
        let on = |s: &Structure| Some((s.id.clone(), pieces_of(s).filter(|p| !p.is_empty())?));
        Self {
            on: line.structures.iter().filter_map(on).collect(),
        }
    }

    /// Those of the types in `types`, each structure's type under the id
    /// `type_of` gives (a route may read a version of its own).
    ///
    /// Expected cost: every type of the library looked at once.
    pub fn read<'a>(
        line: &'a Line,
        types: &StructureLibrary,
        type_of: impl Fn(&'a Structure) -> Option<&'a str>,
    ) -> Self {
        let of: BTreeMap<&str, Arc<[Piece]>> = (types.iter())
            .filter(|t| !t.equipment.is_empty())
            .map(|t| (t.id.as_str(), pieces(t).into()))
            .collect();
        let on = |s: &'a Structure| Some((s.id.clone(), of.get(type_of(s)?)?.clone()));
        Self {
            on: line.structures.iter().filter_map(on).collect(),
        }
    }

    /// Those on structure `id`.
    pub fn on(&self, id: &str) -> &[Piece] {
        self.on.get(id).map_or(&[], |p| p)
    }

    /// No structure has any.
    pub fn is_empty(&self) -> bool {
        self.on.is_empty()
    }

    /// Those on `structures`, by name and weight.
    pub fn count<'a>(
        &self,
        structures: impl IntoIterator<Item = &'a Structure>,
    ) -> Vec<EquipmentCount> {
        // (The weight to the newton: two alike written in other units.)
        type Key = (String, Option<u64>);
        let mut out: BTreeMap<Key, EquipmentCount> = BTreeMap::new();
        if self.is_empty() {
            return Vec::new();
        }
        for s in structures {
            for p in self.on(&s.id) {
                let item = item(p, s);
                let key = (item.clone(), p.weight.map(|w| w.round() as u64));
                let c = out.entry(key).or_insert_with(|| EquipmentCount {
                    item,
                    weight_n: p.weight,
                    count: 0,
                    structures: Vec::new(),
                });
                c.count += 1;
                if c.structures.last() != Some(&s.id) {
                    c.structures.push(s.id.clone());
                }
            }
        }
        out.into_values().collect()
    }
}

/// What piece `p` on `s` is called: with the type's name when it has none of
/// its own.
fn item(p: &Piece, s: &Structure) -> String {
    match &s.structure_type {
        Some(t) if !p.named => format!("{} of type {t}", p.name),
        _ => p.name.clone(),
    }
}

/// What is said under `counted`: all of it together, what has no weight, and
/// what the bill does not hold. Empty: nothing counted.
pub fn notes(counted: &[EquipmentCount]) -> Vec<String> {
    if counted.is_empty() {
        return Vec::new();
    }
    let n: usize = counted.iter().map(|c| c.count).sum();
    let known: f64 = (counted.iter())
        .filter_map(|c| Some(c.count as f64 * c.weight_n?))
        .sum();
    let without: Vec<&EquipmentCount> = counted.iter().filter(|c| c.weight_n.is_none()).collect();
    let mut out = vec![format!(
        "equipment fixed to the structures: {n} piece{}, {} together{}; not in the mass of any \
         structure's steel, and without a price: a cost file has none for it",
        if n == 1 { "" } else { "s" },
        kilonewtons(known),
        if without.is_empty() {
            ""
        } else {
            " without those whose weight is not given"
        }
    )];
    if !without.is_empty() {
        let names: BTreeSet<&str> = without.iter().map(|c| c.item.as_str()).collect();
        let names: Vec<&str> = names.into_iter().collect();
        out.push(format!(
            "equipment without a weight (Loads, Equipment, in OHL-Structure): {}",
            names.join(", ")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Two types with equipment on the example line, by hand: type-02 (T2 and
    /// T4) an antenna of 1.5 kN twice and a switch without a weight, type-03
    /// (T3) an antenna of 1 500 N and a piece without a name, 0.25 kN.
    fn example(test: &str) -> (Line, OfLine) {
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-bom-{test}-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let piece = |label: &str, weight: &str| {
            let of = |key: &str, v: &str| match v {
                "" => String::new(),
                v => format!("{key} = \"{v}\"\n"),
            };
            format!(
                "\n[[equipment]]\nat = [\"1 m\", \"0 m\", \"9 m\"]\n{}{}",
                of("label", label),
                of("weight", weight)
            )
        };
        let more = [
            (
                "type-02",
                piece("Antenna", "1.5 kN") + &piece("Antenna", "1.5 kN") + &piece("Switch", ""),
            ),
            (
                "type-03",
                piece("Antenna", "1500 N") + &piece("", "0.25 kN"),
            ),
            ("type-01", String::new()),
        ];
        for (id, more) in more {
            let file = format!("{id}.ohls");
            let text = std::fs::read_to_string(ex.join("Structures").join(&file)).unwrap();
            let line = text.lines().find(|l| l.starts_with("version = ")).unwrap();
            let text = text.replacen(line, "version = 44", 1);
            std::fs::write(dir.join(file), text + &more).unwrap();
        }
        let types = StructureLibrary::load_dir(&dir);
        std::fs::remove_dir_all(&dir).ok();
        let on = OfLine::read(&line, &types.unwrap(), |s| s.structure_type.as_deref());
        (line, on)
    }

    #[test]
    fn counted_by_name_and_weight() {
        let (line, on) = example("counted");
        let all = on.count(&line.structures);
        let rows: Vec<(String, usize, String)> = (all.iter())
            .map(|c| (c.words(), c.count, c.structures.join(" ")))
            .collect();
        let row = |a: &str, n: usize, s: &str| (a.to_owned(), n, s.to_owned());
        assert_eq!(
            rows,
            [
                row("Antenna, 1.5 kN each", 5, "T2 T3 T4"),
                row("Switch, weight not given", 2, "T2 T4"),
                row("equipment 2 of type type-03, 0.25 kN each", 1, "T3"),
            ]
        );
        // 5 × 1.5 + 0.25 kN.
        let said = notes(&all);
        assert!(
            said[0].contains("8 pieces, 7.75 kN together without those"),
            "{said:?}"
        );
        assert!(said[1].ends_with(": Switch"), "{said:?}");
        // A part of the line has its own only; none, nothing said.
        let one = on.count(line.structure("T3"));
        assert_eq!(one.iter().map(|c| c.count).sum::<usize>(), 2);
        let none = on.count(line.structure("T1"));
        assert!(none.is_empty() && notes(&none).is_empty());
    }

    /// In the bill: rows of their own with no price, said; the rest as
    /// without them.
    #[test]
    fn the_estimate_lists_it_without_a_price() {
        use crate::cost::CostData;
        let (line, on) = example("estimate");
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&ex.join("libraries/cables")).unwrap();
        let cost = CostData::load(&ex.join("examples/synthetic-line/unit-costs.ohlcost")).unwrap();
        let bill = |on: &OfLine| {
            let b = crate::bill_of_materials(&line, &library, &cost.hardware);
            b.with_equipment(&line, on)
        };
        let (bare, with) = (bill(&OfLine::default()), bill(&on));
        assert!(!serde_json::to_string(&bare).unwrap().contains("equipment"));
        let e = crate::CostEstimate::new(with.clone(), Some(&cost));
        let plain = crate::CostEstimate::new(bare, Some(&cost));
        assert_eq!(e.total, plain.total);
        let rows: Vec<_> = (e.lines.iter())
            .filter(|l| l.category == "equipment")
            .map(|l| (l.item.as_str(), l.quantity, l.unit.as_str(), l.unit_price))
            .collect();
        assert_eq!(rows[0], ("Antenna, 1.5 kN each", 5.0, "pcs", None));
        assert_eq!((rows.len(), e.lines.len()), (3, plain.lines.len() + 3));
        assert_eq!(e.missing.len(), plain.missing.len() + 3);
        assert!(e.text().contains("7.75 kN together"));
        assert!(
            e.csv()
                .contains("equipment,\"Antenna, 1.5 kN each\",5,pcs,,,")
        );
        // Without a cost file nothing is missing.
        assert!(crate::CostEstimate::new(with, None).missing.is_empty());
    }
}
