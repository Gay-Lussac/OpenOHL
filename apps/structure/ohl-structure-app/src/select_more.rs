// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Select many at once** (2026-12-21): from one member or joint selected,
//! the whole panel, arm, face or group it is in, or everything above it
//! (Edit › Select, the right-click menu); and what a box drawn with Shift
//! holds. To copy, delete or give a section to a part of a structure, not
//! bar by bar.
//!
//! The parts are told from the geometry, whatever made the members and
//! whatever they are called ([`ohl_structure_edit::legs`]); what stands out
//! beyond the legs is an **arm**.

use std::collections::BTreeSet;

use ohl_structure_edit::legs::{Legs, SAME};
use ohl_structure_edit::{Geometry, Handle};
use ohl_structures::StructureType;

use crate::app::StructureApp;

/// What to select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Whole {
    Panel,
    Arm,
    Face,
    Group,
    Above,
}

impl Whole {
    pub(crate) const ALL: [Whole; 5] = [
        Whole::Panel,
        Whole::Face,
        Whole::Arm,
        Whole::Group,
        Whole::Above,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Whole::Panel => "This panel",
            Whole::Arm => "This arm",
            Whole::Face => "This face",
            Whole::Group => "This group",
            Whole::Above => "Everything above here",
        }
    }

    pub(crate) fn help(self) -> &'static str {
        match self {
            Whole::Panel => {
                "The members between the two levels of the legs it is in, all round the body, with \
                 the horizontals of both"
            }
            Whole::Arm => "What stands out beyond the legs and hangs together with it",
            Whole::Face => "The members in the same face of the body, from the feet to the top",
            Whole::Group => "Every member of the same group",
            Whole::Above => "Every member at its height and above: the head",
        }
    }
}

/// The members `ids` and the joints they end at, as a selection.
fn with_joints(t: &StructureType, ids: &BTreeSet<&str>) -> Vec<Handle> {
    let mut joints: BTreeSet<&str> = BTreeSet::new();
    let mut out: Vec<Handle> = Vec::new();
    for m in t.members.iter().filter(|m| ids.contains(m.id.as_str())) {
        out.push(Handle::Member(m.id.clone()));
        joints.extend(m.nodes.iter().map(String::as_str));
    }
    out.extend(joints.into_iter().map(|j| Handle::Joint(j.to_owned())));
    out
}

/// The whole `what` that `from`, the selection, is in; or why there is
/// none.
pub(crate) fn whole(
    g: &Geometry,
    t: &StructureType,
    from: &[Handle],
    what: Whole,
) -> Result<Vec<Handle>, String> {
    let joints = |m: &ohl_structures::structures::TypeMember| m.nodes.clone();
    // The members the selection means: those selected; else those at the
    // joints selected.
    let picked: Vec<&ohl_structures::structures::TypeMember> = t
        .members
        .iter()
        .filter(|m| from.contains(&Handle::Member(m.id.clone())))
        .collect();
    let mut ends: BTreeSet<String> = picked.iter().flat_map(|m| joints(m)).collect();
    if picked.is_empty() {
        ends.extend(from.iter().filter_map(|h| match h {
            Handle::Joint(j) => Some(j.clone()),
            _ => None,
        }));
    }
    if ends.is_empty() {
        return Err("Select a member or a joint first".to_owned());
    }
    let ids: BTreeSet<&str> = if what == Whole::Group {
        let groups: BTreeSet<&str> = picked.iter().filter_map(|m| m.group.as_deref()).collect();
        if picked.is_empty() {
            return Err("Select a member of the group first".to_owned());
        }
        if groups.is_empty() {
            return Err("What is selected is in no group".to_owned());
        }
        t.members
            .iter()
            .filter(|m| m.group.as_deref().is_some_and(|x| groups.contains(x)))
            .map(|m| m.id.as_str())
            .collect()
    } else {
        let body = Legs::of(g, t);
        let place = |j: &String| body.at.get(j.as_str()).copied();
        let at: Vec<[f64; 3]> = ends.iter().filter_map(place).collect();
        let low = at.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let high = at.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        // The members whose ends are all as `keep` says.
        let all = |keep: &dyn Fn([f64; 3]) -> bool| -> BTreeSet<&str> {
            t.members
                .iter()
                .filter(|m| {
                    m.nodes.len() == 2 && m.nodes.iter().all(|j| place(j).is_some_and(keep))
                })
                .map(|m| m.id.as_str())
                .collect()
        };
        match what {
            Whole::Above => all(&|p| p[2] >= low - SAME),
            Whole::Panel => {
                if at.iter().any(|p| body.outside(*p)) {
                    return Err("On an arm, not in a panel of the body: use This arm".to_owned());
                }
                let below = body.levels.iter().rev().find(|z| **z <= low + SAME);
                let above = body
                    .levels
                    .iter()
                    .find(|z| **z >= high - SAME && below.is_none_or(|b| **z > b + SAME));
                let (Some(a), Some(b)) = (below, above) else {
                    return Err(
                        "Not in a panel: the legs have no joint at one height below and above it"
                            .to_owned(),
                    );
                };
                all(&|p| p[2] >= a - SAME && p[2] <= b + SAME && !body.outside(p))
            }
            Whole::Face => {
                let mut faces = at.iter().map(|p| body.faces(*p));
                let mut on = faces.next().unwrap_or_default();
                for f in faces {
                    on = on.intersection(&f).copied().collect();
                }
                match on.len() {
                    0 => return Err("Not in a face of the body".to_owned()),
                    1 => {}
                    _ => {
                        return Err(
                            "In two faces: select a brace or a horizontal of the face you mean"
                                .to_owned(),
                        );
                    }
                }
                all(&|p| !body.faces(p).is_disjoint(&on))
            }
            Whole::Arm => {
                let out = |j: &String| place(j).is_some_and(|p| body.outside(p));
                let mut reached: BTreeSet<String> =
                    ends.iter().filter(|j| out(j)).cloned().collect();
                if reached.is_empty() {
                    return Err("Not on an arm: it does not stand out beyond the legs".to_owned());
                }
                // Through the joints beyond the legs; the ones on the body
                // end the arm.
                loop {
                    let more: Vec<String> = t
                        .members
                        .iter()
                        .filter(|m| m.nodes.iter().any(|j| reached.contains(j)))
                        .flat_map(joints)
                        .filter(|j| out(j) && !reached.contains(j))
                        .collect();
                    if more.is_empty() {
                        break;
                    }
                    reached.extend(more);
                }
                t.members
                    .iter()
                    .filter(|m| m.nodes.iter().any(|j| reached.contains(j)))
                    .map(|m| m.id.as_str())
                    .collect()
            }
            Whole::Group => BTreeSet::new(),
        }
    };
    if ids.is_empty() {
        return Err("No member found".to_owned());
    }
    Ok(with_joints(t, &ids))
}

