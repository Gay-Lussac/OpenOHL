// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **What the display solves with routes ticked in Versions › Working on…**
//! (decided 2026-12-16): the sections and jumpers of the routes worked on,
//! on the part of the line holding everything their solution reads — not
//! the whole line. The results on them are the whole line's, bit for bit
//! (`tests::worked_part`); nothing is said of the others.
//!
//! **Which sections are solved exactly** ([`WorkedPart::sections`]): those
//! of the routes worked on and those at the ends of their jumpers, closed
//! under what couples sections in a solve — an assembly shared, a spacer,
//! a jumper whose own pull is put on its clamps (the jumper pull option, a
//! tapped jumper, a jumper with a cut length, which may be taut), a jumper
//! between two towers; and where a jumper may be taut, every section its
//! passes may move. The rule of a parameter set's part
//! ([`ohl_line::parameters::SetPart`]), which does not take the jumpers
//! between two towers. The part ([`WorkedPart::line`]) holds more: what those sections read
//! ([`ohl_line::part::solve_reads`]) — solved along, but not exactly (what
//! *they* read is not all there), so never shown nor handed out.
//!
//! **Safe side.** A case solved on a part says so: it is not
//! [`ready`](crate::model::Solved::ready), which stays "the whole line
//! solved", so a check, a report, a sheet or an export that takes a ready
//! case solves the whole line itself first, as for a case not solved yet;
//! and its shapes, jumpers and failures hold the exact sections only, so a
//! section not worked on cannot be read from it. Those are drawn from
//! their stringing data ([`NotCalculated`], a type of its own, which no
//! check takes), labelled [`NOT_CALCULATED`].

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::index::{LineIndex, Of};
use ohl_line::{JumperEnd, JumperLoads, Line, Section, SectionPoint, Stringing, Tap, TapLoads};

use crate::model::{Model, Scope};

/// What a section or jumper not solved because its routes are not worked
/// on says wherever it is drawn or listed.
pub const NOT_CALCULATED: &str = "not calculated: not worked on";

/// Where to change it, after [`NOT_CALCULATED`].
pub const HOW_TO_CALCULATE: &str = "tick its route in Versions › Working on…";

/// What a section or jumper the display has not solved yet says: a large
/// line's are solved as the views show them ([`crate::view_solves`]).
pub const NOT_YET: &str = "not solved yet";

/// When it will be, after [`NOT_YET`].
pub const WHEN_SOLVED: &str = "solved when a view shows its wires from near, or when it is \
                               selected; the checks solve every section they cover";

/// Why a section or jumper has no answer in a weather case the display
/// solves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Why {
    /// Its routes are not worked on: never solved by itself.
    #[default]
    NotWorkedOn,
    /// No view has shown its wires yet ([`crate::view_solves`]).
    NotYet,
}

impl Why {
    /// What it is: [`NOT_CALCULATED`] or [`NOT_YET`].
    pub fn what(self) -> &'static str {
        match self {
            Self::NotWorkedOn => NOT_CALCULATED,
            Self::NotYet => NOT_YET,
        }
    }

    /// What makes it solved: [`HOW_TO_CALCULATE`] or [`WHEN_SOLVED`].
    pub fn how(self) -> &'static str {
        match self {
            Self::NotWorkedOn => HOW_TO_CALCULATE,
            Self::NotYet => WHEN_SOLVED,
        }
    }
}

/// The part of a line the display solves for the routes worked on.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkedPart {
    /// The part: the exact sections with everything solving them reads.
    pub line: Line,
    /// The sections whose solution on the part is the whole line's.
    pub sections: BTreeSet<String>,
    /// The jumpers whose solution on the part is the whole line's: every
    /// section at their ends exact.
    pub jumpers: BTreeSet<String>,
    /// A jumper's own pull may be put on one of the exact sections: solved
    /// from the start when the part changes (its passes start from the
    /// last pulls, so a solution brought up to date may differ from one
    /// solved anew in the last digits).
    pub pulled: bool,
}

