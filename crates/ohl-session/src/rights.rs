// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rights and roles on a network (ADR-0013, phase 7): **the one function**
//! deciding what a user may do, for the server's commands (the edit side)
//! and its outgoing filter (the see side: tiles, changes, rows, errors).
//!
//! - A **role** is a named set of [`Permission`]s; six are shipped
//!   ([`SHIPPED_ROLES`]), others an admin defines.
//! - An **assignment** gives a subject (a user or a group) a role on a
//!   [`Scope`] — or, set by a network admin only, **denies** a role's
//!   permissions (every permission when no role is named) on it.
//! - A **scope** is a conjunction of constraints: none is the whole
//!   network; then a line, a route (whole, or the part between two of its
//!   structures, snapped out to whole tension sections as a working set),
//!   a region (a polygon in the network's coordinates), an object kind, an
//!   object, a library kind, file or entry — "the costs of line B" is a
//!   line and a library kind.
//!
//! **Evaluation** ([`UserRights::allows`]): nothing without a grant
//! (default deny); a user's permissions on a [`Target`] are the union of
//! those of their own and their groups' assignments whose scope covers it;
//! `edit`, `create`, `delete`, `review` and `export` need `see` too; a deny
//! covering the target removes its permissions whatever grants it — the
//! order of assignments never matters (tested). A disabled user has no
//! rights at all.
//!
//! **On the safe side** where a scope meets a target only in part:
//! - a region *grants* what lies wholly inside it and *denies* what it
//!   touches (an object's plan bounds);
//! - a target without a place (a line's settings, a library file, a
//!   report) is not in any region or route; a grant on a route, a region or
//!   an object lets its user *see* the settings and library files of the
//!   lines it lies on (a section is solved with them), nothing more;
//! - the line as a whole ([`Target::Line`]: merges, branches, rollbacks,
//!   following a whole model) is granted only by a scope of the whole line
//!   or the network, and denied by any deny that may touch the line;
//! - the network itself ([`Target::Network`]: users, groups, roles,
//!   assignments, the audit) only by a scope of the network;
//! - a route as a whole ([`Target::Route`]: its owner group, built and
//!   protected, its admin passing its protection; C2 of the one
//!   country-wide model, 2026-12-10) only by a scope of that route whole,
//!   its line or the network, and denied by any deny that may touch it;
//! - **a section, jumper or spacer on several routes** (two routes on the
//!   same towers, a section leaving a branching tower) is edited, made or
//!   removed only with the permission **on each of its routes** — a grant
//!   on one of them is not enough (seeing it: any one); towers keep phase
//!   8's rules ([`crate::shared`]).
//!
//! Since C2 (2026-12-10) the shipped role `line_admin` is **`route_admin`**
//! (its permissions unchanged; network schema 9 renames it, and
//! [`role_alias`] takes the old name for one release). The routes' own
//! settings — owner group, built, protected ([`RouteSettings`]) — are kept
//! with the rights and changed by [`RightsCommand::SetRoute`].
//!
//! What resolves scopes against a model (the members of a route's part,
//! the lines a region lies on) is the caller's: [`Resolve`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use ohl_core::grid::Bounds;
use serde::{Deserialize, Serialize};

use crate::{Kind, Role};

/// What a role may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// See (tiles, rows, changes, properties, results).
    See,
    /// Change what exists.
    Edit,
    /// Make new objects or files.
    Create,
    /// Remove objects or files.
    Delete,
    /// Approve or reject a review.
    Review,
    /// Export (a model as a project file).
    Export,
    /// Lock (protect a branch; library locks with phase 9).
    Lock,
    /// Request library additions (phase 9).
    Request,
    /// Give and take rights on the scope.
    ManageRights,
}

impl Permission {
    /// Every permission, in order.
    pub const ALL: [Permission; 9] = [
        Permission::See,
        Permission::Edit,
        Permission::Create,
        Permission::Delete,
        Permission::Review,
        Permission::Export,
        Permission::Lock,
        Permission::Request,
        Permission::ManageRights,
    ];

    /// As in the database and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::See => "see",
            Self::Edit => "edit",
            Self::Create => "create",
            Self::Delete => "delete",
            Self::Review => "review",
            Self::Export => "export",
            Self::Lock => "lock",
            Self::Request => "request",
            Self::ManageRights => "manage_rights",
        }
    }

    /// The permission named `s` (`None`: no such permission).
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// Needs `see` on the same target (ADR-0013).
    pub fn needs_see(self) -> bool {
        matches!(
            self,
            Self::Edit | Self::Create | Self::Delete | Self::Review | Self::Export
        )
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// A set of permissions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Perms(u16);

impl Perms {
    /// None.
    pub const NONE: Perms = Perms(0);
    /// Every permission.
    pub const ALL: Perms = Perms((1 << 9) - 1);

    /// Of a list.
    pub fn of(list: &[Permission]) -> Self {
        Perms(list.iter().fold(0, |a, p| a | p.bit()))
    }

    /// Holds `p`.
    pub fn contains(self, p: Permission) -> bool {
        self.0 & p.bit() != 0
    }

    /// Both together.
    pub fn union(self, o: Perms) -> Perms {
        Perms(self.0 | o.0)
    }

    /// Every permission of `o` is in this set.
    pub fn covers(self, o: Perms) -> bool {
        self.0 & o.0 == o.0
    }

    /// Empty.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Its permissions, in order.
    pub fn list(self) -> Vec<Permission> {
        Permission::ALL
            .into_iter()
            .filter(|p| self.contains(*p))
            .collect()
    }

    /// Names, comma separated.
    pub fn describe(self) -> String {
        let v: Vec<&str> = self.list().into_iter().map(Permission::as_str).collect();
        if v.is_empty() {
            "nothing".into()
        } else {
            v.join(", ")
        }
    }
}

/// The shipped roles and their permissions (ADR-0013; the network schema
/// makes the same rows, tested).
pub const SHIPPED_ROLES: [(&str, &[Permission]); 6] = {
    use Permission::*;
    [
        ("viewer", &[See]),
        ("designer", &[See, Edit, Create, Delete, Export, Request]),
        ("checker", &[See, Review, Export]),
        (
            "library_maintainer",
            &[See, Edit, Create, Delete, Review, Lock],
        ),
        (
            "route_admin",
            &[
                See,
                Edit,
                Create,
                Delete,
                Review,
                Export,
                Lock,
                Request,
                ManageRights,
            ],
        ),
        (
            "network_admin",
            &[
                See,
                Edit,
                Create,
                Delete,
                Review,
                Export,
                Lock,
                Request,
                ManageRights,
            ],
        ),
    ]
};

/// The shipped role a project role maps to when a project comes into a
/// network (the import's rule).
pub fn network_role(role: Role) -> &'static str {
    match role {
        Role::Viewer => "viewer",
        Role::Designer => "designer",
        Role::Admin => "route_admin",
    }
}

/// A role's name as given: the shipped `line_admin` of before C2
/// (2026-12-10) is `route_admin` (accepted for one release); any other
/// name as it is.
pub fn role_alias(name: &str) -> &str {
    if name == "line_admin" {
        "route_admin"
    } else {
        name
    }
}

/// The kinds edited only with the permission on each of their routes when
/// they are on several (C2, the section rule of the one country-wide
/// model's item 5).
pub const ON_EACH_ROUTE: [Kind; 3] = [Kind::Section, Kind::Jumper, Kind::Spacer];

/// A route's own settings on a network (C2, 2026-12-10; ADR-0013, *One
/// country-wide model*): kept with the rights, changed by
/// [`RightsCommand::SetRoute`]. A route without a row has none of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteSettings {
    /// The model (line) the route is on.
    pub line: String,
    /// The group owning it (told when its results go out of date).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_group: Option<String>,
    /// Built: its objects change on main only through an approved review
    /// or by its route admin (as protected).
    #[serde(default)]
    pub built: bool,
    /// Protected: its objects change on main only through an approved
    /// review or by its route admin.
    #[serde(default)]
    pub protected: bool,
    /// Who set them last.
    #[serde(default)]
    pub by: String,
}

impl RouteSettings {
    /// Built or protected: changed on main only through an approved review
    /// or by its route admin.
    pub fn guarded(&self) -> bool {
        self.built || self.protected
    }

