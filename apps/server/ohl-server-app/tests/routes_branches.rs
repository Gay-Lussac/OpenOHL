// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL-Server's Routes and Branches pages (2026-12-24, admin messages 5)
//! against a network of one model on a throwaway PostgreSQL cluster (a
//! synthetic country; without PostgreSQL's binaries the tests say so and
//! pass):
//!
//! - the Routes page: searched, sorted, a route's history, its settings
//!   changed after "what changes", routes exported and fetched;
//! - the Branches page: what a branch changes, a right given on it and
//!   taken back, its overlay on the map, its audit;
//! - a route's admin sees their route and its branch only; a library's
//!   maintainer none; an older server's app hides the pages;
//! - (ignored, run by hand) the 12 000-pylon country as one model: the
//!   answers' and the frames' times.
//!
//! With `OHL_RENDER_PNG` set, the user guide's pictures are made (as
//! USER=tester, on the synthetic country).

mod common;

use std::time::{Duration, Instant};

use common::{add_user, click, harness, one_model, shot, shown, shown_part, until};
use ohl_server::admin::AdminAsk;
use ohl_server::client::{Incoming, Joined, NetJoin, join_network};
use ohl_server::network::NetOptions;
use ohl_server::server::{Options, Server};
use ohl_server::{ClientMsg, Op, ServerMsg};
use ohl_server_app::App;
use ohl_server_app::app::{Page, Window};
use ohl_server_app::conn::{Conn, JoinHow};
use ohl_session::rights::{RightsCommand, Scope, Subject};
use ohl_session::versions::MAIN;
use ohl_session::{Command, Session};
use ohl_store_pg::Network;

/// Structures and where they stand.
type Towers = Vec<(String, [f64; 3])>;
type Window2 = egui_kittest::Harness<'static, App>;

fn serve(url: &str) -> Server {
    Server::start_network(
        Options {
            bind: "127.0.0.1:0".parse().unwrap(),
            newcomers: None,
            ..Options::default()
        },
        NetOptions {
            database: url.into(),
            heartbeat: Duration::from_millis(200),
            packagers: 1,
            readers: 2,
            idle_solve: false,
            ..NetOptions::default()
        },
    )
    .unwrap()
}

fn connected(server: &Server, user: &str) -> Window2 {
    let mut app = App::new();
    app.join(JoinHow {
        invitation: server.invitation_for(user),
        user: user.into(),
        id_token: None,
    });
    let mut h = harness(app);
    until(&mut h, "the overview", |a| {
        a.conn
            .as_ref()
            .is_some_and(|c| c.data.overview.is_some() && c.data.rights.is_some())
    });
    h
}

fn conn(h: &mut Window2) -> &mut Conn {
    h.state_mut().conn.as_mut().expect("connected")
}

fn has(a: &App, f: impl Fn(&ohl_server_app::conn::Data) -> bool) -> bool {
    a.conn.as_ref().is_some_and(|c| f(&c.data))
}

fn route_scope(r: &str) -> Scope {
    Scope {
        line: Some("CH".into()),
        route: Some(r.into()),
        ..Scope::default()
    }
}

/// Each route of the model with the structures on it alone and where they
/// stand.
fn towers(url: &str) -> Vec<(String, Towers)> {
    let net = Network::connect(url).unwrap();
    let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
    let line = s.line().clone();
    let keys: Vec<_> = line
        .structures
        .iter()
        .map(|x| (ohl_session::Kind::Structure, x.id.clone()))
        .collect();
    let routes = s.object_routes(&keys);
    line.routes
        .iter()
        .map(|r| {
            let on = line
                .structures
                .iter()
                .zip(&routes)
                .filter(|(_, on)| on.len() == 1 && on.contains(&r.id))
                .map(|(x, _)| (x.id.clone(), x.position))
                .collect();
            (r.id.clone(), on)
        })
        .collect()
}

