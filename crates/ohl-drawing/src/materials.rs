// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A material list per structure in its text block (roadmap O26 item 4):
//! in the profile, over each structure's name and station, what the bill
//! of materials counts for it — its type and extension and its insulator
//! assemblies — when the template's `[structure_materials]` says so
//! ([`crate::template::StructureMaterialsSpec`]).
//!
//! The lists are made by the program drawing the sheets from the line as
//! saved ([`StructureMaterials`] in [`crate::Options::materials`]; the
//! desktop application and `ohl drawing` alike) and drawn here on layer
//! [`Layer::Materials`] (`OHL_MATERIALS`). The profile keeps room for the
//! longest list over the structures' tops, as it keeps room for their
//! names. A list that would lie over another moves beside its mast; one
//! that cannot is drawn and said in the sheet's warnings. A structure
//! whose parts are not known (no type, a string not found, not on the
//! line) says so in its list and in the warnings — never an empty list
//! printed silently.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::model::{Anchor, Color, Item, Layer, Text};

/// An insulator assembly of a structure: its name, how many are strung,
/// and the wire points they hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Assembly {
    /// Its name (an insulator id, or the string's kind and length).
    pub name: String,
    /// How many are strung on the structure.
    pub count: usize,
    /// The wire points they hold (their labels).
    pub wires: Vec<String>,
}

/// What the bill of materials counts for one structure.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StructureMaterials {
    /// Its type (none: not known, given by its attachments).
    pub structure_type: Option<String>,
    /// Its extension.
    pub extension: Option<String>,
    /// Its insulator assemblies strung.
    pub assemblies: Vec<Assembly>,
    /// What could not be counted, in words (a string not found …).
    pub problems: Vec<String>,
}

/// The material lists by structure id.
pub type Materials = BTreeMap<String, StructureMaterials>;

/// What a material list lists (`[structure_materials] form`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// The type and extension, each assembly counted (`3 × name`).
    #[default]
    Short,
    /// As short, each assembly with the wire points it holds.
    Full,
}

/// The lines of a structure's list (`m` none: its parts not known).
pub fn lines(m: Option<&StructureMaterials>, form: Form) -> Vec<String> {
    let Some(m) = m else {
        return vec!["parts not known".into()];
    };
    let mut out = vec![match (&m.structure_type, &m.extension) {
        (Some(t), Some(e)) => format!("{t} {e}"),
        (Some(t), None) => t.clone(),
        (None, _) => "type not known".into(),
    }];
    for a in &m.assemblies {
        out.push(match form {
            Form::Short => format!("{} × {}", a.count, a.name),
            Form::Full if a.wires.is_empty() => format!("{} × {}", a.count, a.name),
            Form::Full => format!("{} × {}: {}", a.count, a.name, a.wires.join(" ")),
        });
    }
    out.extend(m.problems.iter().cloned());
    out
}

/// Whether a structure's parts are not all known (said in the warnings).
pub fn unknown(m: Option<&StructureMaterials>) -> Option<String> {
    match m {
        None => Some("parts not known (not on the line drawn)".into()),
        Some(m) if m.structure_type.is_none() || !m.problems.is_empty() => {
            let mut what = Vec::new();
            if m.structure_type.is_none() {
                what.push("type not known".to_owned());
            }
            what.extend(m.problems.iter().cloned());
            Some(what.join("; "))
        }
        Some(_) => None,
    }
}

/// The line pitch of a list at text size `s`, mm.
pub fn pitch(s: f64) -> f64 {
    1.3 * s
}

/// A list placed: its texts' box on the paper (left, top, right, bottom,
/// mm).
pub(crate) type Box4 = [f64; 4];

