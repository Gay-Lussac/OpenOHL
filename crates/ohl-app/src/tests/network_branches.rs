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

pub(super) fn join(server: &Server, who: &str, how: &NetJoin) -> Joined {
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

pub(super) fn act(j: &mut Joined, line: &str, op: Op) {
    ask_op(j, line, op).unwrap();
}

fn ask_op(j: &mut Joined, line: &str, op: Op) -> Result<Option<BranchReply>, String> {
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
pub(super) fn until(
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
    let n = crate::network_branches::of(&r.model).unwrap();
    n.acting().is_some() || n.deleting().is_some()
}

/// `label` clicked once it stays where it is. (A window that grows past the
/// bottom of the screen is moved up a frame later: a click sent in that frame
/// goes to where the button was.)
fn press(h: &mut Harness<'static, App>, label: &str) {
    let place = |h: &Harness<'static, App>| {
        let shown = h.query_all_by_label(label).last();
        shown.map(|n| n.rect())
    };
    let (mut last, mut same) = (None, 0);
    until(h, &format!("{label} at rest"), |h| {
        let now = place(h);
        same = if now.is_some() && now == last {
            same + 1
        } else {
            0
        };
        last = now;
        same >= 3
    });
    h.query_all_by_label(label).last().unwrap().click();
}

/// `label` clicked: the act is asked for and the frame does not wait for
/// its answer; then how it ended.
fn done(h: &mut Harness<'static, App>, label: &str, said: &str) {
    press(h, label);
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

/// A network of the synthetic country of `pylons` as model `CH`, `admin`
/// its admin: its connection string and the model's first route.
pub(super) fn network_of(
    cluster: &ohl_store_pg::testing::Cluster,
    pylons: usize,
) -> (String, String) {
    use ohl_store_pg::import::{ImportOptions, import};
    cluster.create_db("net");
    let url = cluster.url("net");
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        ..Default::default()
    })
    .unwrap();
    let file = cluster.scratch().join("country.ohl");
    ohl_synth::project::write_project(&country, &file, "admin").unwrap();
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
    let route = s.line().routes[0].id.clone();
    (url, route)
}

pub(super) fn serve(url: &str) -> Server {
    Server::start_network(
        Options {
            bind: "127.0.0.1:0".parse().unwrap(),
            code: Some("abcd2345".into()),
            newcomers: None,
            ..Options::default()
        },
        NetOptions {
            database: url.to_owned(),
            idle_solve: false,
            ..NetOptions::default()
        },
    )
    .unwrap()
}

pub(super) fn load(file: PathBuf) -> model::Model {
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
}

/// OHL-Design joined to a network with working set `spec`.
pub(super) fn app_on(
    joined: Joined,
    invitation: ohl_server::Invitation,
    spec: WorkingSetSpec,
    replica: PathBuf,
) -> Harness<'static, App> {
    let mut m = load(replica);
    let mut remote = crate::remote::Remote::new(joined, invitation, false);
    remote.network = Some(Box::new(crate::network_window::NetState::new(spec)));
    m.attach(remote);
    let mut h: Harness<'static, App> = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run_steps(2);
    h
}

/// The Routes page, as `show` turns it.
fn page(h: &mut Harness<'static, App>, show: &dyn Fn(&mut crate::versions_routes::RoutesPage)) {
    let r = h.state_mut().ready().unwrap();
    r.versions.show_page(Page::Routes);
    show(&mut r.versions.routes);
}

#[test]
fn a_branch_submitted_approved_and_merged_on_a_network() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-onbranch") else {
        return;
    };
    let (url, route) = network_of(&cluster, 300);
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
    let server = serve(&url);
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
    let mut h = app_on(joined, server.invitation_for("tester"), spec, replica);
    // The branches, told by the server; the histories are OHL-Server's.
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
    press(&mut h, "Merge all at once…");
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
    press(&mut h, "Ask again");
    until(&mut h, "asked again", |h| enabled(h, "Merge all at once…"));
    press(&mut h, "Merge all at once…");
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

