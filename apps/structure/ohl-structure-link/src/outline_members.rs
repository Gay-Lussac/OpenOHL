// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Level 3 members created from a level 2 outline** (2026-11-28, roadmap
//! O49 stage 2; the words of 2026-11-26: "Would it maybe help the
//! joints to also automate the level 3? (choice of members) where there
//! would be a basic choice and then plugins can adapt the values based on
//! norms", then "Okay go ahead with the builder"; built, in active
//! development, not approved yet).
//!
//! A level 2 structure is an outline: joints and members as sticks, some
//! or all without a section. This module proposes a section for every
//! such member, in four steps:
//!
//! 1. **The role** of each member ([`roles`]): its `class` where the file
//!    gives one; else what the body generator that made it says (its leg
//!    and redundant groups); else the shape — a leg runs steeply (within
//!    30° of the vertical) in line from a foot (a joint held up), a horizontal
//!    lies within 5° of the horizontal, the rest are diagonals. The shape
//!    never says a member is a redundant (said, NOT ON THE SAFE SIDE).
//! 2. **The groups** ([`proposed_groups`]): a member's `group` is kept;
//!    members without one are proposed groups — the same role, pieces
//!    running on in line (within the core's 1° for one part) one part,
//!    mirror images about the structure's x and y planes one group (the
//!    fabrication's repetition); with a longest piece (a setting, O49
//!    question 4) a leg run longer than it spliced at a joint from the
//!    foot up ([`proposed_groups_with`]). A proposal: shown, written only
//!    by Apply.
//! 3. **The first choice** (`first_choice`) — the program's own starting
//!    rule, not a design code's: per group the lightest section of its
//!    role's family with every member's slenderness L_k / r_min at most the
//!    role's starting value (L_k along its run between the points held in
//!    two directions, `buckling_lengths`) and, with the forces of a first
//!    solve on the
//!    slenderness choice (first order), its largest tension at most the
//!    starting share of A·f_y and its largest compression at most that
//!    share of the smaller of A·f_y and its Euler load. Where the structure
//!    does not solve with it (a joint's buckling mode), the groups of the
//!    members the solver names and of every member meeting at the joints
//!    the mode moves most start heavier at once (O49 question 19, said);
//!    where the mode returns to a joint held only in one line or one plane
//!    (`returning`), refused at once, the joint, its members and plane
//!    named (O49 question 25: no section change holds it).
//! 4. **The member sizer** ([`crate::sizing`], stage 1) from that start:
//!    the lightest section per group passing the code's check, the code's
//!    limits and the joint-fit limits, the forces solved again until the
//!    choice settles, a full run with the chosen sections.
//!
//! **Never silent**: [`create`] proposes, [`apply`] writes the groups the
//! designer ticked (their section, their proposed group, their class where
//! the file had none) as one edit. A section given by hand is kept unless
//! its group is named in [`Settings::replace`]. A group for which no
//! section of the library passes is not written: its members stay outline
//! members and the structure stays level 2 there (said per group).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_sections::SectionLibrary;
use ohl_structures::StructureType;
use toml_edit::DocumentMut;

use crate::sizing::{self, Basis, Candidate, Sizing, SizingInput};

/// What a member is for, as the first choice and the families take it (the
/// decided order of the classes, 2026-11-19: legs, diagonals, secondary
/// bracing, redundants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// A leg (class `leg`: a main corner member, an arm's chord).
    Leg,
    /// A diagonal: bracing (class `bracing` or `crossing`) not lying
    /// horizontal.
    Diagonal,
    /// A horizontal, plan or hip member: bracing lying horizontal (within
    /// [`HORIZONTAL_DEG`]).
    Horizontal,
    /// A redundant (class `redundant`).
    Redundant,
}

impl Role {
    /// Every role, in the decided order.
    pub const ALL: [Role; 4] = [Role::Leg, Role::Diagonal, Role::Horizontal, Role::Redundant];

    /// Its name (in group names, on the command line).
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Leg => "leg",
            Role::Diagonal => "diagonal",
            Role::Horizontal => "horizontal",
            Role::Redundant => "redundant",
        }
    }

    /// The role named `name`.
    pub fn named(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == name)
    }

    /// The member class written for it (`[member.design] class`).
    pub fn class(self) -> &'static str {
        match self {
            Role::Leg => "leg",
            Role::Diagonal | Role::Horizontal => "bracing",
            Role::Redundant => "redundant",
        }
    }

    /// Its place in [`Role::ALL`].
    pub fn place(self) -> usize {
        self as usize
    }
}

/// Where a member's role comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoleFrom {
    /// The file's `class`.
    Class,
    /// The body generator that made it (its leg or redundant group).
    Generator,
    /// The shape (no class in the file).
    Shape,
}

/// A leg worked out from the shape runs within 30° of the vertical: its
/// direction's vertical part at least this (as
/// [`crate::joint_order::LEG_STEEP`]). The program's value, not a
/// standard's.
pub const LEG_STEEP: f64 = crate::joint_order::LEG_STEEP;

/// A leg worked out from the shape runs on in line from a supported joint
/// within this angle per joint, degrees (a taper change of a tower's leg is
/// a few degrees; as Orient angles' in-line tolerance). The program's
/// value, not a standard's.
pub const LEG_IN_LINE_DEG: f64 = crate::IN_LINE_DEG;

/// Bracing lying within this of the horizontal is a horizontal, degrees
/// (as the joint layout's secondary bracing). The program's value.
pub const HORIZONTAL_DEG: f64 = 5.0;

/// Pieces running on in line through a joint within this are one part of a
/// proposed group, degrees: the core's value for one part.
pub const ONE_PART_DEG: f64 = ohl_structures::connections::CONTINUOUS_ANGLE_DEG;

/// The first choice's largest slenderness L_k / r_min per role
/// ([`Role::ALL`]'s order) by default: legs 100, diagonals and horizontals
/// 150, redundants 200 — the program's own starting values, not a design
/// code's (each below the slenderness limits of the bundled codes, so the
/// start itself meets them).
pub const START_SLENDERNESS: [f64; 4] = [100.0, 150.0, 150.0, 200.0];

/// The first choice's largest axial force as a share of A·f_y and, in
/// compression, of the member's Euler load, by default (the program's own
/// starting value, not a design code's: room for the buckling reduction
/// and the net section, which the code's check then works out; half the
/// Euler load keeps a second-order solve stable).
pub const START_STRESS: f64 = 0.5;

/// The most times the start is made heavier when the structure does not
/// solve with the first choice (each time the groups the solver names,
/// else every group). The program's bound on the work, not a standard's.
pub const MAX_HEAVIER_STARTS: usize = 12;

/// How the member sizer takes back a choice the structure does not solve
/// with where the solver names no group: the nearer eighth of the groups
/// made lighter each time (the sizer from sections given by hand: the
/// nearer half), at most 40 times before every group goes back (with a
/// half-way take-back, [`sizing::TakeBack`]: 80 half-way, then 40 all the
/// way, [`sizing::HALF_WAY_TRIES`]). Finer than from a real start, because
/// here a group taken back starts from its first choice — the program's
/// heavy start, not a designer's section. The program's values.
pub const TAKE_BACK: (usize, usize) = (8, 40);

/// How many sections up in its family a group starts each time the
/// structure does not solve with it. The program's value.
pub const HEAVIER_STEP: usize = 2;

/// The shape of the default family: equal angles.
pub const DEFAULT_SHAPE: &str = "equal_angle";

/// A family of sections: a shape (its name in files) and a material's id
/// or grade (the materials naming one `grade` in the library are one
/// family: their sections in one list, each with its own strength).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// The shape (`equal_angle`, `unequal_angle`, `circular_hollow`…).
    pub shape: String,
    /// The material's grade key: its `grade`, else its id (none: sections
    /// without a material).
    pub material: Option<String>,
}

impl Family {
    /// In words: "equal_angle · s355".
    pub fn words(&self) -> String {
        match &self.material {
            Some(m) => format!("{} · {m}", self.shape),
            None => self.shape.clone(),
        }
    }
}

/// The settings (stored in no file).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The member sizer's (the target, the joint-fit limits, the rounds;
    /// its `keep` and `split` by the names its groups get here).
    pub sizing: sizing::Settings,
    /// The first choice's largest slenderness per role ([`Role::ALL`]).
    pub start_slenderness: [f64; 4],
    /// The first choice's largest axial force as a share of A·f_y.
    pub start_stress: f64,
    /// Members without a group are proposed groups (off: each alone).
    pub propose_groups: bool,
    /// The longest piece of a proposed leg group, m — the shop's longest
    /// bar: a leg run longer than it is spliced at a joint (O49 question
    /// 4). None (the default): a leg in line from the foot to the top is
    /// one group, as before.
    pub longest_piece: Option<f64>,
    /// Per role ([`Role::ALL`]) its family (none: the default,
    /// [`default_family`]).
    pub families: [Option<Family>; 4],
    /// Groups whose sections are given by hand to size too (by the names
    /// the sizer gives them); the others are kept as they are.
    pub replace: Vec<String>,
    /// (O49 question 19; off by default) Where the first choice does not
    /// solve, start heavier only the groups of the members the solver
    /// names (else those around the joints moving most) — the rule until
    /// 2026-12-09; by default those of both at once.
    pub heavier_named_only: bool,
    /// (O49 question 25; off by default) Where the first choice's buckling
    /// mode returns to a joint held in one line or one plane whose groups
    /// were already started heavier, go on with the tries up to
    /// [`MAX_HEAVIER_STARTS`] — the rule until 2026-12-10; by default
    /// refused at once, the joints named (`returning`).
    pub heavier_every_try: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sizing: sizing::Settings::default(),
            start_slenderness: START_SLENDERNESS,
            start_stress: START_STRESS,
            propose_groups: true,
            longest_piece: None,
            families: [None, None, None, None],
            replace: Vec::new(),
            heavier_named_only: false,
            heavier_every_try: false,
        }
    }
}

/// What the creation works on (as the sizer's input, with these settings).
pub struct Input<'a> {
    /// The structure (level 2: members without a section).
    pub structure: &'a StructureType,
    /// Its file's text.
    pub text: &'a str,
    /// Its folder.
    pub dir: Option<&'a Path>,
    /// The project's section library.
    pub sections: &'a SectionLibrary,
    /// The load table.
    pub table: &'a ohl_structure_loads::LoadTable,
    /// The recipes of its cases.
    pub recipes: &'a [ohl_structure_loads::LoadCaseRecipe],
    /// The cases.
    pub cases: &'a [crate::CaseToRun],
    /// The settings.
    pub settings: &'a Settings,
}

/// The families of `lib` with a known mass, each with how many sections,
/// by shape and material (one grade's materials one family).
pub fn families(lib: &SectionLibrary) -> Vec<(Family, usize)> {
    let mut by: BTreeMap<(String, Option<String>), usize> = BTreeMap::new();
    for s in &lib.sections {
        if sizing::mass_per_metre(lib, s).is_some() {
            *by.entry(sizing::family(lib, s)).or_default() += 1;
        }
    }
    by.into_iter()
        .map(|((shape, material), n)| (Family { shape, material }, n))
        .collect()
}

/// The default family of `lib`: its equal angles of the material most of
/// them have (as many: the lower yield strength — of a grade, its lowest —,
/// then the id); no equal angle: the family with the most sections. None:
/// no section with a known mass.
pub fn default_family(lib: &SectionLibrary) -> Option<Family> {
    let all = families(lib);
    let fy = |f: &Family| {
        f.material.as_deref().map_or(f64::INFINITY, |key| {
            lib.materials
                .iter()
                .filter(|m| lib.grade_key(&m.id) == key)
                .filter_map(|m| m.yield_strength)
                .fold(f64::INFINITY, f64::min)
        })
    };
    let best = |list: Vec<&(Family, usize)>| {
        list.into_iter()
            .max_by(|a, b| {
                a.1.cmp(&b.1)
                    .then(fy(&b.0).total_cmp(&fy(&a.0)))
                    .then(b.0.material.cmp(&a.0.material))
                    .then(b.0.shape.cmp(&a.0.shape))
            })
            .map(|x| x.0.clone())
    };
    let angles: Vec<&(Family, usize)> = all.iter().filter(|f| f.0.shape == DEFAULT_SHAPE).collect();
    if angles.is_empty() {
        best(all.iter().collect())
    } else {
        best(angles)
    }
}

/// A member's `class` as the file gives it.
fn class_of(m: &ohl_structures::structures::TypeMember) -> Option<&str> {
    m.design
        .as_ref()
        .and_then(|d| d.get("class"))
        .and_then(toml::Value::as_str)
}

