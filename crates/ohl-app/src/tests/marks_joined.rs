// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: *Mark up to date* in Versions › Working on… while joined
//! ([`crate::edit::MarkSeen`]): on the server for everybody, on a shared
//! project and on a network; a route changed again before Apply stays out
//! of date, said; a mark about one's own check stays in the copy.

use ohl_server::Op;
use ohl_server::client::NetJoin;
use ohl_session::rights::{Scope, Subject};
use ohl_session::versions::MAIN;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind, Role, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use super::joined_writes::{joined, served};
use super::network_branches::{act, app_on, join, network_of, serve, until};
use super::working_on_window::{click, in_window, open};
use super::*;

/// Apply pressed: what the program said of it, and whether as a problem.
fn applied(h: &mut Harness<'static, App>) -> (String, bool) {
    in_window(h, "Apply").click();
    let mut said = None;
    until(h, "Apply done", |h| {
        let r = h.state_mut().ready().unwrap();
        if let Some(s) = r.status.clone().filter(|s| s.0.starts_with("Working on")) {
            said = Some(s);
        }
        said.is_some() && r.working_on.is_none()
    });
    said.unwrap()
}

fn out_of_date(h: &mut Harness<'static, App>) -> Vec<String> {
    let m = &h.state_mut().ready().unwrap().model;
    m.stale_routes().into_keys().collect()
}

/// The words at the button of the one route out of date.
fn hover(h: &mut Harness<'static, App>) -> String {
    let at = in_window(h, "Mark up to date").rect().center();
    h.hover_at(at);
    let mut words = String::new();
    until(h, "the button's words", |h| {
        words = h
            .query_all_by_label_contains("Check the route again first")
            .filter_map(|n| n.accesskit_node().value())
            .collect();
        !words.is_empty()
    });
    h.input_mut().events.push(egui::Event::PointerGone);
    h.run_steps(3);
    words
}

/// A project hosted on a computer: marked in one window, gone in the
/// project and in the other user's window.
#[test]
fn a_mark_goes_to_everybody_on_a_shared_project() {
    let (server, file) = served("marks-shared", |s| {
        s.set_user("tester", "bob", Role::Designer).unwrap();
        s.mark_stale("bob", &["branch".into()], "T3 moved 0.80 m")
            .unwrap();
    });
    let mut a = joined(&server, "marks-shared", "tester");
    let mut b = joined(&server, "marks-shared", "bob");
    assert_eq!(out_of_date(&mut a), ["branch"]);
    open(&mut b);
    let words = hover(&mut b);
    assert!(
        words.contains("T3 moved 0.80 m by bob") && words.contains("to the server, for everybody"),
        "{words}"
    );
    click(&mut b, "Mark up to date");
    assert_eq!(out_of_date(&mut b), ["branch"], "not before Apply");
    let (said, wrong) = applied(&mut b);
    assert!(!wrong, "{said}");
    assert!(out_of_date(&mut b).is_empty());
    until(&mut a, "the other window", |h| out_of_date(h).is_empty());
    drop((a, b));
    server.stop();
    let s = Session::open(&file).unwrap();
    assert!(s.stale_routes().unwrap().is_empty());
}

/// Gives `who` the designer's role on `route` and a look at the line.
fn designer(url: &str, who: &str, route: &str) {
    let net = Network::connect(url).unwrap();
    let user = R::AddUser {
        name: who.into(),
        display: None,
    };
    let given =
        [("designer", Some(route.to_owned())), ("viewer", None)].map(|(role, route)| R::Assign {
            subject: Subject::User(who.into()),
            role: Some(role.into()),
            deny: false,
            scope: Scope {
                line: Some("CH".into()),
                route,
                ..Scope::default()
            },
            note: String::new(),
        });
    for c in std::iter::once(user).chain(given) {
        net.rights_command("admin", &c).unwrap();
    }
}

