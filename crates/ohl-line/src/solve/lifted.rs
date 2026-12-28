// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Suspension strings the wire lifts (decision 2026-12-17): the place in
//! balance of a section in the blocks whose passes jump between two places
//! ([`balanced`]), what the solve says of every lifted string
//! ([`LiftedString`]), and one note for a whole run ([`LiftedStrings`]).
//!
//! At a structure standing low between its neighbours the wire's slopes can
//! pull a suspension string up. The passes of [`super::rolled`] share the
//! wire out between the clamps where they are and then let each string hang
//! to the pull found there. Near the place where the wire's pull up takes
//! half of the string's own weight, almost nothing is left to direct the
//! string: from a low clamp the pass throws it up, from a high one down,
//! and it steps over the balance between them for ever. [`balanced`] solves
//! the clamps and the sharing together ([`ohl_wirefe::Rolling`]).

use std::collections::{BTreeMap, BTreeSet};

use ohl_wirefe::{Equal, Rolled, Rolling};

use super::*;

/// Passes of [`from_start`]: the loads' directions (the wind across each
/// span) follow the clamps, a few times 10⁻² per pass.
const PASSES: usize = 20;

/// A pull up below this is none, N.
const NO_LIFT: f64 = 1e-3;

/// Two places in balance closer than this are one, m.
const SAME_PLACE: f64 = 1e-3;

/// A suspension string the wire lifts, as solved
/// ([`SectionShape::lifted`]): what hangs on its lower end — the wires, the
/// jumpers, a counterweight — pulls up, not down. A string that may take
/// compression as well is not one where it is braced (a post, a V pushing
/// with its legs: it holds the clamp down, unless the wire has swung the V
/// up above its points); hinged alone at its top it turns over like any
/// other.
#[derive(Debug, Clone, PartialEq)]
pub struct LiftedString {
    /// Its structure.
    pub structure: String,
    /// The wire point's set there.
    pub set: u32,
    /// The label of the string (of several holding the clamp, a V's: all).
    pub strings: Vec<String>,
    /// The pull up at its lower end as solved, N (the whole bundle's; the
    /// string's own weight not taken off).
    pub up: f64,
    /// The force that would hold its clamp down where the string hangs
    /// plumb, N (the whole bundle's): a counterweight of that weight keeps
    /// it there (less can be enough, the string then slanting). Larger than
    /// `up`, which the wire has eased by rising. None where it was not
    /// found (the ruling span; that solve failed).
    pub to_hang: Option<f64>,
}

/// A force in words: "1.35 kN", "45 N".
fn force_words(f: f64) -> String {
    if f.abs() < 100.0 {
        format!("{f:.0} N")
    } else {
        format!("{:.2} kN", f / 1e3)
    }
}

impl LiftedString {
    /// Its label (a V's legs' joined by "+").
    pub fn label(&self) -> String {
        self.strings.join("+")
    }

    /// How much: "0.26 kN up (4.21 kN to keep it hanging)".
    pub fn load_words(&self) -> String {
        let hang = self.to_hang.map_or_else(String::new, |f| {
            format!(" ({} to keep it hanging)", force_words(f))
        });
        format!("{} up{hang}", force_words(self.up))
    }

    /// The warning of the section's solve ([`SectionShape::flags`]).
    pub fn flag(&self) -> String {
        format!(
            "{} string {}: the wire lifts this suspension string, {} — NOT ON THE SAFE SIDE: \
             solved as if no arm were in its way, the wire can lie lower or nearer to the \
             structure; {HELPS}",
            self.structure,
            self.label(),
            self.load_words()
        )
    }
}

/// What helps against a lifted string.
const HELPS: &str =
    "a counterweight of at least that force, a tension structure there or less tension helps";

/// The most strings named in a note.
const NAMED: usize = 10;

/// The lifted strings of a run over several weather cases, each once with
/// the case that lifts it most, for the run's notes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiftedStrings {
    /// By structure and string: its worst, that case, and all its cases.
    found: BTreeMap<(String, String), (LiftedString, String, BTreeSet<String>)>,
}

impl LiftedStrings {
    /// Those of a section solved in `case` (empty: not said which).
    pub fn add(&mut self, case: &str, shape: &SectionShape) {
        self.add_called(case, shape, &str::to_owned);
    }

    /// [`Self::add`], each structure named by `called` (another line's).
    pub fn add_called(
        &mut self,
        case: &str,
        shape: &SectionShape,
        called: &dyn Fn(&str) -> String,
    ) {
        for l in &shape.lifted {
            let l = LiftedString {
                structure: called(&l.structure),
                ..l.clone()
            };
            self.put(l, case.to_owned(), [case.to_owned()].into());
        }
    }

