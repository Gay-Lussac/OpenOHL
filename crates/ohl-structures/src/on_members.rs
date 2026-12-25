// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Joints on members (decision 2026-10-21): an attachment point
//! needs a joint; it cannot be put on a member (a bar). A joint is
//! inserted on the member instead and the member split there into pieces
//! that stay **continuous** through the joint: the same properties on
//! both sides, a rigid connection (moment continuity for frames, not a
//! hinge).
//!
//! The joint itself holds nothing sideways: a string, an insulator or a
//! point's rigid link is no restraint. So each piece says which member it
//! was cut from (`cut_from`, structure file version 42, 2026-12-25), and
//! its buckling length is worked out from that when it is read, never
//! stored: [`whole_lengths`] adds up the pieces as they are now, so a joint
//! moved or deleted, an end changed or a second cut cannot leave an old
//! length behind. A design code takes each axis between the points that
//! hold it, as for any other member. An `lk` in the file is one somebody
//! typed, and wins. Files cut before hold an `lk` the cut wrote
//! ([`cut_earlier`]): kept as they are.
//!
//! Files written before name a point's place along a member (`member`,
//! `at`, 0–1 from its first joint). They are read as if the joint had
//! been inserted: [`plan`] gives the joints and pieces, applied to the
//! structure as read ([`crate::StructureType`]), to the tables the
//! structure analysis reads ([`apply_to_table`]) and, in the structure
//! application, to the file as edited (`ohl-structure-edit`). Joint ids:
//! the first point's label there (`-a`, `-a2`… when taken), as before;
//! the pieces: the member's id for the first, `<id>-2`, `<id>-3`… for
//! the others (the next free). A point at an end of its member (`at` 0
//! or 1) is on that end's joint: nothing is inserted.

use ohl_core::geometry::vec3::dot;
use ohl_core::units::Length;
use serde::Deserialize;

/// A joint inserted on a member.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberJoint {
    /// Its id.
    pub id: String,
    /// The member it is on (its id before the split).
    pub member: String,
    /// Fraction of the member's length from its first joint.
    pub at: f64,
    /// Where it is, local axes, m.
    pub position: [f64; 3],
}

/// A piece of a split member.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberPiece {
    /// Its id (the member's for the first piece).
    pub id: String,
    /// Its two joints.
    pub nodes: [String; 2],
}

/// A member split at joints inserted on it.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberSplit {
    /// The member's id.
    pub member: String,
    /// Its pieces from its first joint to its second.
    pub pieces: Vec<MemberPiece>,
    /// The member every piece says it was cut from (`cut_from`): the
    /// member itself, or the one it was a piece of already.
    pub cut_from: String,
}

/// What [`plan`] inserts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnMembers {
    /// The joints inserted, in the order of the points.
    pub joints: Vec<MemberJoint>,
    /// The members split, in the order of the members.
    pub splits: Vec<MemberSplit>,
    /// Each point placed along a member: its label and its joint.
    pub points: Vec<(String, String)>,
}

impl OnMembers {
    /// Nothing to insert.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// A member as [`plan`] sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberRow<'a> {
    /// Id.
    pub id: &'a str,
    /// Its joints.
    pub nodes: [&'a str; 2],
    /// The member it was cut from already, if any.
    pub cut_from: Option<&'a str>,
}

/// The whole member a piece belongs to, as its pieces are now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whole {
    /// Its length along the pieces, m.
    pub length: f64,
    /// The largest bend from one piece to the next, radians (0: straight;
    /// π where the pieces branch).
    pub bend: f64,
}