fn act(j: &mut Joined, line: &str, op: Op) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: "CH".into(),
            op,
            line: line.into(),
        })
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(120), "no answer");
        if let Some(Incoming::Msg(ServerMsg::Response { id: i, result })) =
            j.link.recv_timeout(Duration::from_millis(20))
            && i == id
        {
            result.unwrap();
            return;
        }
    }
}

/// Branch `name` over `route` made, with `towers` moved on it, recorded.
fn branch(j: &mut Joined, name: &str, route: &str, towers: &[(String, [f64; 3])]) {
    act(
        j,
        MAIN,
        Op::CreateRouteBranch {
            name: name.into(),
            routes: vec![route.into()],
            from: MAIN.into(),
            description: "taller towers over the road".into(),
        },
    );
    for (id, p) in towers {
        act(
            j,
            name,
            Op::Do {
                command: Command::MoveStructure {
                    id: id.clone(),
                    position: [p[0] + 0.5, p[1], p[2]],
                },
            },
        );
    }
    act(
        j,
        name,
        Op::Commit {
            // (Its own words: a commit is known by what it holds, its
            // maker, time and message.)
            message: format!("towers moved: {name}"),
        },
    );
}

fn save(h: &mut Window2) {
    until(h, "what changes", |a| has(a, |d| d.preview.is_some()));
    conn(h).data.said.clear();
    click(h, "Save");
    until(h, "saved", |a| has(a, |d| !d.said.is_empty()));
    let said = conn(h).data.said.clone();
    assert!(said.iter().all(|s| !s.1), "{said:?}");
}