    fn put(&mut self, l: LiftedString, case: String, cases: BTreeSet<String>) {
        use std::collections::btree_map::Entry;
        match self.found.entry((l.structure.clone(), l.label())) {
            Entry::Vacant(v) => {
                v.insert((l, case, cases));
            }
            Entry::Occupied(mut o) => {
                let (worst, at, all) = o.get_mut();
                let size = |l: &LiftedString| l.to_hang.unwrap_or(l.up);
                // (The same in two: the first name, whatever the order.)
                if size(&l) > size(worst) || (size(&l) == size(worst) && case < *at) {
                    (*worst, *at) = (l, case);
                }
                all.extend(cases);
            }
        }
    }

    /// Those of `other` too.
    pub fn merge(&mut self, other: &LiftedStrings) {
        for (l, case, cases) in other.found.values() {
            self.put(l.clone(), case.clone(), cases.clone());
        }
    }

    /// The same, each structure named by `called`.
    pub fn called(&self, called: impl Fn(&str) -> String) -> LiftedStrings {
        let mut out = LiftedStrings::default();
        for (l, case, cases) in self.found.values() {
            let l = LiftedString {
                structure: called(&l.structure),
                ..l.clone()
            };
            out.put(l, case.clone(), cases.clone());
        }
        out
    }

    /// Only those at the structures `keep` takes.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.found.retain(|(structure, _), _| keep(structure));
    }

    /// How many strings.
    pub fn len(&self) -> usize {
        self.found.len()
    }

    /// None found.
    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// The strings, shortened: "M2 S1 0.26 kN up (…) in \"ice\" and 2 more
    /// case(s); …; and 4 more".
    fn list(&self) -> String {
        // The worst first.
        let mut all: Vec<&(LiftedString, String, BTreeSet<String>)> = self.found.values().collect();
        all.sort_by(|a, b| {
            let size = |l: &LiftedString| l.to_hang.unwrap_or(l.up);
            size(&b.0).total_cmp(&size(&a.0))
        });
        let mut words: Vec<String> = all
            .iter()
            .take(NAMED)
            .map(|(l, case, cases)| {
                let more = match cases.len() - 1 {
                    0 => String::new(),
                    n => format!(" and {n} more case(s)"),
                };
                let at = if case.is_empty() {
                    String::new()
                } else {
                    format!(" in \"{case}\"{more}")
                };
                format!("{} {} {}{at}", l.structure, l.label(), l.load_words())
            })
            .collect();
        if all.len() > NAMED {
            words.push(format!("and {} more", all.len() - NAMED));
        }
        words.join("; ")
    }

    /// What a run's results say of them: one note, whatever the number of
    /// cases; nothing without a lifted string.
    pub fn notes(&self) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        vec![format!(
            "NOT ON THE SAFE SIDE: the wire lifts {} suspension string(s): {}. Left out: the arm \
             and the structure in the way of such a string; it is solved slanting or standing up, \
             the wire up to twice the string's length above where it hangs. The real wire can be \
             stopped lower or nearer to the structure: clearances can be smaller and the fields \
             at the ground higher than shown, and the wire can push the string and the arm up by \
             as much as the force that would keep the string hanging. Safe once \
             every string hangs: {HELPS}",
            self.found.len(),
            self.list()
        )]
    }
}

/// The notes of a run over the weather cases `solved` (name, its sections):
/// [`LiftedStrings::notes`].
pub fn lifted_notes<'a>(
    solved: impl IntoIterator<Item = (&'a str, &'a [SectionShape])>,
) -> Vec<String> {
    let mut lifted = LiftedStrings::default();
    for (case, shapes) in solved {
        for shape in shapes {
            lifted.add(case, shape);
        }
    }
    lifted.notes()
}

