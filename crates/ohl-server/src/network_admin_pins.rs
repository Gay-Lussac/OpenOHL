// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The admin messages 8 on a network's server (2026-12-27; OHL-Server's
//! **Library pins of a route** window; [`crate::admin`] for the messages):
//! the release a route takes its wires, structure types and insulator
//! assemblies from — another than its line's, or the line's again —,
//! planned ([`ohl_store_pg::library::plan_route_pins_to`]) and carried out
//! as the server's own Update library pins, by the same rule: who may
//! change the line's library files; a built route's by who may review it
//! whole.
//!
//! A route the asker may not see is refused as one that is not there (the
//! refusal in the audit); other routes, elements and library entries they
//! may not see are left out of the plan.

use std::collections::{BTreeMap, BTreeSet};

use ohl_session::country::{self, ROUTE_KINDS};
use ohl_store_pg::library::{KindPlan, PinPlan, RoutePin, plan_route_pins_to};

use super::admin::HIDDEN;
use super::*;
use crate::admin::{
    LibraryPage, PINNED_ROUTES_MAX, PinKindPlan, PinRow, RELEASES_MAX, RoutePinKind, RoutePinsView,
    RoutesPinned, SHARED_USES_MAX, SharedUseRow,
};

/// The longest release name asked for.
const TAG_MAX: usize = 200;

/// May `me` see the entries of library `kind` of line `line` at all?
fn sees_kind(me: &UserRights, line: &str, kind: &str) -> bool {
    let t = Target::Library {
        line,
        kind,
        file: "",
        entry: None,
    };
    me.allows(Permission::See, &t)
}

impl NetHost {
    /// May `me` see route `route` of model `line` (a look-up)?
    fn route_seen_at(&self, me: &UserRights, line: &str, route: &str) -> bool {
        self.models.get(line).is_some_and(|m| {
            m.places
                .get(Kind::Route, route)
                .is_some_and(|p| nr::sees(me, line, Kind::Route, route, Some(p)))
        })
    }

    /// The routes of the page's lines with pins of their own `me` may see,
    /// those pinned alike together.
    pub(super) fn routes_pinned(
        &self,
        me: &UserRights,
        page: &mut LibraryPage,
    ) -> Result<(), String> {
        let releases = self.net.releases().map_err(|e| e.to_string())?;
        let mut pinned = self.net.all_route_pins().map_err(|e| e.to_string())?;
        let mut left = PINNED_ROUTES_MAX;
        for l in &mut page.lines {
            let mut alike: BTreeMap<BTreeMap<String, String>, Vec<String>> = BTreeMap::new();
            for (route, mut pins) in pinned.remove(&l.line).unwrap_or_default() {
                pins.retain(|k, _| sees_kind(me, &l.line, k));
                if pins.is_empty() || !self.route_seen_at(me, &l.line, &route) {
                    continue;
                }
                if left == 0 {
                    l.routes_more += 1;
                    continue;
                }
                left -= 1;
                alike.entry(pins).or_default().push(route);
            }
            l.routes = alike
                .into_iter()
                .map(|(pins, routes)| RoutesPinned {
                    routes,
                    kinds: pins
                        .into_iter()
                        .map(|(kind, tag)| {
                            let of = releases.get(&kind).map_or(&[][..], Vec::as_slice);
                            PinRow {
                                latest: of.last().cloned(),
                                behind: of
                                    .iter()
                                    .position(|t| *t == tag)
                                    .map_or(0, |k| of.len() - 1 - k),
                                pinned: Some(tag),
                                kind,
                                withdrawn_used: Vec::new(),
                            }
                        })
                        .collect(),
                })
                .collect();
        }
        Ok(())
    }

    /// What Update library pins does to one kind of line `line`, as `me`
    /// may see it.
    pub(super) fn kind_plan(&self, me: &UserRights, line: &str, k: &KindPlan) -> PinKindPlan {
        let routes = |list: &[String]| -> Vec<String> {
            (list.iter())
                .filter(|r| me.sees_everything() || self.route_seen_at(me, line, r))
                .cloned()
                .collect()
        };
        PinKindPlan {
            kind: k.kind.clone(),
            from: k.from.clone(),
            to: k.to.clone(),
            files: k.changes.len(),
            changed: k.changed.clone(),
            used_changed: k.used_changed.clone(),
            stale_routes: routes(&k.stale_routes),
            kept: k.kept.clone(),
            withdrawn_used: k.withdrawn_used.clone(),
            refused: k.refused.as_deref().map(|e| self.sanitise(me, e)),
        }
    }

