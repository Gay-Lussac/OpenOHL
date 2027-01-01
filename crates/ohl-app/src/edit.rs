// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Editing the model through the project's session: every change is a
//! logged command ([`ohl_session::Command`]), undoable per user; after it
//! only the sections it touched are re-solved, in the weather cases shown
//! or asked for lately (the others solved again when next wanted).
//!
//! While a structure is dragged the change is previewed without the
//! session ([`Model::preview_move`]): the line is changed in memory and the
//! shown case re-solves the sections through the structure. Releasing
//! applies one command ([`Model::apply`]); cancelling goes back to the
//! session's line ([`Model::cancel_preview`]).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::time::Instant;

use ohl_line::{Line, Point};
use ohl_session::shared::{Seen, Stale};
use ohl_session::{Applied, Command, Impact, SessionError};

use crate::model::Model;

/// How long a weather case asked for by a view stays brought up to date
/// at once after an edit ([`Model::sync`]).
const KEEP_LIVE: std::time::Duration = std::time::Duration::from_secs(2);

/// An edit's report with the routes outside the working set it made out of
/// date, on a line of its own ([`crate::notices::plain`] keeps it in the
/// short sentence).
pub(crate) fn with_notice(report: String, notice: Option<String>) -> String {
    match notice {
        Some(n) => format!("{report}\n{n}"),
        None => report,
    }
}

/// Why an edit was not made.
#[derive(Debug, Clone, PartialEq)]
pub enum EditError {
    /// The model cannot be edited (a line file, no role…).
    ReadOnly(String),
    /// A deletion takes other objects with it: confirm to apply.
    NeedsConfirmation(Box<Impact>),
    /// The session refused the command (the line would not be valid…).
    Refused(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::ReadOnly(why) => write!(f, "read-only: {why}"),
            EditError::NeedsConfirmation(i) => write!(f, "{}", i.summary()),
            EditError::Refused(why) => write!(f, "{why}"),
        }
    }
}

impl From<SessionError> for EditError {
    fn from(e: SessionError) -> Self {
        match e {
            SessionError::NeedsConfirmation(i) => EditError::NeedsConfirmation(i),
            other => EditError::Refused(other.to_string()),
        }
    }
}

/// A route's results out of date ([`Model::out_of_date`]).
#[derive(Debug, Clone, PartialEq)]
pub struct OutOfDate {
    /// What changed.
    pub stale: Stale,
    /// Its mark as it is now.
    pub seen: MarkSeen,
}

/// A route's mark as somebody looked at it
/// ([`Model::mark_up_to_date`]).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MarkSeen {
    /// The mark everybody has: the server's.
    pub server: Option<Seen>,
    /// The project's own mark, not joined; joined on a network, the one
    /// of a check of this copy.
    pub here: Option<Seen>,
}

/// Where an edit's time went (O42; the last edit's in
/// [`Model::last_edit`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditTimes {
    /// The session applying the command (logged, validated locally).
    pub session: std::time::Duration,
    /// The session's line copied (the whole way only).
    pub copy: std::time::Duration,
    /// The structures resolved and the line validated: every structure
    /// and the whole line the whole way; in place the objects changed,
    /// taken into the line, and what refers to them.
    pub resolve: std::time::Duration,
    /// The weather cases set and the reference state checked.
    pub reference: std::time::Duration,
    /// The cases shown solved again.
    pub solve: std::time::Duration,
    /// The whole edit (the views after it not counted).
    pub total: std::time::Duration,
    /// Line objects taken in place.
    pub objects: usize,
    /// Why the line was made again whole (none: in place).
    pub whole: Option<String>,
}

impl Model {
    /// Whether the model can be edited now: not while the ground is still
    /// being made from the LiDAR points ([`Model::ground_waits`]; a
    /// structure placed then would not stand on it), nor while points are
    /// imported. An import cut off (its program closed) stops the checks,
    /// not the edits: its files may be gone.
    pub fn can_edit(&self) -> Result<(), String> {
        self.may_write()?;
        if self.import_cut_off() {
            return self.edits_wait().map_or(Ok(()), Err);
        }
        self.ground_waits().map_or(Ok(()), Err)
    }

    /// Whether the project can be written: what does not need the ground
    /// (the routes worked on, the branches).
    pub fn may_write(&self) -> Result<(), String> {
        self.editing.as_ref().map(|_| ()).map_err(Clone::clone)?;
        self.index_being_made().map_or(Ok(()), Err)
    }

    /// Whether undo and redo may be asked: an editor's, or a viewer's of
    /// their own notes and kept measurements (the session decides).
    pub fn may_undo(&self) -> bool {
        self.editing.is_ok() || self.viewer_session.is_some() || self.remote.is_some()
    }

