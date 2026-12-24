// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What was chosen in OHL-Foundations' table for several structures to stand
//! on, taken as **one edit of the line**: one step to undo. Each structure is
//! looked at by itself, as the choice for one is ([`crate::stands_on::take`]):
//! where the line says something else by now, that structure stays as it is
//! and why is said, here and in the table.

use ohl_foundation_model::choice::{Choice, Choices, StandsOn};
use ohl_line::StructureFoundation;
use ohl_session::Command;
use ohl_structure_link::line_file::Answer;

use crate::app::Ready;
use crate::edit::Action;
use crate::structure_app::Report;

/// A structure that takes its choice.
struct Takes {
    id: String,
    says: StandsOn,
    stands_on: StructureFoundation,
}

impl Ready {
    /// Takes `all`, as far as the line does not say something newer; what came
    /// of each.
    ///
    /// Expected cost: that of an edit of so many structures in the
    /// Structures table.
    pub(crate) fn take_choices(&mut self, all: &Choices) -> Answer {
        let mut answer = Answer {
            made: all.made,
            ..Answer::default()
        };
        let (mut takes, mut commands) = (Vec::new(), Vec::new());
        for c in all.each() {
            match self.takes(&c) {
                Ok(None) => {
                    let taken = &mut self.structure_apps.taken;
                    taken.insert(c.structure.clone(), c.stands_on);
                    answer.taken.push(c.structure);
                }
                Ok(Some((stands_on, command))) => {
                    commands.push(command);
                    takes.push(Takes {
                        id: c.structure,
                        says: c.stands_on,
                        stands_on,
                    });
                }
                Err(e) => {
                    answer.refused.insert(c.structure, e);
                }
            }
        }
        let n = takes.len();
        if n > 0 {
            let what = match &takes[..] {
                [one] => format!("What {} stands on (OHL-Foundations)", one.id),
                _ => format!("What {n} structures stand on (OHL-Foundations)"),
            };
            let before: Vec<Option<Box<StructureFoundation>>> = (takes.iter())
                .map(|t| self.model.line.structure(&t.id)?.foundation.clone())
                .collect();
            let command = Command::Batch { commands };
            if self.perform(Action::Command { what, command }) {
                for (t, before) in takes.into_iter().zip(before) {
                    self.follow_in_window(&t.id, before.as_deref(), t.stands_on);
                    self.structure_apps.taken.insert(t.id.clone(), t.says);
                    answer.taken.push(t.id);
                }
            } else {
                let why = (self.status.clone()).map_or("the edit was not made".into(), |s| s.0);
                let refused = takes.into_iter().map(|t| (t.id, why.clone()));
                answer.refused.extend(refused);
            }
        }
        self.say(&answer);
        answer
    }

    /// What the line has to take for `c` (none: it says that already), or why
    /// it stays as it is.
    fn takes(&mut self, c: &Choice) -> Result<Option<(StructureFoundation, Command)>, String> {
        let last = self.structure_apps.taken.get(&c.structure);
        if let Some(now) = crate::stands_on::newer(&self.model, c, last) {
            return Err(format!(
                "the line says something else by now: {}",
                now.words()
            ));
        }
        let Some(t) = crate::stands_on::take(&self.model, &c.structure, c, last)? else {
            return Ok(None);
        };
        if self.model.off_the_routes(&t.command) {
            return Err(
                "it is on a route that is not worked on (Versions \u{203a} Working \
                        on\u{2026}): nothing of it is changed"
                    .into(),
            );
        }
        Ok(Some((t.stands_on, t.command)))
    }

    /// The status, and in a window what was not taken.
    fn say(&mut self, a: &Answer) {
        let some = |n: usize| match n {
            1 => "1 structure".to_owned(),
            n => format!("{n} structures"),
        };
        let taken = a.taken.len();
        let mut said = format!(
            "Foundation and ground from OHL-Foundations: {}",
            some(taken)
        );
        if !a.refused.is_empty() {
            said += &format!(", not for {}", some(a.refused.len()));
        }
        log::info!("{said}");
        self.status = Some((said, taken == 0));
        if a.refused.is_empty() {
            return;
        }
        let lines: Vec<String> = (a.refused.iter())
            .map(|(id, why)| format!("{id}: {why}"))
            .collect();
        self.structure_apps.reports.push(Report {
            title: "What these structures stand on was not changed".into(),
            text: format!(
                "Chosen in the table of OHL-Foundations, and the line stays as it is for \
                 these:\n\n{}\n\nTo have the choice all the same, use it again in the table, which \
                 shows what the line says now.",
                lines.join("\n")
            ),
            error: false,
        });
    }
}
