// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The branches over routes of a network, as OHL-Design's **Routes** page
//! asks for them and acts on them while it follows a working set
//! (2026-12-24): what a branch changes, where it stands, what merging it
//! would change, and the acts — submitted for review, approved or
//! rejected, merged.
//!
//! Additive (protocol 4 kept): a server whose
//! [`crate::stream::NetworkInfo::admin`] is below [`ON_BRANCH_FROM`] does
//! not know [`crate::ClientMsg::OnBranch`], and the page says so in place
//! of asking. Since [`PARTS_FROM`] (2026-12-25) a reject is one route's:
//! the review stays open, the part is submitted again alone
//! ([`BranchAsk::Submit`]'s `route`), and the whole review is rejected by
//! an act of its own ([`BranchAsk::Reject`]). A program of before it is
//! answered in the same messages: it reads a route rejected as waiting, and
//! its approval never ends a reject it was not told of.
//!
//! Every act carries the state of the branch its user looked at (`seen`,
//! as the answer they read gave it): a branch changed since is not acted
//! on. The server decides each question and each act by the rights as they
//! are when it is asked.

use ohl_session::branch_page::{BranchPage, CheckRow};
use ohl_session::versions::{Choices, Conflict, Diff};
use serde::{Deserialize, Serialize};

use crate::admin::MembersView;

/// The admin messages' version ([`crate::admin::ADMIN`]) from which a
/// server knows [`crate::ClientMsg::OnBranch`].
pub const ON_BRANCH_FROM: u32 = 6;

/// The admin messages' version from which a reject is one route's.
pub const PARTS_FROM: u32 = 7;

/// Said by a server of before [`PARTS_FROM`] of what it does not know
/// (its standing leaves it out).
fn older() -> Option<String> {
    Some("the network's server is older: a reject there is of the whole review".into())
}

/// Objects in conflict one [`BranchPlan`] lists at most: above, the
/// branch brings the mains' changes in first.
pub const CONFLICTS_MAX: usize = 300;

/// The conflicts' values one [`BranchPlan`] holds at most, bytes.
pub const CONFLICT_BYTES_MAX: usize = 4 << 20;

/// Changed objects (and library files) one [`BranchPlan`] lists at most.
pub const CHANGES_MAX: usize = 300;

/// A free text of these messages at most, characters.
const TEXT_MAX: usize = 2000;

/// A name (a branch, a route, a user) at most, characters.
const NAME_MAX: usize = 200;

/// Said when a branch, or the mains it is merged into, changed since its
/// user looked.
pub const CHANGED_SINCE: &str =
    "it changed since you looked at it: nothing was done — look at it again, then decide";

/// A question about, or an act on, a branch over routes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum BranchAsk {
    /// *What this branch changes* ([`BranchReply::Page`]).
    Page {
        /// The branch.
        branch: String,
        /// Main's performed checks compared with the branch's.
        #[serde(default)]
        checks: bool,
    },
    /// Its members, its review, where each route's approval stands, and
    /// what the asker may do ([`BranchReply::Standing`]).
    Standing {
        /// The branch.
        branch: String,
    },
    /// What merging it would change, nothing changed
    /// ([`BranchReply::Plan`]).
    Plan {
        /// The branch.
        branch: String,
        /// The merge group (none: every route it changed).
        #[serde(default)]
        routes: Option<Vec<String>>,
        /// The conflicts settled so far.
        #[serde(default)]
        choices: Choices,
    },
    /// Submitted for review into the mains: the branch, or one part of it
    /// again.
    Submit {
        /// The branch.
        branch: String,
        /// Its state as looked at ([`BranchStanding::seen`]).
        seen: String,
        /// Its reviewers.
        #[serde(default)]
        reviewers: Vec<String>,
        /// What it is about.
        #[serde(default)]
        note: String,
        /// Its part on this route only, again, in the open review (which
        /// keeps its reviewers). A server of before [`PARTS_FROM`] refuses
        /// it: the branch is submitted already.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route: Option<String>,
    },
    /// Its part on one route approved or rejected.
    Decide {
        /// The branch.
        branch: String,
        /// Its state as looked at ([`PageSeen::seen`]).
        seen: String,
        /// The route (empty: the model's own history).
        route: String,
        /// Approved (else rejected).
        approve: bool,
        /// Comment.
        #[serde(default)]
        comment: String,
        /// Whose rejects of the part, as it is now, the user knows this
        /// approval ends: it is refused while somebody else rejects it who
        /// is not named here.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        over: Vec<String>,
    },
    /// The whole review rejected: every route of it, by who may approve
    /// them all; the review is closed.
    Reject {
        /// The branch.
        branch: String,
        /// Its state as looked at ([`PageSeen::seen`]).
        seen: String,
        /// Comment.
        #[serde(default)]
        comment: String,
    },
    /// Merged into the mains of the routes it changed.
    Merge {
        /// The branch.
        branch: String,
        /// Its state and the mains', as looked at ([`BranchPlan::seen`]).
        seen: String,
        /// The merge group (none: every route it changed).
        #[serde(default)]
        routes: Option<Vec<String>>,
        /// The revision's message.
        #[serde(default)]
        message: Option<String>,
        /// The conflicts settled.
        #[serde(default)]
        choices: Choices,
    },
}