/// Whether two boxes overlap (touching is not).
fn overlap(a: Box4, b: Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Places the list `lines` of a structure at `x` on paper whose name's
/// box is `name` (its last line's baseline 1 mm over the name's top),
/// clear of the boxes `taken` when it can be: centred over the mast,
/// else beside it on the right, else on the left; within `[left, right]`.
/// Its box and whether it still lies over another.
pub(crate) fn place(
    lines: &[String],
    x: f64,
    name: Box4,
    size: f64,
    (left, right): (f64, f64),
    taken: &[Box4],
) -> (Box4, bool) {
    let w = lines
        .iter()
        .map(|l| crate::pdf::text_width(l, size, false))
        .fold(0.0, f64::max);
    let bottom = name[1] - 0.6;
    let top = bottom - pitch(size) * lines.len() as f64;
    let boxed = |x0: f64| [x0, top, x0 + w, bottom];
    // Centred, kept within the panel.
    let centred = (x - 0.5 * w).clamp(left, (right - w).max(left));
    let candidates = [
        boxed(centred),
        boxed((x + 1.2).min((right - w).max(left))),
        boxed((x - 1.2 - w).max(left)),
    ];
    let free = candidates
        .iter()
        .copied()
        .find(|b| taken.iter().all(|t| !overlap(*b, *t)));
    match free {
        Some(b) => (b, false),
        None => (candidates[0], true),
    }
}

/// The text items of a list placed with its box `b`: its lines down to
/// the box's bottom, each at the box's left.
pub(crate) fn items(lines: &[String], b: Box4, size: f64, color: Color) -> Vec<Item> {
    let n = lines.len();
    lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            Item::Text(Text {
                layer: Layer::Materials,
                at: [b[0], b[3] - 0.3 * size - pitch(size) * (n - 1 - k) as f64],
                text: l.clone(),
                size,
                anchor: Anchor::Start,
                bold: false,
                color,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tower() -> StructureMaterials {
        StructureMaterials {
            structure_type: Some("DA 400".into()),
            extension: Some("+3".into()),
            assemblies: vec![Assembly {
                name: "I-123".into(),
                count: 3,
                wires: vec!["L1".into(), "L2".into(), "L3".into()],
            }],
            problems: Vec::new(),
        }
    }

    /// The short form: the type and extension, each assembly counted; the
    /// full form the wire points too; parts not known said.
    #[test]
    fn lists_in_both_forms() {
        let t = tower();
        assert_eq!(lines(Some(&t), Form::Short), ["DA 400 +3", "3 × I-123"]);
        assert_eq!(
            lines(Some(&t), Form::Full),
            ["DA 400 +3", "3 × I-123: L1 L2 L3"]
        );
        assert_eq!(unknown(Some(&t)), None);
        assert_eq!(lines(None, Form::Short), ["parts not known"]);
        assert!(unknown(None).is_some());
        let odd = StructureMaterials {
            structure_type: None,
            problems: vec!["a string not found".into()],
            ..t
        };
        assert_eq!(
            lines(Some(&odd), Form::Short),
            ["type not known", "3 × I-123", "a string not found"]
        );
        assert_eq!(
            unknown(Some(&odd)).unwrap(),
            "type not known; a string not found"
        );
    }

    /// A list goes centred over its name; over another it moves beside its
    /// mast, right then left; none free: centred and said.
    #[test]
    fn lists_keep_clear_of_each_other() {
        let l = vec!["DA 400 +3".to_owned(), "3 × I-123".to_owned()];
        let name = [95.0, 50.0, 105.0, 53.0];
        let (b, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &[]);
        assert!(!over);
        assert!((0.5 * (b[0] + b[2]) - 100.0).abs() < 1e-9, "{b:?}");
        assert!(b[3] < name[1] && (b[3] - b[1] - 5.2).abs() < 1e-9, "{b:?}");
        // A neighbour's list reaching over the mast from the left: beside
        // it on the right; from the right: on the left; from both: said.
        let from_left = [80.0, 40.0, 100.5, 50.0];
        let from_right = [99.5, 40.0, 120.0, 50.0];
        let (right, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &[from_left]);
        assert!(!over && right[0] > 100.0, "{right:?}");
        let (left, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &[from_right]);
        assert!(!over && left[2] < 100.0, "{left:?}");
        let both = [from_left, from_right];
        let (again, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &both);
        assert!(over && again == b);
        // At the panel's left edge: kept inside.
        let (edge, _) = place(&l, 1.0, name, 2.0, (0.0, 400.0), &[]);
        assert_eq!(edge[0], 0.0);
        let texts = items(&l, b, 2.0, Color::BLACK);
        assert_eq!(texts.len(), 2);
        let Item::Text(last) = &texts[1] else {
            panic!()
        };
        assert!((last.at[1] - (b[3] - 0.6)).abs() < 1e-9);
    }
}
