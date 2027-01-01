// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rights on a network's server (ADR-0013, phase 7): what the authority
//! keeps to decide with the session's one function
//! ([`ohl_session::rights`]) — for its commands (the edit side) and its
//! outgoing filter (the see side).
//!
//! - **Places**: where each object of a model is (plan bounds, routes) as
//!   of its last command — the state *before* the next one, so that a
//!   command is decided on what it changes as it was and as it is.
//! - **The edit side**: each [`Op`] has a rule ([`need`], an exhaustive
//!   match: a new operation cannot be added without one) checked before it
//!   runs; then, inside the same unit of work, every object it changed is
//!   decided — `create` for a new one (as it is), `delete` for one gone
//!   (as it was), `edit` for one changed (as it was and as it is); a
//!   refusal puts everything back (the session's unit, the database's
//!   savepoint).
//! - **The see side** ([`visible`]): a section is seen when it and every
//!   structure it hangs on are (its wires are drawn at their points), a
//!   structure when it and the routes it names are; an alignment when it,
//!   its route and every point of it are. Tile
//!   packages are kept per rights class (the exact set of what a client
//!   may not see in the tile; none for most).
//! - **Error messages** ([`sanitise`]): a refusal naming an object the
//!   user may not see becomes [`HIDDEN_REFUSAL`] (no id, no place).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, RwLock};

use ohl_core::grid::Bounds;
use ohl_session::country::FOUNDATION_KINDS;
use ohl_session::rights::{
    BranchRef, HIDDEN_REFUSAL, Permission, Placement, RouteSettings, Target, UserRights,
    is_one_word, may_approve, names_id, words,
};
use ohl_session::working_set::Extent;
use ohl_session::{Kind, Role, RoleSource, Session};
use ohl_store_pg::library::LibraryState;

use crate::Op;

/// Where an object of a model is.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub(crate) bounds: Option<Bounds>,
    pub(crate) routes: Arc<[String]>,
}

/// Where every object of a model is, as of its last command.
#[derive(Debug, Default)]
pub(crate) struct Places {
    map: HashMap<(Kind, String), Place>,
    /// Those of [`ROUTED`] whose id is more than one word of a text
    /// ([`ohl_session::rights::is_one_word`]): looked for as they are
    /// written.
    worded: HashSet<(Kind, String)>,
}

/// The objects lying elsewhere after a change: what a user may see may
/// have changed with them.
#[derive(Debug, Default)]
pub(crate) struct Moved {
    /// On other routes than before, new or gone.
    pub(crate) routes: BTreeSet<(Kind, String)>,
    /// On the same routes, within other bounds.
    pub(crate) bounds: BTreeSet<(Kind, String)>,
}

impl Moved {
    fn note(&mut self, key: &(Kind, String), was: Option<&Place>, now: Option<&Place>) {
        match (was, now) {
            (None, None) => {}
            (Some(a), Some(b)) if a.routes == b.routes => {
                if a.bounds != b.bounds {
                    self.bounds.insert(key.clone());
                }
            }
            _ => {
                self.routes.insert(key.clone());
            }
        }
    }

    /// And those of a change before.
    pub(crate) fn add(&mut self, o: Moved) {
        self.routes.extend(o.routes);
        self.bounds.extend(o.bounds);
    }
}

/// The kinds with routes (the line's elements).
const ROUTED: [Kind; 7] = [
    Kind::Route,
    Kind::Alignment,
    Kind::AlignmentPoint,
    Kind::Structure,
    Kind::Section,
    Kind::Jumper,
    Kind::Spacer,
];

impl Places {
    /// Whether both hold the same places (tests and measures: O17, C3's
    /// question 17, a command put back against the model read again).
    pub(crate) fn same(&self, other: &Places) -> bool {
        let sorted = |p: &Places| {
            let mut v: Vec<String> = p.map.iter().map(|x| format!("{x:?}")).collect();
            v.sort();
            v
        };
        sorted(self) == sorted(other)
    }

    /// The objects the two place otherwise (debug builds and tests).
    #[cfg(debug_assertions)]
    pub(crate) fn differences(&self, other: &Places) -> Vec<String> {
        let keys: std::collections::BTreeSet<_> = self.map.keys().chain(other.map.keys()).collect();
        let said = |p: Option<&Place>| format!("{p:?}");
        keys.into_iter()
            .map(|k| (k, said(self.map.get(k)), said(other.map.get(k))))
            .filter(|(_, a, b)| a != b)
            .map(|(k, a, b)| format!("{} {}: {a}, now {b}", k.0.as_str(), k.1))
            .collect()
    }

    /// Of every object of `s`'s line worked on.
    pub(crate) fn of_session(s: &mut Session) -> Self {
        let keys: Vec<(Kind, String)> = s.object_keys().cloned().collect();
        let mut p = Places::default();
        p.update(s, &keys);
        p
    }

    /// Every object `before` placed otherwise, or not at all, and those
    /// only it placed.
    pub(crate) fn moved_from(&self, before: &Places) -> Moved {
        let mut moved = Moved::default();
        for (k, p) in &self.map {
            moved.note(k, before.map.get(k), Some(p));
        }
        for (k, p) in &before.map {
            if !self.map.contains_key(k) {
                moved.note(k, Some(p), None);
            }
        }
        moved
    }

    /// `objects` placed again as `s` holds them now (gone: removed): those
    /// that lie elsewhere now.
    pub(crate) fn update(&mut self, s: &mut Session, objects: &[(Kind, String)]) -> Moved {
        let mut moved = Moved::default();
        let routed: Vec<(Kind, String)> = objects
            .iter()
            .filter(|(k, id)| ROUTED.contains(k) && s.has_object(*k, id))
            .cloned()
            .collect();
        let routes = s.object_routes(&routed);
        let mut of: HashMap<(Kind, String), Arc<[String]>> = routed
            .into_iter()
            .zip(routes)
            .map(|(k, r)| (k, r.into_iter().collect::<Vec<_>>().into()))
            .collect();
        for key in objects {
            if !s.has_object(key.0, &key.1) {
                moved.note(key, self.map.remove(key).as_ref(), None);
                self.worded.remove(key);
                continue;
            }
            let place = Place {
                bounds: s.spatial_entry(key.0, &key.1).map(|e| e.bounds),
                routes: of.remove(key).unwrap_or_else(|| Arc::from(Vec::new())),
            };
            if ROUTED.contains(&key.0) && !is_one_word(&key.1) {
                self.worded.insert(key.clone());
            }
            moved.note(key, self.map.get(key), Some(&place));
            self.map.insert(key.clone(), place);
        }
        moved
    }

    pub(crate) fn get(&self, kind: Kind, id: &str) -> Option<&Place> {
        self.map.get(&(kind, id.to_owned()))
    }

    /// How many objects are placed.
    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }

    /// Every object placed.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&(Kind, String), &Place)> {
        self.map.iter()
    }
}

/// The target of object `kind`/`id` of `line` placed at `place`.
pub(crate) fn target<'a>(
    line: &'a str,
    kind: Kind,
    id: &'a str,
    place: Option<&'a Place>,
) -> Target<'a> {
    Target::object(
        line,
        kind,
        id,
        match place {
            Some(p) => Placement {
                bounds: p.bounds,
                routes: &p.routes,
            },
            None => Placement::default(),
        },
    )
}

/// May `rights` see object `kind`/`id` of model `line` (placed at
/// `place`)?
pub(crate) fn sees(
    rights: &UserRights,
    line: &str,
    kind: Kind,
    id: &str,
    place: Option<&Place>,
) -> bool {
    !untold(rights, kind, place) && rights.allows(Permission::See, &target(line, kind, id, place))
}

/// Whether object `kind` at `place` cannot be told from one `rights` are
/// denied: the main branch has none of its id (it went, or a branch made
/// it), and the deny is of a place or of one object.
fn untold(rights: &UserRights, kind: Kind, place: Option<&Place>) -> bool {
    place.is_none() && ROUTED.contains(&kind) && rights.denies_places()
}

/// May `rights` see object `kind`/`id` of model `line` as drawn: the
/// object and what it refers to, each seen as drawn itself — a structure
/// with the routes it names, a section with every structure it hangs on, an
/// alignment with its route and every point of it, an alignment point with
/// the structure it is tied to (its place is the structure's), a jumper or
/// a spacer with its sections and structures. So who sees an object sees
/// all that it refers to: a replica holds nothing of what it lacks.
pub(crate) fn visible(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    places: &Places,
    kind: Kind,
    id: &str,
) -> bool {
    visible_to(
        rights,
        line,
        &mut |k, i| s.object_refs(k, i).into(),
        places,
        kind,
        id,
        DEEPEST,
    )
}

/// What objects refer to, kept while many users are asked about the same
/// ones: read once, not once per user.
pub(crate) type KeptRefs = HashMap<(Kind, String), Rc<[Ref]>>;

/// [`visible`], what the objects refer to `kept` (of the model as it is).
pub(crate) fn visible_kept(
    rights: &UserRights,
    line: &str,
    (s, kept): (&mut Session, &mut KeptRefs),
    places: &Places,
    kind: Kind,
    id: &str,
) -> bool {
    let mut refs_of = |k: Kind, i: &str| {
        (kept.entry((k, i.to_owned())))
            .or_insert_with(|| s.object_refs(k, i).into())
            .clone()
    };
    visible_to(rights, line, &mut refs_of, places, kind, id, DEEPEST)
}

/// [`visible`], the model only read: many objects asked about side by side.
pub(crate) fn visible_in(
    rights: &UserRights,
    line: &str,
    look: &ohl_session::working_set::Look<'_>,
    places: &Places,
    kind: Kind,
    id: &str,
) -> bool {
    visible_to(
        rights,
        line,
        &mut |k, i| look.object_refs(k, i).into(),
        places,
        kind,
        id,
        DEEPEST,
    )
}