impl BranchAsk {
    /// The branch.
    pub fn branch(&self) -> &str {
        match self {
            Self::Page { branch, .. }
            | Self::Standing { branch }
            | Self::Plan { branch, .. }
            | Self::Submit { branch, .. }
            | Self::Decide { branch, .. }
            | Self::Reject { branch, .. }
            | Self::Merge { branch, .. } => branch,
        }
    }

    /// Whether it changes something (else it only asks).
    pub fn is_act(&self) -> bool {
        matches!(
            self,
            Self::Submit { .. } | Self::Decide { .. } | Self::Reject { .. } | Self::Merge { .. }
        )
    }

    /// In words (the audit, the log).
    pub fn describe(&self) -> String {
        let on = |route: &str| {
            if route.is_empty() {
                "the model's own history".to_owned()
            } else {
                format!("route {route}")
            }
        };
        match self {
            Self::Page { .. } => "what the branch changes".into(),
            Self::Standing { .. } => "where the branch stands".into(),
            Self::Plan { .. } => "what merging the branch would change".into(),
            Self::Submit { route: None, .. } => "submit the branch for review".into(),
            Self::Submit { route: Some(r), .. } => {
                format!("submit the branch again on {}", on(r))
            }
            Self::Decide { route, approve, .. } => format!(
                "{} the branch on {}",
                if *approve { "approve" } else { "reject" },
                on(route)
            ),
            Self::Reject { .. } => "reject the whole review of the branch".into(),
            Self::Merge { routes: None, .. } => "merge the branch".into(),
            Self::Merge {
                routes: Some(r), ..
            } => format!("merge {} route(s) of the branch", r.len()),
        }
    }

    /// Within what a server takes (sizes; what it names is decided by the
    /// rights).
    pub fn check(&self) -> Result<(), String> {
        let name = |t: &str| t.chars().count() <= NAME_MAX;
        let text = |t: &str| t.chars().count() <= TEXT_MAX;
        let choices = |c: &Choices| {
            // (A choice for an object, and for each of its fields shown.)
            c.len() <= CONFLICTS_MAX * 32 && c.keys().all(|k| text(k))
        };
        let routes = |r: &Option<Vec<String>>| {
            r.as_ref()
                .is_none_or(|r| r.len() <= 1000 && r.iter().all(|x| name(x)))
        };
        let good = name(self.branch())
            && match self {
                Self::Page { .. } | Self::Standing { .. } => true,
                Self::Plan {
                    routes: r,
                    choices: c,
                    ..
                } => routes(r) && choices(c),
                Self::Submit {
                    seen,
                    reviewers,
                    note,
                    route,
                    ..
                } => {
                    name(seen)
                        && text(note)
                        && route.as_ref().is_none_or(|r| name(r))
                        && reviewers.len() <= 50
                        && reviewers.iter().all(|r| name(r))
                }
                Self::Decide {
                    seen,
                    route,
                    comment,
                    over,
                    ..
                } => {
                    name(seen)
                        && name(route)
                        && text(comment)
                        && over.len() <= 1000
                        && over.iter().all(|u| name(u))
                }
                Self::Reject { seen, comment, .. } => name(seen) && text(comment),
                Self::Merge {
                    seen,
                    routes: r,
                    message,
                    choices: c,
                    ..
                } => {
                    name(seen)
                        && routes(r)
                        && choices(c)
                        && message.as_ref().is_none_or(|m| text(m))
                }
            };
        if good {
            Ok(())
        } else {
            Err("a name, a text or a list of it is too long".into())
        }
    }
}

/// The answer to a [`BranchAsk`]. (An act carried out is answered as any
/// edit is, with [`crate::ServerMsg::Response`] of its id; refused, with
/// the reason in its place here.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", content = "data", rename_all = "snake_case")]
pub enum BranchReply {
    /// [`BranchAsk::Page`].
    Page(Box<PageSeen>),
    /// [`BranchAsk::Standing`].
    Standing(Box<BranchStanding>),
    /// [`BranchAsk::Plan`].
    Plan(Box<BranchPlan>),
}

/// What a branch changes, and the state it was read at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageSeen {
    /// The branch's state (an approval of it names it).
    pub seen: String,
    /// The page: what the asker may see; the rest counted.
    pub page: BranchPage,
    /// The checks compared (none: not asked).
    pub checks: Option<Vec<CheckRow>>,
}

/// A branch's open review.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenReview {
    /// Its number.
    pub id: i64,
    /// Its reviewers (told to who works on the branch or may approve it).
    pub reviewers: Vec<String>,
    /// Reviewers not told, counted.
    pub hidden: usize,
}

