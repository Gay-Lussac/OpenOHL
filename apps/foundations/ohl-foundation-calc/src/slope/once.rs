// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Load cases with the same loads are searched once. The search knows of a
//! load case only what it puts on the feet, so the second one would give the
//! same to the last digit. The same means bit for bit: at every foot, and in the
//! parts from the structure's own weight. Nothing is left out because it looks
//! weaker: more load can hold a body as well as push it.

use std::collections::HashMap;

use ohl_foundation_model::loads::SupportLoads;
use serde::Serialize;

/// A load case with the loads of one before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SameLoads {
    /// Its name.
    pub case: String,
    /// The one it was searched with.
    pub as_in: String,
    /// Its number.
    #[serde(skip)]
    pub at: usize,
}

/// Which load case stands for which.
pub(super) struct Once {
    /// Per load case the first with the same loads: itself, where none is
    /// before it.
    first: Vec<usize>,
    /// How many each stands for, itself with them; 0: another one does.
    times: Vec<usize>,
}

impl Once {
    pub fn of(loads: &SupportLoads) -> Self {
        let mut seen: HashMap<Vec<u64>, usize> = HashMap::new();
        let first: Vec<usize> = (loads.cases.iter().enumerate())
            .map(|(k, c)| {
                let all = c.feet.iter().chain(&c.of_weight);
                let bits = all.flat_map(|l| l.force.into_iter().chain(l.moment));
                // (How many feet there are is the same in all of them, so
                // where the parts from the weight begin is too.)
                *seen.entry(bits.map(f64::to_bits).collect()).or_insert(k)
            })
            .collect();
        let mut times = vec![0; first.len()];
        first.iter().for_each(|k| times[*k] += 1);
        Self { first, times }
    }

    pub fn first(&self, case: usize) -> usize {
        self.first[case]
    }

    pub fn times(&self, case: usize) -> usize {
        self.times[case]
    }

    /// How many are searched.
    pub fn different(&self) -> usize {
        self.times.iter().filter(|n| **n > 0).count()
    }

    pub fn named(&self, loads: &SupportLoads) -> Vec<SameLoads> {
        (self.first.iter().enumerate())
            .filter(|(k, first)| k != *first)
            .map(|(k, first)| SameLoads {
                case: loads.cases[k].title(),
                as_in: loads.cases[*first].title(),
                at: k,
            })
            .collect()
    }
}

/// How many of them are named in a note; the results file has all.
const NAMED: usize = 5;

/// In words, for the notes.
pub(super) fn said(same: &[SameLoads]) -> Option<String> {
    let names: Vec<String> = (same.iter().take(NAMED))
        .map(|s| format!("\"{}\" with \"{}\"", s.case, s.as_in))
        .collect();
    let more = match same.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!("; and {n} more"),
    };
    (!same.is_empty()).then(|| {
        format!(
            "load cases that put the same loads on every foot were searched once, their results are \
             the same: {}{more}",
            names.join("; ")
        )
    })
}