/// Whether the holder of a section point hangs: a suspension string (or
/// several, a V's), nothing in it able to hold the clamp down
/// ([`LiftedString`]). An assembly of strings that may take compression (a
/// braced V) holds it down while it pushes from above; the wire can still
/// swing it up about its tops: with its clamp (`clamp`, where solved) above
/// them all, where it would hang below one, it holds nothing down any more.
fn hangs(holder: &Holder, clamp: Option<Vector3<f64>>) -> bool {
    if matches!(
        holder.shape,
        Shape::Fixed | Shape::Strain | Shape::Pivot | Shape::Post
    ) {
        return false;
    }
    let at: Vec<&Member> = at_clamp(holder).collect();
    if at.is_empty() || at.iter().any(|m| m.strain || m.hinged_post) {
        return false;
    }
    let braced = at.len() > 1 && at.iter().any(|m| m.compression.is_some());
    let highest = at
        .iter()
        .map(|m| {
            holder
                .position(if m.top == holder.clamp {
                    m.bottom
                } else {
                    m.top
                })
                .z
        })
        .fold(f64::NEG_INFINITY, f64::max);
    !braced || clamp.is_some_and(|c| c.z > highest && plumb(holder).z < highest)
}

/// The strings reaching a holder's clamp.
fn at_clamp(holder: &Holder) -> impl Iterator<Item = &Member> {
    holder
        .members
        .iter()
        .filter(|m| m.bottom == holder.clamp || m.top == holder.clamp)
}

/// The lifted strings of a solved section, in the order of its points
/// (`bundle`: its subconductors, the model being one).
///
/// Expected cost: an addition per point; with a lifted string one more
/// solve of the section ([`LiftedString::to_hang`]).
pub(super) fn lifted_strings(
    section: &Section,
    layout: &[Holder],
    built: &Built,
    solution: &ohl_wirefe::Solution,
    bundle: f64,
    budget: &Budget,
) -> Vec<LiftedString> {
    let n = layout.len();
    let mut out: Vec<(usize, LiftedString)> = Vec::new();
    for (k, holder) in layout.iter().enumerate().take(n.saturating_sub(1)).skip(1) {
        if built.dead[k] || !hangs(holder, Some(solution.positions[built.clamps[k]])) {
            continue;
        }
        // The wires' pull, with what hangs at the clamp besides.
        let up = clamp_pull(built, solution, k).z + built.model.nodes[built.clamps[k]].load.z;
        if up > NO_LIFT {
            out.push((
                k,
                LiftedString {
                    structure: section.points[k].structure.clone(),
                    set: section.points[k].set,
                    strings: labels(holder),
                    up: up * bundle,
                    to_hang: None,
                },
            ));
        }
    }
    if out.is_empty() {
        return Vec::new();
    }
    let points: Vec<usize> = out.iter().map(|(k, _)| *k).collect();
    let holding = to_hang(layout, built, solution, &points, budget);
    out.into_iter()
        .enumerate()
        .map(|(i, (_, l))| LiftedString {
            to_hang: holding.as_ref().map(|h| (h[i] * bundle).max(l.up)),
            ..l
        })
        .collect()
}

fn labels(holder: &Holder) -> Vec<String> {
    at_clamp(holder).map(|m| m.label.clone()).collect()
}

/// The force that holds each clamp of `points` down where its string hangs
/// plumb (per subconductor, N): the section solved once more with its
/// lengths as they are, those strings taken away and each of those clamps
/// tied to a point 1 km below (its height held, free to move across and
/// along). None if that does not solve.
fn to_hang(
    layout: &[Holder],
    built: &Built,
    solution: &ohl_wirefe::Solution,
    points: &[usize],
    budget: &Budget,
) -> Option<Vec<f64>> {
    const TIE: f64 = 1000.0;
    let mut model = built.model.clone();
    for (node, p) in model.nodes.iter_mut().zip(&solution.positions) {
        node.position = *p;
    }
    let mut ties = Vec::with_capacity(points.len());
    for &k in points {
        let c = built.clamps[k];
        for (_, t) in &built.members[k] {
            let truss = &mut model.trusses[*t];
            if truss.i == c || truss.j == c {
                // Far too long to pull, and without its weight.
                truss.tension_only = true;
                truss.unstressed_length += TIE;
                truss.weight = 0.0;
            }
        }
        let height = plumb(&layout[k]).z;
        model.nodes[c].position.z = height;
        let at = model.nodes[c].position;
        model
            .nodes
            .push(Node::fixed(at - Vector3::new(0.0, 0.0, TIE)));
        model.trusses.push(TrussElement {
            i: model.nodes.len() - 1,
            j: c,
            unstressed_length: TIE,
            axial_stiffness: 1e7 * TIE,
            tension_only: false,
            weight: 0.0,
        });
        ties.push(model.trusses.len() - 1);
    }
    let solved = model.solve(budget).ok()?;
    Some(ties.iter().map(|&t| solved.truss_forces[t]).collect())
}