/// A designer's first work on a network, all of it in OHL-Design's
/// windows (2026-12-25): the working set exported, worked on as a project
/// file, the file itself brought back as a branch over its routes, shown
/// on the Routes page, submitted, approved by a checker and merged. What
/// cannot come back is said: uncommitted changes, a file of no network, a
/// project line brought back already.
#[test]
fn a_file_worked_on_comes_back_as_a_branch_and_is_merged() {
    use crate::network_offline::{OfflineWindow, Step};
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-firstwork") else {
        return;
    };
    let (url, route) = network_of(&cluster, 60);
    for (who, role) in [("tester", "designer"), ("checker", "checker")] {
        let net = Network::connect(&url).unwrap();
        for c in [
            R::AddUser {
                name: who.into(),
                display: None,
            },
            R::Assign {
                subject: Subject::User(who.into()),
                role: Some(role.into()),
                deny: false,
                scope: Scope::line("CH"),
                note: String::new(),
            },
        ] {
            net.rights_command("admin", &c).unwrap();
        }
    }
    Network::connect(&url)
        .unwrap()
        .rights_command(
            "admin",
            &R::SetRoute {
                route: route.clone(),
                owner_group: None,
                built: None,
                protected: Some(true),
            },
        )
        .unwrap();
    cluster.wait_for_locks_gone("net");
    let server = serve(&url);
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
    let joined = join(&server, "tester", &how);
    let mut h = app_on(joined, server.invitation_for("tester"), spec, replica);
    fn window<'a>(h: &'a mut Harness<'static, App>) -> &'a mut OfflineWindow {
        let r = h.state_mut().ready().unwrap();
        r.network_offline.as_mut().expect("the window")
    }

    // Exported, then worked on as any project file.
    crate::network_offline::open(h.state_mut().ready().unwrap(), Step::Export);
    let file = cluster.scratch().join("work.ohl");
    window(&mut h).export_file = file.display().to_string();
    h.run_steps(2);
    press(&mut h, "Export");
    until(&mut h, "the export", |h| {
        let w = window(h);
        assert_eq!(w.error, None);
        !w.exported.is_empty()
    });
    let (id, p) = {
        let r = h.state_mut().ready().unwrap();
        let s = &r.model.line.structures[0];
        (s.id.clone(), s.position)
    };
    let mut s = Session::open(&file).unwrap();
    let to = [p[0] + 1.5, p[1], p[2]];
    s.apply(
        "tester",
        ohl_session::Command::MoveStructure {
            id: id.clone(),
            position: to,
        },
    )
    .unwrap();
    drop(s);

    // Not committed yet, and a project of no network: said, nothing sent.
    let back = |h: &mut Harness<'static, App>, from: &Path| {
        crate::network_offline::open(h.state_mut().ready().unwrap(), Step::BringBack);
        window(h).bundle_in = from.display().to_string();
        h.run_steps(2);
        press(h, "Bring back");
        let mut said = None;
        until(h, "what became of the file", |h| {
            let w = window(h);
            said = match (&w.error, &w.branches) {
                (Some(e), _) => Some(Err(e.clone())),
                (None, Some(b)) => Some(b.clone()),
                (None, None) => None,
            };
            said.is_some()
        });
        said.unwrap()
    };
    let e = back(&mut h, &file).unwrap_err();
    assert!(e.contains("uncommitted changes on"), "{e}");
    let e = back(&mut h, &cluster.scratch().join("country.ohl")).unwrap_err();
    assert!(e.contains("not exported from a network"), "{e}");

    // Committed: one new branch over the route, main as it was.
    let mut s = Session::open(&file).unwrap();
    s.commit("tester", "moved for the new road").unwrap();
    drop(s);
    let b = back(&mut h, &file).unwrap();
    assert_eq!(b.routes, std::slice::from_ref(&route));
    let made: Vec<_> = b.lines.iter().filter_map(|l| l.branch.clone()).collect();
    let [name] = made.as_slice() else {
        panic!("{b:?}")
    };
    assert!(shows(&h, &format!("branch {name}, 1 revision(s)")));
    if let Ok(shots) = ohl_core::env::var("OHL_SHOTS") {
        assert_eq!(crate::files::user(), "tester", "made with USER=tester");
        window(&mut h).bundle_in = "work.ohl".into();
        h.input_mut().events.push(egui::Event::PointerGone);
        h.run_steps(4);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / 1500.0;
        let rect = super::tool_shots::window_rect(&h, "Offline working set").unwrap();
        super::tool_shots::crop(&image, rect, ppp)
            .save(format!("{shots}/offline-working-set-branches.png"))
            .unwrap();
    }

    // On the Routes page: submitted, approved by the checker, merged.
    press(&mut h, "Show on the Routes page");
    until(&mut h, "the branch on the page", |h| {
        enabled(h, "Merge all at once…")
    });
    page(&mut h, &|p| p.show_rights(name));
    until(&mut h, "where it stands", |h| {
        enabled(h, "Submit for review")
    });
    done(&mut h, "Submit for review", "Done: ");
    let mut checker = join(&server, "checker", &NetJoin::default());
    let seen = standing(&mut checker, name).seen;
    on_branch(
        &mut checker,
        BranchAsk::Decide {
            over: Vec::new(),
            branch: name.clone(),
            seen,
            route: route.clone(),
            approve: true,
            comment: "clearances fine".into(),
        },
    )
    .unwrap();
    page(&mut h, &|p| p.show_branch(name, false));
    h.run_steps(1);
    press(&mut h, "Ask again");
    until(&mut h, "asked again", |h| enabled(h, "Merge all at once…"));
    press(&mut h, "Merge all at once…");
    until(&mut h, "what the merge changes", |h| {
        h.query_all_by_label("Merge").count() > 1 && enabled(h, "Merge")
    });
    done(&mut h, "Merge", "Done: ");
    until(&mut h, "main's change", |h| {
        let r = h.state_mut().ready().unwrap();
        (r.model.line.structure(&id).unwrap().position[0] - to[0]).abs() < 1e-9
    });

    // The same project line again: refused, the branch it made named.
    let b = back(&mut h, &file).unwrap();
    let why = b.lines.iter().find_map(|l| l.refused.clone()).unwrap();
    assert!(why.contains(name.as_str()), "{why}");
    drop((checker, h));
    server.stop();
}

