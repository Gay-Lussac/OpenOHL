// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Collaboration: edit rights per kind, object or area, and the review of
//! branches before they are merged (ADR-0005, ADR-0010).
//!
//! **Grants.** An admin limits what a user (or every user of a role,
//! subject `role:designer`) may edit: a [`Grant`] names kinds of objects
//! (`structure`, `section`, `jumper`, `route`, `meta`, and `library` for
//! library files), objects (`T12` or `structure:T12`) and/or a plan area
//! (a polygon). A user with grants may change only what one of them
//! covers — every object a command changes, also those a deletion takes
//! along, before and after the change; a user without grants is limited
//! by their role only, and admins by nothing. The session checks every
//! command ([`Session::apply`] and undo/redo), so the server enforces the
//! same rights. Users with grants cannot check out, merge or revert (each
//! replaces the working state at large).
//!
//! **Reviews.** A designer submits a branch for review into a target
//! branch (normally `main`), naming reviewers; reviewers (or admins)
//! approve or reject it with a comment; an approved branch is merged by a
//! reviewer or an admin ([`Session::merge_review`]) — also into a
//! *protected* branch, which otherwise only admins change. A branch
//! changed after its approval must be submitted again.
//!
//! Tables (schema 2):
//!
//! ```sql
//! edit_grant(id PRIMARY KEY, subject, kinds, objects, area, user, time, note)
//! vc_review(id PRIMARY KEY, branch, target, revision, author, time, note,
//!           reviewers, state)
//! vc_review_note(seq PRIMARY KEY, review, user, time, verdict, comment)
//! ```

use std::collections::BTreeMap;

use ohl_core::grid::Bounds;
use serde::{Deserialize, Serialize};

use crate::spatial::Entry;
use crate::versions::{Choices, MergeOutcome};
use crate::{Kind, Role, Session, SessionError, refused};

/// Kinds a grant may name.
pub const GRANT_KINDS: [&str; 8] = [
    "meta",
    "route",
    "alignment",
    "alignment_point",
    "structure",
    "section",
    "jumper",
    "library",
];

/// What a user (or a role) may edit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// A user name, or `role:designer` (every user of a role).
    pub subject: String,
    /// Kinds (empty: every kind of line object; library files only when
    /// `library` is named).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
    /// Objects: `T12` or `structure:T12` (empty: any of the kinds).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<String>,
    /// Plan area, a polygon of x, y (m): an object's plan bounds must lie
    /// inside it (its corners are tested).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Vec<[f64; 2]>>,
    /// Note.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// A branch over routes (O17, R4): the grant lets its subject change
    /// what it covers **on that branch only**, on its `routes`
    /// ([`crate::branch_rights`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// On a branch: the routes it is given on (none when given: those the
    /// branch covers then; a widening extends none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<String>,
}

impl Grant {
    /// Whether it lets its subject change object `kind`/`id`, with plan
    /// bounds `bounds` before and after the change.
    pub fn allows(&self, kind: Kind, id: &str, bounds: &[Bounds]) -> bool {
        let kind_ok = self.kinds.is_empty() || self.kinds.iter().any(|k| k == kind.as_str());
        let object_ok = self.objects.is_empty()
            || self
                .objects
                .iter()
                .any(|o| o == id || *o == format!("{}:{id}", kind.as_str()));
        let area_ok = match &self.area {
            None => true,
            Some(poly) => {
                !bounds.is_empty()
                    && bounds.iter().all(|b| {
                        [
                            [b.min[0], b.min[1]],
                            [b.max[0], b.min[1]],
                            [b.max[0], b.max[1]],
                            [b.min[0], b.max[1]],
                        ]
                        .iter()
                        .all(|p| inside(poly, *p))
                    })
            }
        };
        kind_ok && object_ok && area_ok
    }