/// Per member, the whole member it is a piece of: the members cut from the
/// same one (`cut_from`) that meet end to end, itself among them. None: it
/// was not cut. `points`: the joints' positions, m; `members`: what each
/// was cut from and its two joints.
pub fn whole_lengths(
    points: &[[f64; 3]],
    members: &[(Option<&str>, [usize; 2])],
) -> Vec<Option<Whole>> {
    let mut of: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for (k, (from, _)) in members.iter().enumerate() {
        if let Some(f) = from {
            of.entry(f).or_default().push(k);
        }
    }
    let mut out = vec![None; members.len()];
    for pieces in of.values() {
        for &start in pieces {
            if out[start].is_some() {
                continue;
            }
            let mut found = vec![start];
            let mut n = 0;
            while n < found.len() {
                let ends = members[found[n]].1;
                for &p in pieces {
                    if !found.contains(&p) && members[p].1.iter().any(|j| ends.contains(j)) {
                        found.push(p);
                    }
                }
                n += 1;
            }
            let mut at: std::collections::BTreeMap<usize, Vec<[f64; 3]>> = Default::default();
            let mut length = 0.0;
            for &p in &found {
                let [i, j] = members[p].1;
                let (d, l) = direction(points, i, j);
                length += l;
                at.entry(i).or_default().push(d);
                at.entry(j).or_default().push(d.map(|x| -x));
            }
            let bend = at
                .values()
                .map(|d| match d.as_slice() {
                    [_] => 0.0,
                    [a, b] => (-dot(*a, *b)).clamp(-1.0, 1.0).acos(),
                    _ => std::f64::consts::PI,
                })
                .fold(0.0, f64::max);
            for p in found {
                out[p] = Some(Whole { length, bend });
            }
        }
    }
    out
}

/// From joint `i` to `j`: the unit direction and the length, m.
fn direction(points: &[[f64; 3]], i: usize, j: usize) -> ([f64; 3], f64) {
    let d = [0, 1, 2].map(|k| points[j][k] - points[i][k]);
    let l = dot(d, d).sqrt();
    (d.map(|x| x / l.max(1e-12)), l)
}

/// The members that look cut by an earlier version of this program, each
/// as its pieces in order: members meeting end to end in line with one
/// same `lk` in the file, together that long. It cannot be known for
/// certain — somebody may have typed the same length on each — so nothing
/// is changed from this: it is said, and offered. `members`: the `lk`
/// written (m; none, or one that is no candidate) and the two joints;
/// `in_line`: the largest bend taken as in line, radians.
pub fn cut_earlier(
    points: &[[f64; 3]],
    members: &[(Option<f64>, [usize; 2])],
    in_line: f64,
) -> Vec<Vec<usize>> {
    let mut at: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (k, (lk, ends)) in members.iter().enumerate() {
        if lk.is_some() {
            for j in ends {
                at.entry(*j).or_default().push(k);
            }
        }
    }
    // The member going on from `k` through joint `j` with the same length.
    let next = |k: usize, j: usize| -> Option<usize> {
        let away = |m: usize| {
            let [a, b] = members[m].1;
            direction(points, j, if a == j { b } else { a }).0
        };
        at.get(&j)?.iter().copied().find(|&o| {
            o != k
                && members[o].0 == members[k].0
                && (-dot(away(k), away(o))).clamp(-1.0, 1.0).acos() <= in_line
        })
    };
    let other = |k: usize, j: usize| {
        let [a, b] = members[k].1;
        if a == j { b } else { a }
    };
    let mut seen = vec![false; members.len()];
    let mut out = Vec::new();
    for start in 0..members.len() {
        let Some(lk) = members[start].0 else { continue };
        if seen[start] {
            continue;
        }
        // Back to the first of them, then forwards.
        let (mut k, mut j) = (start, members[start].1[0]);
        let mut back = vec![k];
        while let Some(o) = next(k, j).filter(|o| !back.contains(o)) {
            back.push(o);
            j = other(o, j);
            k = o;
        }
        let mut line = vec![k];
        let mut to = other(k, j);
        while let Some(o) = next(k, to).filter(|o| !line.contains(o)) {
            line.push(o);
            to = other(o, to);
            k = o;
        }
        for &m in &line {
            seen[m] = true;
        }
        let length = |m: usize| direction(points, members[m].1[0], members[m].1[1]).1;
        let mut from = 0;
        while from < line.len() {
            let mut sum = length(line[from]);
            let last = (from + 1..line.len()).find(|&n| {
                sum += length(line[n]);
                (sum - lk).abs() <= 1e-6 * lk
            });
            match last {
                Some(n) => {
                    out.push(line[from..=n].to_vec());
                    from = n + 1;
                }
                None => from += 1,
            }
        }
    }
    out
}

/// The next free id after `id`: `<id>-2`, `<id>-3`…
fn next_piece(id: &str, taken: &mut std::collections::BTreeSet<String>) -> String {
    let piece = (2..)
        .map(|n| format!("{id}-{n}"))
        .find(|c| !taken.contains(c))
        .expect("a free id");
    taken.insert(piece.clone());
    piece
}

