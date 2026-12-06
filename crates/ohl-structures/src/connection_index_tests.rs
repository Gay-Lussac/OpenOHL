// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The connection index (O44 L35, 2026-12-06): its answers compared with
//! going through the lists, on generated structures (an end given twice,
//! names nothing has, continuous ends in line or not) and on the bundled
//! example towers; the connection notes compared with the notes as they
//! were made before the index (kept below as they were).

use std::path::Path;

use crate::LibraryItem;
use crate::connections::{BoltedLeg, ConnectionKind, PlateKind};
use crate::structures::StructureType;

/// A small deterministic generator (xorshift).
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const NODES: [(&str, [i32; 3]); 7] = [
    ("N1", [0, 0, 0]),
    ("N2", [0, 0, 5]),
    ("N3", [0, 0, 10]),
    ("N4", [0, 0, 15]),
    ("N5", [4, 0, 0]),
    ("N6", [4, 0, 5]),
    ("N7", [-4, 0, 5]),
];
const MEMBERS: [&str; 10] = ["M1", "M2", "M3", "M4", "M5", "M6", "M7", "M8", "M9", "M10"];
const PLATES: [&str; 4] = ["P1", "P2", "P3", "P4"];

/// A generated structure's text: joints in line and off it, members
/// between them (mostly along the line, of two sections or none),
/// connections of every kind onto members, plates, splices and names
/// nothing has, plates with the references a plate can make, splices.
fn generated(g: &mut Gen) -> String {
    let mut s = String::from("id = \"G\"\nname = \"g\"\nkind = \"lattice\"\n");
    for (id, p) in NODES {
        s += &format!(
            "[[node]]\nid = \"{id}\"\npoint = [\"{} m\", \"{} m\", \"{} m\"]\n",
            p[0], p[1], p[2]
        );
        if p[2] == 0 {
            s += "support = \"fixed\"\n";
        }
    }
    let chain = ["N1", "N2", "N3", "N4"];
    let mut ends: Vec<(&str, &str, &str)> = Vec::new();
    for m in MEMBERS {
        let (a, b) = if g.below(3) > 0 {
            let k = g.below(3);
            (chain[k], chain[k + 1])
        } else {
            let a = NODES[g.below(7)].0;
            let mut b = NODES[g.below(7)].0;
            if a == b {
                b = if a == "N6" { "N7" } else { "N6" };
            }
            (a, b)
        };
        ends.push((m, a, b));
        s += &format!("[[member]]\nid = \"{m}\"\nnodes = [\"{a}\", \"{b}\"]\n");
        match g.below(8) {
            0 => {}
            1 => s += "section = \"L80\"\n",
            _ => s += "section = \"L100\"\n",
        }
    }
    let joints = ["N1", "N2", "N3", "N4", "N5", "N6", "N7", "N9"];
    let mut ontos: Vec<&str> = MEMBERS.to_vec();
    ontos.extend(PLATES);
    ontos.extend(["S1", "S2", "X9"]);
    let mut given: Vec<(&str, &str)> = Vec::new();
    for _ in 0..g.below(16) {
        // Mostly at the member's own ends.
        let (member, joint) = if g.below(4) > 0 {
            let (m, a, b) = ends[g.below(ends.len())];
            (m, if g.below(2) == 0 { a } else { b })
        } else {
            (g.pick(&["M1", "M3", "M99"]), g.pick(&joints))
        };
        if given.contains(&(member, joint)) {
            continue;
        }
        given.push((member, joint));
        s += &format!("[[connection]]\nmember = \"{member}\"\njoint = \"{joint}\"\n");
        let continuous = g.below(6);
        match continuous {
            0 => {}
            1 => s += "kind = \"bolted\"\n",
            2 | 3 => s += "kind = \"continuous\"\n",
            4 => s += "kind = \"fixed\"\n",
            _ => s += "kind = \"pinned\"\n",
        }
        // A continuous end mostly onto another member meeting there.
        let meeting: Vec<&str> = ends
            .iter()
            .filter(|(m, a, b)| *m != member && (*a == joint || *b == joint))
            .map(|(m, _, _)| *m)
            .collect();
        if matches!(continuous, 2 | 3) && !meeting.is_empty() && g.below(4) > 0 {
            s += &format!("onto = \"{}\"\n", g.pick(&meeting));
        } else if g.below(5) > 0 {
            s += &format!("onto = \"{}\"\n", g.pick(&ontos));
        }
        if g.below(6) == 0 {
            s += &format!(
                "leg = \"both\"\nother_onto = \"{}\"\n",
                g.pick(&PLATES)
            );
        }
    }
    for p in PLATES {
        if g.below(4) == 0 {
            continue;
        }
        s += &format!(
            "[[plate]]\nid = \"{p}\"\njoint = \"{}\"\nthickness = \"{} mm\"\n",
            g.pick(&joints),
            8 + 2 * g.below(2)
        );
        if g.below(3) == 0 {
            s += &format!("on = \"{}\"\n", g.pick(&MEMBERS));
        }
        if g.below(3) == 0 {
            s += &format!(
                "held_by = \"{}\"\n",
                g.pick(&["M1", "M2", "M5", "M99"])
            );
        }
        if g.below(4) == 0 {
            s += &format!(
                "[plate.paired]\nplate = \"{}\"\nmember = \"{}\"\n",
                g.pick(&PLATES),
                g.pick(&MEMBERS)
            );
        }
        if g.below(4) == 0 {
            s += &format!(
                "[plate.bend]\nto = \"{}\"\nangle = \"{} deg\"\ninner_radius = \"16 mm\"\n",
                g.pick(&["P1", "P2", "P3", "P4", "P8"]),
                30 + 60 * g.below(3)
            );
        }
    }
    for x in ["S1", "S2"] {
        if g.below(3) == 0 {
            continue;
        }
        s += &format!(
            "[[splice]]\nid = \"{x}\"\njoint = \"{}\"\nmembers = [\"{}\", \"{}\"]\n\
             [[splice.cover]]\nface = \"outer\"\nleg = \"long\"\nthickness = \"8 mm\"\n",
            g.pick(&joints),
            g.pick(&MEMBERS),
            g.pick(&["M2", "M99"])
        );
    }
    s
}