/// What a box on the screen holds: the joints, points and members whole
/// inside it. `project`: where a place is on the screen.
pub(crate) fn in_box(
    g: &Geometry,
    project: &dyn Fn([f64; 3]) -> Option<[f64; 2]>,
    min: [f64; 2],
    max: [f64; 2],
) -> Vec<Handle> {
    let inside =
        |p: [f64; 3]| project(p).is_some_and(|q| (0..2).all(|k| q[k] >= min[k] && q[k] <= max[k]));
    let mut out: Vec<Handle> = Vec::new();
    for (id, p, _) in &g.joints {
        if inside(*p) {
            out.push(Handle::Joint(id.clone()));
        }
    }
    for (id, a, b, _) in &g.members {
        if inside(*a) && inside(*b) {
            out.push(Handle::Member(id.clone()));
        }
    }
    out
}

/// `more` added to the selection, each once.
pub(crate) fn add(selected: &mut Vec<Handle>, more: Vec<Handle>) {
    let have: std::collections::HashSet<Handle> = selected.iter().cloned().collect();
    selected.extend(more.into_iter().filter(|h| !have.contains(h)));
}

/// "12 members, 8 joints".
pub(crate) fn count(selected: &[Handle]) -> String {
    let n = |f: fn(&Handle) -> bool| selected.iter().filter(|h| f(h)).count();
    let (m, j) = (
        n(|h| matches!(h, Handle::Member(_))),
        n(|h| matches!(h, Handle::Joint(_))),
    );
    let mut said = Vec::new();
    for (k, one, many) in [(m, "member", "members"), (j, "joint", "joints")] {
        match k {
            0 => {}
            1 => said.push(format!("1 {one}")),
            _ => said.push(format!("{k} {many}")),
        }
    }
    let rest = selected.len() - m - j;
    if rest > 0 || said.is_empty() {
        said.push(format!("{rest} point(s)"));
    }
    said.join(", ")
}