    /// The session's line, structure types resolved (the whole way: the
    /// line copied, every structure resolved, validated whole); the time
    /// of each part into `times`.
    fn session_line(&self, times: &mut EditTimes) -> Result<Line, EditError> {
        // A read-only replica follows the server too.
        let t = Instant::now();
        let line = match (&self.editing, &self.viewer_session) {
            (Ok(e), _) => e.session.export(),
            (Err(_), Some(s)) => s.export(),
            (Err(why), None) => return Err(EditError::ReadOnly(why.clone())),
        };
        times.copy += t.elapsed();
        let t = Instant::now();
        let mut line = match &self.types {
            Some((s, i)) => line
                .resolve_with(s, i, Some(&self.resolve_cache))
                .map_err(|e| EditError::Refused(e.to_string()))?,
            None => line,
        };
        times.resolve += t.elapsed();
        let t = Instant::now();
        // The creep-stretch weather cases, for sections after creep or load.
        let cases: Vec<_> = self.cases.iter().map(|c| c.case.clone()).collect();
        line.set_weather_cases(&cases);
        // The reference state of the structures checked against the
        // libraries and cases now (plan of 2026-11-15, phase 5b): used
        // only when current.
        crate::structure_reference::check(self, &mut line);
        times.reference += t.elapsed();
        Ok(line)
    }

    /// [`Model::session_line`]'s weather cases and reference check on the
    /// model's own line (taken in place): the same calls.
    fn weather_and_reference(&mut self) {
        let cases: Vec<_> = self.cases.iter().map(|c| c.case.clone()).collect();
        self.line.set_weather_cases(&cases);
        if self.line.reference.is_none() && !self.line.has_foot_movements() {
            // (What the check does then: nothing.)
            return;
        }
        let folder = self.sections_folder();
        // The structures' part of the fingerprint as kept for the
        // libraries read ([`crate::structure_reference::check`]).
        let own = self
            .line
            .reference
            .as_ref()
            .is_some_and(|r| r.each_section)
            .then(|| crate::structure_reference::conditions(self));
        let mut part =
            crate::model::reference_part_for(&self.kept.reference_part, self.revisions.libraries);
        crate::structure_reference::check_kept(
            &mut self.line,
            &self.library,
            self.types.as_ref().map(|(t, _)| t),
            &folder,
            &cases,
            &mut part.1,
            own.as_ref(),
        );
    }

    /// The line kept in step with the session after `applied` (O42): the
    /// objects it changed taken in place when it can be (see
    /// [`crate::in_place`]), else the line made again whole (why: the
    /// first of the result). The line is as it was on an error.
    fn take_applied(
        &mut self,
        applied: &Applied,
        times: &mut EditTimes,
    ) -> Result<Option<String>, EditError> {
        let current = self.session().map(|s| s.current_line().to_owned());
        let current = current.as_ref();
        let why: Option<String> = if self.whole_line_edits {
            Some("every edit made whole (set)".into())
        } else if let Some(w) = crate::in_place::whole_reason(applied) {
            Some(w.into())
        } else {
            match (&self.in_step, current) {
                (Some(s), Some(c)) if s.version == self.line_version && &s.line == c => None,
                _ => Some("the line was made again since".into()),
            }
        };
        if why.is_none() {
            let t = Instant::now();
            let mut step = self.in_step.take().expect("in step");
            let stored = match (&self.editing, &self.viewer_session) {
                (Ok(e), _) => e.session.line(),
                (Err(_), Some(s)) => s.line(),
                (Err(why), None) => return Err(EditError::ReadOnly(why.clone())),
            };
            let (types, cache) = (self.types.as_ref(), &self.resolve_cache);
            let resolve = |s: &ohl_line::Structure| match types {
                Some((t, i)) => {
                    ohl_line::library::resolve_structure_in(stored, s, t, i, Some(cache))
                }
                None => Ok(s.clone()),
            };
            let result = crate::in_place::update(
                &mut self.line,
                &mut step,
                stored,
                applied,
                &resolve,
                types.is_some(),
            );
            times.resolve += t.elapsed();
            match result {
                Ok(u) => {
                    times.objects = u.objects;
                    // Structures gone: forgotten.
                    for (k, id) in &applied.objects {
                        if *k == ohl_session::Kind::Structure && stored.structure(id).is_none() {
                            self.resolve_cache.forget(id);
                        }
                    }
                    let t = Instant::now();
                    // The stored reference state, checked again (never the
                    // state a check before left: an undo may make it
                    // current again).
                    self.line.reference = stored.reference.clone();
                    self.line.feet_state = Default::default();
                    self.weather_and_reference();
                    times.reference += t.elapsed();
                    self.in_step = Some(step);
                    return Ok(None);
                }
                Err(crate::in_place::NotInPlace::Invalid(e)) => {
                    // As the whole way: refused, the line as it was; made
                    // again whole next time.
                    return Err(EditError::Refused(e.to_string()));
                }
                Err(crate::in_place::NotInPlace::Order(of)) => {
                    let why = format!("{} out of the session's order", of.field());
                    let line = self.session_line(times)?;
                    self.line = line.into();
                    return Ok(Some(why));
                }
            }
        }
        let line = self.session_line(times)?;
        self.line = line.into();
        Ok(why)
    }

    /// The line in step with the session at the line version now (made
    /// again whole, or taken in place: `kept_index`, its index kept).
    pub(crate) fn now_in_step(&mut self, kept_index: bool) {
        let index = self
            .in_step
            .take()
            .and_then(|s| s.index)
            .filter(|_| kept_index);
        self.in_step = self.session().map(|s| crate::in_place::InStep {
            index,
            ..crate::in_place::InStep::at(self.line_version, s.current_line())
        });
    }