    /// In words: `structures, sections T1, T2 in an area of 4 points`.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        parts.push(if self.kinds.is_empty() {
            "line objects".to_owned()
        } else {
            self.kinds.join(", ")
        });
        if !self.objects.is_empty() {
            parts.push(self.objects.join(", "));
        }
        if let Some(a) = &self.area {
            parts.push(format!("in an area of {} points", a.len()));
        }
        if let Some(b) = &self.branch {
            let routes: Vec<String> = self
                .routes
                .iter()
                .map(|r| crate::branch_rights::route_words(r))
                .collect();
            if routes.is_empty() {
                parts.push(format!("on branch {b}"));
            } else {
                parts.push(format!("on branch {b} ({})", routes.join(", ")));
            }
        }
        parts.join(" ")
    }

    pub(crate) fn check(&self) -> Result<(), SessionError> {
        if self.subject.trim().is_empty() {
            return Err(refused("a grant needs a subject (user or role:NAME)"));
        }
        if let Some(role) = self.subject.strip_prefix("role:") {
            Role::parse(role)?;
        }
        if let Some(k) = self
            .kinds
            .iter()
            .find(|k| !GRANT_KINDS.contains(&k.as_str()))
        {
            return Err(refused(format!(
                "kind \"{k}\": one of {}",
                GRANT_KINDS.join(", ")
            )));
        }
        if let Some(a) = &self.area
            && (a.len() < 3 || a.iter().flatten().any(|v| !v.is_finite()))
        {
            return Err(refused("an area needs at least 3 finite points"));
        }
        if self.branch.as_ref().is_some_and(|b| b.trim().is_empty()) {
            return Err(refused("a grant's branch cannot be empty"));
        }
        if self.branch.is_none() && !self.routes.is_empty() {
            return Err(refused("a grant names routes only on a branch over routes"));
        }
        Ok(())
    }
}

/// Whether `p` lies inside polygon `poly` (even-odd rule).
pub use ohl_core::geometry::point_in_polygon as inside;

/// A grant stored.
#[derive(Debug, Clone, PartialEq)]
pub struct GrantEntry {
    /// Id (to revoke it).
    pub id: i64,
    /// The grant.
    pub grant: Grant,
    /// The admin who made it.
    pub by: String,
    /// When (UTC).
    pub time: String,
}

/// State of a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewState {
    /// Waiting for a reviewer.
    Open,
    /// Approved: may be merged.
    Approved,
    /// Rejected: change the branch and submit again.
    Rejected,
    /// Merged into its target.
    Merged,
    /// Closed (its branch deleted).
    Closed,
}

impl ReviewState {
    /// The name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "merged" => Self::Merged,
            "closed" => Self::Closed,
            _ => Self::Open,
        }
    }
}

/// A reviewer's verdict or comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewNote {
    /// Who.
    pub user: String,
    /// When (UTC).
    pub time: String,
    /// `approve`, `reject`, `merge` or `submit` (a branch over routes'
    /// part on one route, again).
    pub verdict: String,
    /// Comment.
    pub comment: String,
}

/// A branch submitted for review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// Id.
    pub id: i64,
    /// The branch.
    pub branch: String,
    /// The branch it is to be merged into.
    pub target: String,
    /// The branch's revision when submitted.
    pub revision: String,
    /// Who submitted it.
    pub author: String,
    /// When (UTC).
    pub time: String,
    /// What it is about.
    pub note: String,
    /// Who may decide (besides admins).
    pub reviewers: Vec<String>,
    /// State.
    pub state: ReviewState,
    /// Verdicts and comments, oldest first.
    pub notes: Vec<ReviewNote>,
}

impl Session {
    /// Grants of `user`: their own and their role's.
    pub fn grants_for(&self, user: &str) -> Result<Vec<Grant>, SessionError> {
        let role = self.role(user)?.map(|r| format!("role:{}", r.as_str()));
        Ok(self
            .grants()?
            .into_iter()
            .filter(|g| g.grant.subject == user || Some(&g.grant.subject) == role.as_ref())
            .map(|g| g.grant)
            .collect())
    }

    /// Every grant.
    pub fn grants(&self) -> Result<Vec<GrantEntry>, SessionError> {
        let rows = self.conn.grants()?;
        let bad = |e: serde_json::Error| SessionError::Store(e.to_string());
        rows.into_iter()
            .map(|r| {
                let crate::store::GrantRow {
                    id,
                    subject,
                    kinds,
                    objects,
                    area,
                    user: by,
                    time,
                    note,
                } = r;
                Ok(GrantEntry {
                    id,
                    grant: Grant {
                        branch: None,
                        routes: Vec::new(),
                        subject,
                        kinds: serde_json::from_str(&kinds).map_err(bad)?,
                        objects: serde_json::from_str(&objects).map_err(bad)?,
                        area: area
                            .map(|a| serde_json::from_str(&a))
                            .transpose()
                            .map_err(bad)?,
                        note,
                    },
                    by,
                    time,
                })
            })
            .collect()
    }

