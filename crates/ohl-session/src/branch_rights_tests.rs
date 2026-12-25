// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Rights on branches over routes (O17, R4): a project file's rules and
//! the network's one function.

use super::*;
use crate::branch_rights::{ApprovalState, Membership, route_words};
use crate::collab::Grant;
use crate::in_place_tests::Rng;
use crate::rights::*;
use crate::shared_tests::own_structure;
use crate::versions::{Choices, MAIN};
use ohl_core::grid::Bounds;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-brights-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A project of the line with two routes (`main`, `branch`) sharing T3,
/// committed once; ana admin, ben, cat and dan designers, eve viewer.
fn open(name: &str) -> Session {
    let path = dir(name).join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    let mut s = Session::open(&path).unwrap();
    s.import(&crate::shared_tests::line(), "ana").unwrap();
    for u in ["ben", "cat", "dan"] {
        s.set_user("ana", u, Role::Designer).unwrap();
    }
    s.set_user("ana", "eve", Role::Viewer).unwrap();
    s.commit("ana", "as imported").unwrap();
    s
}

fn routes(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|x| (*x).to_owned()).collect()
}

fn shift(s: &mut Session, user: &str, id: &str, dx: f64) -> Result<Applied, SessionError> {
    let p = s.line().structure(id).expect("there").position;
    s.apply(
        user,
        Command::MoveStructure {
            id: id.to_owned(),
            position: [p[0] + dx, p[1], p[2]],
        },
    )
}

