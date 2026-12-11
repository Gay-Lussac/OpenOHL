// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Routes in place of lines (C2 of the one country-wide model, 2026-12-10),
//! on a throwaway PostgreSQL cluster, decided by the server: a designer of
//! one route edits it and nothing of another; a section on two routes
//! needs edit on each; a protected or built route's objects change on main
//! only by its route admin (a network admin is one of every route) or
//! through an approved review; its settings set by who may (owner group:
//! its route admin; built, protected: lock on the route whole); the
//! shipped `line_admin` given as `route_admin`; every refusal audited and
//! naming nothing hidden.

use std::collections::BTreeMap;

use ohl_session::rights::{Scope, Subject};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use crate::client::{NetJoin, join_network};
use ohl_store_pg::import::{ImportOptions, import};
use ohl_store_pg::testing::Cluster;

use crate::network_tests::{add_user, local, moved, net_options};
use crate::rights_tests::pump;
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

/// Each route of model `code` and its structures and sections, each with
/// the routes it is on.
pub(crate) struct Model {
    pub(crate) routes: Vec<String>,
    pub(crate) structures: BTreeMap<String, (Vec<String>, [f64; 3])>,
    pub(crate) sections: BTreeMap<String, Vec<String>>,
}

pub(crate) fn model(url: &str, code: &str) -> Model {
    let net = Network::connect(url).unwrap();
    let mut s = Session::open_on(Box::new(net.store(code).unwrap()), code).unwrap();
    let line = s.line().clone();
    let keys: Vec<(Kind, String)> = line
        .structures
        .iter()
        .map(|x| (Kind::Structure, x.id.clone()))
        .chain(line.sections.iter().map(|x| (Kind::Section, x.id.clone())))
        .collect();
    let routes = s.object_routes(&keys);
    let mut m = Model {
        routes: line.routes.iter().map(|r| r.id.clone()).collect(),
        structures: BTreeMap::new(),
        sections: BTreeMap::new(),
    };
    for ((k, id), r) in keys.into_iter().zip(routes) {
        let r: Vec<String> = r.into_iter().collect();
        match k {
            Kind::Structure => {
                let p = line.structure(&id).unwrap().position;
                m.structures.insert(id, (r, p));
            }
            _ => {
                m.sections.insert(id, r);
            }
        }
    }
    m
}

pub(crate) fn admin(url: &str, who: &str, c: R) -> Result<String, String> {
    Network::connect(url)
        .unwrap()
        .rights_command(who, &c)
        .map_err(|e| e.to_string())
}

pub(crate) fn route_scope(r: &str) -> Scope {
    Scope {
        route: Some(r.into()),
        ..Scope::default()
    }
}

pub(crate) fn give(url: &str, who: &str, role: &str, scope: Scope) -> String {
    admin(
        url,
        "admin",
        R::Assign {
            subject: Subject::User(who.into()),
            role: Some(role.into()),
            deny: false,
            scope,
            note: String::new(),
        },
    )
    .unwrap()
}

fn wind(section: &str, factor: f64) -> Op {
    Op::Do {
        command: Command::SetWindFactor {
            section: section.into(),
            spans: [0, 0],
            factor,
        },
    }
}

/// The synthetic country as **one model** (code `CH`, every route of it a
/// route of the model, towers shared by two routes one structure), its
/// network admin `admin`; a section leaving a branching tower (on two
/// routes) made if the country has none.
pub(crate) fn one_model(name: &str, pylons: usize) -> Option<(Cluster, String)> {
    let cluster = Cluster::start(name)?;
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
    let m = model(&url, "CH");
    if !m.sections.values().any(|r| r.len() > 1) {
        let mut s = Session::open_on(Box::new(net.store("CH").unwrap()), "CH").unwrap();
        let line = s.line().clone();
        // A tower on two routes, a section of each through it: the new
        // section from route 1's neighbour through the tower to route 2's.
        let (tower, (a, b)) = m
            .structures
            .iter()
            .filter(|(_, (r, _))| r.len() > 1)
            .find_map(|(id, (r, _))| {
                let through = |route: &str| {
                    line.sections.iter().find_map(|x| {
                        let k = x.points.iter().position(|p| p.structure == *id)?;
                        (m.sections[&x.id] == [route.to_owned()]).then_some(())?;
                        let n = if k > 0 { k - 1 } else { k + 1 };
                        let q = x.points.get(n)?;
                        (m.structures[&q.structure].0 == [route.to_owned()])
                            .then(|| (x.clone(), k, q.clone()))
                    })
                };
                Some((id.clone(), (through(&r[0])?, through(&r[1])?)))
            })
            .expect("a tower shared by two routes in the synthetic country");
        let mut x = a.0.clone();
        x.id = format!("{}-{}", a.0.id, tower);
        x.points = vec![a.2.clone(), a.0.points[a.1].clone(), b.2.clone()];
        s.apply(
            "admin",
            Command::Put {
                kind: Kind::Section,
                id: x.id.clone(),
                value: serde_json::to_value(&x).unwrap(),
                ord: None,
            },
        )
        .unwrap();
    }
    drop(net);
    cluster.wait_for_locks_gone("net");
    Some((cluster, url))
}

