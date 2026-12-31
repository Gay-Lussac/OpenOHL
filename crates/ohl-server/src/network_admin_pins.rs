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
//! may not see are left out of the plan — a route's and a whole line's
//! alike ([`NetHost::known`]).
//!
//! Messages 9 (2026-12-31): a route pinned to a release whose entries the
//! line lacks is said to be so, by kind; its own pins asked for again put
//! them back.

use std::collections::{BTreeMap, BTreeSet};

use ohl_session::country::{self, ROUTE_KINDS};
use ohl_store_pg::library::{KindPlan, Lost, PinPlan, RoutePin, plan_route_pins_to};

use super::admin::HIDDEN;
use super::*;
use crate::admin::{
    LibraryPage, PINNED_ROUTES_MAX, PinKindPlan, PinRow, RELEASES_MAX, RoutePinKind, RoutePinsView,
    RoutesPinned, SHARED_USES_MAX, SharedUseRow,
};

/// The longest release name asked for.
const TAG_MAX: usize = 200;

/// May `me` see the entries of library `kind` of line `line` at all?
pub(super) fn sees_kind(me: &UserRights, line: &str, kind: &str) -> bool {
    let t = Target::Library {
        line,
        kind,
        file: "",
        entry: None,
    };
    me.allows(Permission::See, &t)
}

/// Of the entries route-wise `lost` on line `line`, the kinds `me` may
/// see, each with its release.
pub(super) fn lost_seen(
    me: &UserRights,
    line: &str,
    lost: &BTreeMap<String, Lost>,
) -> BTreeMap<String, String> {
    (lost.iter())
        .filter(|(k, _)| sees_kind(me, line, k))
        .map(|(k, l)| (k.clone(), l.release.clone()))
        .collect()
}

/// The names of a line's libraries the rights hide from a user.
#[derive(Default)]
struct HiddenNames {
    kinds: BTreeSet<String>,
    /// (Kind, file.)
    files: BTreeSet<(String, String)>,
    /// (Kind, entry); of a kind whose entries are named with their file,
    /// `file:entry` too.
    entries: BTreeSet<(String, String)>,
}

impl HiddenNames {
    fn entry(&self, kind: &str, entry: &str) -> bool {
        self.kinds.contains(kind) || self.entries.contains(&(kind.to_owned(), entry.to_owned()))
    }

    fn file(&self, kind: &str, file: &str) -> bool {
        self.kinds.contains(kind) || self.files.contains(&(kind.to_owned(), file.to_owned()))
    }

    /// Whether `text` holds one of them of kind `kind`.
    fn named(&self, kind: &str, text: &str) -> bool {
        self.kinds.contains(kind) && text.contains(kind)
            || (self.files.iter().chain(&self.entries))
                .any(|(k, name)| k == kind && text.contains(name.as_str()))
    }
}

impl NetHost {
    /// May `me` see route `route` of model `line` (a look-up)?
    pub(super) fn route_seen_at(&self, me: &UserRights, line: &str, route: &str) -> bool {
        self.models.get(line).is_some_and(|m| {
            m.places
                .get(Kind::Route, route)
                .is_some_and(|p| nr::sees(me, line, Kind::Route, route, Some(p)))
        })
    }