/// The lifted strings by the ruling-span method: where the two spans' pulls
/// on a clamp add up to one upwards ([`SpanShape::end_pulls`]; a
/// counterweight taken off, the jumpers' weight not — that method leaves
/// them out).
pub(super) fn lifted_by_ruling_span(
    line: &Line,
    section: &Section,
    spans: &[SpanShape],
) -> Result<Vec<LiftedString>, LineError> {
    let up = |k: usize| spans[k - 1].end_pulls[1][2] + spans[k].end_pulls[0][2];
    if (1..spans.len()).all(|k| up(k) <= NO_LIFT) {
        return Ok(Vec::new());
    }
    let bundle = f64::from(section.bundle.max(1));
    Ok(holders_of(line, section)?
        .iter()
        .enumerate()
        .take(spans.len())
        .skip(1)
        .filter(|(_, h)| hangs(h, None))
        .filter_map(|(k, h)| {
            let At::Free(i) = h.clamp else { return None };
            let up = up(k) + h.free[i].2.z * bundle;
            (up > NO_LIFT).then(|| LiftedString {
                structure: section.points[k].structure.clone(),
                set: section.points[k].set,
                strings: labels(h),
                up,
                to_hang: None,
            })
        })
        .collect())
}

/// The last pass of [`super::rolled`] when it has not settled.
pub(super) struct LastPass {
    pub built: Built,
    pub solved: ohl_wirefe::Solution,
    /// How far it moved each clamp, m.
    pub moved: Vec<f64>,
}

/// The reference of a section in the blocks whose passes do not settle
/// ([`super::rolled`]), its clamps and the sharing of its length solved
/// together ([`Model::solve_rolling`]): every free node in balance, the
/// tensions (or, simplified, the horizontal tensions) equal at every
/// sheave, the length kept — what the passes ask for, to the same 1 µm. A
/// pivoting post stays where it is given to point and, simplified, the
/// strings plumb along the line, as in the passes.
///
/// **Which balance.** It is looked for twice: from the strings as strung,
/// and with those the last pass still moved turned up. Both are stable by
/// the solve. Where they are the same place (in every test), that is it;
/// else the one of lower potential energy, as for a jumper. The start is the
/// section's own, never another case's: the result does not depend on what
/// was solved before. None found: an error naming the strings.
///
/// Expected cost: twice 15–100 steps, a few milliseconds; only for a
/// section whose passes did not settle.
pub(super) fn balanced(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    cable: &Cable,
    cases: Cases<'_>,
    budget: &Budget,
    last: &LastPass,
) -> Result<Reference, LineError> {
    let turned_up: Vec<Vector3<f64>> = layout
        .iter()
        .enumerate()
        .map(|(k, h)| match (h.shape, h.single()) {
            (Shape::Suspension, Some(m)) if last.moved[k] > SAME_PLACE => {
                h.position(m.top) + Vector3::new(0.0, 0.0, m.length)
            }
            _ => reference.clamps[k],
        })
        .collect();
    let find = |start| from_start(section, layout, reference, start, cable, cases, budget);
    let (hanging, up) = (find(&reference.clamps), find(&turned_up));
    let (a, b) = match (hanging, up) {
        (Ok(a), Ok(b)) => (a, b),
        (Ok((r, _)), Err(_)) | (Err(_), Ok((r, _))) => return Ok(r),
        (Err(why), Err(_)) => return Err(unsettled(section, layout, cases, budget, last, &why)),
    };
    let apart =
        a.0.clamps
            .iter()
            .zip(&b.0.clamps)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, worst);
    Ok(if apart > SAME_PLACE && b.1.energy < a.1.energy {
        b.0
    } else {
        a.0
    })
}