/// The joints' places, m.
fn places(t: &StructureType) -> HashMap<&str, [f64; 3]> {
    t.nodes
        .iter()
        .map(|n| (n.id.as_str(), n.point.map(|v| v.si())))
        .collect()
}

/// A member's two ends and its length, m.
type Ends = ([f64; 3], [f64; 3], f64);

/// A member's place, the same for its mirror images ([`mirror_key`]).
type MirrorKey = [[i64; 3]; 2];

/// Member `m`'s ends and length (none: a joint missing, or no length).
fn ends(
    at: &HashMap<&str, [f64; 3]>,
    m: &ohl_structures::structures::TypeMember,
) -> Option<([f64; 3], [f64; 3], f64)> {
    let (a, b) = (*at.get(m.nodes[0].as_str())?, *at.get(m.nodes[1].as_str())?);
    let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    (l > 1e-9).then_some((a, b, l))
}

/// A support that holds its joint up (a foot): `fixed`, `pinned`, or
/// directions with z among them — a joint held only across a plane is
/// none.
fn is_foot(support: &toml::Value) -> bool {
    match support {
        toml::Value::Array(a) => a.iter().any(|x| x.as_str() == Some("z")),
        _ => true,
    }
}

/// Per member of `t` (in its order) its role and where it comes from
/// ([module docs](self)).
pub fn roles(t: &StructureType) -> Vec<(Role, RoleFrom)> {
    let at = places(t);
    let geo: Vec<Option<Ends>> = t.members.iter().map(|m| ends(&at, m)).collect();
    let rise = |k: usize| geo[k].map_or(0.0, |(a, b, l)| (b[2] - a[2]).abs() / l);
    let flat = HORIZONTAL_DEG.to_radians().sin();
    let bracing = |k: usize| {
        if rise(k) <= flat {
            Role::Horizontal
        } else {
            Role::Diagonal
        }
    };
    let mut out: Vec<Option<(Role, RoleFrom)>> = t
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| match class_of(m) {
            Some("leg") => Some((Role::Leg, RoleFrom::Class)),
            Some("redundant") => Some((Role::Redundant, RoleFrom::Class)),
            Some("bracing") | Some("crossing") => Some((bracing(k), RoleFrom::Class)),
            _ => match (&m.made_by, &m.group) {
                (Some(g), Some(name)) if *name == format!("{g}-leg") => {
                    Some((Role::Leg, RoleFrom::Generator))
                }
                (Some(g), Some(name)) if name.starts_with(&format!("{g}-redundant-")) => {
                    Some((Role::Redundant, RoleFrom::Generator))
                }
                _ => None,
            },
        })
        .collect();
    // From the shape: the legs run steeply in line from a supported joint.
    let supported: BTreeSet<&str> = t
        .nodes
        .iter()
        .filter(|n| n.support.as_deref().is_some_and(is_foot))
        .map(|n| n.id.as_str())
        .collect();
    let mut by_joint: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, m) in t.members.iter().enumerate() {
        if out[k].is_none() && rise(k) >= LEG_STEEP {
            for j in &m.nodes {
                by_joint.entry(j.as_str()).or_default().push(k);
            }
        }
    }
    // The unit direction of member `k` away from its joint `j`.
    let away = |k: usize, j: &str| -> [f64; 3] {
        let (a, b, l) = geo[k].expect("a steep member has a length");
        let s = if t.members[k].nodes[0] == j {
            1.0
        } else {
            -1.0
        };
        [
            s * (b[0] - a[0]) / l,
            s * (b[1] - a[1]) / l,
            s * (b[2] - a[2]) / l,
        ]
    };
    let mut leg = vec![false; t.members.len()];
    let mut queue: Vec<usize> = Vec::new();
    for j in &supported {
        for &k in by_joint.get(j).map_or(&[][..], Vec::as_slice) {
            if !leg[k] {
                leg[k] = true;
                queue.push(k);
            }
        }
    }
    let in_line = -(LEG_IN_LINE_DEG.to_radians().cos());
    while let Some(k) = queue.pop() {
        for j in &t.members[k].nodes {
            let d = away(k, j);
            for &o in by_joint.get(j.as_str()).map_or(&[][..], Vec::as_slice) {
                if leg[o] {
                    continue;
                }
                let e = away(o, j);
                if d[0] * e[0] + d[1] * e[1] + d[2] * e[2] <= in_line {
                    leg[o] = true;
                    queue.push(o);
                }
            }
        }
    }
    for k in 0..t.members.len() {
        if out[k].is_none() {
            out[k] = Some((if leg[k] { Role::Leg } else { bracing(k) }, RoleFrom::Shape));
        }
    }
    out.into_iter().map(|x| x.expect("set above")).collect()
}

/// A member's place as a key the same for its mirror images about the
/// structure's x and y planes: its two ends in millimetres under the
/// identity, x → −x, y → −y and both, each pair in order, the smallest.
fn mirror_key(a: [f64; 3], b: [f64; 3]) -> [[i64; 3]; 2] {
    let mm = |p: [f64; 3], sx: f64, sy: f64| {
        [
            (p[0] * sx * 1e3).round() as i64,
            (p[1] * sy * 1e3).round() as i64,
            (p[2] * 1e3).round() as i64,
        ]
    };
    [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
        .into_iter()
        .map(|(sx, sy)| {
            let (p, q) = (mm(a, sx, sy), mm(b, sx, sy));
            if p <= q { [p, q] } else { [q, p] }
        })
        .min()
        .expect("four images")
}

/// The groups proposed for the members of `t` that have neither a group
/// nor a section (`roles`: [`roles`]' answer): per member id its proposed
/// group's name, `leg-1`, `diagonal-3`… numbered bottom up per role (names
/// in use skipped). One group: the same role and pieces running on in
/// line through a joint within [`ONE_PART_DEG`], or mirror images about
/// the structure's x and y planes (their ends within a millimetre).
pub fn proposed_groups(t: &StructureType, roles: &[(Role, RoleFrom)]) -> BTreeMap<String, String> {
    proposed_groups_with(t, roles, None).0
}

/// Where the legs proposed as groups are spliced by the longest piece
/// (O49 question 4, Decision (2026-12-06)).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Splices {
    /// The longest piece, m (none: no splice, a leg in line one part).
    pub longest: Option<f64>,
    /// Leg runs (pieces in line through joints) longer than it.
    pub runs: usize,
    /// The pieces they were split into.
    pub pieces: usize,
    /// Leg members longer than it on their own (a piece each: a splice
    /// within one needs a joint there).
    pub too_long: Vec<String>,
}

/// [`proposed_groups`], a leg run (leg pieces running on in line) ended
/// at a joint before it grows longer than `longest` (m; the shop's
/// longest piece) — from its lowest end up, each piece as long as it can
/// be, the next part of the run a group of its own (with its mirror
/// images): where the leg is spliced. None: as [`proposed_groups`].
pub fn proposed_groups_with(
    t: &StructureType,
    roles: &[(Role, RoleFrom)],
    longest: Option<f64>,
) -> (BTreeMap<String, String>, Splices) {
    let longest = longest.filter(|l| *l > 0.0 && l.is_finite());
    let mut splices = Splices {
        longest,
        ..Splices::default()
    };
    let at = places(t);
    let bare: Vec<usize> = (0..t.members.len())
        .filter(|&k| t.members[k].section.is_none() && t.members[k].group.is_none())
        .collect();
    let geo: HashMap<usize, ([f64; 3], [f64; 3], f64)> = bare
        .iter()
        .filter_map(|&k| ends(&at, &t.members[k]).map(|g| (k, g)))
        .collect();
    let mut parent: HashMap<usize, usize> = bare.iter().map(|&k| (k, k)).collect();
    fn root(p: &mut HashMap<usize, usize>, mut k: usize) -> usize {
        while p[&k] != k {
            let up = p[&p[&k]];
            p.insert(k, up);
            k = up;
        }
        k
    }
    let join = |p: &mut HashMap<usize, usize>, a: usize, b: usize| {
        let (ra, rb) = (root(p, a), root(p, b));
        if ra != rb {
            p.insert(ra.max(rb), ra.min(rb));
        }
    };
    // Pieces in line through a joint.
    let mut by_joint: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    // (Question 4) With a longest piece: the legs' pieces in line, joined
    // below run by run.
    let mut leg_line: HashMap<usize, Vec<usize>> = HashMap::new();
    for &k in &bare {
        if geo.contains_key(&k) {
            for j in &t.members[k].nodes {
                by_joint.entry(j.as_str()).or_default().push(k);
            }
        }
    }
    let straight = -(ONE_PART_DEG.to_radians().cos());
    for (j, ks) in &by_joint {
        let away = |k: usize| -> [f64; 3] {
            let (a, b, l) = geo[&k];
            let s = if t.members[k].nodes[0] == *j {
                1.0
            } else {
                -1.0
            };
            [
                s * (b[0] - a[0]) / l,
                s * (b[1] - a[1]) / l,
                s * (b[2] - a[2]) / l,
            ]
        };
        for (i, &a) in ks.iter().enumerate() {
            for &b in &ks[i + 1..] {
                let (d, e) = (away(a), away(b));
                if roles[a].0 == roles[b].0 && d[0] * e[0] + d[1] * e[1] + d[2] * e[2] <= straight {
                    if longest.is_some() && roles[a].0 == Role::Leg {
                        leg_line.entry(a).or_default().push(b);
                        leg_line.entry(b).or_default().push(a);
                    } else {
                        join(&mut parent, a, b);
                    }
                }
            }
        }
    }
    // (Question 4) The leg runs, each split by the longest piece.
    if let Some(longest) = longest {
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let low = |k: usize| geo[&k].0[2].min(geo[&k].1[2]);
        let legs: Vec<usize> = bare
            .iter()
            .copied()
            .filter(|k| geo.contains_key(k) && roles[*k].0 == Role::Leg)
            .collect();
        for &k in &legs {
            if geo[&k].2 > longest + 1e-9 {
                splices.too_long.push(t.members[k].id.clone());
            }
            if seen.contains(&k) || !leg_line.contains_key(&k) {
                continue;
            }
            // The run through k, from its lowest end up (by the lower
            // end's height: a run is steep, or a chord's pieces in
            // line — then by the walk's order from its lower end).
            let mut run = vec![k];
            seen.insert(k);
            let mut i = 0;
            while i < run.len() {
                for &n in leg_line.get(&run[i]).map_or(&[][..], Vec::as_slice) {
                    if seen.insert(n) {
                        run.push(n);
                    }
                }
                i += 1;
            }
            let ends: Vec<usize> = run
                .iter()
                .copied()
                .filter(|m| leg_line.get(m).map_or(0, Vec::len) <= 1)
                .collect();
            let simple = ends.len() == 2 && run.iter().all(|m| leg_line[m].len() <= 2);
            let order: Vec<usize> = if simple {
                let start = if low(ends[0]) <= low(ends[1]) {
                    ends[0]
                } else {
                    ends[1]
                };
                let mut out = vec![start];
                let mut prev = usize::MAX;
                while let Some(&next) = leg_line[out.last().expect("one")]
                    .iter()
                    .find(|&&n| n != prev && !out.contains(&n))
                {
                    prev = *out.last().expect("one");
                    out.push(next);
                }
                out
            } else {
                let mut out = run.clone();
                out.sort_by(|a, b| low(*a).total_cmp(&low(*b)).then(a.cmp(b)));
                out
            };
            let total: f64 = order.iter().map(|m| geo[m].2).sum();
            if total <= longest + 1e-9 {
                for w in order.windows(2) {
                    join(&mut parent, w[0], w[1]);
                }
                continue;
            }
            splices.runs += 1;
            let mut pieces = 1;
            let mut length = 0.0;
            let mut prev: Option<usize> = None;
            for &m in &order {
                let l = geo[&m].2;
                match prev {
                    Some(p) if length + l <= longest + 1e-9 => {
                        join(&mut parent, p, m);
                        length += l;
                    }
                    Some(_) => {
                        pieces += 1;
                        length = l;
                    }
                    None => length = l,
                }
                prev = Some(m);
            }
            splices.pieces += pieces;
        }
    }
    // Mirror images.
    let mut by_key: BTreeMap<(Role, [[i64; 3]; 2]), usize> = BTreeMap::new();
    for &k in &bare {
        let Some((a, b, _)) = geo.get(&k) else {
            continue;
        };
        match by_key.get(&(roles[k].0, mirror_key(*a, *b))) {
            Some(&first) => join(&mut parent, first, k),
            None => {
                by_key.insert((roles[k].0, mirror_key(*a, *b)), k);
            }
        }
    }
    let mut sets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &k in &bare {
        let r = root(&mut parent, k);
        sets.entry(r).or_default().push(k);
    }
    // Bottom up per role: by the lowest end, then the smallest mirror key.
    let mut list: Vec<(Role, i64, MirrorKey, Vec<usize>)> = sets
        .into_values()
        .map(|ks| {
            let keys: Vec<[[i64; 3]; 2]> = ks
                .iter()
                .filter_map(|k| geo.get(k).map(|(a, b, _)| mirror_key(*a, *b)))
                .collect();
            let low = keys.iter().map(|x| x[0][2].min(x[1][2])).min().unwrap_or(0);
            let key = keys.into_iter().min().unwrap_or([[0; 3]; 2]);
            (roles[ks[0]].0, low, key, ks)
        })
        .collect();
    list.sort();
    let used: BTreeSet<&str> = t
        .members
        .iter()
        .filter_map(|m| m.group.as_deref())
        .collect();
    let mut next = [1usize; 4];
    let mut out = BTreeMap::new();
    for (role, _, _, ks) in list {
        let name = loop {
            let n = format!("{}-{}", role.as_str(), next[role.place()]);
            next[role.place()] += 1;
            if !used.contains(n.as_str()) {
                break n;
            }
        };
        for k in ks {
            out.insert(t.members[k].id.clone(), name.clone());
        }
    }
    (out, splices)
}

