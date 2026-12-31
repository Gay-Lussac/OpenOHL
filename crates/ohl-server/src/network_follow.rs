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

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ohl_session::rights::{RightsData, UserRights};
use ohl_session::rights_renamed::{Edit, Renames, Steps};
use ohl_session::routes_moved::RoutesMoved;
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
    /// What it did to main's routes: the library pins and the working sets
    /// follow.
    routes: RoutesMoved,
    /// The library releases of deleted routes that new ones of their ids do
    /// not take: route → kind → release.
    aside: RoutePins,
}

/// Route → library kind → release.
type RoutePins = BTreeMap<String, BTreeMap<String, String>>;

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

    /// The routes' library pins and the saved working sets follow what
    /// `user`'s edit `op`, carried out as `applied`, did to the routes of
    /// main, in the edit's unit of work.
    pub(super) fn lists_follow(
        &mut self,
        (user, code, line): (&str, &str, &str),
        op: &Op,
        applied: Option<&Applied>,
    ) -> Result<(), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        let (Some(a), Some(m)) = (applied.filter(|_| line == MAIN), self.models.get(code)) else {
            return Ok(());
        };
        let Some(mut moved) = m.session.routes_that_moved(a.seq).cloned() else {
            return Ok(());
        };
        // What is taken back or done again tells what became what itself.
        if matches!(op, Op::Undo | Op::Redo | Op::Rollback { .. })
            && let Some((of, back)) = self.net.reversed_op(code, a.seq).map_err(e)?
            && let Ok(Op::Do { command }) = serde_json::from_str(&of)
        {
            let steps = Steps::of(&command);
            let told = (steps.told())
                .filter(|((k, _), _)| *k == Kind::Route)
                .map(|((_, from), to)| if back { (to, from) } else { (from, to) })
                .filter(|(_, to)| (m.session.line_object_value(MAIN, Kind::Route, to)).is_some());
            let told: BTreeMap<String, String> = told.collect();
            let onto: BTreeSet<String> = told.values().cloned().collect();
            moved.renamed.retain(|_, to| !onto.contains(to));
            moved.renamed.extend(told);
            let landed: BTreeSet<String> = moved.renamed.values().cloned().collect();
            moved.came.retain(|r| !landed.contains(r));
            if !back {
                moved.new = moved.came.clone();
            }
        }
        self.follow.aside = (self.net)
            .route_pins_follow(user, code, a.seq, &moved)
            .map_err(e)?;
        if moved.renames() {
            // (By the rights that followed already.)
            let mut of: BTreeMap<String, Arc<UserRights>> = BTreeMap::new();
            for o in self.net.working_set_owners(code).map_err(e)? {
                let rights = self.rights_of(&o);
                of.insert(o, rights);
            }
            let sees = |owner: &str, route: &str| {
                (of.get(owner)).is_some_and(|r| self.route_seen_at(r, code, route))
            };
            (self.net)
                .working_sets_follow(code, &moved, &sees)
                .map_err(e)?;
            self.follow.routes = moved;
        }
        Ok(())
    }

    /// What the asker of the edit just kept on model `code` is told of the
    /// library releases a new route does not take: of the kinds they may
    /// see.
    pub(super) fn aside_words(&mut self, code: &str, rights: &UserRights) -> Option<String> {
        let aside = std::mem::take(&mut self.follow.aside);
        let said: Vec<String> = (aside.into_iter())
            .filter_map(|(route, mut pins)| {
                pins.retain(|k, _| super::admin_pins::sees_kind(rights, code, k));
                (!pins.is_empty()).then(|| {
                    format!(
                        "Route {route} is a new route: the library releases of its own that a \
                         deleted route {route} had ({}) are not taken over",
                        crate::lost_entries::in_words(&pins)
                    )
                })
            })
            .collect();
        (!said.is_empty()).then(|| said.join(". "))
    }

    /// The working sets open on model `code` follow the routes renamed by
    /// the edit just kept, each where its user may see the new id: the
    /// clients whose set did.
    pub(super) fn open_sets_follow(&mut self, code: &str) -> BTreeSet<u64> {
        let moved = std::mem::take(&mut self.follow.routes);
        let mut out = BTreeSet::new();
        if !moved.renames() {
            return out;
        }
        let ids: Vec<u64> = (self.clients.iter())
            .filter(|(_, c)| c.ws.as_ref().is_some_and(|w| w.spec.model == code))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            let rights = self.client_rights(id);
            let Some(mut picks) = (self.clients.get(&id))
                .and_then(|c| c.ws.as_ref())
                .map(|w| w.spec.picks.clone())
            else {
                continue;
            };
            let to = |r: &str| {
                let to = moved.renamed.get(r)?;
                (rights.as_ref())
                    .is_none_or(|rights| self.route_seen_at(rights, code, to))
                    .then(|| to.clone())
            };
            if ohl_session::working_set::picks_follow(&mut picks, &to)
                && let Some(w) = self.clients.get_mut(&id).and_then(|c| c.ws.as_mut())
            {
                w.spec.picks = picks;
                out.insert(id);
            }
        }
        out
    }

    /// The rights as they were, after an edit they followed was not kept.
    pub(super) fn follow_put_back(&mut self) {
        self.follow.routes = RoutesMoved::default();
        self.follow.aside.clear();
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