/// The error of a section neither the passes nor [`balanced`] settle: the
/// strings the last pass still moved, the load on each, the weather case and
/// what helps.
pub(super) fn unsettled(
    section: &Section,
    layout: &[Holder],
    cases: Cases<'_>,
    budget: &Budget,
    last: &LastPass,
    why: &str,
) -> LineError {
    let bundle = f64::from(section.bundle.max(1));
    let lifted = lifted_strings(section, layout, &last.built, &last.solved, bundle, budget);
    let mut words: Vec<String> = lifted
        .iter()
        .map(|l| {
            format!(
                "the wire lifts string {} at {}, {}",
                l.label(),
                l.structure,
                l.load_words()
            )
        })
        .collect();
    for (k, moved) in last.moved.iter().enumerate() {
        let point = &section.points[k];
        let named = lifted
            .iter()
            .any(|l| l.structure == point.structure && l.set == point.set);
        if *moved < 1e-6 || named || last.built.dead[k] {
            continue;
        }
        let down = -(clamp_pull(&last.built, &last.solved, k).z
            + last.built.model.nodes[last.built.clamps[k]].load.z)
            * bundle;
        words.push(format!(
            "string {} at {} carries {}, still moving {moved:.3} m a pass",
            labels(&layout[k]).join("+"),
            point.structure,
            force_words(down)
        ));
    }
    let more = words.len().saturating_sub(NAMED);
    words.truncate(NAMED);
    if more > 0 {
        words.push(format!("and {more} more"));
    }
    LineError::Invalid(format!(
        "section {}: rolling did not settle in {ROLLING_PASSES} passes in \"{}\" and no place in \
         balance was found ({why}): {}. {}{}",
        section.id,
        cases.base.name,
        words.join("; "),
        HELPS[..1].to_uppercase(),
        &HELPS[1..]
    ))
}

/// [`balanced`] from one start: the loads made for the clamps where they
/// are, the nodes and lengths solved, again until the clamps move less than
/// 1 µm. The reason in words when it fails.
fn from_start(
    section: &Section,
    layout: &[Holder],
    reference: &Reference,
    start: &[Vector3<f64>],
    cable: &Cable,
    cases: Cases<'_>,
    budget: &Budget,
) -> Result<(Reference, Rolled), String> {
    let words = |e: LineError| e.to_string();
    // A first sharing, the clamps held (the guess as in `rolled`).
    let (mut r, _, _) =
        shared_out(section, reference, start, cable, cases, 20_000.0, budget).map_err(words)?;
    let thermal = (cable.thermal_expansion()
        * (cases.base.temperature.celsius() - reference.temperature))
        .exp();
    let total = reference.lengths.iter().sum::<f64>() * thermal;
    let simplified = reference.blocks == crate::InTheBlocks::EqualH;
    let n = layout.len();
    let mut positions: Option<Vec<Vector3<f64>>> = None;
    for _ in 0..PASSES {
        let mut built =
            build(section, layout, &r, cable, cases, false, &Extras::default()).map_err(words)?;
        for (node, p) in built.model.nodes.iter_mut().zip(positions.iter().flatten()) {
            node.position = *p;
        }
        let mut held = Vec::new();
        for (k, h) in layout.iter().enumerate().take(n - 1).skip(1) {
            if matches!(h.clamp, At::Fixed(_)) {
                continue;
            }
            // (A post's springs hold it themselves.)
            if h.shape == Shape::Post {
                continue;
            }
            if h.shape == Shape::Pivot {
                let tops: Vec<Vector3<f64>> = h.members.iter().map(|m| h.position(m.top)).collect();
                if let Some((origin, axis)) = pivot_axis(&tops) {
                    held.push((built.clamps[k], axis.cross(&(r.clamps[k] - origin))));
                }
            } else if simplified {
                let unit = |a: usize, b: usize| {
                    let d = (r.clamps[b] - r.clamps[a]).xy();
                    if d.norm() > 0.0 { d.normalize() } else { d }
                };
                let along = unit(k - 1, k) + unit(k, k + 1);
                held.push((built.clamps[k], Vector3::new(along.x, along.y, 0.0)));
            }
        }
        let rolling = Rolling {
            total,
            equal: if simplified {
                Equal::Horizontal
            } else {
                Equal::Tension
            },
            held,
            about: reference.clamps.clone(),
        };
        let found = built
            .model
            .solve_rolling(&rolling, budget)
            .map_err(|e| e.to_string())?;
        let clamps: Vec<Vector3<f64>> = if simplified {
            settled(layout, &r.clamps, &built, &found.solution)
        } else {
            layout
                .iter()
                .zip(&built.clamps)
                .map(|(h, &c)| match h.shape {
                    Shape::Pivot => pivot_back(h, found.solution.positions[c]),
                    _ => found.solution.positions[c],
                })
                .collect()
        };
        let moved = clamps
            .iter()
            .zip(&r.clamps)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, worst);
        r.clamps = clamps;
        r.lengths = found.lengths.iter().map(|l| l / thermal).collect();
        if moved < 1e-6 {
            return Ok((r, found));
        }
        let mut p = found.solution.positions;
        for (&c, at) in built.clamps.iter().zip(&r.clamps) {
            p[c] = *at;
        }
        positions = Some(p);
    }
    Err(format!(
        "the loads still moved the clamps after {PASSES} passes"
    ))
}