/// How far what an object is drawn by is followed: a jumper tapped on a
/// jumper (and that on another), on a section, on a structure, on a route.
const DEEPEST: u8 = 8;

/// What an object refers to ([`Session::object_refs`]).
type Refs<'a> = dyn FnMut(Kind, &str) -> Rc<[Ref]> + 'a;

/// One of them.
type Ref = (Kind, String, Option<u32>);

fn visible_to(
    rights: &UserRights,
    line: &str,
    refs_of: &mut Refs<'_>,
    places: &Places,
    kind: Kind,
    id: &str,
    depth: u8,
) -> bool {
    if !sees(rights, line, kind, id, places.get(kind, id)) {
        return false;
    }
    if !ROUTED.contains(&kind) {
        return true;
    }
    // (Deeper than anything drawn goes: not seen.)
    if depth == 0 {
        return false;
    }
    let refs = refs_of(kind, id);
    refs.iter()
        .filter(|(k, _, _)| ROUTED.contains(k))
        .all(|(k, rid, _)| visible_to(rights, line, refs_of, places, *k, rid, depth - 1))
}

/// The users' compiled rights, shared with the models' sessions (their
/// roles): filled by the authority before it runs a user's command.
pub(crate) type Compiled = Arc<RwLock<HashMap<String, Arc<UserRights>>>>;

/// The author of the revisions the network's server makes itself (its
/// main line's changes recorded before an offline export, 2026-11-23):
/// a name no user can have (users' names hold no ':'), an admin of every
/// model for the session's own rules.
pub(crate) const SERVER_AUTHOR: &str = "network:server";

/// A model's users' roles on a network: from their rights
/// ([`UserRights::model_role`]); the server's own author an admin.
pub(crate) struct ModelRoles {
    pub(crate) line: String,
    pub(crate) rights: Compiled,
    /// O17, R5: the built or protected routes of every model.
    pub(crate) guarded: Guarded,
}

/// O17, R5: each model's built or protected routes (`RightsData`'s route
/// settings), shared with the models' sessions: the routes whose part of a
/// branch over routes needs an approval.
pub(crate) type Guarded = Arc<RwLock<HashMap<String, BTreeSet<String>>>>;

/// Each model's built or protected routes in `data`.
pub(crate) fn guarded_of(
    data: &ohl_session::rights::RightsData,
) -> HashMap<String, BTreeSet<String>> {
    let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (r, st) in &data.routes {
        if st.guarded() {
            out.entry(st.line.clone()).or_default().insert(r.clone());
        }
    }
    out
}

impl RoleSource for ModelRoles {
    fn role(&self, user: &str) -> Option<Role> {
        if user == SERVER_AUTHOR {
            return Some(Role::Admin);
        }
        self.rights
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(user)
            .and_then(|r| r.model_role(&self.line))
    }

    /// The network's rights decide who works on a branch over routes (the
    /// server, before each act: [`need_on`]).
    fn branch_rules(&self) -> Option<BTreeSet<String>> {
        Some(
            self.guarded
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&self.line)
                .cloned()
                .unwrap_or_default(),
        )
    }
}

/// What an operation needs before it runs (its objects are decided after,
/// in the same unit of work).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Need {
    /// Only its objects (decided after it ran).
    Objects,
    /// These permissions on the line whole.
    Line(&'static [Permission]),
    /// Edit of the line's settings.
    Settings,
    /// A library file: `create` (new) or `edit`, or `delete`.
    Library {
        kind: String,
        file: String,
        delete: bool,
    },
    /// Not on a network.
    Refused(&'static str),
    /// Phase 11: a commit — the objects it records (the line's changes
    /// since its revision) decided as edits of their own.
    Recorded,
    /// Phase 11: a branch over a working set made — its routes seen, each
    /// with something its maker may edit.
    WorkingSet,
    /// Phase 11: changes brought into a branch over a working set — its
    /// objects decided after, but those now as on main (main's changes,
    /// decided there).
    IntoBranch,
    /// O17, R5: an act on branch over routes `name` (R4's one function on
    /// it); its objects, if any, decided after — on the branch, or on main
    /// for its merge.
    RouteBranch {
        /// The branch.
        name: String,
        /// What is done on it.
        act: BranchAct,
    },
    /// O17, R5: a branch over `routes` made (each route seen, with
    /// something its maker may edit; from another branch: that one seen).
    NewRouteBranch {
        /// The routes it covers.
        routes: Vec<String>,
        /// What it is made from.
        from: String,
    },
    /// O17, R5: a tag of route `0` (`""`: the model's own history): edit
    /// on the route whole (the model's settings).
    RouteTag(String),
    /// O17, R5: a network snapshot: the network admins.
    Snapshot,
    /// Protocol 5: route `0`'s results marked up to date: edit on the
    /// route whole (on a built or protected route its admin:
    /// [`check_guarded_mark`]).
    Mark(String),
}

/// O17, R5: what an act on a branch over routes needs of the one function
/// (`Target::Branch`, `Target::OnBranch`; R4).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BranchAct {
    /// Work on it (`edit` on the branch): commands, commits, bringing in,
    /// submitting — its objects decided on the branch.
    Work,
    /// Merge it into the routes' mains: work on it, its objects decided on
    /// main, each built or protected route's part approved.
    Merge,
    /// Change its record (`manage_rights` on the branch: its maker, its
    /// routes' admins): narrow, keep as a stage, open, drop.
    Manage,
    /// Widen it to a route: manage it, and edit something on the route.
    Widen(String),
    /// A stage closed with a tag: manage it, and edit on each route whole.
    Close,
    /// Approve or reject its part on a route (none: every route still
    /// waiting for the user): review on the route on the branch, never its
    /// maker.
    Approve(Option<String>),
}

/// Phase 11: who may act on a branch over a working set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Member {
    /// Its maker only (deleting, renaming, describing it).
    Maker(String),
    /// Its maker or its team (its commands, commits, reviews, merges).
    Team(String),
    /// O17, R5: a branch over routes worked on — decided by the network's
    /// one function on it ([`check_route_branch`], [`BranchAct::Work`]).
    RouteBranch(String),
}

const AT_LARGE: &[Permission] = &[Permission::Edit, Permission::Create, Permission::Delete];
const EDIT: &[Permission] = &[Permission::Edit];

/// The rule of each operation (every operation listed: a new one cannot be
/// added without a rule).
pub(crate) fn need(op: &Op) -> Need {
    match op {
        Op::Do { .. } | Op::Undo | Op::Redo => Need::Objects,
        // The working state at large.
        Op::Rollback { .. }
        | Op::RollbackAfter { .. }
        | Op::RollBackLine { .. }
        | Op::BringIn { .. }
        | Op::Merge { .. }
        | Op::Revert { .. }
        | Op::MergeReview { .. } => Need::Line(AT_LARGE),
        // Project lines (branches) and revisions: copies of the line whole.
        Op::CreateLine { .. }
        | Op::DeleteLine { .. }
        | Op::RenameLine { .. }
        | Op::SetLineDescription { .. }
        | Op::Commit { .. }
        | Op::CreateBranch { .. }
        | Op::Tag { .. }
        | Op::DeleteRef { .. }
        | Op::SubmitReview { .. } => Need::Line(EDIT),
        // Decided by [`need_on`] (its routes).
        Op::CreateWorkingSetBranch { .. } => Need::WorkingSet,
        Op::ProtectBranch { .. } => Need::Line(&[Permission::Lock]),
        Op::DecideReview { .. } => Need::Line(&[Permission::Review]),
        Op::SetSetting { .. } => Need::Settings,
        Op::MarkUpToDate { route, .. } => Need::Mark(route.clone()),
        Op::PutLibrary { kind, name, .. } => Need::Library {
            kind: kind.clone(),
            file: name.clone(),
            delete: false,
        },
        Op::DeleteLibrary { kind, name } => Need::Library {
            kind: kind.clone(),
            file: name.clone(),
            delete: true,
        },
        Op::SetUser { .. } | Op::Grant { .. } | Op::Revoke { .. } => Need::Refused(
            "on a network, users and their rights are the network's (ohl network rights …, by \
             an admin)",
        ),
        // Phase 9: the server plans it (and checks its plan: each file's
        // edit, a built line's review) and carries it out as LibraryPins,
        // whose files are decided after as any object.
        Op::UpdateLibraryPins { .. } => Need::Refused(
            "Update library pins is carried out by the network's server as it plans it",
        ),
        Op::LibraryPins { .. } => Need::Objects,
        // O17, R5: route tags, snapshots and branches over routes on a
        // network's server, under R4's rights on branches.
        Op::TagRoute { route, .. } => Need::RouteTag(route.clone()),
        Op::TakeSnapshot { .. } => Need::Snapshot,
        Op::CreateRouteBranch { routes, from, .. } => Need::NewRouteBranch {
            routes: routes.clone(),
            from: from.trim().to_owned(),
        },
        Op::WidenRouteBranch { name, route } => Need::RouteBranch {
            name: name.clone(),
            act: BranchAct::Widen(route.clone()),
        },
        Op::NarrowRouteBranch { name, .. } | Op::SetRouteBranchState { name, .. } => {
            Need::RouteBranch {
                name: name.clone(),
                act: BranchAct::Manage,
            }
        }
        Op::CloseStage { name, .. } => Need::RouteBranch {
            name: name.clone(),
            act: BranchAct::Close,
        },
        Op::MergeRouteBranch { name, .. } => Need::RouteBranch {
            name: name.clone(),
            act: BranchAct::Merge,
        },
        Op::BringInRouteBranch { name, .. } | Op::SubmitRouteBranch { name, .. } => {
            Need::RouteBranch {
                name: name.clone(),
                act: BranchAct::Work,
            }
        }
        Op::DecideRouteApproval { name, route, .. } => Need::RouteBranch {
            name: name.clone(),
            act: BranchAct::Approve(route.clone()),
        },
        // On a network rights on a branch are the network's assignments
        // (R5): given, extended and taken back by `ohl network rights`.
        Op::RevokeOnBranch { .. } | Op::ExtendBranchGrant { .. } => Need::Refused(
            "on a network, rights on a branch over routes are the network's: ohl network rights \
             assign … --branch NAME --route ROUTE (a grant per route; extended by giving it on \
             the new route), ohl network rights unassign",
        ),
    }
}