    /// "built", "protected", "built and protected" (none: "").
    pub fn guard_word(&self) -> &'static str {
        match (self.built, self.protected) {
            (true, true) => "built and protected",
            (true, false) => "built",
            (false, true) => "protected",
            (false, false) => "",
        }
    }
}

/// Who an assignment is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum Subject {
    /// A user of the network.
    User(String),
    /// A group of users.
    Group(String),
}

impl Subject {
    /// `user:NAME` or `group:NAME`.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.split_once(':') {
            Some(("user", n)) if !n.trim().is_empty() => Ok(Self::User(n.trim().into())),
            Some(("group", n)) if !n.trim().is_empty() => Ok(Self::Group(n.trim().into())),
            _ => Err(format!("\"{s}\": a subject is user:NAME or group:NAME")),
        }
    }

    /// `user` or `group`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::User(_) => "user",
            Self::Group(_) => "group",
        }
    }

    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Self::User(n) | Self::Group(n) => n,
        }
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.kind(), self.name())
    }
}

/// What an assignment covers: every constraint given must hold (none: the
/// whole network).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scope {
    /// A line (model) by code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// A route by id (unique in the network).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// With `to_structure`: the part of `route` between two of its
    /// structures, snapped out to whole tension sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_structure: Option<String>,
    /// See `from_structure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_structure: Option<String>,
    /// A region: a polygon (x, y) in the network's coordinates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<Vec<[f64; 2]>>,
    /// An object kind (`structure`, `section`, …, `meta` for the line's
    /// settings, `library` for every library file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// One object by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
    /// A library kind (`cables`, `costs`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_kind: Option<String>,
    /// A library file (with its kind).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_file: Option<String>,
    /// A library entry (with its file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_entry: Option<String>,
    /// A branch over routes (O17, R4): the scope covers its targets **on
    /// that branch only** — never on main or another branch — and names a
    /// route (grants on a branch are given route by route, so widening the
    /// branch never extends one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

impl Scope {
    /// The whole network.
    pub fn network() -> Self {
        Self::default()
    }

    /// One line, whole.
    pub fn line(code: &str) -> Self {
        Self {
            line: Some(code.into()),
            ..Self::default()
        }
    }

    /// The whole network (no constraint).
    pub fn is_network(&self) -> bool {
        *self == Self::default()
    }

    /// A part of a route, between two of its structures.
    pub fn is_part(&self) -> bool {
        self.route.is_some() && self.from_structure.is_some() && self.to_structure.is_some()
    }

    /// The scope's kind, as the database keeps it: its narrowest
    /// constraint.
    pub fn scope_kind(&self) -> &'static str {
        if self.library_entry.is_some() {
            "library_entry"
        } else if self.library_file.is_some() {
            "library_file"
        } else if self.library_kind.is_some() {
            "library_kind"
        } else if self.object.is_some() {
            "object"
        } else if self.route.is_some() {
            "route"
        } else if self.region.is_some() {
            "region"
        } else if self.kind.is_some() {
            "kind"
        } else if self.line.is_some() {
            "line"
        } else {
            "network"
        }
    }

    /// Refuses a scope that cannot cover anything as meant.
    pub fn check(&self) -> Result<(), String> {
        let empty = |s: &Option<String>| s.as_ref().is_some_and(|v| v.trim().is_empty());
        for (name, v) in [
            ("line", &self.line),
            ("route", &self.route),
            ("from structure", &self.from_structure),
            ("to structure", &self.to_structure),
            ("kind", &self.kind),
            ("object", &self.object),
            ("library kind", &self.library_kind),
            ("library file", &self.library_file),
            ("library entry", &self.library_entry),
            ("branch", &self.branch),
        ] {
            if empty(v) {
                return Err(format!("a scope's {name} cannot be empty"));
            }
        }
        if self.from_structure.is_some() != self.to_structure.is_some() {
            return Err("a part of a route needs both structures (from and to)".into());
        }
        if self.from_structure.is_some() && self.route.is_none() {
            return Err("a part of a route needs its route".into());
        }
        if self.library_entry.is_some() && self.library_file.is_none() {
            return Err("a library entry needs its file".into());
        }
        if self.library_file.is_some() && self.library_kind.is_none() {
            return Err("a library file needs its kind".into());
        }
        if self.branch.is_some() {
            if self.route.is_none() {
                return Err(
                    "a scope on a branch names a route (grants on a branch are given route by \
                     route)"
                        .into(),
                );
            }
            if self.library_kind.is_some() || self.kind.as_deref() == Some("library") {
                return Err(
                    "a scope on a branch covers objects of its routes, not libraries".into(),
                );
            }
        }
        let library = self.library_kind.is_some();
        if library && (self.route.is_some() || self.region.is_some() || self.object.is_some()) {
            return Err(
                "a library scope may name a line, never a route, a region or an object".into(),
            );
        }
        if let Some(k) = &self.kind {
            if library && k != "library" {
                return Err(format!("a library scope's kind is library (\"{k}\" given)"));
            }
            if k != "library" && Kind::parse(k).is_err() {
                return Err(format!(
                    "\"{k}\": an object kind (route, alignment, alignment_point, structure, \
                     section, jumper, spacer, meta, report, annotation, point_cloud) or library"
                ));
            }
        }
        if let Some(r) = &self.region
            && (r.len() < 3 || r.iter().flatten().any(|v| !v.is_finite()))
        {
            return Err("a region needs at least 3 finite points".into());
        }
        // 2026-11-28 (OHL-Server, a polygon drawn on the map): a region
        // whose edges cross is no area (inside and outside undefined).
        if let Some(r) = &self.region
            && region_self_crosses(r)
        {
            return Err("a region's edges must not cross each other".into());
        }
        Ok(())
    }

    /// In words.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(k) = &self.kind {
            parts.push(format!("kind {k}"));
        }
        if let Some(o) = &self.object {
            parts.push(format!("object {o}"));
        }
        if let Some(k) = &self.library_kind {
            let mut s = format!("library {k}");
            if let Some(f) = &self.library_file {
                s.push_str(&format!("/{f}"));
            }
            if let Some(e) = &self.library_entry {
                s.push_str(&format!(" entry {e}"));
            }
            parts.push(s);
        }
        if let Some(r) = &self.route {
            match (&self.from_structure, &self.to_structure) {
                (Some(a), Some(b)) => parts.push(format!("route {r} from {a} to {b}")),
                _ => parts.push(format!("route {r}")),
            }
        }
        if let Some(r) = &self.region {
            parts.push(format!("a region of {} points", r.len()));
        }
        if let Some(l) = &self.line {
            parts.push(format!("line {l}"));
        }
        if let Some(b) = &self.branch {
            parts.push(format!("on branch {b}"));
        }
        if parts.is_empty() {
            "the network".into()
        } else {
            parts.join(", ")
        }
    }

    /// Whether this scope holds every target of `inner` (an admin may give
    /// rights only within what they manage). Structural and on the safe
    /// side: a region holds a region only when every point of the inner
    /// one lies inside it and no edges cross.
    pub fn contains(&self, inner: &Scope) -> bool {
        fn within(outer: &Option<String>, inner: &Option<String>) -> bool {
            outer.is_none() || outer == inner
        }
        if !within(&self.line, &inner.line)
            || !within(&self.kind, &inner.kind)
            || !within(&self.object, &inner.object)
            || !within(&self.library_kind, &inner.library_kind)
            || !within(&self.library_file, &inner.library_file)
            || !within(&self.library_entry, &inner.library_entry)
            || !within(&self.route, &inner.route)
            || !within(&self.branch, &inner.branch)
        {
            return false;
        }
        if self.from_structure.is_some()
            && (self.from_structure != inner.from_structure
                || self.to_structure != inner.to_structure)
        {
            return false;
        }
        match (&self.region, &inner.region) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(o), Some(i)) => {
                o == i || (i.iter().all(|p| crate::collab::inside(o, *p)) && !edges_cross(o, i))
            }
        }
    }
}

/// An assignment as the network keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    /// Its number.
    pub id: i64,
    /// Who.
    pub subject: Subject,
    /// The role given (or, for a deny, whose permissions are denied; none:
    /// every permission).
    pub role: Option<String>,
    /// A deny (network admins only).
    pub deny: bool,
    /// Where.
    pub scope: Scope,
    /// Who set it.
    #[serde(default)]
    pub by: String,
    /// A note.
    #[serde(default)]
    pub note: String,
}

