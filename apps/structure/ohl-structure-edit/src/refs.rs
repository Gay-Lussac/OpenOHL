// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Every field that names something** (2026-12-21): one list of the
//! fields of a structure file that name a joint, a member, a plate or a
//! splice, so that whatever is copied, turned or pasted has every name
//! rewritten the same way ([`rename`]). Before, each tool that copied had
//! a list of its own, and the fields added to the format later
//! (`shares_bolt`, `stacked_on`, a plate's `on`, `held_by`, `paired`) went
//! on naming the source's members at the joint copied to.
//!
//! The list cannot fall behind the format: a test takes every type of the
//! tables below apart, field by field, and does not compile when the
//! format gets a field it does not know ([`FIELDS`]).

use toml_edit::{Item, Table, TableLike};

/// What a name is a name of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Names {
    /// A joint.
    Joint,
    /// A member.
    Member,
    /// A plate.
    Plate,
    /// What a member end bolts onto: a member, a plate or a splice (their
    /// ids are one series: no two alike).
    Onto,
    /// A splice.
    Splice,
}

/// A field that names something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameField {
    /// The table it is in (`connection`, `plate`…).
    pub table: &'static str,
    /// Where in it: `onto`; `weld.to` inside a table (or each table of a
    /// list); a list of names is taken name by name.
    pub path: &'static str,
    /// What it names.
    pub names: Names,
    /// It is the table's own id (not a reference to another).
    pub own: bool,
}

const fn refers(table: &'static str, path: &'static str, names: Names) -> NameField {
    NameField {
        table,
        path,
        names,
        own: false,
    }
}

const fn own(table: &'static str, names: Names) -> NameField {
    NameField {
        table,
        path: "id",
        names,
        own: true,
    }
}

/// Every field that names a joint, a member, a plate or a splice, of the
/// tables a joint's detail and a part of the body are made of.
pub const FIELDS: [NameField; 27] = [
    own("node", Names::Joint),
    own("member", Names::Member),
    refers("member", "nodes", Names::Joint),
    refers("point", "node", Names::Joint),
    refers("point", "member", Names::Member),
    refers("connection", "member", Names::Member),
    refers("connection", "joint", Names::Joint),
    refers("connection", "onto", Names::Onto),
    refers("connection", "other_onto", Names::Onto),
    refers("connection", "shares_bolt", Names::Member),
    refers("connection", "stacked_on", Names::Member),
    own("plate", Names::Plate),
    refers("plate", "joint", Names::Joint),
    refers("plate", "on", Names::Member),
    refers("plate", "welded_to", Names::Plate),
    refers("plate", "weld.to", Names::Plate),
    refers("plate", "leg_bolts.member", Names::Member),
    refers("plate", "also_bolts.member", Names::Member),
    refers("plate", "bend.to", Names::Plate),
    refers("plate", "held_by", Names::Member),
    refers("plate", "paired.plate", Names::Plate),
    refers("plate", "paired.member", Names::Member),
    own("splice", Names::Splice),
    refers("splice", "joint", Names::Joint),
    refers("splice", "members", Names::Member),
    refers("crossing", "joint", Names::Joint),
    refers("crossing", "members", Names::Member),
];

/// The fields of one kind of table that name something.
pub fn fields_of(table: &str) -> impl Iterator<Item = &'static NameField> + '_ {
    FIELDS.iter().filter(move |f| f.table == table)
}

/// A name taken out by [`rename`]: nothing here answers to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// The field it was in.
    pub field: &'static NameField,
    /// The name.
    pub name: String,
}