/// O17, R5: the line an operation runs on — a branch over routes' merge on
/// the main line and its bringing in on the branch, whichever line it is
/// asked from (as [`crate::execute`] carries them out).
pub(crate) fn line_of<'a>(op: &'a Op, line: &'a str) -> &'a str {
    match op {
        Op::MergeRouteBranch { .. } => ohl_session::versions::MAIN,
        // The marks are the main line's.
        Op::MarkUpToDate { .. } => ohl_session::versions::MAIN,
        Op::BringInRouteBranch { name, .. } => name,
        _ => line,
    }
}

/// O17, R5: branch over routes `name` of model `line` as the rights read
/// it — its maker and the routes it covers and has not merged yet (a
/// route it only reaches is covered by no grant on it: the store gives
/// grants on the covered routes).
pub(crate) fn branch_record(s: &Session, name: &str) -> Option<(String, Vec<String>)> {
    let b = s.route_branch(name).ok()?;
    let routes = b
        .covered
        .iter()
        .filter(|r| !b.merged.contains(*r))
        .cloned()
        .collect();
    Some((b.by, routes))
}

/// O17, R5: decides an act on branch over routes `name` of model `line`
/// before it runs (R4's one function): `rights` of its user, `places` the
/// server's; `of` the rights of another user (an approver, read again at
/// the merge).
pub(crate) fn check_route_branch(
    rights: &UserRights,
    line: &str,
    s: &Session,
    places: &Places,
    name: &str,
    act: &BranchAct,
) -> Result<(), String> {
    let user = rights.user();
    let Some((maker, routes)) = branch_record(s, name) else {
        // (As one its asker may not see.)
        return Err(HIDDEN_REFUSAL.to_owned());
    };
    let b = BranchRef {
        line,
        name,
        maker: &maker,
        routes: &routes,
    };
    let bt = Target::Branch(b);
    if !rights.allows(Permission::See, &bt) {
        // Not named (as an object one may not see).
        return Err(HIDDEN_REFUSAL.to_owned());
    }
    let refuse = |what: &str| {
        Err(format!(
            "{user} may not {what} branch \"{name}\" (its maker, its members and its routes' \
             admins do, by their rights on it)"
        ))
    };
    match act {
        BranchAct::Work | BranchAct::Merge => {
            if !rights.allows(Permission::Edit, &bt) {
                return refuse("work on");
            }
        }
        BranchAct::Manage | BranchAct::Widen(_) | BranchAct::Close => {
            if !rights.allows(Permission::ManageRights, &bt) {
                return refuse("change");
            }
        }
        BranchAct::Approve(route) => {
            let routes: Vec<String> = match route {
                Some(r) => vec![r.clone()],
                // (The whole review: every route it changed.)
                None => s
                    .route_approvals(name)
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .map(|a| a.route)
                    .collect(),
            };
            for r in &routes {
                may_approve(rights, &b, r)?;
            }
        }
    }
    match act {
        BranchAct::Widen(route) => {
            check_working_set(rights, line, std::slice::from_ref(route), places)
        }
        BranchAct::Close => {
            for r in &routes {
                let whole = Target::Route { line, route: r };
                if !rights.allows(Permission::Edit, &whole) {
                    return Err(format!(
                        "{user} may not tag route {r}: closing a stage tags each of its routes"
                    ));
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// O17, R5: the built or protected routes `guarded` a merge of branch
/// over routes `name` by `merger` may change without being their route
/// admin: those whose part on the branch, as it is now, was approved by
/// somebody else than its maker and the one merging, who may still
/// approve it (`rights_of`: their rights now), and rejected by nobody.
pub(crate) fn approved_routes(
    s: &Session,
    line: &str,
    name: &str,
    merger: &str,
    rights_of: &mut dyn FnMut(&str) -> Arc<UserRights>,
) -> Result<BTreeSet<String>, String> {
    let Some((maker, routes)) = branch_record(s, name) else {
        return Ok(BTreeSet::new());
    };
    let b = BranchRef {
        line,
        name,
        maker: &maker,
        routes: &routes,
    };
    let mut out = BTreeSet::new();
    for a in s.route_approvals(name).map_err(|e| e.to_string())? {
        if !a.needed || !a.rejected.is_empty() {
            continue;
        }
        let by_other = a
            .approved
            .iter()
            .filter(|u| **u != merger && **u != maker)
            .any(|u| may_approve(&rights_of(u), &b, &a.route).is_ok());
        if by_other {
            out.insert(a.route);
        }
    }
    Ok(out)
}

/// O17, R5: a branch over routes as the rights read it, its strings kept.
pub(crate) struct BranchOf<'a> {
    pub(crate) line: &'a str,
    pub(crate) name: &'a str,
    pub(crate) maker: String,
    /// The routes it covers and has not merged yet.
    pub(crate) routes: Vec<String>,
}

impl<'a> BranchOf<'a> {
    /// Branch `name` of model `line` (none: no such branch).
    pub(crate) fn read(s: &Session, line: &'a str, name: &'a str) -> Option<Self> {
        let (maker, routes) = branch_record(s, name)?;
        Some(Self {
            line,
            name,
            maker,
            routes,
        })
    }

    /// Branch `name` of model `line` from its record.
    pub(crate) fn of(
        line: &'a str,
        name: &'a str,
        b: &ohl_session::route_branches::RouteBranch,
    ) -> Self {
        Self {
            line,
            name,
            maker: b.by.clone(),
            routes: b
                .covered
                .iter()
                .filter(|r| !b.merged.contains(*r))
                .cloned()
                .collect(),
        }
    }

    pub(crate) fn as_ref(&self) -> BranchRef<'_> {
        BranchRef {
            line: self.line,
            name: self.name,
            maker: &self.maker,
            routes: &self.routes,
        }
    }

    /// May `rights` see it?
    pub(crate) fn seen(&self, rights: &UserRights) -> bool {
        rights.allows(Permission::See, &Target::Branch(self.as_ref()))
    }

    /// May `rights` know object `kind`/`id` of it: seen as on main, or by
    /// the grants on the branch. (Its maker knows what they made there.)
    pub(crate) fn shows(&self, rights: &UserRights, places: &Places, kind: Kind, id: &str) -> bool {
        if rights.user() != self.maker && untold(rights, kind, places.get(kind, id)) {
            return false;
        }
        let t = target(self.line, kind, id, places.get(kind, id));
        rights.allows(Permission::See, &t)
            || allows_on(rights, Permission::See, &t, Some(&self.as_ref()))
    }

    /// [`BranchOf::shows`], and an object the branch **added** (`added`: the
    /// routes it lies on there) by those routes: main has no place for it,
    /// and who reviews its route is to see it. Not to who is denied a place
    /// within a route: whether it lies there is not known here.
    pub(crate) fn shows_added(
        &self,
        rights: &UserRights,
        places: &Places,
        (kind, id): (Kind, &str),
        added: Option<&[String]>,
    ) -> bool {
        if self.shows(rights, places, kind, id) {
            return true;
        }
        let Some(routes) = added else { return false };
        if places.get(kind, id).is_some() || !ROUTED.contains(&kind) || rights.denies_places() {
            return false;
        }
        let at = Placement {
            bounds: None,
            routes,
        };
        let t = Target::object(self.line, kind, id, at);
        rights.allows(Permission::See, &t)
            || allows_on(rights, Permission::See, &t, Some(&self.as_ref()))
    }

    /// May `rights` know route `route` of it (empty, the model's own
    /// history, names nothing)?
    pub(crate) fn shows_route(&self, rights: &UserRights, places: &Places, route: &str) -> bool {
        route.is_empty()
            || self.shows(rights, places, Kind::Route, route)
            || allows_on(
                rights,
                Permission::See,
                &Target::Route {
                    line: self.line,
                    route,
                },
                Some(&self.as_ref()),
            )
    }
}

/// O17, R5: the branches over routes of model `line` that `rights` may
/// see, with their refs per route and the routes waiting for an approval
/// (the routes the asker may see).
pub(crate) fn route_branch_rows(
    rights: &UserRights,
    line: &str,
    s: &Session,
    places: &Places,
) -> Result<Vec<crate::RouteBranchRow>, String> {
    let mut out = Vec::new();
    // Only where a route of the model is built or protected, or a part of
    // the branch was rejected (else none waits; the branches' route trees
    // are not read).
    let guarded = s.branch_rules_outside().is_some_and(|g| !g.is_empty());
    let rejects = s.branches_with_rejects().map_err(|e| e.to_string())?;
    let all = rights.sees_whole_line(line);
    for (name, b) in s.route_branches().map_err(|e| e.to_string())? {
        let br = BranchOf::of(line, &name, &b);
        if !br.seen(rights) {
            continue;
        }
        let shown = |r: &str| all || br.shows_route(rights, places, r);
        let open = b.state == ohl_session::route_branches::BranchState::Open;
        let parts: Vec<_> = (open && (guarded || rejects.contains(&name)))
            .then(|| s.route_approvals(&name).ok())
            .flatten()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| shown(&a.route))
            .collect();
        let of = |f: &dyn Fn(&ohl_session::branch_rights::ApprovalState) -> bool| -> Vec<String> {
            parts
                .iter()
                .filter(|a| f(a))
                .map(|a| a.route.clone())
                .collect()
        };
        let rejected = of(&|a| !a.rejected.is_empty());
        let waiting = of(&|a| a.needed && (a.approved.is_empty() || !a.rejected.is_empty()));
        let routes = b
            .covered
            .iter()
            .filter(|r| shown(r))
            .map(|r| crate::RouteRef {
                route: r.clone(),
                base: b.bases.get(r).cloned(),
                merged: b.merged.contains(r),
            })
            .collect();
        out.push(crate::RouteBranchRow {
            maker: b.by.clone(),
            state: match b.state {
                ohl_session::route_branches::BranchState::Open => "open",
                ohl_session::route_branches::BranchState::Stage => "stage",
                ohl_session::route_branches::BranchState::Merged => "merged",
                ohl_session::route_branches::BranchState::Dropped => "dropped",
            }
            .to_owned(),
            parent: b.parent.clone(),
            description: b.description.clone(),
            routes,
            waiting,
            rejected,
            name,
            team: None,
        });
    }
    Ok(out)
}

/// Whether `rights` may know of branch over routes `name` of model `line`
/// (none of that name: no).
pub(crate) fn branch_seen(rights: &UserRights, line: &str, s: &Session, name: &str) -> bool {
    s.route_branches().is_ok_and(|all| {
        all.get(name).is_some_and(|b| {
            let mut of = BranchOf::of(line, name, b);
            // The routes it has brought to main too: just merged, it is
            // told to who saw it.
            of.routes = b.covered.iter().cloned().collect();
            of.seen(rights)
        })
    })
}

/// O17, R3 and R5: branch `name`'s page (*What this branch changes*) as
/// `rights` may see it: hidden objects counted, never named, and what only
/// they would tell left out (hidden routes, other branches). Who sees the
/// whole model reads the page the session keeps. Refused as
/// [`HIDDEN_REFUSAL`] for who may not see the branch, or when there is
/// none.
pub(crate) fn seen_branch_page(
    rights: &UserRights,
    line: &str,
    s: &Session,
    places: &Places,
    name: &str,
) -> Result<ohl_session::branch_page::BranchPage, String> {
    let br = BranchOf::read(s, line, name)
        .filter(|b| b.seen(rights))
        .ok_or_else(|| HIDDEN_REFUSAL.to_owned())?;
    if rights.sees_whole_line(line) {
        return s.branch_page(name).map_err(|e| e.to_string());
    }
    let added = s.branch_added(name).map_err(|e| e.to_string())?;
    let shown = |k: Kind, id: &str| {
        let on = added.get(&(k, id.to_owned())).map(Vec::as_slice);
        br.shows_added(rights, places, (k, id), on)
    };
    let mut page = s.branch_page_for(name, &shown).map_err(|e| e.to_string())?;
    page.keep_shown(
        &|r| br.shows_route(rights, places, r),
        &|a| shown(Kind::Alignment, a),
        &|other| BranchOf::read(s, line, other).is_some_and(|b| b.seen(rights)),
    );
    Ok(page)
}

/// O17, R5: what branch over routes `name` of model `line` changes, for a
/// map's overlay — from its page (kept per command, R3), each object
/// placed on the branch (one deleted: where main has it); objects
/// `rights` may not see counted, never named.
pub(crate) fn branch_overlay(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    places: &Places,
    name: &str,
) -> Result<crate::BranchOverlay, String> {
    let page = seen_branch_page(rights, line, s, places, name)?;
    let keys: Vec<(Kind, String)> = page
        .objects
        .iter()
        .filter_map(|o| Some((Kind::parse(&o.kind).ok()?, o.id.clone())))
        .collect();
    let here = s
        .with_line(name, |s| {
            let mut p = Places::default();
            p.update(s, &keys);
            Ok(p)
        })
        .map_err(|e| e.to_string())?;
    let objects = page
        .objects
        .iter()
        .map(|o| {
            let place = Kind::parse(&o.kind)
                .ok()
                .and_then(|k| here.get(k, &o.id).or_else(|| places.get(k, &o.id)));
            crate::OverlayObject {
                kind: o.kind.clone(),
                id: o.id.clone(),
                how: o.how.as_str().to_owned(),
                bounds: place
                    .and_then(|p| p.bounds)
                    .map(|b| [b.min[0], b.min[1], b.max[0], b.max[1]]),
                routes: o.routes.clone(),
            }
        })
        .collect();
    Ok(crate::BranchOverlay {
        covered: page.covered.clone(),
        reached: page.reached.clone(),
        objects,
        hidden: page.hidden,
    })
}

/// O17, R5: the rights' target of `t` on branch `on` (none: as asked, on
/// main).
fn allows_on(rights: &UserRights, p: Permission, t: &Target, on: Option<&BranchRef>) -> bool {
    match on {
        Some(b) => rights.allows(
            p,
            &Target::OnBranch {
                branch: *b,
                target: t,
            },
        ),
        None => rights.allows(p, t),
    }
}

/// Phase 9: what the libraries need of an operation on project line
/// `branch` of model `line` before it runs — a library file of a locked
/// kind or a draft by [`LibraryState::check_file`]; a branch holding a
/// pending draft not submitted for review nor merged into main.
pub(crate) fn check_library_need(
    lib: &LibraryState,
    user: &str,
    line: &str,
    branch: &str,
    op: &Op,
    s: &Session,
) -> Result<(), String> {
    let main = ohl_session::versions::MAIN;
    let blocked = |from: &str| -> Result<(), String> {
        // A tag or a revision: its library files are decided as they come
        // in (a draft reaching main pending is refused then).
        let Ok(files) = s.line_library_all(from) else {
            return Ok(());
        };
        let pending = lib.pending_drafts(&files);
        if pending.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "branch {from} holds pending library drafts ({}): it is not reviewed or \
                 merged into {main} until they are granted, or taken out of it",
                pending.join(", ")
            ))
        }
    };
    match op {
        Op::PutLibrary { kind, name, text } => {
            lib.check_file(user, line, branch, kind, name, Some(text))?;
            // (No object is told as changed by it: decided here, against the
            // file as the project line has it.)
            let id = format!("{kind}/{name}");
            let old = s.line_object_value(branch, Kind::Library, &id);
            let old = old.as_ref().and_then(|v| v.get_str("text"));
            let before = ohl_session::country::named_in(kind, &old.unwrap_or_default());
            let now = ohl_session::country::named_in(kind, text);
            check_new_uses(lib, Kind::Library, &id, now, &before)
        }
        Op::DeleteLibrary { kind, name } => lib.check_file(user, line, branch, kind, name, None),
        Op::SubmitReview { branch: from, .. } => blocked(from),
        Op::Merge { other, .. } if branch == main => blocked(other),
        Op::BringIn { from, .. } if branch == main => blocked(from),
        _ => Ok(()),
    }
}

