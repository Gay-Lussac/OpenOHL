// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The edits of the equipment fixed to a structure (`[[equipment]]`,
//! `ohl_structures::Equipment`): a piece added, a value typed, a piece moved,
//! copied, removed. Each is one function on the file's text (one undo step
//! through [`crate::StructureFile::edit`]); comments and the rest stay.

use ohl_structures::StructureType;
use ohl_structures::equipment::EQUIPMENT_VERSION;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use crate::edits::{array, fresh, point_value, raise_version, round3};

/// A value of a piece: its key in the file, its heading, the unit a bare
/// number takes, how many of that unit make one SI unit, and what it is.
#[derive(Debug, Clone, Copy)]
pub struct EquipmentField {
    /// Key in the file.
    pub key: &'static str,
    /// Its heading.
    pub heading: &'static str,
    /// The unit of a bare number (empty: none).
    pub unit: &'static str,
    /// That unit's count in one SI unit.
    pub per_si: f64,
    /// What it is.
    pub tip: &'static str,
}

/// The values of a piece beside its name, place and box, in the order shown.
pub const EQUIPMENT_FIELDS: [EquipmentField; 8] = [
    EquipmentField {
        key: "weight",
        heading: "weight [kN]",
        unit: "kN",
        per_si: 1e-3,
        tip: "With its brackets and bolts (100 kg weigh 0.98 kN)",
    },
    EquipmentField {
        key: "drag",
        heading: "drag factor",
        unit: "",
        per_si: 1.0,
        tip: "Multiplies its wind areas. Empty: the areas typed hold it already",
    },
    EquipmentField {
        key: "wind_area_across",
        heading: "wind area across [m²]",
        unit: "m²",
        per_si: 1.0,
        tip: "What it shows to a wind across the line. Empty: the side of its box, where a drag \
              factor is given",
    },
    EquipmentField {
        key: "wind_area_along",
        heading: "wind area along [m²]",
        unit: "m²",
        per_si: 1.0,
        tip: "What it shows to a wind along the line. Empty: the side of its box, where a drag \
              factor is given",
    },
    EquipmentField {
        key: "height_factor",
        heading: "height factor",
        unit: "",
        per_si: 1.0,
        tip: "The wind's pressure at its height over the case's pressure on the structure, 1 \
              where the case's already holds there. A case has one pressure for every height: \
              empty, a piece higher than 37 % of the structure is said NOT ON THE SAFE SIDE",
    },
    EquipmentField {
        key: "plan_area",
        heading: "plan area [m²]",
        unit: "m²",
        per_si: 1.0,
        tip: "For snow: its area seen from above. Empty: that of its box",
    },
    EquipmentField {
        key: "length",
        heading: "bars, length [m]",
        unit: "m",
        per_si: 1.0,
        tip: "For the ice on an open frame (a platform, a lattice mast): the length of all its \
              bars together. Empty: the ice settles on its box",
    },
    EquipmentField {
        key: "outline",
        heading: "bar outline [mm]",
        unit: "mm",
        per_si: 1e3,
        tip: "For the ice on an open frame: the perimeter of one of its bars",
    },
];

fn rows(doc: &mut DocumentMut) -> Option<&mut ArrayOfTables> {
    doc.get_mut("equipment")?.as_array_of_tables_mut()
}

fn piece(doc: &mut DocumentMut, k: usize) -> Result<&mut Table, String> {
    (rows(doc).and_then(|a| a.get_mut(k))).ok_or_else(|| format!("no equipment {}", k + 1))
}

/// A new piece: fixed to `joint`, else at `at`; its place in the list.
pub fn add(doc: &mut DocumentMut, t: &StructureType, joint: Option<&str>, at: [f64; 3]) -> usize {
    raise_version(doc, i64::from(EQUIPMENT_VERSION));
    let taken: Vec<&str> = (t.equipment.iter())
        .filter_map(|e| e.label.as_deref())
        .collect();
    let mut row = Table::new();
    row.insert(
        "label",
        toml_edit::value(fresh(taken.iter().copied(), "E1")),
    );
    match joint {
        Some(j) => row.insert("joint", toml_edit::value(j)),
        None => row.insert("at", point_value(at)),
    };
    let all = array(doc, "equipment");
    all.push(row);
    all.len() - 1
}