impl Assignment {
    /// In words.
    pub fn describe(&self) -> String {
        format!(
            "#{} {} {} {} on {}",
            self.id,
            self.subject,
            if self.deny { "denied" } else { "is" },
            self.role.as_deref().unwrap_or("everything"),
            self.scope.describe()
        )
    }
}

/// Where an object is, for the rights: its plan bounds and its routes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Placement<'a> {
    /// Plan bounds (none: no place — settings, a report, …).
    pub bounds: Option<Bounds>,
    /// The routes it is on (a route is on itself).
    pub routes: &'a [String],
}

/// A branch over routes as the rights read it (O17, R4): its model, its
/// name, its maker and its routes (those it covers and those it reaches).
#[derive(Debug, Clone, Copy)]
pub struct BranchRef<'a> {
    /// The model (line) it is on.
    pub line: &'a str,
    /// Its name.
    pub name: &'a str,
    /// Who made it.
    pub maker: &'a str,
    /// The routes it covers and reaches.
    pub routes: &'a [String],
}

/// What a permission is asked on.
#[derive(Debug, Clone, Copy)]
pub enum Target<'a> {
    /// The network's own rows: users, groups, roles, assignments, audit.
    Network,
    /// A line as a whole (its branches, merges, rollbacks; followed whole);
    /// on the one country-wide model, the whole model.
    Line(&'a str),
    /// A route as a whole (C2, 2026-12-10): its owner group, built and
    /// protected; its admin changes its objects on main while it is built
    /// or protected. Later a route's tag and export (C4, C6).
    Route {
        /// The line (model) it is on.
        line: &'a str,
        /// The route.
        route: &'a str,
    },
    /// An object of a line (its main branch's place and routes).
    Object {
        /// The line.
        line: &'a str,
        /// Its kind.
        kind: Kind,
        /// Its id.
        id: &'a str,
        /// Where it is.
        at: Placement<'a>,
    },
    /// A library file (or an entry of one) of a line.
    Library {
        /// The line.
        line: &'a str,
        /// The library kind.
        kind: &'a str,
        /// The file.
        file: &'a str,
        /// An entry of it (none: the file).
        entry: Option<&'a str>,
    },
    /// A branch over routes' own acts (O17, R4): see it and its page
    /// (`see`), work on it (`edit`: commands, commits, bringing in,
    /// submitting), give and take its members' rights, widen, narrow,
    /// keep as a stage or drop it (`manage_rights`).
    Branch(BranchRef<'a>),
    /// A target asked **on a branch** over routes (O17, R4) — an object of
    /// it, or a route whole (its approval) — rather than on main.
    OnBranch {
        /// The branch.
        branch: BranchRef<'a>,
        /// What is asked on it.
        target: &'a Target<'a>,
    },
    /// The network's own library of a kind (phase 9: country libraries),
    /// a file of it or an entry of that file — kept once for the whole
    /// network, of no line: covered by scopes naming no line, route,
    /// region or object.
    CountryLibrary {
        /// The library kind.
        kind: &'a str,
        /// A file of it (none: the kind as a whole).
        file: Option<&'a str>,
        /// An entry of the file (none: the file, or the kind).
        entry: Option<&'a str>,
    },
}

impl<'a> Target<'a> {
    /// The target of object `kind`/`id` of `line`: a library file for a
    /// library object (id `kind/name`), an entry of its file for an entry
    /// of a route's library set ([`crate::country::RouteEntry::id`]).
    pub fn object(line: &'a str, kind: Kind, id: &'a str, at: Placement<'a>) -> Self {
        if kind == Kind::Library
            && let Some((k, f, e)) = crate::country::route_entry_parts(id)
        {
            return Target::Library {
                line,
                kind: k,
                file: f,
                entry: Some(e),
            };
        }
        if kind == Kind::Library
            && let Some((k, f)) = id.split_once('/')
        {
            return Target::Library {
                line,
                kind: k,
                file: f,
                entry: None,
            };
        }
        // The settings kept as objects (session schema 7, O17's C3): the
        // line's settings, as their rows were.
        if crate::setting_objects::is_setting(kind) {
            return Target::Object {
                line,
                kind: Kind::Meta,
                id: "line",
                at: Placement::default(),
            };
        }
        Target::Object { line, kind, id, at }
    }
}

/// What resolves scopes against the models (the server's, the command
/// line's).
pub trait Resolve {
    /// The objects of a route's part (`route` of `line`, from structure
    /// `from` to `to`), snapped out to whole tension sections; `None`: it
    /// cannot be resolved (a grant on it then covers nothing, a deny the
    /// whole route).
    fn route_part(
        &self,
        line: &str,
        route: &str,
        from: &str,
        to: &str,
    ) -> Option<HashSet<(Kind, String)>>;

    /// The lines with an object whose place touches `region`.
    fn region_lines(&self, region: &[[f64; 2]]) -> BTreeSet<String>;
}

/// A resolver knowing no model: route parts are not resolved, regions lie
/// on no line (safe: grants cover less).
pub struct NoModels;

impl Resolve for NoModels {
    fn route_part(&self, _: &str, _: &str, _: &str, _: &str) -> Option<HashSet<(Kind, String)>> {
        None
    }

    fn region_lines(&self, _: &[[f64; 2]]) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// The rights of a network as kept (roles, users, groups, assignments).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RightsData {
    /// Roles by name: permissions, shipped.
    pub roles: BTreeMap<String, (Perms, bool)>,
    /// Users by name: active.
    pub users: BTreeMap<String, bool>,
    /// Groups by name, with their members.
    pub groups: BTreeMap<String, BTreeSet<String>>,
    /// Every assignment.
    pub assignments: Vec<Assignment>,
    /// The routes' own settings, by route id (unique in the network; C2).
    pub routes: BTreeMap<String, RouteSettings>,
    /// C3 (decided 2026-12-10, question 6): the route parameters locked
    /// for the whole network by a network admin, by name
    /// ([`ohl_line::parameters::PARAMETER_NAMES`]): a route's own set may
    /// not differ from its model's on them, unless changed by a network
    /// admin. None by default.
    pub locked_parameters: BTreeSet<String>,
    /// The rights' revision (each change of them adds one).
    pub rev: i64,
}

impl RightsData {
    /// The shipped roles only (a network made before anything was set).
    pub fn shipped() -> Self {
        Self {
            roles: SHIPPED_ROLES
                .iter()
                .map(|(n, p)| ((*n).to_owned(), (Perms::of(p), true)))
                .collect(),
            ..Self::default()
        }
    }

    /// The routes of model `line` that are built or protected (changed on
    /// main only through an approved review or by their route admins).
    pub fn guarded_routes(&self, line: &str) -> BTreeMap<&str, &RouteSettings> {
        self.routes
            .iter()
            .filter(|(_, r)| r.line == line && r.guarded())
            .map(|(id, r)| (id.as_str(), r))
            .collect()
    }

    /// The groups `user` is a member of.
    pub fn groups_of(&self, user: &str) -> BTreeSet<&str> {
        self.groups
            .iter()
            .filter(|(_, m)| m.contains(user))
            .map(|(g, _)| g.as_str())
            .collect()
    }

    /// The assignments of `user` (their own and their groups'), in order.
    pub fn assignments_of(&self, user: &str) -> Vec<&Assignment> {
        let groups = self.groups_of(user);
        self.assignments
            .iter()
            .filter(|a| match &a.subject {
                Subject::User(u) => u == user,
                Subject::Group(g) => groups.contains(g.as_str()),
            })
            .collect()
    }

    /// Whether `user` is a user of the network, not disabled.
    pub fn active(&self, user: &str) -> bool {
        self.users.get(user).copied().unwrap_or(false)
    }

    /// The network admins: users with every permission on the network by
    /// a grant and no deny (a network admin may be denied too).
    pub fn network_admins(&self) -> Vec<String> {
        self.users
            .keys()
            .filter(|u| {
                self.compile(u, &NoModels)
                    .allows(Permission::ManageRights, &Target::Network)
            })
            .cloned()
            .collect()
    }

    /// The rights of `user`, compiled (scopes resolved with `resolve`).
    pub fn compile(&self, user: &str, resolve: &dyn Resolve) -> UserRights {
        self.compile_in(
            user,
            resolve,
            &mut vec![user.to_owned()],
            &mut BTreeMap::new(),
        )
    }

    /// [`RightsData::compile`] along a chain of givers (`chain`: who gave
    /// to whom so far, `givers`: the givers' rights compiled once).
    fn compile_in(
        &self,
        user: &str,
        resolve: &dyn Resolve,
        chain: &mut Vec<String>,
        givers: &mut BTreeMap<String, Arc<UserRights>>,
    ) -> UserRights {
        let mut out = UserRights {
            user: user.to_owned(),
            active: self.active(user),
            grants: Vec::new(),
            denies: Vec::new(),
            also: None,
        };
        if !out.active {
            return out;
        }
        for a in self.assignments_of(user) {
            let perms = match &a.role {
                Some(r) => match self.roles.get(r) {
                    Some((p, _)) => *p,
                    // A role removed meanwhile: a grant gives nothing, a
                    // deny keeps denying everything (safe side).
                    None if a.deny => Perms::ALL,
                    None => continue,
                },
                None if a.deny => Perms::ALL,
                None => continue,
            };
            if perms.is_empty() {
                continue;
            }
            let s = &a.scope;
            // A part that cannot be worked out (an end gone, or no longer
            // on the route; its line not known): a grant on it covers
            // nothing, a deny the whole route (safe side).
            let members = if s.is_part() {
                let part = match (&s.line, &s.route, &s.from_structure, &s.to_structure) {
                    (Some(l), Some(r), Some(f), Some(t)) => resolve.route_part(l, r, f, t),
                    _ => None,
                };
                match part {
                    Some(m) => Some(Arc::new(m)),
                    None if a.deny => None,
                    None => Some(Arc::new(HashSet::new())),
                }
            } else {
                None
            };
            // A route or object scope's line is set when it is assigned
            // (ids are unique in the network); without one it may be on
            // any line.
            let lines: Option<BTreeSet<String>> = if s.route.is_some() || s.object.is_some() {
                s.line.as_ref().map(|l| [l.clone()].into())
            } else {
                s.region.as_ref().map(|r| match &s.line {
                    Some(l) => [l.clone()].into(),
                    None => resolve.region_lines(r),
                })
            };
            // O17, R4: a grant on a branch is capped by the rights of who
            // gave it, compiled with it (a delegate loses what the giver
            // loses: the rights are compiled again at each change of
            // them). A giver met again along the chain (a cycle), too far
            // along it, or unknown gives nothing (on the safe side).
            let cap = (!a.deny && s.branch.is_some()).then(|| {
                let by = a.by.as_str();
                if by.is_empty() || chain.iter().any(|c| c == by) || chain.len() >= MAX_GIVERS {
                    return Arc::new(UserRights::none(by));
                }
                if let Some(r) = givers.get(by) {
                    return r.clone();
                }
                chain.push(by.to_owned());
                let r = Arc::new(self.compile_in(by, resolve, chain, givers));
                chain.pop();
                givers.insert(by.to_owned(), r.clone());
                r
            });
            let c = Compiled {
                id: a.id,
                perms,
                cap,
                scope: s.clone(),
                region_box: s.region.as_ref().and_then(|r| {
                    let pts: Vec<[f64; 3]> = r.iter().map(|p| [p[0], p[1], 0.0]).collect();
                    Bounds::of_points(pts.iter())
                }),
                members,
                lines,
            };
            if a.deny {
                out.denies.push(c);
            } else {
                out.grants.push(c);
            }
        }
        out
    }
}

/// How many givers a grant on a branch may pass through (the maker or a
/// route admin gives, a delegate given `manage_rights` on the branch may
/// give on, and so on): beyond, nothing (on the safe side).
pub const MAX_GIVERS: usize = 4;

/// An assignment ready to decide with.
#[derive(Debug, Clone)]
struct Compiled {
    id: i64,
    perms: Perms,
    /// A grant on a branch: the rights of who gave it (O17, R4).
    cap: Option<Arc<UserRights>>,
    scope: Scope,
    region_box: Option<Bounds>,
    /// A route's part: its objects.
    members: Option<Arc<HashSet<(Kind, String)>>>,
    /// The lines a route, region or object scope lies on (for the
    /// settings and library files its grant lets see).
    lines: Option<BTreeSet<String>>,
}

impl Compiled {
    fn line_ok(&self, line: Option<&str>) -> bool {
        match (&self.scope.line, line) {
            (None, _) => true,
            (Some(l), Some(t)) => l == t,
            (Some(_), None) => false,
        }
    }

    /// No constraint but (maybe) the line.
    fn whole_line(&self, line: &str) -> bool {
        let s = &self.scope;
        self.line_ok(Some(line))
            && s.route.is_none()
            && s.region.is_none()
            && s.kind.is_none()
            && s.object.is_none()
            && s.library_kind.is_none()
    }

    /// Whether this scope may hold anything of `line`. A deny's region
    /// may touch every line (the lines it was resolved to may change with
    /// an edit); a grant's, the lines resolved.
    fn may_touch_line(&self, line: &str, deny: bool) -> bool {
        self.line_ok(Some(line))
            && ((deny && self.scope.region.is_some())
                || self.lines.as_ref().is_none_or(|l| l.contains(line)))
    }

    /// A grant on a route, a region or an object: its user may see the
    /// settings and library files of its lines.
    fn sees_line_shared(&self, line: &str, p: Permission) -> bool {
        p == Permission::See
            && self.scope.kind.is_none()
            && self.scope.library_kind.is_none()
            && self.lines.as_ref().is_some_and(|l| l.contains(line))
    }

    /// Whether this scope covers `t`: a scope on a branch covers targets
    /// on that branch only, any other targets on main and — as granted by
    /// the branch rules of [`UserRights::allows`] — on every branch.
    fn covers(&self, t: &Target, p: Permission, deny: bool) -> bool {
        match t {
            Target::OnBranch { branch, target } => {
                self.scope
                    .branch
                    .as_deref()
                    .is_none_or(|n| n == branch.name)
                    && self.covers_main(target, p, deny)
            }
            Target::Branch(b) => self.covers_branch(b, p, deny),
            _ => self.scope.branch.is_none() && self.covers_main(t, p, deny),
        }
    }

    /// A branch's own acts (O17, R4): a grant on the branch covers them
    /// with its permissions; any other grant lets see it when it may hold
    /// something of one of its routes (a library's scope holds none), and
    /// its route and network admins
    /// (`manage_rights` on one of its routes whole) act on it; a deny
    /// that may touch one of its routes (or names the branch) denies.
    fn covers_branch(&self, b: &BranchRef, p: Permission, deny: bool) -> bool {
        let s = &self.scope;
        if !self.line_ok(Some(b.line)) {
            return false;
        }
        let route_ok = s
            .route
            .as_deref()
            .is_none_or(|r| b.routes.iter().any(|x| x == r));
        match &s.branch {
            Some(n) => n == b.name && route_ok,
            None if deny => route_ok,
            // (A grant on libraries holds nothing of a route: a library's
            // maintainer is told of no branch, 2026-12-24.)
            None if p == Permission::See => {
                route_ok
                    && s.library_kind.is_none()
                    && s.kind.as_deref() != Some("library")
                    && self.may_touch_line(b.line, false)
            }
            None => {
                route_ok
                    && self.perms.contains(Permission::ManageRights)
                    && s.from_structure.is_none()
                    && s.region.is_none()
                    && s.kind.is_none()
                    && s.object.is_none()
                    && s.library_kind.is_none()
            }
        }
    }

    fn covers_main(&self, t: &Target, p: Permission, deny: bool) -> bool {
        let s = &self.scope;
        match t {
            Target::Branch(_) | Target::OnBranch { .. } => false,
            Target::Network => s.is_network(),
            // The network's own library (phase 9): scopes of no line, no
            // place and no object kind but `library`; a grant naming a
            // file or an entry covers only it, a deny naming one covers
            // the kind or file holding it too (it may touch it).
            Target::CountryLibrary { kind, file, entry } => {
                if s.line.is_some() || s.route.is_some() || s.region.is_some() || s.object.is_some()
                {
                    return false;
                }
                if s.kind.as_deref().is_some_and(|k| k != "library") {
                    return false;
                }
                let within = |scope: &Option<String>, t: Option<&str>| match (scope, t) {
                    (None, _) => true,
                    (Some(a), Some(b)) => a == b,
                    (Some(_), None) => deny,
                };
                s.library_kind.as_deref().is_none_or(|k| k == *kind)
                    && within(&s.library_file, *file)
                    && within(&s.library_entry, *entry)
            }
            Target::Line(l) => {
                if deny {
                    self.may_touch_line(l, true)
                } else {
                    self.whole_line(l)
                }
            }
            // A route whole: granted by a scope of it whole (or of its
            // line, or the network); denied by any deny that may touch it.
            Target::Route { line, route } => {
                let route_ok = s.route.as_deref().is_none_or(|r| r == *route);
                if deny {
                    self.line_ok(Some(line)) && route_ok
                } else {
                    self.line_ok(Some(line))
                        && route_ok
                        && s.from_structure.is_none()
                        && s.region.is_none()
                        && s.kind.is_none()
                        && s.object.is_none()
                        && s.library_kind.is_none()
                }
            }
            Target::Library {
                line,
                kind,
                file,
                entry,
            } => {
                if !self.line_ok(Some(line)) {
                    return false;
                }
                if s.object.is_some() || s.route.is_some() || s.region.is_some() {
                    return !deny && self.sees_line_shared(line, p);
                }
                if s.kind.as_deref().is_some_and(|k| k != "library") {
                    return false;
                }
                s.library_kind.as_deref().is_none_or(|k| k == *kind)
                    && s.library_file.as_deref().is_none_or(|f| f == *file)
                    && match (&s.library_entry, entry) {
                        (None, _) => true,
                        (Some(e), Some(t)) => e == t,
                        // A deny naming an entry denies the file holding it
                        // whole (the decided 2026-11-20: until a line's file
                        // is filtered per entry); a grant of an entry gives
                        // not the file.
                        (Some(_), None) => deny,
                    }
            }
            Target::Object { line, kind, id, at } => {
                if !self.line_ok(Some(line)) || s.library_kind.is_some() {
                    return false;
                }
                if s.kind.as_deref().is_some_and(|k| k != kind.as_str()) {
                    return false;
                }
                // Objects without a place or routes: the line's settings,
                // reports, annotations, point clouds.
                let placeless = matches!(
                    kind,
                    Kind::Meta
                        | Kind::Report
                        | Kind::Annotation
                        | Kind::PointCloud
                        | Kind::System
                        | Kind::Circuit
                        | Kind::StructureGroup
                        | Kind::CircuitStart
                );
                if placeless {
                    let direct = s.route.is_none()
                        && s.region.is_none()
                        && s.object.as_deref().is_none_or(|o| o == *id);
                    return if direct {
                        true
                    } else {
                        (*kind == Kind::Meta || crate::setting_objects::is_setting(*kind))
                            && !deny
                            && self.sees_line_shared(line, p)
                    };
                }
                if s.object.as_deref().is_some_and(|o| o != *id) {
                    return false;
                }
                if let Some(r) = &s.route {
                    let on = match &self.members {
                        Some(m) => m.contains(&(*kind, (*id).to_owned())),
                        None => {
                            at.routes.iter().any(|x| x == r) || (*kind == Kind::Route && id == r)
                        }
                    };
                    if !on {
                        return false;
                    }
                }
                if let Some(poly) = &s.region {
                    let Some(b) = at.bounds else {
                        return false;
                    };
                    let in_box = self.region_box.is_some_and(|rb| {
                        b.min[0] <= rb.max[0]
                            && b.max[0] >= rb.min[0]
                            && b.min[1] <= rb.max[1]
                            && b.max[1] >= rb.min[1]
                    });
                    if !in_box {
                        return false;
                    }
                    return if deny {
                        region_touches(poly, &b)
                    } else {
                        region_holds(poly, &b)
                    };
                }
                true
            }
        }
    }
}

/// A user's rights, compiled: the one function deciding.
#[derive(Debug, Clone)]
pub struct UserRights {
    user: String,
    active: bool,
    grants: Vec<Compiled>,
    denies: Vec<Compiled>,
    /// "See as user": another user's rights, both needed.
    also: Option<Box<UserRights>>,
}

impl UserRights {
    /// No rights at all.
    pub fn none(user: &str) -> Self {
        Self {
            user: user.to_owned(),
            active: false,
            grants: Vec::new(),
            denies: Vec::new(),
            also: None,
        }
    }

    /// Whose.
    pub fn user(&self) -> &str {
        &self.user
    }

    /// A user of the network, not disabled.
    pub fn active(&self) -> bool {
        self.active
    }

    /// **The decision**: may the user do `p` on `t`?
    pub fn allows(&self, p: Permission, t: &Target) -> bool {
        if p.needs_see() && !self.raw(Permission::See, t) {
            return false;
        }
        self.raw(p, t) && self.also.as_ref().is_none_or(|o| o.allows(p, t))
    }

    /// Without the "see" rule and the one seen as.
    fn raw(&self, p: Permission, t: &Target) -> bool {
        self.active
            && self.granted(p, t)
            && !self
                .denies
                .iter()
                .any(|d| d.perms.contains(p) && d.covers(t, p, true))
    }

    /// A grant of `p` covers `t`. **On a branch** over routes (O17, R4):
    /// the user's grants on that branch, each capped by its giver's
    /// rights there; the maker's own grants (of no branch); and the
    /// grants of route and network admins (with `manage_rights`) on what
    /// they cover. Elsewhere: the grants of no branch.
    fn granted(&self, p: Permission, t: &Target) -> bool {
        match t {
            Target::OnBranch { branch: b, target } => {
                let maker = self.user == b.maker;
                self.granted_by(p, target, |g| match &g.scope.branch {
                    None => maker || g.perms.contains(Permission::ManageRights),
                    Some(n) => n == b.name && g.cap.as_ref().is_some_and(|c| c.allows(p, t)),
                })
            }
            Target::Branch(b) => {
                // Its maker: every act but reviewing (never their own),
                // while they hold the permission (`edit` for giving
                // rights on it) somewhere on its model.
                let need = if p == Permission::ManageRights {
                    Permission::Edit
                } else {
                    p
                };
                (self.user == b.maker
                    && !matches!(p, Permission::Review | Permission::Lock)
                    && self.grants.iter().any(|g| {
                        g.scope.branch.is_none()
                            && g.perms.contains(need)
                            && g.may_touch_line(b.line, false)
                    }))
                    || self.grants.iter().any(|g| {
                        g.perms.contains(p)
                            && g.covers_branch(b, p, false)
                            && (g.scope.branch.is_none()
                                || g.cap.as_ref().is_some_and(|c| c.allows(p, t)))
                    })
            }
            _ => self.granted_by(p, t, |g| g.scope.branch.is_none()),
        }
    }

    /// A grant picked by `pick` of `p` covers `t` (not on a branch) — for
    /// a section, jumper or spacer on several routes and any permission
    /// but `see`, on **each** of its routes (C2, the one country-wide
    /// model's item 5): for every route, a grant whose scope names no
    /// route or that route, covering the object as if it were on that
    /// route only.
    fn granted_by(&self, p: Permission, t: &Target, pick: impl Fn(&Compiled) -> bool) -> bool {
        match t {
            Target::Object { line, kind, id, at }
                if p != Permission::See && at.routes.len() > 1 && ON_EACH_ROUTE.contains(kind) =>
            {
                at.routes.iter().all(|r| {
                    let alone = Target::Object {
                        line,
                        kind: *kind,
                        id,
                        at: Placement {
                            bounds: at.bounds,
                            routes: std::slice::from_ref(r),
                        },
                    };
                    self.grants.iter().any(|g| {
                        g.perms.contains(p)
                            && g.scope.route.as_deref().is_none_or(|x| x == r)
                            && g.covers_main(&alone, p, false)
                            && pick(g)
                    })
                })
            }
            _ => self
                .grants
                .iter()
                .any(|g| g.perms.contains(p) && g.covers_main(t, p, false) && pick(g)),
        }
    }

    /// The right by which the user may review branch `b`'s part on `route`,
    /// if they have one (that they did not make the branch is asked by
    /// [`may_approve`]): a right on the branch, a route or network admin's,
    /// or — **Decision (2026-12-25)**, question 38 — the right to review
    /// that route whole, held on main: it counts on every branch covering
    /// the route, for the route's part and for nothing else. A deny on the
    /// route or on the branch takes it away.
    fn review_right(&self, b: &BranchRef, route: &str) -> Option<ApprovalRight> {
        let whole = Target::Route {
            line: b.line,
            route,
        };
        let on = Target::OnBranch {
            branch: *b,
            target: &whole,
        };
        let id = |pick: &dyn Fn(&Compiled) -> bool| {
            self.grants
                .iter()
                .find(|g| {
                    g.perms.contains(Permission::Review)
                        && g.covers_main(&whole, Permission::Review, false)
                        && pick(g)
                })
                .map(|g| g.id)
        };
        if self.allows(Permission::Review, &on) {
            return id(&|g| g.scope.branch.as_deref() == Some(b.name))
                .map(ApprovalRight::Branch)
                .or_else(|| {
                    id(&|g| g.scope.branch.is_none() && g.perms.contains(Permission::ManageRights))
                        .map(ApprovalRight::Admin)
                });
        }
        let route_whole = b.routes.iter().any(|r| r == route)
            && [Permission::See, Permission::Review]
                .iter()
                .all(|p| self.allows(*p, &whole) && !self.denied(*p, &on));
        if route_whole {
            id(&|g| g.scope.branch.is_none()).map(ApprovalRight::Route)
        } else {
            None
        }
    }

    /// A deny of *see* covers a place only (a region, a part of a route) or
    /// one object: it cannot be told for an object whose place on the main
    /// branch is not known (nor whether it is that object under another id).
    pub fn denies_places(&self) -> bool {
        self.denies.iter().any(|d| {
            d.perms.contains(Permission::See)
                && (d.scope.region.is_some()
                    || d.scope.from_structure.is_some()
                    || d.scope.object.is_some())
        }) || self.also.as_ref().is_some_and(|o| o.denies_places())
    }

    /// A deny of `p` covers `t` (the user's, or of who they see as).
    fn denied(&self, p: Permission, t: &Target) -> bool {
        self.denies
            .iter()
            .any(|d| d.perms.contains(p) && d.covers(t, p, true))
            || self.also.as_ref().is_some_and(|o| o.denied(p, t))
    }

    /// Why (or why not): the assignments granting and denying `p` on `t`.
    pub fn explain(&self, p: Permission, t: &Target) -> (bool, Vec<i64>, Vec<i64>) {
        let grants: Vec<i64> = self
            .grants
            .iter()
            .filter(|g| g.perms.contains(p) && g.covers(t, p, false))
            .map(|g| g.id)
            .collect();
        let denies: Vec<i64> = self
            .denies
            .iter()
            .filter(|d| d.perms.contains(p) && d.covers(t, p, true))
            .map(|d| d.id)
            .collect();
        (self.allows(p, t), grants, denies)
    }

    /// Sees everything of the network (a grant of `see` on the network,
    /// no deny of it anywhere): the outgoing filter has nothing to take
    /// out.
    pub fn sees_everything(&self) -> bool {
        self.active
            && self
                .grants
                .iter()
                .any(|g| g.perms.contains(Permission::See) && g.scope.is_network())
            && !self
                .denies
                .iter()
                .any(|d| d.perms.contains(Permission::See))
            && self.also.as_ref().is_none_or(|o| o.sees_everything())
    }

    /// Sees everything of line `line` (followed whole, exported): a grant
    /// of `see` on the whole line, no deny that may touch it.
    pub fn sees_whole_line(&self, line: &str) -> bool {
        self.allows(Permission::See, &Target::Line(line))
    }

    /// May see something of line `line` (a grant of `see` that may touch
    /// it, unless denied the whole line).
    pub fn sees_some_of_line(&self, line: &str) -> bool {
        self.active
            && self
                .grants
                .iter()
                .any(|g| g.perms.contains(Permission::See) && g.may_touch_line(line, false))
            && !self
                .denies
                .iter()
                .any(|d| d.perms.contains(Permission::See) && d.whole_line(line))
            && self.also.as_ref().is_none_or(|o| o.sees_some_of_line(line))
    }

    /// May see some object of line `line` (a grant of `see` that may touch
    /// it, not of a library scope; unless denied the whole line): a
    /// prefilter of what to decide object by object (phase 9's use index).
    pub fn sees_objects_of_line(&self, line: &str) -> bool {
        self.active
            && self.grants.iter().any(|g| {
                g.perms.contains(Permission::See)
                    && g.scope.library_kind.is_none()
                    && g.may_touch_line(line, false)
            })
            && !self
                .denies
                .iter()
                .any(|d| d.perms.contains(Permission::See) && d.whole_line(line))
            && self
                .also
                .as_ref()
                .is_none_or(|o| o.sees_objects_of_line(line))
    }

    /// The role the session's own rules give `user` on line `line`: admin
    /// with every permission on the whole line, designer with a grant to
    /// edit, make or remove something of it, viewer with one to see
    /// something of it; none otherwise. The objects themselves are
    /// decided by [`UserRights::allows`] (the server's check after each
    /// command); this only lets the session's role rules pass.
    pub fn model_role(&self, line: &str) -> Option<Role> {
        if !self.sees_some_of_line(line) {
            return None;
        }
        if self.also.is_some() {
            return Some(Role::Viewer);
        }
        let whole = |p| self.allows(p, &Target::Line(line));
        if [
            Permission::Edit,
            Permission::Create,
            Permission::Delete,
            Permission::ManageRights,
        ]
        .into_iter()
        .all(whole)
        {
            return Some(Role::Admin);
        }
        let edits = self.grants.iter().any(|g| {
            (g.perms.contains(Permission::Edit)
                || g.perms.contains(Permission::Create)
                || g.perms.contains(Permission::Delete))
                && g.may_touch_line(line, false)
        });
        Some(if edits { Role::Designer } else { Role::Viewer })
    }

    /// Manages rights somewhere (may see as another user, within what
    /// both may see).
    pub fn manages_anything(&self) -> bool {
        self.active
            && self
                .grants
                .iter()
                .any(|g| g.perms.contains(Permission::ManageRights))
    }

    /// Whether the user's grants of `p` hold every target of `scope`
    /// (and no deny of `p` may touch it): may give rights there.
    pub fn manages(&self, scope: &Scope) -> bool {
        self.active
            && self
                .grants
                .iter()
                .any(|g| g.perms.contains(Permission::ManageRights) && g.scope.contains(scope))
            && !self.denies.iter().any(|d| {
                d.perms.contains(Permission::ManageRights) && scopes_may_meet(&d.scope, scope)
            })
    }

    /// The route parts' assignments of line `line` (recompiled after its
    /// objects change).
    pub fn has_route_parts(&self, line: &str) -> bool {
        self.grants
            .iter()
            .chain(&self.denies)
            .any(|c| c.scope.is_part() && c.scope.line.as_deref().is_none_or(|l| l == line))
    }

    /// Whether what the user may see of line `line` depends on where
    /// things lie (an assignment on a part of a route or on a region,
    /// those of the user seen as counted too, [`UserRights::and`]): a
    /// change of one object may then show or hide others.
    pub fn by_place(&self, line: &str) -> bool {
        self.has_route_parts(line)
            || (self.grants.iter().chain(&self.denies)).any(|c| c.scope.region.is_some())
            || self.also.as_ref().is_some_and(|o| o.by_place(line))
    }

    /// The objects that came to or left the parts of routes the user's
    /// assignments are on since `before` (the same assignments, compiled
    /// earlier on the model as it was then), those of the user seen as
    /// counted too; `None`: the assignments are others.
    pub fn parts_moved(&self, before: &UserRights) -> Option<BTreeSet<(Kind, String)>> {
        type Part = (i64, Option<Arc<HashSet<(Kind, String)>>>);
        let parts = |r: &UserRights| -> Vec<Part> {
            (r.grants.iter().chain(&r.denies))
                .map(|c| (c.id, c.members.clone()))
                .collect()
        };
        let (now, was) = (parts(self), parts(before));
        if !now.iter().map(|x| x.0).eq(was.iter().map(|x| x.0)) {
            return None;
        }
        let mut out = BTreeSet::new();
        for ((_, now), (_, was)) in now.iter().zip(&was) {
            match (now, was) {
                (None, None) => {}
                (Some(a), Some(b)) if Arc::ptr_eq(a, b) => {}
                (Some(a), Some(b)) => out.extend(a.symmetric_difference(b).cloned()),
                _ => return None,
            }
        }
        match (&self.also, &before.also) {
            (None, None) => {}
            (Some(a), Some(b)) => out.extend(a.parts_moved(b)?),
            _ => return None,
        }
        Some(out)
    }

    /// The same rights (two compilations agree on everything).
    pub fn same_as(&self, o: &UserRights) -> bool {
        type Key = (
            i64,
            Perms,
            Option<Vec<(Kind, String)>>,
            Option<BTreeSet<String>>,
        );
        fn key(c: &Compiled) -> Key {
            (
                c.id,
                c.perms,
                c.members.as_ref().map(|m| {
                    let mut v: Vec<(Kind, String)> = m.iter().cloned().collect();
                    v.sort();
                    v
                }),
                c.lines.clone(),
            )
        }
        self.active == o.active
            && self.grants.len() == o.grants.len()
            && self.denies.len() == o.denies.len()
            && self
                .grants
                .iter()
                .zip(&o.grants)
                .all(|(a, b)| key(a) == key(b) && a.scope == b.scope)
            && self
                .denies
                .iter()
                .zip(&o.denies)
                .all(|(a, b)| key(a) == key(b) && a.scope == b.scope)
    }

    /// The intersection with another user's rights ("see as user": an
    /// admin sees what both may see; nothing is edited so).
    pub fn and(mut self, other: UserRights) -> UserRights {
        self.also = Some(Box::new(other));
        self
    }

    /// Seeing as another user ([`UserRights::and`]).
    pub fn seeing_as(&self) -> Option<&str> {
        self.also.as_deref().map(UserRights::user)
    }
}

/// O17, R4: may `giver` give an assignment of `scope` on branch `b`? The
/// scope names the branch, its model and one of its routes; its giver is
/// the branch's maker (who gives roles up to their own rights: the grant
/// is capped by them at each use) or someone managing rights on that
/// route whole (its route admins and the network admins, uncapped in
/// effect: their rights there hold everything).
pub fn may_give_on_branch(giver: &UserRights, b: &BranchRef, scope: &Scope) -> Result<(), String> {
    scope.check()?;
    if scope.branch.as_deref() != Some(b.name) {
        return Err(format!("the scope is not one on branch {}", b.name));
    }
    if scope.line.as_deref() != Some(b.line) {
        return Err(format!(
            "a scope on branch {} names its model {}",
            b.name, b.line
        ));
    }
    let route = scope.route.as_deref().unwrap_or_default();
    if !b.routes.iter().any(|r| r == route) {
        return Err(format!(
            "branch {} does not cover or reach route {route}",
            b.name
        ));
    }
    let maker =
        giver.user() == b.maker && giver.allows(Permission::ManageRights, &Target::Branch(*b));
    let whole = Target::Route {
        line: b.line,
        route,
    };
    if maker || giver.allows(Permission::ManageRights, &whole) {
        Ok(())
    } else {
        Err(format!(
            "{} may not give rights on branch {}: its maker and the route admins of route \
             {route} do",
            giver.user(),
            b.name
        ))
    }
}

/// O17, R4: the routes of `changed` (those a branch of model `line`
/// changed, covered or reached) that need an approval before it is merged:
/// the built or protected ones.
pub fn approvals_needed(
    data: &RightsData,
    line: &str,
    changed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let guarded = data.guarded_routes(line);
    changed
        .iter()
        .filter(|r| guarded.contains_key(r.as_str()))
        .cloned()
        .collect()
}

/// What assignment `a` lets its subject approve on branches over routes
/// beside those it was given on, in words (question 38, 2026-12-25), if its
/// role reviews (`reviews`) and its scope holds a route whole: that route's
/// part of every branch covering it. Said wherever assignments are listed
/// or changed.
pub fn approves_on_branches(a: &Assignment, reviews: bool) -> Option<String> {
    let s = &a.scope;
    let whole = s.branch.is_none()
        && s.from_structure.is_none()
        && s.region.is_none()
        && s.kind.is_none()
        && s.object.is_none()
        && s.library_kind.is_none();
    if a.deny || !reviews || !whole {
        return None;
    }
    let on = match (&s.route, &s.line) {
        (Some(r), _) => format!("route {r}'s part"),
        (None, Some(l)) => format!("each route's part, on {l},"),
        (None, None) => "each route's part".to_owned(),
    };
    Some(format!("may approve {on} of every branch"))
}

/// The right an approval was given by (its assignment's number), for the
/// audit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalRight {
    /// Given on the branch.
    Branch(i64),
    /// A route's or the network's admin.
    Admin(i64),
    /// To review the route: it counts on every branch covering it
    /// (2026-12-25).
    Route(i64),
}

