// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Routes page of Versions on a network (2026-12-24): a branch over
//! routes submitted for review, approved, rejected and merged by the
//! network's server, on a throwaway PostgreSQL cluster with the synthetic
//! country; no frame waits for an answer; what the server would refuse and
//! what an older server does not know greyed out. With OHL_SHOTS its
//! pictures for the user guide.

use egui_kittest::kittest::NodeT;
use ohl_server::client::{Incoming, Joined, NetJoin, join_network};
use ohl_server::network::NetOptions;
use ohl_server::on_branch::{BranchAsk, BranchReply, BranchStanding};
use ohl_server::server::{Options, Server};
use ohl_server::{ClientMsg, Op, ServerMsg};
use ohl_session::Session;
use ohl_session::rights::{RightsCommand as R, Scope, Subject};
use ohl_session::versions::MAIN;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_store_pg::Network;
use std::time::{Duration, Instant};

use super::*;
use crate::versions::Page;

const WAIT: Duration = Duration::from_secs(120);

fn join(server: &Server, who: &str, how: &NetJoin) -> Joined {
    let started = Instant::now();
    loop {
        match join_network(&server.invitation_for(who), who, how, &mut |_| {}) {
            Ok(j) => return j,
            Err(e) if e.contains("connected already") && started.elapsed() < WAIT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => panic!("{who}: {e}"),
        }
    }
}

/// `msg` of a plain client, answered.
fn answered(j: &mut Joined, id: u64, msg: ClientMsg) -> Result<Option<BranchReply>, String> {
    j.link.send(msg).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < WAIT, "no answer");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Response { id: i, result })) if i == id => {
                return result.map(|_| None);
            }
            Some(Incoming::Msg(ServerMsg::OnBranch { id: i, result })) if i == id => {
                return result.map(Some);
            }
            Some(Incoming::Closed(why)) => panic!("closed: {why}"),
            _ => {}
        }
    }
}

fn act(j: &mut Joined, line: &str, op: Op) {
    let id = j.link.next_id();
    answered(
        j,
        id,
        ClientMsg::RequestOn {
            id,
            model: "CH".into(),
            op,
            line: line.into(),
        },
    )
    .unwrap();
}

fn on_branch(j: &mut Joined, ask: BranchAsk) -> Result<Option<BranchReply>, String> {
    let id = j.link.next_id();
    answered(
        j,
        id,
        ClientMsg::OnBranch {
            id,
            model: "CH".into(),
            ask,
        },
    )
}

fn standing(j: &mut Joined, branch: &str) -> BranchStanding {
    match on_branch(
        j,
        BranchAsk::Standing {
            branch: branch.into(),
        },
    ) {
        Ok(Some(BranchReply::Standing(s))) => *s,
        other => panic!("{other:?}"),
    }
}

/// A branch over `route` with structure `id` moved to `to` and committed.
fn branch(j: &mut Joined, name: &str, route: &str, id: &str, to: [f64; 3], what: &str) {
    act(
        j,
        MAIN,
        Op::CreateRouteBranch {
            name: name.into(),
            routes: vec![route.into()],
            from: MAIN.into(),
            description: what.into(),
        },
    );
    moved(j, name, id, to);
}

fn moved(j: &mut Joined, line: &str, id: &str, to: [f64; 3]) {
    act(
        j,
        line,
        Op::Do {
            command: ohl_session::Command::MoveStructure {
                id: id.into(),
                position: to,
            },
        },
    );
    act(
        j,
        line,
        Op::Commit {
            message: format!("{id} moved"),
        },
    );
}

