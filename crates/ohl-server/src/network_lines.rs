// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which **lines a user sees**, for the terrain background's finer tiles
//! ([`super::background`]).
//!
//! The thread that keeps the edits writes down a model's lines in plan
//! once for everybody ([`Drawn`]), a few milliseconds at a time between the
//! edits, with what decides who sees each. Whose rights cover what is then
//! decided by the threads that read the tiles, for each user.
//!
//! What is written down is taken again once the model has changed, at most
//! every [`DRAWN_AGE`]. An object added or removed while it is being written
//! down may shift another past it: left out until the next time, never shown
//! to who may not see it.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ohl_background::height::Segment;
use ohl_session::Kind;
use ohl_session::rights::UserRights;

use crate::fetch::{Gather, Lines};
use crate::network_rights::{self as nr, Place};
use crate::server::Job;

/// The edits' thread writes this long at once.
const STEP: Duration = Duration::from_millis(2);

/// A model that changed is written down again after this at the earliest.
const DRAWN_AGE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });

/// A model's lines in plan, for everybody.
#[derive(Default)]
struct Drawn {
    code: String,
    /// The objects that decide who sees what follows, by the numbers it
    /// names.
    objects: Vec<(Kind, String, Option<Place>)>,
    alignments: Vec<(Vec<u32>, Vec<[f64; 2]>)>,
    structures: Vec<(u32, [f64; 2])>,
    /// Each section's spans.
    sections: Vec<(Vec<u32>, Vec<Segment>)>,
}

impl Drawn {
    /// What `rights` see of it, added to `out`.
    fn seen(&self, rights: &UserRights, out: &mut Lines) {
        let sees = |(kind, id, place): &(Kind, String, Option<Place>)| {
            nr::sees(rights, &self.code, *kind, id, place.as_ref())
        };
        let seen: Vec<bool> = self.objects.iter().map(sees).collect();
        let all = |needs: &[u32]| needs.iter().all(|n| seen[*n as usize]);
        let alignments = self.alignments.iter().filter(|a| all(&a.0));
        out.alignments.extend(alignments.map(|a| a.1.clone()));
        let structures = self.structures.iter().filter(|s| all(&[s.0]));
        out.structures.extend(structures.map(|s| s.1));
        let sections = self.sections.iter().filter(|s| all(&s.0));
        out.spans.extend(sections.flat_map(|s| &s.1));
    }
}

/// A model being written down: its points, structures, alignments and
/// sections, in this order.
#[derive(Default)]
struct Making {
    rev: u64,
    drawn: Drawn,
    number: HashMap<(Kind, String), u32>,
    points: HashMap<String, ([f64; 2], Option<String>)>,
    places: HashMap<String, [f64; 2]>,
    stage: usize,
    next: usize,
}

impl Making {
    /// The number of object `kind`/`id`, placed as it is now.
    fn number(&mut self, kind: Kind, id: &str, places: &nr::Places) -> u32 {
        let next = self.drawn.objects.len() as u32;
        *self.number.entry((kind, id.to_owned())).or_insert_with(|| {
            let place = places.get(kind, id).cloned();
            self.drawn.objects.push((kind, id.to_owned(), place));
            next
        })
    }