impl std::fmt::Display for ApprovalRight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Branch(id) => write!(f, "right #{id} on the branch"),
            Self::Admin(id) => write!(f, "right #{id} as its admin"),
            Self::Route(id) => write!(f, "right #{id} on the route"),
        }
    }
}

/// O17, R4: may `rights` approve (or reject) branch `b`'s part on
/// `route`, and by which right? `review` on that route whole — on the
/// branch (a checker given on it), as a route or network admin, or on the
/// route itself (question 38, 2026-12-25: on every branch covering it) —
/// never the branch's maker (four eyes).
pub fn may_approve(
    rights: &UserRights,
    b: &BranchRef,
    route: &str,
) -> Result<ApprovalRight, String> {
    if rights.user() == b.maker {
        return Err(format!(
            "{} made branch {}: another user approves it",
            rights.user(),
            b.name
        ));
    }
    rights.review_right(b, route).ok_or_else(|| {
        format!(
            "{} may not approve route {route} of branch {}: it needs review on the route",
            rights.user(),
            b.name
        )
    })
}

impl RightsData {
    /// O17, R4: the grants on branch `branch` of model `line` whose
    /// subject has no grant of the same role naming `route` — those the
    /// one widening the branch to it is asked about (a widening never
    /// extends a grant).
    pub fn branch_grants_without(&self, line: &str, branch: &str, route: &str) -> Vec<&Assignment> {
        let on_branch = |a: &&Assignment| {
            !a.deny
                && a.scope.branch.as_deref() == Some(branch)
                && a.scope.line.as_deref() == Some(line)
        };
        let named: BTreeSet<(&Subject, Option<&str>)> = self
            .assignments
            .iter()
            .filter(on_branch)
            .filter(|a| a.scope.route.as_deref() == Some(route))
            .map(|a| (&a.subject, a.role.as_deref()))
            .collect();
        self.assignments
            .iter()
            .filter(on_branch)
            .filter(|a| !named.contains(&(&a.subject, a.role.as_deref())))
            .collect()
    }
}