/// Steps `h` until `done`; the longest frame, ms.
fn until(
    h: &mut Harness<'static, App>,
    what: &str,
    mut done: impl FnMut(&mut Harness<'static, App>) -> bool,
) -> f64 {
    let started = Instant::now();
    let mut longest = 0.0f64;
    loop {
        let t = Instant::now();
        h.step();
        longest = longest.max(t.elapsed().as_secs_f64() * 1e3);
        if done(h) {
            return longest;
        }
        assert!(
            started.elapsed() < WAIT,
            "waited for: {what}; shown: {:?}",
            h.query_all_by(|n| n.label().is_some())
                .filter_map(|n| n.accesskit_node().label())
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn shows(h: &Harness<'static, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// (The last of that name: the pages above the page's own buttons have the
/// same names.)
fn enabled(h: &Harness<'static, App>, label: &str) -> bool {
    h.query_all_by_label(label)
        .last()
        .is_some_and(|n| !n.accesskit_node().is_disabled())
}

fn acting(h: &mut Harness<'static, App>) -> bool {
    let r = h.state_mut().ready().unwrap();
    crate::network_branches::of(&r.model)
        .unwrap()
        .acting()
        .is_some()
}

/// `label` clicked: the act is asked for and the frame does not wait for
/// its answer; then how it ended.
fn done(h: &mut Harness<'static, App>, label: &str, said: &str) {
    h.query_all_by_label(label).last().unwrap().click();
    let mut asked = false;
    let longest = until(h, said, |h| {
        let now = acting(h);
        asked |= now;
        // (Not what was said of the act before.)
        asked && !now && shows(h, said)
    });
    eprintln!("{label}: longest frame while the server answers {longest:.0} ms");
}

fn picture(h: &mut Harness<'static, App>, name: &str) {
    let Ok(shots) = ohl_core::env::var("OHL_SHOTS") else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    let ppp = image.width() as f32 / 1500.0;
    let image = match super::tool_shots::window_rect(h, crate::versions::TITLE) {
        Some(rect) => super::tool_shots::crop(&image, rect, ppp),
        None => image,
    };
    image.save(format!("{shots}/{name}.png")).unwrap();
}

#[test]
fn a_branch_submitted_approved_and_merged_on_a_network() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-onbranch") else {
        return;
    };
    cluster.create_db("net");
    let url = cluster.url("net");
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 300,
        ..Default::default()
    })
    .unwrap();
    let file = cluster.scratch().join("country.ohl");
    ohl_synth::project::write_project(&country, &file, "admin").unwrap();
    let route = {
        use ohl_store_pg::import::{ImportOptions, import};
        let net = Network::connect_writer(&url).unwrap();
        import(&net, &file, &ImportOptions::new("CH", "admin")).unwrap();
        net.rights_command(
            "admin",
            &R::Bootstrap {
                user: "admin".into(),
            },
        )
        .unwrap();
        let s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
        s.line().routes[0].id.clone()
    };
    let command = |c: R| {
        Network::connect(&url)
            .unwrap()
            .rights_command("admin", &c)
            .unwrap()
    };
    let assign = |who: &str, role: &str, branch: Option<&str>| {
        command(R::Assign {
            subject: Subject::User(who.into()),
            role: Some(role.into()),
            deny: false,
            scope: Scope {
                line: Some("CH".into()),
                route: Some(route.clone()),
                branch: branch.map(str::to_owned),
                ..Scope::default()
            },
            note: String::new(),
        })
    };
    for (who, role) in [
        ("tester", "designer"),
        ("planner", "designer"),
        ("checker", "viewer"),
    ] {
        command(R::AddUser {
            name: who.into(),
            display: None,
        });
        assign(who, role, None);
    }
    command(R::SetRoute {
        route: route.clone(),
        owner_group: None,
        built: None,
        protected: Some(true),
    });
    cluster.wait_for_locks_gone("net");
    let server = Server::start_network(
        Options {
            bind: "127.0.0.1:0".parse().unwrap(),
            code: Some("abcd2345".into()),
            newcomers: None,
            ..Options::default()
        },
        NetOptions {
            database: url.clone(),
            idle_solve: false,
            ..NetOptions::default()
        },
    )
    .unwrap();
    let spec = WorkingSetSpec {
        name: String::new(),
        model: "CH".into(),
        picks: vec![Pick::Route {
            route: route.clone(),
        }],
    };
    let replica = cluster.scratch().join("replica.ohl");
    let how = NetJoin {
        working_set: Some(spec.clone()),
        file: Some(replica.clone()),
        ..NetJoin::default()
    };
    let load = |file: PathBuf| {
        model::load(
            Sources {
                file,
                point_budget: 1000,
                corridor: 60.0,
                user: Some("tester".into()),
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap()
    };
    // Two branches over the route: the tester's, and one of the planner's
    // submitted to the tester (a checker of it).
    let mut mine = join(&server, "tester", &how);
    let places: Vec<(String, [f64; 3])> = load(replica.clone())
        .line
        .structures
        .iter()
        .take(2)
        .map(|s| (s.id.clone(), s.position))
        .collect();
    let to = |k: usize, dx: f64| {
        let (id, p) = &places[k];
        (id.clone(), [p[0] + dx, p[1], p[2]])
    };
    let (t1, at1) = to(0, 1.5);
    let (t2, at2) = to(1, 2.0);
    branch(
        &mut mine,
        "new road",
        &route,
        &t1,
        at1,
        "moved for the new road",
    );
    drop(mine);
    let mut planner = join(&server, "planner", &NetJoin::default());
    branch(
        &mut planner,
        "by-pass",
        &route,
        &t2,
        at2,
        "room for the by-pass",
    );
    let seen = standing(&mut planner, "by-pass").seen;
    on_branch(
        &mut planner,
        BranchAsk::Submit {
            route: None,
            branch: "by-pass".into(),
            seen,
            reviewers: vec!["tester".into()],
            note: String::new(),
        },
    )
    .unwrap();
    assign("tester", "checker", Some("by-pass"));
    assign("checker", "checker", Some("new road"));

    let joined = join(&server, "tester", &how);
    let mut m = load(replica);
    let mut remote = crate::remote::Remote::new(joined, server.invitation_for("tester"), false);
    remote.network = Some(Box::new(crate::network_window::NetState::new(spec)));
    m.attach(remote);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run_steps(2);

    // The branches, told by the server; the histories are OHL-Server's.
    let page = |h: &mut Harness<'static, App>,
                show: &dyn Fn(&mut crate::versions_routes::RoutesPage)| {
        let r = h.state_mut().ready().unwrap();
        r.versions.show_page(Page::Routes);
        show(&mut r.versions.routes);
    };
    page(&mut h, &|p| p.show_route("none"));
    until(&mut h, "the branches", |h| {
        shows(h, "Branches over routes (2)")
    });
    assert!(!enabled(&h, "Route histories"));

    // Submitted for review.
    page(&mut h, &|p| p.show_rights("new road"));
    until(&mut h, "where it stands", |h| {
        enabled(h, "Submit for review")
    });
    assert!(!enabled(&h, "Approve"), "its maker does not approve it");
    done(&mut h, "Submit for review", "Done: ");
    until(&mut h, "its review", |h| shows(h, "Submitted: review #"));
    // The merge shows what it changes, and waits for the approval.
    page(&mut h, &|p| p.show_branch("new road", false));
    until(&mut h, "its merge", |h| enabled(h, "Merge all at once…"));
    h.get_by_label("Merge all at once…").click();
    until(&mut h, "what the merge changes", |h| {
        shows(h, "waiting for an approval")
    });
    assert!(h.query_all_by_label("Merge").count() > 1 && !enabled(&h, "Merge"));
    let mut checker = join(&server, "checker", &NetJoin::default());
    let seen = standing(&mut checker, "new road").seen;
    on_branch(
        &mut checker,
        BranchAsk::Decide {
            over: Vec::new(),
            branch: "new road".into(),
            seen,
            route: route.clone(),
            approve: true,
            comment: "clearances fine".into(),
        },
    )
    .unwrap();
    page(&mut h, &|p| p.show_branch("new road", false));
    h.run_steps(1);
    h.get_by_label("Ask again").click();
    until(&mut h, "asked again", |h| enabled(h, "Merge all at once…"));
    h.get_by_label("Merge all at once…").click();
    // (Beside the page named Merge.)
    until(&mut h, "what the merge changes", |h| {
        h.query_all_by_label("Merge").count() > 1 && enabled(h, "Merge")
    });
    assert!(shows(&h, &t1), "the structure moved is told");
    picture(&mut h, "versions-network-merge");
    done(&mut h, "Merge", "Done: ");
    until(&mut h, "main's change", |h| {
        let r = h.state_mut().ready().unwrap();
        (r.model.line.structure(&t1).unwrap().position[0] - at1[0]).abs() < 1e-9
    });

    // Approved: greyed out until what it changes was read, as it is now.
    page(&mut h, &|p| p.show_rights("by-pass"));
    until(&mut h, "where it stands", |h| {
        shows(h, "Read what the branch changes to approve")
    });
    assert!(!enabled(&h, "Approve") && !enabled(&h, "Reject"));
    page(&mut h, &|p| p.show_changes("by-pass"));
    until(&mut h, "what it changes", |h| {
        shows(h, "Every object (") && enabled(h, &t2)
    });
    page(&mut h, &|p| p.show_rights("by-pass"));
    until(&mut h, "its approval", |h| enabled(h, "Approve"));
    picture(&mut h, "versions-network-rights");
    done(&mut h, "Approve", "Done: ");
    assert_eq!(
        standing(&mut planner, "by-pass").members.routes[0]
            .approval
            .approved,
        ["tester"]
    );
    // Changed by its maker while the page still shows it as it was: the
    // server refuses, says why, and the page is to be read again.
    // (Every answer in first: the page is not told of the change.)
    until(&mut h, "where it stands", |h| {
        let r = h.state_mut().ready().unwrap();
        let n = crate::network_branches::of(&r.model).unwrap();
        let told = !n.busy() && !n.list_wanted() && n.seen("by-pass").is_some();
        told && enabled(h, "Reject")
    });
    moved(&mut planner, "by-pass", &t2, to(1, 2.5).1);
    done(&mut h, "Reject", "it changed since you looked at it");
    until(&mut h, "to be read again", |h| {
        shows(h, "The branch changed since you read what it changes") && !enabled(h, "Approve")
    });
    let r = standing(&mut planner, "by-pass").members.routes[0].clone();
    assert!(
        r.approval.approved.is_empty() && r.approval.rejected.is_empty(),
        "never carried over: {r:?}"
    );

    // Read again and rejected: the review stays open, the merge is greyed
    // out with why; submitted again alone by who works on it only.
    page(&mut h, &|p| p.show_changes("by-pass"));
    until(&mut h, "what it changes now", |h| {
        shows(h, "Every object (") && !shows(h, "is asked for again") && enabled(h, &t2)
    });
    page(&mut h, &|p| p.show_rights("by-pass"));
    until(&mut h, "to decide again", |h| enabled(h, "Reject"));
    assert!(enabled(&h, "Reject the whole review"));
    done(&mut h, "Reject", "Done: ");
    until(&mut h, "the reject", |h| shows(h, "rejected by tester"));
    assert!(shows(&h, "Submitted: review #"));
    assert_eq!(h.query_all_by_label("Submit again").count(), 0);
    page(&mut h, &|p| p.show_branch("by-pass", false));
    until(&mut h, "its page", |h| shows(h, "Merge all at once…"));
    assert!(!enabled(&h, "Merge all at once…"));
    let s = standing(&mut planner, "by-pass");
    assert!(s.review.is_some() && s.submits_again(&route));
    page(&mut h, &|p| p.show_rights("by-pass"));
    until(&mut h, "its approval", |h| enabled(h, "Approve"));
    done(&mut h, "Approve", "Done: ");
    until(&mut h, "approved again", |h| shows(h, "approved by tester"));

    // An older server: the branches listed, what it does not know greyed
    // out with the reason, nothing asked.
    {
        let r = h.state_mut().ready().unwrap();
        let n = r.model.remote.as_mut().unwrap().network.as_mut().unwrap();
        n.info.as_mut().unwrap().admin = ohl_server::on_branch::ON_BRANCH_FROM - 1;
    }
    page(&mut h, &|p| p.show_branch("by-pass", false));
    h.run_steps(3);
    assert!(shows(&h, "This server is of an older program"));
    for label in [
        "Merge all at once…",
        "Members and rights…",
        "What this branch changes…",
    ] {
        assert!(!enabled(&h, label), "{label}");
    }
    h.get_by_label("Merge all at once…");
    drop((planner, checker));
    drop(h);
    server.stop();
}