/// The legs' splices in words ("; legs spliced by the longest piece 12 m:
/// 4 run(s) in 12 piece(s)…"; empty: no longest piece).
fn splice_words(s: &Splices) -> String {
    let Some(l) = s.longest else {
        return String::new();
    };
    let mut w = format!(
        "; legs spliced by the longest piece {l:.2} m: {} leg run(s) longer split into {} \
         piece(s) at joints, from the lowest end up",
        s.runs, s.pieces
    );
    if !s.too_long.is_empty() {
        w.push_str(&format!(
            "; {} leg member(s) longer than the longest piece on their own ({}): a piece each \
             — a splice within one needs a joint there",
            s.too_long.len(),
            s.too_long
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    w
}

/// (O49 question 19) The members whose groups start heavier where the
/// first choice does not solve, in two tries: first the members the
/// solver names (`named`) and those meeting at the joints its buckling
/// mode moves most (`around`) at once; where none of their groups can go
/// up, `around` alone. `named_only` (the rule before 2026-12-09): first
/// the named members alone, then `around`.
pub(crate) fn heavier_asked(
    named: &[String],
    around: &[String],
    named_only: bool,
) -> [Vec<String>; 2] {
    let first = if named_only {
        named.to_vec()
    } else {
        let mut both = named.to_vec();
        both.extend(around.iter().filter(|m| !named.contains(m)).cloned());
        both
    };
    [first, around.to_vec()]
}

/// (O49 question 25) Where a refusal's buckling mode (`held`: its joints
/// moving most, in order) moves most at a joint an earlier try's mode moved
/// most at (`before`, the groups there started heavier since) and that
/// joint is held in one line or one plane ([`sizing::Held::plane`]): that
/// joint, then the other joints moved most before that are held so; else
/// none (the tries go on).
pub(crate) fn returning(
    held: &[sizing::Held],
    before: &BTreeMap<String, sizing::Held>,
) -> Option<Vec<sizing::Held>> {
    let first = held.first()?;
    if first.plane.is_none() || !before.contains_key(&first.joint) {
        return None;
    }
    let mut out = vec![first.clone()];
    out.extend(
        before
            .values()
            .filter(|h| h.joint != first.joint && h.plane.is_some())
            .cloned(),
    );
    Some(out)
}

/// A member's buckling length for the first choice, m: its `lk`, else its
/// `k` × its length between its joints, else that length. (A piece cut at
/// an attachment point too: its run goes on through the joint of the cut.)
fn buckling_length(m: &ohl_structures::structures::TypeMember, length: f64) -> f64 {
    m.lk.as_deref()
        .and_then(|v| v.clone().try_into::<ohl_core::units::Length>().ok())
        .map(|l| l.si())
        .filter(|l| *l > 0.0)
        .unwrap_or(m.k.filter(|k| *k > 0.0).unwrap_or(1.0) * length)
}

/// Two restraints hold a bracing point in two directions when they lie
/// more than this apart, degrees (the core's in-line angle).
const TWO_WAYS_DEG: f64 = ohl_structures_fe::bracing::IN_LINE_DEG;

/// Per member of `t` two lengths, m: its own ([`buckling_length`]: its
/// `lk`, else `k` × its length) and its buckling length for the first
/// choice (the slenderness rule's and the Euler rule's: measured on real
/// towers, a start by the pieces' own lengths did not solve), along
/// its run — the members continuing it in line, [`ohl_structures_fe::bracing`]
/// — from the nearest point **held in two directions** square to the run
/// (two members not in one plane with it, or a support) on one side to the
/// nearest on the other, the run's ends counting as held; never below the
/// member's own ([`buckling_length`]: its `lk`, else `k` × its length). A
/// joint held in one plane only does not shorten it (conservative: the
/// least radius of gyration is taken with the longest of the lengths).
/// `model`: the structure with any section on every member (the geometry
/// alone is read).
pub(crate) fn buckling_lengths(
    t: &StructureType,
    model: &ohl_structures_fe::Model,
) -> Vec<[f64; 2]> {
    let at = places(t);
    let bracing = ohl_structures_fe::bracing::bracing(model);
    let place: HashMap<&str, usize> = model
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| (m.id.as_str(), k))
        .collect();
    let apart = TWO_WAYS_DEG.to_radians().cos();
    let held = |p: &ohl_structures_fe::bracing::Point| {
        p.support
            || p.restraints.iter().enumerate().any(|(i, a)| {
                p.restraints[i + 1..].iter().any(|b| {
                    let d = a.direction[0] * b.direction[0]
                        + a.direction[1] * b.direction[1]
                        + a.direction[2] * b.direction[2];
                    d.abs() < apart
                })
            })
    };
    t.members
        .iter()
        .map(|m| {
            let Some((_, _, l)) = ends(&at, m) else {
                return [0.0; 2];
            };
            let own = buckling_length(m, l);
            let run = place
                .get(m.id.as_str())
                .and_then(|&k| Some((k, bracing.run_of.get(k).copied().flatten()?)))
                .and_then(|(k, r)| {
                    let run = bracing.runs.get(r)?;
                    let i = run.members.iter().position(|x| *x == k)?;
                    Some((run, run.spans[i]))
                });
            let Some((run, (from, to))) = run else {
                return [own; 2];
            };
            let (lo, hi) = (from.min(to), from.max(to));
            let mut start = 0.0f64;
            let mut end = run.length;
            for p in run.points.iter().filter(|p| held(p)) {
                if p.at <= lo + 1e-6 {
                    start = start.max(p.at);
                }
                if p.at >= hi - 1e-6 {
                    end = end.min(p.at);
                }
            }
            [own, own.max(end - start)]
        })
        .collect()
}

/// The least radius of gyration of library section `id`, m.
fn least_radius(lib: &SectionLibrary, id: &str) -> f64 {
    lib.section(id).map_or(0.0, |s| {
        let p = s.properties();
        [p.gyration_y, p.gyration_z, p.gyration_u, p.gyration_v]
            .into_iter()
            .filter(|r| *r > 0.0)
            .fold(f64::INFINITY, f64::min)
    })
}

/// A set of members that get one first section.
#[derive(Debug, Clone, PartialEq)]
pub struct StartGroup {
    /// Its members' places in the structure's members.
    pub members: Vec<usize>,
    /// Its role (most of its members'; as many: the first in the order).
    pub role: Role,
    /// Its family.
    pub family: Family,
    /// The group proposed for it (none: its members have a group, or no
    /// group is proposed).
    pub proposed: Option<String>,
}

/// The first choice of one start group.
#[derive(Debug, Clone, PartialEq)]
pub struct First {
    /// The section (none: its family has no section).
    pub section: Option<String>,
    /// Why, in words.
    pub why: String,
    /// The largest slenderness of its members with it.
    pub slenderness: f64,
}

/// The largest forces of the structure's members for the first choice:
/// per member its largest tension and its largest compression over the
/// cases, N.
pub(crate) struct StartForces<'a> {
    pub(crate) tension: &'a [f64],
    pub(crate) compression: &'a [f64],
}

/// The first choice ([module docs](self), step 3) for start group `g`
/// (`lk`: per member of the structure its buckling length,
/// [`buckling_lengths`]): the lightest of `list` (its family, the lightest
/// first) with every member's slenderness at most its role's starting value and — `forces`
/// given — every member's largest tension at most `share` of A·f_y and its
/// largest compression at most `share` of the smaller of A·f_y and its
/// Euler load π² E I_min / L_k²; never one before place `floor` of the
/// list. None meets both: the heaviest of the family, said.
#[allow(clippy::too_many_arguments)]
pub(crate) fn first_choice(
    lk: &[[f64; 2]],
    lib: &SectionLibrary,
    roles: &[(Role, RoleFrom)],
    g: &StartGroup,
    list: &[Candidate],
    forces: Option<&StartForces>,
    s: &Settings,
    share: f64,
    floor: usize,
) -> First {
    // Per member: its buckling length, its role's starting slenderness,
    // its largest tension and compression.
    let members: Vec<(f64, f64, f64, f64, f64)> = g
        .members
        .iter()
        .filter(|&&k| lk.get(k).is_some_and(|l| l[0] > 0.0))
        .map(|&k| {
            let of = |v: &[f64]| v.get(k).copied().unwrap_or(0.0);
            (
                lk[k][1],
                s.start_slenderness[roles[k].0.place()],
                forces.map_or(0.0, |f| of(f.tension)),
                forces.map_or(0.0, |f| of(f.compression)),
                lk[k][1],
            )
        })
        .collect();
    let slenderness = |c: &Candidate| {
        let r = least_radius(lib, &c.id);
        members.iter().map(|m| m.0 / r).fold(0.0, f64::max)
    };
    let slender_ok = |c: &Candidate| {
        let r = least_radius(lib, &c.id);
        members.iter().all(|m| m.0 / r <= m.1)
    };
    let elasticity = |c: &Candidate| {
        lib.section(&c.id)
            .and_then(|x| lib.material_of(x))
            .map(|m| m.elasticity)
    };
    let force_ok = |c: &Candidate| {
        let r = least_radius(lib, &c.id);
        let yields = c.fy.map(|fy| c.area * fy);
        members.iter().all(|&(_, _, tension, compression, lk)| {
            let euler = elasticity(c)
                .map(|e| std::f64::consts::PI.powi(2) * e * c.area * r * r / (lk * lk));
            yields.is_none_or(|y| tension <= share * y && compression <= share * y)
                && euler.is_none_or(|n| compression <= share * n)
        })
    };
    let longest = members.iter().map(|m| m.0).fold(0.0, f64::max);
    let (tension, compression) = (
        members.iter().map(|m| m.2).fold(0.0, f64::max),
        members.iter().map(|m| m.3).fold(0.0, f64::max),
    );
    let forces_words = if forces.is_some() {
        format!(
            " and its largest forces (tension {:.1} kN, compression {:.1} kN) at most {:.0} % of \
             A·f_y and, in compression, of its Euler load",
            tension / 1e3,
            compression / 1e3,
            share * 100.0
        )
    } else {
        String::new()
    };
    let Some(last) = list.last() else {
        return First {
            section: None,
            why: format!("no section of {} in the library", g.family.words()),
            slenderness: 0.0,
        };
    };
    // Never lighter than the family's section at `floor` (a lighter start
    // the structure did not solve with).
    let from = floor.min(list.len() - 1);
    match list[from..].iter().find(|c| slender_ok(c) && force_ok(c)) {
        Some(c) => First {
            section: Some(c.id.clone()),
            why: format!(
                "the lightest of {} with L_k/r at most {:.0} ({:.0}: its longest member {:.2} m, \
                 r {:.1} mm){forces_words}",
                g.family.words(),
                s.start_slenderness[g.role.place()],
                slenderness(c),
                longest,
                least_radius(lib, &c.id) * 1e3,
            ),
            slenderness: slenderness(c),
        },
        None => First {
            section: Some(last.id.clone()),
            why: format!(
                "no section of {} reaches the starting values (L_k/r at most {:.0} for its \
                 longest member {:.2} m{forces_words}): the heaviest taken to start with",
                g.family.words(),
                s.start_slenderness[g.role.place()],
                longest,
            ),
            slenderness: slenderness(last),
        },
    }
}

/// One group of the proposal, beside the sizer's
/// [`sizing::GroupChange`] of the same name.
#[derive(Debug, Clone, PartialEq)]
pub struct Created {
    /// The group's name (the sizer's).
    pub name: String,
    /// Its role.
    pub role: Role,
    /// Where its members' roles come from (the least sure of them).
    pub role_from: RoleFrom,
    /// Its `group` is proposed here (not in the file).
    pub proposed: bool,
    /// Its members that have no section in the file.
    pub bare: Vec<String>,
    /// Its longest member's buckling length, m.
    pub longest: f64,
    /// The first choice (its section given by hand: that one).
    pub first: String,
    /// Why the first choice, in words.
    pub first_why: String,
    /// The proposal can be taken (ticked for Apply).
    pub takeable: bool,
    /// Why it cannot be taken, or what is kept, in words.
    pub said: Option<String>,
    /// The height extension whose own members these are (none: the
    /// body's): created with the structure standing on it.
    pub extension: Option<String>,
}

/// What Apply writes on a height extension's own members besides their
/// sections (by member id).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExtensionWrites {
    /// Per member without a class its class to write.
    pub classes: BTreeMap<String, &'static str>,
    /// Per member its proposed group.
    pub proposed: BTreeMap<String, String>,
}

