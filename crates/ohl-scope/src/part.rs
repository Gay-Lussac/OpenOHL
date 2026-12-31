// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The part of a line solved for some of its sections** (moved here from
//! OHL-Design 2026-12-30, whose display and checks have solved the routes
//! worked on so since 2026-12-16; `ohl line` with routes or alignments
//! chosen too). The results on them are the whole line's, bit for bit
//! (tested per use); nothing is said of the others.
//!
//! **Which sections are solved exactly** ([`WorkedPart::sections`]): those
//! wanted and those at the ends of the jumpers wanted, closed
//! under what couples sections in a solve — an assembly shared, a spacer,
//! a jumper whose own pull is put on its clamps (the jumper pull option, a
//! tapped jumper, a jumper with a cut length, which may be taut), a jumper
//! between two towers; and where a jumper may be taut, every section its
//! passes may move. The rule of a parameter set's part
//! ([`ohl_line::parameters::SetPart`]), which does not take the jumpers
//! between two towers. The part ([`WorkedPart::line`]) holds more: what
//! those sections read ([`ohl_line::part::solve_reads`]) — solved along,
//! but not exactly (what *they* read is not all there), so never shown nor
//! handed out.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::index::{LineIndex, Of};
use ohl_line::{JumperEnd, JumperLoads, Line, SectionPoint, Tap, TapLoads};

/// The part of a line solved for the sections and jumpers wanted.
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
    /// The part of `line` (indexed by `index`) for the `sections` and
    /// `jumpers` wanted;
    /// none: the whole line is solved (every section is needed, or the
    /// part cannot be told to be exact: a section of it not measured on
    /// any alignment of it).
    ///
    /// Expected cost: one pass over the line's sections and jumpers, and a
    /// copy of the part (no solve).
    pub fn of(
        line: &Line,
        index: &LineIndex,
        sections: &BTreeSet<String>,
        jumpers: &BTreeSet<String>,
    ) -> Option<Self> {
        Self::of_joined(line, index, sections, jumpers, &Joined::of(line, index))
    }

    /// [`WorkedPart::of`], with what is solved together in `line` known
    /// (`joined`, of the same line).
    pub fn of_joined(
        line: &Line,
        index: &LineIndex,
        sections: &BTreeSet<String>,
        jumpers: &BTreeSet<String>,
        joined: &Joined,
    ) -> Option<Self> {
        let n = line.sections.len();
        let Joined {
            ends,
            root,
            pulled,
            taut,
        } = joined;
        let start = line
            .sections
            .iter()
            .enumerate()
            .filter(|(_, s)| sections.contains(&s.id))
            .map(|(k, _)| k)
            .chain(
                line.jumpers
                    .iter()
                    .zip(ends)
                    .filter(|(j, _)| jumpers.contains(&j.id))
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
        let part = ohl_line::parameters::SetPart::from_exact(line, index, exact)?;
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

/// What solves a line's sections together, whatever is wanted of it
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
        let ends = jumper_ends(line, index);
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
            // depends on where the other is. What a section reads
            // ([`ohl_line::part::solve_reads`]) holds that tower since the
            // same day; joined all the same, so that a jumper shown has
            // both its ends exact.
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

/// Each jumper's sections in `line` (indexed by `index`): at its clamps, its
/// taps' hosts.
pub(crate) fn jumper_ends(line: &Line, index: &LineIndex) -> Vec<Vec<usize>> {
    let mut holding: HashMap<&SectionPoint, Vec<usize>> = HashMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        for p in &s.points {
            let at = holding.entry(p).or_default();
            if at.last() != Some(&k) {
                at.push(k);
            }
        }
    }
    line.jumpers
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
        .collect()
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