/// Every name in `x`, a `table` of a structure file, rewritten by `to`
/// (what it names, the name → the new one). A name `to` has no answer for
/// is taken out — never left to name something else that happens to be
/// called the same at the new place: the field, the table it is in
/// (`[plate.bend]`), or that name of a list. The names taken out are
/// returned, to be said.
pub fn rename(
    x: &mut Table,
    table: &str,
    to: &mut dyn FnMut(Names, &str) -> Option<String>,
) -> Vec<Dropped> {
    let mut out = Vec::new();
    for field in fields_of(table) {
        let mut drop = |name: &str| {
            out.push(Dropped {
                field,
                name: name.to_owned(),
            });
        };
        match field.path.split_once('.') {
            None => {
                if !rewrite(x, field.path, field.names, to, &mut drop) {
                    x.remove(field.path);
                }
            }
            Some((outer, inner)) => {
                let gone = match x.get_mut(outer) {
                    None => false,
                    Some(Item::ArrayOfTables(a)) => {
                        let mut k = 0;
                        while k < a.len() {
                            let keep = a
                                .get_mut(k)
                                .is_none_or(|w| rewrite(w, inner, field.names, to, &mut drop));
                            if keep {
                                k += 1;
                            } else {
                                a.remove(k);
                            }
                        }
                        a.is_empty()
                    }
                    // (A list written in line: `weld = [{ to = … }]`.)
                    Some(Item::Value(toml_edit::Value::Array(a))) => {
                        let mut k = 0;
                        while k < a.len() {
                            let keep = match a.get_mut(k) {
                                Some(toml_edit::Value::InlineTable(w)) => {
                                    rewrite(w, inner, field.names, to, &mut drop)
                                }
                                _ => true,
                            };
                            if keep {
                                k += 1;
                            } else {
                                a.remove(k);
                            }
                        }
                        a.is_empty()
                    }
                    Some(i) => i
                        .as_table_like_mut()
                        .is_some_and(|w| !rewrite(w, inner, field.names, to, &mut drop)),
                };
                if gone {
                    x.remove(outer);
                }
            }
        }
    }
    out
}