/// The answer: the proposal of a level 3 structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Creation {
    /// The member sizer's answer from the first choice (its `from`: the
    /// first choice, its `to`: the final choice).
    pub sizing: Sizing,
    /// Per group of `sizing.groups`, in its order.
    pub groups: Vec<Created>,
    /// What applies to the whole creation (before the sizer's own notes).
    pub notes: Vec<String>,
    /// Per member without a class its class to write (by member id; the
    /// body's, or those of the extension the creation stood on).
    pub classes: BTreeMap<String, &'static str>,
    /// Per member its proposed group (by member id, as `classes`).
    pub proposed: BTreeMap<String, String>,
    /// Per height extension its own members' classes and proposed groups
    /// (as `classes` and `proposed`; empty: none created on one).
    pub on_extensions: BTreeMap<String, ExtensionWrites>,
    /// The first choice's effect in words (masses, groups ending at it,
    /// its time).
    pub start_effect: String,
    /// The groups' effect in words.
    pub groups_effect: String,
    /// The families taken per role, in words.
    pub families_effect: String,
    /// How long the first choice took (its solve in it).
    pub first_took: Duration,
    /// How long the whole creation took.
    pub took: Duration,
}

impl Creation {
    /// The groups that would be written by Apply with every takeable
    /// group ticked.
    pub fn takeable(&self) -> Vec<String> {
        self.groups
            .iter()
            .filter(|g| g.takeable)
            .map(|g| g.name.clone())
            .collect()
    }

    /// Members that stay without a section whatever is ticked.
    pub fn left_bare(&self) -> usize {
        self.groups
            .iter()
            .filter(|g| !g.takeable)
            .map(|g| g.bare.len())
            .sum()
    }
}

/// `design.class` of member table `t` set to `class` where it has none.
fn set_class(t: &mut toml_edit::Table, class: &str) {
    match t.get_mut("design") {
        Some(toml_edit::Item::Value(toml_edit::Value::InlineTable(d))) => {
            if !d.contains_key("class") {
                d.insert("class", class.into());
            }
        }
        Some(toml_edit::Item::Table(d)) => {
            if !d.contains_key("class") {
                d.insert("class", toml_edit::value(class));
            }
        }
        _ => {
            let mut d = toml_edit::InlineTable::new();
            d.insert("class", class.into());
            t.insert("design", toml_edit::value(d));
        }
    }
}

/// The file version a member's design data need.
const DESIGN_VERSION: i64 = 8;

/// `doc` with member `id` (an own member of extension `extension`, else
/// the body's) given `section`, its proposed group and its class (each
/// where given).
fn write_member(
    doc: &mut DocumentMut,
    id: &str,
    extension: Option<&str>,
    section: Option<&str>,
    group: Option<&str>,
    class: Option<&str>,
) -> bool {
    let Some(t) = sizing::member_table_on(doc, id, extension) else {
        return false;
    };
    if let Some(s) = section {
        t.insert("section", toml_edit::value(s));
    }
    if let Some(g) = group {
        t.insert("group", toml_edit::value(g));
    }
    if let Some(c) = class {
        set_class(t, c);
    }
    true
}

/// Creates the members of the outline of `input` ([module docs](self)): a
/// proposal, nothing written. Err: nothing to create, a structure the
/// sizer refuses, no supported joint, a family without sections, the
/// outline not solving with its first sections, a failing plugin, or
/// cancelled.
///
/// **Height extensions** (2026-12-18): an outline whose extensions change
/// its model (a piece of its own below the feet, legs made longer) is
/// created on each form of it — as written, then standing on each such
/// extension ([`only_extension`]): an extension's own members without a
/// section are created as the body's are (their roles, groups, first
/// choice and sizing, with the body's members in the same model), and the
/// body's groups created as written are sized on it again. Per group the
/// heaviest section of the forms is taken; then every form is run with the
/// sections taken, and a group with a member above the target goes one
/// section heavier until none is ([`MAX_RAISES`] rounds at most; said).
/// Before, an extension's own members were left to give by hand and the
/// body was sized as written only (said NOT ON THE SAFE SIDE).
///
/// Expected cost: one solve of every case for the first choice, then the
/// member sizer's ([`sizing::size`]): seconds for a small outline, minutes
/// for a tower of a few thousand members — once per form (as written and
/// each extension changing the model), then a full run of every form per
/// round of the check.
pub fn create(
    input: &Input,
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<Creation, String> {
    use ohl_structures::LibraryItem as _;
    let t = input.structure;
    let forms: Vec<&ohl_structures::Extension> = if t.model.is_some() {
        Vec::new()
    } else {
        t.extensions.iter().filter(|e| e.changes_model()).collect()
    };
    if forms.is_empty() {
        let mut c = create_on(input, None, budget, progress)?;
        let legs = leg_lengths_note(t);
        // (The sizer says it too: once.)
        c.sizing.notes.retain(|n| Some(n) != legs.as_ref());
        c.notes.extend(legs);
        return Ok(c);
    }
    let started = Instant::now();
    let s = input.settings;
    // 1. As written.
    let base = if t.members.iter().any(|m| m.section.is_none()) {
        Some(create_on(input, None, budget, &|w: &str| {
            progress(&format!("as written: {w}"))
        })?)
    } else {
        None
    };
    let text_a = match &base {
        Some(c) => apply(input.text, c, &c.takeable())?,
        None => sizing::structure_doc(input.text)?.to_string(),
    };
    // The groups created as written (and those asked) sized again on each
    // extension.
    let mut again = s.replace.clone();
    if let Some(c) = &base {
        for g in c.groups.iter().filter(|g| g.takeable && !g.bare.is_empty()) {
            if !again.contains(&g.name) {
                again.push(g.name.clone());
            }
        }
    }
    let set_e = Settings {
        replace: again.clone(),
        ..s.clone()
    };
    // 2. On each extension changing the model.
    let mut on: Vec<(String, Form)> = Vec::new();
    for e in &forms {
        if budget.token().is_some_and(|x| x.is_cancelled()) {
            return Err("cancelled".into());
        }
        let text_e = only_extension(&text_a, &e.name)?;
        let t_e =
            StructureType::parse(Path::new("structure.ohls"), &text_e).map_err(|x| x.message)?;
        let input_e = Input {
            structure: &t_e,
            text: &text_e,
            dir: input.dir,
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: input.cases,
            settings: &set_e,
        };
        let say = |w: &str| progress(&format!("on extension {}: {w}", e.name));
        let whole = sizing::on_extension(&t_e, Some(&e.name))?;
        let form = if whole.members.iter().any(|m| m.section.is_none()) {
            Form::Created(Box::new(create_on(&input_e, Some(&e.name), budget, &say)?))
        } else {
            Form::Sized(Box::new(size_on(&input_e, &e.name, &again, budget, &say)?))
        };
        on.push((e.name.clone(), form));
    }
    if base.is_none() && on.iter().all(|(_, f)| matches!(f, Form::Sized(_))) {
        return Err(
            "every member has a section already: nothing to create (Design › Choose the \
             members… sizes them)"
                .into(),
        );
    }
    merged(input, base, on, budget, progress, started)
}

/// The members of `t` without a section: the body's and its height
/// extensions' own (each extension's counted: [`create`] creates them).
pub fn bare_members(t: &StructureType) -> usize {
    t.members
        .iter()
        .chain(t.extensions.iter().flat_map(|e| e.members.iter()))
        .filter(|m| m.section.is_none())
        .count()
}

/// The most rounds of the check after the forms are merged in which a
/// group with a member above the target goes one section heavier
/// ([`create`]): the program's bound on the work, not a standard's (each
/// round a full run of every form).
pub const MAX_RAISES: usize = 6;

/// The structure file `text` with extension `name` its only one (the
/// others left out: the structure standing on `name` holds no other; an
/// id is one member on the body and on each extension).
pub fn only_extension(text: &str, name: &str) -> Result<String, String> {
    let mut doc = sizing::structure_doc(text)?;
    if let Some(a) = doc
        .get_mut("extension")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
    {
        a.retain(|x| x.get("name").and_then(|v| v.as_str()) == Some(name));
    }
    Ok(doc.to_string())
}

/// The note on a set of leg extensions (`[[leg_extension]]`): the legs a
/// placed structure chooses one by one are not sized on (none: no set).
pub(crate) fn leg_lengths_note(t: &StructureType) -> Option<String> {
    (!t.leg_extensions.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: not sized with the legs chosen one by one ([[leg_extension]], \
             {} length(s) any leg may take) — a longer leg changes the forces at its foot and in \
             the members meeting there, so one can be overloaded on a placed structure; run \
             Results on the structure as the line places it (its legs) after Apply, and give a \
             member above the target a heavier section, to make it safe",
            t.leg_extensions.len()
        )
    })
}

/// What one form of the structure gave: members created on it, or (no
/// member without a section on it) the groups sized on it.
enum Form {
    Created(Box<Creation>),
    Sized(Box<Sizing>),
}

impl Form {
    fn groups(&self) -> &[sizing::GroupChange] {
        match self {
            Form::Created(c) => &c.sizing.groups,
            Form::Sized(s) => &s.groups,
        }
    }

    fn sizing(&self) -> &Sizing {
        match self {
            Form::Created(c) => &c.sizing,
            Form::Sized(s) => s,
        }
    }
}

/// The member sizer on the structure of `input` standing on extension
/// `extension`, every member with a section: the groups named in `again`
/// sized, the others kept.
fn size_on(
    input: &Input,
    extension: &str,
    again: &[String],
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<Sizing, String> {
    fn sizing_input<'a>(
        input: &'a Input,
        extension: &'a str,
        settings: &'a sizing::Settings,
    ) -> SizingInput<'a> {
        SizingInput {
            structure: input.structure,
            text: input.text,
            dir: input.dir,
            bolts: None,
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: input.cases,
            extension: Some(extension),
            settings,
        }
    }
    let mut set = input.settings.sizing.clone();
    let f = sizing::forces(&sizing_input(input, extension, &set), input.text, budget)
        .map_err(|e| e.words)?;
    let whole = sizing::on_extension(input.structure, Some(extension))?;
    for g in sizing::sizing_groups(&whole, &f.model, &set.split) {
        if !again.contains(&g.name) && !set.keep.contains(&g.name) {
            set.keep.push(g.name);
        }
    }
    sizing::size_from(
        &sizing_input(input, extension, &set),
        budget,
        progress,
        Some(f),
        TAKE_BACK,
    )
}

/// A form in words: "as written", "on extension +3".
fn form_words(form: Option<&str>) -> String {
    match form {
        None => "as written".into(),
        Some(e) => format!("on extension {e}"),
    }
}

/// The group's choice can be taken: it passes (or is kept as it is).
fn group_passes(x: &sizing::GroupChange) -> bool {
    !x.over_target && (x.not_sized || matches!(x.basis, Basis::Passes | Basis::FitNotMet))
}

/// The lengths of the members of `t` (as one structure, on its
/// extension), m.
fn member_lengths(t: &StructureType) -> HashMap<String, f64> {
    let at = places(t);
    t.members
        .iter()
        .filter_map(|m| ends(&at, m).map(|(_, _, l)| (m.id.clone(), l)))
        .collect()
}