fn on_branch(branch: &str, routes: &[&str], kinds: &[&str], subject: &str) -> Grant {
    Grant {
        subject: subject.into(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        branch: Some(branch.into()),
        routes: routes.iter().map(|r| (*r).to_owned()).collect(),
        ..Grant::default()
    }
}

#[test]
fn members_work_by_their_grants_on_their_routes_only() {
    let mut s = open("members");
    let a = own_structure(&mut s, "main");
    let b = own_structure(&mut s, "branch");
    s.create_route_branch("ben", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    // A designer who is no member does not work on someone else's branch.
    let err = shift(&mut s, "cat", &b, 0.1).unwrap_err().to_string();
    assert!(err.contains("may not work on it"), "{err}");
    assert!(s.commit("cat", "x").is_err());
    assert_eq!(s.membership("cat", "w").unwrap(), Membership::Outside);
    // A member: on route branch only, structures only.
    let id = s
        .grant("ben", &on_branch("w", &["branch"], &["structure"], "cat"))
        .unwrap();
    assert!(matches!(
        s.membership("cat", "w").unwrap(),
        Membership::Member(_)
    ));
    shift(&mut s, "cat", &b, 0.1).unwrap();
    // T3 is on both routes: a structure on one of the member's routes.
    shift(&mut s, "cat", "T3", 0.05).unwrap();
    let err = shift(&mut s, "cat", &a, 0.1).unwrap_err().to_string();
    assert!(err.contains("only on the routes given"), "{err}");
    // The maker and an admin work on it; the member commits.
    shift(&mut s, "ben", &a, 0.1).unwrap();
    shift(&mut s, "ana", &a, 0.1).unwrap();
    s.commit("cat", "work").unwrap();
    // The grant never reaches main or another branch.
    s.create_route_branch("dan", "v", &routes(&["branch"]), MAIN, "")
        .unwrap();
    s.select_line("v").unwrap();
    assert!(shift(&mut s, "cat", &b, 0.1).is_err());
    // Only the maker or an admin gives; a viewer is no reviewer either.
    assert!(
        s.grant("cat", &on_branch("w", &["main"], &[], "dan"))
            .is_err()
    );
    assert!(
        s.grant("ben", &on_branch("w", &["nowhere"], &[], "dan"))
            .is_err()
    );
    // Taken back: nothing any more.
    s.select_line("w").unwrap();
    s.revoke_on_branch("ben", "w", id).unwrap();
    assert!(shift(&mut s, "cat", &b, 0.1).is_err());
    let acts: Vec<String> = s
        .route_branch_audit(Some("w"))
        .unwrap()
        .into_iter()
        .map(|a| a.act)
        .collect();
    assert_eq!(acts, ["made", "granted", "revoked"], "{acts:?}");
}

#[test]
fn a_grant_on_a_branch_never_widens_a_project_grant_on_main() {
    let mut s = open("main-unchanged");
    let b = own_structure(&mut s, "branch");
    // cat may edit T1 only (a project grant).
    s.grant(
        "ana",
        &Grant {
            subject: "cat".into(),
            objects: vec!["T1".into()],
            ..Grant::default()
        },
    )
    .unwrap();
    s.create_route_branch("ben", "w", &routes(&["branch"]), MAIN, "")
        .unwrap();
    s.grant("ana", &on_branch("w", &[], &[], "cat")).unwrap();
    s.select_line("w").unwrap();
    // On the branch, by the grant given there (an admin's: no cap).
    shift(&mut s, "cat", &b, 0.1).unwrap();
    s.select_line(MAIN).unwrap();
    let err = shift(&mut s, "cat", &b, 0.1).unwrap_err().to_string();
    assert!(err.contains("is outside"), "{err}");
}

#[test]
fn the_givers_rights_cap_the_grant_at_each_use() {
    let mut s = open("cap");
    let b = own_structure(&mut s, "branch");
    s.create_route_branch("ben", "w", &routes(&["branch", "main"]), MAIN, "")
        .unwrap();
    // ben may edit T1 only: what he gives on his branch is capped so.
    let own = s
        .grant(
            "ana",
            &Grant {
                subject: "ben".into(),
                objects: vec!["T1".into()],
                ..Grant::default()
            },
        )
        .unwrap();
    s.grant("ben", &on_branch("w", &[], &[], "cat")).unwrap();
    s.select_line("w").unwrap();
    assert!(shift(&mut s, "cat", &b, 0.1).is_err());
    // The cap read at each use: ben's own grant taken away, cat may.
    s.revoke("ana", own).unwrap();
    shift(&mut s, "cat", &b, 0.1).unwrap();
    // ben a viewer now: what he gave gives nothing.
    s.set_user("ana", "ben", Role::Viewer).unwrap();
    assert!(shift(&mut s, "cat", &b, 0.1).is_err());
}

#[test]
fn widening_extends_no_grant_until_ticked() {
    let mut s = open("widen");
    let b = own_structure(&mut s, "branch");
    s.create_route_branch("ben", "w", &routes(&["main"]), MAIN, "")
        .unwrap();
    let id = s.grant("ben", &on_branch("w", &[], &[], "cat")).unwrap();
    assert_eq!(
        s.branch_grants(Some("w")).unwrap()[0].grant.routes,
        vec!["main".to_owned()]
    );
    s.widen_route_branch("ben", "w", "branch").unwrap();
    let asked = s.branch_grants_without("w", "branch").unwrap();
    assert_eq!(asked.len(), 1);
    s.select_line("w").unwrap();
    assert!(shift(&mut s, "cat", &b, 0.1).is_err());
    // Ticked by someone who may give rights there.
    assert!(s.extend_branch_grant("cat", "w", id, "branch").is_err());
    s.extend_branch_grant("ben", "w", id, "branch").unwrap();
    shift(&mut s, "cat", &b, 0.1).unwrap();
    assert!(s.branch_grants_without("w", "branch").unwrap().is_empty());
}

#[test]
fn approvals_per_route_lapse_only_where_the_part_changed() {
    let mut s = open("approvals");
    let a = own_structure(&mut s, "main");
    let b = own_structure(&mut s, "branch");
    s.protect_branch("ana", MAIN, true).unwrap();
    s.create_route_branch("ben", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(&mut s, "ben", &a, 0.2).unwrap();
    shift(&mut s, "ben", &b, -0.2).unwrap();
    s.commit("ben", "one on each").unwrap();
    s.select_line(MAIN).unwrap();
    let err = s
        .merge_route_branch("ben", "w", None, None, &Choices::new())
        .unwrap_err()
        .to_string();
    assert!(err.contains("waits for an approval"), "{err}");
    // The maker reviews nothing of his own.
    assert!(
        s.submit_route_branch("ben", "w", &["ben".into()], "")
            .is_err()
    );
    let (_, needed) = s
        .submit_route_branch("ben", "w", &["dan".into()], "two routes")
        .unwrap();
    assert_eq!(needed, routes(&["main", "branch"]));
    // Not a reviewer, the maker: refused.
    assert!(
        s.decide_route_approval("cat", "w", None, true, "", None)
            .is_err()
    );
    assert!(
        s.decide_route_approval("ben", "w", None, true, "", None)
            .is_err()
    );
    assert_eq!(
        s.decide_route_approval("dan", "w", None, true, "fine", None)
            .unwrap()
            .len(),
        2
    );
    // By which right is in the branch's audit. (A project file has no right
    // to review a route: a reviewer named, or an admin.)
    let last = s.route_branch_audit(Some("w")).unwrap().pop().unwrap();
    assert_eq!((last.act.as_str(), last.user.as_str()), ("approved", "dan"));
    assert!(last.detail.ends_with("(by a reviewer named)"), "{last:?}");
    // A later change of route main lapses its approval only.
    s.select_line("w").unwrap();
    shift(&mut s, "ben", &a, 0.1).unwrap();
    s.commit("ben", "again").unwrap();
    let states = s.route_approvals("w").unwrap();
    let main = states.iter().find(|x| x.route == "main").unwrap();
    let branch = states.iter().find(|x| x.route == "branch").unwrap();
    assert!(main.approved.is_empty() && main.lapsed == vec!["dan".to_owned()]);
    assert_eq!(branch.approved, vec!["dan".to_owned()]);
    s.select_line(MAIN).unwrap();
    let err = s
        .merge_route_branch("ben", "w", None, None, &Choices::new())
        .unwrap_err()
        .to_string();
    assert!(err.contains(&route_words("main")), "{err}");
    s.decide_route_approval("dan", "w", Some("main"), true, "", None)
        .unwrap();
    let out = s
        .merge_route_branch("ben", "w", None, None, &Choices::new())
        .unwrap();
    assert!(out.all);
    let review = s.reviews().unwrap().remove(0);
    assert_eq!(review.state, crate::collab::ReviewState::Merged);
    let acts: Vec<String> = s
        .route_branch_audit(Some("w"))
        .unwrap()
        .into_iter()
        .map(|a| a.act)
        .collect();
    assert_eq!(
        acts,
        ["made", "submitted", "approved", "approved", "merged"],
        "{acts:?}"
    );
}

/// The branch's part on route `route`.
fn part(s: &Session, branch: &str, route: &str) -> ApprovalState {
    s.route_approvals(branch)
        .unwrap()
        .into_iter()
        .find(|a| a.route == route)
        .unwrap()
}

fn review_state(s: &Session) -> crate::collab::ReviewState {
    s.reviews()
        .unwrap()
        .into_iter()
        .max_by_key(|r| r.id)
        .unwrap()
        .state
}

/// A branch of `ben` over routes main and branch, one structure moved on
/// each, submitted to dan and cat; main protected or not. Gives the two
/// structures.
fn two_parts(s: &mut Session, protected: bool) -> (String, String) {
    let a = own_structure(s, "main");
    let b = own_structure(s, "branch");
    s.protect_branch("ana", MAIN, protected).unwrap();
    s.create_route_branch("ben", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(s, "ben", &a, 0.2).unwrap();
    shift(s, "ben", &b, -0.2).unwrap();
    s.commit("ben", "one on each").unwrap();
    s.select_line(MAIN).unwrap();
    s.submit_route_branch("ben", "w", &["dan".into(), "cat".into()], "")
        .unwrap();
    (a, b)
}

#[test]
fn a_reject_counts_for_its_route_and_the_other_is_approved_and_merged() {
    use crate::collab::ReviewState;
    // Whether or not main is protected: a rejected part is not merged.
    for protected in [true, false] {
        let mut s = open(&format!("reject-one-{protected}"));
        let (_, b) = two_parts(&mut s, protected);
        s.decide_route_approval("dan", "w", Some("branch"), false, "too far", None)
            .unwrap();
        assert_eq!(review_state(&s), ReviewState::Open);
        let on = part(&s, "w", "branch");
        assert!(on.needed && on.rejected == ["dan"], "{on:?}");
        s.decide_route_approval("cat", "w", Some("main"), true, "", None)
            .unwrap();
        // The review's one state: not approved while a route is rejected.
        assert_eq!(review_state(&s), ReviewState::Open);
        // Nobody merges the rejected part: not its maker, not an admin, not
        // as a whole, nor by the ways of a program that knows no routes.
        let id = s.reviews().unwrap()[0].id;
        for who in ["ben", "ana"] {
            for of in [None, Some(routes(&["branch"]))] {
                let e = s
                    .merge_route_branch(who, "w", of.as_ref(), None, &Choices::new())
                    .unwrap_err()
                    .to_string();
                assert!(
                    e.contains("rejected on route branch (by dan)") && !e.contains("route main"),
                    "{who}: {e}"
                );
            }
            assert!(s.merge_review(who, id, None, &Choices::new()).is_err());
            assert!(s.merge(who, "w", None, &Choices::new()).is_err());
        }
        assert!(s.decide_review("ana", id, true, "").is_err());
        assert_eq!(review_state(&s), ReviewState::Open);
        // The other part is merged alone.
        let out = s
            .merge_route_branch("ben", "w", Some(&routes(&["main"])), None, &Choices::new())
            .unwrap();
        assert!(!out.all);
        assert_eq!(review_state(&s), ReviewState::Open);
        assert_eq!(part(&s, "w", "branch").rejected, ["dan"]);
        // The rejected part changed: the verdict is of what was; submitted
        // again alone, approved, merged.
        s.select_line("w").unwrap();
        shift(&mut s, "ben", &b, 0.1).unwrap();
        s.commit("ben", "nearer").unwrap();
        s.select_line(MAIN).unwrap();
        let on = part(&s, "w", "branch");
        assert!(on.rejected.is_empty() && on.lapsed == ["dan"], "{on:?}");
        assert_eq!(on.needed, protected);
        s.submit_route_again("ben", "w", "branch", "nearer now")
            .unwrap();
        let again = part(&s, "w", "branch").again.unwrap();
        assert_eq!(
            (again.user.as_str(), again.note.as_str()),
            ("ben", "nearer now")
        );
        assert!(s.submit_route_again("ben", "w", "branch", "").is_err());
        s.decide_route_approval("dan", "w", Some("branch"), true, "", None)
            .unwrap();
        let on = part(&s, "w", "branch");
        assert!(on.approved == ["dan"] && on.again.is_none(), "{on:?}");
        assert_eq!(review_state(&s), ReviewState::Approved);
        let out = s
            .merge_route_branch("ben", "w", None, None, &Choices::new())
            .unwrap();
        assert!(out.all);
        assert_eq!(review_state(&s), ReviewState::Merged);
    }
}

#[test]
fn a_reject_is_lifted_by_a_checker_of_the_route_only() {
    use crate::collab::ReviewState;
    let mut s = open("reject-lift");
    let (a, _) = two_parts(&mut s, true);
    let ok = |s: &mut Session, who: &str, on: Option<&str>, yes: bool| {
        s.decide_route_approval(who, "w", on, yes, "", None)
    };
    // Approved, then rejected by another: the approval counts no more.
    ok(&mut s, "cat", None, true).unwrap();
    assert_eq!(review_state(&s), ReviewState::Approved);
    ok(&mut s, "dan", Some("branch"), false).unwrap();
    assert_eq!(review_state(&s), ReviewState::Open);
    let on = part(&s, "w", "branch");
    assert_eq!(
        (&on.rejected[..], &on.approved[..]),
        (&["dan".to_owned()][..], &[][..])
    );
    assert_eq!(on.approved_before, ["cat"]);
    // "Every route still waiting" leaves out what somebody else rejected.
    let e = ok(&mut s, "ana", None, true).unwrap();
    assert_eq!(e, ["main"]);
    let e = ok(&mut s, "ana", None, true).unwrap_err().to_string();
    assert!(e.contains("somebody else rejected"), "{e}");
    // Neither the maker, nor somebody who is no reviewer, nor submitting it
    // again lifts it.
    assert!(ok(&mut s, "ben", Some("branch"), true).is_err());
    assert!(ok(&mut s, "eve", Some("branch"), true).is_err());
    s.submit_route_again("ben", "w", "branch", "it is where the plan has it")
        .unwrap();
    assert_eq!(part(&s, "w", "branch").rejected, ["dan"]);
    assert!(
        s.submit_route_again("ben", "w", "main", "").is_err(),
        "approved"
    );
    // By its name, a reviewer does; then their word counts, not the earlier.
    ok(&mut s, "cat", Some("branch"), true).unwrap();
    let on = part(&s, "w", "branch");
    assert_eq!(
        (&on.approved[..], &on.rejected_before[..]),
        (&["cat".to_owned()][..], &["dan".to_owned()][..])
    );
    assert_eq!(review_state(&s), ReviewState::Approved);
    // Committed on: approved as a whole no more.
    s.select_line("w").unwrap();
    shift(&mut s, "ben", &a, 0.1).unwrap();
    s.commit("ben", "again").unwrap();
    assert_eq!(review_state(&s), ReviewState::Open);
    // Brought back to what was rejected, it is what was rejected.
    ok(&mut s, "dan", Some("main"), false).unwrap();
    shift(&mut s, "ben", &a, 0.1).unwrap();
    s.commit("ben", "further").unwrap();
    assert!(part(&s, "w", "main").rejected.is_empty());
    shift(&mut s, "ben", &a, -0.1).unwrap();
    s.commit("ben", "back").unwrap();
    assert_eq!(part(&s, "w", "main").rejected, ["dan"]);
}

#[test]
fn the_whole_review_rejected_is_closed_and_every_route_rejected() {
    use crate::collab::ReviewState;
    for by_id in [false, true] {
        let mut s = open(&format!("reject-whole-{by_id}"));
        two_parts(&mut s, true);
        s.decide_route_approval("cat", "w", Some("main"), true, "", None)
            .unwrap();
        // (By a program that knows the review only: the same.)
        if by_id {
            let id = s.reviews().unwrap()[0].id;
            assert!(s.decide_review("ben", id, false, "").is_err(), "its maker");
            assert_eq!(
                s.decide_review("dan", id, false, "no").unwrap(),
                ReviewState::Rejected
            );
        } else {
            let all = s
                .decide_route_approval("dan", "w", None, false, "no", None)
                .unwrap();
            assert_eq!(all.len(), 2);
        }
        assert_eq!(review_state(&s), ReviewState::Rejected);
        for r in ["main", "branch"] {
            assert_eq!(part(&s, "w", r).rejected, ["dan"]);
            assert!(s.submit_route_again("ben", "w", r, "").is_err());
        }
        assert!(
            s.merge_route_branch("ana", "w", None, None, &Choices::new())
                .is_err()
        );
        let last = s.route_branch_audit(Some("w")).unwrap().pop().unwrap();
        assert!(last.detail.starts_with("the whole review: "), "{last:?}");
        // Submitted again whole: a new review, the rejects still to lift.
        s.submit_route_branch("ben", "w", &["dan".into()], "")
            .unwrap();
        assert_eq!(review_state(&s), ReviewState::Open);
        assert_eq!(part(&s, "w", "main").rejected, ["dan"]);
        s.decide_route_approval("dan", "w", None, true, "", None)
            .unwrap();
        assert_eq!(review_state(&s), ReviewState::Approved);
        s.merge_route_branch("ben", "w", None, None, &Choices::new())
            .unwrap();
    }
}

#[test]
fn two_routes_tied_in_one_merge_group_wait_for_each_other() {
    let mut s = open("reject-tied");
    // A structure on both routes ties them.
    let ids: Vec<String> = s.line().structures.iter().map(|t| t.id.clone()).collect();
    let both = ids
        .into_iter()
        .find(|i| {
            s.object_routes(&[(Kind::Structure, i.clone())])[0] == routes(&["main", "branch"])
        })
        .expect("a structure of two routes");
    s.create_route_branch("ben", "w", &routes(&["main", "branch"]), MAIN, "")
        .unwrap();
    s.select_line("w").unwrap();
    shift(&mut s, "ben", &both, 0.2).unwrap();
    s.commit("ben", "the shared one").unwrap();
    s.select_line(MAIN).unwrap();
    s.submit_route_branch("ben", "w", &["dan".into(), "cat".into()], "")
        .unwrap();
    s.decide_route_approval("cat", "w", Some("main"), true, "", None)
        .unwrap();
    s.decide_route_approval("dan", "w", Some("branch"), false, "", None)
        .unwrap();
    // The approved route goes in with the rejected one, or not at all.
    for of in [None, Some(routes(&["main"])), Some(routes(&["branch"]))] {
        assert!(
            s.merge_route_branch("ben", "w", of.as_ref(), None, &Choices::new())
                .is_err(),
            "{of:?}"
        );
    }
    let all = routes(&["main", "branch"]);
    let e = s
        .merge_route_branch("ben", "w", Some(&all), None, &Choices::new())
        .unwrap_err()
        .to_string();
    assert!(e.contains("rejected on route branch (by dan)"), "{e}");
    s.decide_route_approval("cat", "w", Some("branch"), true, "", None)
        .unwrap();
    s.merge_route_branch("ben", "w", Some(&all), None, &Choices::new())
        .unwrap();
}

#[test]
fn an_admin_merges_alone_but_nothing_rejected() {
    let mut s = open("reject-admin");
    two_parts(&mut s, true);
    s.decide_route_approval("dan", "w", Some("branch"), false, "too far", None)
        .unwrap();
    assert!(
        s.merge_route_branch("ana", "w", None, None, &Choices::new())
            .is_err()
    );
    // An admin reviews every route: their approval by its name, then alone
    // (decided 2026-10-26: no approval by somebody else needed).
    s.decide_route_approval("ana", "w", Some("branch"), true, "", None)
        .unwrap();
    s.merge_route_branch("ana", "w", None, None, &Choices::new())
        .unwrap();
}

/// The property of a project file: over random grants on branches, project
/// grants, roles, widenings, commands, commits and merges by random users,
/// **no user ever writes outside their rights** — a command accepted on a
/// branch over routes is its maker's (by their own grants), an admin's or
/// a member's by a grant on that branch covering the object on one of its
/// routes and still covered by its giver; on main, a grant on a branch
/// never counts; a merge accepted is an admin's, or the maker's or a
/// member's with every route approved by somebody else where main is
/// protected.
#[test]
fn property_no_user_writes_outside_their_rights() {
    let mut s = open("property");
    let users = ["ana", "ben", "cat", "dan", "eve"];
    let all: Vec<(String, BTreeSet<String>)> = {
        let ids: Vec<String> = s.line().structures.iter().map(|t| t.id.clone()).collect();
        let keys: Vec<(Kind, String)> = ids.iter().map(|i| (Kind::Structure, i.clone())).collect();
        let r = s.object_routes(&keys);
        ids.into_iter().zip(r).collect()
    };
    let mut rng = Rng(0x0b4a_7c11);
    let mut branches: Vec<String> = Vec::new();
    let mut accepted = [0usize; 3];
    for step in 0..260 {
        let user = users[rng.below(users.len())];
        match rng.below(12) {
            0 if branches.len() < 4 => {
                let name = format!("b{step}");
                let on = match rng.below(3) {
                    0 => routes(&["main"]),
                    1 => routes(&["branch"]),
                    _ => routes(&["main", "branch"]),
                };
                s.select_line(MAIN).unwrap();
                if s.create_route_branch(user, &name, &on, MAIN, "").is_ok() {
                    branches.push(name);
                }
            }
            1 | 2 if !branches.is_empty() => {
                let b = &branches[rng.below(branches.len())];
                let who = users[rng.below(users.len())];
                let rs: Vec<&str> = match rng.below(3) {
                    0 => vec!["main"],
                    1 => vec!["branch"],
                    _ => vec![],
                };
                let kinds: Vec<&str> = if rng.below(2) == 0 {
                    vec!["structure"]
                } else {
                    vec![]
                };
                let _ = s.grant(user, &on_branch(b, &rs, &kinds, who));
            }
            3 => {
                // Project grants, roles.
                let who = users[1 + rng.below(users.len() - 1)];
                if rng.below(2) == 0 {
                    let id = &all[rng.below(all.len())].0;
                    let _ = s.grant(
                        "ana",
                        &Grant {
                            subject: who.into(),
                            objects: vec![id.clone()],
                            ..Grant::default()
                        },
                    );
                } else if rng.below(3) == 0 {
                    let role = [Role::Viewer, Role::Designer][rng.below(2)];
                    s.set_user("ana", who, role).unwrap();
                } else if let Some(g) = s.grants().unwrap().first() {
                    s.revoke("ana", g.id).unwrap();
                }
            }
            4 if !branches.is_empty() => {
                let b = &branches[rng.below(branches.len())];
                let r = ["main", "branch"][rng.below(2)];
                let _ = s.widen_route_branch(user, b, r);
                if let Some(g) = s.branch_grants_without(b, r).unwrap().first() {
                    let _ = s.extend_branch_grant(user, b, g.id, r);
                }
            }
            5 if !branches.is_empty() => {
                let b = branches[rng.below(branches.len())].clone();
                s.select_line(&b).unwrap();
                let _ = s.commit(user, "step");
            }
            6 if !branches.is_empty() => {
                let b = branches[rng.below(branches.len())].clone();
                s.select_line(MAIN).unwrap();
                if rng.below(4) == 0 {
                    let _ = s.protect_branch("ana", MAIN, rng.below(2) == 0);
                }
                if rng.below(2) == 0 {
                    let _ = s.submit_route_branch(user, &b, &["dan".into(), "cat".into()], "");
                    let r = users[rng.below(users.len())];
                    let on = [None, Some("main"), Some("branch")][rng.below(3)];
                    let _ = s.decide_route_approval(r, &b, on, rng.below(3) != 0, "", None);
                }
                let protected = s.find_ref(MAIN).unwrap().is_some_and(|r| r.protected);
                let m = s.membership(user, &b).ok();
                let role = s.role(user).unwrap();
                let restricted = !s.grants_for(user).unwrap().is_empty();
                let states = s.route_approvals(&b).unwrap_or_default();
                if s.merge_route_branch(user, &b, None, None, &Choices::new())
                    .is_ok()
                {
                    accepted[2] += 1;
                    assert!(
                        states.iter().all(|a| a.rejected.is_empty()),
                        "step {step}: {user} merged {b}, rejected"
                    );
                    assert!(role >= Some(Role::Designer), "step {step}");
                    let admin = role == Some(Role::Admin);
                    assert!(
                        admin || (!restricted && !matches!(m, None | Some(Membership::Outside))),
                        "step {step}: {user} merged {b}"
                    );
                    if protected && !admin {
                        assert!(
                            states.iter().all(|a| a.passes(user)),
                            "step {step}: {user} merged {b} unapproved"
                        );
                    }
                    branches.retain(|x| *x != b);
                }
            }
            _ => {
                // A command, on a branch or on main.
                let line = if branches.is_empty() || rng.below(4) == 0 {
                    MAIN.to_owned()
                } else {
                    branches[rng.below(branches.len())].clone()
                };
                s.select_line(&line).unwrap();
                let (id, on) = all[rng.below(all.len())].clone();
                let role = s.role(user).unwrap();
                let own = s.grants_for(user).unwrap();
                let own_ok = |id: &str| {
                    own.is_empty() || own.iter().any(|g| g.allows(Kind::Structure, id, &[]))
                };
                let expect: bool = if role < Some(Role::Designer) {
                    false
                } else if role == Some(Role::Admin) {
                    true
                } else if line == MAIN {
                    own_ok(&id)
                } else {
                    match s.membership(user, &line).unwrap() {
                        Membership::Admin => true,
                        Membership::Maker => own_ok(&id),
                        Membership::Outside => false,
                        Membership::Member(grants) => {
                            let maker = s.route_branch(&line).unwrap().by;
                            grants.iter().any(|g| {
                                let kinds_ok = g.grant.kinds.is_empty()
                                    || g.grant.kinds.iter().any(|k| k == "structure");
                                let route_ok = on.iter().any(|r| g.grant.routes.contains(r));
                                let cap = match s.role(&g.by).unwrap() {
                                    Some(Role::Admin) => true,
                                    Some(Role::Designer) if g.by == maker => {
                                        let mine = s.grants_for(&g.by).unwrap();
                                        mine.is_empty()
                                            || mine
                                                .iter()
                                                .any(|x| x.allows(Kind::Structure, &id, &[]))
                                    }
                                    _ => false,
                                };
                                kinds_ok && route_ok && cap
                            })
                        }
                    }
                };
                let dx = if rng.below(2) == 0 { 0.03 } else { -0.03 };
                // (Objects-only grants: the area is never set here, so the
                // bounds do not matter to the oracle.)
                if shift(&mut s, user, &id, dx).is_ok() {
                    accepted[usize::from(line != MAIN)] += 1;
                    assert!(
                        expect,
                        "step {step}: {user} moved {id} on {line} outside their rights"
                    );
                }
                // A member's trial taken back leaves what is kept in
                // memory (the wind sides among it) as the line is.
                s.check_kept()
                    .unwrap_or_else(|e| panic!("step {step}: {e}"));
            }
        }
    }
    // Not vacuous: commands accepted on main and on branches.
    assert!(accepted[0] > 5 && accepted[1] > 5, "{accepted:?}");
}

// ----- the network's one function -----

fn net(assignments: Vec<Assignment>) -> RightsData {
    let mut d = RightsData::shipped();
    for u in ["ann", "bob", "cid", "dee", "max"] {
        d.users.insert(u.into(), true);
    }
    d.assignments = assignments;
    d
}

fn assign(id: i64, subject: &str, role: &str, scope: Scope, by: &str) -> Assignment {
    Assignment {
        id,
        subject: Subject::parse(subject).unwrap(),
        role: Some(role.into()),
        deny: false,
        scope,
        by: by.into(),
        note: String::new(),
    }
}

fn route_scope(route: &str) -> Scope {
    Scope {
        line: Some("L".into()),
        route: Some(route.into()),
        ..Scope::default()
    }
}

fn branch_scope(branch: &str, route: &str) -> Scope {
    Scope {
        branch: Some(branch.into()),
        ..route_scope(route)
    }
}

fn object<'a>(kind: Kind, id: &'a str, routes: &'a [String]) -> Target<'a> {
    Target::Object {
        line: "L",
        kind,
        id,
        at: Placement {
            bounds: Some(Bounds::new([0.0, 0.0], [1.0, 1.0])),
            routes,
        },
    }
}

/// 2026-12-24 (OHL-Server's Branches page): who keeps a library, or holds
/// a role on the kind `library` only, is told of no branch.
#[test]
fn a_library_scope_sees_no_branch() {
    let of = |f: &dyn Fn(&mut Scope)| {
        let mut s = Scope::default();
        f(&mut s);
        s
    };
    let d = net(vec![
        assign(
            1,
            "user:ann",
            "library_maintainer",
            of(&|s| s.library_kind = Some("cables".into())),
            "max",
        ),
        assign(
            2,
            "user:bob",
            "library_maintainer",
            of(&|s| s.kind = Some("library".into())),
            "max",
        ),
        assign(3, "user:cid", "viewer", route_scope("R1"), "max"),
        assign(4, "user:dee", "viewer", route_scope("R2"), "max"),
    ]);
    let r1 = vec!["R1".to_owned()];
    let w = Target::Branch(BranchRef {
        line: "L",
        name: "w",
        maker: "max",
        routes: &r1,
    });
    for (user, sees) in [
        ("ann", false),
        ("bob", false),
        ("cid", true),
        ("dee", false),
    ] {
        assert_eq!(
            d.compile(user, &NoModels).allows(Permission::See, &w),
            sees,
            "{user}"
        );
    }
}

#[test]
fn a_branch_grant_works_on_its_branch_only_capped_by_its_giver() {
    // bob a designer of R1 makes branch w; he gives cid designer on w
    // (route R1); ann is R1's route admin; dee a designer of R1.
    let d = net(vec![
        assign(1, "user:bob", "designer", route_scope("R1"), "max"),
        assign(2, "user:cid", "designer", branch_scope("w", "R1"), "bob"),
        assign(3, "user:ann", "route_admin", route_scope("R1"), "max"),
        assign(4, "user:dee", "designer", route_scope("R1"), "max"),
        assign(5, "user:dee", "checker", branch_scope("w", "R1"), "ann"),
    ]);
    let r1 = vec!["R1".to_owned()];
    let both = vec!["R1".to_owned(), "R2".to_owned()];
    let w = BranchRef {
        line: "L",
        name: "w",
        maker: "bob",
        routes: &both,
    };
    let other = BranchRef { name: "v", ..w };
    let t = object(Kind::Structure, "T1", &r1);
    let on_w = Target::OnBranch {
        branch: w,
        target: &t,
    };
    let on_v = Target::OnBranch {
        branch: other,
        target: &t,
    };
    let cid = d.compile("cid", &NoModels);
    assert!(cid.allows(Permission::Edit, &on_w));
    assert!(!cid.allows(Permission::Edit, &t), "never on main");
    assert!(
        !cid.allows(Permission::Edit, &on_v),
        "never on another branch"
    );
    assert!(cid.allows(Permission::Edit, &Target::Branch(w)));
    assert!(!cid.allows(Permission::ManageRights, &Target::Branch(w)));
    // A designer of the route who is no member: not on w.
    let dee = d.compile("dee", &NoModels);
    assert!(dee.allows(Permission::Edit, &t));
    assert!(!dee.allows(Permission::Edit, &on_w));
    // ... but her checker grant on w (given by the route admin) approves R1.
    assert!(may_approve(&dee, &w, "R1").is_ok());
    assert!(may_approve(&dee, &w, "R2").is_err());
    // The maker by his own rights; the route admin by hers; neither on R2.
    let bob = d.compile("bob", &NoModels);
    assert!(bob.allows(Permission::Edit, &on_w));
    assert!(may_approve(&bob, &w, "R1").is_err(), "never the author");
    let ann = d.compile("ann", &NoModels);
    assert!(ann.allows(Permission::Edit, &on_w));
    let t2 = object(Kind::Structure, "T9", &both[1..]);
    let on_w2 = Target::OnBranch {
        branch: w,
        target: &t2,
    };
    assert!(!cid.allows(Permission::Edit, &on_w2));
    assert!(!bob.allows(Permission::Edit, &on_w2));
    // The cap: bob loses route R1, cid loses with him.
    let mut d2 = d.clone();
    d2.assignments.retain(|a| a.id != 1);
    let cid2 = d2.compile("cid", &NoModels);
    assert!(!cid2.allows(Permission::Edit, &on_w));
    // A deny of no branch applies on every branch.
    let mut d3 = d.clone();
    d3.assignments.push(Assignment {
        deny: true,
        role: None,
        ..assign(9, "user:cid", "viewer", route_scope("R1"), "max")
    });
    assert!(!d3.compile("cid", &NoModels).allows(Permission::Edit, &on_w));
    // Who gives: the maker or the route admin of the route named.
    assert!(may_give_on_branch(&bob, &w, &branch_scope("w", "R1")).is_ok());
    assert!(may_give_on_branch(&ann, &w, &branch_scope("w", "R1")).is_ok());
    assert!(may_give_on_branch(&cid, &w, &branch_scope("w", "R1")).is_err());
    assert!(may_give_on_branch(&ann, &w, &branch_scope("w", "R3")).is_err());
    assert!(branch_scope("w", "R1").check().is_ok());
    let no_route = Scope {
        route: None,
        ..branch_scope("w", "R1")
    };
    assert!(no_route.check().is_err());
}

#[test]
fn a_cycle_of_givers_gives_nothing() {
    let d = net(vec![
        assign(1, "user:bob", "designer", branch_scope("w", "R1"), "cid"),
        assign(2, "user:cid", "designer", branch_scope("w", "R1"), "bob"),
    ]);
    let r1 = vec!["R1".to_owned()];
    let w = BranchRef {
        line: "L",
        name: "w",
        maker: "max",
        routes: &r1,
    };
    let t = object(Kind::Structure, "T1", &r1);
    let on = Target::OnBranch {
        branch: w,
        target: &t,
    };
    assert!(!d.compile("bob", &NoModels).allows(Permission::Edit, &on));
    assert!(!d.compile("cid", &NoModels).allows(Permission::Edit, &on));
}

fn random_scope(r: &mut Rng) -> Scope {
    let route = ["R1", "R2", "R3"][r.below(3)];
    let mut s = route_scope(route);
    match r.below(5) {
        0 => s.route = None,
        1 => s.kind = Some(["structure", "section"][r.below(2)].into()),
        2 => s.object = Some(format!("T{}", 1 + r.below(3))),
        _ => {}
    }
    if r.below(2) == 0 && s.route.is_some() {
        s.branch = Some(["w", "v"][r.below(2)].into());
    }
    s
}

/// The network's property: over random roles, givers and assignments on
/// branches, (1) a grant on a branch never allows anything on main or on
/// another branch — removing every assignment on a branch changes no
/// decision on main nor on a branch none names; (2) what a member of a
/// branch may do there, their giver (or the maker, or an admin) may do
/// too — a delegate never holds more than who gave; (3) widening a branch
/// (a route added to its routes) changes no decision on its objects (grants
/// on a branch name their routes); (4) a deny covering the target always
/// wins.
#[test]
fn property_branch_grants_stay_on_their_branch() {
    let mut rng = Rng(0x4e74_0a3d);
    let users = ["ann", "bob", "cid", "dee", "max"];
    let roles = ["viewer", "designer", "checker", "route_admin"];
    let kinds = [Kind::Structure, Kind::Section];
    let route_sets: [&[&str]; 4] = [&["R1"], &["R2"], &["R1", "R2"], &["R3"]];
    for round in 0..400 {
        let mut list = Vec::new();
        for id in 0..(2 + rng.below(9)) as i64 {
            let deny = rng.below(8) == 0;
            let mut a = assign(
                id,
                &format!("user:{}", users[rng.below(users.len())]),
                roles[rng.below(roles.len())],
                random_scope(&mut rng),
                users[rng.below(users.len())],
            );
            if deny {
                a.deny = true;
                a.scope.branch = None;
            }
            list.push(a);
        }
        let d = net(list);
        let without_branches = RightsData {
            assignments: d
                .assignments
                .iter()
                .filter(|a| a.scope.branch.is_none())
                .cloned()
                .collect(),
            ..d.clone()
        };
        let maker = users[rng.below(users.len())];
        let covered: Vec<String> = vec!["R1".into(), "R2".into()];
        let widened: Vec<String> = vec!["R1".into(), "R2".into(), "R3".into()];
        let w = BranchRef {
            line: "L",
            name: "w",
            maker,
            routes: &covered,
        };
        let ww = BranchRef {
            routes: &widened,
            ..w
        };
        let u = BranchRef { name: "u", ..w };
        for user in users {
            let r = d.compile(user, &NoModels);
            let plain = without_branches.compile(user, &NoModels);
            // (5) who approves a route's part of w: never its maker; by a
            // review on the branch, or on the route whole when w covers it
            // (question 38); never against a deny.
            for route in &widened {
                let whole = Target::Route { line: "L", route };
                let on_w = Target::OnBranch {
                    branch: w,
                    target: &whole,
                };
                let denied = d.assignments.iter().any(|a| {
                    a.deny
                        && a.subject == Subject::User(user.into())
                        && a.scope.line.as_deref().is_none_or(|l| l == "L")
                        && a.scope.route.as_deref().is_none_or(|x| x == route)
                        && a.role.as_deref().is_none_or(|role| {
                            d.roles
                                .get(role)
                                .is_some_and(|(x, _)| x.contains(Permission::Review))
                        })
                });
                let review = r.allows(Permission::Review, &on_w)
                    || (covered.contains(route) && plain.allows(Permission::Review, &whole));
                assert_eq!(
                    may_approve(&r, &w, route).is_ok(),
                    user != maker && review && !denied,
                    "round {round}: {user} approves {route}"
                );
            }
            for kind in kinds {
                for on in route_sets {
                    let on: Vec<String> = on.iter().map(|x| (*x).to_owned()).collect();
                    for id in ["T1", "T2", "T4"] {
                        let t = object(kind, id, &on);
                        for p in [Permission::See, Permission::Edit, Permission::Review] {
                            // (1) main and a branch none names.
                            assert_eq!(
                                r.allows(p, &t),
                                plain.allows(p, &t),
                                "round {round}: {user} {p:?} {id} on main"
                            );
                            let on_u = Target::OnBranch {
                                branch: u,
                                target: &t,
                            };
                            assert_eq!(
                                r.allows(p, &on_u),
                                plain.allows(p, &on_u),
                                "round {round}: {user} {p:?} {id} on u"
                            );
                            // (2) a member's right on w is its giver's too.
                            let on_w = Target::OnBranch {
                                branch: w,
                                target: &t,
                            };
                            if r.allows(p, &on_w) && !plain.allows(p, &on_w) {
                                let givers: Vec<&Assignment> = d
                                    .assignments
                                    .iter()
                                    .filter(|a| {
                                        a.scope.branch.as_deref() == Some("w")
                                            && a.subject == Subject::User(user.into())
                                    })
                                    .collect();
                                assert!(
                                    givers
                                        .iter()
                                        .any(|a| d.compile(&a.by, &NoModels).allows(p, &on_w)),
                                    "round {round}: {user} {p:?} {id} on w beyond its givers"
                                );
                            }
                            // (3) a widening extends no grant: the objects'
                            // decisions on the branch are the same after it.
                            let on_ww = Target::OnBranch {
                                branch: ww,
                                target: &t,
                            };
                            assert_eq!(
                                r.allows(p, &on_w),
                                r.allows(p, &on_ww),
                                "round {round}: {user} {p:?} {id} changed by a widening"
                            );
                            // (4) a deny covering it wins.
                            let denied = d.assignments.iter().any(|a| {
                                a.deny
                                    && a.subject == Subject::User(user.into())
                                    && a.scope.line.as_deref().is_none_or(|l| l == "L")
                                    && a.scope
                                        .route
                                        .as_deref()
                                        .is_none_or(|x| on.contains(&x.to_owned()))
                                    && a.scope.kind.as_deref().is_none_or(|k| k == kind.as_str())
                                    && a.scope.object.as_deref().is_none_or(|o| o == id)
                                    && a.role.as_deref().is_none_or(|role| {
                                        d.roles.get(role).is_some_and(|(x, _)| x.contains(p))
                                    })
                            });
                            if denied {
                                assert!(!r.allows(p, &on_w), "round {round}: deny on w");
                                assert!(!r.allows(p, &t), "round {round}: deny on main");
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Question 38 (2026-12-25): who may review a route approves its part of
/// every branch covering it, by that right.
#[test]
fn a_route_reviewer_approves_the_routes_part_of_every_branch() {
    let part = |f: &dyn Fn(&mut Scope)| {
        let mut s = route_scope("R1");
        f(&mut s);
        s
    };
    let d = net(vec![
        assign(1, "user:bob", "designer", route_scope("R1"), "max"),
        assign(2, "user:cid", "checker", route_scope("R1"), "max"),
        assign(3, "user:ann", "route_admin", route_scope("R1"), "max"),
        // Parts of the route: not the route.
        assign(
            4,
            "user:dee",
            "checker",
            part(&|s| s.kind = Some("structure".into())),
            "max",
        ),
    ]);
    let both = vec!["R1".to_owned(), "R2".to_owned()];
    let w = BranchRef {
        line: "L",
        name: "w",
        maker: "bob",
        routes: &both,
    };
    let right = |d: &RightsData, who: &str, b: &BranchRef, route: &str| {
        may_approve(&d.compile(who, &NoModels), b, route)
    };
    assert_eq!(right(&d, "cid", &w, "R1"), Ok(ApprovalRight::Route(2)));
    assert_eq!(right(&d, "ann", &w, "R1"), Ok(ApprovalRight::Admin(3)));
    // Their route only, on a branch covering it only.
    assert!(right(&d, "cid", &w, "R2").is_err());
    assert!(right(&d, "cid", &w, "").is_err(), "the model's own history");
    let elsewhere = BranchRef {
        routes: &both[1..],
        ..w
    };
    assert!(right(&d, "cid", &elsewhere, "R1").is_err());
    assert!(right(&d, "dee", &w, "R1").is_err(), "a part of the route");
    // It gives nothing else on the branch.
    let cid = d.compile("cid", &NoModels);
    let t = object(Kind::Structure, "T1", &both[..1]);
    for p in [Permission::Edit, Permission::Review] {
        assert!(!cid.allows(p, &Target::Branch(w)));
        assert!(!cid.allows(
            p,
            &Target::OnBranch {
                branch: w,
                target: &t
            }
        ));
    }
    // Never on a branch they made.
    let own = BranchRef { maker: "cid", ..w };
    assert!(right(&d, "cid", &own, "R1").is_err());
    // A right on the branch comes first (its number is the audit's).
    let mut d2 = d.clone();
    d2.assignments.push(assign(
        5,
        "user:cid",
        "checker",
        branch_scope("w", "R1"),
        "ann",
    ));
    assert_eq!(right(&d2, "cid", &w, "R1"), Ok(ApprovalRight::Branch(5)));
    // Taken away, or denied: on the route or everywhere.
    d2.assignments.retain(|a| a.id == 1);
    assert!(right(&d2, "cid", &w, "R1").is_err());
    for scope in [route_scope("R1"), Scope::network()] {
        let mut d3 = d.clone();
        d3.assignments.push(Assignment {
            deny: true,
            ..assign(9, "user:cid", "checker", scope, "max")
        });
        assert!(right(&d3, "cid", &w, "R1").is_err());
    }
}

#[test]
fn approvals_needed_are_the_guarded_routes_changed() {
    let mut d = net(vec![]);
    d.routes.insert(
        "R1".into(),
        RouteSettings {
            line: "L".into(),
            protected: true,
            ..RouteSettings::default()
        },
    );
    d.routes.insert(
        "R2".into(),
        RouteSettings {
            line: "L".into(),
            ..RouteSettings::default()
        },
    );
    let changed: BTreeSet<String> = ["R1".to_owned(), "R2".to_owned()].into();
    assert_eq!(
        approvals_needed(&d, "L", &changed),
        ["R1".to_owned()].into()
    );
    // Widening: the grants on w not naming R2 are asked about.
    d.assignments = vec![
        assign(1, "user:cid", "designer", branch_scope("w", "R1"), "bob"),
        assign(2, "user:dee", "designer", branch_scope("w", "R1"), "bob"),
        assign(3, "user:dee", "designer", branch_scope("w", "R2"), "bob"),
    ];
    let asked: Vec<i64> = d
        .branch_grants_without("L", "w", "R2")
        .iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(asked, vec![1]);
}
