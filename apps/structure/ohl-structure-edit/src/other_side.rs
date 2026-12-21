// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The other side too** (2026-12-21): attachment points mirrored across
//! the line with their insulator strings, wire points and set numbers, so
//! that a second circuit is not typed again.

use std::collections::BTreeMap;

use ohl_structures::StructureType;
use toml_edit::{DocumentMut, Item, Table};

use crate::edits::{array, fresh, point_value};

/// Nearer the axis than this a point has no other side; nearer than this
/// to the mirrored place, a point is there already, m.
const SAME: f64 = 0.05;

/// The points of `t` (all, or those of `labels`) that have another side
/// with no point on it yet.
pub fn without_other_side(t: &StructureType, labels: Option<&[String]>) -> Vec<String> {
    let at = |p: &ohl_structures::TypePoint| p.position().map(|v| v.si());
    t.points
        .iter()
        .filter(|p| labels.is_none_or(|l| l.contains(&p.label)))
        .filter(|p| {
            let [x, y, z] = at(p);
            x.abs() > SAME
                && !t.points.iter().any(|q| {
                    let [a, b, c] = at(q);
                    (a + x).abs() < SAME && (b - y).abs() < SAME && (c - z).abs() < SAME
                })
        })
        .map(|p| p.label.clone())
        .collect()
}

fn table_of(doc: &DocumentMut, key: &str, label: &str) -> Option<Table> {
    doc.get(key)?
        .as_array_of_tables()?
        .iter()
        .find(|t| t.get("label").and_then(Item::as_str) == Some(label))
        .cloned()
}

/// Mirrors the points `labels` of `t` across the line (x to −x): a new
/// point each, standing alone, with the same strings; their wire points
/// with the next free set numbers. The new points' labels.
pub fn mirror_points(
    doc: &mut DocumentMut,
    t: &StructureType,
    labels: &[String],
) -> Result<Vec<String>, String> {
    let labels = without_other_side(t, Some(labels));
    if labels.is_empty() {
        return Err(
            "nothing to mirror: every point picked is on the axis or has its point on the other \
             side"
                .into(),
        );
    }
    let mut taken: Vec<String> = t
        .points
        .iter()
        .map(|p| p.label.clone())
        .chain(t.wires.iter().map(|w| w.label.clone()))
        .collect();
    let mut strings: Vec<String> = t.strings.iter().map(|s| s.label.clone()).collect();
    let mut sets: Vec<u32> = t.wires.iter().filter_map(|w| w.set).collect();
    // Old label to new, of points and wire points.
    let mut new: BTreeMap<String, String> = BTreeMap::new();
    let mut made = Vec::new();
    for p in t.points.iter().filter(|p| labels.contains(&p.label)) {
        let [x, y, z] = p.position().map(|v| v.si());
        let label = fresh(taken.iter().map(String::as_str), &p.label);
        taken.push(label.clone());
        let mut table = Table::new();
        table.insert("label", toml_edit::value(label.clone()));
        if !p.description.is_empty() {
            table.insert("description", toml_edit::value(p.description.clone()));
        }
        table.insert("point", point_value([-x, y, z]));
        table.insert("unlinked", toml_edit::value(true));
        array(doc, "point").push(table);
        new.insert(p.label.clone(), label.clone());
        made.push(label);
    }
    // The strings from them, and from the wire points these end at.
    let mut copied: Vec<&str> = Vec::new();
    loop {
        let before = copied.len();
        for s in &t.strings {
            if copied.contains(&s.label.as_str()) || !new.contains_key(&s.top) {
                continue;
            }
            copied.push(&s.label);
            if !new.contains_key(&s.wire) {
                let label = fresh(taken.iter().map(String::as_str), &s.wire);
                taken.push(label.clone());
                let mut w = table_of(doc, "wire", &s.wire).unwrap_or_default();
                w.insert("label", toml_edit::value(label.clone()));
                if let Some(x) = t.wires.iter().find(|x| x.label == s.wire) {
                    if let Some(at) = x.point.map(|p| p.map(|v| v.si())) {
                        w.insert("point", point_value([-at[0], at[1], at[2]]));
                    }
                    if x.set.is_some()
                        && let Some(n) = (1..).find(|n| !sets.contains(n))
                    {
                        sets.push(n);
                        w.insert("set", toml_edit::value(i64::from(n)));
                    }
                }
                array(doc, "wire").push(w);
                new.insert(s.wire.clone(), label);
            }
        }
        if copied.len() == before {
            break;
        }
    }
    for s in t
        .strings
        .iter()
        .filter(|s| copied.contains(&s.label.as_str()))
    {
        let label = fresh(strings.iter().map(String::as_str), &s.label);
        strings.push(label.clone());
        let mut x = table_of(doc, "string", &s.label).unwrap_or_default();
        x.insert("label", toml_edit::value(label));
        x.insert("top", toml_edit::value(new[&s.top].clone()));
        x.insert("wire", toml_edit::value(new[&s.wire].clone()));
        if let Some(d) = s.direction {
            let deg = (-d.si().to_degrees()).rem_euclid(360.0);
            x.insert("direction", toml_edit::value(format!("{deg:.6} deg")));
        }
        array(doc, "string").push(x);
    }
    crate::edits::raise_version(doc, crate::links::UNLINKED_VERSION);
    Ok(made)
}

#[cfg(test)]
mod tests {
    use ohl_structures::LibraryItem;

    use super::*;

    const ONE_CIRCUIT: &str = r#"
id = "T"
name = "t"
kind = "lattice"
height = "30 m"

[[point]]
label = "A1"
point = ["4 m", "0 m", "20 m"]

[[point]]
label = "A2"
point = ["5 m", "0 m", "25 m"]

[[point]]
label = "E"
point = ["0 m", "0 m", "30 m"]

[[string]]
label = "S1"
top = "A1"
wire = "W1"
length = "2 m"

[[string]]
label = "S2"
top = "A2"
wire = "W2"
length = "2 m"
direction = "90 deg"
angle = "30 deg"

[[wire]]
label = "W1"
set = 1

[[wire]]
label = "W2"
set = 2
"#;

    #[test]
    fn the_second_circuit_is_made_with_strings_and_sets() {
        let read = |s: &str| StructureType::parse(std::path::Path::new("t.ohls"), s).unwrap();
        let t = read(ONE_CIRCUIT);
        let mut doc: DocumentMut = ONE_CIRCUIT.parse().unwrap();
        assert_eq!(without_other_side(&t, None), ["A1", "A2"]);
        let all: Vec<String> = t.points.iter().map(|p| p.label.clone()).collect();
        let made = mirror_points(&mut doc, &t, &all).unwrap();
        assert_eq!(made.len(), 2, "the point on the axis has no other side");
        let after = read(&doc.to_string());
        assert_eq!(after.points.len(), 5);
        assert_eq!(after.strings.len(), 4);
        assert_eq!(after.sets(), [1, 2, 3, 4]);
        let x: Vec<f64> = after.points[3..]
            .iter()
            .map(|p| p.position()[0].si())
            .collect();
        assert_eq!(x, [-4.0, -5.0]);
        // A string leaning out leans out on the other side.
        let leaning = after.strings.last().unwrap();
        assert!((leaning.direction.unwrap().si().to_degrees() - 270.0).abs() < 1e-6);
        // Again: nothing left to mirror, said.
        assert!(mirror_points(&mut doc, &after, &all).is_err());
    }
}