/// Phase 9: how the objects a command changed are decided for the
/// libraries — its library files by [`LibraryState::check_file`] (but
/// Update library pins', the server's own), and no element starting to
/// use a withdrawn entry.
pub(crate) struct LibCheck<'a> {
    pub(crate) state: &'a LibraryState,
    pub(crate) branch: &'a str,
    pub(crate) pins: bool,
    /// What each element of main used before the command.
    pub(crate) before: &'a UsesCache,
}

/// What each element of a model's main branch uses of the libraries
/// (library kind, entry), those using something only; a foundation in its
/// files too, which names entries of the library of foundation parts.
pub(crate) type UsesCache = HashMap<(Kind, String), Vec<(&'static str, String)>>;

const USING: [Kind; 4] = [Kind::Section, Kind::Jumper, Kind::Structure, Kind::Spacer];

/// Whether object `kind`/`id` can use entries of the libraries.
fn can_use(kind: Kind, id: &str) -> bool {
    let foundation = || (id.split_once('/')).is_some_and(|(k, _)| k == FOUNDATION_KINDS[0]);
    USING.contains(&kind) || kind == Kind::Library && foundation()
}

/// What object `kind`/`id` of `s`'s line worked on uses of the libraries.
fn uses_in(s: &Session, kind: Kind, id: &str) -> Vec<(&'static str, String)> {
    let Some(v) = s.object_value(kind, id).filter(|_| can_use(kind, id)) else {
        return Vec::new();
    };
    if kind != Kind::Library {
        return ohl_session::country::uses_of(kind, &v.value());
    }
    let text = v.get_str("text").unwrap_or_default();
    ohl_session::country::named_in(FOUNDATION_KINDS[0], &text)
}

/// The uses of every element of `s`'s line worked on.
pub(crate) fn uses_cache(s: &Session) -> UsesCache {
    let keys: Vec<(Kind, String)> = s
        .object_keys()
        .filter(|(k, id)| can_use(*k, id))
        .cloned()
        .collect();
    let mut out = UsesCache::new();
    for (k, id) in keys {
        let u = uses_in(s, k, &id);
        if !u.is_empty() {
            out.insert((k, id), u);
        }
    }
    out
}

/// The elements among `objects` whose uses changed, `cache` brought up
/// to date.
pub(crate) fn uses_changed(
    s: &Session,
    cache: &mut UsesCache,
    objects: &[(Kind, String)],
) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    for key in objects {
        if !can_use(key.0, &key.1) {
            continue;
        }
        let now = uses_in(s, key.0, &key.1);
        let was = cache.get(key).cloned().unwrap_or_default();
        if now != was {
            if now.is_empty() {
                cache.remove(key);
            } else {
                cache.insert(key.clone(), now);
            }
            out.push(key.clone());
        }
    }
    out
}

/// O17, C3's question 20: the library kinds whose entries only sections
/// and jumpers name, by id — their wires and their span points' and
/// spreads' objects. Nothing else names them: a structure type names its
/// insulators, steel sections and bolts (uses the use index does not
/// see), weather and load cases are the line's as a whole.
pub(crate) const SECTION_KINDS: [&str; 2] = ["cables", "objects"];