/// Every answer of the index the same as going through the lists, for
/// every member and joint name the structure has (and names it has not),
/// and the connection notes the same as before the index.
fn same_answers(t: &StructureType) {
    let ix = t.connection_index();
    let mut members: Vec<&str> = t.members.iter().map(|m| m.id.as_str()).collect();
    members.extend(t.connections.iter().map(|c| c.member.as_str()));
    members.extend(t.plates.iter().map(|p| p.id.as_str()));
    members.extend(["M99", ""]);
    members.sort_unstable();
    members.dedup();
    let mut joints: Vec<&str> = t.nodes.iter().map(|n| n.id.as_str()).collect();
    joints.extend(t.connections.iter().map(|c| c.joint.as_str()));
    joints.extend(["N99", ""]);
    joints.sort_unstable();
    joints.dedup();
    for &j in &joints {
        for &m in &members {
            assert_eq!(
                ix.connection(m, j).map(std::ptr::from_ref),
                t.connection(m, j).map(std::ptr::from_ref),
                "connection of {m} at {j}"
            );
            assert_eq!(
                ix.continuous_with(m, j),
                t.continuous_with(m, j),
                "{m} at {j}"
            );
            for &o in &members {
                assert_eq!(
                    ix.continuous_problem(m, o, j),
                    t.continuous_problem(m, o, j),
                    "{m} into {o} at {j}"
                );
            }
        }
    }
    assert_eq!(t.connection_notes(), connection_notes_by_scan(t));
    assert_eq!(
        t.ends_without_joint_details(),
        ends_without_joint_details_by_scan(t)
    );
}

#[test]
fn the_connection_index_answers_as_the_lists_do() {
    let mut g = Gen(0x9e37_79b9_7f4a_7c15);
    let (mut read, mut continuous, mut notes) = (0, 0, 0);
    for _ in 0..400 {
        let text = generated(&mut g);
        let Ok(mut t) = StructureType::parse(Path::new("g.ohls"), &text) else {
            continue;
        };
        read += 1;
        continuous += t
            .connections
            .iter()
            .filter(|c| t.continuous_with(&c.member, &c.joint).is_some())
            .count();
        notes += t.connection_notes().len();
        same_answers(&t);
        // What a file cannot hold but the lists may: an end given twice
        // (the first counts), a member's name twice, a joint's name twice.
        if let Some(c) = t.connections.first().cloned() {
            let mut d = c.clone();
            d.kind = Some(ConnectionKind::Continuous);
            d.onto = Some("M2".into());
            t.connections.push(d);
            t.connections.insert(0, c);
        }
        if let Some(m) = t.members.get(1).cloned() {
            let mut d = m.clone();
            d.nodes.reverse();
            d.section = None;
            t.members.insert(0, d);
            t.members.push(m);
        }
        if let Some(n) = t.nodes.get(2).cloned() {
            let mut d = n.clone();
            d.point[0] = d.point[2];
            t.nodes.insert(0, d);
        }
        same_answers(&t);
    }
    // The generated structures cover what is compared.
    assert!(read > 200, "{read} of 400 read");
    assert!(continuous > 50, "{continuous} continuous ends");
    assert!(notes > 400, "{notes} notes");
}