    /// Every edit makes the line again whole (`true`; tests and
    /// measurements) or takes what it changed in place (the default).
    #[cfg(test)]
    pub fn set_whole_line_edits(&mut self, whole: bool) {
        self.whole_line_edits = whole;
    }

    /// Brings the model up to the session after `applied`: re-solves its
    /// dirty sections in every case. Returns a one-line report.
    pub(crate) fn sync(
        &mut self,
        what: &str,
        applied: Applied,
        started: Instant,
    ) -> Result<String, EditError> {
        let mut times = EditTimes {
            session: started.elapsed(),
            ..EditTimes::default()
        };
        // A drag let go (or anything done): background solves again.
        self.previewing = false;
        // (Library files changed come as library objects: read again
        // below, their hash taken again there.)
        // Points of the cloud changed: the points in memory follow, the
        // views read them again.
        if !applied.points.is_empty() {
            self.take_point_changes(&applied.points);
            let n: usize = applied.points.iter().map(|p| p.1.len()).sum();
            if n >= crate::lidar_edit::BACKGROUND {
                self.point_entries.insert(applied.seq, n);
            }
        }
        // Survey points of a surface changed (O37): the ground and the
        // targets made again from them.
        for (_, name) in applied
            .objects
            .iter()
            .filter(|(k, _)| *k == ohl_session::Kind::Surface)
        {
            if let Err(e) = self.take_survey_change(name) {
                log::warn!("survey points of {name} not read again: {e}");
            }
        }
        // A library file changed (an undo, a redo): its working copy and
        // the libraries read again, the line with them.
        if applied
            .objects
            .iter()
            .any(|(k, _)| *k == ohl_session::Kind::Library)
        {
            self.in_step = None;
            return self
                .refresh_project_libraries()
                .map(|m| format!("{what} (log entry {}): {m}", applied.seq))
                .map_err(EditError::Refused);
        }
        // What the line was (what decides what is solved again below).
        let creep_stretch = self.line.creep_stretch.clone();
        let bimetallic = self.line.bimetallic;
        let solver = self.line.solver;
        let condition_cases = self.line.condition_cases.clone();
        let reference_before = self.line.reference_in_use().cloned();
        // The reference setting itself (its case and state: Solve and keep,
        // Remove, their undo or redo), not its status.
        let reference_set_before = self.line.reference.clone();
        // The line in step with the session: in place, else whole. Out of
        // step after an error (made whole next time, as before).
        let whole = match self.take_applied(&applied, &mut times) {
            Ok(w) => w,
            Err(e) => {
                self.in_step = None;
                return Err(e);
            }
        };
        // Legs chosen one by one changed: the bodies drawn with them.
        self.bodies_with_legs();
        if cfg!(test) && whole.is_none() {
            // In place equals the whole way (every test's edit).
            let again = self.session_line(&mut EditTimes::default())?;
            assert!(
                again == *self.line,
                "{what}: the line kept in place differs from the line made again: {}",
                crate::in_place::first_difference(&self.line, &again)
            );
        }
        // Other creep-stretch weather cases (Project › Criteria › Creep-Stretch, or
        // its undo): every section after creep or load changes.
        // The bimetallic conductor model too; and the reference state in
        // use (another one, or none any more): every section.
        let reference_changed = self.line.reference_in_use() != reference_before.as_ref();
        let dirty: Vec<String> = if self.line.creep_stretch != creep_stretch
            || self.line.condition_cases != condition_cases
            || self.line.bimetallic != bimetallic
            || reference_changed
        {
            self.line.sections.iter().map(|s| s.id.clone()).collect()
        } else {
            applied.sections.clone()
        };
        // Whether a solution may change: sections, structures, jumpers,
        // spacers or the routes (the wind's side) changed, or the solver's
        // settings; else (a report, the structure loads chosen, …) the
        // solutions stay as they are.
        use ohl_session::Kind;
        let solving = !dirty.is_empty()
            || applied.objects.iter().any(|(k, _)| {
                matches!(
                    k,
                    Kind::Structure
                        | Kind::Section
                        | Kind::Jumper
                        | Kind::Spacer
                        | Kind::Route
                        | Kind::Alignment
                        | Kind::AlignmentPoint
                )
            })
            || self.line.solver != solver
            || reference_changed;
        // The cases the views asked for lately, shown or picked: at once;
        // the others not solved any more, solved again from the new line
        // when wanted (in the background, or by a check).
        //
        // The reference state in use set, removed, or its setting undone
        // or redone (Decision 2026-11-29: "maybe we should keep the
        // resolve to when it's actually needed and not at the moment we
        // click the solve and keep as we might have hundreds of cases"):
        // every section of every case changes, so none is solved here —
        // every case pending, each solved again from the new line when it
        // is needed: the cases the views draw in the background as they
        // ask for them ([`Model::want`], the 3D view saying so), any other
        // when shown, picked or asked for by a check, a table or a report
        // ([`Model::ensure_solved`]); no catch-up of the others.
        let reference_switched = reference_changed && self.line.reference != reference_set_before;
        let t = Instant::now();
        let live = self.live_cases();
        // The line as it is now: what is kept by its version (the routes'
        // objects, the part of it solved) is made of it.
        self.line_version += 1;
        self.now_in_step(whole.is_none());
        let (mut solved, mut deferred) = (0, 0);
        if solving {
            // On the routes worked on ([`Model::worked_part`]), but for a
            // case something shown asks whole ([`Model::want_whole`]).
            // On a large line, on what the views have shown
            // ([`crate::view_solves`]).
            let part = self.worked_part();
            let by_view = self.by_view();
            let now = Instant::now();
            for k in 0..self.cases.len() {
                let c = &mut self.cases[k];
                if live.contains(&k) && !reference_switched {
                    let whole = c.ready
                        && self
                            .whole_wanted
                            .get(&k)
                            .is_some_and(|t| now.duration_since(*t) < KEEP_LIVE);
                    if by_view && !whole {
                        if c.answered() {
                            solved += self.edited_in_view(k, &dirty);
                        }
                        continue;
                    }
                    let part = part.clone().filter(|_| !whole);
                    solved += c.update_on(&self.line, &self.library, &dirty, part);
                } else if c.answered() {
                    *c = crate::model::Solved::pending(c.case.clone()).into();
                    deferred += 1;
                }
            }
            // Solves under way started from the line before: dropped
            // when they arrive ([`Model::poll_solved`], the line's
            // version), the cases asked for again.
            self.edited_at = if reference_switched {
                // Not even the cases an edit before left: solved when
                // needed.
                None
            } else {
                // The few shown just before in the background once the
                // edits have settled; every other case when it is needed
                // (decided 2026-11-29, [`Model::catch_up`]).
                Some(Instant::now())
            };
        } else if let Some(part) = self.worked_part() {
            for c in &mut self.cases {
                c.adopt(&part);
            }
        }
        // (A solution for the views keeps its part: nothing a solve reads
        // changed, so it is brought to the line as it is now at the next
        // solve.)
        times.solve = t.elapsed();
        times.total = started.elapsed();
        let how = match &whole {
            None => String::new(),
            Some(why) => format!("; the line made again whole: {why}"),
        };
        times.whole = whole;
        self.last_edit = times;
        if reference_switched && solving {
            return Ok(format!(
                "{what} (log entry {}): the structures' reference state in use changed — every \
                 weather case solved again when it is needed ({deferred} to solve; the cases \
                 drawn now, in the background) in {:.0?}{how}",
                applied.seq,
                started.elapsed()
            ));
        }
        Ok(format!(
            "{what} (log entry {}): {} sections touched, {solved} re-solved over {} weather cases \
             ({deferred} others to solve again when wanted) in {:.0?}{how}",
            applied.seq,
            applied.sections.len(),
            self.cases.len() - deferred,
            started.elapsed()
        ))
    }