    /// Admin: adds a grant. Returns its id. A grant on a branch over routes
    /// ([`Grant::branch`]) is given by the branch's maker or an admin
    /// ([`crate::branch_rights`]; its own numbers).
    pub fn grant(&self, admin: &str, grant: &Grant) -> Result<i64, SessionError> {
        if grant.branch.is_some() {
            return self.grant_on_branch(admin, grant);
        }
        self.require(admin, Role::Admin)?;
        grant.check()?;
        self.conn.add_grant(&crate::store::GrantRow {
            id: 0,
            subject: grant.subject.trim().to_owned(),
            kinds: serde_json::to_string(&grant.kinds).expect("serialises"),
            objects: serde_json::to_string(&grant.objects).expect("serialises"),
            area: grant
                .area
                .as_ref()
                .map(|a| serde_json::to_string(a).expect("serialises")),
            user: admin.to_owned(),
            time: String::new(),
            note: grant.note.clone(),
        })
    }

    /// Admin: removes grant `id` (the subject's edits are then limited by
    /// their other grants, or by their role only when none is left).
    pub fn revoke(&self, admin: &str, id: i64) -> Result<Grant, SessionError> {
        self.require(admin, Role::Admin)?;
        let g = self
            .grants()?
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| refused(format!("no grant {id}")))?;
        self.conn.delete_grant(id)?;
        Ok(g.grant)
    }

    /// Refuses users whose edits are limited by grants (admins never are).
    pub fn require_unrestricted(&self, user: &str) -> Result<(), SessionError> {
        if self.role(user)? == Some(Role::Admin) || self.grants_for(user)?.is_empty() {
            return Ok(());
        }
        Err(refused(format!(
            "{user} may edit only some objects: this changes the working state at large"
        )))
    }

    /// Refuses a change of the `changed` objects (plan bounds `before` and
    /// `after` it) that `user`'s grants do not cover.
    pub(crate) fn check_edit(
        &self,
        user: &str,
        changed: &[(Kind, String)],
        before: &BTreeMap<(Kind, String), Entry>,
        after: &BTreeMap<(Kind, String), Entry>,
        points: Option<(&Points, &Points)>,
    ) -> Result<(), SessionError> {
        // A member of the branch over routes worked on: by their grants on
        // it (O17, R4).
        if let Some(member) = &self.member_grants {
            return self.check_member_edit(user, member, changed, before, after, points);
        }
        if self.role(user)? == Some(Role::Admin) {
            return Ok(());
        }
        let grants = self.grants_for(user)?;
        if grants.is_empty() {
            return Ok(());
        }
        for key in changed {
            // Reports of checks change nothing of the design.
            if matches!(key.0, Kind::Report | Kind::Annotation) {
                continue;
            }
            // A structure's own files go where it goes.
            if self.files_following.contains(key) {
                continue;
            }
            // Library files: by the "library" grant.
            if key.0 == Kind::Library {
                self.check_library_edit(user)?;
                continue;
            }
            // Points tied to structures the user may move follow them.
            if key.0 == Kind::AlignmentPoint
                && let Some((old, new)) = points
                && follows_structures(old, new, &key.1, changed)
            {
                continue;
            }
            let bounds: Vec<Bounds> = [before.get(key), after.get(key)]
                .into_iter()
                .flatten()
                .map(|e| e.bounds)
                .collect();
            // The settings kept as objects (session schema 7): by the
            // grant of their settings row, as before.
            let (kind, id) = match crate::setting_objects::row_of(key.0) {
                Some(row) => (Kind::Meta, row.to_owned()),
                None => (key.0, key.1.clone()),
            };
            if !grants.iter().any(|g| g.allows(kind, &id, &bounds)) {
                let may: Vec<String> = grants.iter().map(Grant::describe).collect();
                return Err(refused(format!(
                    "{user} may edit only {}: {} {} is outside",
                    may.join("; "),
                    key.0.as_str(),
                    key.1
                )));
            }
        }
        Ok(())
    }
}

/// Alignment points by id (those a command changed, before or after it).
pub(crate) type Points = BTreeMap<String, ohl_line::AlignmentPoint>;

/// Whether alignment point `id` only moved with the structure it is
/// tied to (one of the `changed` objects).
pub(crate) fn follows_structures(
    old: &Points,
    new: &Points,
    id: &str,
    changed: &[(Kind, String)],
) -> bool {
    let (Some(p), Some(q)) = (old.get(id), new.get(id)) else {
        return false;
    };
    (&p.structure, &p.description) == (&q.structure, &q.description)
        && (p.position == q.position
            || q.structure
                .as_ref()
                .is_some_and(|s| changed.contains(&(Kind::Structure, s.clone()))))
}

