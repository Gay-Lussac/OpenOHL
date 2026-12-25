// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Routes page of Revisions, tags and reviews (O17, R2's question 25):
//! route tags, snapshots and branches over routes made, merged and brought
//! in through the project operations the page sends, as the command line
//! does them; the page drawn with what they made.

use super::*;
use crate::merge_conflicts::Source;
use crate::versions::Page;
use ohl_server::Op;
use ohl_session::route_branches::BranchState;
use ohl_session::versions::{Choices, MAIN};

fn op(r: &mut crate::app::Ready, what: &str, op: Op) {
    r.project_op(what, op);
    assert!(!r.status.as_ref().unwrap().1, "{what}: {:?}", r.status);
}

fn commit(r: &mut crate::app::Ready, message: &str) {
    op(
        r,
        "committed",
        Op::Commit {
            message: message.into(),
        },
    );
}

fn move_by(r: &mut crate::app::Ready, id: &str, dx: f64) {
    let p = r.model.line.structure(id).unwrap().position;
    assert!(
        r.perform(crate::edit::Action::Command {
            what: id.into(),
            command: ohl_session::Command::MoveStructure {
                id: id.into(),
                position: [p[0] + dx, p[1], p[2]],
            },
        }),
        "{:?}",
        r.status
    );
}

fn harness(name: &str) -> Harness<'static, App> {
    let model = synthetic_project(name);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// The example line's routes worked on: committed, route main tagged, a
/// snapshot, branch *works on branch* over route `branch` with T6 moved
/// on it and committed, branch *alternative* over the same route with T6
/// moved too (an overlap); main worked on again.
pub(super) fn route_work(r: &mut crate::app::Ready) {
    commit(r, "as imported");
    op(
        r,
        "route tag",
        Op::TagRoute {
            route: "main".into(),
            name: "issued for construction".into(),
            at: None,
            note: "rev A".into(),
        },
    );
    op(
        r,
        "snapshot",
        Op::TakeSnapshot {
            name: "before the works".into(),
            note: String::new(),
        },
    );
    for (name, dx) in [("works on branch", 1.5), ("alternative", -2.0)] {
        op(
            r,
            "branch",
            Op::CreateRouteBranch {
                name: name.into(),
                routes: vec!["branch".into()],
                from: MAIN.into(),
                description: "T6 moved for the new road".into(),
            },
        );
        r.switch_line(name);
        move_by(r, "T6", dx);
        commit(r, "T6 moved for the new road");
        r.switch_line(MAIN);
    }
}