#[test]
fn the_routes_and_branches_pages() {
    let Some(t) = one_model("app-routes", 400) else {
        return;
    };
    let all = towers(&t.url);
    let (r1, on1) = all.iter().find(|r| r.1.len() > 4).unwrap().clone();
    let (r2, on2) = all
        .iter()
        .rfind(|r| r.1.len() > 4 && r.0 != r1)
        .unwrap()
        .clone();
    add_user(&t.url, "bob", "designer", Scope::network());
    add_user(&t.url, "vic", "viewer", Scope::network());
    add_user(&t.url, "lena", "route_admin", route_scope(&r1));
    add_user(
        &t.url,
        "mia",
        "library_maintainer",
        Scope {
            library_kind: Some("cables".into()),
            ..Scope::default()
        },
    );
    let server = serve(&t.url);
    let mut bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    branch(&mut bob, "taller towers", &r1, &on1[..3]);
    branch(&mut bob, "by-pass", &r2, &on2[..2]);
    act(
        &mut bob,
        MAIN,
        Op::TagRoute {
            route: r1.clone(),
            name: "issued".into(),
            at: None,
            note: "for tender".into(),
        },
    );

    // Routes: listed, searched, sorted.
    let mut h = connected(&server, "admin");
    h.state_mut().page = Page::Routes;
    until(&mut h, "the routes", |a| {
        has(a, |d| d.routes.is_some() && d.map.is_some())
    });
    let n = all.len();
    assert!(shown_part(&h, &format!("{n} of {n} route(s)")));
    h.state_mut().pages.routes.route_search = "issued".into();
    h.run_steps(3);
    assert!(shown_part(&h, &format!("1 of {n} route(s)")));
    h.state_mut().pages.routes.route_search.clear();
    h.run_steps(2);
    let order = |h: &Window2| h.state().pages.routes.routes.rows.clone();
    let up = order(&h);
    click(&mut h, "Route ⬆");
    let down = order(&h);
    assert_eq!(up.len(), down.len());
    assert_ne!(up, down, "sorted the other way");
    click(&mut h, "Route ⬇");
    assert_eq!(order(&h), up);

    // One picked: its history; its settings, "what changes" first.
    h.state_mut().pages.routes.route = Some(("CH".into(), r1.clone()));
    until(&mut h, "the history", |a| has(a, |d| d.history.is_some()));
    assert!(shown(&h, "issued"));
    click(&mut h, "Settings…");
    assert!(matches!(h.state().window, Some(Window::Route { .. })));
    let mut w = h.state().window.clone().unwrap();
    if let Window::Route {
        protected, group, ..
    } = &mut w
    {
        *protected = true;
        *group = "east".into();
    }
    h.state_mut().window = Some(w);
    h.run_steps(3);
    shot(&mut h, "ohl-server-route-settings.png");
    click(&mut h, "What changes…");
    until(&mut h, "what changes", |a| has(a, |d| d.preview.is_some()));
    assert!(shown_part(&h, "protected: no becomes yes"));
    assert!(shown_part(&h, "bob"), "who loses it is named");
    shot(&mut h, "ohl-server-route-changes.png");
    save(&mut h);
    until(&mut h, "the route protected", |a| {
        has(a, |d| {
            d.routes
                .as_ref()
                .is_some_and(|v| v.rows.iter().any(|r| r.route == r1 && r.protected))
        })
    });
    conn(&mut h).data.said.clear();
    h.run_steps(2);
    shot(&mut h, "ohl-server-routes.png");

    // Exported and fetched: a project of that route.
    let out = t.dir.join("route.ohl");
    conn(&mut h).export_routes("CH", vec![r1.clone()], None, out.clone());
    until(&mut h, "the export fetched", |a| {
        has(a, |d| d.download.is_none())
    });
    let said = conn(&mut h).data.said.clone();
    assert!(
        said.iter()
            .any(|(s, e)| !e && s.contains(&format!("route {r1} written to"))),
        "{said:?}"
    );
    let got = Session::open(&out).unwrap();
    assert!(got.line().structures.iter().any(|s| s.id == on1[0].0));
    drop(got);

    // Branches: one's changes in words.
    h.state_mut().page = Page::Branches;
    until(&mut h, "the branches", |a| {
        has(a, |d| d.branches.as_ref().is_some_and(|b| b.total == 2))
    });
    click(&mut h, "taller towers");
    until(&mut h, "its page", |a| has(a, |d| d.branch_page.is_some()));
    assert!(shown(&h, "Objects"));
    assert!(shown_part(&h, "What branch taller towers changes"));
    conn(&mut h).data.said.clear();
    h.run_steps(3);
    shot(&mut h, "ohl-server-branches.png");
    // Its members: a right given, what it gives, taken back.
    click(&mut h, "Members and rights");
    until(&mut h, "its members", |a| has(a, |d| d.members.is_some()));
    assert!(shown_part(&h, "Made by bob."));
    assert!(shown_part(&h, "waiting"));
    {
        let st = &mut h.state_mut().pages.routes;
        st.give_to = "vic".into();
        st.give_role = "designer".into();
    }
    h.run_steps(2);
    click(&mut h, "Give…");
    assert!(matches!(
        h.state().window,
        Some(Window::Change(RightsCommand::Assign { .. }))
    ));
    until(&mut h, "what changes", |a| has(a, |d| d.preview.is_some()));
    assert!(shown_part(&h, "it counts on branch taller towers only"));
    save(&mut h);
    until(&mut h, "the member", |a| {
        has(a, |d| {
            d.members.as_ref().is_some_and(|m| {
                m.members
                    .iter()
                    .any(|x| x.assignment.subject == Subject::User("vic".into()))
            })
        })
    });
    conn(&mut h).data.said.clear();
    h.run_steps(3);
    shot(&mut h, "ohl-server-branch-members.png");
    click(&mut h, "Take back…");
    save(&mut h);
    until(&mut h, "taken back", |a| {
        has(a, |d| {
            d.members.as_ref().is_some_and(|m| m.members.is_empty())
        })
    });

    // On the map, and asked again when the branch changes.
    click(&mut h, "On the map");
    until(&mut h, "the overlay", |a| has(a, |d| d.overlay.is_some()));
    assert_eq!(h.state().page, Page::Map);
    let count = |a: &App| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.overlay.as_ref())
            .map_or(0, |o| o.objects.len())
    };
    let before = count(h.state());
    assert!(before >= 3);
    conn(&mut h).data.said.clear();
    h.run_steps(3);
    shot(&mut h, "ohl-server-branch-map.png");
    act(
        &mut bob,
        "taller towers",
        Op::Do {
            command: Command::MoveStructure {
                id: on1[3].0.clone(),
                position: [on1[3].1[0] + 0.5, on1[3].1[1], on1[3].1[2]],
            },
        },
    );
    act(
        &mut bob,
        "taller towers",
        Op::Commit {
            message: "one more".into(),
        },
    );
    conn(&mut h).ask_branches();
    until(&mut h, "the overlay again", |a| count(a) > before);

    // Its audit.
    h.state_mut().page = Page::Branches;
    h.run_steps(3);
    conn(&mut h).data.audit = None;
    click(&mut h, "Its audit");
    until(&mut h, "its audit", |a| has(a, |d| d.audit.is_some()));
    assert_eq!(h.state().pages.audit_filter.branch, "CH/taller towers");
    let audit = conn(&mut h).data.audit.clone().unwrap();
    assert!(audit.rows.iter().any(|r| r.action == "rights.assign"));
    assert!(audit.rows.iter().all(|r| !r.target.contains("by-pass")));

    // Reissuing an invitation: what changes first, then the invitation.
    h.state_mut().page = Page::Users;
    h.run_steps(3);
    click(&mut h, "Reissue invitation…");
    assert!(matches!(
        h.state().window,
        Some(Window::Change(RightsCommand::ReissueInvitation { .. }))
    ));
    assert!(conn(&mut h).data.invitation.is_none(), "nothing done yet");
    until(&mut h, "what changes", |a| has(a, |d| d.preview.is_some()));
    assert!(shown_part(&h, "connected now"));
    click(&mut h, "Cancel");
    assert!(conn(&mut h).data.invitation.is_none());

    // An older server: the pages are not shown.
    if let Some(i) = &mut conn(&mut h).data.info {
        i.admin = 4;
    }
    if let Some(o) = &mut conn(&mut h).data.overview {
        o.admin = 4;
    }
    assert!(!h.state().page_open(Page::Routes) && !h.state().page_open(Page::Branches));
    assert!(h.state().page_open(Page::Lines));
    drop(h);

    // Route 1's admin: their route, its branch.
    let mut h = connected(&server, "lena");
    h.state_mut().page = Page::Routes;
    until(&mut h, "the routes", |a| has(a, |d| d.routes.is_some()));
    assert!(shown_part(&h, "1 of 1 route(s)"));
    h.state_mut().page = Page::Branches;
    until(&mut h, "the branches", |a| has(a, |d| d.branches.is_some()));
    assert!(shown(&h, "taller towers") && !shown(&h, "by-pass"));
    drop(h);
    // A library's maintainer: none.
    let mut h = connected(&server, "mia");
    h.state_mut().page = Page::Branches;
    until(&mut h, "the branches", |a| {
        has(a, |d| d.branches.is_some() && d.routes.is_some())
    });
    assert!(shown_part(&h, "0 of 0 branch(es)"));
    assert!(conn(&mut h).data.routes.as_ref().unwrap().rows.is_empty());
    drop((h, bob));
    server.stop();
}

