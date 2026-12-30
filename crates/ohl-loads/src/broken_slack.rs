// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Sections with a **broken wire** whose other spans hang so slack that their
//! solve can have lost some of its wire (2026-12-30). How much wire they hold
//! after the break is not known, so it is not looked for
//! ([`crate::implausible::not_looked_at`]); the loads stand, and it is said in
//! the notes of the case.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::Line;
use ohl_line::solve::SectionShape;

/// How [`BrokenSlack::note`] begins.
pub const MARK: &str = "NOT ON THE SAFE SIDE for the loads of the sections below: a wire is \
                        broken in this case, and whether the solve lost some of their wire is not \
                        looked at";

/// The span of a section that hangs the most of its length.
#[derive(Debug, Clone, PartialEq)]
struct Deepest {
    /// Which, from 0.
    span: usize,
    /// How far it hangs and how long it is, m.
    hangs: [f64; 2],
    /// The section's structures.
    structures: BTreeSet<String>,
}

/// Those sections of a case, by their ids.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrokenSlack(BTreeMap<String, Deepest>);

impl BrokenSlack {
    /// Those of `line` in one solve of its sections, `shapes`.
    ///
    /// Expected cost: a pass over the points of the sections with a broken
    /// wire.
    pub(crate) fn add<'a>(&mut self, line: &Line, shapes: impl Iterator<Item = &'a SectionShape>) {
        for shape in shapes.filter(|s| !s.broken_spans.is_empty()) {
            let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
                continue;
            };
            for (span, hangs) in crate::implausible::not_looked_at(line, section, shape) {
                let structures = section.points.iter().map(|p| p.structure.clone());
                let one = Deepest {
                    span,
                    hangs,
                    structures: structures.collect(),
                };
                self.put(&section.id, one);
            }
        }
    }

    fn put(&mut self, section: &str, one: Deepest) {
        let share = |d: &Deepest| d.hangs[0] / d.hangs[1];
        match self.0.get_mut(section) {
            Some(d) if share(d) >= share(&one) => {}
            Some(d) => *d = one,
            None => {
                self.0.insert(section.to_owned(), one);
            }
        }
    }

    /// Those of another solve too.
    pub fn merge(&mut self, other: &Self) {
        for (section, d) in &other.0 {
            self.put(section, d.clone());
        }
    }

    /// Only those at the structures `keep` holds for.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|_, d| d.structures.iter().any(|s| keep(s)));
    }

    /// Those at `structure`.
    pub fn at(&self, structure: &str) -> Self {
        let mut here = self.clone();
        here.retain(|s| s == structure);
        here
    }

    /// In words (none: no such section).
    pub fn note(&self) -> Option<String> {
        let one = |(id, d): (&String, &Deepest)| {
            let [far, long] = d.hangs;
            format!(
                "{id} (span {}: {far:.0} m deep, {long:.0} m long)",
                d.span + 1
            )
        };
        let named: Vec<String> = self.0.iter().map(one).collect();
        (!named.is_empty()).then(|| {
            format!(
                "{MARK}. Left out: that check, for a section that rolls over its suspension \
                 clamps and has another span hanging by more than a tenth of its length: so slack \
                 a wire can be solved shorter than it was strung. Unsafe: with less wire the \
                 spans hang higher and weigh less on their structures, so the loads can be larger \
                 than computed. Safe: Calculation options › Sections in the blocks › Simplified \
                 (equal H), which loses none, or a tighter wire. {}",
                crate::jumper_notes::list(named)
            )
        })
    }
}

/// Whether `text` is a [`BrokenSlack::note`].
pub fn is_note(text: &str) -> bool {
    text.starts_with(MARK)
}