#[test]
fn branches_over_routes_through_the_routes_page() {
    let mut h = harness("routes-page");
    let r = h.state_mut().ready().unwrap();
    route_work(r);
    let t6 = r.model.line.structure("T6").unwrap().position;
    {
        let s = r.model.session().unwrap();
        let tags: Vec<String> = s
            .route_refs()
            .unwrap()
            .into_iter()
            .filter(|x| x.kind == "tag")
            .map(|x| format!("{}:{}", x.route, x.name))
            .collect();
        assert!(
            tags.contains(&"main:issued for construction".to_owned()),
            "{tags:?}"
        );
        assert_eq!(s.snapshots().unwrap().len(), 1);
        let work = s.route_branch_work("works on branch").unwrap();
        assert_eq!(work.changed_routes(), ["branch".to_owned()].into());
        assert!(
            !s.route_branch_overlaps("works on branch")
                .unwrap()
                .is_empty()
        );
    }
    // The page drawn: the histories, then the branch with its merge.
    r.versions.show_page(Page::Routes);
    r.versions.routes.show_route("main");
    h.run_steps(8);
    h.get_by_label("issued for construction");
    h.get_by_label("Snapshots (1)");
    // What the branch changes (R3): its page from the session, drawn.
    let r = h.state_mut().ready().unwrap();
    let page = r
        .model
        .session()
        .unwrap()
        .branch_page("works on branch")
        .unwrap();
    assert!(
        page.objects.iter().any(|o| o.id == "T6"),
        "{:?}",
        page.objects
    );
    r.versions.routes.show_changes("works on branch");
    h.run_steps(8);
    h.get_by_label("Compare the checks").click();
    h.run_steps(8);
    h.get_by_label("Engineering impact");
    let r = h.state_mut().ready().unwrap();
    r.versions.routes.show_branch("works on branch", true);
    h.run_steps(8);
    h.get_by_label("Merge all at once…");
    // The merge previewed is the session's: no conflict, T6 changed.
    let r = h.state_mut().ready().unwrap();
    let plan = crate::merge_conflicts::work_out(
        &Source::RouteMerge {
            branch: "works on branch".into(),
            routes: None,
        },
        r.model.session().unwrap(),
        &Choices::new(),
    )
    .unwrap();
    assert!(plan.ready().is_ok(), "{:?}", plan.ready());
    assert!(
        plan.changes
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .any(|x| x.contains("T6")),
        "{:?}",
        plan.changes
    );
    // Merged as the page's Merge sends it.
    let (what, merge) = Source::RouteMerge {
        branch: "works on branch".into(),
        routes: None,
    }
    .op(MAIN, &Choices::new(), None);
    op(r, &what, merge);
    assert_eq!(
        r.model.line.structure("T6").unwrap().position[0],
        t6[0] + 1.5
    );
    let s = r.model.session().unwrap();
    assert_eq!(
        s.route_branch("works on branch").unwrap().state,
        BranchState::Merged
    );
    assert!(s.status().unwrap().changes.is_empty());
    // The other branch brings the merge in (worked on), then is kept as a
    // stage and closed with a tag.
    r.switch_line("alternative");
    let (what, bring) = Source::RouteBringIn {
        branch: "alternative".into(),
    }
    .op("alternative", &Choices::new(), None);
    // T6 moved on both: a conflict to settle (keep the alternative's).
    let plan = crate::merge_conflicts::work_out(
        &Source::RouteBringIn {
            branch: "alternative".into(),
        },
        r.model.session().unwrap(),
        &Choices::new(),
    )
    .unwrap();
    assert!(plan.open >= 1, "{:?}", plan.objects);
    let Op::BringInRouteBranch { name, .. } = bring else {
        panic!("{bring:?}")
    };
    let choices: Choices = plan
        .objects
        .iter()
        .map(|o| (o.key.clone(), ohl_session::versions::Side::Ours))
        .collect();
    op(r, &what, Op::BringInRouteBranch { name, choices });
    assert_eq!(
        r.model.line.structure("T6").unwrap().position[0],
        t6[0] - 2.0
    );
    op(
        r,
        "stage",
        Op::SetRouteBranchState {
            name: "alternative".into(),
            state: BranchState::Stage,
        },
    );
    op(
        r,
        "closed",
        Op::CloseStage {
            name: "alternative".into(),
            tag: "by-pass built".into(),
        },
    );
    let s = r.model.session().unwrap();
    assert_eq!(
        s.route_branch("alternative").unwrap().state,
        BranchState::Dropped
    );
    assert!(s.refs().unwrap().iter().any(|x| x.name == "by-pass built"));
}

/// Merging is refused from another line than main by the session's
/// plan; the operation itself is carried out on the main line.
#[test]
fn a_route_merge_goes_into_the_mains_from_any_line() {
    let mut h = harness("routes-merge-elsewhere");
    let r = h.state_mut().ready().unwrap();
    route_work(r);
    r.switch_line("alternative");
    op(
        r,
        "merged",
        Op::MergeRouteBranch {
            name: "works on branch".into(),
            routes: None,
            message: None,
            choices: Choices::new(),
        },
    );
    let s = r.model.session().unwrap();
    assert_eq!(s.current_line(), "alternative");
    assert_eq!(
        s.route_branch("works on branch").unwrap().state,
        BranchState::Merged
    );
}