impl WorkedPart {
    /// The part of `line` (indexed by `index`) for what `scope` holds;
    /// none: the whole line is solved (every section is needed, or the
    /// part cannot be told to be exact: a section of it not measured on
    /// any alignment of it).
    ///
    /// Expected cost: one pass over the line's sections and jumpers, and a
    /// copy of the part (no solve).
    pub fn of(line: &Line, index: &LineIndex, scope: &Scope) -> Option<Self> {
        Self::of_joined(line, index, scope, &Joined::of(line, index))
    }

    /// [`WorkedPart::of`], with what is solved together in `line` known
    /// (`joined`, of the same line).
    pub fn of_joined(
        line: &Line,
        index: &LineIndex,
        scope: &Scope,
        joined: &Joined,
    ) -> Option<Self> {
        let n = line.sections.len();
        let Joined {
            ends,
            root,
            pulled,
            taut,
        } = joined;
        let _exact = crate::perf::span("worked part: the exact sections");
        let start = line
            .sections
            .iter()
            .enumerate()
            .filter(|(_, s)| scope.sections.contains(&s.id))
            .map(|(k, _)| k)
            .chain(
                line.jumpers
                    .iter()
                    .zip(ends)
                    .filter(|(j, _)| scope.jumpers.contains(&j.id))
                    .flat_map(|(_, at)| at.iter().copied()),
            );
        let mut roots: BTreeSet<usize> = start.map(|k| root[k]).collect();
        let touched = roots.iter().any(|r| pulled.contains(r));
        if touched && *taut {
            roots.extend(pulled);
        }
        let exact: BTreeSet<usize> = (0..n).filter(|&k| roots.contains(&root[k])).collect();
        let jumpers: BTreeSet<String> = line
            .jumpers
            .iter()
            .zip(ends)
            .filter(|(_, at)| !at.is_empty() && at.iter().all(|k| exact.contains(k)))
            .map(|(j, _)| j.id.clone())
            .collect();
        let part = {
            let _copy = crate::perf::span("worked part: the part copied");
            ohl_line::parameters::SetPart::from_exact(line, index, exact)?
        };
        // Every jumper at an exact section is in the part (it loads the
        // section), else the whole line.
        let held: std::collections::HashSet<&str> =
            part.line.jumpers.iter().map(|j| j.id.as_str()).collect();
        if line.jumpers.iter().zip(ends).any(|(j, at)| {
            at.iter().any(|k| part.exact.contains(k)) && !held.contains(j.id.as_str())
        }) {
            return None;
        }
        Some(Self {
            sections: part
                .exact
                .iter()
                .map(|&k| line.sections[k].id.clone())
                .collect(),
            line: part.line,
            jumpers,
            pulled: touched,
        })
    }

    /// Whether this part's exact sections and jumpers are all among
    /// `other`'s.
    pub fn within(&self, other: &Self) -> bool {
        self.sections.is_subset(&other.sections) && self.jumpers.is_subset(&other.jumpers)
    }
}

/// What solves a line's sections together, whatever routes are worked on
/// ([`WorkedPart::of_joined`]): kept by the line's version, so that ticking
/// routes looks only at what they hold (2026-12-18: worked out again at
/// each Apply in Versions › Working on…, 0.15 s of it on a country
/// network).
#[derive(Debug)]
pub struct Joined {
    /// Each jumper's sections: at its clamps, its taps' hosts.
    ends: Vec<Vec<usize>>,
    /// Each section's group: the first section of it.
    root: Vec<usize>,
    /// The groups a jumper's own pull may be put on.
    pulled: BTreeSet<usize>,
    /// Whether some jumper may be taut.
    taut: bool,
}