/// O17, C3's question 16 under question 20's rule: whether the routes'
/// library entries changed by Update library pins (`entries`: object id,
/// entry after — none: removed) change no library entry in use: every
/// entry, before and after, of a kind of [`SECTION_KINDS`] and of an id no
/// element uses (`uses`; whichever route it is on: the safe side). None
/// changed: yes.
pub(crate) fn route_entries_change_nothing_in_use(
    s: &Session,
    uses: &UsesCache,
    entries: &[(String, Option<ohl_session::country::RouteEntry>)],
) -> bool {
    if entries.is_empty() {
        return true;
    }
    let before: BTreeMap<String, ohl_session::country::RouteEntry> = s
        .route_entries_kept()
        .into_iter()
        .map(|e| (e.id(), e))
        .collect();
    let mut touched: Vec<(String, String)> = Vec::new();
    for (id, after) in entries {
        for e in [before.get(id), after.as_ref()].into_iter().flatten() {
            touched.push((e.kind.clone(), e.entry.clone()));
        }
    }
    if !touched
        .iter()
        .all(|(k, _)| SECTION_KINDS.contains(&k.as_str()))
    {
        return false;
    }
    !uses.values().any(|used| {
        used.iter()
            .any(|(kind, id)| touched.iter().any(|(k, e)| k == kind && e == id))
    })
}

/// O17, C3's question 20: whether Update library pins making `changes`
/// (kind, file, text — none: removed) in `s`'s main branch changes **no
/// library entry in use** (`uses`: what each element uses), so that it
/// goes in place rather than as a change of the libraries at large:
///
/// - every file it puts, replaces or removes is of a kind of
///   [`SECTION_KINDS`], and the kind holds files before and after (none
///   left, the engine would read the shipped library instead);
/// - in each such file the entries in use are the same, id and version
///   ([`ohl_session::country::entries`]), before and after — none added to
///   it, none taken from it — and where it holds one, what the file says
///   outside its entries too ([`ohl_session::country::outside_entries`]).
///
/// Every section and jumper then reads its entries as before: nothing
/// solved, drawn or checked changes. A file that cannot be read: no.
pub(crate) fn pins_change_nothing_in_use(
    s: &Session,
    uses: &UsesCache,
    changes: &[(String, String, Option<String>)],
) -> bool {
    use ohl_session::country::{entries, outside_entries};
    if changes.is_empty()
        || !changes
            .iter()
            .all(|(kind, _, _)| SECTION_KINDS.contains(&kind.as_str()))
    {
        return false;
    }
    let mut in_use: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for used in uses.values() {
        for (kind, id) in used {
            if SECTION_KINDS.contains(kind) {
                in_use.entry(kind).or_default().insert(id.as_str());
            }
        }
    }
    let none = BTreeSet::new();
    let kinds: BTreeSet<&str> = changes.iter().map(|(k, _, _)| k.as_str()).collect();
    for kind in kinds {
        let Ok(files) = s.library_files(kind) else {
            return false;
        };
        let mut after: BTreeMap<&str, Option<&str>> = files
            .iter()
            .map(|(f, t)| (f.as_str(), Some(t.as_str())))
            .collect();
        for (k, f, t) in changes {
            if k == kind {
                after.insert(f.as_str(), t.as_deref());
            }
        }
        if files.is_empty() || after.values().all(Option::is_none) {
            return false;
        }
        let used = in_use.get(kind).unwrap_or(&none);
        // A file's entries in use (id, version) and, when it holds one,
        // what it says outside its entries.
        let read = |file: &str, text: Option<&str>| -> Option<(Vec<(String, String)>, String)> {
            let Some(text) = text else {
                return Some((Vec::new(), String::new()));
            };
            let mut mine: Vec<(String, String)> = entries(file, text)
                .ok()?
                .into_iter()
                .filter(|e| used.contains(e.id.as_str()))
                .map(|e| (e.id, e.version))
                .collect();
            mine.sort();
            let outside = if mine.is_empty() {
                String::new()
            } else {
                outside_entries(file, text).ok()?
            };
            Some((mine, outside))
        };
        for (k, f, t) in changes {
            if k != kind {
                continue;
            }
            let was = files.iter().find(|(g, _)| g == f).map(|(_, x)| x.as_str());
            match (read(f, was), read(f, t.as_deref())) {
                (Some(a), Some(b)) if a == b => {}
                _ => return false,
            }
        }
    }
    true
}

/// Phase 11 (the questions of phase 7, decided conservatively):
/// the rule of `op` on project line `branch` of a model, branches over a
/// working set considered — **a commit needs edit only on what it
/// records**; a branch over a working set is made by whoever may edit on
/// each of its routes, its commands, commits, reviews and merges are its
/// maker's and its team's, deleting, renaming or describing it its
/// maker's; merging it into main needs only what the merge changes there;
/// changes brought into it from main are main's. Tags, branches without a
/// working set, rollbacks, reverts and reviews' merges need the line
/// whole, as before.
pub(crate) fn need_on(op: &Op, branch: &str, s: &Session) -> (Need, Option<Member>) {
    let main = ohl_session::versions::MAIN;
    // O17, R5: a branch over routes is worked on by the rights on it.
    let routed = |b: &str| b != main && s.route_branch(b).is_ok();
    let work = |b: &str| Some(Member::RouteBranch(b.to_owned()));
    match op {
        Op::Do { .. } | Op::Undo | Op::Redo if routed(branch) => {
            return (Need::Objects, work(branch));
        }
        Op::Commit { .. } if routed(branch) => return (Need::Recorded, work(branch)),
        Op::Merge { .. } | Op::BringIn { .. } if routed(branch) => {
            return (Need::IntoBranch, work(branch));
        }
        Op::SubmitReview { branch: b, .. } if routed(b) => return (Need::Objects, work(b)),
        // Into main only by its own merge (its routes' approvals).
        Op::Merge { other: b, .. } | Op::BringIn { from: b, .. } if routed(b) => {
            return (
                Need::Refused(
                    "a branch over routes goes into the routes' mains by Merge branch over \
                     routes (each built or protected route's part approved)",
                ),
                None,
            );
        }
        _ => {}
    }
    let scoped = |b: &str| s.branch_scope(b).is_some();
    let team = |b: &str| scoped(b).then(|| Member::Team(b.to_owned()));
    match op {
        Op::Do { .. } | Op::Undo | Op::Redo => (Need::Objects, team(branch)),
        Op::Commit { .. } => (Need::Recorded, team(branch)),
        Op::DeleteLine { name } | Op::DeleteRef { name, .. } if scoped(name) => {
            (Need::Objects, Some(Member::Maker(name.clone())))
        }
        Op::RenameLine { from: name, .. } | Op::SetLineDescription { line: name, .. }
            if scoped(name) =>
        {
            (Need::Objects, Some(Member::Maker(name.clone())))
        }
        Op::SubmitReview { branch: b, .. } if scoped(b) => (Need::Objects, team(b)),
        Op::Merge { other, .. } if scoped(branch) => {
            let _ = other;
            (Need::IntoBranch, team(branch))
        }
        Op::BringIn { .. } if scoped(branch) => (Need::IntoBranch, team(branch)),
        Op::Merge { other: b, .. } | Op::BringIn { from: b, .. } if branch == main && scoped(b) => {
            // Its maker or team merges it (others through a review).
            (Need::Objects, team(b))
        }
        _ => (need(op), None),
    }
}

/// Whether `user` may act on branch-over-a-working-set `m` of `s`: its
/// maker, or (for its work) a user named in its team or in one of its
/// groups (`data`).
pub(crate) fn check_member(
    data: &ohl_session::rights::RightsData,
    s: &Session,
    m: &Member,
    user: &str,
) -> Result<(), String> {
    let (name, team_too) = match m {
        Member::Maker(n) => (n, false),
        Member::Team(n) => (n, true),
        // Decided by the rights on it ([`check_route_branch`]).
        Member::RouteBranch(_) => return Ok(()),
    };
    let Some(scope) = s.branch_scope(name) else {
        return Ok(());
    };
    if scope.by == user {
        return Ok(());
    }
    if team_too {
        let groups = data.groups_of(user);
        if scope
            .team
            .iter()
            .any(|t| t == user || groups.contains(t.as_str()))
        {
            return Ok(());
        }
    }
    Err(format!(
        "branch {name} is {}'s{}: {user} may not work on it",
        scope.by,
        if team_too { " and its team's" } else { "" }
    ))
}

/// C2 of the one country-wide model (2026-12-10): a command on the main
/// line changing objects of a **built or protected route** (`guarded`, the
/// model's) — an object on it before or after the command, the route
/// itself, or the model's settings and library files (every route's
/// results may change) — is refused unless its user is that route's admin
/// (edit and manage rights on the route whole); its changes otherwise come
/// through an approved review (as a protected main line's). Decided in the
/// command's unit of work, after its objects. A route the user may not
/// see is not named.
pub(crate) fn check_guarded_routes(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    before: &Places,
    changed: &[(Kind, String)],
    guarded: &BTreeMap<&str, &RouteSettings>,
) -> Result<(), String> {
    if guarded.is_empty() || changed.is_empty() {
        return Ok(());
    }
    let mut after = Places::default();
    after.update(s, changed);
    guarded_by_change(rights, line, changed, [before, &after], guarded)
}