impl Session {
    /// Refuses a library change by a user whose grants do not name
    /// `library`.
    pub(crate) fn check_library_edit(&self, user: &str) -> Result<(), SessionError> {
        if self.role(user)? == Some(Role::Admin) {
            return Ok(());
        }
        let grants = self.grants_for(user)?;
        if grants.is_empty()
            || grants
                .iter()
                .any(|g| g.kinds.iter().any(|k| k == "library"))
        {
            return Ok(());
        }
        Err(refused(format!(
            "{user} may not change library files (no grant names \"library\")"
        )))
    }

    /// Every review, newest first.
    pub fn reviews(&self) -> Result<Vec<Review>, SessionError> {
        let rows = self.conn.reviews()?;
        let mut out = Vec::new();
        for row in rows {
            let crate::store::ReviewRow {
                id,
                branch,
                target,
                revision,
                author,
                time,
                note,
                reviewers,
                state,
            } = row;
            out.push(Review {
                id,
                branch,
                target,
                revision,
                author,
                time,
                note,
                reviewers: serde_json::from_str(&reviewers)
                    .map_err(|e| SessionError::Store(e.to_string()))?,
                state: ReviewState::parse(&state),
                notes: vec![],
            });
        }
        for n in self.conn.review_notes()? {
            let (review, note) = (
                n.review,
                ReviewNote {
                    user: n.user,
                    time: n.time,
                    verdict: n.verdict,
                    comment: n.comment,
                },
            );
            if let Some(r) = out.iter_mut().find(|r| r.id == review) {
                r.notes.push(note);
            }
        }
        Ok(out)
    }