    /// Goes on for `time`; true once all of it is there. What an object
    /// needs seen is what [`nr::visible`] asks for: itself and all it refers
    /// to, for an alignment's points also their structures.
    fn go_on(&mut self, line: &ohl_line::Line, places: &nr::Places, time: Duration) -> bool {
        let plan = |p: &[f64; 3]| [p[0], p[1]];
        let started = Instant::now();
        while self.stage < 4 {
            let k = self.next;
            self.next += 1;
            let there = match self.stage {
                0 => line.alignment_points.get(k).map(|p| {
                    let at = (plan(&p.position), p.structure.clone());
                    self.points.insert(p.id.clone(), at);
                }),
                1 => line.structures.get(k).map(|s| {
                    let at = plan(&s.position);
                    self.places.insert(s.id.clone(), at);
                    let n = self.number(Kind::Structure, &s.id, places);
                    self.drawn.structures.push((n, at));
                }),
                2 => line.alignments.get(k).map(|a| {
                    let mut needs = vec![
                        self.number(Kind::Alignment, &a.id, places),
                        self.number(Kind::Route, &a.route, places),
                    ];
                    let mut at = Vec::with_capacity(a.points.len());
                    for p in &a.points {
                        needs.push(self.number(Kind::AlignmentPoint, p, places));
                        let Some((place, tied)) = self.points.get(p).cloned() else {
                            continue;
                        };
                        at.push(place);
                        if let Some(s) = tied {
                            needs.push(self.number(Kind::Structure, &s, places));
                        }
                    }
                    self.drawn.alignments.push((needs, at));
                }),
                _ => line.sections.get(k).map(|s| {
                    let mut needs = vec![self.number(Kind::Section, &s.id, places)];
                    for p in &s.points {
                        needs.push(self.number(Kind::Structure, &p.structure, places));
                    }
                    needs.sort_unstable();
                    needs.dedup();
                    let at = |p: &ohl_line::SectionPoint| self.places.get(&p.structure).copied();
                    let spans = s.points.windows(2);
                    let spans = spans.filter_map(|w| Some((at(&w[0])?, at(&w[1])?)));
                    let spans: Vec<Segment> = spans.collect();
                    self.drawn.sections.push((needs, spans));
                }),
            };
            if there.is_none() {
                (self.stage, self.next) = (self.stage + 1, 0);
            } else if k % 16 == 15 && started.elapsed() > time {
                return false;
            }
        }
        true
    }
}

/// What is written down, what is to be, and who waits for it.
#[derive(Default)]
pub(super) struct Gathering {
    kept: BTreeMap<String, (u64, Instant, Arc<Drawn>)>,
    todo: VecDeque<String>,
    making: Option<(String, Making)>,
    waiting: Vec<u64>,
}

impl super::NetHost {
    /// The lines client `client` sees are asked for: answered now, or once
    /// they are written down.
    pub(super) fn lines_asked(&mut self, client: u64) {
        let Some(rights) = self.client_rights(client) else {
            return;
        };
        if rights.sees_everything() {
            self.fetch.lines_seen(client, None);
            return;
        }
        let g = &mut self.gathering;
        g.kept.retain(|code, _| self.models.contains_key(code));
        let mut drawn = Vec::new();
        let mut later = false;
        for (code, m) in &self.models {
            if !rights.sees_some_of_line(code) {
                continue;
            }
            match g.kept.get(code) {
                Some((rev, at, d)) if *rev == m.rev || at.elapsed() < DRAWN_AGE => {
                    drawn.push(d.clone());
                }
                _ => {
                    later = true;
                    let made = g.making.as_ref().is_some_and(|(c, _)| c == code);
                    if !made && !g.todo.contains(code) {
                        g.todo.push_back(code.clone());
                    }
                }
            }
        }
        if later {
            if !g.waiting.contains(&client) {
                g.waiting.push(client);
            }
            if g.making.is_none() {
                g.making = g.todo.pop_front().map(|c| (c, Making::default()));
                let _ = self.admin_jobs.send(Job::LinesStep);
            }
            return;
        }
        #[cfg(test)]
        if watched::COMPARE.load(std::sync::atomic::Ordering::SeqCst) {
            let mut out = Lines::default();
            drawn.iter().for_each(|d| d.seen(&rights, &mut out));
            let n = out.alignments.len() + out.structures.len() + out.spans.len();
            let same = self.lines_reference(client).is_some_and(|l| l == out);
            let user = self.clients.get(&client).map(|c| c.user.clone());
            let row = (user.unwrap_or_default(), n, same);
            watched::COMPARED.lock().unwrap().push(row);
        }
        let gather: Gather = Box::new(move || {
            let mut out = Lines::default();
            for d in drawn {
                d.seen(&rights, &mut out);
            }
            out
        });
        self.fetch.lines_seen(client, Some(gather));
    }

