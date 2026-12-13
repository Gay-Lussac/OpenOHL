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
    /// Its parts from the parts library (`form = "parts"`, roadmap O31
    /// part 2), each a line `4 pcs EX-EARTH-ROD` (quantity, unit, part);
    /// none: not made (no parts library — why in `parts_problems`).
    pub parts: Option<Vec<String>>,
    /// What the parts library does not give for it, in words (its type not
    /// listed, a part not in the library, no parts library): said under
    /// its parts and in the sheet's warnings.
    pub parts_problems: Vec<String>,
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
    /// The type and extension, then the structure's parts from the parts
    /// library, each counted in its unit (roadmap O31 part 2).
    Parts,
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
    if form == Form::Parts {
        match &m.parts {
            Some(parts) => out.extend(parts.iter().cloned()),
            None => out.push("parts not known".into()),
        }
        out.extend(m.problems.iter().cloned());
        out.extend(m.parts_problems.iter().cloned());
        return out;
    }
    for a in &m.assemblies {
        out.push(match form {
            Form::Full if !a.wires.is_empty() => {
                format!("{} × {}: {}", a.count, a.name, a.wires.join(" "))
            }
            _ => format!("{} × {}", a.count, a.name),
        });
    }
    out.extend(m.problems.iter().cloned());
    out
}

/// Whether a structure's parts are not all known in `form` (said in the
/// warnings).
pub fn unknown(m: Option<&StructureMaterials>, form: Form) -> Option<String> {
    let m = match m {
        None => return Some("parts not known (not on the line drawn)".into()),
        Some(m) => m,
    };
    let mut what = Vec::new();
    if m.structure_type.is_none() {
        what.push("type not known".to_owned());
    }
    what.extend(m.problems.iter().cloned());
    if form == Form::Parts {
        if m.parts.is_none() && m.parts_problems.is_empty() {
            what.push("parts not known".to_owned());
        }
        what.extend(m.parts_problems.iter().cloned());
    }
    (!what.is_empty()).then(|| what.join("; "))
}

/// The line pitch of a list at text size `s`, mm.
pub fn pitch(s: f64) -> f64 {
    1.3 * s
}

/// A list placed: its texts' box on the paper (left, top, right, bottom,
/// mm).
pub(crate) type Box4 = [f64; 4];

/// Whether two boxes overlap (touching is not).
pub(crate) fn overlap(a: Box4, b: Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Polylines on paper, mm: what is drawn of a structure.
pub(crate) type Lines = [Vec<[f64; 2]>];

/// What a list keeps from the lines of a drawn structure, mm (their pen's
/// half width and the dots' radius, and a little air).
pub(crate) const STRUCTURE_GAP: f64 = 0.6;

/// The parameters `[t0, t1]` of segment `a`–`b` inside the slab
/// `lo ≤ coordinate k ≤ hi`, narrowed from `t`; none: it misses it.
fn slab(a: [f64; 2], b: [f64; 2], k: usize, (lo, hi): (f64, f64), t: [f64; 2]) -> Option<[f64; 2]> {
    let d = b[k] - a[k];
    if d.abs() < 1e-12 {
        return (a[k] >= lo && a[k] <= hi).then_some(t);
    }
    let (u, v) = ((lo - a[k]) / d, (hi - a[k]) / d);
    let (u, v) = (u.min(v), u.max(v));
    let t = [t[0].max(u), t[1].min(v)];
    (t[0] <= t[1]).then_some(t)
}

/// Whether any of the polylines `lines` crosses or lies in box `b`.
pub(crate) fn crosses(b: Box4, lines: &Lines) -> bool {
    lines.iter().any(|l| match l.as_slice() {
        [p] => p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3],
        l => l.windows(2).any(|w| {
            slab(w[0], w[1], 0, (b[0], b[2]), [0.0, 1.0])
                .and_then(|t| slab(w[0], w[1], 1, (b[1], b[3]), t))
                .is_some()
        }),
    })
}