#[test]
fn routes_decide_rights_and_protection_on_the_server() {
    let Some((_cluster, url)) = one_model("routes", 400) else {
        return;
    };
    let code = "CH".to_owned();
    let m = model(&url, &code);
    let (shared, on) = m
        .sections
        .iter()
        .find(|(_, r)| r.len() > 1)
        .map(|(s, r)| (s.clone(), r.clone()))
        .expect("a section on two routes");
    let (r1, r2) = (on[0].clone(), on[1].clone());
    assert!(m.routes.contains(&r1) && m.routes.contains(&r2));
    let only = |r: &str| {
        m.structures
            .iter()
            .find(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap()
    };
    let (s1, p1) = only(&r1);
    let (s2, p2) = only(&r2);
    let net = Network::connect(&url).unwrap();
    // rita: designer of route 1 only; lena: its route admin (given under
    // the old name, taken as route_admin).
    add_user(&net, "rita", "designer", route_scope(&r1));
    add_user(&net, "lena", "line_admin", route_scope(&r1));
    add_user(&net, "max", "designer", Scope::line(&code));
    assert!(
        net.rights()
            .unwrap()
            .assignments
            .iter()
            .any(|a| a.role.as_deref() == Some("route_admin")
                && a.subject == Subject::User("lena".into()))
    );
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let join = |who: &str| {
        let j = join_network(
            &server.invitation_for(who),
            who,
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap();
        pump(&j, &mut Vec::new(), |m| matches!(m, ServerMsg::Network(_)));
        j
    };
    let mut next = 0u64;
    let mut ask = |j: &crate::client::Joined, op: Op| -> Result<String, String> {
        next += 1;
        let id = next;
        j.link
            .send(ClientMsg::RequestOn {
                id,
                model: code.clone(),
                op,
                line: "main".into(),
            })
            .unwrap();
        let got = pump(
            j,
            &mut Vec::new(),
            |x| matches!(x, ServerMsg::Response { id: i, .. } if *i == id),
        );
        match got.last() {
            Some(ServerMsg::Response { result, .. }) => result.clone(),
            other => Err(format!("no answer: {other:?}")),
        }
    };
    let rita = join("rita");
    let admin_j = join("admin");
    // A designer of route 1: its structures, not route 2's (hidden: not
    // named).
    ask(&rita, moved(&s1, [p1[0] + 0.5, p1[1], p1[2]])).unwrap();
    let e = ask(&rita, moved(&s2, [p2[0] + 0.5, p2[1], p2[2]])).unwrap_err();
    assert!(!e.contains(&s2) && !e.contains(&r2), "{e}");
    // A section on both routes: edit on each needed.
    let e = ask(&rita, wind(&shared, 1.1)).unwrap_err();
    assert!(e.contains("may not edit") || e.contains("no access"), "{e}");
    give(&url, "rita", "designer", route_scope(&r2));
    // (The server takes the rights before its next job; rita let go and
    // joining again.)
    drop(rita);
    let rita = join("rita");
    ask(&rita, wind(&shared, 1.1)).unwrap();
    ask(&rita, wind(&shared, 1.0)).unwrap();
    // Route 1 protected — not by rita (no lock on the route whole), by
    // lena (its route admin) or a network admin.
    let protect = |who: &str, on: bool| {
        admin(
            &url,
            who,
            R::SetRoute {
                route: r1.clone(),
                owner_group: None,
                built: None,
                protected: Some(on),
            },
        )
    };
    let e = protect("rita", true).unwrap_err();
    assert!(e.contains("lock on the route whole"), "{e}");
    protect("lena", true).unwrap();
    // rita's edits of route 1 refused, route 2's not; the section on both
    // refused (it is on route 1).
    let e = ask(&rita, moved(&s1, [p1[0], p1[1], p1[2]])).unwrap_err();
    assert!(e.contains(&format!("route {r1} is protected")), "{e}");
    let e = ask(&rita, wind(&shared, 1.1)).unwrap_err();
    assert!(e.contains("protected"), "{e}");
    ask(&rita, moved(&s2, [p2[0] + 0.5, p2[1], p2[2]])).unwrap();
    // max, a designer of the whole line (not a route admin): route 1's
    // objects refused, and the model's settings (every route's results
    // may change) too.
    let max = join("max");
    let e = ask(&max, moved(&s1, [p1[0], p1[1], p1[2]])).unwrap_err();
    assert!(e.contains(&format!("route {r1} is protected")), "{e}");
    let e = ask(
        &max,
        Op::SetSetting {
            key: "bench".into(),
            value: Some("1".into()),
        },
    )
    .unwrap_err();
    assert!(e.contains(&format!("route {r1} is protected")), "{e}");
    // The network admin (route admin of every route) and lena change it.
    ask(&admin_j, moved(&s1, [p1[0], p1[1], p1[2]])).unwrap();
    let lena = join("lena");
    ask(&lena, moved(&s1, [p1[0] + 0.2, p1[1], p1[2]])).unwrap();
    // Built: the same rule; the owner group set by its route admin only.
    admin(
        &url,
        "admin",
        R::AddGroup {
            name: "east".into(),
            note: String::new(),
        },
    )
    .unwrap();
    let set_group = |who: &str| {
        admin(
            &url,
            who,
            R::SetRoute {
                route: r1.clone(),
                owner_group: Some("east".into()),
                built: Some(true),
                protected: Some(false),
            },
        )
    };
    assert!(set_group("rita").is_err());
    set_group("lena").unwrap();
    let rights = Network::connect(&url).unwrap().rights().unwrap();
    let st = &rights.routes[&r1];
    assert!(st.built && !st.protected && st.owner_group.as_deref() == Some("east"));
    assert_eq!(st.line, code);
    let e = ask(&rita, moved(&s1, [p1[0], p1[1], p1[2]])).unwrap_err();
    assert!(e.contains(&format!("route {r1} is built")), "{e}");
    // Nothing kept of a refused command; every refusal audited.
    let net = Network::connect(&url).unwrap();
    let audit = net.audit_rows().unwrap();
    assert!(
        audit
            .iter()
            .filter(|r| r[2] == "refused" && r[4].contains("is built"))
            .count()
            >= 1
    );
    assert!(
        audit
            .iter()
            .any(|r| r[2] == "rights.set_route" && r[3] == format!("route:{r1}"))
    );
    // A route unknown, a group unknown: refused.
    let e = admin(
        &url,
        "admin",
        R::SetRoute {
            route: "no-such-route".into(),
            owner_group: None,
            built: Some(true),
            protected: None,
        },
    )
    .unwrap_err();
    assert!(e.contains("no route"), "{e}");
    drop((rita, lena, max, admin_j));
    server.stop();
}

/// C3 (decided 2026-12-10, question 6): a route parameter locked for the
/// network by a network admin — a designer's route may carry its own set
/// differing on unlocked parameters only; a network admin's change passes;
/// only network admins lock.
#[test]
fn a_locked_parameter_keeps_routes_to_the_models() {
    let Some((_cluster, url)) = one_model("locks", 400) else {
        return;
    };
    let code = "CH".to_owned();
    let net = Network::connect(&url).unwrap();
    let s = Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
    let line = s.line().clone();
    drop(s);
    let r1 = line.routes[0].clone();
    add_user(&net, "rita", "designer", route_scope(&r1.id));
    drop(net);
    let e = admin(
        &url,
        "rita",
        R::LockParameter {
            name: "solver".into(),
            locked: true,
        },
    )
    .unwrap_err();
    assert!(e.contains("network admin"), "{e}");
    let e = admin(
        &url,
        "admin",
        R::LockParameter {
            name: "no such".into(),
            locked: true,
        },
    )
    .unwrap_err();
    assert!(e.contains("no route parameter"), "{e}");
    admin(
        &url,
        "admin",
        R::LockParameter {
            name: "solver".into(),
            locked: true,
        },
    )
    .unwrap();
    let rights = Network::connect(&url).unwrap().rights().unwrap();
    assert!(rights.locked_parameters.contains("solver"));
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let join = |who: &str| {
        let j = join_network(
            &server.invitation_for(who),
            who,
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap();
        pump(&j, &mut Vec::new(), |m| matches!(m, ServerMsg::Network(_)));
        j
    };
    let mut next = 0u64;
    let mut ask = |j: &crate::client::Joined, op: Op| -> Result<String, String> {
        next += 1;
        let id = next;
        j.link
            .send(ClientMsg::RequestOn {
                id,
                model: code.clone(),
                op,
                line: "main".into(),
            })
            .unwrap();
        let got = pump(
            j,
            &mut Vec::new(),
            |x| matches!(x, ServerMsg::Response { id: i, .. } if *i == id),
        );
        match got.last() {
            Some(ServerMsg::Response { result, .. }) => result.clone(),
            other => Err(format!("no answer: {other:?}")),
        }
    };
    let put = |p: ohl_line::parameters::Parameters| {
        let mut r = r1.clone();
        r.parameters = Some(p);
        Op::Do {
            command: Command::Put {
                kind: Kind::Route,
                id: r.id.clone(),
                value: serde_json::to_value(&r).unwrap(),
                ord: None,
            },
        }
    };
    let rita = join("rita");
    let admin_j = join("admin");
    // Differing on the defaults (unlocked): passes.
    let mut p = line.parameters();
    p.defaults.insulator_stiffness *= 0.5;
    ask(&rita, put(p.clone())).unwrap();
    // On the calculation options (locked): refused, by name.
    let mut q = p.clone();
    q.solver.blocks = match q.solver.blocks {
        ohl_line::InTheBlocks::Sheaves => ohl_line::InTheBlocks::EqualH,
        _ => ohl_line::InTheBlocks::Sheaves,
    };
    let e = ask(&rita, put(q.clone())).unwrap_err();
    assert!(
        e.contains("Calculation options") && e.contains("locked"),
        "{e}"
    );
    // A network admin's change passes.
    ask(&admin_j, put(q.clone())).unwrap();
    // Question 13 (decided 2026-12-10): the model's locked parameter
    // changed by a network admin — the routes whose own set carries
    // another value follow in the same command (r2: the model's solver
    // before), those already at it stay (r1).
    let r2 = line.routes[1].clone();
    let mut own2 = line.parameters();
    own2.defaults.insulator_stiffness *= 0.25;
    let mut route2 = r2.clone();
    route2.parameters = Some(own2.clone());
    ask(
        &admin_j,
        Op::Do {
            command: Command::Put {
                kind: Kind::Route,
                id: r2.id.clone(),
                value: serde_json::to_value(&route2).unwrap(),
                ord: None,
            },
        },
    )
    .unwrap();
    ask(
        &admin_j,
        Op::Do {
            command: Command::Put {
                kind: Kind::Meta,
                id: "solver".into(),
                value: serde_json::json!({ "solver": q.solver }),
                ord: None,
            },
        },
    )
    .unwrap();
    drop((rita, admin_j));
    server.stop();
    let net = Network::connect(&url).unwrap();
    let s = Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
    let after = s.line();
    assert_eq!(after.solver, q.solver);
    let own = |id: &str| {
        after
            .routes
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.parameters.clone())
            .unwrap()
    };
    assert_eq!(own(&r2.id).solver, q.solver, "r2 followed the model");
    assert_eq!(
        own(&r2.id).defaults,
        own2.defaults,
        "its other parameters kept"
    );
    assert_eq!(own(&r1.id), q, "r1 already at it");
    // One entry: the settings row and the route together.
    let log = s.log().unwrap();
    let last = log.last().unwrap();
    assert!(
        last.objects.contains(&(Kind::Route, r2.id.clone()))
            && last.objects.contains(&(Kind::Meta, "solver".to_owned())),
        "{last:?}"
    );
}

/// Question 12 (decided 2026-12-10): `ohl network init` locks the library
/// kinds a computation reads on a new network; an existing network is
/// refused (its kinds never locked silently) and its unlocked ones listed.
#[test]
fn a_new_network_locks_the_computations_kinds() {
    let Some((cluster, url)) = one_model("init", 400) else {
        return;
    };
    // An existing network: refused, nothing locked, every kind listed.
    let e = Network::init(&url, "admin").err().unwrap().to_string();
    assert!(e.contains("already"), "{e}");
    let net = Network::connect(&url).unwrap();
    assert_eq!(
        net.unenforced_kinds().unwrap().len(),
        ohl_session::country::ENFORCED_KINDS.len()
    );
    // A new network on an empty database: every such kind locked.
    cluster.create_db("fresh");
    let empty = cluster.url("fresh");
    let (net, locked) = Network::init(&empty, "admin").unwrap();
    assert_eq!(locked.len(), ohl_session::country::ENFORCED_KINDS.len());
    assert!(net.unenforced_kinds().unwrap().is_empty());
    let state = net.library_state().unwrap();
    assert!(state.locked("cables", "any.ohlw") && !state.locked("costs", "any.ohlcost"));
    assert!(
        net.audit_rows()
            .unwrap()
            .iter()
            .any(|r| r[2] == "init" && r[4].contains("cables"))
    );
}