/// Whether two scopes may hold a common target (safe side: yes unless a
/// constraint plainly differs).
fn scopes_may_meet(a: &Scope, b: &Scope) -> bool {
    fn apart(x: &Option<String>, y: &Option<String>) -> bool {
        matches!((x, y), (Some(p), Some(q)) if p != q)
    }
    !(apart(&a.line, &b.line)
        || apart(&a.kind, &b.kind)
        || apart(&a.object, &b.object)
        || apart(&a.route, &b.route)
        || apart(&a.library_kind, &b.library_kind)
        || apart(&a.library_file, &b.library_file)
        || apart(&a.branch, &b.branch))
}

/// The rectangle `b` lies wholly inside polygon `poly`: its corners
/// inside and no edge of the polygon reaching it.
pub fn region_holds(poly: &[[f64; 2]], b: &Bounds) -> bool {
    let corners = [b.min, [b.max[0], b.min[1]], b.max, [b.min[0], b.max[1]]];
    corners.iter().all(|c| crate::collab::inside(poly, *c))
        && !(0..poly.len()).any(|i| segment_hits_box(poly[i], poly[(i + 1) % poly.len()], b))
}

/// Polygon `poly` and the rectangle `b` meet (a corner of one inside the
/// other, or an edge reaching the rectangle).
pub fn region_touches(poly: &[[f64; 2]], b: &Bounds) -> bool {
    let corners = [b.min, [b.max[0], b.min[1]], b.max, [b.min[0], b.max[1]]];
    corners.iter().any(|c| crate::collab::inside(poly, *c))
        || poly
            .iter()
            .any(|p| p[0] >= b.min[0] && p[0] <= b.max[0] && p[1] >= b.min[1] && p[1] <= b.max[1])
        || (0..poly.len()).any(|i| segment_hits_box(poly[i], poly[(i + 1) % poly.len()], b))
}