impl Joined {
    /// What solves the sections of `line` (indexed by `index`) together.
    ///
    /// Expected cost: one pass over the line's sections and jumpers.
    pub fn of(line: &Line, index: &LineIndex) -> Self {
        let n = line.sections.len();
        let _joined = crate::perf::span("worked part: what is solved together");
        let mut holding: HashMap<&SectionPoint, Vec<usize>> = HashMap::new();
        for (k, s) in line.sections.iter().enumerate() {
            for p in &s.points {
                let at = holding.entry(p).or_default();
                if at.last() != Some(&k) {
                    at.push(k);
                }
            }
        }
        // Each jumper's sections: at its clamps, its taps' hosts.
        let ends: Vec<Vec<usize>> = line
            .jumpers
            .iter()
            .map(|j| {
                let mut at = Vec::new();
                for end in [&j.from, &j.to] {
                    match end {
                        JumperEnd::Wire(p) => {
                            at.extend(holding.get(p).into_iter().flatten().copied());
                        }
                        JumperEnd::Tap { tap } => at.extend(
                            index
                                .tap_section(line, tap, 0)
                                .and_then(|s| index.position(Of::Section, &s.id)),
                        ),
                    }
                }
                at
            })
            .collect();
        // Which jumpers may pull on their clamps, under the line's options
        // or any route's own (solved under each set).
        let sets = line
            .has_route_parameters()
            .then(|| ohl_line::parameters::ParameterSets::of(line));
        let solvers: Vec<ohl_line::SolverOptions> = match &sets {
            Some(s) => s.sets.iter().map(|(p, _)| p.solver).collect(),
            None => vec![line.solver],
        };
        let pull = solvers.iter().any(|s| s.jumper_loads == JumperLoads::Pull);
        let taps = solvers.iter().any(|s| s.taps == TapLoads::Loop);
        let taut = |j: &ohl_line::Jumper| j.length.is_some() && !j.rigid;
        let mut groups = Groups::new(n);
        for g in ohl_line::solve::coupled_groups(line)
            .into_iter()
            .chain(ohl_line::solve::spacer_groups(line))
        {
            groups.join_all(&g);
        }
        let mut pulling: Vec<usize> = Vec::new();
        for (j, at) in line.jumpers.iter().zip(&ends) {
            // (A tapped jumper's loads go through its taps' chain whatever
            // the options: its sections together.)
            // One between two towers as well (2026-12-22): its load on a clamp
            // depends on where the other is, and what a section reads
            // ([`ohl_line::part::solve_reads`]) holds the jumpers at its
            // towers but not the tower of their other end. Without it such
            // a jumper weighed nothing on a section the part held as exact
            // through another jumper.
            let between = matches!(
                (&j.from, &j.to),
                (JumperEnd::Wire(a), JumperEnd::Wire(b)) if a.structure != b.structure
            );
            if pull || j.on_tap() || taut(j) || between {
                groups.join_all(at);
            }
            // Tapped on another jumper: its load reaches that one's ends.
            for tap in j.taps() {
                if let Tap::Jumper { jumper, .. } = tap
                    && let Some(host) = index.position(Of::Jumper, jumper)
                    && let (Some(&a), Some(&b)) = (at.first(), ends[host].first())
                {
                    groups.join_all(&ends[host]);
                    groups.join_all(&[a, b]);
                }
            }
            if pull || (taps && j.on_tap()) || taut(j) {
                pulling.extend(at.iter().copied());
            }
        }
        let root = (0..n).map(|k| groups.root(k)).collect();
        let pulled = pulling.iter().map(|&k| groups.root(k)).collect();
        Self {
            ends,
            root,
            pulled,
            taut: line.jumpers.iter().any(taut),
        }
    }