/// The proposal of [`create`] from the creations on each form: the body's
/// groups (as written; none created there: those sized on the
/// extensions), each extension's own members as groups of their own
/// (`· extension <name>`), per group the heaviest section of the forms,
/// then every form run and a group with a member above the target one
/// section heavier, at most [`MAX_RAISES`] times.
fn merged(
    input: &Input,
    base: Option<Creation>,
    on: Vec<(String, Form)>,
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
    started: Instant,
) -> Result<Creation, String> {
    use ohl_structures::LibraryItem as _;
    let (t, s, lib) = (input.structure, input.settings, input.sections);
    let mpm = |id: &str| {
        lib.section(id)
            .and_then(|x| sizing::mass_per_metre(lib, x))
            .unwrap_or(0.0)
    };
    let own: BTreeMap<&str, BTreeSet<&str>> = t
        .extensions
        .iter()
        .map(|e| {
            (
                e.name.as_str(),
                e.members.iter().map(|m| m.id.as_str()).collect(),
            )
        })
        .collect();
    // Per group (by the sizer's name) the heaviest passing section of the
    // forms, and the form needing it; the forms where none passes.
    let mut forms: Vec<(Option<&str>, &[sizing::GroupChange])> = Vec::new();
    if let Some(c) = &base {
        forms.push((None, &c.sizing.groups));
    }
    for (e, f) in &on {
        forms.push((Some(e.as_str()), f.groups()));
    }
    let mut best: BTreeMap<String, (String, String)> = BTreeMap::new();
    // Per group none of whose sections passes on a form: where and why, and
    // the heaviest section tried (its members stand in the check with it).
    let mut refused: BTreeMap<String, (Vec<String>, String)> = BTreeMap::new();
    for (form, groups) in &forms {
        for x in groups.iter().filter(|x| !x.not_sized) {
            let name = &x.group.name;
            if !group_passes(x) {
                let (at, tried) = refused.entry(name.clone()).or_default();
                at.push(format!(
                    "{} ({})",
                    form_words(*form),
                    if x.why.is_empty() {
                        "above the target in the run"
                    } else {
                        &x.why
                    }
                ));
                if tried.is_empty() || mpm(&x.to) > mpm(tried) + 1e-12 {
                    *tried = x.to.clone();
                }
                continue;
            }
            if best
                .get(name)
                .is_none_or(|(sec, _)| mpm(&x.to) > mpm(sec) + 1e-12)
            {
                best.insert(name.clone(), (x.to.clone(), form_words(*form)));
            }
        }
    }
    // The entries: per group its proposal, the key it is merged by.
    let mut entries: Vec<(String, sizing::GroupChange, Created)> = Vec::new();
    let lengths_on = |e: Option<&str>| -> Result<HashMap<String, f64>, String> {
        Ok(member_lengths(&sizing::on_extension(t, e)?))
    };
    match &base {
        Some(c) => {
            for (x, g) in c.sizing.groups.iter().zip(&c.groups) {
                entries.push((x.group.name.clone(), x.clone(), g.clone()));
            }
        }
        None => {
            // The body's groups sized on the extensions (asked): once
            // each, their body members.
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for (e, f) in &on {
                let mine = own.get(e.as_str()).cloned().unwrap_or_default();
                let lengths = lengths_on(Some(e))?;
                for x in f.groups().iter().filter(|x| !x.not_sized) {
                    let body: Vec<String> = x
                        .group
                        .members
                        .iter()
                        .filter(|m| !mine.contains(m.as_str()))
                        .cloned()
                        .collect();
                    if body.is_empty() || !seen.insert(x.group.name.clone()) {
                        continue;
                    }
                    let mut x = x.clone();
                    x.group.members = body;
                    x.length = x.group.members.iter().filter_map(|m| lengths.get(m)).sum();
                    x.mass = [mpm(&x.from) * x.length, mpm(&x.to) * x.length];
                    let g = Created {
                        name: x.group.name.clone(),
                        role: Role::Diagonal,
                        role_from: RoleFrom::Class,
                        proposed: false,
                        bare: Vec::new(),
                        longest: 0.0,
                        first: x.from.clone(),
                        first_why: "given by hand".into(),
                        takeable: x.changed(),
                        said: None,
                        extension: None,
                    };
                    entries.push((x.group.name.clone(), x, g));
                }
            }
        }
    }
    // The groups created as written (an extension's members of one of
    // them start at its section).
    let created_as_written: BTreeSet<String> = base
        .as_ref()
        .map(|b| {
            b.groups
                .iter()
                .filter(|g| g.takeable && !g.bare.is_empty())
                .map(|g| g.name.clone())
                .collect()
        })
        .unwrap_or_default();
    let mut on_extensions: BTreeMap<String, ExtensionWrites> = BTreeMap::new();
    for (e, f) in &on {
        let Form::Created(c) = f else {
            continue;
        };
        let mine = own.get(e.as_str()).cloned().unwrap_or_default();
        let lengths = lengths_on(Some(e))?;
        for (x, g) in c.sizing.groups.iter().zip(&c.groups) {
            let members: Vec<String> = x
                .group
                .members
                .iter()
                .filter(|m| mine.contains(m.as_str()))
                .cloned()
                .collect();
            let bare: Vec<String> = g
                .bare
                .iter()
                .filter(|m| mine.contains(m.as_str()))
                .cloned()
                .collect();
            if members.is_empty() || (bare.is_empty() && x.not_sized) {
                continue;
            }
            let key = x.group.name.clone();
            let name = format!("{key} · extension {e}");
            let mut x = x.clone();
            x.group.name = name.clone();
            x.group.members = members;
            x.length = x.group.members.iter().filter_map(|m| lengths.get(m)).sum();
            x.mass = [mpm(&x.from) * x.length, mpm(&x.to) * x.length];
            // Its members carry no bolts of their own (outline members).
            x.bolts.clear();
            let mut g = g.clone();
            g.name = name;
            g.extension = Some(e.clone());
            if created_as_written.contains(&key) {
                g.first_why = format!(
                    "the section of group {key} as created as written ({}): one group with the \
                     body's members",
                    x.from
                );
                g.said = Some(format!(
                    "its {} member(s) without a section are of group {key} with the body's: one \
                     section for the group, sized with the structure standing on extension {e}",
                    bare.len()
                ));
            }
            g.bare = bare;
            entries.push((key, x, g));
        }
        on_extensions.insert(
            e.clone(),
            ExtensionWrites {
                classes: c
                    .classes
                    .iter()
                    .filter(|(id, _)| mine.contains(id.as_str()))
                    .map(|(id, k)| (id.clone(), *k))
                    .collect(),
                proposed: c
                    .proposed
                    .iter()
                    .filter(|(id, _)| mine.contains(id.as_str()))
                    .map(|(id, p)| (id.clone(), p.clone()))
                    .collect(),
            },
        );
    }
    // Each entry at the heaviest section of the forms; refused where a
    // form has none passing.
    let mut heavier_than_own = 0;
    for (key, x, g) in &mut entries {
        if let Some((where_, tried)) = refused.get(key.as_str()) {
            if !g.bare.is_empty() {
                g.takeable = false;
                if *tried != x.to {
                    x.to = tried.clone();
                    x.bolts.clear();
                    x.mass[1] = mpm(&x.to) * x.length;
                }
                g.said = Some(if x.not_sized {
                    given_fails(&x.from, &x.governs, g.bare.len())
                } else {
                    format!(
                        "no section of the library passes for it {}: its {} member(s) stay \
                         outline members — the structure stays level 2 there",
                        where_.join(", "),
                        g.bare.len()
                    )
                });
            }
            continue;
        }
        if let Some((sec, form)) = best.get(key.as_str())
            && *sec != x.to
        {
            heavier_than_own += 1;
            x.why = format!(
                "{}; {sec} taken: the heaviest of the forms the group is sized on (needed {form})",
                x.why
            );
            x.to = sec.clone();
            x.bolts.clear();
            x.mass[1] = mpm(&x.to) * x.length;
        }
    }
    // The members left without a section (their groups refused): named,
    // with the reason.
    let left: Vec<&(String, sizing::GroupChange, Created)> = entries
        .iter()
        .filter(|(_, _, g)| !g.takeable && !g.bare.is_empty())
        .collect();
    let left_note = (!left.is_empty()).then(|| {
        format!(
            "{} group(s) ({} member(s)) with no passing section on every form: not created — they \
             stay outline members and the structure stays level 2 until they have a section \
             (another family, a larger library, or another arrangement): {}. In the check of \
             every form their members have the heaviest section tried, which does not pass \
             (without one the structure cannot be solved): the other groups' usages hold with \
             members at least that stiff there, not for the structure as Apply leaves it — create \
             the members again when these have a section",
            left.len(),
            left.iter().map(|(_, _, g)| g.bare.len()).sum::<usize>(),
            left.iter()
                .map(|(_, x, g)| format!("{} ({} tried)", g.name, x.to))
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    // The check: every form run with the sections taken (the members left
    // without one with the heaviest tried: a member without a section
    // cannot be solved); a group with a member above the target one
    // section heavier, at most MAX_RAISES times.
    let skeleton: Creation = match &base {
        Some(c) => c.clone(),
        None => match on.iter().find_map(|(_, f)| match f {
            Form::Created(c) => Some(c),
            Form::Sized(_) => None,
        }) {
            Some(c) => Creation::clone(c),
            None => return Err("nothing created".into()),
        },
    };
    let names: Vec<Option<&str>> = std::iter::once(None)
        .chain(on.iter().map(|(e, _)| Some(e.as_str())))
        .collect();
    let target = s.sizing.target;
    let mut raised: BTreeMap<String, usize> = BTreeMap::new();
    let mut stuck: BTreeMap<String, String> = BTreeMap::new();
    let mut rounds = 0;
    let (per_entry, over) = loop {
        progress(&format!(
            "the sections taken: every form run (as written and on {} extension(s))",
            on.len()
        ));
        let mut c = skeleton.clone();
        c.sizing.groups = entries.iter().map(|x| x.1.clone()).collect();
        c.groups = entries.iter().map(|x| x.2.clone()).collect();
        c.on_extensions = on_extensions.clone();
        for g in c.groups.iter_mut().filter(|g| !g.bare.is_empty()) {
            g.takeable = true;
        }
        let text_v = apply(input.text, &c, &c.takeable())?;
        let t_v =
            StructureType::parse(Path::new("structure.ohls"), &text_v).map_err(|x| x.message)?;
        // The wind, ice and snow on the members of these sections.
        let table_v =
            crate::loads_on::table_on(input.table, input.recipes, &t_v, &text_v, input.dir, lib);
        // Per entry its largest usage, the case and what governs; the
        // members above the target.
        let mut per_entry: Vec<Option<(f64, String, String)>> = vec![None; entries.len()];
        let mut over: Vec<sizing::OverTarget> = Vec::new();
        let mut over_keys: BTreeSet<String> = BTreeSet::new();
        for form in &names {
            if budget.token().is_some_and(|x| x.is_cancelled()) {
                return Err("cancelled".into());
            }
            let run = crate::analyse_structure(
                &crate::RunInput {
                    structure: &t_v,
                    text: &text_v,
                    dir: input.dir,
                    sections: lib,
                    table: &table_v,
                    recipes: input.recipes,
                    cases: input.cases,
                    extension: *form,
                    bolts: None,
                    feet: None,
                    legs: None,
                },
                &sizing::case_budget(budget),
            )?;
            let u = sizing::usages(&run).map_err(|w| {
                format!(
                    "with the sections taken from every form, the structure {} does not solve: \
                     {w}",
                    form_words(*form)
                )
            })?;
            let mine = form.and_then(|e| own.get(e));
            for (id, (usage, case, governs)) in &u {
                let is_own = mine.is_some_and(|m| m.contains(id.as_str()));
                let k = entries.iter().position(|(_, x, g)| {
                    (if is_own {
                        g.extension.as_deref() == *form
                    } else {
                        g.extension.is_none()
                    }) && x.group.members.contains(id)
                });
                let Some(usage) = usage else {
                    continue;
                };
                let case = format!("{case}, {}", form_words(*form));
                if let Some(k) = k
                    && per_entry[k].as_ref().is_none_or(|p| *usage > p.0)
                {
                    per_entry[k] = Some((*usage, case.clone(), format!("{id}: {governs}")));
                }
                if *usage > target * (1.0 + 1e-12) {
                    over.push(sizing::OverTarget {
                        member: id.clone(),
                        usage: *usage,
                        case,
                        governs: governs.clone(),
                    });
                    if let Some(k) = k
                        && entries[k].2.takeable
                    {
                        over_keys.insert(entries[k].0.clone());
                    }
                }
            }
        }
        over_keys.retain(|k| !stuck.contains_key(k));
        if over_keys.is_empty() || rounds >= MAX_RAISES {
            break (per_entry, over);
        }
        rounds += 1;
        for key in &over_keys {
            let Some((now, _)) = best.get(key).cloned().or_else(|| {
                entries
                    .iter()
                    .find(|(k, _, _)| k == key)
                    .map(|(_, x, _)| (x.to.clone(), String::new()))
            }) else {
                continue;
            };
            let next = sizing::candidates(lib, &now)
                .and_then(|l| l.into_iter().find(|c| c.mass > mpm(&now) + 1e-12));
            let Some(next) = next else {
                stuck.insert(
                    key.clone(),
                    format!("no heavier section of its family than {now}"),
                );
                continue;
            };
            *raised.entry(key.clone()).or_default() += 1;
            best.insert(key.clone(), (next.id.clone(), "the check".into()));
            for (k, x, _) in entries.iter_mut().filter(|(k, _, _)| k == key) {
                let _ = k;
                x.to = next.id.clone();
                x.bolts.clear();
                x.mass[1] = mpm(&x.to) * x.length;
            }
        }
    };
    for (k, (key, x, _)) in entries.iter_mut().enumerate() {
        if let Some(n) = raised.get(key.as_str()) {
            x.why = format!(
                "{}; {n} section(s) heavier after the forms were merged: a member above the target \
                 in a form's run with the sections taken",
                x.why
            );
        }
        if let Some((u, case, governs)) = &per_entry[k] {
            x.usage[1] = Some(*u);
            x.case[1] = case.clone();
            x.governs = governs.clone();
            x.over_target = *u > target * (1.0 + 1e-12);
        }
    }
    // The proposal: the skeleton's, with the entries and the notes of
    // every form.
    let mut c = skeleton;
    c.sizing.groups = entries.iter().map(|x| x.1.clone()).collect();
    c.groups = entries.iter().map(|x| x.2.clone()).collect();
    c.on_extensions = on_extensions;
    c.classes = base.as_ref().map(|b| b.classes.clone()).unwrap_or_default();
    c.proposed = base
        .as_ref()
        .map(|b| b.proposed.clone())
        .unwrap_or_default();
    let sized: Vec<&sizing::GroupChange> =
        c.sizing.groups.iter().filter(|x| !x.not_sized).collect();
    c.sizing.mass = [
        sized.iter().map(|x| x.mass[0]).sum(),
        sized.iter().map(|x| x.mass[1]).sum(),
    ];
    c.sizing.usage[1] = per_entry
        .iter()
        .flatten()
        .map(|p| p.0)
        .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
    c.sizing.over_target = over;
    let legs = leg_lengths_note(t);
    let not_on =
        |n: &&String| !n.starts_with(sizing::NOT_ON_EXTENSIONS) && Some(*n) != legs.as_ref();
    let mut sizing_notes: Vec<String> = c.sizing.notes.iter().filter(not_on).cloned().collect();
    let mut notes: Vec<String> = c.notes.clone();
    notes.extend(left_note);
    for (e, f) in &on {
        let (n_own, n_bare) = match f {
            Form::Created(x) => (
                x.groups
                    .iter()
                    .map(|g| {
                        g.bare
                            .iter()
                            .filter(|m| own.get(e.as_str()).is_some_and(|o| o.contains(m.as_str())))
                            .count()
                    })
                    .sum::<usize>(),
                x.groups.iter().map(|g| g.bare.len()).sum::<usize>(),
            ),
            Form::Sized(_) => (0, 0),
        };
        notes.push(format!(
            "on extension {e}: {n_own} of its own member(s) without a section created with the \
             structure standing on it ({} member(s) without a section there in all), the body's \
             created groups sized on it too; {:.1} s",
            n_bare,
            f.sizing().took.as_secs_f64()
        ));
        if let Form::Created(x) = f {
            for n in &x.notes {
                if !notes.contains(n) && !c.notes.contains(n) {
                    notes.push(format!("on extension {e}: {n}"));
                }
            }
        }
        for n in f.sizing().notes.iter().filter(not_on) {
            if !sizing_notes.contains(n) {
                sizing_notes.push(format!("on extension {e}: {n}"));
            }
        }
    }
    c.sizing.notes = sizing_notes;
    notes.push(format!(
        "created on every form changing the structure's model — as written and on extension(s) \
         {}: per group the heaviest section of the forms it is sized on ({heavier_than_own} \
         group(s) heavier than their own form's choice), then each form run with the sections \
         taken{}",
        on.iter()
            .map(|x| x.0.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        if raised.is_empty() {
            String::new()
        } else {
            format!(
                "; {} group(s) one section heavier at a time where a member was above the \
                 target ({rounds} round(s) of at most {MAX_RAISES})",
                raised.len()
            )
        }
    ));
    for (key, why) in &stuck {
        notes.push(format!(
            "group {key}: a member above the target in a form's run and {why} — it stays above \
             the target (see ABOVE THE TARGET); give it another family or rearrange the bracing"
        ));
    }
    if rounds >= MAX_RAISES && !c.sizing.over_target.is_empty() {
        notes.push(format!(
            "the check stopped after {MAX_RAISES} round(s) with members above the target (see \
             ABOVE THE TARGET): size them again (Choose the members) on the form named"
        ));
    }
    let plain: Vec<&str> = t
        .extensions
        .iter()
        .filter(|e| !e.changes_model())
        .map(|e| e.name.as_str())
        .collect();
    if !plain.is_empty() {
        notes.push(format!(
            "extension(s) {}: no piece and no legs — the structure as written, standing higher \
             (no force changes)",
            plain.join(", ")
        ));
    }
    notes.extend(legs);
    c.notes = notes;
    c.took = started.elapsed();
    // The first choice's effect over the groups created on every form.
    let made: Vec<&sizing::GroupChange> = c
        .sizing
        .groups
        .iter()
        .zip(&c.groups)
        .filter(|(_, g)| !g.bare.is_empty())
        .map(|(x, _)| x)
        .collect();
    let (mut same, mut lighter, mut heavier) = (0, 0, 0);
    for x in &made {
        if x.from == x.to {
            same += 1;
        } else if x.mass[1] < x.mass[0] {
            lighter += 1;
        } else {
            heavier += 1;
        }
    }
    c.start_effect = format!(
        "first choice {:.0} kg, final choice {:.0} kg (every form); of {} group(s) created \
         {same} end at their first choice, {lighter} lighter, {heavier} heavier; the first \
         choice as written took {:.1} s of {:.1} s",
        made.iter().map(|x| x.mass[0]).sum::<f64>(),
        made.iter().map(|x| x.mass[1]).sum::<f64>(),
        made.len(),
        c.first_took.as_secs_f64(),
        c.took.as_secs_f64()
    );
    Ok(c)
}

/// [`create`] on one form of the structure: as written (`extension`
/// none), or standing on extension `extension` (its piece's members with
/// the body's: their roles, groups, first choice and sizing as the body's;
/// `input` holds that extension alone, [`only_extension`]).
fn create_on(
    input: &Input,
    extension: Option<&str>,
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<Creation, String> {
    use ohl_structures::LibraryItem as _;
    let started = Instant::now();
    let whole = sizing::on_extension(input.structure, extension)?;
    let (t, s) = (&whole, input.settings);
    if let Some(file) = &t.model {
        return Err(format!(
            "this structure's members are analysed from its own finite-element model file \
             ({file}): its sections are in that file — create the members of a structure whose \
             members are in its own file"
        ));
    }
    let bare: Vec<usize> = (0..t.members.len())
        .filter(|&k| t.members[k].section.is_none())
        .collect();
    if bare.is_empty() {
        return Err(
            "every member has a section already: nothing to create (Design › Choose the \
             members… sizes them)"
                .into(),
        );
    }
    if !t.nodes.iter().any(|n| n.support.is_some()) {
        return Err(
            "no supported joint: the outline cannot be solved — set the supports first (Design › \
             Support the feet, or a joint's support); they are yours to give, never guessed"
                .into(),
        );
    }
    if !(s.start_stress > 0.0 && s.start_stress <= 1.0)
        || s.start_slenderness.iter().any(|x| x.is_nan() || *x <= 0.0)
    {
        return Err(
            "the starting values must be above 0 (the share of A·f_y at most 100 %)".into(),
        );
    }
    let not_chosen: Vec<&str> = bare
        .iter()
        .map(|&k| &t.members[k])
        .filter(|m| m.kind.as_deref() == Some("cable") || m.check == Some(false))
        .map(|m| m.id.as_str())
        .collect();
    if !not_chosen.is_empty() {
        return Err(format!(
            "{} member(s) without a section are cables or not design-checked ({}): the sizer \
             does not choose those — give them a section by hand first",
            not_chosen.len(),
            not_chosen
                .iter()
                .take(8)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    progress("the roles and the groups");
    let roles = roles(t);
    // The detailing practice's values for the sizer (O49 question 11): the
    // longest piece and the steel per class, where the settings give none
    // (the command line and the window win).
    let practice =
        crate::joint_fit::practice_for(t.layout_practice.as_ref(), input.text, input.dir)
            .0
            .map(|p| p.practice);
    let (longest, longest_from_practice) = match (s.longest_piece, &practice) {
        (Some(l), _) => (Some(l), false),
        (None, Some(p)) => (p.longest_piece, p.longest_piece.is_some()),
        (None, None) => (None, false),
    };
    let (proposed, splices) = if s.propose_groups {
        proposed_groups_with(t, &roles, longest)
    } else {
        (BTreeMap::new(), Splices::default())
    };
    let default = default_family(input.sections);
    let practice_steel = |r: Role| -> Option<&str> {
        s.families[r.place()]
            .is_none()
            .then(|| practice.as_ref().and_then(|p| p.steel_of(r.class())))
            .flatten()
    };
    let family_of = |r: Role| -> Result<Family, String> {
        s.families[r.place()]
            .clone()
            .or_else(|| {
                practice_steel(r).map(|m| Family {
                    shape: default
                        .as_ref()
                        .map_or(DEFAULT_SHAPE, |d| d.shape.as_str())
                        .to_owned(),
                    material: Some(m.to_owned()),
                })
            })
            .or_else(|| default.clone())
            .ok_or_else(|| {
                "the section library has no section with a known mass (a material with a \
                 density): nothing to choose from"
                    .to_owned()
            })
    };
    // The start groups: the bare members of one group (its own, else the
    // proposed one), else each alone. Bare members of a group with
    // sections given by hand take that section (the most used one).
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut alone: Vec<usize> = Vec::new();
    let mut own_section: BTreeMap<usize, String> = BTreeMap::new();
    for &k in &bare {
        let m = &t.members[k];
        match (&m.group, proposed.get(&m.id)) {
            (Some(g), _) => {
                let mut given: BTreeMap<&str, usize> = BTreeMap::new();
                for o in t.members.iter().filter(|o| o.group.as_ref() == Some(g)) {
                    if let Some(sec) = o.section.as_deref() {
                        *given.entry(sec).or_default() += 1;
                    }
                }
                match given.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) {
                    Some((sec, _)) => {
                        own_section.insert(k, (*sec).to_owned());
                    }
                    None => by_name.entry(format!("g:{g}")).or_default().push(k),
                }
            }
            (None, Some(p)) => by_name.entry(format!("p:{p}")).or_default().push(k),
            (None, None) => alone.push(k),
        }
    }
    let mut starts: Vec<StartGroup> = Vec::new();
    let group_role = |ks: &[usize]| -> Role {
        let mut n = [0usize; 4];
        for &k in ks {
            n[roles[k].0.place()] += 1;
        }
        Role::ALL
            .into_iter()
            .max_by(|a, b| n[a.place()].cmp(&n[b.place()]).then(b.cmp(a)))
            .expect("four roles")
    };
    for (name, ks) in by_name {
        let role = group_role(&ks);
        starts.push(StartGroup {
            role,
            family: family_of(role)?,
            proposed: name.strip_prefix("p:").map(str::to_owned),
            members: ks,
        });
    }
    for k in alone {
        let role = roles[k].0;
        starts.push(StartGroup {
            role,
            family: family_of(role)?,
            proposed: None,
            members: vec![k],
        });
    }
    let lists: Vec<Vec<Candidate>> = starts
        .iter()
        .map(|g| {
            sizing::family_candidates(
                input.sections,
                &(g.family.shape.clone(), g.family.material.clone()),
            )
        })
        .collect();
    if let Some((g, _)) = starts.iter().zip(&lists).find(|(_, l)| l.is_empty()) {
        return Err(format!(
            "no section of {} with a known mass in the section library (the family of the {} \
             members): choose another family for them",
            g.family.words(),
            g.role.as_str()
        ));
    }
    // The file with a first choice written: every bare member its section,
    // its proposed group and, where it has none, its class.
    let classes: BTreeMap<String, &'static str> = t
        .members
        .iter()
        .enumerate()
        .filter(|(_, m)| class_of(m).is_none())
        .map(|(k, m)| (m.id.clone(), roles[k].0.class()))
        .collect();
    let doc = sizing::structure_doc(input.text)?;
    let with_first = |firsts: &[First], first_order: bool| -> String {
        let mut doc = doc.clone();
        ohl_structure_edit::edits::raise_version(&mut doc, DESIGN_VERSION);
        if first_order {
            if doc.get("analysis").is_none() {
                doc.insert("analysis", toml_edit::Item::Table(toml_edit::Table::new()));
            }
            doc["analysis"]["nonlinear"] = toml_edit::value(false);
        }
        for (g, f) in starts.iter().zip(firsts) {
            for &k in &g.members {
                let id = &t.members[k].id;
                write_member(
                    &mut doc,
                    id,
                    extension,
                    f.section.as_deref(),
                    g.proposed.as_deref(),
                    classes.get(id).copied(),
                );
            }
        }
        for (k, sec) in &own_section {
            let id = &t.members[*k].id;
            write_member(
                &mut doc,
                id,
                extension,
                Some(sec),
                None,
                classes.get(id).copied(),
            );
        }
        doc.to_string()
    };
    // The buckling lengths, from the bracing: read on a model of the
    // outline with each group's lightest section (the geometry alone).
    progress("the first choice: the buckling lengths from the bracing");
    let lk: Vec<[f64; 2]> = {
        let lightest: Vec<First> = lists
            .iter()
            .map(|l| First {
                section: l.first().map(|c| c.id.clone()),
                why: String::new(),
                slenderness: 0.0,
            })
            .collect();
        let text0 = with_first(&lightest, true);
        let t0 =
            StructureType::parse(Path::new("structure.ohls"), &text0).map_err(|e| e.message)?;
        let model = crate::model_on_extension(&t0, &text0, input.dir, input.sections, extension)?;
        buckling_lengths(t, &model)
    };
    progress("the first choice: by slenderness");
    let by_slenderness: Vec<First> = starts
        .iter()
        .zip(&lists)
        .map(|(g, l)| {
            first_choice(
                &lk,
                input.sections,
                &roles,
                g,
                l,
                None,
                s,
                s.start_stress,
                0,
            )
        })
        .collect();
    // The forces for the first choice: a first-order solve of the outline
    // with the slenderness choice (no buckling of a member chosen without
    // its force can stop it).
    let text1 = with_first(&by_slenderness, true);
    let t1 = StructureType::parse(Path::new("structure.ohls"), &text1).map_err(|e| e.message)?;
    progress("the first choice: forces of the outline with it (first order)");
    let f1 = sizing::forces(
        &SizingInput {
            structure: &t1,
            text: &text1,
            dir: input.dir,
            bolts: None,
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: input.cases,
            extension,
            settings: &s.sizing,
        },
        &text1,
        budget,
    )
    .map_err(|e| {
        format!(
            "the outline does not solve with its first sections (by slenderness, first order): \
             {} — an outline must stand as a truss (every joint held, the supports given) \
             before its members can be chosen",
            e.words
        )
    })?;
    // The forces per member of the structure (the model's members by id).
    let model_place: HashMap<&str, usize> = f1
        .model
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| (m.id.as_str(), k))
        .collect();
    let per_member = |v: &[f64]| -> Vec<f64> {
        t.members
            .iter()
            .map(|m| {
                model_place
                    .get(m.id.as_str())
                    .and_then(|&k| v.get(k).copied())
                    .unwrap_or(0.0)
            })
            .collect()
    };
    let (tension, compression) = (per_member(&f1.tension), per_member(&f1.compression));
    let start_forces = StartForces {
        tension: &tension,
        compression: &compression,
    };
    // The first choice by the forces; the structure must solve with it as
    // its analysis says (P-Delta by default). Where it does not (a joint's
    // buckling mode with members lighter than it needs), the groups of the
    // members the solver names and of those meeting at the joints it moves
    // most start heavier at once — two sections up in their family each
    // time (question 19: before 2026-12-09 the named ones only, else those
    // around; a mode then wandered from joint to joint); none found: every
    // group heavier (half the share); said.
    let start_of_member: HashMap<&str, usize> = starts
        .iter()
        .enumerate()
        .flat_map(|(i, g)| {
            g.members
                .iter()
                .map(move |&k| (t.members[k].id.as_str(), i))
        })
        .collect();
    let mut share = s.start_stress;
    let mut floor = vec![0usize; starts.len()];
    let mut raised: Vec<Option<String>> = vec![None; starts.len()];
    let mut heavier_start: Option<String> = None;
    let mut tries = 0;
    // (Question 25) The joint each earlier try's mode moved most, and how
    // it is held.
    let mut moved_most: BTreeMap<String, sizing::Held> = BTreeMap::new();
    let (firsts, text2, t2, f2) = loop {
        if budget.token().is_some_and(|x| x.is_cancelled()) {
            return Err("cancelled".into());
        }
        progress(&format!(
            "the first choice: by the forces (at most {:.0} % of A·f_y and of the Euler load)",
            share * 100.0
        ));
        let firsts: Vec<First> = starts
            .iter()
            .zip(&lists)
            .enumerate()
            .map(|(i, (g, l))| {
                first_choice(
                    &lk,
                    input.sections,
                    &roles,
                    g,
                    l,
                    Some(&start_forces),
                    s,
                    share,
                    floor[i],
                )
            })
            .collect();
        let text2 = with_first(&firsts, false);
        let t2 =
            StructureType::parse(Path::new("structure.ohls"), &text2).map_err(|e| e.message)?;
        progress("the first choice: the structure solved with it");
        let solved = sizing::forces(
            &SizingInput {
                structure: &t2,
                text: &text2,
                dir: input.dir,
                bolts: None,
                sections: input.sections,
                table: input.table,
                recipes: input.recipes,
                cases: input.cases,
                extension,
                settings: &s.sizing,
            },
            &text2,
            budget,
        );
        match solved {
            Ok(f2) => break (firsts, text2, t2, f2),
            // (Question 25) The mode moving most at a joint it moved most
            // at in an earlier try, the groups there already started
            // heavier, and that joint held in one line or one plane: no
            // section change gives it a member out of that plane — refused
            // at once, the joints, their members and plane named.
            Err(e) if !s.heavier_every_try && returning(&e.held, &moved_most).is_some() => {
                let back = returning(&e.held, &moved_most).unwrap_or_default();
                return Err(format!(
                    "the structure does not solve with its first sections: its buckling mode \
                     returns to {} after the groups there were started heavier (try {} of at \
                     most {MAX_HEAVIER_STARTS}, {} group(s) started heavier in all; {}) — a \
                     joint held only in one line or one plane, and no section change gives it \
                     a member out of it: the outline's bracing there is the designer's (a \
                     member holding the joint out of that plane), or give those members a \
                     section by hand",
                    back.iter()
                        .map(sizing::Held::words)
                        .collect::<Vec<_>>()
                        .join("; "),
                    tries + 1,
                    raised.iter().filter(|x| x.is_some()).count(),
                    e.words
                ));
            }
            Err(e) if tries < MAX_HEAVIER_STARTS => {
                if let Some(h) = e.held.first() {
                    moved_most
                        .entry(h.joint.clone())
                        .or_insert_with(|| h.clone());
                }
                tries += 1;
                // The start groups that can still go up, of the members
                // named and of those around the joints moving most
                // (question 19), else of the named ones alone (the rule
                // before, `Settings::heavier_named_only`).
                let at_place = |i: usize| {
                    firsts[i]
                        .section
                        .as_ref()
                        .and_then(|id| lists[i].iter().position(|c| c.id == *id))
                        .unwrap_or(0)
                };
                let groups_of = |ids: &[String]| -> Vec<usize> {
                    let mut out: Vec<usize> = ids
                        .iter()
                        .filter_map(|m| start_of_member.get(m.as_str()).copied())
                        .filter(|&i| at_place(i) + 1 < lists[i].len())
                        .collect();
                    out.sort_unstable();
                    out.dedup();
                    out
                };
                let [first, then] = heavier_asked(&e.members, &e.around, s.heavier_named_only);
                let mut up = groups_of(&first);
                if up.is_empty() {
                    up = groups_of(&then);
                }
                if up.is_empty() {
                    heavier_start = Some(format!(
                        "the structure did not solve with the first choice at {:.0} % of A·f_y \
                         and of the Euler load ({}): every group started heavier, at {:.0} %",
                        share * 100.0,
                        e.words,
                        share * 50.0
                    ));
                    share *= 0.5;
                } else {
                    progress(&format!(
                        "the first choice: {} group(s) started heavier (try {tries} of \
                         {MAX_HEAVIER_STARTS}; the structure did not solve: {})",
                        up.len(),
                        e.words
                    ));
                    for i in up {
                        floor[i] = at_place(i) + HEAVIER_STEP;
                        raised[i] = Some(e.words.clone());
                    }
                }
            }
            Err(e) => {
                return Err(format!(
                    "the structure does not solve with its first sections, also started heavier \
                     {MAX_HEAVIER_STARTS} times: {} — check the outline's bracing there, or give \
                     those members a section by hand",
                    e.words
                ));
            }
        }
    };
    let first_took = started.elapsed();
    // The sizer's groups with the first choice: those whose members all
    // have a section given by hand are kept, unless asked.
    let was_bare: BTreeSet<&str> = bare.iter().map(|&k| t.members[k].id.as_str()).collect();
    let groups2 = sizing::sizing_groups(&t2, &f2.model, &s.sizing.split);
    let mut set = s.sizing.clone();
    let mut kept_given = 0;
    for g in &groups2 {
        let given = g.members.iter().any(|m| !was_bare.contains(m.as_str()));
        if given && !s.replace.contains(&g.name) && !set.keep.contains(&g.name) {
            set.keep.push(g.name.clone());
            kept_given += 1;
        }
    }
    let sized = sizing::size_from(
        &SizingInput {
            structure: &t2,
            text: &text2,
            dir: input.dir,
            bolts: None,
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: input.cases,
            extension,
            settings: &set,
        },
        budget,
        progress,
        Some(f2),
        TAKE_BACK,
    )?;
    // Per group of the answer: its role, its first choice, whether it can
    // be taken.
    let place: HashMap<&str, usize> = t
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| (m.id.as_str(), k))
        .collect();
    let start_of: HashMap<usize, usize> = starts
        .iter()
        .enumerate()
        .flat_map(|(i, g)| g.members.iter().map(move |&k| (k, i)))
        .collect();
    let mut created: Vec<Created> = Vec::new();
    for c in &sized.groups {
        let ks: Vec<usize> = c
            .group
            .members
            .iter()
            .filter_map(|m| place.get(m.as_str()).copied())
            .collect();
        let bare_here: Vec<String> = c
            .group
            .members
            .iter()
            .filter(|m| was_bare.contains(m.as_str()))
            .cloned()
            .collect();
        let start = ks.iter().find_map(|k| start_of.get(k).copied());
        let role = group_role(&ks);
        let role_from = ks
            .iter()
            .map(|&k| roles[k].1)
            .max()
            .unwrap_or(RoleFrom::Shape);
        let longest = ks
            .iter()
            .map(|&k| lk.get(k).map_or(0.0, |l| l[1]))
            .fold(0.0, f64::max);
        let passes =
            !c.over_target && (c.not_sized || matches!(c.basis, Basis::Passes | Basis::FitNotMet));
        let (takeable, said) = if bare_here.is_empty() {
            if c.not_sized {
                (
                    false,
                    Some("its section is given by hand: kept (tick Replace to size it too)".into()),
                )
            } else {
                (c.changed(), None)
            }
        } else if passes {
            (
                true,
                (start.is_none()).then(|| {
                    format!(
                        "its {} member(s) without a section take the group's own section {} \
                         (given by hand)",
                        bare_here.len(),
                        c.from
                    )
                }),
            )
        } else {
            (
                false,
                Some(if c.not_sized {
                    given_fails(&c.from, &c.governs, bare_here.len())
                } else {
                    format!(
                        "no section of the library passes for it ({}): its {} member(s) stay \
                     outline members — the structure stays level 2 there",
                        if c.why.is_empty() {
                            "above the target in the run"
                        } else {
                            &c.why
                        },
                        bare_here.len()
                    )
                }),
            )
        };
        created.push(Created {
            name: c.group.name.clone(),
            role,
            role_from,
            proposed: start.is_some_and(|i| starts[i].proposed.is_some()),
            bare: bare_here,
            longest,
            first: c.from.clone(),
            first_why: match start {
                Some(i) => match &raised[i] {
                    Some(why) => format!(
                        "{}; started heavier than the starting rule alone gives: the structure \
                         did not solve with a lighter start ({why})",
                        firsts[i].why
                    ),
                    None => firsts[i].why.clone(),
                },
                None => "given by hand".into(),
            },
            takeable,
            said,
            extension: extension.map(str::to_owned),
        });
    }
    // The notes and the settings' effects.
    let mut notes = Vec::new();
    notes.push(format!(
        "the first choice is the program's own starting rule, not a design code's: per group the \
         lightest section of its role's family with L_k/r at most {:.0} (legs), {:.0} \
         (diagonals), {:.0} (horizontals), {:.0} (redundants) and its largest axial force at \
         most {:.0} % of A·f_y and, in compression, of its Euler load (the forces of a first-order \
         solve with the slenderness choice); the final choice is the member sizer's (the code's \
         check, its limits, the joint-fit limits)",
        s.start_slenderness[0],
        s.start_slenderness[1],
        s.start_slenderness[2],
        s.start_slenderness[3],
        s.start_stress * 100.0
    ));
    if let Some(w) = heavier_start {
        notes.push(w);
    }
    let n_raised = raised.iter().filter(|x| x.is_some()).count();
    if n_raised > 0 {
        notes.push(format!(
            "{n_raised} group(s) started heavier than the starting rule alone gives: the \
             structure did not solve with a lighter start (a joint's buckling mode, {tries} \
             solve(s) tried) — the groups of the members the solver names{}, two sections up in \
             their family each time; said on each (First choice)",
            if s.heavier_named_only {
                ""
            } else {
                " and of every member meeting at the joints its buckling mode moves most"
            }
        ));
    }
    let from_shape = bare
        .iter()
        .filter(|&&k| roles[k].1 == RoleFrom::Shape)
        .count();
    if from_shape > 0 {
        notes.push(format!(
            "{from_shape} member(s) without a class: their role worked out from the shape (a \
             leg: within 30° of the vertical, in line from a foot; within 5° of the \
             horizontal: a horizontal; else a diagonal) and written as their class with Apply \
             (leg, bracing) — check the Role column"
        ));
        notes.push(
            "NOT ON THE SAFE SIDE: no member without a class is taken as a redundant (the shape \
             does not say which members only brace others) — the check of redundant members' \
             nominal force ([analysis] redundant_force, where the structure asks for it) leaves \
             them out, so a member that only braces another is sized by its computed force \
             (about nothing) and its slenderness alone and can be too weak to hold the member \
             it braces; give those members the class redundant (their design data) and create \
             the members again to make it safe"
                .to_owned(),
        );
    }
    let n_proposed: BTreeSet<&String> = proposed.values().collect();
    let groups_effect = if s.propose_groups {
        format!(
            "{} group(s) proposed for {} member(s) without a group (the same role; pieces in \
             line within 1° one part; mirror images about x and y one group){}{}; {} group(s) \
             of the file kept",
            n_proposed.len(),
            proposed.len(),
            splice_words(&splices),
            if longest_from_practice {
                " (the longest piece the detailing practice's)"
            } else {
                ""
            },
            created.iter().filter(|g| !g.proposed).count()
        )
    } else {
        format!(
            "no group proposed (off): {} member(s) without a group each sized alone",
            bare.iter()
                .filter(|&&k| t.members[k].group.is_none())
                .count()
        )
    };
    if !proposed.is_empty() {
        notes.push(format!(
            "{} — a proposal: written with Apply, yours to change (the members' Group)",
            groups_effect
        ));
    }
    if kept_given > 0 {
        notes.push(format!(
            "{kept_given} group(s) with sections given by hand kept as they are (tick Replace to \
             size them too)"
        ));
    }
    let left: Vec<&Created> = created
        .iter()
        .filter(|g| !g.takeable && !g.bare.is_empty())
        .collect();
    if !left.is_empty() {
        notes.push(format!(
            "{} group(s) ({} member(s)) with no passing section in the library: not created — \
             they stay outline members and the structure stays level 2 until they have a \
             section (another family, a larger library, or another arrangement)",
            left.len(),
            left.iter().map(|g| g.bare.len()).sum::<usize>()
        ));
    }
    let no_bolts = input.dir.is_none_or(|d| {
        ohl_structures::bolts::BoltLibrary::beside(d)
            .0
            .bolts
            .is_empty()
    });
    if no_bolts && s.sizing.joint_fit {
        notes.push(
            "no bolt library beside the structure (its Bolts folder): a created member has no \
             bolts, so its joint fit cannot be checked — each is listed as a joint-fit problem; \
             put the project's bolts beside the structure and create again"
                .to_owned(),
        );
    }
    notes.push(
        "a created angle lies as the file's roll says (none: the default): Design › Orient \
         angles, then Lay out joints, after Apply; its bolts are not chosen here (the joint fit \
         takes OpenOHL's default bolt for it: the largest of the bolt library its leg takes)"
            .to_owned(),
    );
    let mass_first: f64 = sized
        .groups
        .iter()
        .zip(&created)
        .filter(|(_, g)| !g.bare.is_empty())
        .map(|(c, _)| c.mass[0])
        .sum();
    let mass_final: f64 = sized
        .groups
        .iter()
        .zip(&created)
        .filter(|(_, g)| !g.bare.is_empty())
        .map(|(c, _)| c.mass[1])
        .sum();
    let (mut same, mut lighter, mut heavier) = (0, 0, 0);
    for (c, g) in sized.groups.iter().zip(&created) {
        if g.bare.is_empty() {
            continue;
        }
        if c.from == c.to {
            same += 1;
        } else if c.mass[1] < c.mass[0] {
            lighter += 1;
        } else {
            heavier += 1;
        }
    }
    let took = started.elapsed();
    let start_effect = format!(
        "first choice {mass_first:.0} kg, final choice {mass_final:.0} kg; of {} group(s) \
         created {same} end at their first choice, {lighter} lighter, {heavier} heavier; the \
         first choice took {:.1} s of {:.1} s",
        same + lighter + heavier,
        first_took.as_secs_f64(),
        took.as_secs_f64()
    );
    let families_effect = Role::ALL
        .into_iter()
        .filter(|r| starts.iter().any(|g| g.role == *r))
        .map(|r| {
            let f = family_of(r).expect("found above");
            let n =
                sizing::family_candidates(input.sections, &(f.shape.clone(), f.material.clone()))
                    .len();
            format!(
                "{}s: {} ({n} section(s){})",
                r.as_str(),
                f.words(),
                if practice_steel(r).is_some() {
                    "; the detailing practice's steel"
                } else {
                    ""
                }
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    Ok(Creation {
        sizing: sized,
        groups: created,
        notes,
        classes,
        proposed,
        on_extensions: BTreeMap::new(),
        start_effect,
        groups_effect,
        families_effect,
        first_took,
        took,
    })
}

/// The structure file `text` with the proposals of `creation` for the
/// groups named in `accepted` taken (only those that can be): each member
/// without a section its section, its proposed group and, where it has
/// none, its class; a group given by hand and sized its new section; the
/// sizer's bolt proposals with them; a height extension's own members in
/// its own tables (`[[extension.member]]`, [`Created::extension`]). One
/// edit.
pub fn apply(text: &str, creation: &Creation, accepted: &[String]) -> Result<String, String> {
    let mut doc = sizing::structure_doc(text)?;
    let mut wrote_design = false;
    let none = ExtensionWrites::default();
    for (c, g) in creation.sizing.groups.iter().zip(&creation.groups) {
        if !g.takeable || !accepted.contains(&g.name) {
            continue;
        }
        // An extension's own members in its tables, the body's in theirs.
        let on = g.extension.as_deref();
        let (classes, proposed) = match on {
            Some(e) => {
                let w = creation.on_extensions.get(e).unwrap_or(&none);
                (&w.classes, &w.proposed)
            }
            None => (&creation.classes, &creation.proposed),
        };
        for id in &c.group.members {
            let bare = g.bare.contains(id);
            let class = classes.get(id).copied();
            let ok = if bare {
                wrote_design |= class.is_some();
                write_member(
                    &mut doc,
                    id,
                    on,
                    Some(&c.to),
                    proposed.get(id).map(String::as_str),
                    class,
                )
            } else {
                match sizing::member_table_on(&mut doc, id, on) {
                    Some(t) => {
                        if c.from != c.to {
                            sizing::set_section_in(t, &c.to);
                        }
                        true
                    }
                    None => false,
                }
            };
            if !ok {
                return Err(format!(
                    "member {id} is no longer in the file: create the members again"
                ));
            }
            if on.is_none() {
                for b in c.bolts.iter().filter(|b| b.members.contains(id)) {
                    crate::sizing_bolts::set_bolts(&mut doc, id, &b.pick, None);
                }
            }
        }
    }
    if wrote_design {
        ohl_structure_edit::edits::raise_version(&mut doc, DESIGN_VERSION);
    }
    Ok(doc.to_string())
}

/// Why the `n` members without a section of a group whose section
/// `section` was given by hand stay without one: it does not pass for them
/// (`governs`: of the most used), and what to do.
fn given_fails(section: &str, governs: &str, n: usize) -> String {
    // The limit broken alone where one is, else what governs before its
    // marks.
    let what = match governs.split_once(ohl_member_check::LIMIT_EXCEEDED) {
        Some((_, l)) => l.split(" — ").next().unwrap_or(l),
        None => governs.split(" [").next().unwrap_or(governs),
    }
    .trim();
    format!(
        "the group's section {section}, given by hand, does not pass for its {n} member(s) \
         without a section ({what}): they stay outline members — the structure stays level 2 \
         there; tick Replace to size the group with them, or put them in a group of their own"
    )
}

/// The proposal in lines, for the command line and the reports.
pub fn summary(c: &Creation) -> Vec<String> {
    let pct = crate::percent;
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    let takeable: usize = c
        .groups
        .iter()
        .filter(|g| g.takeable)
        .map(|g| g.bare.len())
        .sum();
    let mut out = vec![format!(
        "{takeable} of {bare} member(s) without a section created in {} of {} group(s); {} \
         member(s) stay outline members; {:.1} s",
        c.groups
            .iter()
            .filter(|g| g.takeable && !g.bare.is_empty())
            .count(),
        c.groups.iter().filter(|g| !g.bare.is_empty()).count(),
        c.left_bare(),
        c.took.as_secs_f64()
    )];
    out.push(c.start_effect.clone());
    out.push(c.groups_effect.clone());
    out.push(format!("families: {}", c.families_effect));
    out.extend(c.notes.iter().cloned());
    for (x, g) in c.sizing.groups.iter().zip(&c.groups) {
        out.push(format!(
            "{}{} [{}{}{}, {} member(s), longest {:.2} m]: first {} ➡ final {}, {:.1} ➡ {:.1} kg, \
             usage {} ➡ {} ({}), joint fit {} ➡ {} — first: {}; final: {}{}",
            match (g.takeable, g.bare.is_empty()) {
                (true, _) => "+ ",
                (false, false) => "! ",
                (false, true) => "  ",
            },
            g.name,
            g.role.as_str(),
            match g.role_from {
                RoleFrom::Class => "",
                RoleFrom::Generator => " by its generator",
                RoleFrom::Shape => " from the shape",
            },
            if g.proposed { ", group proposed" } else { "" },
            x.group.members.len(),
            g.longest,
            g.first,
            x.to,
            x.mass[0],
            x.mass[1],
            pct(x.usage[0]),
            crate::percent_beside(x.usage[1], c.sizing.target),
            if x.case[1].is_empty() {
                "-"
            } else {
                &x.case[1]
            },
            x.fit[0],
            x.fit[1],
            g.first_why,
            x.why,
            g.said.as_ref().map_or(String::new(), |w| format!(" — {w}"))
        ));
        for b in &x.bolts {
            out.push(format!(
                "    bolts {} ➡ {} ({} member(s)) — {}",
                b.from,
                b.to,
                b.members.len(),
                b.why
            ));
        }
    }
    let s = &c.sizing;
    out.push(format!(
        "the member sizer from the first choice: mass {:.0} ➡ {:.0} kg; largest usage {} ➡ {}; \
         joint-fit problems {} ➡ {}; {} round(s)",
        s.mass[0],
        s.mass[1],
        pct(s.usage[0]),
        pct(s.usage[1]),
        s.fit[0],
        s.fit[1],
        s.rounds.len()
    ));
    match &s.settled {
        sizing::Settled::Settled => {}
        sizing::Settled::Cycle(w) | sizing::Settled::NotSettled(w) => out.push(w.clone()),
    }
    out.push(s.fit_effect.clone());
    out.push(s.target_effect.clone());
    out.extend(s.notes.iter().cloned());
    for o in &s.over_target {
        out.push(format!(
            "ABOVE THE TARGET: member {} {} in {} ({})",
            o.member,
            crate::percent_beside(Some(o.usage), s.target),
            o.case,
            o.governs
        ));
    }
    out
}