    /// The weather cases kept up to date at once after an edit: those
    /// shown (the main views, the sections' own, the selection's) and
    /// those a view asked for in the last [`KEEP_LIVE`]; the others are
    /// solved again when wanted (shown, or asked for by a check:
    /// [`Model::ensure_solved`]; the few shown just before in the
    /// background, [`Model::catch_up`]).
    pub(crate) fn live_cases(&self) -> std::collections::BTreeSet<usize> {
        let now = Instant::now();
        self.shown_cases
            .iter()
            .copied()
            .chain(self.display_cases().values().flatten().copied())
            .chain(self.selection_case.filter(|k| *k < self.cases.len()))
            .chain(
                self.recently_wanted
                    .iter()
                    .filter(|(_, t)| now.duration_since(**t) < KEEP_LIVE)
                    .map(|(k, _)| *k),
            )
            .collect()
    }

    /// Applies a command as the editing user.
    pub fn apply(&mut self, what: &str, command: Command) -> Result<String, EditError> {
        // (A drag ends with a command, done or refused.)
        self.previewing = false;
        if self.remote.is_some() {
            return self.remote_request(what, ohl_server::Op::Do { command });
        }
        if let Some(why) = self.index_being_made() {
            return Err(EditError::Refused(why));
        }
        let started = Instant::now();
        let viewer = ohl_session::annotations::only(&command);
        // On a branch over routes, what it covers but is not ticked
        // (elsewhere the working set says it, in the session).
        if !viewer && let Some(e) = self.unticked_refusal(&command) {
            let said = self.in_ticks_words(&e.to_string(), true);
            self.ask_routes(what, &command, &said);
            return Err(EditError::Refused(said));
        }
        // Kept to ask about, where a working set may refuse it.
        let kept = (!viewer && self.working_set().is_some()).then(|| command.clone());
        let (session, user) = self.session_as(viewer)?;
        let applied = match session.apply(&user, command) {
            Ok(a) => a,
            Err(e) => {
                if !matches!(e, ohl_session::SessionError::Refused(_)) {
                    return Err(e.into());
                }
                let said = self.in_ticks_words(&e.to_string(), false);
                if let Some(c) = &kept {
                    self.ask_routes(what, c, &said);
                }
                return Err(EditError::Refused(said));
            }
        };
        let notice = applied.notice.clone();
        self.sync(what, applied, started)
            .map(|m| with_notice(m, notice))
    }

    /// The routes the user edits (towers shared by several routes, phase
    /// 8; none: every route, as a project without a working set).
    pub fn working_set(&self) -> Option<std::collections::BTreeSet<String>> {
        let e = self.editing.as_ref().ok()?;
        e.session.working_set(&e.user).cloned()
    }