    /// The jumpers of `line` at a clamp (or tapped on a span) of one of
    /// `sections`: what a view showing those sections shows too.
    pub fn jumpers_at(&self, line: &Line, sections: &BTreeSet<String>) -> BTreeSet<String> {
        let at: Vec<bool> = line
            .sections
            .iter()
            .map(|s| sections.contains(&s.id))
            .collect();
        line.jumpers
            .iter()
            .zip(&self.ends)
            .filter(|(_, ends)| ends.iter().any(|&k| at[k]))
            .map(|(j, _)| j.id.clone())
            .collect()
    }

    /// How many sections are solved together with each section, for each
    /// group of them: the closures' sizes, the largest first (a taut
    /// jumper's pull joins every group pulled on).
    #[cfg(test)]
    pub fn sizes(&self) -> Vec<usize> {
        let mut n: BTreeMap<usize, usize> = BTreeMap::new();
        for r in &self.root {
            let r = if self.taut && self.pulled.contains(r) {
                usize::MAX
            } else {
                *r
            };
            *n.entry(r).or_default() += 1;
        }
        let mut n: Vec<usize> = n.into_values().collect();
        n.sort_unstable_by(|a, b| b.cmp(a));
        n
    }
}

/// Whether some jumper's own pull may be put on its clamps in `line` (an
/// option of it or of a route, or a jumper with a cut length, which may be
/// taut).
pub fn may_pull(line: &Line) -> bool {
    let solvers = |s: &ohl_line::SolverOptions| {
        s.jumper_loads == JumperLoads::Pull
            || (s.taps == TapLoads::Loop && line.jumpers.iter().any(ohl_line::Jumper::on_tap))
    };
    line.jumpers.iter().any(|j| j.length.is_some() && !j.rigid)
        || solvers(&line.solver)
        || (line.has_route_parameters()
            && ohl_line::parameters::ParameterSets::of(line)
                .sets
                .iter()
                .any(|(p, _)| solvers(&p.solver)))
}

/// Sections solved together: a union-find over them.
struct Groups(Vec<usize>);

impl Groups {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    fn root(&mut self, mut k: usize) -> usize {
        while self.0[k] != k {
            self.0[k] = self.0[self.0[k]];
            k = self.0[k];
        }
        k
    }

    fn join_all(&mut self, ks: &[usize]) {
        for w in ks.windows(2) {
            let (a, b) = (self.root(w[0]), self.root(w[1]));
            if a != b {
                self.0[a.max(b)] = a.min(b);
            }
        }
    }
}

/// A section not solved because its routes are not worked on, or because no
/// view of a large line has shown it yet ([`Why`]), as drawn in its
/// place: from its stringing data, never a solution — a type of its own, so
/// that no check, table, report, sheet or export can take it for one.
#[derive(Debug, Clone, PartialEq)]
pub struct NotCalculated {
    /// The section.
    pub section: String,
    /// Each span's points (a span without both wire points: empty).
    pub spans: Vec<Vec<[f64; 3]>>,
    /// Where the shape comes from, in words.
    pub from: &'static str,
    /// Why it is not solved.
    pub why: Why,
}

/// What the drawn sag comes from.
const FROM_STRINGING: &str = "drawn from its stringing data (in the blocks, at its stringing \
                              temperature, without the jumpers' loads)";
/// No sag known without a solve.
const FROM_CHORDS: &str = "drawn straight between its wire points (its sag needs a calculation)";

/// Points of a drawn parabola's span.
const SEGMENTS: usize = 8;

impl NotCalculated {
    /// What a view says of it.
    pub fn words(&self) -> String {
        format!(
            "{} {} — {}; {}",
            self.section,
            self.why.what(),
            self.from,
            self.why.how()
        )
    }