    /// Review `id`.
    pub fn review(&self, id: i64) -> Result<Review, SessionError> {
        self.reviews()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| refused(format!("no review #{id}")))
    }

    /// Submits branch `branch` for review into `target`, naming reviewers
    /// (who must be users of the project). Returns the review's id.
    pub fn submit_review(
        &self,
        user: &str,
        branch: &str,
        target: &str,
        reviewers: &[String],
        note: &str,
    ) -> Result<i64, SessionError> {
        self.require(user, Role::Designer)?;
        let revision = self
            .branch_revision(branch)?
            .ok_or_else(|| refused(format!("branch \"{branch}\" has no revision")))?;
        self.branch_revision(target)?;
        if branch == target {
            return Err(refused("a branch is reviewed into another branch"));
        }
        // Reviewers decide: designers or admins, never the author (a
        // viewer — e.g. added on joining with the general invitation —
        // approves nothing; security review 2026-10-26, M1).
        // O17, R5: on a network a branch over routes' parts are approved by
        // who has review on each route on it (the rights, decided by the
        // server): a checker reviews there.
        let by_rights = self.branch_rules_outside().is_some() && self.route_branch(branch).is_ok();
        for r in reviewers {
            match self.role(r)? {
                None => {
                    return Err(refused(format!("reviewer {r}: not a user of the project")));
                }
                Some(role) if role < Role::Designer && !by_rights => {
                    return Err(refused(format!(
                        "reviewer {r} is a {}: reviewers are designers or admins",
                        role.as_str()
                    )));
                }
                Some(_) if r == user => {
                    return Err(refused("the author does not review their own branch"));
                }
                Some(_) => {}
            }
        }
        let open: Option<i64> = self.conn.open_review(branch, target)?;
        if let Some(id) = open {
            return Err(refused(format!(
                "review #{id} of {branch} into {target} is still open"
            )));
        }
        self.conn.add_review(&crate::store::ReviewRow {
            id: 0,
            branch: branch.to_owned(),
            target: target.to_owned(),
            revision,
            author: user.to_owned(),
            time: String::new(),
            note: note.trim().to_owned(),
            reviewers: serde_json::to_string(reviewers).expect("serialises"),
            state: "open".to_owned(),
        })
    }

    /// Who approves or rejects a review: a named reviewer who is (still) a
    /// designer, or an admin — never its author.
    fn may_review(&self, user: &str, review: &Review) -> Result<(), SessionError> {
        let role = self.role(user)?;
        if review.author == user {
            return Err(refused(format!(
                "{user} wrote review #{}: another user decides it",
                review.id
            )));
        }
        if role.is_some_and(|r| r < Role::Designer) {
            return Err(refused(format!(
                "{user} is a viewer: reviews are decided by designers or admins"
            )));
        }
        let admin = role == Some(Role::Admin);
        if admin || (role.is_some() && review.reviewers.iter().any(|r| r == user)) {
            return Ok(());
        }
        Err(refused(format!(
            "{user} is not a reviewer of review #{} (reviewers: {}; admins)",
            review.id,
            if review.reviewers.is_empty() {
                "none named".to_owned()
            } else {
                review.reviewers.join(", ")
            }
        )))
    }

    /// A reviewer (or an admin) approves or rejects review `id`, with a
    /// comment. The review of a branch over routes into the mains is
    /// decided on as each of its routes is
    /// ([`Session::decide_route_approval`]): approved here, every route is
    /// — refused while somebody rejects one, which is decided on by its
    /// name —; rejected here, the whole review is.
    pub fn decide_review(
        &mut self,
        user: &str,
        id: i64,
        approve: bool,
        comment: &str,
    ) -> Result<ReviewState, SessionError> {
        let review = self.review(id)?;
        self.may_review(user, &review)?;
        if review.state != ReviewState::Open {
            return Err(refused(format!(
                "review #{id} is {}",
                review.state.as_str()
            )));
        }
        if self.branch_revision(&review.branch)?.as_deref() != Some(review.revision.as_str()) {
            return Err(refused(format!(
                "branch {} changed since it was submitted: submit it again",
                review.branch
            )));
        }
        if review.target == crate::versions::MAIN && self.route_branch(&review.branch).is_ok() {
            if approve {
                self.check_no_reject(&review.branch, None)?;
            }
            self.decide_route_approval(user, &review.branch, None, approve, comment, None)?;
            return Ok(self.review(id)?.state);
        }
        let state = if approve {
            ReviewState::Approved
        } else {
            ReviewState::Rejected
        };
        let tx = crate::Step::begin(&*self.conn)?;
        tx.set_review_state(id, state.as_str())?;
        tx.add_review_note(
            id,
            user,
            if approve { "approve" } else { "reject" },
            comment.trim(),
        )?;
        tx.commit()?;
        Ok(state)
    }

    /// Merges approved review `id` (by its author, a reviewer or an admin;
    /// also into a protected branch): its target must be the current
    /// branch, and the branch as approved. An admin merges alone: no
    /// approval by somebody else needed, an admin's merge being the
    /// approval (decided 2026-10-26).
    pub fn merge_review(
        &mut self,
        user: &str,
        id: i64,
        message: Option<&str>,
        choices: &Choices,
    ) -> Result<MergeOutcome, SessionError> {
        let review = self.review(id)?;
        // Its author, a reviewer or an admin merges.
        self.require(user, Role::Designer)?;
        if review.author != user {
            self.may_review(user, &review)?;
        }
        // Into a protected branch: approved by somebody else than the one
        // who merges, who is (still) a designer or an admin (security
        // review 2026-10-26, M1).
        let admin = self.role(user)? == Some(Role::Admin);
        if !admin && self.find_ref(&review.target)?.is_some_and(|r| r.protected) {
            let mut other = false;
            for n in review.notes.iter().filter(|n| n.verdict == "approve") {
                if n.user != user && n.user != review.author {
                    other |= self.role(&n.user)?.is_some_and(|r| r >= Role::Designer);
                }
            }
            if !other {
                return Err(refused(format!(
                    "{} is protected: review #{id} is merged after an approval by somebody else \
                     than the one merging it",
                    review.target
                )));
            }
        }
        if review.state != ReviewState::Approved && !(admin && review.state == ReviewState::Open) {
            return Err(refused(format!(
                "review #{id} is {}, not approved",
                review.state.as_str()
            )));
        }
        if self.branch_revision(&review.branch)?.as_deref() != Some(review.revision.as_str()) {
            return Err(refused(format!(
                "branch {} changed since its approval: submit it again",
                review.branch
            )));
        }
        if !self.is_line(&review.target) {
            return Err(refused(format!(
                "branch {} (the review's target) does not exist any more",
                review.target
            )));
        }
        let message = message.map(str::to_owned).unwrap_or_else(|| {
            format!(
                "Merge {} into {} (review #{id})",
                review.branch, review.target
            )
        });
        // Merged into its target, whichever line the user works on.
        let target = review.target.clone();
        let revision = review.revision.clone();
        let branch = review.branch.clone();
        let outcome = self.with_line(&target, |s| {
            s.merge_as(
                user,
                &revision,
                Some(&branch),
                Some(&message),
                choices,
                true,
            )
        })?;
        let tx = crate::Step::begin(&*self.conn)?;
        tx.set_review_state(id, "merged")?;
        tx.add_review_note(id, user, "merge", "")?;
        tx.commit()?;
        Ok(outcome)
    }
}