/// Field `key` of piece `k` as typed: a bare number in the field's unit, or
/// a value with its unit; empty removes it.
pub fn set_field(doc: &mut DocumentMut, k: usize, key: &str, typed: &str) -> Result<(), String> {
    let row = piece(doc, k)?;
    let typed = typed.trim();
    if typed.is_empty() {
        row.remove(key);
        return Ok(());
    }
    let unit = (EQUIPMENT_FIELDS.iter())
        .find(|f| f.key == key)
        .map(|f| f.unit);
    let value = match (unit, typed.parse::<f64>()) {
        (Some(""), _) => toml_edit::value(ohl_core::units::parse_finite(typed)?),
        (Some(unit), Ok(_)) => {
            toml_edit::value(format!("{} {unit}", ohl_core::units::parse_finite(typed)?))
        }
        _ => toml_edit::value(typed),
    };
    row.insert(key, value);
    Ok(())
}

/// Piece `k` fixed to `joint` (none: to no joint, at `at`).
pub fn set_joint(
    doc: &mut DocumentMut,
    k: usize,
    joint: Option<&str>,
    at: [f64; 3],
) -> Result<(), String> {
    let row = piece(doc, k)?;
    match joint {
        Some(j) => {
            row.insert("joint", toml_edit::value(j));
        }
        None => {
            row.remove("joint");
            if !row.contains_key("at") {
                row.insert("at", point_value(at));
            }
        }
    }
    Ok(())
}

/// The middle of piece `k`, m (none: in its joint).
pub fn set_place(doc: &mut DocumentMut, k: usize, at: Option<[f64; 3]>) -> Result<(), String> {
    set_three(piece(doc, k)?, "at", at);
    Ok(())
}

/// The box of piece `k`, m: right of the line, ahead, up (none: not given).
pub fn set_size(doc: &mut DocumentMut, k: usize, size: Option<[f64; 3]>) -> Result<(), String> {
    set_three(piece(doc, k)?, "size", size);
    Ok(())
}

fn set_three(row: &mut Table, key: &str, v: Option<[f64; 3]>) {
    match v {
        Some(v) => row.insert(key, point_value(v.map(round3))),
        None => row.remove(key),
    };
}

/// Pieces `which` (their places in the list) removed.
pub fn remove(doc: &mut DocumentMut, which: &[usize]) {
    let Some(all) = rows(doc) else {
        return;
    };
    let mut k = 0;
    all.retain(|_| {
        k += 1;
        !which.contains(&(k - 1))
    });
    if all.is_empty() {
        doc.remove("equipment");
    }
}

/// The pieces fixed to a joint of `joints` removed (with the joints).
pub(crate) fn remove_at(doc: &mut DocumentMut, joints: &[String]) {
    let gone: Vec<usize> = (rows(doc).into_iter().flat_map(|a| a.iter()).enumerate())
        .filter(|(_, e)| {
            (e.get("joint").and_then(Item::as_str)).is_some_and(|j| joints.iter().any(|g| g == j))
        })
        .map(|(k, _)| k)
        .collect();
    if !gone.is_empty() {
        remove(doc, &gone);
    }
}