/// A network: the working set's window is told of the route out of date;
/// changed again before Apply it stays so and is said; looked at again it
/// is marked for everybody. The mark of the user's own check stays in the
/// copy.
#[test]
fn a_mark_goes_to_everybody_on_a_network() {
    let Some(cluster) = ohl_store_pg::testing::Cluster::start("app-marks") else {
        return;
    };
    let (url, _) = network_of(&cluster, 240);
    let opened = || {
        let net = Network::connect(&url).unwrap();
        Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap()
    };
    let marks = || opened().stale_routes().unwrap();
    let (tower, at, on) = {
        let mut s = opened();
        let keys: Vec<(Kind, String)> = (s.line().structures.iter())
            .map(|x| (Kind::Structure, x.id.clone()))
            .collect();
        let routes = s.object_routes(&keys);
        let (id, on) = (keys.iter().zip(routes))
            .find(|(_, r)| r.len() == 2)
            .map(|((_, id), r)| (id.clone(), r.into_iter().collect::<Vec<_>>()))
            .expect("a tower on two routes");
        let at = s.line().structure(&id).unwrap().position;
        (id, at, on)
    };
    let mine = on[1].clone();
    designer(&url, "ana", &on[0]);
    designer(&url, "tester", &mine);
    cluster.wait_for_locks_gone("net");
    let server = serve(&url);
    let mut ana = join(&server, "ana", &NetJoin::default());
    let mut shift = |dx: f64| {
        let command = Command::MoveStructure {
            id: tower.clone(),
            position: [at[0] + dx, at[1], at[2]],
        };
        act(&mut ana, MAIN, Op::Do { command });
    };
    shift(0.3);
    let spec = WorkingSetSpec {
        name: String::new(),
        model: "CH".into(),
        picks: vec![Pick::Route {
            route: mine.clone(),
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
    // Told at the join.
    until(&mut h, "the mark", |h| out_of_date(h) == [mine.as_str()]);
    open(&mut h);
    click(&mut h, "Mark up to date");
    // Moved again before Apply: it stays, said; and shown as it is now.
    shift(0.7);
    until(&mut h, "the second move", |h| {
        let m = &h.state_mut().ready().unwrap().model;
        m.stale_routes().get(&mine).is_some_and(|s| s.count == 2)
    });
    let (said, wrong) = applied(&mut h);
    assert!(
        wrong && said.contains("changed again since you looked"),
        "{said}"
    );
    assert_eq!(marks()[&mine].count, 2);
    // Looked at again.
    open(&mut h);
    let words = hover(&mut h);
    assert!(
        words.contains("2 change(s)")
            && words.contains("by ana")
            && words.contains("to the server, for everybody"),
        "{words}"
    );
    click(&mut h, "Mark up to date");
    let (said, wrong) = applied(&mut h);
    assert!(!wrong, "{said}");
    assert!(out_of_date(&mut h).is_empty() && marks().is_empty());

    // A check of one's own gone stale: this copy's only.
    let r = h.state_mut().ready().unwrap();
    let s = &r.model.editing.as_ref().unwrap().session;
    ohl_server::client::take_check_stale(s, "tester", "network check", "a wire moved").unwrap();
    let seen = r.model.out_of_date()[&mine].seen;
    assert!(seen.server.is_none() && seen.here.is_some());
    // (Gone stale once more: not as it was looked at.)
    let s = &r.model.editing.as_ref().unwrap().session;
    ohl_server::client::take_check_stale(s, "tester", "network check", "another").unwrap();
    let e = r.model.mark_up_to_date(&mine, &seen).unwrap_err();
    assert!(e.to_string().contains("changed again since you looked"));
    let seen = r.model.out_of_date()[&mine].seen;
    r.model.mark_up_to_date(&mine, &seen).unwrap();
    assert!(!out_of_date(&mut h).contains(&mine));
    drop((h, ana));
    server.stop();
}