impl StructureApp {
    /// Edit › Select (and the right-click menu's).
    pub(crate) fn select_more_menu(&mut self, ui: &mut eframe::egui::Ui) {
        for what in Whole::ALL {
            let can = match &self.file {
                Some(f) => {
                    let t = f.structure();
                    let g = ohl_structure_edit::geometry(t, &self.insulators);
                    whole(&g, t, &self.selected, what)
                }
                None => Err(crate::menus::NO_FILE.to_owned()),
            };
            let why = can.as_ref().err().cloned().unwrap_or_default();
            if crate::menus::entry(ui, None, what.name(), None, can.is_ok(), what.help(), &why)
                && let Ok(s) = can
            {
                self.message = Some((format!("selected: {}", count(&s)), false));
                self.selected = s;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_structures::LibraryItem;
    use std::fmt::Write;

    /// A tapering body of two panels with an arm of two levels on its right.
    fn tower() -> StructureType {
        let mut s = String::from("id = \"T\"\nname = \"t\"\nkind = \"lattice\"\n");
        let mut node = |id: String, p: [f64; 3], support: bool| {
            let _ = write!(
                s,
                "\n[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n{}",
                p[0],
                p[1],
                p[2],
                if support {
                    "support = \"pinned\"\n"
                } else {
                    ""
                }
            );
        };
        for (i, (z, h)) in [(0.0, 2.0), (3.0, 1.5), (6.0, 1.0)].iter().enumerate() {
            for (c, (x, y)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .iter()
                .enumerate()
            {
                node(format!("J{i}{c}"), [x * h, y * h, *z], i == 0);
            }
        }
        node("A1".into(), [2.5, 0.0, 6.0], false);
        node("A2".into(), [4.0, 0.0, 6.0], false);
        let mut member = |id: String, a: String, b: String, group: &str| {
            let _ = write!(
                s,
                "\n[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\ngroup = \"{group}\"\n"
            );
        };
        for i in 0..2 {
            for c in 0..4 {
                let d = (c + 1) % 4;
                member(
                    format!("L{i}{c}"),
                    format!("J{i}{c}"),
                    format!("J{}{c}", i + 1),
                    "legs",
                );
                member(
                    format!("D{i}{c}"),
                    format!("J{i}{c}"),
                    format!("J{}{d}", i + 1),
                    "braces",
                );
                member(
                    format!("H{i}{c}"),
                    format!("J{}{c}", i + 1),
                    format!("J{}{d}", i + 1),
                    "rings",
                );
            }
        }
        for (id, a, b) in [
            ("R0", "J20", "A1"),
            ("R1", "J23", "A1"),
            ("R2", "J10", "A1"),
            ("R3", "A1", "A2"),
        ] {
            member(id.into(), a.into(), b.into(), "arm");
        }
        StructureType::parse(std::path::Path::new("t.ohls"), &s).unwrap()
    }

    fn members(r: Result<Vec<Handle>, String>) -> Vec<String> {
        r.unwrap()
            .into_iter()
            .filter_map(|h| match h {
                Handle::Member(m) => Some(m),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_whole_of_what_is_selected() {
        let t = tower();
        let g = ohl_structure_edit::geometry(&t, &Default::default());
        let of = |id: &str, w| whole(&g, &t, &[Handle::Member(id.into())], w);
        // The upper panel: its legs, braces, both rings, no arm.
        let mut p = members(of("D10", Whole::Panel));
        p.sort();
        assert_eq!(
            p,
            [
                "D10", "D11", "D12", "D13", "H00", "H01", "H02", "H03", "H10", "H11", "H12", "H13",
                "L10", "L11", "L12", "L13"
            ]
        );
        assert_eq!(members(of("R3", Whole::Arm)), ["R0", "R1", "R2", "R3"]);
        assert!(of("D10", Whole::Arm).unwrap_err().contains("Not on an arm"));
        assert_eq!(members(of("L00", Whole::Group)).len(), 8);
        assert_eq!(members(of("H10", Whole::Above)).len(), 4 + 3);
        // A face: both its legs, its braces and rings; a leg is in two.
        let mut f = members(of("D00", Whole::Face));
        f.sort();
        assert_eq!(f, ["D00", "D10", "H00", "H10", "L00", "L01", "L10", "L11"]);
        assert!(of("L00", Whole::Face).unwrap_err().contains("two faces"));
        assert!(whole(&g, &t, &[], Whole::Panel).is_err());
        assert_eq!(count(&of("R3", Whole::Arm).unwrap()), "4 members, 5 joints");
    }

    #[test]
    fn a_box_holds_what_is_whole_inside_it() {
        let t = tower();
        let g = ohl_structure_edit::geometry(&t, &Default::default());
        // Seen from the front: x to the right, z up.
        let front = |p: [f64; 3]| Some([p[0], -p[2]]);
        let held = in_box(&g, &front, [2.0, -7.0], [5.0, -5.0]);
        assert_eq!(
            held,
            [
                Handle::Joint("A1".into()),
                Handle::Joint("A2".into()),
                Handle::Member("R3".into())
            ]
        );
        let mut selected = vec![Handle::Joint("A1".into())];
        add(&mut selected, held);
        assert_eq!(selected.len(), 3);
    }
}