/// `new` (the tables of a copy) added to the equipment, a name that is here
/// already with the next free number; the names.
pub(crate) fn append(doc: &mut DocumentMut, new: &ArrayOfTables) -> Vec<String> {
    let label = |t: &Table| t.get("label").and_then(Item::as_str).map(str::to_owned);
    let mut taken: Vec<String> = (rows(doc).into_iter().flat_map(|a| a.iter()))
        .filter_map(label)
        .collect();
    let mut out = Vec::new();
    for x in new.iter() {
        let mut x = x.clone();
        if let Some(l) = label(&x) {
            let l = if taken.contains(&l) {
                fresh(taken.iter().map(String::as_str), &l)
            } else {
                l
            };
            x.insert("label", toml_edit::value(l.as_str()));
            taken.push(l.clone());
            out.push(l);
        }
        array(doc, "equipment").push(x);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ohl_structures::LibraryItem;

    use super::*;
    use crate::clip::{Clip, copy_equipment, paste_equipment};

    const TEXT: &str = "format = \"ohl-structure\"\nversion = 9\nid = \"T\"\nname = \"t\"\n\
                        kind = \"lattice\" # a comment\n[[node]]\nid = \"J\"\n\
                        point = [\"1 m\", \"0 m\", \"10 m\"]\n";

    fn read(doc: &DocumentMut) -> StructureType {
        StructureType::parse(Path::new("t.ohls"), &doc.to_string()).unwrap()
    }

    #[test]
    fn a_piece_is_added_typed_moved_copied_and_removed() {
        let mut doc: DocumentMut = TEXT.parse().unwrap();
        let t = read(&doc);
        assert_eq!(add(&mut doc, &t, Some("J"), [0.0; 3]), 0);
        for (key, typed) in [("weight", "1.5"), ("drag", "2"), ("outline", "200 mm")] {
            set_field(&mut doc, 0, key, typed).unwrap();
        }
        set_size(&mut doc, 0, Some([0.5, 0.8, 1.2])).unwrap();
        set_place(&mut doc, 0, Some([1.4, 0.0, 10.0])).unwrap();
        let t = read(&doc);
        assert_eq!(t.version, Some(EQUIPMENT_VERSION));
        let e = &t.equipment[0];
        assert_eq!((e.name(0).as_str(), e.joint.as_deref()), ("E1", Some("J")));
        assert_eq!(
            (e.weight.unwrap().si(), e.outline.unwrap().si()),
            (1500.0, 0.2)
        );
        assert_eq!(t.equipment_place(e), Some([1.4, 0.0, 10.0]));
        assert!(doc.to_string().contains("# a comment"));
        // Wrong values are refused, an empty one is taken out.
        assert!(set_field(&mut doc, 0, "drag", "two").is_err());
        assert!(set_field(&mut doc, 0, "weight", "1e999").is_err());
        assert!(set_field(&mut doc, 3, "weight", "1").is_err());
        set_field(&mut doc, 0, "drag", "").unwrap();
        assert_eq!(read(&doc).equipment[0].drag, None);

        // Copied as text and pasted: beside the first, with a name of its own.
        let clip = copy_equipment(&doc, &read(&doc), &[0]).unwrap();
        let clip = Clip::read(&clip.text()).unwrap();
        assert_eq!(paste_equipment(&mut doc, &clip), ["E2"]);
        let t = read(&doc);
        assert_eq!(t.equipment.len(), 2);
        assert_eq!(t.equipment[1].weight, t.equipment[0].weight);
        // In a file of an older version it raises the version.
        let mut other: DocumentMut = TEXT.parse().unwrap();
        assert_eq!(paste_equipment(&mut other, &clip), ["E1"]);
        assert_eq!(read(&other).version, Some(EQUIPMENT_VERSION));

        // To no joint: at the place given, else where it is said to be.
        set_place(&mut doc, 1, None).unwrap();
        set_joint(&mut doc, 1, None, [0.0, 0.0, 4.0]).unwrap();
        assert_eq!(read(&doc).equipment[1].at.unwrap()[2].si(), 4.0);
        // A joint deleted takes what is fixed to it along.
        let gone = crate::removal(&read(&doc), &crate::Handle::Joint("J".into()));
        assert!(
            gone.lines().iter().any(|l| l.contains("E1")),
            "{:?}",
            gone.lines()
        );
        crate::remove(&mut doc, &gone);
        assert_eq!(read(&doc).equipment.len(), 1);
        remove(&mut doc, &[0]);
        assert!(!doc.to_string().contains("equipment"));
    }
}