/// A branch over a working set is deleted on the Routes page by its maker,
/// once main has all of it, asked again first; the user it is shared with is
/// refused by the server too.
#[test]
fn a_merged_branch_over_a_working_set_is_deleted_by_its_maker() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-setdelete") else {
        return;
    };
    let (url, route) = network_of(&cluster, 60);
    let net = Network::connect(&url).unwrap();
    for who in ["tester", "planner"] {
        for c in [
            R::AddUser {
                name: who.into(),
                display: None,
            },
            R::Assign {
                subject: Subject::User(who.into()),
                role: Some("designer".into()),
                deny: false,
                scope: Scope {
                    line: Some("CH".into()),
                    route: Some(route.clone()),
                    ..Scope::default()
                },
                note: String::new(),
            },
        ] {
            net.rights_command("admin", &c).unwrap();
        }
    }
    drop(net);
    cluster.wait_for_locks_gone("net");
    let server = serve(&url);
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
    // (One connection a user: the branch is made on it, then the window's.)
    let mut maker = join(&server, "tester", &how);
    let (id, p) = {
        let m = load(replica.clone());
        let s = &m.line.structures[0];
        (s.id.clone(), s.position)
    };
    let work = "my set";
    act(
        &mut maker,
        MAIN,
        Op::CreateWorkingSetBranch {
            name: work.into(),
            from: MAIN.into(),
            routes: vec![route.clone()],
            team: vec!["planner".into()],
        },
    );
    moved(&mut maker, work, &id, [p[0] + 1.5, p[1], p[2]]);
    drop(maker);
    let joined = join(&server, "tester", &how);

    let mut h = app_on(joined, server.invitation_for("tester"), spec, replica);
    page(&mut h, &|p| p.show_branch(work, false));
    until(&mut h, "its merge", |h| enabled(h, "Merge into main…"));
    assert!(!enabled(&h, "Delete the branch…"), "not merged yet");
    press(&mut h, "Merge into main…");
    until(&mut h, "what it changes", |h| enabled(h, "Merge"));
    done(&mut h, "Merge", "Done: ");
    until(&mut h, "that main has it", |h| {
        enabled(h, "Delete the branch…")
    });

    // Its team may not, whatever a program asks.
    let mut planner = join(&server, "planner", &NetJoin::default());
    let refused = ask_op(&mut planner, MAIN, Op::DeleteLine { name: work.into() });
    assert!(refused.is_err(), "{refused:?}");

    // Asked again; Cancel leaves it.
    press(&mut h, "Delete the branch…");
    until(&mut h, "asked again", |h| enabled(h, "Delete"));
    picture(&mut h, "versions-network-set-delete");
    press(&mut h, "Cancel");
    h.run_steps(3);
    assert!(!shows(&h, "Not undone with"));
    press(&mut h, "Delete the branch…");
    until(&mut h, "asked again", |h| enabled(h, "Delete"));
    done(&mut h, "Delete", "Done: branch my set deleted");
    until(&mut h, "the list without it", |h| {
        let r = h.state_mut().ready().unwrap();
        let n = crate::network_branches::of(&r.model).unwrap();
        matches!(n.rows(), Some(Ok(rows)) if rows.iter().all(|b| b.name != work))
    });
    drop((planner, h));
    server.stop();
}