    /// `section` of `line`, not solved because of `why`, drawn from its
    /// stringing data.
    pub fn of(
        line: &Line,
        index: &LineIndex,
        library: &ohl_cables::Library,
        section: &Section,
        why: Why,
    ) -> Self {
        let at: Vec<Option<[f64; 3]>> = section
            .points
            .iter()
            .map(|p| index.wire_point(line, p).map(|w| w.position))
            .collect();
        let ends: Vec<Option<([f64; 3], [f64; 3])>> =
            at.windows(2).map(|w| w[0].zip(w[1])).collect();
        let lengths: Vec<f64> = ends
            .iter()
            .flatten()
            .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
            .collect();
        let constant = constant_of(&section.stringing, &lengths, || {
            library.get(&section.cable).map(|c| c.weight().si())
        })
        .filter(|c| c.is_finite() && *c > 0.0);
        let spans = ends
            .into_iter()
            .map(|e| match e {
                None => Vec::new(),
                Some((a, b)) => match constant {
                    None => vec![a, b],
                    Some(c) => parabola(a, b, c),
                },
            })
            .collect();
        Self {
            section: section.id.clone(),
            spans,
            from: if constant.is_some() {
                FROM_STRINGING
            } else {
                FROM_CHORDS
            },
            why,
        }
    }
}

/// The catenary constant (H / w, m) `stringing` gives without a solve;
/// none: it needs one. `spans`: the horizontal span lengths, m; `weight`:
/// the bare wire's weight, N/m.
fn constant_of(
    stringing: &Stringing,
    spans: &[f64],
    weight: impl Fn() -> Option<f64>,
) -> Option<f64> {
    match stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => weight().map(|w| horizontal_tension / w),
        Stringing::CatenaryConstant { constant, .. } => Some(*constant),
        Stringing::Sag { sag, span, .. } => {
            let l2 = match span {
                Some(k) => spans.get(*k)?.powi(2),
                // The ruling span's: ΣL³ / ΣL.
                None => {
                    let sum: f64 = spans.iter().sum();
                    spans.iter().map(|l| l.powi(3)).sum::<f64>() / sum
                }
            };
            Some(l2 / (8.0 * sag))
        }
        Stringing::UnstressedLengths { sagged, .. } => constant_of(sagged.as_ref()?, spans, weight),
    }
}

/// The parabola of catenary constant `c` between `a` and `b`, its sag
/// taken below the chord at each point.
fn parabola(a: [f64; 3], b: [f64; 3], c: f64) -> Vec<[f64; 3]> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    (0..=SEGMENTS)
        .map(|i| {
            let t = i as f64 / SEGMENTS as f64;
            let along = |k: usize| a[k] + (b[k] - a[k]) * t;
            [
                along(0),
                along(1),
                along(2) - l * l * t * (1.0 - t) / (2.0 * c),
            ]
        })
        .collect()
}

/// [`NotCalculated`] by section.
pub type NotCalculatedById = BTreeMap<String, std::sync::Arc<NotCalculated>>;

/// The sections of `line` not among `exact`, drawn from their stringing
/// data, by id (the tests: what [`not_calculated_from`] must give).
#[cfg(test)]
pub fn not_calculated(
    line: &Line,
    index: &LineIndex,
    library: &ohl_cables::Library,
    exact: &BTreeSet<String>,
) -> NotCalculatedById {
    not_calculated_from(line, || index, library, exact, None, |_| Why::NotWorkedOn)
}