    /// Gives the user the working set `routes` (none: every route).
    pub fn set_working_set(
        &mut self,
        routes: Option<std::collections::BTreeSet<String>>,
    ) -> Result<(), EditError> {
        // (Else the window would wait for the file.)
        if let Some(why) = self.index_being_made() {
            return Err(EditError::Refused(why));
        }
        let e = self
            .editing
            .as_mut()
            .map_err(|why| EditError::ReadOnly(why.clone()))?;
        let user = e.user.clone();
        e.session.set_working_set(&user, routes)?;
        // (The ticks are it again when Working on… gives both:
        // `Model::put_ticks`.)
        self.ticks_edit = false;
        Ok(())
    }

    /// The routes whose results are out of date (a change of a tower they
    /// share made by a user without them in the working set), and why.
    pub fn stale_routes(&self) -> BTreeMap<String, Stale> {
        self.out_of_date()
            .into_iter()
            .map(|(r, o)| (r, o.stale))
            .collect()
    }

    /// [`Model::stale_routes`], each with its mark as it is now. A copy of
    /// a network's working set: the marks its server told it, and its own
    /// (a check on the network gone stale).
    pub fn out_of_date(&self) -> BTreeMap<String, OutOfDate> {
        let Ok(e) = &self.editing else {
            return BTreeMap::new();
        };
        let own = e.session.stale_routes().unwrap_or_default();
        let network = self.remote.as_ref().is_some_and(|r| r.network.is_some());
        let shared = self.remote.is_some() && !network;
        let mut out: BTreeMap<String, OutOfDate> = own
            .into_iter()
            .map(|(route, stale)| {
                let mut seen = MarkSeen::default();
                *(if shared {
                    &mut seen.server
                } else {
                    &mut seen.here
                }) = Some(stale.seen());
                (route, OutOfDate { stale, seen })
            })
            .collect();
        if network {
            let mut told = ohl_server::client::out_of_date(&e.session);
            // (Entries missing are no change to look at: said apart,
            // `Model::lost_entries`.)
            ohl_server::lost_entries::taken_from(&mut told);
            for (route, told) in told {
                let server = Some(told.seen());
                match out.entry(route) {
                    Entry::Vacant(v) => {
                        let seen = MarkSeen { server, here: None };
                        v.insert(OutOfDate { stale: told, seen });
                    }
                    Entry::Occupied(mut o) => {
                        let o = o.get_mut();
                        o.seen.server = server;
                        o.stale.count = o.stale.count.saturating_add(told.count);
                        o.stale.since = o.stale.since.min(told.since);
                        o.stale.notices.extend(told.notices);
                        o.stale.notices.sort_by_key(|n| n.seq);
                    }
                }
            }
        }
        out
    }

    /// Marks route `route`'s results up to date, as they were `seen`:
    /// joined, on the server for everybody; else (and a copy's own mark)
    /// in this project. Refused when it was changed again since.
    pub fn mark_up_to_date(&mut self, route: &str, seen: &MarkSeen) -> Result<(), EditError> {
        let now = self
            .out_of_date()
            .get(route)
            .map(|o| o.seen)
            .unwrap_or_default();
        // (Gone meanwhile: somebody else marked it.)
        if let (Some(seen), Some(_)) = (seen.server, now.server) {
            let op = ohl_server::Op::MarkUpToDate {
                route: route.to_owned(),
                seen,
            };
            self.project_op("route marked up to date", op)?;
        }
        if let (Some(seen), Some(now)) = (seen.here, now.here) {
            if seen != now {
                return Err(EditError::Refused(format!(
                    "route {route} was changed again since you looked: check it again, then mark it"
                )));
            }
            let e = self
                .editing
                .as_ref()
                .map_err(|why| EditError::ReadOnly(why.clone()))?;
            match e.session.clear_stale(&e.user, route) {
                Err(e @ ohl_session::SessionError::Refused(_)) => {
                    return Err(EditError::Refused(
                        self.in_ticks_words(&e.to_string(), false),
                    ));
                }
                done => done?,
            }
        }
        Ok(())
    }

    /// The session edited and the user editing it — for `viewer` work
    /// (notes and kept measurements, undo and redo), a viewer's session
    /// too: the session lets a viewer change their own annotations only
    /// (decided 2026-11-14).
    fn session_as(
        &mut self,
        viewer: bool,
    ) -> Result<(&mut ohl_session::Session, String), EditError> {
        let name = self.user_name();
        match (&mut self.editing, &mut self.viewer_session) {
            (Ok(e), _) => Ok((&mut e.session, e.user.clone())),
            (Err(_), Some(s)) if viewer => Ok((s, name)),
            (Err(why), _) => Err(EditError::ReadOnly(why.clone())),
        }
    }

    /// A viewer's undo or redo refused: read-only, with the session's
    /// reason (nothing of theirs to take back, or not a note).
    fn viewer_refusal(&self, e: ohl_session::SessionError) -> EditError {
        match &self.editing {
            Err(why) => EditError::ReadOnly(format!("{why}: {e}")),
            Ok(_) => e.into(),
        }
    }