/// Segment a–b reaches the closed rectangle `b` (Liang–Barsky).
fn segment_hits_box(a: [f64; 2], c: [f64; 2], b: &Bounds) -> bool {
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    let mut t0: f64 = 0.0;
    let mut t1: f64 = 1.0;
    for (p, q) in [
        (-dx, a[0] - b.min[0]),
        (dx, b.max[0] - a[0]),
        (-dy, a[1] - b.min[1]),
        (dy, b.max[1] - a[1]),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// Two edges of polygon `poly` (closed: its last point back to its first)
/// that are not neighbours cross or touch: no area (2026-11-28, a region
/// drawn on OHL-Server's map is checked before it is saved).
pub fn region_self_crosses(poly: &[[f64; 2]]) -> bool {
    fn orient(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> f64 {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    }
    let n = poly.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let (p1, p2) = (poly[i], poly[(i + 1) % n]);
        for j in i + 2..n {
            // The last edge and the first are neighbours.
            if i == 0 && j == n - 1 {
                continue;
            }
            let (q1, q2) = (poly[j], poly[(j + 1) % n]);
            let d1 = orient(q1, q2, p1);
            let d2 = orient(q1, q2, p2);
            let d3 = orient(p1, p2, q1);
            let d4 = orient(p1, p2, q2);
            let hit = if d1 == 0.0 && d2 == 0.0 {
                // On one line: they meet when they overlap.
                let span = |a: f64, b: f64| (a.min(b), a.max(b));
                (0..2).all(|k| {
                    let (a0, a1) = span(p1[k], p2[k]);
                    let (b0, b1) = span(q1[k], q2[k]);
                    a0 <= b1 && b0 <= a1
                })
            } else {
                d1 * d2 <= 0.0 && d3 * d4 <= 0.0
            };
            if hit {
                return true;
            }
        }
    }
    false
}

/// Some edge of polygon `a` crosses an edge of polygon `b`.
fn edges_cross(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    fn orient(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> f64 {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    }
    for i in 0..a.len() {
        let (p1, p2) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            let (q1, q2) = (b[j], b[(j + 1) % b.len()]);
            let d1 = orient(q1, q2, p1);
            let d2 = orient(q1, q2, p2);
            let d3 = orient(p1, p2, q1);
            let d4 = orient(p1, p2, q2);
            if d1 * d2 <= 0.0 && d3 * d4 <= 0.0 {
                return true;
            }
        }
    }
    false
}

/// Words of `text` that may be ids (runs of letters, digits, `_`, `-`,
/// `.`, `/`), for the outgoing filter of error messages.
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')))
        .map(|w| w.trim_matches(|c| c == '.' || c == '/'))
        .filter(|w| !w.is_empty())
}

/// Whether `id` is one word as [`words`] takes a text apart (an id with a
/// space, a colon or brackets is not).
pub fn is_one_word(id: &str) -> bool {
    words(id).eq([id])
}

/// Whether `text` names the object `id`: as one of its words, also in
/// `kind/id`, or as it is written when it is more than a word (`Mast 12`,
/// `12(a)`: never as a part of a longer word, `Mast 1` in `Mast 12`).
pub fn names_id(text: &str, id: &str) -> bool {
    if is_one_word(id) {
        return words(text).any(|w| w == id || w.split('/').any(|p| p == id));
    }
    let joins = |a: Option<char>, b: Option<char>| {
        a.is_some_and(char::is_alphanumeric) && b.is_some_and(char::is_alphanumeric)
    };
    !id.is_empty()
        && text.match_indices(id).any(|(at, _)| {
            !joins(text[..at].chars().next_back(), id.chars().next())
                && !joins(id.chars().next_back(), text[at + id.len()..].chars().next())
        })
}

/// What the server tells a user refused on an object they may not see (no
/// id, no place).
pub const HIDDEN_REFUSAL: &str = "it touches objects you have no access to (ask a network admin)";

/// A change of the network's rights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
// An admin's command, a few at a time: the scope kept in place.
#[allow(clippy::large_enum_variant)]
pub enum RightsCommand {
    /// The first network admin (only while the network has none).
    Bootstrap {
        /// The user (added if new).
        user: String,
    },
    /// A user added (or shown again under a new display name).
    AddUser {
        /// Name (as invitations name them).
        name: String,
        /// Display name (default: the name).
        #[serde(default)]
        display: Option<String>,
    },
    /// A user disabled (no rights at all, connections let go) or enabled
    /// again.
    SetActive {
        /// The user.
        name: String,
        /// Enabled.
        active: bool,
    },
    /// A group added.
    AddGroup {
        /// Name.
        name: String,
        /// A note.
        #[serde(default)]
        note: String,
    },
    /// A group removed (with its assignments).
    DeleteGroup {
        /// Name.
        name: String,
    },
    /// A user made a member of a group.
    AddMember {
        /// The group.
        group: String,
        /// The user.
        user: String,
    },
    /// A user taken out of a group.
    RemoveMember {
        /// The group.
        group: String,
        /// The user.
        user: String,
    },
    /// A role defined (or its permissions changed): not a shipped one.
    PutRole {
        /// Name.
        name: String,
        /// Its permissions.
        permissions: Vec<Permission>,
        /// A note.
        #[serde(default)]
        note: String,
    },
    /// A role removed (refused while an assignment names it).
    DeleteRole {
        /// Name.
        name: String,
    },
    /// A role given (or denied) to a user or group on a scope.
    Assign {
        /// Who.
        subject: Subject,
        /// The role (a deny without one denies everything).
        #[serde(default)]
        role: Option<String>,
        /// A deny (network admins only).
        #[serde(default)]
        deny: bool,
        /// Where.
        scope: Scope,
        /// A note.
        #[serde(default)]
        note: String,
    },
    /// An assignment taken away.
    Unassign {
        /// Its number.
        id: i64,
    },
    /// C2 (2026-12-10): a route's own settings — its owner group (its route
    /// admin: manage rights on the route whole), built or protected (lock
    /// on the route whole). What is not given stays as it is.
    SetRoute {
        /// The route (its line found).
        route: String,
        /// The owning group (an empty name: none).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner_group: Option<String>,
        /// Built (true) or in design (false).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        built: Option<bool>,
        /// Protected (true) or not (false).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        protected: Option<bool>,
    },
    /// C3 (decided 2026-12-10, question 6): route parameter `name` locked
    /// (or unlocked) for the whole network (network admins): a route's
    /// own set may then not differ from its model's on it, unless changed
    /// by a network admin.
    LockParameter {
        /// The parameter ([`ohl_line::parameters::PARAMETER_NAMES`]).
        name: String,
        /// Locked (true) or not (false).
        locked: bool,
    },
    /// Phase 13: a user's personal invitation made again (network admins):
    /// every older one of that user refused from now on, the user let go
    /// if connected.
    ReissueInvitation {
        /// The user.
        name: String,
    },
    /// Phase 13: an identity provider's subject signs in as a user (OIDC;
    /// network admins).
    MapIdentity {
        /// The issuer (as the server is configured with it).
        issuer: String,
        /// The ID token's `sub`.
        subject: String,
        /// The user.
        user: String,
    },
    /// Phase 13: an identity provider's subject no longer signs in.
    UnmapIdentity {
        /// The issuer.
        issuer: String,
        /// The subject.
        subject: String,
    },
}

impl RightsCommand {
    /// The audit's action (`rights.add_user`, …).
    pub fn action(&self) -> String {
        let v = serde_json::to_value(self).expect("serialises");
        format!(
            "rights.{}",
            v.get("do").and_then(|d| d.as_str()).unwrap_or("change")
        )
    }
}