/// The id a point labelled `label` gets as a new joint: `label`, else
/// `<label>-a`, `<label>-a2`, `<label>-a3`… (the first not taken, then
/// taken).
pub(crate) fn free_point_id(label: &str, taken: &mut std::collections::BTreeSet<String>) -> String {
    let id = std::iter::once(label.to_owned())
        .chain(std::iter::once(format!("{label}-a")))
        .chain((2..).map(|n| format!("{label}-a{n}")))
        .find(|id| !taken.contains(id))
        .expect("a free id");
    taken.insert(id.clone());
    id
}

/// Splits `members` at the joints `at` (member id, fraction, joint id):
/// each member's pieces in order, the first keeping its id.
pub fn split_members(members: &[MemberRow], at: &[(String, f64, String)]) -> Vec<MemberSplit> {
    let mut taken: std::collections::BTreeSet<String> =
        members.iter().map(|m| m.id.to_owned()).collect();
    let mut out = Vec::new();
    for m in members {
        let mut here: Vec<(f64, &str)> = at
            .iter()
            .filter(|(id, _, _)| id == m.id)
            .map(|(_, f, j)| (*f, j.as_str()))
            .collect();
        if here.is_empty() {
            continue;
        }
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        here.dedup_by(|a, b| a.0.to_bits() == b.0.to_bits());
        let mut ends: Vec<&str> = vec![m.nodes[0]];
        ends.extend(here.iter().map(|(_, j)| *j));
        ends.push(m.nodes[1]);
        let pieces = ends
            .windows(2)
            .enumerate()
            .map(|(k, w)| MemberPiece {
                id: if k == 0 {
                    m.id.to_owned()
                } else {
                    next_piece(m.id, &mut taken)
                },
                nodes: [w[0].to_owned(), w[1].to_owned()],
            })
            .collect();
        out.push(MemberSplit {
            member: m.id.to_owned(),
            pieces,
            cut_from: m.cut_from.unwrap_or(m.id).to_owned(),
        });
    }
    out
}

/// The joints to insert for the points placed along members (label,
/// member, fraction), the members split there, and each point's joint.
/// `joints`: the joints' ids and positions (local axes, m). Refused: a
/// member not there, a fraction outside 0–1.
pub fn plan(
    joints: &[(&str, [f64; 3])],
    members: &[MemberRow],
    points: &[(&str, &str, f64)],
) -> Result<OnMembers, String> {
    let mut taken: std::collections::BTreeSet<String> =
        joints.iter().map(|(id, _)| (*id).to_owned()).collect();
    let pos = |id: &str| {
        joints
            .iter()
            .find(|j| j.0 == id)
            .map(|j| j.1)
            .ok_or_else(|| format!("no joint \"{id}\""))
    };
    let mut out = OnMembers::default();
    for &(label, member, at) in points {
        let bad = |m: String| format!("point {label}: {m}");
        let m = members
            .iter()
            .find(|m| m.id == member)
            .ok_or_else(|| bad(format!("no member \"{member}\"")))?;
        if !(0.0..=1.0).contains(&at) {
            return Err(bad("at must be between 0 and 1".into()));
        }
        // At an end: that end's joint.
        if at == 0.0 || at == 1.0 {
            let end = m.nodes[usize::from(at == 1.0)];
            out.points.push((label.to_owned(), end.to_owned()));
            continue;
        }
        if let Some(j) = out
            .joints
            .iter()
            .find(|j| j.member == member && j.at.to_bits() == at.to_bits())
        {
            out.points.push((label.to_owned(), j.id.clone()));
            continue;
        }
        let (a, b) = (pos(m.nodes[0]).map_err(bad)?, pos(m.nodes[1]).map_err(bad)?);
        let id = free_point_id(label, &mut taken);
        out.joints.push(MemberJoint {
            id: id.clone(),
            member: member.to_owned(),
            at,
            position: [0, 1, 2].map(|k| a[k] + at * (b[k] - a[k])),
        });
        out.points.push((label.to_owned(), id));
    }
    let at: Vec<(String, f64, String)> = out
        .joints
        .iter()
        .map(|j| (j.member.clone(), j.at, j.id.clone()))
        .collect();
    out.splits = split_members(members, &at);
    Ok(out)
}