/// [`check_guarded_routes`] of the objects `changed`, placed before and
/// after (`places`): of a command carried out, or of a merge worked out.
pub(crate) fn guarded_by_change(
    rights: &UserRights,
    line: &str,
    changed: &[(Kind, String)],
    places: [&Places; 2],
    guarded: &BTreeMap<&str, &RouteSettings>,
) -> Result<(), String> {
    let mut touched: BTreeSet<&str> = BTreeSet::new();
    if changed
        .iter()
        .any(|(k, _)| matches!(k, Kind::Meta | Kind::Library) || settings(*k))
    {
        touched.extend(guarded.keys().copied());
    } else {
        for (k, id) in changed {
            if *k == Kind::Route
                && let Some((r, _)) = guarded.get_key_value(id.as_str())
            {
                touched.insert(r);
            }
            for p in places.iter().filter_map(|p| p.get(*k, id)) {
                for r in p.routes.iter() {
                    if let Some((r, _)) = guarded.get_key_value(r.as_str()) {
                        touched.insert(r);
                    }
                }
            }
        }
    }
    guard(rights, line, touched, places[0], guarded)
}

/// C3 of the one country-wide model (decided 2026-12-10, question 6): a
/// command leaving a route's own parameters differing from its model's on
/// a parameter locked for the network (`locked`) is refused unless its
/// user is a network admin. A route taking the model's parameters, or
/// differing on unlocked ones only, passes.
pub(crate) fn check_locked_parameters(
    rights: &UserRights,
    s: &Session,
    changed: &[(Kind, String)],
    locked: &BTreeSet<String>,
) -> Result<(), String> {
    if locked.is_empty()
        || !changed.iter().any(|(k, _)| *k == Kind::Route)
        || rights.allows(Permission::ManageRights, &Target::Network)
    {
        return Ok(());
    }
    let line = s.line();
    let own = line.parameters();
    for (k, id) in changed {
        if *k != Kind::Route {
            continue;
        }
        let Some(p) = line
            .routes
            .iter()
            .find(|r| &r.id == id)
            .and_then(|r| r.parameters.as_ref())
        else {
            continue;
        };
        let differ: Vec<&str> = p
            .differing(&own)
            .into_iter()
            .filter(|n| locked.contains(*n))
            .map(ohl_line::parameters::Parameters::words)
            .collect();
        if !differ.is_empty() {
            return Err(format!(
                "route {id}: {} locked for the network — a route's own may not differ from the \
                 model's (a network admin changes it)",
                differ.join(", ")
            ));
        }
    }
    Ok(())
}

/// C2: a change of model `line`'s settings (not objects: every route's
/// results may change) on main while a route of it is built or protected
/// — refused unless its user is the admin of each such route.
pub(crate) fn check_guarded_settings(
    rights: &UserRights,
    line: &str,
    places: &Places,
    guarded: &BTreeMap<&str, &RouteSettings>,
) -> Result<(), String> {
    guard(
        rights,
        line,
        guarded.keys().copied().collect(),
        places,
        guarded,
    )
}

/// Route `route` marked up to date while it is built or protected: by its
/// route admin only, as its changes on main.
pub(crate) fn check_guarded_mark(
    rights: &UserRights,
    line: &str,
    route: &str,
    places: &Places,
    guarded: &BTreeMap<&str, &RouteSettings>,
) -> Result<(), String> {
    let touched = guarded
        .keys()
        .copied()
        .filter(|r| *r == route)
        .collect::<BTreeSet<&str>>();
    if touched.is_empty() {
        return Ok(());
    }
    guard(rights, line, touched, places, guarded).map_err(|why| {
        if why == HIDDEN_REFUSAL {
            why
        } else {
            format!(
                "route {route} is {}: its route admin marks it up to date",
                guarded[route].guard_word()
            )
        }
    })
}

/// Each route of `touched` passed by its route admin only.
fn guard(
    rights: &UserRights,
    line: &str,
    touched: BTreeSet<&str>,
    before: &Places,
    guarded: &BTreeMap<&str, &RouteSettings>,
) -> Result<(), String> {
    for r in touched {
        let whole = Target::Route { line, route: r };
        if rights.allows(Permission::Edit, &whole)
            && rights.allows(Permission::ManageRights, &whole)
        {
            continue;
        }
        return Err(
            if sees(rights, line, Kind::Route, r, before.get(Kind::Route, r)) {
                format!(
                    "route {r} is {}: its changes come through an approved review, or from its \
                     route admin (make the change on a branch of your own and submit it for \
                     review)",
                    guarded[r].guard_word()
                )
            } else {
                HIDDEN_REFUSAL.to_owned()
            },
        );
    }
    Ok(())
}

/// Phase 11: the objects a commit on project line `branch` records — its
/// changes since its revision — decided as edits (`create` for one the
/// revision lacks, `delete` for one gone, `edit` for one changed; places
/// as the server keeps them, main's, else the object's own on the
/// branch).
pub(crate) fn check_recorded(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    branch: &str,
    places: &Places,
    on: Option<&BranchRef>,
) -> Result<(), String> {
    let changed = s.uncommitted(branch).map_err(|e| e.to_string())?;
    if changed.is_empty() {
        return Ok(());
    }
    let user = rights.user();
    s.with_line(branch, |s| {
        let keys: Vec<(Kind, String)> = changed.iter().map(|(k, _, _)| k.clone()).collect();
        let mut here = Places::default();
        here.update(s, &keys);
        for ((kind, id), was, is) in &changed {
            let place = places.get(*kind, id).or_else(|| here.get(*kind, id));
            let p = match (was, is) {
                (false, true) => Permission::Create,
                (true, false) => Permission::Delete,
                _ => Permission::Edit,
            };
            let t = target(line, *kind, id, place);
            if !allows_on(rights, p, &t, on) {
                return Err(ohl_session::SessionError::Refused(
                    if allows_on(rights, Permission::See, &t, on) {
                        format!(
                            "{user} may not commit: it records {} of {} {id} (no assignment \
                             gives it there)",
                            p.as_str(),
                            kind.as_str()
                        )
                    } else {
                        HIDDEN_REFUSAL.to_owned()
                    },
                ));
            }
        }
        Ok(())
    })
    .map_err(|e| e.to_string())
}

/// Phase 11: may `rights` make a branch over `routes` of model `line`?
/// Each route seen, with at least one object on it they may edit (the
/// places as the server keeps them).
pub(crate) fn check_working_set(
    rights: &UserRights,
    line: &str,
    routes: &[String],
    places: &Places,
) -> Result<(), String> {
    let user = rights.user();
    for r in routes {
        let seen = sees(rights, line, Kind::Route, r, places.get(Kind::Route, r));
        let editable = seen
            && places.iter().any(|((k, id), p)| {
                p.routes.iter().any(|x| x == r)
                    && rights.allows(Permission::Edit, &target(line, *k, id, Some(p)))
            });
        if !seen {
            return Err(HIDDEN_REFUSAL.to_owned());
        }
        if !editable {
            return Err(format!(
                "{user} may edit nothing of route {r}: a branch over it is not theirs to make"
            ));
        }
    }
    Ok(())
}

/// Decides operation `op` of `rights` on model `line` before it runs, by
/// its rule `need` ([`need_on`]).
pub(crate) fn check_need_with(
    rights: &UserRights,
    line: &str,
    op: &Op,
    s: &Session,
    places: &Places,
    need: Need,
) -> Result<(), String> {
    let user = rights.user();
    match need {
        Need::RouteBranch { name, act } => check_route_branch(rights, line, s, places, &name, &act),
        Need::NewRouteBranch { routes, from } => {
            if routes.is_empty() {
                return Err("a branch over routes covers at least one route".into());
            }
            check_working_set(rights, line, &routes, places)?;
            // A stage: its parent seen.
            if let Some((maker, covered)) = branch_record(s, &from) {
                let b = BranchRef {
                    line,
                    name: &from,
                    maker: &maker,
                    routes: &covered,
                };
                if !rights.allows(Permission::See, &Target::Branch(b)) {
                    return Err(HIDDEN_REFUSAL.to_owned());
                }
            }
            Ok(())
        }
        Need::RouteTag(route) => {
            let t = if route.is_empty() {
                target(line, Kind::Meta, "line", None)
            } else {
                Target::Route {
                    line,
                    route: &route,
                }
            };
            if rights.allows(Permission::Edit, &t) {
                Ok(())
            } else if route.is_empty()
                || sees(
                    rights,
                    line,
                    Kind::Route,
                    &route,
                    places.get(Kind::Route, &route),
                )
            {
                Err(format!(
                    "{user} may not tag {}: a route's tag is made by who edits the route",
                    if route.is_empty() {
                        "the model's own history".to_owned()
                    } else {
                        format!("route {route}")
                    }
                ))
            } else {
                Err(HIDDEN_REFUSAL.to_owned())
            }
        }
        Need::Mark(route) => {
            let place = places.get(Kind::Route, &route);
            // (A route that is not there: the same words.)
            if place.is_none() || !sees(rights, line, Kind::Route, &route, place) {
                return Err(HIDDEN_REFUSAL.to_owned());
            }
            let whole = Target::Route {
                line,
                route: &route,
            };
            if rights.allows(Permission::Edit, &whole) {
                Ok(())
            } else {
                Err(format!(
                    "{user} may not mark route {route} up to date: who edits the whole route \
                     does, after checking it again"
                ))
            }
        }
        Need::Snapshot => {
            if rights.allows(Permission::ManageRights, &Target::Network) {
                Ok(())
            } else {
                Err(format!(
                    "{user} may not take a network snapshot: network admins only"
                ))
            }
        }
        Need::Recorded | Need::WorkingSet | Need::IntoBranch => {
            if rights.model_role(line).is_none() {
                return Err(format!("{user} has no rights on line {line}"));
            }
            Ok(())
        }
        Need::Objects => {
            if rights.model_role(line).is_none() {
                return Err(format!("{user} has no rights on line {line}"));
            }
            Ok(())
        }
        Need::Line(perms) => {
            for p in perms {
                if !rights.allows(*p, &Target::Line(line)) {
                    return Err(format!(
                        "{user} may not {}: it needs {} on line {line} whole",
                        op.describe(),
                        p.as_str()
                    ));
                }
            }
            Ok(())
        }
        Need::Settings => {
            let t = target(line, Kind::Meta, "line", None);
            if rights.allows(Permission::Edit, &t) {
                Ok(())
            } else {
                Err(format!("{user} may not change line {line}'s settings"))
            }
        }
        Need::Library { kind, file, delete } => {
            let id = format!("{kind}/{file}");
            let exists = s.has_object(Kind::Library, &id);
            let p = match (delete, exists) {
                (true, _) => Permission::Delete,
                (false, true) => Permission::Edit,
                (false, false) => Permission::Create,
            };
            let t = Target::Library {
                line,
                kind: &kind,
                file: &file,
                entry: None,
            };
            if rights.allows(p, &t) {
                Ok(())
            } else if rights.allows(Permission::See, &t) {
                Err(format!(
                    "{user} may not {} library {kind}/{file} of line {line}",
                    p.as_str()
                ))
            } else {
                Err(HIDDEN_REFUSAL.to_owned())
            }
        }
        Need::Refused(why) => Err(why.to_owned()),
    }
}