#[test]
fn the_connection_index_answers_as_the_lists_do_on_the_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = Vec::new();
    let mut dirs = vec![root];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "ohls") {
                files.push(p);
            }
        }
    }
    files.sort();
    assert!(!files.is_empty());
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let t = StructureType::parse(f, &text).unwrap();
        same_answers(&t);
    }
}

/// The ends without a joint detail as they were found before the index
/// (2026-12-06), going through the lists — kept here to compare with.
fn ends_without_joint_details_by_scan(t: &StructureType) -> Vec<(&str, &str)> {
    let mut have: std::collections::HashSet<(&str, &str)> = t
        .connections
        .iter()
        .map(|c| (c.member.as_str(), c.joint.as_str()))
        .collect();
    for c in &t.connections {
        if c.kind() == ConnectionKind::Continuous
            && let Some(onto) = t.continuous_with(&c.member, &c.joint)
        {
            have.insert((onto, c.joint.as_str()));
        }
    }
    let mut out = Vec::new();
    for m in &t.members {
        if m.check == Some(false) || m.kind.as_deref() == Some("cable") {
            continue;
        }
        for j in &m.nodes {
            if !have.contains(&(m.id.as_str(), j.as_str())) {
                out.push((m.id.as_str(), j.as_str()));
            }
        }
    }
    out
}