/// The 12 000-pylon synthetic country as one model with 200 open branches
/// of 5 towers each, 20 of them with work not recorded: the answers' times
/// (first, on a server just started, then kept), how long another user
/// waits meanwhile, and the frames'; then what OHL-Design's Routes page
/// asks and does (`OHL_MEASURE=design`: this alone; `start`: a server's
/// start and memory alone; `OHL_BRANCHES`: another number). By hand: `cargo test
/// -p ohl-server-app --release --test routes_branches -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn measure_the_routes_and_branches_of_the_twelve_thousand_pylon_country() {
    let Some(t) = one_model("app-routes-12k", 12_000) else {
        return;
    };
    let all = towers(&t.url);
    let branches =
        (std::env::var("OHL_BRANCHES").ok()).map_or(200, |n| n.parse::<usize>().unwrap());
    add_user(&t.url, "bob", "designer", Scope::network());
    add_user(&t.url, "nora", "network_admin", Scope::network());
    let r1 = all.iter().max_by_key(|r| r.1.len()).unwrap().0.clone();
    add_user(&t.url, "lena", "route_admin", route_scope(&r1));
    {
        let server = serve(&t.url);
        let mut bob = join_network(
            &server.invitation_for("bob"),
            "bob",
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap();
        let s = Instant::now();
        let over: Vec<_> = all
            .iter()
            .filter(|r| r.1.len() >= 5)
            .cycle()
            .take(branches)
            .collect();
        for (k, (r, on)) in over.iter().enumerate() {
            let name = format!("work {k:03}");
            branch(&mut bob, &name, r, &on[..5]);
            if k % 10 == 0 {
                let (id, p) = on[0].clone();
                act(
                    &mut bob,
                    &name,
                    Op::Do {
                        command: Command::MoveStructure {
                            id,
                            position: [p[0] + 1.0, p[1], p[2]],
                        },
                    },
                );
            }
        }
        eprintln!(
            "12k: {} routes, {} branches made in {:.1} s",
            all.len(),
            over.len(),
            s.elapsed().as_secs_f64()
        );
        drop(bob);
        server.stop();
    }
    match std::env::var("OHL_MEASURE").as_deref() {
        Ok("design") => return design_page(&t.url),
        // In a process of its own: its memory is the server's.
        Ok("start") => {
            let done = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["measure_a_start", "--ignored", "--nocapture"])
                .env("OHL_MEASURE_URL", &t.url)
                .status()
                .unwrap();
            assert!(done.success());
            return;
        }
        _ => {}
    }
    for user in ["admin", "lena"] {
        // A server just started: nothing read of the branches yet.
        let server = serve(&t.url);
        let mut h = connected(&server, user);
        let waits = Waits::start(&server);
        let time =
            |h: &mut Window2, what: &str, ask: &dyn Fn(&mut Conn), done: &dyn Fn(&App) -> bool| {
                h.state_mut().page = Page::Overview;
                waits.longest();
                let s = Instant::now();
                ask(conn(h));
                while !done(h.state()) {
                    assert!(s.elapsed() < Duration::from_secs(120), "{what}");
                    h.state_mut().conn.as_mut().unwrap().poll();
                    std::thread::sleep(Duration::from_millis(1));
                }
                eprintln!(
                    "12k: {user}: {what} in {:.0} ms; another user waited {:.0} ms at most",
                    s.elapsed().as_secs_f64() * 1e3,
                    waits.longest()
                );
            };
        for round in ["first", "again"] {
            time(
                &mut h,
                &format!("the routes, {round}"),
                &|c| {
                    c.data.routes = None;
                    c.ask_routes();
                },
                &|a| has(a, |d| d.routes.is_some()),
            );
            time(
                &mut h,
                &format!("the branches, {round}"),
                &|c| {
                    c.data.branches = None;
                    c.ask_branches();
                },
                &|a| has(a, |d| d.branches.is_some()),
            );
            let mut asked = 1;
            let s = Instant::now();
            while conn(&mut h).data.branches.as_ref().unwrap().uncounted > 0 {
                assert!(s.elapsed() < Duration::from_secs(300), "never counted");
                std::thread::sleep(Duration::from_millis(500));
                let n = conn(&mut h).data.branches_number;
                conn(&mut h).ask_branches();
                while conn(&mut h).data.branches_number == n {
                    conn(&mut h).poll();
                    std::thread::sleep(Duration::from_millis(1));
                }
                asked += 1;
            }
            eprintln!(
                "12k: {user}: every branch counted after {asked} question(s), {:.1} s; another \
                 user waited {:.0} ms at most",
                s.elapsed().as_secs_f64(),
                waits.longest()
            );
            for (what, checks) in [("page", false), ("page with its checks", true)] {
                time(
                    &mut h,
                    &format!("a branch's {what}, {round}"),
                    &|c| {
                        c.data.branch_page = None;
                        let b = c.data.branches.as_ref().unwrap().rows[0].clone();
                        c.ask_branch_page(&b.model, &b.branch.name, checks);
                    },
                    &|a| has(a, |d| d.branch_page.is_some()),
                );
            }
            time(
                &mut h,
                &format!("a branch's overlay, {round}"),
                &|c| {
                    let b = c.data.branches.as_ref().unwrap().rows[0].clone();
                    c.show_overlay(None);
                    c.show_overlay(Some((b.model, b.branch.name)));
                },
                &|a| has(a, |d| d.overlay.is_some()),
            );
            time(
                &mut h,
                &format!("a branch's members, {round}"),
                &|c| {
                    c.data.members = None;
                    let b = c.data.branches.as_ref().unwrap().rows[0].clone();
                    c.ask_members(&b.model, &b.branch.name);
                },
                &|a| has(a, |d| d.members.is_some()),
            );
        }
        let key = {
            let b = conn(&mut h).data.branches.as_ref().unwrap().rows[0].clone();
            (b.model, b.branch.name)
        };
        h.state_mut().pages.routes.branch = Some(key);
        h.state_mut().pages.routes.route = Some(("CH".into(), r1.clone()));
        for page in [Page::Routes, Page::Branches, Page::Map] {
            h.state_mut().page = page;
            for _ in 0..40 {
                h.run_steps(1);
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut ms: Vec<f64> = (0..60)
                .map(|_| {
                    let s = Instant::now();
                    h.run_steps(1);
                    s.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            ms.sort_by(f64::total_cmp);
            eprintln!(
                "12k: {user}: a frame of {} {:.1} ms (median), {:.1} ms (worst)",
                page.name(),
                ms[30],
                ms[59]
            );
        }
        let out = t.dir.join(format!("{user}.ohl"));
        let route = r1.clone();
        time(
            &mut h,
            "the longest route exported and fetched",
            &move |c| c.export_routes("CH", vec![route.clone()], None, out.clone()),
            &|a| has(a, |d| d.download.is_none()),
        );
        drop(waits);
        drop(h);
        server.stop();
    }
    // On a server just started, a branch's overlay asked before anything
    // else: every branch is read first, other users served meanwhile.
    let server = serve(&t.url);
    let mut h = connected(&server, "admin");
    let waits = Waits::start(&server);
    let s = Instant::now();
    conn(&mut h).show_overlay(Some(("CH".into(), "work 000".into())));
    while conn(&mut h).data.overlay.is_none() {
        assert!(s.elapsed() < Duration::from_secs(300), "no overlay");
        conn(&mut h).poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    eprintln!(
        "12k: admin: an overlay asked first in {:.0} ms; another user waited {:.0} ms at most",
        s.elapsed().as_secs_f64() * 1e3,
        waits.longest()
    );
    drop(waits);
    drop(h);
    server.stop();
    design_page(&t.url);
}

/// This process's memory, MB (resident).
fn resident() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let kb: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
    kb / 1024.0
}

/// A server started on the network of `OHL_MEASURE_URL` (made by
/// [`measure_the_routes_and_branches_of_the_twelve_thousand_pylon_country`]
/// with `OHL_MEASURE=start`): how long it takes, its memory, the first
/// question reading every branch, and the first edit on branches nobody
/// worked on yet.
#[test]
#[ignore]
fn measure_a_start() {
    let Ok(url) = std::env::var("OHL_MEASURE_URL") else {
        return;
    };
    let all = towers(&url);
    let memory = |what: &str| eprintln!("start: {:.0} MB {what}", resident());
    memory("before the server");
    let s = Instant::now();
    let server = serve(&url);
    eprintln!("start: ready after {:.1} s", s.elapsed().as_secs_f64());
    memory("ready");
    let mut bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    // Nobody asks: what every branch changes is read all the same.
    let waits = Waits::start(&server);
    let s = Instant::now();
    loop {
        assert!(s.elapsed() < Duration::from_secs(300));
        std::thread::sleep(Duration::from_millis(100));
        let stats = server.probe(ohl_server::network::Probe::Stats).unwrap();
        let stats: serde_json::Value = serde_json::from_str(&stats).unwrap();
        if stats["branches_reading"] == 0 {
            break eprintln!(
                "start: {} branches read beside in {:.1} s; another user waited {:.0} ms at most",
                stats["branches_read"],
                s.elapsed().as_secs_f64(),
                waits.longest()
            );
        }
    }
    first_overlay(&mut bob, &waits);
    memory("every branch read");
    // (Elsewhere each time it is run on one network.)
    let apart = f64::from(std::process::id() % 100) / 1000.0;
    let over: Vec<_> = all.iter().filter(|r| r.1.len() >= 5).collect();
    for k in [2usize, 3, 4, 5] {
        let (id, p) = over[k % over.len()].1[1].clone();
        for (n, round) in ["first", "second"].into_iter().enumerate() {
            waits.longest();
            let s = Instant::now();
            act(
                &mut bob,
                &format!("work {k:03}"),
                Op::Do {
                    command: Command::MoveStructure {
                        id: id.clone(),
                        position: [p[0] + 1.0 + n as f64 + apart, p[1], p[2]],
                    },
                },
            );
            let ms = s.elapsed().as_secs_f64() * 1e3;
            std::thread::sleep(Duration::from_millis(300));
            eprintln!(
                "start: the {round} edit on branch {k} in {ms:.0} ms; another user waited {:.0} ms \
                 at most",
                waits.longest()
            );
        }
    }
    memory("four branches worked on");
    drop(waits);
    drop(bob);
    server.stop();
    // Asked for at once.
    let server = serve(&url);
    let mut bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let waits = Waits::start(&server);
    eprintln!("start: asked for at once:");
    first_overlay(&mut bob, &waits);
    drop(waits);
    drop(bob);
    server.stop();
}

/// The changes of a branch asked for the first time since the start.
fn first_overlay(bob: &mut Joined, waits: &Waits) {
    let s = Instant::now();
    bob.link
        .send(ClientMsg::BranchOverlay {
            model: "CH".into(),
            branch: "work 001".into(),
        })
        .unwrap();
    loop {
        assert!(s.elapsed() < Duration::from_secs(300));
        if let Some(Incoming::Msg(ServerMsg::BranchOverlay { result, .. })) =
            bob.link.recv_timeout(Duration::from_millis(20))
        {
            let n = result.unwrap().objects.len();
            assert!(n >= 5);
            break eprintln!("start: {n} objects on the first overlay");
        }
    }
    let ms = s.elapsed().as_secs_f64() * 1e3;
    std::thread::sleep(Duration::from_millis(400));
    eprintln!(
        "start: the first overlay in {ms:.0} ms; another user waited {:.0} ms at most",
        waits.longest()
    );
}

/// What OHL-Design's Routes page asks and does on a network, by the maker
/// of the branches, on a server just started: first and again, and how
/// long another user waits meanwhile.
fn design_page(url: &str) {
    use ohl_server::on_branch::{BranchAsk, BranchReply};
    let server = serve(url);
    let mut bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let waits = Waits::start(&server);
    let mut time = |what: &str, msg: &dyn Fn(u64) -> ClientMsg| {
        waits.longest();
        let id = bob.link.next_id();
        let s = Instant::now();
        bob.link.send(msg(id)).unwrap();
        let told = loop {
            assert!(s.elapsed() < Duration::from_secs(300), "{what}");
            match bob.link.recv_timeout(Duration::from_millis(20)) {
                Some(Incoming::Msg(ServerMsg::OnBranch { id: i, result })) if i == id => {
                    break Some(result.unwrap());
                }
                Some(Incoming::Msg(ServerMsg::Response { id: i, result })) if i == id => {
                    result.unwrap();
                    break None;
                }
                Some(Incoming::Msg(ServerMsg::BranchOverlay { result, .. })) => {
                    result.unwrap();
                    break None;
                }
                Some(Incoming::Msg(ServerMsg::RouteBranches { result, .. })) => {
                    result.unwrap();
                    break None;
                }
                _ => {}
            }
        };
        let ms = s.elapsed().as_secs_f64() * 1e3;
        // (What waited behind it is told by the next small question.)
        std::thread::sleep(Duration::from_millis(400));
        eprintln!(
            "12k: design: {what} in {ms:.0} ms; another user waited {:.0} ms at most",
            waits.longest()
        );
        told
    };
    let model = || "CH".to_owned();
    let work = || "work 001".to_owned();
    let on = |ask: BranchAsk| {
        move |id: u64| ClientMsg::OnBranch {
            id,
            model: "CH".into(),
            ask: ask.clone(),
        }
    };
    let overlay = |_: u64| ClientMsg::BranchOverlay {
        model: model(),
        branch: work(),
    };
    time("the overlay as the first question", &overlay);
    time("the overlay again", &overlay);
    let mut seen = String::new();
    for round in ["first", "again"] {
        time(&format!("the branches, {round}"), &|_| {
            ClientMsg::RouteBranches { model: model() }
        });
        let ask = on(BranchAsk::Standing { branch: work() });
        if let Some(BranchReply::Standing(s)) = time(&format!("where it stands, {round}"), &ask) {
            seen = s.seen;
        }
        let ask = on(BranchAsk::Page {
            branch: work(),
            checks: false,
        });
        time(&format!("what it changes, {round}"), &ask);
    }
    let ask = on(BranchAsk::Submit {
        route: None,
        branch: work(),
        seen: seen.clone(),
        reviewers: Vec::new(),
        note: String::new(),
    });
    time("submitted", &ask);
    for round in ["first", "again"] {
        let ask = on(BranchAsk::Plan {
            branch: work(),
            routes: None,
            choices: Default::default(),
        });
        let Some(BranchReply::Plan(p)) = time(&format!("what merging changes, {round}"), &ask)
        else {
            panic!("no plan");
        };
        assert_eq!((p.refusal.as_deref(), p.conflicts.len()), (None, 0));
        seen = p.seen;
    }
    let ask = on(BranchAsk::Merge {
        branch: work(),
        seen,
        routes: None,
        message: None,
        choices: Default::default(),
    });
    time("merged", &ask);
    drop(waits);
    drop(bob);
    server.stop();
}

/// Another user asking a small question all the time: how long they wait.
struct Waits {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    longest: std::sync::Arc<std::sync::Mutex<f64>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Waits {
    fn start(server: &Server) -> Self {
        let mut j = join_network(
            &server.invitation_for("nora"),
            "nora",
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let longest = std::sync::Arc::new(std::sync::Mutex::new(0.0f64));
        let (s, l) = (stop.clone(), longest.clone());
        let thread = std::thread::spawn(move || {
            while !s.load(std::sync::atomic::Ordering::Relaxed) {
                let t = Instant::now();
                let id = j.link.admin(AdminAsk::Sessions).unwrap();
                while !matches!(
                    j.link.recv_timeout(Duration::from_secs(1)),
                    Some(Incoming::Msg(ServerMsg::Admin { id: i, .. })) if i == id
                ) {
                    if t.elapsed() > Duration::from_secs(120) {
                        return;
                    }
                }
                let ms = t.elapsed().as_secs_f64() * 1e3;
                {
                    let mut l = l.lock().unwrap();
                    *l = f64::max(*l, ms);
                }
                std::thread::sleep(Duration::from_millis(130));
            }
        });
        Self {
            stop,
            longest,
            thread: Some(thread),
        }
    }

    /// The longest wait since last asked, ms.
    fn longest(&self) -> f64 {
        std::mem::take(&mut *self.longest.lock().unwrap())
    }
}

impl Drop for Waits {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