/// Decides every object a command changed (`changed`), on `s` as it is
/// now (after) and `before` as it was: `create` for a new one, `delete`
/// for one gone, `edit` for one changed (both places).
///
/// Phase 11 (decision on question 1 of phase 7): a new object refused by
/// the rights as they were is decided again by `again` — the user's
/// rights with their parts of routes worked out on the line as it is
/// after the command — so a designer of a part of a route may make new
/// objects inside it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check_objects(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    before: &Places,
    changed: &[(Kind, String)],
    lib: Option<&LibCheck>,
    again: Option<&dyn Fn(&mut Session) -> UserRights>,
    on: Option<&BranchRef>,
) -> Result<(), String> {
    let mut after = Places::default();
    after.update(s, changed);
    let user = rights.user();
    if let Some(lib) = lib {
        check_library_objects(lib, user, line, s, changed)?;
    }
    let mut after_rights: Option<UserRights> = None;
    for (kind, id) in changed {
        let b = before.get(*kind, id);
        let existed = b.is_some() || settings(*kind);
        let a = after.get(*kind, id);
        if !existed && a.is_some() {
            let t = target(line, *kind, id, a);
            if allows_on(rights, Permission::Create, &t, on) {
                continue;
            }
            if let Some(again) = again {
                let r = after_rights.get_or_insert_with(|| again(s));
                if allows_on(r, Permission::Create, &t, on) {
                    continue;
                }
            }
        }
    }
    for (kind, id) in changed {
        let b = before.get(*kind, id);
        let existed = b.is_some() || settings(*kind);
        let a = after.get(*kind, id);
        let exists = a.is_some();
        let decided = |p: Permission, place: Option<&Place>| -> Result<(), String> {
            let t = target(line, *kind, id, place);
            if allows_on(rights, p, &t, on) {
                Ok(())
            } else if allows_on(rights, Permission::See, &t, on) {
                Err(format!(
                    "{user} may not {} {} {id} of line {line} (no assignment gives it there)",
                    p.as_str(),
                    kind.as_str()
                ))
            } else {
                Err(HIDDEN_REFUSAL.to_owned())
            }
        };
        match (existed, exists) {
            (false, true) => {
                let t = target(line, *kind, id, a);
                let made = allows_on(rights, Permission::Create, &t, on)
                    || after_rights
                        .as_ref()
                        .is_some_and(|r| allows_on(r, Permission::Create, &t, on));
                if !made {
                    decided(Permission::Create, a)?;
                }
            }
            (true, false) => decided(Permission::Delete, b)?,
            (true, true) => {
                decided(Permission::Edit, b.or(a))?;
                decided(Permission::Edit, a)?;
            }
            (false, false) => {}
        }
    }
    Ok(())
}