/// Where a branch stands and what its asker may do with it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BranchStanding {
    /// Its members, its routes with their approvals, its acts.
    pub members: MembersView,
    /// Its state (submitting it names it).
    pub seen: String,
    /// It holds work not committed.
    pub uncommitted: bool,
    /// Its merge groups (those of routes the asker may see).
    pub groups: Vec<Vec<String>>,
    /// Its open review.
    pub review: Option<OpenReview>,
    /// Why the asker may not submit it (none: they may).
    pub submit: Option<String>,
    /// Why the asker may not merge it (none: they may ask what it would
    /// change).
    pub merge: Option<String>,
    /// Per route changed, why the asker may not decide on it (none: they
    /// may).
    pub decide: Vec<(String, Option<String>)>,
    /// Per route changed, why the asker may not submit its part again alone
    /// (none: they may). Empty from a server of before [`PARTS_FROM`].
    #[serde(default)]
    pub again: Vec<(String, Option<String>)>,
    /// Why the asker may not reject the whole review (none: they may).
    #[serde(default = "older")]
    pub reject: Option<String>,
}

impl BranchStanding {
    /// Why the asker may not approve or reject route `route` (none: they
    /// may).
    pub fn decides(&self, route: &str) -> Option<&str> {
        match self.decide.iter().find(|(r, _)| r == route) {
            Some((_, why)) => why.as_deref(),
            None => Some("the branch changed nothing on it"),
        }
    }

    /// Whether the asker may submit the part on route `route` again alone.
    pub fn submits_again(&self, route: &str) -> bool {
        self.again
            .iter()
            .any(|(r, why)| r == route && why.is_none())
    }
}

/// What merging a branch would change, worked out by the server.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BranchPlan {
    /// The branch.
    pub branch: String,
    /// The routes merged (those the asker may see).
    pub routes: Vec<String>,
    /// Routes merged that the asker may not see, counted.
    pub hidden_routes: usize,
    /// Every route it changed.
    pub all: bool,
    /// The state of the branch and of the mains it goes into (the merge
    /// names it).
    pub seen: String,
    /// The conflicts, settled or not (at most [`CONFLICTS_MAX`]).
    pub conflicts: Vec<Conflict>,
    /// What changes on main (at most [`CHANGES_MAX`] objects and as many
    /// library files, the fields by name, their values left out).
    pub changes: Diff,
    /// The changes in a line, those left out and hidden counted too.
    pub summary: String,
    /// Changes shown to who may see them but left out of `changes`.
    pub more: usize,
    /// Changed objects the asker may not see, counted.
    pub hidden: usize,
    /// Why main would not be valid.
    pub problem: Option<String>,
    /// What to know about it.
    pub notes: Vec<String>,
    /// Why it is not merged as things are.
    pub refusal: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_too_long_is_refused() {
        let ask = |branch: String| BranchAsk::Standing { branch };
        assert!(ask("work".into()).check().is_ok());
        assert!(ask("x".repeat(201)).check().is_err());
        let submit = |n: usize, note: usize| BranchAsk::Submit {
            branch: "work".into(),
            seen: "a".into(),
            reviewers: vec!["rita".into(); n],
            note: "n".repeat(note),
            route: None,
        };
        assert!(submit(3, 20).check().is_ok());
        assert!(submit(51, 20).check().is_err());
        assert!(submit(3, 2001).check().is_err());
        let plan = BranchAsk::Plan {
            branch: "work".into(),
            routes: None,
            choices: (0..=CONFLICTS_MAX * 32)
                .map(|k| (format!("structure:{k}"), ohl_session::versions::Side::Ours))
                .collect(),
        };
        assert!(plan.check().is_err());
    }

    #[test]
    fn the_messages_keep_their_form() {
        let m = crate::ClientMsg::OnBranch {
            id: 4,
            model: "CH".into(),
            ask: BranchAsk::Standing {
                branch: "work".into(),
            },
        };
        assert_eq!(
            serde_json::to_string(&m).unwrap(),
            r#"{"type":"on_branch","id":4,"model":"CH","ask":{"ask":"standing","branch":"work"}}"#
        );
        // What a program of before the rejects per route sends and reads:
        // the same words, nothing more said to it than is so.
        let decide = |over: Vec<String>| BranchAsk::Decide {
            branch: "work".into(),
            seen: "a".into(),
            route: "r".into(),
            approve: true,
            comment: String::new(),
            over,
        };
        let old = r#"{"ask":"decide","branch":"work","seen":"a","route":"r","approve":true,"comment":""}"#;
        assert_eq!(serde_json::to_string(&decide(vec![])).unwrap(), old);
        assert_eq!(
            serde_json::from_str::<BranchAsk>(old).unwrap(),
            decide(vec![])
        );
        let old = r#"{"ask":"submit","branch":"work","seen":"a"}"#;
        assert!(matches!(
            serde_json::from_str::<BranchAsk>(old).unwrap(),
            BranchAsk::Submit { route: None, .. }
        ));
        // An older server's standing: the whole review is not rejected by
        // the new act, no part is submitted again.
        let mut v = serde_json::to_value(BranchStanding::default()).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("again");
        o.remove("reject");
        let s: BranchStanding = serde_json::from_value(v).unwrap();
        assert!(s.reject.unwrap().contains("older") && s.again.is_empty());
    }
}