    /// Undoes the user's last command.
    pub fn undo(&mut self) -> Result<String, EditError> {
        if self.remote.is_some() {
            return self.remote_request("undo", ohl_server::Op::Undo);
        }
        if let Some(why) = self.index_being_made() {
            return Err(EditError::Refused(why));
        }
        let started = Instant::now();
        // (As [`Model::apply`]: what a route not ticked holds stays.)
        if let Some(e) = self.unticked_reversal(false) {
            return Err(EditError::Refused(
                self.in_ticks_words(&e.to_string(), true),
            ));
        }
        let (session, user) = self.session_as(true)?;
        let applied = session.undo(&user);
        let applied = applied.map_err(|e| self.viewer_refusal(e))?;
        let notice = applied.notice.clone();
        self.sync("undo", applied, started)
            .map(|m| with_notice(m, notice))
    }

    /// Redoes the user's last undo.
    pub fn redo(&mut self) -> Result<String, EditError> {
        if self.remote.is_some() {
            return self.remote_request("redo", ohl_server::Op::Redo);
        }
        if let Some(why) = self.index_being_made() {
            return Err(EditError::Refused(why));
        }
        let started = Instant::now();
        // (As [`Model::apply`]: what a route not ticked holds stays.)
        if let Some(e) = self.unticked_reversal(true) {
            return Err(EditError::Refused(
                self.in_ticks_words(&e.to_string(), true),
            ));
        }
        let (session, user) = self.session_as(true)?;
        let applied = session.redo(&user);
        let applied = applied.map_err(|e| self.viewer_refusal(e))?;
        let notice = applied.notice.clone();
        self.sync("redo", applied, started)
            .map(|m| with_notice(m, notice))
    }

    /// The sections through structure `id`.
    fn sections_through(&self, id: &str) -> Vec<String> {
        self.line
            .sections
            .iter()
            .filter(|s| s.points.iter().any(|p| p.structure == id))
            .map(|s| s.id.clone())
            .collect()
    }

    /// Previews structure `id` at `position` in case `case` (no command
    /// yet): only the sections through it are re-solved.
    pub fn preview_move(&mut self, case: usize, id: &str, position: Point) {
        let Some(k) = self.line.structures.iter().position(|s| s.id == id) else {
            return;
        };
        // (What the routes hold, as it was before the drag: made now when
        // it is not kept yet.)
        self.worked_part();
        let before = self.line_version;
        self.line.structures[k] = self.line.structures[k].moved_to(position);
        // The reference state no longer matches the line until let go
        // (checked again then).
        self.line.reference_stale("a structure being moved");
        // Still in step but for this structure (taken from the session at
        // the next edit or when cancelled).
        if let Some(s) = &mut self.in_step
            && s.version == self.line_version
        {
            s.previewed.insert(id.to_owned());
            s.version += 1;
        }
        self.line_version += 1;
        self.carry_through_preview(before, id);
        self.previewing = true;
        let dirty = self.sections_through(id);
        if self.moved_in_view(case, id, &dirty) {
            return;
        }
        let part = self.worked_part();
        if let Some(c) = self.cases.get_mut(case) {
            c.update_on(&self.line, &self.library, &dirty, part);
        }
    }

    /// Ends a preview without a command: back to the session's line.
    pub fn cancel_preview(&mut self, case: usize, id: &str) {
        self.previewing = false;
        let dirty = self.sections_through(id);
        // The structure previewed taken from the session again (in place;
        // whole when out of step).
        let nothing = Applied {
            seq: 0,
            objects: Vec::new(),
            sections: Vec::new(),
            points: Vec::new(),
            notice: None,
            whole: false,
        };
        let Ok(whole) = self.take_applied(&nothing, &mut EditTimes::default()) else {
            self.in_step = None;
            return;
        };
        self.line_version += 1;
        self.now_in_step(whole.is_none());
        if self.moved_in_view(case, id, &dirty) {
            return;
        }
        let part = self.worked_part();
        if let Some(c) = self.cases.get_mut(case) {
            c.update_on(&self.line, &self.library, &dirty, part);
        }
    }

    /// The project's line as stored (structure types not resolved), when
    /// it can be edited.
    pub fn stored_line(&self) -> Option<&Line> {
        self.editing.as_ref().ok().map(|e| e.session.line())
    }

    /// Where `ray` meets the ground there, no piece of it made on the way,
    /// and whether that is certain: where [`GroundRay::meets`] says, to the
    /// bit (2026-12-21: every move of the crosshair high over a country
    /// made the pieces under 20 km of the ray, up to 3.9 s in one frame).
    /// Not certain where it crossed pieces not made yet: the point is then
    /// on the ground there behind them, or none where it meets none.
    pub fn ground_hit_there(&self, ray: &GroundRay) -> (Option<[f64; 3]>, bool) {
        let g = self.ground.as_deref();
        let certain = std::cell::Cell::new(true);
        let on = |x: f64, y: f64| {
            let (z, sure) = g.map_or((None, true), |g| g.height_there(x, y));
            certain.set(certain.get() && sure);
            z
        };
        let at = match g {
            Some(_) => ray_meets(&on, ray.from, ray.along).filter(|p| ray.shows(*p)),
            None => ray.level(),
        };
        (at, certain.get())
    }