/// `not_calculated`, each section taken from `made` where it is there:
/// those drawn for other routes worked on, of the same line and libraries
/// (a section is drawn from its own stringing data and where its
/// structures stand, whatever the routes; 2026-12-18: all drawn again at
/// each change of the routes, 0.5–0.7 s on a country network). The line's
/// index is asked only for a section not there. `why`: why each is not
/// solved.
pub fn not_calculated_from<'i>(
    line: &Line,
    index: impl FnOnce() -> &'i LineIndex,
    library: &ohl_cables::Library,
    exact: &BTreeSet<String>,
    made: Option<&NotCalculatedById>,
    why: impl Fn(&str) -> Why + Sync,
) -> NotCalculatedById {
    /// Fewer sections to draw than this: drawn on one core.
    const FEW: usize = 32;
    let shown: Vec<(&Section, Option<&std::sync::Arc<NotCalculated>>)> = line
        .sections
        .iter()
        .filter(|s| !exact.contains(&s.id))
        .map(|s| {
            let made = made.and_then(|m| m.get(&s.id));
            (s, made.filter(|d| d.why == why(&s.id)))
        })
        .collect();
    // Those not drawn before, drawn side by side on every core (2026-12-19:
    // the sections of the route left, 126 ms on one on a country network),
    // each as on one.
    let todo: Vec<&Section> = shown
        .iter()
        .filter(|(_, d)| d.is_none())
        .map(|(s, _)| *s)
        .collect();
    let mut drawn = if todo.is_empty() {
        Vec::new()
    } else {
        let index = index();
        let draw = |s: &&Section| {
            std::sync::Arc::new(NotCalculated::of(line, index, library, s, why(&s.id)))
        };
        let threads = ohl_core::parallel::count();
        if todo.len() < FEW || threads < 2 {
            todo.iter().map(draw).collect()
        } else {
            ohl_core::parallel::map_by_parts(&todo, todo.len().div_ceil(threads), draw)
        }
    }
    .into_iter();
    shown
        .into_iter()
        .map(|(s, d)| {
            let d = match d {
                Some(d) => d.clone(),
                None => drawn.next().expect("one drawn for each section not there"),
            };
            (s.id.clone(), d)
        })
        .collect()
}

/// Section `id`'s or jumper `id`'s words where a value of it is missing
/// in weather case `k` because its routes are not worked on, or because no
/// view has shown it yet (then it is asked for, [`Model::ask_for`]: what
/// is looked at is solved); none: it is solved there, or will be.
pub fn why_no_value(model: &Model, id: &str, k: usize) -> Option<String> {
    let why = model.missing(id, k)?;
    if why == Why::NotYet {
        model.ask_for(id);
    }
    Some(format!("{} ({})", why.what(), why.how()))
}

#[cfg(test)]
mod drawn_tests {
    use super::*;

    /// The sections not calculated of a country, drawn side by side on
    /// every core (none drawn before, and a few kept from before), are
    /// those drawn one after another, in the same order.
    #[test]
    fn the_sections_drawn_on_every_core_are_those_drawn_on_one() {
        let line = ohl_synth::country(&ohl_synth::Settings {
            pylons: 240,
            extent_scale: 0.15,
            ..Default::default()
        })
        .unwrap()
        .line;
        let library =
            ohl_cables::Library::load(&crate::tests::root().join("libraries/cables")).unwrap();
        let index = LineIndex::of(&line);
        let exact: BTreeSet<String> = line.sections.iter().take(3).map(|s| s.id.clone()).collect();
        let one: Vec<(String, NotCalculated)> = line
            .sections
            .iter()
            .filter(|s| !exact.contains(&s.id))
            .map(|s| {
                (
                    s.id.clone(),
                    NotCalculated::of(&line, &index, &library, s, Why::NotWorkedOn),
                )
            })
            .collect();
        assert!(one.len() > 64, "{}", one.len());
        let same = |made: &NotCalculatedById| {
            assert_eq!(made.len(), one.len());
            for (id, d) in &one {
                assert_eq!(**made.get(id).unwrap(), *d, "{id}");
            }
        };
        let all = not_calculated_from(
            &line,
            || &index,
            &library,
            &exact,
            None,
            |_| Why::NotWorkedOn,
        );
        same(&all);
        // A few kept from before (the very ones), the rest drawn.
        let before: NotCalculatedById = all
            .iter()
            .take(5)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let again = not_calculated_from(
            &line,
            || &index,
            &library,
            &exact,
            Some(&before),
            |_| Why::NotWorkedOn,
        );
        same(&again);
        for (k, v) in &before {
            assert!(std::sync::Arc::ptr_eq(v, &again[k]));
        }
    }
}