    /// Writes lines down for [`STEP`]; the next step is queued behind what
    /// others asked meanwhile, and after the last, those waiting are
    /// answered.
    pub(super) fn lines_step(&mut self) {
        let started = Instant::now();
        while let Some((code, mut making)) = self.gathering.making.take() {
            let left = STEP.saturating_sub(started.elapsed());
            let done = self.models.get(&code).is_none_or(|m| {
                if making.stage == 0 && making.next == 0 {
                    making.rev = m.rev;
                    making.drawn.code.clone_from(&code);
                }
                making.go_on(m.session.line(), &m.places, left)
            });
            if done {
                let kept = (making.rev, Instant::now(), Arc::new(making.drawn));
                self.gathering.kept.insert(code, kept);
                let next = self.gathering.todo.pop_front();
                self.gathering.making = next.map(|c| (c, Making::default()));
            } else {
                self.gathering.making = Some((code, making));
            }
            if started.elapsed() >= STEP && self.gathering.making.is_some() {
                let _ = self.admin_jobs.send(Job::LinesStep);
                return;
            }
        }
        for client in std::mem::take(&mut self.gathering.waiting) {
            self.lines_asked(client);
        }
    }
}

#[cfg(test)]
impl super::NetHost {
    /// [`Drawn::seen`] of every model by the definition, for the tests: the
    /// lines client `client` sees, in plan (none: all there are): its
    /// alignments, its structures and the spans of the sections it sees.
    fn lines_reference(&mut self, client: u64) -> Option<Lines> {
        let mut out = Lines::default();
        let Some(rights) = self.client_rights(client) else {
            return Some(out);
        };
        if rights.sees_everything() {
            return None;
        }
        for (code, m) in &mut self.models {
            if !rights.sees_some_of_line(code) {
                continue;
            }
            let super::Model {
                session, places, ..
            } = m;
            let see = |session: &mut ohl_session::Session, kind: Kind, ids: Vec<String>| {
                let ids = ids.into_iter();
                ids.filter(|id| nr::visible(&rights, code, session, places, kind, id))
                    .collect::<std::collections::HashSet<_>>()
            };
            let ids = session.line().alignments.iter().map(|a| a.id.clone());
            let ids = ids.collect();
            let alignments = see(session, Kind::Alignment, ids);
            let ids = session.line().sections.iter().map(|s| s.id.clone());
            let ids = ids.collect();
            let sections = see(session, Kind::Section, ids);
            let line = session.line();
            let plan = |p: &[f64; 3]| [p[0], p[1]];
            let structures: std::collections::HashMap<&str, [f64; 2]> = (line.structures.iter())
                .filter(|s| {
                    let place = places.get(Kind::Structure, &s.id);
                    nr::sees(&rights, code, Kind::Structure, &s.id, place)
                })
                .map(|s| (s.id.as_str(), plan(&s.position)))
                .collect();
            let points: std::collections::HashMap<&str, [f64; 2]> = (line.alignment_points.iter())
                .map(|p| (p.id.as_str(), plan(&p.position)))
                .collect();
            for a in line
                .alignments
                .iter()
                .filter(|a| alignments.contains(&a.id))
            {
                let at = a.points.iter().filter_map(|p| points.get(p.as_str()));
                out.alignments.push(at.copied().collect());
            }
            for s in line.sections.iter().filter(|s| sections.contains(&s.id)) {
                let at = |p: &ohl_line::SectionPoint| structures.get(p.structure.as_str()).copied();
                let spans = s.points.windows(2);
                (out.spans).extend(spans.filter_map(|w| Some((at(&w[0])?, at(&w[1])?))));
            }
            // In the line's order: those without a span follow one another.
            let seen = |s: &ohl_line::Structure| structures.get(s.id.as_str()).copied();
            out.structures
                .extend(line.structures.iter().filter_map(seen));
        }
        Some(out)
    }
}

/// What the tests look at.
#[cfg(test)]
pub(crate) mod watched {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    /// How long each piece of the work held the edits' thread.
    pub(crate) static HELD: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
    /// Compare what a user sees with the definition.
    pub(crate) static COMPARE: AtomicBool = AtomicBool::new(false);
    /// Of each comparison: the user, how many lines and places they see, and
    /// whether both agree.
    pub(crate) static COMPARED: Mutex<Vec<(String, usize, bool)>> = Mutex::new(Vec::new());
}