/// A position as written in files, `"… m"` each, exactly (so the joint
/// reads back bit for bit).
pub fn point_value(p: [f64; 3]) -> toml::Value {
    toml::Value::Array(
        p.iter()
            .map(|v| toml::Value::String(format!("{v:?} m")))
            .collect(),
    )
}

/// [`plan`] for the tables of a structure file (`[[node]]`,
/// `[[member]]`, `[[point]]`). None: no point along a member.
pub fn plan_for_table(file: &toml::Table) -> Result<Option<OnMembers>, String> {
    let points: Vec<(String, String, f64)> = file
        .get("point")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let label = p.get("label")?.as_str()?;
            let member = p.get("member")?.as_str()?;
            let at = p.get("at")?;
            let at = at
                .as_float()
                .or_else(|| at.as_integer().map(|i| i as f64))?;
            Some((label.to_owned(), member.to_owned(), at))
        })
        .collect();
    if points.is_empty() {
        return Ok(None);
    }
    let length3 = |v: &toml::Value| -> Option<[f64; 3]> {
        <[Length; 3]>::deserialize(v.clone())
            .ok()
            .map(|l| l.map(Length::si))
    };
    let nodes: Vec<(String, [f64; 3])> = file
        .get("node")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|n| Some((n.get("id")?.as_str()?.to_owned(), length3(n.get("point")?)?)))
        .collect();
    /// Id, joints and what it was cut from already.
    type Row = (String, [String; 2], Option<String>);
    let rows: Vec<Row> = file
        .get("member")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let ends = m.get("nodes")?.as_array()?;
            Some((
                m.get("id")?.as_str()?.to_owned(),
                [
                    ends.first()?.as_str()?.to_owned(),
                    ends.get(1)?.as_str()?.to_owned(),
                ],
                m.get("cut_from")
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned),
            ))
        })
        .collect();
    plan(
        &nodes
            .iter()
            .map(|(id, p)| (id.as_str(), *p))
            .collect::<Vec<_>>(),
        &rows
            .iter()
            .map(|(id, n, from)| MemberRow {
                id,
                nodes: [&n[0], &n[1]],
                cut_from: from.as_deref(),
            })
            .collect::<Vec<_>>(),
        &points
            .iter()
            .map(|(l, m, at)| (l.as_str(), m.as_str(), *at))
            .collect::<Vec<_>>(),
    )
    .map(Some)
}