    /// The ground under (x, y), if there is ground there.
    pub fn ground_at(&self, x: f64, y: f64) -> Option<f64> {
        self.ground.as_ref().and_then(|g| g.height(x, y))
    }
}

/// Where the ray from `a` along unit direction `d` first meets the ground
/// `g` ([`ray_meets`]), else the horizontal plane through `fallback_z` (when
/// the ray goes down to it). For the view's own use (turning about the
/// cursor) on the ground drawn ([`Model::ground_drawn`]), so that no piece
/// of a ground made in pieces is made on the way (before: every one the ray
/// crossed, at a move of the mouse, 2026-12-18).
pub fn ground_hit_on(
    g: Option<&ohl_terrain::Terrain>,
    a: [f64; 3],
    d: [f64; 3],
    fallback_z: f64,
) -> Option<[f64; 3]> {
    g.and_then(|g| ray_meets(&|x, y| g.height(x, y), a, d))
        .or_else(|| plane_hit(a, d, fallback_z))
}

/// The ray of a click in a 3D view, for the ground under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundRay {
    /// The eye.
    pub from: [f64; 3],
    /// Its direction (unit).
    pub along: [f64; 3],
    /// The height of the horizontal plane taken where the project has no
    /// ground ([`GroundRay::level`]).
    pub fallback_z: f64,
    /// A cut's panel: only ground within its slab.
    pub clip: Option<ohl_render::Clip>,
}

impl GroundRay {
    fn shows(&self, p: [f64; 3]) -> bool {
        self.clip.is_none_or(|c| c.contains(p))
    }

    /// Where it meets the ground `g` ([`ray_meets`]), its pieces made on
    /// the way; none once `given_up` says so, and none where it meets no
    /// ground (2026-12-21: before, the point at the height of what the view
    /// looks at, a height and a distance wrong without a word). Without any
    /// ground in the project (`g` none): [`GroundRay::level`].
    pub fn meets(
        &self,
        g: Option<&ohl_terrain::Terrain>,
        given_up: &dyn Fn() -> bool,
    ) -> Option<[f64; 3]> {
        let Some(g) = g else {
            return self.level();
        };
        let on = |x: f64, y: f64| (!given_up()).then(|| g.height(x, y)).flatten();
        ray_meets(&on, self.from, self.along).filter(|p| self.shows(*p))
    }

    /// Its point at the height of what the view looks at: the click's in a
    /// project without any ground, and what the drafting tools place where
    /// there is none (said).
    pub fn level(&self) -> Option<[f64; 3]> {
        plane_hit(self.from, self.along, self.fallback_z).filter(|p| self.shows(*p))
    }
}

/// No ground lies higher, m: a ray above it is not asked about (from high
/// over a country no piece of the ground is made for it).
const HIGHEST_GROUND: f64 = 9_000.0;

/// No ground lies lower, m: a ray going down is followed no further.
const LOWEST_GROUND: f64 = -500.0;

/// How far a ray is followed below [`HIGHEST_GROUND`] (or from the eye, when
/// it is lower), m: one going down (some 9° or more below the horizon
/// reach the lowest ground from any height), and one that does not.
const FOLLOWED_DOWN: f64 = 60_000.0;
const FOLLOWED_UP: f64 = 20_000.0;

/// The longest step of a ray, m.
const LONGEST_STEP: f64 = 50.0;

/// How far below the edge of the ground a ray may pass for its point to be
/// on that edge, m: farther below, it came down where there is no ground and
/// is under it (no point: the ground there is not what is clicked).
const UNDER_THE_EDGE: f64 = 1.0;

/// Where the ray from `a` along unit direction `d` meets the horizontal
/// plane through `z` (when it goes down to it).
fn plane_hit(a: [f64; 3], d: [f64; 3], z: f64) -> Option<[f64; 3]> {
    let t = (z - a[2]) / d[2];
    (d[2] < -1e-9).then(|| [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]])
}