/// A soft lock on object `kind`/`id` of project line `branch` of model
/// `line`: by who may edit the object there.
pub(crate) fn check_lock(
    rights: &UserRights,
    line: &str,
    s: &mut Session,
    places: &Places,
    branch: &str,
    kind: Kind,
    id: &str,
) -> Result<(), String> {
    let main = branch == ohl_session::versions::MAIN;
    let record = if main { None } else { branch_record(s, branch) };
    let on = record.as_ref().map(|(maker, routes)| BranchRef {
        line,
        name: branch,
        maker,
        routes,
    });
    let mut here = Places::default();
    if !main && s.is_line(branch) {
        s.with_line(branch, |s| {
            here.update(s, &[(kind, id.to_owned())]);
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    }
    let place = if main { places } else { &here }.get(kind, id);
    let t = target(line, kind, id, place);
    let user = rights.user();
    if place.is_some() && allows_on(rights, Permission::Edit, &t, on.as_ref()) {
        Ok(())
    } else if place.is_some() && allows_on(rights, Permission::See, &t, on.as_ref()) {
        Err(format!(
            "{user} may not edit {} {id} of line {line}, so holds no lock on it",
            kind.as_str()
        ))
    } else {
        Err(HIDDEN_REFUSAL.to_owned())
    }
}

/// No withdrawn entry among what object `kind`/`id` uses `now` and did not
/// `before`.
fn check_new_uses(
    lib: &LibraryState,
    kind: Kind,
    id: &str,
    now: Vec<(&'static str, String)>,
    before: &[(&'static str, String)],
) -> Result<(), String> {
    for used in now {
        let (k, entry) = &used;
        let withdrawn = lib.withdrawn.contains(&((*k).to_owned(), entry.clone()));
        if withdrawn && !before.contains(&used) {
            return Err(format!(
                "entry {entry} of library {k} is withdrawn: {} {id} may not start using it (pick \
                 another)",
                kind.as_str()
            ));
        }
    }
    Ok(())
}

/// The libraries' side of the objects a command changed ([`LibCheck`]).
fn check_library_objects(
    lib: &LibCheck,
    user: &str,
    line: &str,
    s: &Session,
    changed: &[(Kind, String)],
) -> Result<(), String> {
    for (kind, id) in changed {
        match kind {
            Kind::Library if !lib.pins => {
                let Some((k, name)) = id.split_once('/') else {
                    continue;
                };
                let value = s.object_value(*kind, id);
                let text = value.as_ref().and_then(|v| v.get_str("text"));
                lib.state
                    .check_file(user, line, lib.branch, k, name, text.as_deref())?;
            }
            // (Update library pins is the server's own.)
            Kind::Library => continue,
            _ => {}
        }
        let before = lib.before.get(&(*kind, id.clone()));
        let before = before.map_or(&[][..], Vec::as_slice);
        check_new_uses(lib.state, *kind, id, uses_in(s, *kind, id), before)?;
    }
    Ok(())
}

/// A message for `rights`: refused as [`HIDDEN_REFUSAL`] when it names an
/// object (of any model in `models`) the user may not see.
pub(crate) fn sanitise<'a>(
    rights: &UserRights,
    text: &str,
    models: impl Iterator<Item = (&'a str, &'a Places)>,
) -> String {
    if rights.sees_everything() {
        return text.to_owned();
    }
    // Its words, and those of `kind/id`.
    let mut named: Vec<&str> = words(text)
        .flat_map(|w| std::iter::once(w).chain(w.split('/')))
        .collect();
    named.sort_unstable();
    named.dedup();
    let mut hidden = false;
    for (line, places) in models {
        let unseen = |kind: Kind, id: &str| {
            places
                .get(kind, id)
                .is_some_and(|p| !sees(rights, line, kind, id, Some(p)))
        };
        hidden |= named.iter().any(|w| ROUTED.iter().any(|k| unseen(*k, w)))
            || (places.worded.iter()).any(|(k, id)| names_id(text, id) && unseen(*k, id));
    }
    if hidden {
        format!("refused: {HIDDEN_REFUSAL}")
    } else {
        text.to_owned()
    }
}

/// An object of a model as `rights` may hold it: a library entry of the
/// routes' own names only the routes they may see. `false`: it is of none.
fn seen_row(
    rights: &UserRights,
    line: &str,
    places: &Places,
    row: &mut ohl_session::working_set::Row,
) -> bool {
    if row.kind != Kind::Library || !ohl_session::country::is_route_entry_id(&row.id) {
        return true;
    }
    let routes = row.value.get_mut("routes").and_then(|r| r.as_array_mut());
    let Some(routes) = routes else {
        return false;
    };
    routes.retain(|r| {
        (r.as_str()).is_some_and(|r| sees(rights, line, Kind::Route, r, places.get(Kind::Route, r)))
    });
    !routes.is_empty()
}

/// `rows` (a replica's) as `rights` may hold them ([`seen_row`]).
pub(crate) fn keep_seen_rows(
    rights: &UserRights,
    line: &str,
    places: &Places,
    rows: &mut Vec<ohl_session::working_set::Row>,
) {
    if !rights.sees_whole_line(line) {
        rows.retain_mut(|r| seen_row(rights, line, places, r));
    }
}

/// The routes' own library entries among the keys of `extent`.
fn entries_in(extent: &Extent) -> impl Iterator<Item = &(Kind, String)> {
    let from = (
        Kind::Library,
        ohl_session::country::ROUTE_ENTRY_PREFIX.to_owned(),
    );
    (extent.keep.range(from..))
        .take_while(|(k, id)| *k == Kind::Library && ohl_session::country::is_route_entry_id(id))
}

/// What a replica made now holds (`sent`, of the objects as the model has
/// them), as `rights` may hold them ([`seen_row`]).
pub(crate) fn sent_seen(
    rights: &UserRights,
    line: &str,
    (look, places): (&ohl_session::working_set::Look<'_>, &Places),
    extent: &Extent,
    sent: &mut BTreeMap<(Kind, String), u64>,
) {
    if rights.sees_whole_line(line) {
        return;
    }
    for mut r in look.rows_of(entries_in(extent)) {
        let key = (r.kind, r.id.clone());
        if seen_row(rights, line, places, &mut r) {
            sent.insert(key, ohl_session::working_set::object_hash(&r.value));
        } else {
            sent.remove(&key);
        }
    }
}

/// The rows of a replica holding `sent`, as `rights` may hold them
/// ([`seen_row`]): the entries that change nothing of what it holds left
/// out, one of no route seen any more taken back, and where a route came
/// or went for it, the entries that name it given again.
pub(crate) fn rows_seen(
    rights: &UserRights,
    line: &str,
    (look, places): (&ohl_session::working_set::Look<'_>, &Places),
    extent: &Extent,
    sent: &BTreeMap<(Kind, String), u64>,
    rows: &mut ohl_session::working_set::Rows,
) {
    if rights.sees_whole_line(line) {
        return;
    }
    let is_entry =
        |k: Kind, id: &str| k == Kind::Library && ohl_session::country::is_route_entry_id(id);
    let route = |k: &(Kind, String)| k.0 == Kind::Route;
    let came_or_went = rows.deletes.iter().any(route)
        || (rows.puts.iter())
            .any(|p| p.kind == Kind::Route && !sent.contains_key(&(Kind::Route, p.id.clone())));
    let mut changed = came_or_went;
    if came_or_went {
        let named: BTreeSet<&str> = (rows.puts.iter())
            .filter(|p| is_entry(p.kind, &p.id))
            .map(|p| p.id.as_str())
            .collect();
        let more: Vec<&(Kind, String)> = entries_in(extent)
            .filter(|(k, id)| !named.contains(id.as_str()) && sees(rights, line, *k, id, None))
            .collect();
        rows.puts.extend(look.rows_of(more));
    }
    let mut gone = Vec::new();
    rows.puts.retain_mut(|r| {
        if !is_entry(r.kind, &r.id) {
            return true;
        }
        changed = true;
        let key = (r.kind, r.id.clone());
        let had = sent.get(&key);
        if seen_row(rights, line, places, r) {
            return had != Some(&ohl_session::working_set::object_hash(&r.value));
        }
        if had.is_some() {
            gone.push(key);
        }
        false
    });
    if changed {
        rows.deletes.extend(gone);
        rows.deletes.sort();
        rows.deletes.dedup();
        rows.puts
            .sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
    }
}

/// The objects a change touched, as kept in the stream (`kind/id`).
pub(crate) fn object_keys(objects: &[(Kind, String)]) -> Vec<String> {
    objects
        .iter()
        .map(|(k, id)| format!("{}/{id}", k.as_str()))
        .collect()
}

/// A route's part: line, route, from structure, to structure.
pub(crate) type PartKey = (String, String, String, String);

/// What a route's part holds.
pub(crate) type Members = Arc<std::collections::HashSet<(Kind, String)>>;

/// The part of a route `scope` names, if it names one on a line.
pub(crate) fn part_key(scope: &ohl_session::rights::Scope) -> Option<PartKey> {
    Some((
        scope.line.clone()?,
        scope.route.clone()?,
        scope.from_structure.clone()?,
        scope.to_structure.clone()?,
    ))
}

/// The route parts of a set of assignments, resolved (the server's
/// [`ohl_session::rights::Resolve`]).
pub(crate) struct Resolved {
    pub(crate) parts: BTreeMap<PartKey, Members>,
    pub(crate) regions: BTreeMap<String, std::collections::BTreeSet<String>>,
}

impl ohl_session::rights::Resolve for Resolved {
    fn route_part(
        &self,
        line: &str,
        route: &str,
        from: &str,
        to: &str,
    ) -> Option<std::collections::HashSet<(Kind, String)>> {
        self.parts
            .get(&(line.into(), route.into(), from.into(), to.into()))
            .map(|m| (**m).clone())
    }

    fn region_lines(&self, region: &[[f64; 2]]) -> std::collections::BTreeSet<String> {
        self.regions
            .get(&serde_json::to_string(region).unwrap_or_default())
            .cloned()
            .unwrap_or_default()
    }
}

/// The line's settings: its rows and the settings kept as objects (session
/// schema 7: systems, circuits, structure groups, circuit starts; O17's
/// C3) — decided as the line's settings.
fn settings(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Meta | Kind::System | Kind::Circuit | Kind::StructureGroup | Kind::CircuitStart
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An object main has no place for (one a branch renamed, one gone) is
    /// not told to who is denied one object; to the branch's maker, and to
    /// who is denied nothing, it is.
    #[test]
    fn an_object_main_does_not_have_may_be_the_one_denied() {
        use ohl_session::rights::{Assignment, NoModels, RightsData, Scope, Subject};
        let mut d = RightsData::shipped();
        for (id, user, deny) in [
            (1, "ann", false),
            (2, "bob", false),
            (3, "bob", true),
            (4, "cid", false),
            (5, "cid", true),
        ] {
            d.users.insert(user.into(), true);
            let mut scope = Scope::line("A");
            scope.object = deny.then(|| "T7".into());
            d.assignments.push(Assignment {
                id,
                subject: Subject::User(user.into()),
                role: (!deny).then(|| "designer".into()),
                deny,
                scope,
                by: "admin".into(),
                note: String::new(),
            });
        }
        let branch = BranchOf {
            line: "A",
            name: "w",
            maker: "cid".into(),
            routes: vec!["R1".into()],
        };
        let none = Places::default();
        let on = ["R1".to_owned()];
        let told = |user: &str| {
            let r = d.compile(user, &NoModels);
            let key = (Kind::Structure, "T7X");
            (
                sees(&r, "A", Kind::Structure, "T7X", None),
                branch.shows(&r, &none, Kind::Structure, "T7X"),
                branch.shows_added(&r, &none, key, Some(&on)),
            )
        };
        assert_eq!(told("ann"), (true, true, true));
        assert_eq!(told("bob"), (false, false, false));
        assert_eq!(told("cid"), (false, true, true));
    }

    /// A refusal naming what its reader may not see is replaced, however
    /// the id is written.
    #[test]
    fn a_refusal_does_not_name_what_is_hidden() {
        let mut places = Places::default();
        for id in ["T7", "Mast 12", "12(a)", "A:3"] {
            let key = (Kind::Structure, id.to_owned());
            if !is_one_word(id) {
                places.worded.insert(key.clone());
            }
            let place = Place {
                bounds: None,
                routes: Arc::from(vec!["R1".to_owned()]),
            };
            places.map.insert(key, place);
        }
        let nobody = UserRights::none("zed");
        let said = |text: &str| sanitise(&nobody, text, [("A", &places)].into_iter());
        for text in [
            "T7 is being edited by ana",
            "structure/T7 is gone",
            "structure Mast 12 is built",
            "no wire on 12(a), sorry",
            "main:structure:A:3 is being edited by ana",
        ] {
            assert_eq!(said(text), format!("refused: {HIDDEN_REFUSAL}"), "{text}");
        }
        for text in ["Mast 121 is built", "T70 is gone", "12 (a) or 12(b)", ""] {
            assert_eq!(said(text), text);
        }
    }

    /// Every operation has a rule; the rules of the operations at large
    /// need the line whole, those of users and grants are refused.
    #[test]
    fn every_operation_has_a_rule() {
        let ops = [
            Op::Undo,
            Op::Redo,
            Op::Rollback { seq: 1 },
            Op::Merge {
                other: "b".into(),
                message: None,
                choices: Default::default(),
            },
            Op::SetSetting {
                key: "k".into(),
                value: None,
            },
            Op::SetUser {
                name: "x".into(),
                role: Role::Admin,
            },
            Op::ProtectBranch {
                name: "main".into(),
                protected: true,
            },
            Op::DecideReview {
                id: 1,
                approve: true,
                comment: String::new(),
            },
        ];
        let rules: Vec<Need> = ops.iter().map(need).collect();
        assert_eq!(rules[0], Need::Objects);
        assert_eq!(rules[2], Need::Line(AT_LARGE));
        assert_eq!(rules[3], Need::Line(AT_LARGE));
        assert_eq!(rules[4], Need::Settings);
        assert!(matches!(rules[5], Need::Refused(_)));
        assert_eq!(rules[6], Need::Line(&[Permission::Lock]));
        assert_eq!(rules[7], Need::Line(&[Permission::Review]));
        // Phase 9: Update library pins planned by the server; what it
        // carries out decided by its objects.
        assert!(matches!(
            need(&Op::UpdateLibraryPins {
                route: None,
                kinds: Vec::new(),
                release: None
            }),
            Need::Refused(_)
        ));
        assert_eq!(
            need(&Op::LibraryPins {
                route: None,
                entries: Vec::new(),
                pins: Default::default(),
                changes: Vec::new(),
                stale: Default::default(),
                note: String::new(),
            }),
            Need::Objects
        );
        // O17, R5: rights on a branch over routes are the network's
        // assignments; the acts on it decided by the rights on it.
        for op in [
            Op::RevokeOnBranch {
                name: "b".into(),
                id: 1,
            },
            Op::ExtendBranchGrant {
                name: "b".into(),
                id: 1,
                route: "r".into(),
            },
        ] {
            assert!(matches!(need(&op), Need::Refused(_)), "{op:?}");
        }
        for op in [
            Op::SubmitRouteBranch {
                name: "b".into(),
                reviewers: Vec::new(),
                note: String::new(),
                route: None,
            },
            Op::DecideRouteApproval {
                name: "b".into(),
                route: None,
                approve: true,
                comment: String::new(),
                right: None,
            },
            Op::MergeRouteBranch {
                name: "b".into(),
                routes: None,
                message: None,
                choices: Default::default(),
            },
        ] {
            assert!(matches!(need(&op), Need::RouteBranch { .. }), "{op:?}");
        }
    }
}