    /// The pins asked for, checked: kinds a route may pin that `me` may
    /// see, release names of a sane length.
    fn pins_wanted(
        me: &UserRights,
        line: &str,
        pins: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, RoutePin>, String> {
        let mut out = BTreeMap::new();
        for (kind, tag) in pins {
            if !ROUTE_KINDS.contains(&kind.as_str()) {
                return Err(format!(
                    "a route pins only {}: the other kinds are the line's",
                    ROUTE_KINDS.join(", ")
                ));
            }
            if !sees_kind(me, line, kind) {
                return Err(HIDDEN.into());
            }
            if tag.chars().count() > TAG_MAX {
                return Err(format!("library {kind} has no release of so long a name"));
            }
            let to = if tag.is_empty() {
                RoutePin::Line
            } else {
                RoutePin::Release(tag.clone())
            };
            out.insert(kind.clone(), to);
        }
        Ok(out)
    }

    /// `wanted` planned on route `route` of line `line`, if `me` may see
    /// it.
    fn route_plan(
        &mut self,
        me: &UserRights,
        ask: &str,
        line: &str,
        route: &str,
        pins: &BTreeMap<String, String>,
    ) -> Result<PinPlan, String> {
        let wanted = if self.route_seen(me, line, route) {
            Self::pins_wanted(me, line, pins)
        } else {
            Err(HIDDEN.into())
        };
        let wanted = match wanted {
            Ok(w) => w,
            Err(e) => {
                if e == HIDDEN {
                    let what = admin_routes::brief(&format!("admin: {ask} {line}/{route}"));
                    self.audit_refused(me.user(), &what, &e);
                }
                return Err(e);
            }
        };
        let m = self.models.get_mut(line).ok_or(HIDDEN)?;
        plan_route_pins_to(&self.net, &mut m.session, line, route, &wanted)
            .map_err(|e| self.admin_failed(me, e.to_string()))
    }

    /// The library entries of line `line` `me` may not see (kind, entry),
    /// those of `plan` among them.
    fn entries_hidden(
        &self,
        me: &UserRights,
        line: &str,
        plan: &PinPlan,
    ) -> Result<BTreeSet<(String, String)>, String> {
        let mut out = BTreeSet::new();
        let Some(m) = self.models.get(line).filter(|_| !me.sees_everything()) else {
            return Ok(out);
        };
        let mut look = |kind: &str, file: &str, entry: &str| {
            let t = Target::Library {
                line,
                kind,
                file,
                entry: Some(entry),
            };
            if !me.allows(Permission::See, &t) {
                out.insert((kind.to_owned(), entry.to_owned()));
            }
        };
        for kind in ROUTE_KINDS {
            for (f, t) in m.session.library_files(kind).map_err(|e| e.to_string())? {
                for e in country::entries(&f, &t).unwrap_or_default() {
                    look(kind, &f, &e.id);
                }
            }
        }
        for e in m.session.route_library_entries() {
            look(&e.kind, &e.file, &e.entry);
        }
        for (id, _) in &plan.entries {
            if let Some((k, f, e)) = country::route_entry_parts(id) {
                look(k, f, e);
            }
        }
        Ok(out)
    }

    /// The releases route `route` of line `line` takes its entries from,
    /// those it may take, and what taking `pins` would do (nothing
    /// changed).
    pub(super) fn route_pins_plan(
        &mut self,
        me: &Arc<UserRights>,
        line: &str,
        route: &str,
        pins: BTreeMap<String, String>,
    ) -> Result<RoutePinsView, String> {
        let plan = self.route_plan(me, "route pins plan", line, route, &pins)?;
        let failed = |e: String| self.admin_failed(me, e);
        let releases = self.net.releases().map_err(|e| failed(e.to_string()))?;
        let own = self
            .net
            .route_pins(line)
            .map_err(|e| failed(e.to_string()))?;
        let own = own.get(route).cloned().unwrap_or_default();
        let of_line = self
            .net
            .line_pins(line)
            .map_err(|e| failed(e.to_string()))?;
        let hidden = self.entries_hidden(me, line, &plan).map_err(failed)?;
        let shown = |kind: &str, list: Vec<String>| -> Vec<String> {
            list.into_iter()
                .filter(|e| !hidden.contains(&(kind.to_owned(), e.clone())))
                .collect()
        };
        let places = &self.models[line].places;
        let mut shared: Vec<SharedUseRow> = Vec::new();
        for u in &plan.shared {
            let seen = nr::sees(me, line, u.kind, &u.id, places.get(u.kind, &u.id))
                && !hidden.contains(&(u.library.clone(), u.entry.clone()));
            let routes: Vec<String> = (u.routes.iter())
                .filter(|r| self.route_seen_at(me, line, r))
                .cloned()
                .collect();
            if seen && !routes.is_empty() {
                shared.push(SharedUseRow {
                    object_kind: u.kind.as_str().to_owned(),
                    object: u.id.clone(),
                    kind: u.library.clone(),
                    entry: u.entry.clone(),
                    routes,
                });
            }
        }
        let shared_total = shared.len();
        shared.truncate(SHARED_USES_MAX);
        let asks = !pins.is_empty();
        Ok(RoutePinsView {
            line: line.to_owned(),
            route: route.to_owned(),
            built: self
                .rights
                .guarded_routes(line)
                .get(route)
                .is_some_and(|r| r.built),
            kinds: (ROUTE_KINDS.iter())
                .filter(|k| sees_kind(me, line, k))
                .map(|k| RoutePinKind {
                    kind: (*k).to_owned(),
                    line: of_line.get(*k).cloned(),
                    own: own.get(*k).cloned(),
                    releases: (releases.get(*k).into_iter().flatten().rev())
                        .take(RELEASES_MAX)
                        .cloned()
                        .collect(),
                })
                .collect(),
            plan: plan
                .kinds
                .iter()
                .map(|k| {
                    let mut p = self.kind_plan(me, line, k);
                    let named = |t: &str| {
                        (hidden.iter()).any(|(kind, e)| *kind == k.kind && t.contains(e.as_str()))
                    };
                    if p.refused.as_deref().is_some_and(named) {
                        p.refused = Some(format!(
                            "the route uses entries {} lacks that you may not see",
                            k.to
                        ));
                    }
                    p.changed = shown(&k.kind, p.changed);
                    p.used_changed = shown(&k.kind, p.used_changed);
                    p
                })
                .collect(),
            shared,
            shared_total,
            moves: asks && plan.moves(),
            refusal: (self.pins_refusal(me, &plan))
                .filter(|_| asks && plan.moves())
                .map(|e| self.sanitise(me, &e)),
            asked: pins,
        })
    }

    /// Route `route` of line `line` takes the pins `pins` (planned again
    /// now, checked by the rights, carried out as the server's own
    /// command).
    pub(super) fn update_route_pins(
        &mut self,
        me: &Arc<UserRights>,
        line: &str,
        route: &str,
        pins: BTreeMap<String, String>,
    ) -> Result<String, String> {
        let user = me.user().to_owned();
        let started = Instant::now();
        let plan = self.route_plan(me, "update route pins", line, route, &pins)?;
        if pins.is_empty() {
            return Err("choose a release first".into());
        }
        // Whole or not at all: what was shown as chosen is what is made.
        if let Some(k) = plan.kinds.iter().find(|k| k.refused.is_some()) {
            let why = k.refused.clone().unwrap_or_default();
            return Err(self.sanitise(me, &format!("library {} does not move: {why}", k.kind)));
        }
        let op = (self.library_pins_op(me, &plan, started)).map_err(|e| self.sanitise(me, &e))?;
        let note = op.describe();
        self.apply(None, &user, line, ohl_session::versions::MAIN, op)
            .map_err(|e| self.sanitise(me, &e))?;
        self.audit_admin(
            &user,
            "admin.update_route_pins",
            &format!("line {line}, route {route}"),
            &note,
        );
        log(&format!(
            "{user} changed the library pins of route {route} of line {line}: {note}"
        ));
        Ok(format!("line {line}: {note}"))
    }
}