/// A branch over a working set (offline work brought back as a bundle, or
/// made through the protocol) on the Routes page (2026-12-27): listed with
/// what it is, its merge shown with the conflict to settle, merged by a user
/// it is shared with; what such a branch has not greyed out; a server that
/// does not list them said.
#[test]
fn a_branch_over_a_working_set_is_merged_on_the_routes_page() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-setbranch") else {
        return;
    };
    let (url, route) = network_of(&cluster, 60);
    for who in ["tester", "planner"] {
        let net = Network::connect(&url).unwrap();
        for c in [
            R::AddUser {
                name: who.into(),
                display: None,
            },
            R::Assign {
                subject: Subject::User(who.into()),
                role: Some("designer".into()),
                deny: false,
                scope: Scope {
                    line: Some("CH".into()),
                    route: Some(route.clone()),
                    ..Scope::default()
                },
                note: String::new(),
            },
        ] {
            net.rights_command("admin", &c).unwrap();
        }
    }
    cluster.wait_for_locks_gone("net");
    let server = serve(&url);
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
    let joined = join(&server, "tester", &how);
    let (id, p) = {
        let m = load(replica.clone());
        let s = &m.line.structures[0];
        (s.id.clone(), s.position)
    };
    // The planner's branch, shared with the tester; main moved the same
    // structure since.
    let mut planner = join(&server, "planner", &NetJoin::default());
    act(
        &mut planner,
        MAIN,
        Op::CreateWorkingSetBranch {
            name: "offline work".into(),
            from: MAIN.into(),
            routes: vec![route.clone()],
            team: vec!["tester".into()],
        },
    );
    let to = [p[0] + 1.5, p[1], p[2]];
    moved(&mut planner, "offline work", &id, to);
    moved(&mut planner, MAIN, &id, [p[0] + 0.5, p[1], p[2]]);

    let mut h = app_on(joined, server.invitation_for("tester"), spec, replica);
    page(&mut h, &|p| p.show_branch("offline work", false));
    until(&mut h, "its merge", |h| enabled(h, "Merge into main…"));
    assert!(shows(&h, "over a working set") && shows(&h, "Shared with tester"));
    for label in ["Members and rights…", "What this branch changes…"] {
        assert!(!enabled(&h, label), "{label}");
    }
    assert!(!shows(&h, "are not listed until it is updated"));
    press(&mut h, "Merge into main…");
    until(&mut h, "the conflict", |h| {
        shows(h, "object(s) changed on both")
    });
    assert!(!enabled(&h, "Merge"), "a conflict to settle");
    press(&mut h, "All: take offline work's");
    until(&mut h, "the conflict settled", |h| enabled(h, "Merge"));
    assert!(shows(&h, "Into main, whole"));
    picture(&mut h, "versions-network-set-merge");
    done(&mut h, "Merge", "Done: ");
    until(&mut h, "main's change", |h| {
        let r = h.state_mut().ready().unwrap();
        (r.model.line.structure(&id).unwrap().position[0] - to[0]).abs() < 1e-9
    });
    until(&mut h, "that main has it", |h| {
        shows(h, "main has all of it") && !enabled(h, "Merge into main…")
    });
    // Deleting it is its maker's.
    assert!(!enabled(&h, "Delete the branch…"));

    // A server that does not list them.
    {
        let r = h.state_mut().ready().unwrap();
        let n = r.model.remote.as_mut().unwrap().network.as_mut().unwrap();
        n.branches.working_sets = false;
    }
    h.run_steps(1);
    assert!(shows(&h, "are not listed until it is updated"));
    drop((planner, h));
    server.stop();
}