    /// The routes of the page's lines with pins of their own `me` may see,
    /// those pinned alike together.
    pub(super) fn routes_pinned(
        &mut self,
        me: &UserRights,
        page: &mut LibraryPage,
    ) -> Result<(), String> {
        let releases = self.net.releases().map_err(|e| e.to_string())?;
        let mut pinned = self.net.all_route_pins().map_err(|e| e.to_string())?;
        let mut left = PINNED_ROUTES_MAX;
        for l in &mut page.lines {
            // (Kind → its release, and whether entries of it are missing.)
            let mut alike: BTreeMap<BTreeMap<String, (String, bool)>, Vec<String>> =
                BTreeMap::new();
            let pinned = pinned.remove(&l.line).unwrap_or_default();
            let marks = if pinned.is_empty() {
                None
            } else {
                self.marks(&l.line)?
            };
            for (route, mut pins) in pinned {
                pins.retain(|k, _| sees_kind(me, &l.line, k));
                if pins.is_empty() || !self.route_seen_at(me, &l.line, &route) {
                    continue;
                }
                if left == 0 {
                    l.routes_more += 1;
                    continue;
                }
                left -= 1;
                let lost = marks.as_ref().and_then(|m| m.1.get(&route));
                let pins = (pins.into_iter())
                    .map(|(k, tag)| {
                        let missing = lost.is_some_and(|l| l.contains_key(&k));
                        (k, (tag, missing))
                    })
                    .collect();
                alike.entry(pins).or_default().push(route);
            }
            l.routes = alike
                .into_iter()
                .map(|(pins, routes)| RoutesPinned {
                    routes,
                    kinds: pins
                        .into_iter()
                        .map(|(kind, (tag, missing))| {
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
                                missing,
                            }
                        })
                        .collect(),
                })
                .collect();
        }
        Ok(())
    }

    /// `plan` as `me` may know it: the kinds, files and entries of the
    /// line's libraries, the routes and the elements they may not see left
    /// out, a reason that names one of them said without it. What is told
    /// of a plan is told from this; whether anything moves and who may
    /// carry it out is worked out on the plan itself.
    pub(super) fn known(&self, me: &UserRights, mut plan: PinPlan) -> Result<PinPlan, String> {
        if me.sees_everything() {
            return Ok(plan);
        }
        let hidden = self.hidden_names(me, &plan)?;
        let line = plan.line.clone();
        let of = if plan.route.is_some() {
            "route"
        } else {
            "line"
        };
        plan.kinds.retain(|k| !hidden.kinds.contains(&k.kind));
        for k in &mut plan.kinds {
            let kind = k.kind.as_str();
            if (k.refused.as_deref()).is_some_and(|why| hidden.named(kind, why)) {
                k.refused = Some(format!(
                    "the {of} uses entries {} lacks that you may not see",
                    k.to
                ));
            }
            k.changes.retain(|c| !hidden.file(kind, &c.file));
            k.kept.retain(|f| !hidden.file(kind, f));
            for list in [&mut k.changed, &mut k.used_changed, &mut k.withdrawn_used] {
                list.retain(|e| !hidden.entry(kind, e));
            }
            k.stale_routes.retain(|r| self.route_seen_at(me, &line, r));
        }
        plan.entries.retain(|(id, _)| {
            country::route_entry_parts(id)
                .is_some_and(|(k, f, e)| !hidden.file(k, f) && !hidden.entry(k, e))
        });
        plan.shared.retain_mut(|u| {
            u.routes.retain(|r| self.route_seen_at(me, &line, r));
            let place = (self.models.get(&line)).and_then(|m| m.places.get(u.kind, &u.id));
            !u.routes.is_empty()
                && !hidden.entry(&u.library, &u.entry)
                && nr::sees(me, &line, u.kind, &u.id, place)
        });
        Ok(plan)
    }

    /// Why `me` may not carry out `plan`, without the names they may not
    /// see (the audit holds them).
    pub(super) fn known_refusal(&self, me: &UserRights, plan: &PinPlan, why: String) -> String {
        if me.sees_everything() {
            return why;
        }
        let told = (self.hidden_names(me, plan))
            .is_ok_and(|h| !plan.kinds.iter().any(|k| h.named(&k.kind, &why)));
        if told {
            self.sanitise(me, &why)
        } else {
            format!(
                "{} may not change every library file and entry it changes",
                me.user()
            )
        }
    }

    /// One kind of a plan `me` may know ([`NetHost::known`]).
    pub(super) fn kind_plan(&self, me: &UserRights, k: &KindPlan) -> PinKindPlan {
        PinKindPlan {
            kind: k.kind.clone(),
            from: k.from.clone(),
            to: k.to.clone(),
            files: k.changes.len(),
            changed: k.changed.clone(),
            used_changed: k.used_changed.clone(),
            stale_routes: k.stale_routes.clone(),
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

    /// The names of the libraries of `plan`'s line `me` may not see, those
    /// the plan brings among them.
    fn hidden_names(&self, me: &UserRights, plan: &PinPlan) -> Result<HiddenNames, String> {
        let mut out = HiddenNames::default();
        let line = plan.line.as_str();
        let Some(m) = self.models.get(line).filter(|_| !me.sees_everything()) else {
            return Ok(out);
        };
        let mut kinds: BTreeSet<&str> = plan.kinds.iter().map(|k| k.kind.as_str()).collect();
        kinds.extend(ROUTE_KINDS);
        out.kinds = (kinds.iter())
            .filter(|k| !sees_kind(me, line, k))
            .map(|k| (*k).to_owned())
            .collect();
        let hides = |kind: &str, file: &str, entry: Option<&str>| {
            let t = Target::Library {
                line,
                kind,
                file,
                entry,
            };
            !me.allows(Permission::See, &t)
        };
        let mut look = |kind: &str, file: &str, entry: Option<&str>| {
            if hides(kind, file, None) {
                out.files.insert((kind.to_owned(), file.to_owned()));
            }
            if let Some(entry) = entry
                && hides(kind, file, Some(entry))
            {
                for name in [entry.to_owned(), format!("{file}:{entry}")] {
                    out.entries.insert((kind.to_owned(), name));
                }
            }
        };
        for kind in kinds {
            let files = m.session.library_files(kind).map_err(|e| e.to_string())?;
            let new = (plan.kinds.iter().filter(|k| k.kind == kind))
                .flat_map(|k| &k.changes)
                .map(|c| (c.file.as_str(), c.text.as_deref().unwrap_or_default()));
            for (f, t) in (files.iter().map(|(f, t)| (f.as_str(), t.as_str()))).chain(new) {
                look(kind, f, None);
                for e in country::entries(f, t).unwrap_or_default() {
                    look(kind, f, Some(&e.id));
                }
            }
        }
        for e in m.session.route_library_entries() {
            look(&e.kind, &e.file, Some(&e.entry));
        }
        for (id, _) in &plan.entries {
            if let Some((k, f, e)) = country::route_entry_parts(id) {
                look(k, f, Some(e));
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
        let marks = (self.marks(line)).map_err(|e| self.admin_failed(me, e))?;
        let lost = marks.as_ref().and_then(|m| m.1.get(route));
        let failed = |e: String| self.admin_failed(me, e);
        let of_line = self
            .net
            .line_pins(line)
            .map_err(|e| failed(e.to_string()))?;
        let moves = !pins.is_empty() && plan.moves();
        let refusal = (self.pins_refusal(me, &plan))
            .filter(|_| moves)
            .map(|e| self.known_refusal(me, &plan, e));
        let plan = self.known(me, plan).map_err(failed)?;
        let mut shared: Vec<SharedUseRow> = (plan.shared.iter())
            .map(|u| SharedUseRow {
                object_kind: u.kind.as_str().to_owned(),
                object: u.id.clone(),
                kind: u.library.clone(),
                entry: u.entry.clone(),
                routes: u.routes.clone(),
            })
            .collect();
        let shared_total = shared.len();
        shared.truncate(SHARED_USES_MAX);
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
                    missing: lost.is_some_and(|l| l.contains_key(*k)),
                    releases: (releases.get(*k).into_iter().flatten().rev())
                        .take(RELEASES_MAX)
                        .cloned()
                        .collect(),
                })
                .collect(),
            plan: plan.kinds.iter().map(|k| self.kind_plan(me, k)).collect(),
            shared,
            shared_total,
            moves,
            refusal,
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
        if plan.kinds.iter().any(|k| k.refused.is_some()) {
            let plan = (self.known(me, plan)).map_err(|e| self.admin_failed(me, e))?;
            let why = (plan.kinds.iter())
                .find_map(|k| Some(format!("{} does not move: {}", k.kind, k.refused.as_ref()?)));
            let why = why.unwrap_or_else(|| "it does not move".to_owned());
            return Err(self.sanitise(me, &format!("library {why}")));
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