/// [`plan`] applied to the tables of a structure file: the joints
/// inserted (kind `attach`) after the others, each split member's first
/// piece in its place (its second joint the first inserted), the further
/// pieces after the members (every field of the member, and `cut_from`),
/// each point on its joint (`node`) instead of `member` and `at`.
/// Whether anything changed.
pub fn apply_to_table(file: &mut toml::Table) -> Result<bool, String> {
    let Some(plan) = plan_for_table(file)? else {
        return Ok(false);
    };
    let table = |pairs: Vec<(&str, toml::Value)>| {
        toml::Value::Table(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    };
    let array = |file: &mut toml::Table, key: &str| -> Vec<toml::Value> {
        file.get(key)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut node_tables = array(file, "node");
    for j in &plan.joints {
        node_tables.push(table(vec![
            ("id", toml::Value::String(j.id.clone())),
            ("point", point_value(j.position)),
            ("kind", toml::Value::String("attach".into())),
        ]));
    }
    file.insert("node".into(), toml::Value::Array(node_tables));
    let mut members = array(file, "member");
    let mut more = Vec::new();
    for s in &plan.splits {
        let Some(m) = members
            .iter_mut()
            .find(|m| m.get("id").and_then(toml::Value::as_str) == Some(s.member.as_str()))
        else {
            continue;
        };
        let Some(t) = m.as_table_mut() else { continue };
        t.insert("cut_from".into(), toml::Value::String(s.cut_from.clone()));
        for (k, piece) in s.pieces.iter().enumerate() {
            let nodes = toml::Value::Array(
                piece
                    .nodes
                    .iter()
                    .map(|n| toml::Value::String(n.clone()))
                    .collect(),
            );
            if k == 0 {
                t.insert("nodes".into(), nodes);
                continue;
            }
            let mut p = t.clone();
            p.insert("id".into(), toml::Value::String(piece.id.clone()));
            p.insert("nodes".into(), nodes);
            more.push(toml::Value::Table(p));
        }
    }
    members.extend(more);
    file.insert("member".into(), toml::Value::Array(members));
    let mut point_tables = array(file, "point");
    for p in point_tables
        .iter_mut()
        .filter_map(toml::Value::as_table_mut)
    {
        let Some(label) = p.get("label").and_then(toml::Value::as_str) else {
            continue;
        };
        let Some((_, joint)) = plan.points.iter().find(|(l, _)| l == label) else {
            continue;
        };
        let joint = joint.clone();
        p.remove("member");
        p.remove("at");
        p.insert("node".into(), toml::Value::String(joint));
    }
    file.insert("point".into(), toml::Value::Array(point_tables));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(id: &'a str, a: &'a str, b: &'a str) -> MemberRow<'a> {
        MemberRow {
            id,
            nodes: [a, b],
            cut_from: None,
        }
    }

    /// Two points at one place share a joint; another place, another
    /// joint; the member split in three pieces that say what they were cut
    /// from; a point at an end is on that end's joint; ids taken get a
    /// suffix. A piece cut again: still the first member's.
    #[test]
    fn joints_inserted_and_members_split() {
        let joints = [("N1", [0.0, 0.0, 30.0]), ("N2", [-8.0, 0.0, 30.0])];
        let p = plan(
            &joints,
            &[row("arm", "N1", "N2"), row("arm-2", "N2", "N1")],
            &[
                ("B", "arm", 0.75),
                ("B2", "arm", 0.75),
                ("N1", "arm", 0.25),
                ("E", "arm", 1.0),
            ],
        )
        .unwrap();
        assert_eq!(
            p.points,
            [
                ("B".to_owned(), "B".to_owned()),
                ("B2".to_owned(), "B".to_owned()),
                ("N1".to_owned(), "N1-a".to_owned()),
                ("E".to_owned(), "N2".to_owned()),
            ]
        );
        assert_eq!(p.joints.len(), 2);
        assert_eq!(p.joints[0].position, [-6.0, 0.0, 30.0]);
        assert_eq!(p.joints[1].position, [-2.0, 0.0, 30.0]);
        assert_eq!(p.splits.len(), 1);
        let s = &p.splits[0];
        let ids: Vec<&str> = s.pieces.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["arm", "arm-3", "arm-4"]);
        let ends: Vec<[&str; 2]> = s
            .pieces
            .iter()
            .map(|x| [x.nodes[0].as_str(), x.nodes[1].as_str()])
            .collect();
        assert_eq!(ends, [["N1", "N1-a"], ["N1-a", "B"], ["B", "N2"]]);
        assert_eq!(s.cut_from, "arm");
        let again = MemberRow {
            cut_from: Some("arm"),
            ..row("arm-3", "N1", "N2")
        };
        let p = plan(&joints, &[again], &[("B", "arm-3", 0.75)]).unwrap();
        assert_eq!(p.splits[0].cut_from, "arm");
        assert!(plan(&joints, &[row("arm", "N1", "N2")], &[("x", "nope", 0.5)]).is_err());
        assert!(plan(&joints, &[row("arm", "N1", "N2")], &[("x", "arm", 1.5)]).is_err());
    }

    /// The tables: the joint added (attach), the member split, the point
    /// on its joint; a file without points along members unchanged.
    #[test]
    fn tables_rewritten() {
        let text = "[[node]]\nid = \"A\"\npoint = [\"0 m\", \"0 m\", \"0 m\"]\n\
            [[node]]\nid = \"B\"\npoint = [\"4 m\", \"0 m\", \"0 m\"]\n\
            [[member]]\nid = \"beam\"\nnodes = [\"A\", \"B\"]\nsection = \"s\"\nkind = \"frame\"\n\
            [[point]]\nlabel = \"P1\"\nmember = \"beam\"\nat = 0.25\n";
        let mut file: toml::Table = toml::from_str(text).unwrap();
        assert!(apply_to_table(&mut file).unwrap());
        let nodes = file["node"].as_array().unwrap();
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[2]["id"].as_str(), Some("P1"));
        assert_eq!(nodes[2]["kind"].as_str(), Some("attach"));
        let members = file["member"].as_array().unwrap();
        assert_eq!(members.len(), 2);
        assert_eq!(members[1]["id"].as_str(), Some("beam-2"));
        assert_eq!(members[1]["section"].as_str(), Some("s"));
        for m in members {
            assert_eq!(m["cut_from"].as_str(), Some("beam"));
            assert!(m.get("lk").is_none());
        }
        let point = &file["point"].as_array().unwrap()[0];
        assert_eq!(point["node"].as_str(), Some("P1"));
        assert!(point.get("member").is_none() && point.get("at").is_none());
        let mut plain: toml::Table =
            toml::from_str("[[point]]\nlabel = \"x\"\nnode = \"A\"\n").unwrap();
        assert!(!apply_to_table(&mut plain).unwrap());
    }

    /// Along x at 0, 1.5, 3 and 6 m, one off the line, one far away.
    const AT: [[f64; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [1.5, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [6.0, 0.0, 0.0],
        [6.0, 3.0, 0.0],
        [20.0, 0.0, 0.0],
    ];

    /// The whole length follows the pieces as they are: cut twice, the
    /// three together; a piece gone, the two left; an end moved, the new
    /// length and its bend; the pieces apart, each its own; another
    /// member's piece in line not counted.
    #[test]
    fn whole_lengths_follow_the_pieces() {
        let a = Some("a");
        let w = |m: &[(Option<&str>, [usize; 2])]| -> Vec<Option<(f64, f64)>> {
            whole_lengths(&AT, m)
                .into_iter()
                .map(|w| w.map(|w| (w.length, w.bend.to_degrees().round())))
                .collect()
        };
        assert_eq!(
            w(&[(a, [0, 1]), (a, [2, 1]), (a, [2, 3]), (None, [3, 5])]),
            [Some((6.0, 0.0)), Some((6.0, 0.0)), Some((6.0, 0.0)), None]
        );
        assert_eq!(w(&[(a, [0, 1]), (a, [1, 2])]), [Some((3.0, 0.0)); 2]);
        assert_eq!(
            w(&[(a, [0, 1]), (a, [2, 3])]),
            [Some((1.5, 0.0)), Some((3.0, 0.0))]
        );
        assert_eq!(
            w(&[(a, [0, 2]), (Some("b"), [2, 3])]),
            [Some((3.0, 0.0)), Some((3.0, 0.0))]
        );
        // From 3 m along x to (6, 3): 45° off, √18 m.
        let bent = w(&[(a, [0, 2]), (a, [2, 4])])[0].unwrap();
        assert!((bent.0 - (3.0 + 18.0f64.sqrt())).abs() < 1e-12 && bent.1 == 45.0);
        assert_eq!(
            w(&[(a, [0, 2]), (a, [2, 3]), (a, [2, 4])])[0].unwrap().1,
            180.0
        );
    }

    /// Pieces an earlier version cut, told by their `lk`: together that
    /// long and in line, whatever their order; not a length of another
    /// size, not a bent line, not one member alone.
    #[test]
    fn members_cut_earlier_are_found() {
        let line = 5f64.to_radians();
        let six = Some(6.0);
        assert_eq!(
            cut_earlier(&AT, &[(six, [2, 1]), (six, [2, 3]), (six, [0, 1])], line),
            [vec![1, 0, 2]]
        );
        // Two members cut one after the other, each 3 m.
        let three = Some(3.0);
        let halves = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
        ];
        assert_eq!(
            cut_earlier(
                &halves,
                &[
                    (three, [0, 1]),
                    (three, [1, 2]),
                    (three, [2, 3]),
                    (three, [3, 4])
                ],
                line
            ),
            [vec![0, 1], vec![2, 3]]
        );
        let none: Vec<Vec<usize>> = Vec::new();
        assert_eq!(
            cut_earlier(&AT, &[(Some(5.0), [0, 2]), (Some(5.0), [2, 3])], line),
            none
        );
        let bent = Some(3.0 + 18.0f64.sqrt());
        assert_eq!(
            cut_earlier(&AT, &[(bent, [0, 2]), (bent, [2, 4])], line),
            none
        );
        assert_eq!(
            cut_earlier(&AT, &[(six, [0, 3]), (None, [3, 5])], line),
            none
        );
    }
}