/// Where the ray from `a` along unit direction `d` first meets the ground
/// of height `ground_at`: followed from the eye, however high, down to the
/// ground (2026-12-21; before no farther than 20 km from the eye, so from
/// higher no ground was found at all).
fn ray_meets(
    ground_at: &dyn Fn(f64, f64) -> Option<f64>,
    a: [f64; 3],
    d: [f64; 3],
) -> Option<[f64; 3]> {
    let at = |t: f64| [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
    let below = |t: f64| {
        let p = at(t);
        if p[2] > HIGHEST_GROUND {
            return None;
        }
        ground_at(p[0], p[1]).map(|z| p[2] <= z)
    };
    // From high above: from where it comes below the highest ground.
    let start = if a[2] <= HIGHEST_GROUND {
        0.0
    } else if d[2] < -1e-9 {
        (HIGHEST_GROUND - a[2]) / d[2]
    } else {
        return None;
    };
    let (lowest, followed) = if d[2] < 0.0 {
        (LOWEST_GROUND, FOLLOWED_DOWN)
    } else {
        (f64::NEG_INFINITY, FOLLOWED_UP)
    };
    // Steps growing with the distance (1 % of it, at least 0.5 m, at most
    // LONGEST_STEP), then halving to 1 cm.
    let (mut t0, mut t) = (start, start + 0.5);
    while t - start < followed && at(t0)[2] >= lowest {
        if below(t) == Some(true) {
            let mut t1 = t;
            while t1 - t0 > 0.01 {
                let m = 0.5 * (t0 + t1);
                if below(m) == Some(true) {
                    t1 = m;
                } else {
                    t0 = m;
                }
            }
            let p = at(t1);
            let z = ground_at(p[0], p[1]).unwrap_or(p[2]);
            // Under the ground from beside it (none where it was before).
            if t0 > start && z - p[2] > UNDER_THE_EDGE && below(t0).is_none() {
                return None;
            }
            return Some([p[0], p[1], z]);
        }
        t0 = t;
        t += (0.01 * (t - start)).clamp(0.5, LONGEST_STEP);
    }
    None
}

/// An edit asked for by a view or panel; the application performs it.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Show structure `id` at `position` while it is dragged.
    PreviewMove {
        /// Structure.
        id: String,
        /// Where it is now.
        position: Point,
    },
    /// Move structure `id` to `position` (one command).
    Move {
        /// Structure.
        id: String,
        /// New position.
        position: Point,
    },
    /// Give up a preview.
    CancelPreview {
        /// Structure.
        id: String,
    },
    /// Apply a session command (made by an editor window).
    Command {
        /// What it does, in words.
        what: String,
        /// The command.
        command: Command,
    },
    /// Delete a structure's string (asks for a confirmation when sections
    /// or jumpers go with it).
    DeleteAttachment {
        /// Structure.
        structure: String,
        /// Set.
        set: u32,
        /// Confirmed.
        confirm: bool,
    },
    /// Delete an object (asks for a confirmation when it takes others).
    Delete {
        /// Kind.
        kind: ohl_session::Kind,
        /// Id.
        id: String,
        /// Confirmed.
        confirm: bool,
    },
    /// Open structure type `id` on the structure screen (its basics:
    /// points, strings, wire points and sets; no edit by itself).
    EditType {
        /// Structure type.
        id: String,
    },
    /// Open structure type `id` in the structure application (no edit by
    /// itself; saved there, the line follows).
    EditInStructureApp {
        /// Structure type.
        id: String,
        /// The placed structure it was asked from: its loads go along.
        structure: Option<String>,
    },
    /// Open structure `id` in OHL-Foundations, with its loads (no edit by
    /// itself; what is chosen there comes back into the line).
    OpenInFoundations {
        /// Structure.
        id: String,
    },
    /// Open structure `id` (one without a type) in the pylon editor (no
    /// edit by itself).
    EditStructure {
        /// Structure.
        id: String,
    },
    /// Structure `id` (one without a type) in the structure application:
    /// it has no file, so its structure screen asks for a type id to make
    /// it one, then opens that (no edit by itself).
    MakeFileAndEdit {
        /// Structure.
        id: String,
    },
    /// Open structure `id`'s placement window: where it stands, its
    /// orientation, type and extension, Put it on the line again (no edit
    /// by itself).
    EditPlacement {
        /// Structure.
        id: String,
    },
    /// Replace structure `id` by another type: the structure picker, then
    /// the mapping of its wire points (no edit by itself,
    /// [`crate::replace`]).
    ReplaceStructure {
        /// Structure.
        id: String,
    },
    /// Undo the user's last command.
    Undo,
    /// Redo the user's last undo.
    Redo,
}

impl Action {
    /// The same deletion, confirmed (`None` for other actions).
    pub fn confirmed(&self) -> Option<Action> {
        match self {
            Action::Delete { kind, id, .. } => Some(Action::Delete {
                kind: *kind,
                id: id.clone(),
                confirm: true,
            }),
            Action::DeleteAttachment { structure, set, .. } => Some(Action::DeleteAttachment {
                structure: structure.clone(),
                set: *set,
                confirm: true,
            }),
            // Several deleted at once (Delete selected): every deletion of
            // the batch confirmed.
            Action::Command { what, command } if asks(command) => Some(Action::Command {
                what: what.clone(),
                command: confirmed(command.clone()),
            }),
            _ => None,
        }
    }
}

/// How many deletions `command` holds.
pub(crate) fn deletions(command: &ohl_session::Command) -> usize {
    use ohl_session::Command;
    match command {
        Command::Delete { .. } | Command::DeleteAttachment { .. } => 1,
        Command::Batch { commands } => commands.iter().map(deletions).sum(),
        _ => 0,
    }
}

/// Whether `command` holds a deletion not confirmed.
fn asks(command: &ohl_session::Command) -> bool {
    use ohl_session::Command;
    match command {
        Command::Delete { confirm, .. } | Command::DeleteAttachment { confirm, .. } => !confirm,
        Command::Batch { commands } => commands.iter().any(asks),
        _ => false,
    }
}

/// `command` with its deletions confirmed.
fn confirmed(command: ohl_session::Command) -> ohl_session::Command {
    use ohl_session::Command;
    match command {
        Command::Delete { kind, id, .. } => Command::Delete {
            kind,
            id,
            confirm: true,
        },
        Command::DeleteAttachment {
            structure,
            set,
            phase,
            ..
        } => Command::DeleteAttachment {
            structure,
            set,
            phase,
            confirm: true,
        },
        Command::Batch { commands } => Command::Batch {
            commands: commands.into_iter().map(confirmed).collect(),
        },
        other => other,
    }
}