/// `key` of `w` rewritten (a name, or a list of names); false: nothing of
/// it is left.
fn rewrite(
    w: &mut dyn TableLike,
    key: &str,
    names: Names,
    to: &mut dyn FnMut(Names, &str) -> Option<String>,
    drop: &mut dyn FnMut(&str),
) -> bool {
    let Some(item) = w.get_mut(key) else {
        return true;
    };
    if let Some(a) = item.as_array_mut() {
        let mut kept = toml_edit::Array::new();
        for v in a.iter() {
            let Some(s) = v.as_str() else {
                continue;
            };
            match to(names, s) {
                Some(n) => kept.push(n),
                None => drop(s),
            }
        }
        let left = !kept.is_empty();
        *a = kept;
        return left;
    }
    let Some(s) = item.as_str().map(str::to_owned) else {
        return true;
    };
    match to(names, &s) {
        Some(n) => {
            *item = toml_edit::value(n);
            true
        }
        None => {
            drop(&s);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_structures::connections::{
        ConnectionBolts, PlateLegBolts, PlatePaired, TypeBend, TypeConnection, TypeCover,
        TypeCrossing, TypePlate, TypeSplice, TypeWeld,
    };
    use ohl_structures::structures::{TypeMember, TypeNode, TypePoint};
    use std::collections::BTreeSet;

    /// Takes a type apart, every field named (`names`: it names something;
    /// `plain`: it does not; `inside`: a table of its own, taken apart
    /// below). A field the format gets and this list has not does not
    /// compile: say here what it is, and if it names something, add it to
    /// [`FIELDS`] too.
    macro_rules! apart {
        ($t:ident, names: [$($n:ident),*], inside: [$($i:ident),*], plain: [$($p:ident),*]) => {{
            #[allow(dead_code)]
            fn every_field(x: &$t) {
                let $t { $($n: _,)* $($i: _,)* $($p: _,)* } = x;
            }
            let v: Vec<&'static str> = vec![$(stringify!($n)),*];
            v
        }};
    }

    /// The list holds every field of the format that names something, and
    /// nothing else (R1: it fails — it does not even compile — when the
    /// format gets a field nobody looked at).
    #[test]
    fn the_list_holds_every_field_that_names_something() {
        let mut want: BTreeSet<(String, String)> = BTreeSet::new();
        let mut add = |table: &str, inside: &str, fields: Vec<&str>| {
            for f in fields {
                want.insert((table.to_owned(), format!("{inside}{f}")));
            }
        };
        add(
            "node",
            "",
            apart!(TypeNode, names: [id], inside: [],
                plain: [point, support, spring, attachment, kind, made_by, reviewed]),
        );
        add(
            "member",
            "",
            apart!(TypeMember, names: [id, nodes], inside: [],
                plain: [section, kind, reference, roll, k, pretension, orientation, lk, cut_from,
                    capacity_tension, capacity_compression, dead_load_factor, bending, check,
                    design, group, made_by, bolt_grade]),
        );
        // (`joint`: worked out when the file is read, never written.)
        add(
            "point",
            "",
            apart!(TypePoint, names: [node, member], inside: [],
                plain: [label, description, point, at, offset, unlinked, joint]),
        );
        add(
            "connection",
            "",
            apart!(TypeConnection,
                names: [member, joint, onto, other_onto, shares_bolt, stacked_on],
                inside: [bolts],
                plain: [kind, leg, gauge_lines, gauges, pitch, end_distance, edge_distance,
                    rolled_edge, bolt_points, other_leg_points, eccentric, restrained,
                    eccentricity, cut, shift, face]),
        );
        // (`bolt`: a bolt of a library, not of the structure.)
        add(
            "connection",
            "bolts.",
            apart!(ConnectionBolts, names: [], inside: [],
                plain: [count, bolt, diameter, hole, grade, shear_planes, threads_in_shear]),
        );
        add(
            "plate",
            "",
            apart!(TypePlate, names: [id, joint, on, welded_to, held_by],
                inside: [welds, leg_bolts, also_bolts, bend, paired],
                plain: [thickness, material, outline, kind, between]),
        );
        add(
            "plate",
            "weld.",
            apart!(TypeWeld, names: [to], inside: [], plain: [size, length, kind, sides]),
        );
        for inside in ["leg_bolts.", "also_bolts."] {
            add(
                "plate",
                inside,
                apart!(PlateLegBolts, names: [member], inside: [bolts],
                    plain: [leg, angle, bolt_points]),
            );
        }
        add(
            "plate",
            "bend.",
            apart!(TypeBend, names: [to], inside: [], plain: [angle, inner_radius, line]),
        );
        add(
            "plate",
            "paired.",
            apart!(PlatePaired, names: [plate, member], inside: [bolts],
                plain: [packing, bolt_points]),
        );
        add(
            "splice",
            "",
            apart!(TypeSplice, names: [id, joint, members], inside: [covers], plain: []),
        );
        add(
            "splice",
            "cover.",
            apart!(TypeCover, names: [], inside: [], plain: [face, leg, thickness, material, outline]),
        );
        add(
            "crossing",
            "",
            apart!(TypeCrossing, names: [joint, members], inside: [bolts], plain: [packing]),
        );
        let have: BTreeSet<(String, String)> = FIELDS
            .iter()
            .map(|f| (f.table.to_owned(), f.path.to_owned()))
            .collect();
        assert_eq!(have, want);
        assert_eq!(have.len(), FIELDS.len(), "a field twice");
    }

    #[test]
    fn a_name_with_no_answer_is_taken_out_and_said() {
        let mut doc: toml_edit::DocumentMut = r#"
[[plate]]
id = "G1"
joint = "A"
on = "M1"
held_by = "M9"
welded_to = ["G2", "G9"]
leg_bolts = { member = "M9", bolts = { count = 1 }, bolt_points = [] }
[plate.bend]
to = "G2"
[[plate.weld]]
to = "G9"
[[plate.weld]]
to = "G2"
size = "4 mm"
"#
        .parse()
        .unwrap();
        let x = doc["plate"]
            .as_array_of_tables_mut()
            .unwrap()
            .get_mut(0)
            .unwrap();
        let gone = rename(x, "plate", &mut |_, n| {
            (!n.ends_with('9')).then(|| format!("{n}b"))
        });
        let text = doc.to_string();
        for want in [
            "id = \"G1b\"",
            "joint = \"Ab\"",
            "on = \"M1b\"",
            "welded_to = [\"G2b\"]",
            "to = \"G2b\"",
            "size = \"4 mm\"",
        ] {
            assert!(text.contains(want), "{want}\n{text}");
        }
        assert!(!text.contains('9') && !text.contains("leg_bolts"), "{text}");
        let said: Vec<(&str, &str)> = gone
            .iter()
            .map(|d| (d.field.path, d.name.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("welded_to", "G9"),
                ("weld.to", "G9"),
                ("leg_bolts.member", "M9"),
                ("held_by", "M9")
            ]
        );
    }
}