/// How far along the paper (least and greatest x, mm) the polylines
/// `lines` reach between heights `y0` and `y1` on paper; none: nothing
/// there.
pub(crate) fn reach_between(lines: &Lines, y0: f64, y1: f64) -> Option<(f64, f64)> {
    let mut r: Option<(f64, f64)> = None;
    let mut add = |x: f64| r = Some(r.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
    for l in lines {
        if let [p] = l.as_slice() {
            if p[1] >= y0 && p[1] <= y1 {
                add(p[0]);
            }
            continue;
        }
        for w in l.windows(2) {
            if let Some(t) = slab(w[0], w[1], 1, (y0, y1), [0.0, 1.0]) {
                for t in t {
                    add(w[0][0] + t * (w[1][0] - w[0][0]));
                }
            }
        }
    }
    r
}

/// Places the list `lines` of a structure at `x` on paper whose name's
/// box is `name` (its last line's baseline 1 mm over the name's top),
/// where `free` says a box is clear (of the other lists, the names and
/// stations, the sag labels and the structures drawn) when it can be:
/// centred over the mast, else beside it on the right, else on the left,
/// else beside what is drawn of the structure itself (`own`, its lines on
/// paper) at the list's height, on the right, then on the left; within
/// `[left, right]`. Its box and whether it still lies over another.
pub(crate) fn place(
    lines: &[String],
    x: f64,
    name: Box4,
    size: f64,
    (left, right): (f64, f64),
    own: &Lines,
    free: &dyn Fn(Box4) -> bool,
) -> (Box4, bool) {
    let w = lines
        .iter()
        .map(|l| crate::pdf::text_width(l, size, false))
        .fold(0.0, f64::max);
    let bottom = name[1] - 0.6;
    let top = bottom - pitch(size) * lines.len() as f64;
    let inside = |x0: f64| x0.min((right - w).max(left)).max(left);
    let boxed = |x0: f64| {
        let x0 = inside(x0);
        [x0, top, x0 + w, bottom]
    };
    let mut candidates = vec![boxed(x - 0.5 * w), boxed(x + 1.2), boxed(x - 1.2 - w)];
    if let Some((lo, hi)) = reach_between(own, top - STRUCTURE_GAP, bottom + STRUCTURE_GAP) {
        candidates.push(boxed(hi + STRUCTURE_GAP + 0.2));
        candidates.push(boxed(lo - STRUCTURE_GAP - 0.2 - w));
    }
    match candidates.iter().copied().find(|b| free(*b)) {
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
            parts: Some(vec!["1 set EX-BODY".into(), "4 pcs EX-ROD".into()]),
            parts_problems: Vec::new(),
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
        assert_eq!(unknown(Some(&t), Form::Short), None);
        assert_eq!(lines(None, Form::Short), ["parts not known"]);
        assert!(unknown(None, Form::Short).is_some());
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
            unknown(Some(&odd), Form::Short).unwrap(),
            "type not known; a string not found"
        );
    }

    /// The parts form: the type, then its parts from the parts library;
    /// what the library does not give said, in the list and the warnings;
    /// no parts library: parts not known.
    #[test]
    fn parts_form() {
        let t = tower();
        assert_eq!(
            lines(Some(&t), Form::Parts),
            ["DA 400 +3", "1 set EX-BODY", "4 pcs EX-ROD"]
        );
        assert_eq!(unknown(Some(&t), Form::Parts), None);
        let gap = StructureMaterials {
            parts_problems: vec!["insulator I-123 not in the parts library".into()],
            ..tower()
        };
        assert_eq!(
            lines(Some(&gap), Form::Parts).last().unwrap(),
            "insulator I-123 not in the parts library"
        );
        assert_eq!(
            unknown(Some(&gap), Form::Parts).unwrap(),
            "insulator I-123 not in the parts library"
        );
        // Another form does not say what only the parts form lists.
        assert_eq!(unknown(Some(&gap), Form::Short), None);
        let none = StructureMaterials {
            parts: None,
            ..tower()
        };
        assert_eq!(
            lines(Some(&none), Form::Parts),
            ["DA 400 +3", "parts not known"]
        );
        assert_eq!(
            unknown(Some(&none), Form::Parts).unwrap(),
            "parts not known"
        );
    }

    /// A list goes centred over its name; over another it moves beside its
    /// mast, right then left; none free: centred and said.
    /// Clear of the boxes `taken`.
    fn clear(taken: &[Box4]) -> impl Fn(Box4) -> bool + '_ {
        move |b| taken.iter().all(|t| !overlap(b, *t))
    }

    #[test]
    fn lists_keep_clear_of_each_other() {
        let l = vec!["DA 400 +3".to_owned(), "3 × I-123".to_owned()];
        let name = [95.0, 50.0, 105.0, 53.0];
        let (b, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &[], &clear(&[]));
        assert!(!over);
        assert!((0.5 * (b[0] + b[2]) - 100.0).abs() < 1e-9, "{b:?}");
        assert!(b[3] < name[1] && (b[3] - b[1] - 5.2).abs() < 1e-9, "{b:?}");
        // A neighbour's list reaching over the mast from the left: beside
        // it on the right; from the right: on the left; from both: said.
        let from_left = [80.0, 40.0, 100.5, 50.0];
        let from_right = [99.5, 40.0, 120.0, 50.0];
        let (right, over) = place(
            &l,
            100.0,
            name,
            2.0,
            (0.0, 400.0),
            &[],
            &clear(&[from_left]),
        );
        assert!(!over && right[0] > 100.0, "{right:?}");
        let (left, over) = place(
            &l,
            100.0,
            name,
            2.0,
            (0.0, 400.0),
            &[],
            &clear(&[from_right]),
        );
        assert!(!over && left[2] < 100.0, "{left:?}");
        let both = [from_left, from_right];
        let (again, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &[], &clear(&both));
        assert!(over && again == b);
        // At the panel's left edge: kept inside.
        let (edge, _) = place(&l, 1.0, name, 2.0, (0.0, 400.0), &[], &clear(&[]));
        assert_eq!(edge[0], 0.0);
        let texts = items(&l, b, 2.0, Color::BLACK);
        assert_eq!(texts.len(), 2);
        let Item::Text(last) = &texts[1] else {
            panic!()
        };
        assert!((last.at[1] - (b[3] - 0.6)).abs() < 1e-9);
    }

    /// A list over its own structure's drawing (its top cut at the
    /// panel's top, the name over the mast) goes beside what is drawn at
    /// its height, right first, then left at the panel's right edge.
    #[test]
    fn lists_keep_clear_of_the_structure_drawn() {
        let l = vec![
            "type-02".to_owned(),
            "2 × string suspension 3.500 m".to_owned(),
        ];
        let name = [95.0, 50.0, 105.0, 53.0];
        // A lattice body 6 mm wide over the list's height: two legs and a
        // diagonal.
        let tower: Vec<Vec<[f64; 2]>> = vec![
            vec![[97.0, 0.0], [97.0, 80.0]],
            vec![[103.0, 0.0], [103.0, 80.0]],
            vec![[97.0, 20.0], [103.0, 60.0]],
        ];
        let drawn = |b: Box4| !crosses(grown(b), &tower);
        let (b, over) = place(&l, 100.0, name, 2.0, (0.0, 400.0), &tower, &drawn);
        assert!(!over && b[0] > 103.0, "{b:?}");
        assert!(!crosses(b, &tower));
        // At the panel's right edge: on the left of the body.
        let (b, over) = place(&l, 100.0, name, 2.0, (0.0, 106.0), &tower, &drawn);
        assert!(!over && b[2] < 97.0, "{b:?}");
        // Nowhere clear: centred and said.
        let (b, over) = place(&l, 100.0, name, 2.0, (95.0, 106.0), &tower, &drawn);
        assert!(over && crosses(b, &tower));
        // The geometry: a segment through a box, beside it, a point in it.
        assert!(crosses(
            [0.0, 0.0, 1.0, 1.0],
            &[vec![[-1.0, 0.5], [2.0, 0.5]]]
        ));
        assert!(!crosses(
            [0.0, 0.0, 1.0, 1.0],
            &[vec![[-1.0, 2.0], [2.0, 1.5]]]
        ));
        assert!(crosses([0.0, 0.0, 1.0, 1.0], &[vec![[0.5, 0.5]]]));
        assert_eq!(reach_between(&tower, 30.0, 40.0), Some((97.0, 103.0)));
        assert_eq!(reach_between(&tower, 90.0, 95.0), None);
    }

    /// Box `b` grown by the gap kept from a structure's lines.
    fn grown(b: Box4) -> Box4 {
        let g = STRUCTURE_GAP;
        [b[0] - g, b[1] - g, b[2] + g, b[3] + g]
    }
}
