// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The rights follow what they name ([`ohl_session::rights_renamed`]): an
//! edit of the main branch that renames a pylon or a route moves the
//! assignments and the route's settings naming it, in the edit's own unit
//! of work and before anything of it is told to anyone. Where an edit does
//! not say what became what (a merge, a roll-back, one deleted and one
//! made), what restricts comes on both; a role left on an id that is
//! another object's now ends.
//!
//! Expected cost: nothing for an edit that makes and deletes no object;
//! else what it changed compared, for an undo two rows read of the log.

use ohl_session::rights::RightsData;
use ohl_session::rights_renamed::{Edit, Renames, Steps};
use ohl_session::versions::MAIN;
use ohl_session::{Applied, Held, Kind};

use super::{Instant, NetHost, keep, nr};
use crate::Op;

/// What is kept while an edit is carried out.
#[derive(Default)]
pub(super) struct Following {
    /// What it did to the ids.
    renamed: Renames,
    /// The rights as they were, once they followed.
    before: Option<RightsData>,
}

impl NetHost {
    /// Keeps what `op` on project line `line` of model `code`, carried out
    /// (`applied`; `held`: what it replaced), renamed on main.
    pub(super) fn note_renamed(
        &mut self,
        (code, line): (&str, &str),
        op: &Op,
        applied: Option<&Applied>,
        held: &Held,
    ) -> Result<(), String> {
        let started = Instant::now();
        self.follow = Following::default();
        self.follow.renamed = self.renamed_by((code, line), op, applied, held)?;
        keep(
            &mut self.stats.follow_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
        Ok(())
    }

    fn renamed_by(
        &self,
        (code, line): (&str, &str),
        op: &Op,
        applied: Option<&Applied>,
        held: &Held,
    ) -> Result<Renames, String> {
        let nothing = || Ok(Renames::default());
        let reverses = matches!(op, Op::Undo | Op::Redo | Op::Rollback { .. });
        let edit = reverses || matches!(op, Op::Do { .. } | Op::RollbackAfter { .. });
        if edit && line != MAIN {
            return nothing();
        }
        let Some(m) = self.models.get(code) else {
            return nothing();
        };
        if !m.session.came_or_went(held, MAIN) {
            return nothing();
        }
        let steps;
        let of = match (op, applied) {
            (Op::Do { command }, _) => {
                steps = Steps::of(command);
                Edit::Done {
                    steps: &steps,
                    again: false,
                }
            }
            (_, Some(a)) if reverses => {
                let kept = (self.net.reversed_op(code, a.seq)).map_err(|e| e.to_string())?;
                let of = kept.and_then(|(op, back)| Some((serde_json::from_str(&op).ok()?, back)));
                match of {
                    Some((Op::Do { command }, back)) => {
                        steps = Steps::of(&command);
                        match back {
                            true => Edit::TakenBack(&steps),
                            false => Edit::Done {
                                steps: &steps,
                                again: true,
                            },
                        }
                    }
                    _ => Edit::BroughtBack,
                }
            }
            (Op::RollbackAfter { .. } | Op::RollBackLine { .. } | Op::Revert { .. }, _) => {
                Edit::BroughtBack
            }
            _ if reverses => Edit::BroughtBack,
            _ => Edit::Merged,
        };
        let named = self.rights.named_on(code);
        if named.is_empty() {
            return nothing();
        }
        let changed = m
            .session
            .changed_by(held, MAIN)
            .map_err(|e| e.to_string())?;
        Ok(changed.renames(&of, &named))
    }

    /// The rights follow what `user`'s edit of model `code` renamed
    /// ([`NetHost::note_renamed`]): in the database, in its unit of work,
    /// and here.
    pub(super) fn rights_follow(&mut self, user: &str, code: &str) -> Result<(), String> {
        let renamed = std::mem::take(&mut self.follow.renamed);
        let Some(m) = self.models.get(code).filter(|_| !renamed.is_empty()) else {
            return Ok(());
        };
        let s = &m.session;
        let there = |k: Kind, id: &str| s.line_object_value(MAIN, k, id).is_some();
        let followed = (self.net)
            .rights_follow(user, code, self.rights.rev, &renamed, &there)
            .map_err(|e| e.to_string())?;
        if let Some(data) = followed {
            let before = std::mem::replace(&mut self.rights, data);
            self.follow.before = Some(before);
            self.rights_moved();
        }
        Ok(())
    }

    /// The rights as they were, after an edit they followed was not kept.
    pub(super) fn follow_put_back(&mut self) {
        if let Some(before) = self.follow.before.take() {
            self.rights = before;
            self.rights_moved();
        }
    }

    /// What is made of the rights, made again when next asked.
    fn rights_moved(&mut self) {
        self.compiled_mut().clear();
        *(self.guarded.write()).unwrap_or_else(std::sync::PoisonError::into_inner) =
            nr::guarded_of(&self.rights);
    }
}