/// R4 on the page's work: two more users, a grant on *works on branch*
/// for one, main protected, the branch submitted for review naming the
/// other, who approves its route.
pub(super) fn route_rights(r: &mut crate::app::Ready) {
    route_work(r);
    for name in ["contractor", "checker"] {
        op(
            r,
            "user",
            Op::SetUser {
                name: name.into(),
                role: ohl_session::Role::Designer,
            },
        );
    }
    op(
        r,
        "grant",
        Op::Grant {
            grant: ohl_session::collab::Grant {
                subject: "contractor".into(),
                kinds: vec!["structure".into()],
                branch: Some("works on branch".into()),
                ..Default::default()
            },
        },
    );
    op(
        r,
        "protected",
        Op::ProtectBranch {
            name: MAIN.into(),
            protected: true,
        },
    );
    op(
        r,
        "submitted",
        Op::SubmitRouteBranch {
            route: None,
            name: "works on branch".into(),
            reviewers: vec!["checker".into()],
            note: String::new(),
        },
    );
    let s = &mut r.model.editing.as_mut().unwrap().session;
    s.decide_route_approval(
        "checker",
        "works on branch",
        None,
        true,
        "clearances fine",
        None,
    )
    .unwrap();
}

#[test]
fn members_and_approvals_through_the_routes_page() {
    let mut h = harness("routes-rights");
    let r = h.state_mut().ready().unwrap();
    route_rights(r);
    {
        let s = r.model.session().unwrap();
        let g = s.branch_grants(Some("works on branch")).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].grant.routes, vec!["branch".to_owned()]);
        let a = s.route_approvals("works on branch").unwrap();
        assert!(
            a.iter().all(|x| x.needed && x.approved == ["checker"]),
            "{a:?}"
        );
    }
    r.versions.show_page(Page::Routes);
    r.versions.routes.show_rights("works on branch");
    h.run_steps(8);
    h.get_by_label("Members (1)");
    h.get_by_label("approved");
    // Taken back through the page's operation.
    let r = h.state_mut().ready().unwrap();
    op(
        r,
        "taken back",
        Op::RevokeOnBranch {
            name: "works on branch".into(),
            id: 1,
        },
    );
    let s = r.model.session().unwrap();
    assert!(s.branch_grants(Some("works on branch")).unwrap().is_empty());
    let acts: Vec<String> = s
        .route_branch_audit(Some("works on branch"))
        .unwrap()
        .into_iter()
        .map(|a| a.act)
        .collect();
    assert_eq!(
        acts,
        ["made", "granted", "submitted", "approved", "revoked"],
        "{acts:?}"
    );
}

/// A reject of one route on the page (2026-12-25): the review stays open,
/// the merge is greyed out, the part submitted again; then the whole review
/// rejected, and the branch submitted anew.
#[test]
fn a_reject_on_the_routes_page_holds_its_route() {
    let mut h = harness("routes-reject");
    let r = h.state_mut().ready().unwrap();
    route_rights(r);
    let me = r.model.user_name();
    let name = "works on branch";
    {
        let s = &mut r.model.editing.as_mut().unwrap().session;
        s.decide_route_approval("checker", name, Some("branch"), false, "too far", None)
            .unwrap();
    }
    r.versions.show_page(Page::Routes);
    r.versions.routes.show_rights(name);
    h.run_steps(8);
    h.get_by_label("rejected");
    h.get_by_label("rejected by checker");
    // (Its maker, not a reviewer: neither approves nor rejects.)
    for label in ["Approve", "Reject", "Reject the whole review"] {
        let n = h.query_all_by_label(label).last().unwrap();
        assert!(n.accesskit_node().is_disabled(), "{label}");
    }
    h.get_by_label("Submit again").click();
    h.run_steps(8);
    h.get_by_label_contains(&format!("submitted again by {me}"));
    assert_eq!(h.query_all_by_label("Submit again").count(), 0);
    let r = h.state_mut().ready().unwrap();
    r.versions.routes.show_branch(name, false);
    h.run_steps(4);
    let merge = h.get_by_label("Merge all at once…");
    assert!(merge.accesskit_node().is_disabled());
    // The whole review.
    let r = h.state_mut().ready().unwrap();
    {
        let s = &mut r.model.editing.as_mut().unwrap().session;
        s.decide_route_approval("checker", name, None, false, "another way", None)
            .unwrap();
    }
    r.versions.show_page(Page::Routes);
    r.versions.routes.show_rights(name);
    h.run_steps(2);
    // (Decided beside the window: read again.)
    h.get_by_label("Refresh").click();
    h.run_steps(8);
    h.get_by_label("Submit for review");
}