/// The connection notes as they were made before the index (2026-12-06),
/// going through the lists — kept here to compare with.
fn connection_notes_by_scan(t: &StructureType) -> Vec<String> {
    let mut out = Vec::new();
    for c in &t.connections {
        let at = format!("connection of {} at {}", c.member, c.joint);
        match t.members.iter().find(|m| m.id == c.member) {
            None => out.push(format!("{at}: no member {} (kept, not used)", c.member)),
            Some(m) if !m.nodes.contains(&c.joint) => out.push(format!(
                "{at}: the member does not end at joint {} (kept, not used)",
                c.joint
            )),
            Some(_) => {}
        }
        if let Some(o) = &c.onto {
            let member = t
                .members
                .iter()
                .any(|m| &m.id == o && m.nodes.contains(&c.joint));
            let plate = t.plates.iter().any(|p| &p.id == o && p.joint == c.joint);
            let splice = t.splice(o, &c.joint);
            if !member && !plate && splice.is_none() {
                out.push(format!(
                    "{at}: onto {o}: no member meeting at the joint, plate or splice there"
                ));
            }
            if let Some(s) = splice
                && !s.members.contains(&c.member)
            {
                out.push(format!("{at}: onto splice {o}, which does not join it"));
            }
            if c.kind() == ConnectionKind::Continuous && plate | splice.is_some() {
                out.push(format!(
                    "{at}: continuous onto {o}, a plate or splice: computed as bolted onto it"
                ));
            }
        }
        if c.kind() == ConnectionKind::Continuous {
            match &c.onto {
                None => out.push(format!(
                    "{at}: continuous into no member (onto): computed as a splice"
                )),
                Some(o) if t.members.iter().any(|m| &m.id == o) => {
                    if let Some(why) = t.continuous_problem(&c.member, o, &c.joint) {
                        out.push(format!("{at}: not one part ({why}): computed as a splice"));
                    } else if t.continuous_with(&c.member, &c.joint).is_none() {
                        out.push(format!(
                            "{at}: the connection of {o} there says otherwise: computed as a \
                             splice"
                        ));
                    }
                }
                Some(_) => {}
            }
            if c.bolts.is_some() {
                out.push(format!("{at}: continuous: its bolts not used"));
            }
        }
        if let Some(o) = &c.other_onto {
            if c.leg != Some(BoltedLeg::Both) {
                out.push(format!(
                    "{at}: other_onto without leg = \"both\" (kept, not used)"
                ));
            } else if !t.plates.iter().any(|p| &p.id == o && p.joint == c.joint) {
                out.push(format!(
                    "{at}: other_onto {o}: no plate there (a plate only; kept, not used)"
                ));
            } else if c.onto.as_ref() == Some(o) {
                out.push(format!("{at}: other_onto {o}: the same as onto"));
            }
        }
        if !c.other_leg_points.is_empty() && c.leg != Some(BoltedLeg::Both) {
            out.push(format!(
                "{at}: other_leg_points without leg = \"both\" (kept, not used)"
            ));
        }
    }
    for s in &t.splices {
        if !t.nodes.iter().any(|n| n.id == s.joint) {
            out.push(format!(
                "splice {}: no joint {} (kept, not used)",
                s.id, s.joint
            ));
        }
        for m in &s.members {
            if !t
                .members
                .iter()
                .any(|x| &x.id == m && x.nodes.contains(&s.joint))
            {
                out.push(format!(
                    "splice {}: {m} does not meet at joint {} (kept, not used)",
                    s.id, s.joint
                ));
            }
        }
        if s.covers.is_empty() {
            out.push(format!("splice {}: no covers", s.id));
        }
    }
    for p in &t.plates {
        if !t.nodes.iter().any(|n| n.id == p.joint) {
            out.push(format!(
                "plate {}: no joint {} (kept, not used)",
                p.id, p.joint
            ));
        }
        if let Some(m) = &p.on
            && !t
                .members
                .iter()
                .any(|x| &x.id == m && x.nodes.contains(&p.joint))
        {
            out.push(format!(
                "plate {}: on {m}: it does not meet at joint {} (the joint's leg taken)",
                p.id, p.joint
            ));
        }
        if let Some(q) = &p.paired {
            let first = t
                .plates
                .iter()
                .any(|x| x.id == q.plate && x.joint == p.joint && x.id != p.id);
            let end = t.connections.iter().find(|c| {
                c.member == q.member
                    && c.joint == p.joint
                    && c.onto.as_deref() == Some(q.plate.as_str())
            });
            if !first {
                out.push(format!(
                    "plate {}: paired with {}: no other plate there (kept, not used)",
                    p.id, q.plate
                ));
            } else if end.is_none() {
                out.push(format!(
                    "plate {}: paired: the end of {} at joint {} does not bolt onto {} (kept, \
                     not used)",
                    p.id, q.member, p.joint, q.plate
                ));
            } else if end.is_some_and(|c| c.leg == Some(BoltedLeg::Both)) {
                out.push(format!(
                    "plate {}: paired: {} is bolted by both legs (kept, not used)",
                    p.id, q.member
                ));
            } else if !q.held() {
                out.push(format!(
                    "plate {}: second plate of {} without bolts of its own into {}: it \
                     carries no force (one shear plane)",
                    p.id, q.member, q.plate
                ));
            }
        }
        if p.between && p.on.is_none() {
            out.push(format!(
                "plate {}: between, but it names no member it is on (kept, not used)",
                p.id
            ));
        }
        if let Some(m) = &p.held_by {
            let meets = t
                .members
                .iter()
                .any(|x| &x.id == m && x.nodes.contains(&p.joint));
            let onto = t.connections.iter().any(|c| {
                &c.member == m && c.joint == p.joint && c.onto.as_deref() == Some(p.id.as_str())
            });
            if !meets {
                out.push(format!(
                    "plate {}: held_by {m}: it does not meet at joint {} (kept, not used)",
                    p.id, p.joint
                ));
            } else if !onto {
                out.push(format!(
                    "plate {}: held_by {m}: its end at joint {} does not bolt onto the plate \
                     (kept, not used)",
                    p.id, p.joint
                ));
            }
        }
        if let Some(l) = &p.leg_bolts {
            if !t
                .members
                .iter()
                .any(|x| x.id == l.member && x.nodes.contains(&p.joint))
            {
                out.push(format!(
                    "plate {}: leg_bolts onto {}: it does not meet at joint {} (kept, not used)",
                    p.id, l.member, p.joint
                ));
            }
            if l.bolt_points.is_empty() {
                out.push(format!(
                    "plate {}: leg_bolts without bolt_points (kept, not used)",
                    p.id
                ));
            } else if l.bolts.count as usize != l.bolt_points.len() {
                out.push(format!(
                    "plate {}: leg_bolts count {} but {} bolt_points: the points taken",
                    p.id,
                    l.bolts.count,
                    l.bolt_points.len()
                ));
            }
            if matches!(l.leg, Some(BoltedLeg::Both | BoltedLeg::None)) {
                out.push(format!(
                    "plate {}: leg_bolts leg = \"{}\": long or short only (worked out instead)",
                    p.id,
                    l.leg.map_or("", |x| x.as_str())
                ));
            }
            // (Version 36) The angle of a built-up member: counted
            // from 1.
            if l.angle == Some(0) {
                out.push(format!(
                    "plate {}: leg_bolts angle = 0: the angles are counted from 1 (the angle \
                     the plate's first member faces taken instead)",
                    p.id
                ));
            }
        }
        if let Some(l) = &p.also_bolts {
            if !t
                .members
                .iter()
                .any(|x| x.id == l.member && x.nodes.contains(&p.joint))
            {
                out.push(format!(
                    "plate {}: also_bolts onto {}: it does not meet at joint {} (kept, not \
                     used)",
                    p.id, l.member, p.joint
                ));
            }
            if p.leg_bolts.as_ref().is_some_and(|x| x.member == l.member) {
                out.push(format!(
                    "plate {}: also_bolts onto {}, the member its leg_bolts name (kept, not \
                     used)",
                    p.id, l.member
                ));
            }
            if l.bolt_points.is_empty() {
                out.push(format!(
                    "plate {}: also_bolts without bolt_points (kept, not used)",
                    p.id
                ));
            } else if l.bolts.count as usize != l.bolt_points.len() {
                out.push(format!(
                    "plate {}: also_bolts count {} but {} bolt_points: the points taken",
                    p.id,
                    l.bolts.count,
                    l.bolt_points.len()
                ));
            }
            if matches!(l.leg, Some(BoltedLeg::Both | BoltedLeg::None)) {
                out.push(format!(
                    "plate {}: also_bolts leg = \"{}\": long or short only (worked out \
                     instead)",
                    p.id,
                    l.leg.map_or("", |x| x.as_str())
                ));
            }
        }
        for o in p.welded_ids() {
            if !t.plates.iter().any(|q| q.id == o && q.joint == p.joint) {
                out.push(format!(
                    "plate {}: welded to {o}: no plate of joint {} (kept, not used)",
                    p.id, p.joint
                ));
            }
        }
        if let Some(b) = &p.bend {
            match t.plates.iter().find(|q| q.id == b.to) {
                None => out.push(format!(
                    "plate {}: bent from {}: no such plate (kept, not used)",
                    p.id, b.to
                )),
                Some(q) if q.joint != p.joint || q.id == p.id => out.push(format!(
                    "plate {}: bent from {}: not another plate of joint {} (kept, not used)",
                    p.id, b.to, p.joint
                )),
                Some(q) => {
                    if (q.thickness.si() - p.thickness.si()).abs() > 1e-6 {
                        out.push(format!(
                            "plate {}: bent from {}, but the two flats differ in thickness \
                             (each checked as it is; one bent plate has one thickness)",
                            p.id, b.to
                        ));
                    }
                    if q.bend.as_ref().is_some_and(|c| c.to == p.id) && p.id < q.id {
                        out.push(format!(
                            "plates {} and {}: each bent from the other (one bend taken)",
                            p.id, q.id
                        ));
                    }
                }
            }
            let deg = b.angle.si().to_degrees();
            if !(deg > 0.0 && deg < 180.0) {
                out.push(format!(
                    "plate {}: bend angle {deg:.1}°: between 0 and 180° only (kept, not used)",
                    p.id
                ));
            }
            if b.inner_radius.si() < 0.0 {
                out.push(format!(
                    "plate {}: a negative inside bend radius (taken as 0)",
                    p.id
                ));
            }
            if !b.line.is_empty() && b.line.len() != 2 {
                out.push(format!(
                    "plate {}: the bend line takes two points ({} given; worked out from the \
                     flats instead)",
                    p.id,
                    b.line.len()
                ));
            }
        }
        if p.kind() == PlateKind::Welded {
            let with: Vec<String> = t
                .welded_assemblies(&p.joint)
                .into_iter()
                .find(|a| a.contains(&p.id))
                .unwrap_or_default()
                .into_iter()
                .filter(|x| x != &p.id)
                .collect();
            out.push(if with.is_empty() {
                format!(
                    "plate {}: kind = \"welded\" (welded onto the leg, 2026-11-03) read as a \
                     plate; a welded plate is now several plates welded together (welded_to)",
                    p.id
                )
            } else {
                format!(
                    "plate {}: kind = \"welded\" (welded onto the leg, 2026-11-03) read as \
                     welded to {} (one welded plate)",
                    p.id,
                    with.join(", ")
                )
            });
        }
    }
    out
}
