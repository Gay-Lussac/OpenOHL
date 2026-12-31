// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The admin messages 8 (2026-12-27; a route's own library pins) on a
//! network's server, on a throwaway PostgreSQL cluster: a route takes a
//! release of its own and the line's again, planned first; who may not see
//! the route is refused in the same words as for one that is not there; who
//! may not change the line's library is told so and changes nothing, taking
//! a route back to the line's library among it; a tower's other routes go
//! out of date too. Without PostgreSQL's binaries the tests say so and pass.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use ohl_session::rights::{HIDDEN_REFUSAL, RightsCommand, Scope, Subject};
use ohl_store_pg::Network;
use ohl_store_pg::library::LibraryCommand as L;

use crate::admin::{
    AdminAsk, AdminReply, AuditFilter, LibraryPage, LinePins, PinsView, RoutePinsView,
};
use crate::client::{Incoming, Joined, NetJoin, join_network};
use crate::library_tests::{DRAKE, wires};
use crate::network_tests::{add_user, local, net_options};
use crate::routes_tests::{model, one_model};
use crate::server::Server;
use crate::{ClientMsg, Op, ServerMsg};

fn ask(j: &mut Joined, ask: AdminAsk) -> Result<AdminReply, String> {
    let id = j.link.admin(ask).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT, "no answer to {id}");
        match j.link.recv_timeout(Duration::from_millis(20)) {
            Some(Incoming::Msg(ServerMsg::Admin { id: i, result })) if i == id => return result,
            Some(Incoming::Closed(why)) => panic!("closed: {why}"),
            _ => {}
        }
    }
}

fn join(server: &Server, user: &str) -> Joined {
    join_network(
        &server.invitation_for(user),
        user,
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap_or_else(|e| panic!("{user}: {e}"))
}

fn pins(p: &[(&str, &str)]) -> BTreeMap<String, String> {
    (p.iter())
        .map(|(k, r)| ((*k).to_owned(), (*r).to_owned()))
        .collect()
}

fn plan(
    j: &mut Joined,
    line: &str,
    route: &str,
    p: &[(&str, &str)],
) -> Result<RoutePinsView, String> {
    let q = AdminAsk::RoutePinsPlan {
        line: line.into(),
        route: route.into(),
        pins: pins(p),
    };
    ask(j, q).map(|r| match r {
        AdminReply::RoutePins(v) => *v,
        other => panic!("{other:?}"),
    })
}

fn update(
    j: &mut Joined,
    line: &str,
    route: &str,
    p: &[(&str, &str)],
) -> Result<AdminReply, String> {
    let q = AdminAsk::UpdateRoutePins {
        line: line.into(),
        route: route.into(),
        pins: pins(p),
    };
    ask(j, q)
}

fn page(j: &mut Joined) -> LibraryPage {
    match ask(j, AdminAsk::LibraryPage) {
        Ok(AdminReply::LibraryPage(p)) => *p,
        other => panic!("{other:?}"),
    }
}

fn release(net: &Network, tag: &str, text: String) {
    for c in [
        L::PutFile {
            kind: "cables".into(),
            file: "acsr.ohlw".into(),
            text,
            emergency: true,
        },
        L::Release {
            kind: "cables".into(),
            tag: tag.into(),
            notes: String::new(),
        },
    ] {
        net.library_command("admin", &c)
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn a_routes_own_pins_from_the_admin_messages() {
    // Every route of the country in one model.
    let Some((_cluster, url)) = one_model("adminpins", 240) else {
        return;
    };
    let net = Network::connect(&url).unwrap();
    let line = "CH".to_owned();
    let routes = model(&url, &line).routes;
    assert!(routes.len() > 2, "{routes:?}");
    let route_scope = |r: &str| Scope {
        route: Some(r.to_owned()),
        ..Scope::line(&line)
    };
    release(&net, "P0", wires("1.108 in", "1.108 in", 0));
    add_user(&net, "vic", "viewer", Scope::line(&line));
    add_user(&net, "lena", "line_admin", Scope::line(&line));
    add_user(&net, "rita", "line_admin", route_scope(&routes[0]));
    // As Lena, but for the wires of that line.
    add_user(&net, "dora", "line_admin", Scope::line(&line));
    net.rights_command(
        "admin",
        &RightsCommand::Assign {
            subject: Subject::User("dora".into()),
            role: None,
            deny: true,
            scope: Scope {
                library_kind: Some("cables".into()),
                ..Scope::line(&line)
            },
            note: String::new(),
        },
    )
    .unwrap();
    let server = Server::start_network(local("admin-pins"), net_options(&url)).unwrap();
    let mut admin = join(&server, "admin");
    let mut lena = join(&server, "lena");
    let mut rita = join(&server, "rita");
    let mut dora = join(&server, "dora");
    let mut vic = join(&server, "vic");
    let compare = |step: &str| {
        server
            .probe(crate::network::Probe::Compare(line.clone()))
            .unwrap_or_else(|e| panic!("{step}: {e}"));
    };
    ask(
        &mut admin,
        AdminAsk::UpdatePins {
            line: line.clone(),
            kinds: vec!["cables".into()],
        },
    )
    .unwrap();
    release(&net, "P1", wires("1.109 in", "1.108 in", 0));
    release(&net, "P2", wires("1.110 in", "1.108 in", 0));
    let own = |r: &str| net.route_pins(&line).unwrap().get(r).cloned();

    // A route on a shared tower: its other routes are touched.
    let shared = match ask(&mut admin, AdminAsk::SharedTowers) {
        Ok(AdminReply::SharedTowers(s)) => s,
        other => panic!("{other:?}"),
    };
    let r1 = (shared.rows.iter().find(|r| r.model == line))
        .map_or(routes[0].clone(), |r| r.routes[0].id.clone());

    // As it is, and what may be taken; nothing asked, nothing moves.
    let v = plan(&mut lena, &line, &r1, &[]).unwrap();
    let cables = v.kinds.iter().find(|k| k.kind == "cables").unwrap();
    assert_eq!(cables.line.as_deref(), Some("P0"));
    assert_eq!(cables.own, None);
    assert_eq!(cables.releases, ["P2", "P1", "P0"]);
    assert!(!v.moves && v.refusal.is_none() && v.plan.is_empty());
    assert_eq!(v.kinds.len(), 3, "{:?}", v.kinds);
    assert!(update(&mut lena, &line, &r1, &[]).is_err());

    // An older release than the latest, chosen by name.
    let v = plan(&mut lena, &line, &r1, &[("cables", "P1")]).unwrap();
    assert!(v.moves && v.refusal.is_none(), "{v:?}");
    let k = &v.plan[0];
    assert_eq!((k.from.as_deref(), &k.to[..]), (Some("P0"), "P1"));
    assert_eq!(k.used_changed, [DRAKE]);
    assert!(k.stale_routes.contains(&r1));
    // Every route of a tower a changed section stands on is told.
    let line_now =
        ohl_session::Session::open_on(Box::new(net.store(&line).unwrap()), &line).unwrap();
    let on: BTreeSet<String> = (line_now.line().sections.iter())
        .filter(|s| s.cable == DRAKE)
        .flat_map(|s| s.points.iter().map(|p| p.structure.clone()))
        .collect();
    let mut beside = 0;
    for s in (shared.rows.iter()).filter(|s| s.model == line && on.contains(&s.id)) {
        let of: Vec<&String> = s.routes.iter().map(|r| &r.id).collect();
        if of.contains(&&r1)
            && v.shared
                .iter()
                .any(|u| u.routes.iter().any(|r| of.contains(&r)))
        {
            beside += 1;
            for r in of {
                assert!(k.stale_routes.contains(r), "{r} of {}: {k:?}", s.id);
            }
        }
    }
    if shared.rows.iter().any(|r| r.model == line) {
        assert!(beside > 0, "no shared tower told: {v:?}");
    }
    // A long list is cut, and its whole count told.
    let most = crate::admin::SHARED_USES_MAX;
    assert_eq!(v.shared.len(), v.shared_total.min(most));
    assert_eq!(own(&r1), None, "a plan changes nothing");

    // Who may not see the route: the same words as for one not there.
    for r in [routes.iter().find(|r| **r != routes[0]).unwrap(), "R-none"] {
        assert_eq!(
            plan(&mut rita, &line, r, &[]).unwrap_err(),
            HIDDEN_REFUSAL,
            "{r}"
        );
        assert_eq!(
            update(&mut rita, &line, r, &[("cables", "P1")]).unwrap_err(),
            HIDDEN_REFUSAL,
            "{r}"
        );
    }
    assert_eq!(
        plan(&mut rita, "no-line", &routes[0], &[]).unwrap_err(),
        HIDDEN_REFUSAL
    );
    // A route's admin sees it, and is told they may not (as today: who may
    // change the line's library files); no route they may not see is named.
    let v = plan(&mut rita, &line, &routes[0], &[("cables", "P1")]).unwrap();
    assert!(v.moves && v.refusal.is_some(), "{v:?}");
    assert!(v.plan[0].stale_routes.iter().all(|r| *r == routes[0]));
    assert!(v.shared.is_empty(), "{:?}", v.shared);
    assert!(update(&mut rita, &line, &routes[0], &[("cables", "P1")]).is_err());
    // A viewer opens no admin app; nobody asks on another's behalf.
    assert!(plan(&mut vic, &line, &r1, &[]).is_err());
    assert!(update(&mut vic, &line, &r1, &[("cables", "P1")]).is_err());
    // Not a kind of a route's, not a release.
    let e = plan(&mut lena, &line, &r1, &[("weather", "P1")]).unwrap_err();
    assert!(e.contains("a route pins only"), "{e}");
    let v = plan(&mut lena, &line, &r1, &[("cables", "P9")]).unwrap();
    assert!(!v.moves && v.plan[0].refused.is_some(), "{v:?}");
    assert!(update(&mut lena, &line, &r1, &[("cables", "P9")]).is_err());
    assert!(plan(&mut lena, &line, &r1, &[("cables", &"P".repeat(300))]).is_err());
    assert_eq!(own(&r1), None, "none of these changed anything");

    // Taken; listed on the page, two routes pinned alike together.
    update(&mut lena, &line, &r1, &[("cables", "P1")]).unwrap();
    compare("route 1 on P1");
    assert_eq!(own(&r1).unwrap()["cables"], "P1");
    let r2 = routes.iter().find(|r| **r != r1).unwrap().clone();
    update(&mut lena, &line, &r2, &[("cables", "P1")]).unwrap();
    let of_line =
        |p: LibraryPage| -> LinePins { p.lines.into_iter().find(|l| l.line == line).unwrap() };
    let l = of_line(page(&mut admin));
    assert_eq!(l.routes.len(), 1, "{:?}", l.routes);
    let both: BTreeSet<&String> = l.routes[0].routes.iter().collect();
    assert_eq!(both, BTreeSet::from([&r1, &r2]));
    let k = &l.routes[0].kinds[0];
    assert_eq!((k.pinned.as_deref(), k.behind), (Some("P1"), 1));
    // Rita is told of her own route only.
    let theirs = of_line(page(&mut rita));
    for r in theirs.routes.iter().flat_map(|r| &r.routes) {
        assert_eq!(*r, routes[0]);
    }
    // The audit holds who, what and on which route.
    let filter = AuditFilter {
        action: "admin.update_route_pins".into(),
        ..AuditFilter::default()
    };
    let audit = ask(
        &mut admin,
        AdminAsk::Audit {
            filter,
            before: None,
            limit: 0,
        },
    );
    let Ok(AdminReply::Audit(a)) = audit else {
        panic!("{audit:?}");
    };
    assert_eq!(a.total, 2, "{a:?}");
    assert!(a.rows[1].user == "lena" && a.rows[1].target.contains(&r1));

    // Who is denied the line's wires is told nothing of them, and takes no
    // route back to the line's: that removes an entry.
    let v = plan(&mut dora, &line, &r1, &[]).unwrap();
    assert!(v.kinds.iter().all(|k| k.kind != "cables"), "{v:?}");
    assert_eq!(
        plan(&mut dora, &line, &r1, &[("cables", "")]).unwrap_err(),
        HIDDEN_REFUSAL
    );
    assert!(of_line(page(&mut dora)).routes.is_empty());
    for (n, j) in [&dora, &vic].into_iter().enumerate() {
        let back = Op::UpdateLibraryPins {
            kinds: vec!["cables".into()],
            release: Some("P0".into()),
            route: Some(r1.clone()),
        };
        op(j, 900 + n as u64, &line, back).unwrap_err();
    }
    assert_eq!(own(&r1).unwrap()["cables"], "P1");

    // The line on P1 itself: route 1 stays pinned to it, no entry left;
    // taking the line's again moves the pin alone — by who may edit the
    // line's wires only.
    release(&net, "P1b", wires("1.109 in", "1.108 in", 1));
    ask(
        &mut admin,
        AdminAsk::UpdatePins {
            line: line.clone(),
            kinds: vec!["cables".into()],
        },
    )
    .unwrap();
    compare("the line on P1b");
    let v = plan(&mut lena, &line, &r1, &[("cables", "")]).unwrap();
    assert!(v.moves && v.refusal.is_none(), "{v:?}");
    assert!(v.plan[0].used_changed.is_empty() && v.plan[0].stale_routes.is_empty());
    update(&mut lena, &line, &r1, &[("cables", "")]).unwrap();
    compare("route 1 on the line's");
    assert_eq!(own(&r1), None);
    let v = plan(&mut lena, &line, &r1, &[("cables", "")]).unwrap();
    assert!(!v.moves, "the line's already: {v:?}");
    drop((admin, lena, rita, dora, vic));
    server.stop();
}

/// `op` asked by `j` on the main branch of `line`, as a designer's program
/// does.
fn op(j: &Joined, id: u64, line: &str, op: Op) -> Result<String, String> {
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: line.into(),
            op,
            line: "main".into(),
        })
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < crate::tests::WAIT);
        if let Some(Incoming::Msg(ServerMsg::Response { id: i, result })) =
            j.link.recv_timeout(Duration::from_millis(20))
            && i == id
        {
            return result;
        }
    }
}

/// What Update library pins of a whole line would do, and why it does
/// nothing, name no library file or entry the rights hide from who asks:
/// in the admin messages and in the operation itself; a route hidden is one
/// that is not there.
#[test]
fn a_lines_plan_names_nothing_hidden() {
    let Some((_cluster, url)) = one_model("adminlinepins", 240) else {
        return;
    };
    let net = Network::connect(&url).unwrap();
    let line = "CH".to_owned();
    let routes = model(&url, &line).routes;
    let wires_of = |line: &str| Scope {
        library_kind: Some("cables".into()),
        ..Scope::line(line)
    };
    release(&net, "P0", wires("1.108 in", "1.108 in", 0));
    for who in ["lena", "dora", "edda"] {
        add_user(&net, who, "line_admin", Scope::line(&line));
    }
    let on_route = Scope {
        route: Some(routes[0].clone()),
        ..Scope::line(&line)
    };
    add_user(&net, "rita", "line_admin", on_route);
    // Dora sees none of the line's wires, Edda all but one.
    let one = Scope {
        library_file: Some("acsr.ohlw".into()),
        library_entry: Some(DRAKE.into()),
        ..wires_of(&line)
    };
    for (who, scope) in [("dora", wires_of(&line)), ("edda", one)] {
        let deny = RightsCommand::Assign {
            subject: Subject::User(who.into()),
            role: None,
            deny: true,
            scope,
            note: String::new(),
        };
        net.rights_command("admin", &deny).unwrap();
    }
    let server = Server::start_network(local("admin-line-pins"), net_options(&url)).unwrap();
    let [mut admin, mut lena, mut dora, mut edda, rita] =
        ["admin", "lena", "dora", "edda", "rita"].map(|u| join(&server, u));
    let whole = |j: &mut Joined| -> PinsView {
        let q = AdminAsk::PinsPlan {
            line: line.clone(),
            kinds: Vec::new(),
        };
        match ask(j, q) {
            Ok(AdminReply::Pins(p)) => *p,
            other => panic!("{other:?}"),
        }
    };
    let update = AdminAsk::UpdatePins {
        line: line.clone(),
        kinds: Vec::new(),
    };
    ask(&mut admin, update.clone()).unwrap();
    release(&net, "P1", wires("1.109 in", "1.108 in", 0));

    // The entry changed, told to who sees it only; its file, not to who
    // sees no wires.
    let v = whole(&mut lena);
    let k = v.kinds.iter().find(|k| k.kind == "cables").unwrap();
    assert!(v.moves && k.changed == [DRAKE] && k.used_changed == [DRAKE]);
    let v = whole(&mut edda);
    let k = v.kinds.iter().find(|k| k.kind == "cables").unwrap();
    assert!(v.moves && k.changed.is_empty() && k.used_changed.is_empty());
    assert!(!format!("{v:?}").contains(DRAKE), "{v:?}");
    let v = whole(&mut dora);
    assert!(v.moves && v.refusal.is_some(), "{v:?}");
    assert!(v.kinds.iter().all(|k| k.kind != "cables"), "{v:?}");
    let named = |t: &str| t.contains(DRAKE) || t.contains("acsr") || t.contains("cables");
    assert!(!named(&format!("{v:?}")), "{v:?}");
    // Refused: in the same words; the audit has the file.
    let e = ask(&mut dora, update.clone()).unwrap_err();
    assert!(e.contains("may not change every library file"), "{e}");
    assert!(!named(&e), "{e}");
    let pins_op = |route: Option<&str>| Op::UpdateLibraryPins {
        kinds: vec!["cables".into()],
        release: None,
        route: route.map(str::to_owned),
    };
    let e = op(&dora, 901, &line, pins_op(None)).unwrap_err();
    assert!(!named(&e), "{e}");
    let audit = crate::on_branch_tests::audited(&url, "dora", "refused");
    assert!(
        (audit.iter()).any(|(_, why)| why.contains("cables/acsr.ohlw")),
        "{audit:?}"
    );

    // Nothing left to move, an entry in use withdrawn: named to who sees it.
    ask(&mut admin, update).unwrap();
    let withdraw = L::WithdrawEntry {
        kind: "cables".into(),
        file: "acsr.ohlw".into(),
        entry: DRAKE.into(),
        note: String::new(),
    };
    net.library_command("admin", &withdraw).unwrap();
    let (a, b, c) = (whole(&mut lena), whole(&mut edda), whole(&mut dora));
    assert!(!a.moves && a.text.contains(DRAKE), "{}", a.text);
    assert!(!format!("{b:?}").contains(DRAKE), "{b:?}");
    assert!(!named(&format!("{c:?}")), "{c:?}");
    let said = |j: &Joined, id: u64| op(j, id, &line, pins_op(None)).unwrap_err();
    assert!(said(&lena, 902).contains(DRAKE));
    let (b, c) = (said(&edda, 903), said(&dora, 904));
    assert!(b.contains("nothing to update") && !b.contains(DRAKE), "{b}");
    assert!(c.contains("nothing to update") && !named(&c), "{c}");

    // A route Rita may not see: the words for one that is not there.
    let hidden = routes.iter().find(|r| **r != routes[0]).unwrap();
    let [a, b] = [(905, &hidden[..]), (906, "R-none")]
        .map(|(id, r)| op(&rita, id, &line, pins_op(Some(r))).unwrap_err());
    assert_eq!(a, b);
    assert!(a.contains(HIDDEN_REFUSAL), "{a}");
    drop((admin, lena, dora, edda, rita));
    server.stop();
}

/// Routes whose pinned entries went (the pins stayed): listed to who may
/// see them, told to who works on one among its marks, and all put back by
/// one route's own pins asked for again; a release alike the line's is
/// never a loss.
#[test]
fn entries_lost_are_listed_and_put_back() {
    let Some((_cluster, url)) = one_model("adminlost", 240) else {
        return;
    };
    let net = Network::connect(&url).unwrap();
    let line = "CH".to_owned();
    let routes = model(&url, &line).routes;
    let [r1, r2, r3] = [0, 1, 2].map(|k| routes[k].clone());
    release(&net, "P0", wires("1.108 in", "1.108 in", 0));
    add_user(&net, "vic", "viewer", Scope::line(&line));
    add_user(&net, "vera", "viewer", Scope::line(&line));
    add_user(&net, "dora", "line_admin", Scope::line(&line));
    let of_r1 = Scope {
        route: Some(r1.clone()),
        ..Scope::line(&line)
    };
    add_user(&net, "rita", "line_admin", of_r1);
    let deny = RightsCommand::Assign {
        subject: Subject::User("dora".into()),
        role: None,
        deny: true,
        scope: Scope {
            library_kind: Some("cables".into()),
            ..Scope::line(&line)
        },
        note: String::new(),
    };
    net.rights_command("admin", &deny).unwrap();
    let open =
        || ohl_session::Session::open_on(Box::new(net.store(&line).unwrap()), &line).unwrap();
    let entries = || open().route_library_entries();
    {
        let server = Server::start_network(local("admin-lost1"), net_options(&url)).unwrap();
        let mut admin = join(&server, "admin");
        let of_line = AdminAsk::UpdatePins {
            line: line.clone(),
            kinds: vec!["cables".into()],
        };
        ask(&mut admin, of_line).unwrap();
        release(&net, "P1", wires("1.120 in", "1.108 in", 0));
        release(&net, "P2", wires("1.108 in", "1.108 in", 0));
        for (r, tag) in [(&r1, "P1"), (&r2, "P1"), (&r3, "P2")] {
            update(&mut admin, &line, r, &[("cables", tag)]).unwrap();
        }
        assert!(
            page(&mut admin).lines[0]
                .routes
                .iter()
                .all(|g| !g.kinds[0].missing)
        );
        drop(admin);
        server.stop();
    }
    // The entries go as an older program let them go: the pins stay.
    let held = entries();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].routes, [r1.clone(), r2.clone()]);
    {
        let writer = Network::connect_writer(&url).unwrap();
        let mut s =
            ohl_session::Session::open_on(Box::new(writer.store(&line).unwrap()), &line).unwrap();
        for r in s.stale_routes().unwrap().into_keys().collect::<Vec<_>>() {
            s.clear_stale("admin", &r).unwrap();
        }
        let gone = [(held[0].id(), None)];
        s.library_pins_update_with("admin", &[], &gone, &BTreeMap::new(), "lost")
            .unwrap();
    }
    let server = Server::start_network(local("admin-lost2"), net_options(&url)).unwrap();
    let [mut admin, mut vic, mut dora, mut rita] =
        ["admin", "vic", "dora", "rita"].map(|u| join(&server, u));
    let missing = |p: LibraryPage| -> Vec<(Vec<String>, String, bool)> {
        (p.lines.into_iter().flat_map(|l| l.routes))
            .flat_map(|g| {
                let routes = g.routes;
                (g.kinds.into_iter())
                    .map(move |k| (routes.clone(), k.pinned.unwrap_or_default(), k.missing))
            })
            .collect()
    };
    let all = [
        (vec![r1.clone(), r2.clone()], "P1".to_owned(), true),
        (vec![r3.clone()], "P2".to_owned(), false),
    ];
    assert_eq!(missing(page(&mut admin)), all);
    assert_eq!(
        missing(page(&mut rita)),
        [(vec![r1.clone()], "P1".into(), true)]
    );
    // (Dora may not see the line's wires: nothing of their pins.)
    assert_eq!(missing(page(&mut dora)), []);
    let own = |v: RoutePinsView| {
        let k = v.kinds.into_iter().find(|k| k.kind == "cables");
        k.map(|k| (k.own.unwrap_or_default(), k.missing))
    };
    let of = |j: &mut Joined, r: &str| own(plan(j, &line, r, &[]).unwrap());
    assert_eq!(of(&mut admin, &r1), Some(("P1".into(), true)));
    assert_eq!(of(&mut admin, &r3), Some(("P2".into(), false)));
    assert_eq!(of(&mut dora, &r1), None);

    // Who works on such a route is told so, in the words the app knows.
    let dir = crate::tests::temp("admin-lost");
    let on = |route: &str| NetJoin {
        working_set: Some(ohl_session::working_set::WorkingSetSpec {
            name: String::new(),
            model: line.clone(),
            picks: vec![ohl_session::working_set::Pick::Route {
                route: route.into(),
            }],
        }),
        file: Some(dir.join(format!("{route}.ohl"))),
        ..NetJoin::default()
    };
    let told = |j: &Joined| -> BTreeMap<String, ohl_session::shared::Stale> {
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < crate::tests::WAIT, "nothing told");
            if let Some(Incoming::Msg(ServerMsg::OutOfDate { routes, .. })) =
                j.link.recv_timeout(Duration::from_millis(20))
            {
                return routes;
            }
        }
    };
    let works = |who: &str, route: &str| {
        join_network(&server.invitation_for(who), who, &on(route), &mut |_| {}).unwrap()
    };
    let vera = works("vera", &r2);
    let mut marks = told(&vera);
    let lost = crate::lost_entries::taken_from(&mut marks);
    assert_eq!(lost, BTreeMap::from([(r2.clone(), "wires P1".to_owned())]));
    assert!(marks.is_empty(), "{marks:?}");

    // Who may not change the line's library puts nothing back.
    // (Rita is admin of the route only, Dora not of the line's wires; a
    // viewer opens no admin app.)
    for j in [&mut rita, &mut dora, &mut vic] {
        assert!(update(j, &line, &r1, &[("cables", "P1")]).is_err());
    }
    assert!(entries().is_empty());
    // One route asked for: both have theirs again, their results out of
    // date, the pins as they were.
    let pins_were = net.route_pins(&line).unwrap();
    let v = plan(&mut admin, &line, &r1, &[("cables", "P1")]).unwrap();
    assert!(v.moves && v.refusal.is_none(), "{v:?}");
    update(&mut admin, &line, &r1, &[("cables", "P1")]).unwrap();
    assert_eq!(entries(), held);
    assert_eq!(net.route_pins(&line).unwrap(), pins_were);
    let stale = open().stale_routes().unwrap();
    assert!(
        stale.contains_key(&r1) && stale.contains_key(&r2),
        "{stale:?}"
    );
    let last = open()
        .log()
        .unwrap()
        .pop()
        .unwrap()
        .note
        .unwrap_or_default();
    assert!(
        last.contains("entries of other routes that were missing put back"),
        "{last}"
    );
    let mut marks = told(&vera);
    assert!(
        crate::lost_entries::taken_from(&mut marks).is_empty(),
        "{marks:?}"
    );
    assert!(marks.contains_key(&r2), "{marks:?}");
    assert!(missing(page(&mut admin)).iter().all(|(_, _, m)| !m));
    server
        .probe(crate::network::Probe::Compare(line.clone()))
        .unwrap();
    drop((admin, vic, dora, rita, vera));
    server.stop();
}

/// Which pinned routes lack their entries is kept over an edit that touches
/// neither library, routes nor pins, and read again after one that does; on
/// the server, a library file changed there and back tells it each time.
#[test]
fn the_lost_entries_are_read_again_when_they_may_have_changed() {
    let Some((_cluster, url)) = one_model("lostagain", 240) else {
        return;
    };
    let net = Network::connect(&url).unwrap();
    let line = "CH".to_owned();
    let m = model(&url, &line);
    let r1 = m.routes[0].clone();
    let base = wires("1.108 in", "1.108 in", 0);
    let theirs = wires("1.120 in", "1.108 in", 0);
    release(&net, "P0", base.clone());
    release(&net, "P1", theirs.clone());
    {
        let net = Network::connect_writer(&url).unwrap();
        let mut s =
            ohl_session::Session::open_on(Box::new(net.store(&line).unwrap()), &line).unwrap();
        let put = |s: &mut ohl_session::Session, text: &str| {
            s.put_library_file("admin", "cables", "acsr.ohlw", text)
                .unwrap()
        };
        put(&mut s, &base);
        let pin = |r: &str, on: bool| {
            let pins = on.then(|| ("cables".to_owned(), "P1".to_owned()));
            net.set_route_pins(&line, r, &pins.into_iter().collect())
                .unwrap()
        };
        let mut kept = None;
        let mut read = |s: &ohl_session::Session| net.pins_lost_kept(&line, s, &mut kept).unwrap();
        assert!(read(&s).is_empty());
        // A pin.
        pin(&r1, true);
        let lost = read(&s);
        assert_eq!(lost.keys().collect::<Vec<_>>(), [&r1]);
        assert_eq!(*lost, net.pins_lost(&line, &s).unwrap());
        // A tower moved: the same answer, not read again.
        let (id, (_, p)) = m.structures.iter().next().unwrap();
        let to = ohl_session::Command::MoveStructure {
            id: id.clone(),
            position: [p[0] + 0.1, p[1], p[2]],
        };
        s.apply("admin", to).unwrap();
        assert!(std::sync::Arc::ptr_eq(&read(&s), &lost));
        // The line's file as the release has it, and back by an undo.
        put(&mut s, &theirs);
        assert!(read(&s).is_empty());
        s.undo("admin").unwrap();
        assert_eq!(read(&s), lost);
        // An entry of the route's own, and gone.
        let files = |t: &str| vec![("acsr.ohlw".to_owned(), t.to_owned())];
        let own = ohl_session::country::route_entries(
            &[("cables".to_owned(), files(&base))].into(),
            &[(r1.clone(), [("cables".to_owned(), files(&theirs))].into())].into(),
        )
        .unwrap();
        let entry = |s: &mut ohl_session::Session, there: bool| {
            let e: Vec<_> = (own.iter())
                .map(|e| (e.id(), there.then(|| e.clone())))
                .collect();
            s.library_pins_update_with("admin", &[], &e, &BTreeMap::new(), "entries")
                .unwrap();
        };
        entry(&mut s, true);
        assert!(read(&s).is_empty());
        entry(&mut s, false);
        assert_eq!(read(&s), lost);
        // A pinned route not there, then made.
        pin("R-new", true);
        assert_eq!(read(&s), lost);
        let route = ohl_session::Command::Put {
            kind: ohl_session::Kind::Route,
            id: "R-new".into(),
            value: serde_json::json!({"id": "R-new"}),
            ord: None,
        };
        s.apply("admin", route).unwrap();
        assert_eq!(read(&s).len(), 2);
        // The pins taken off.
        pin("R-new", false);
        pin(&r1, false);
        assert!(read(&s).is_empty());
        pin(&r1, true);
    }
    let server = Server::start_network(local("lost-again"), net_options(&url)).unwrap();
    let mut admin = join(&server, "admin");
    let missing = |j: &mut Joined| page(j).lines[0].routes[0].kinds[0].missing;
    assert!(missing(&mut admin));
    let file = |text: &str| Op::PutLibrary {
        kind: "cables".into(),
        name: "acsr.ohlw".into(),
        text: text.into(),
    };
    for (id, (op, there)) in [(file(&theirs), false), (Op::Undo, true)]
        .into_iter()
        .enumerate()
    {
        let id = 900 + id as u64;
        crate::rights_tests::edit_on(&admin, &mut Vec::new(), id, &line, "main", op).unwrap();
        assert_eq!(missing(&mut admin), there);
    }
    drop(admin);
    server.stop();
}

/// On the synthetic country (12 000 pylons), a wire library of 3 000
/// entries and 200 routes (or all there are) pinned to a release of it:
/// what an edit that marks a route out of date holds the server up for, one
/// user working. By hand.
#[test]
#[ignore = "a measure: minutes"]
fn measure_an_edit_with_a_large_library_and_many_pinned_routes() {
    let Some((cluster, url)) = one_model("lost12k", 12_000) else {
        return;
    };
    let line = "CH".to_owned();
    let m = model(&url, &line);
    let base = wires("1.108 in", "1.108 in", 3000);
    let theirs = wires("1.120 in", "1.108 in", 3000);
    let on: Vec<String> = m.routes.iter().take(200).cloned().collect();
    {
        let net = Network::connect(&url).unwrap();
        release(&net, "P0", base.clone());
        release(&net, "P1", theirs.clone());
        let net = Network::connect_writer(&url).unwrap();
        let mut s =
            ohl_session::Session::open_on(Box::new(net.store(&line).unwrap()), &line).unwrap();
        s.put_library_file("admin", "cables", "acsr.ohlw", &base)
            .unwrap();
        let files = |t: &str| vec![("acsr.ohlw".to_owned(), t.to_owned())];
        let own = ohl_session::country::route_entries(
            &[("cables".to_owned(), files(&base))].into(),
            &[(
                on[0].clone(),
                [("cables".to_owned(), files(&theirs))].into(),
            )]
            .into(),
        )
        .unwrap();
        let entries: Vec<_> = (own.into_iter())
            .map(|mut e| {
                e.routes = on.clone();
                (e.id(), Some(e))
            })
            .collect();
        s.library_pins_update_with("admin", &[], &entries, &BTreeMap::new(), "entries")
            .unwrap();
        for r in &on {
            let pins = [("cables".to_owned(), "P1".to_owned())];
            net.set_route_pins(&line, r, &pins.into()).unwrap();
        }
    }
    cluster.wait_for_locks_gone("net");
    let (id, (routes, p)) = (m.structures.iter())
        .find(|(_, (r, _))| r.len() == 2)
        .unwrap();
    let server = Server::start_network(local("lost-12k"), net_options(&url)).unwrap();
    let on_route = NetJoin {
        working_set: Some(ohl_session::working_set::WorkingSetSpec {
            name: String::new(),
            model: line.clone(),
            picks: vec![ohl_session::working_set::Pick::Route {
                route: routes[0].clone(),
            }],
        }),
        file: Some(cluster.scratch().join("one.ohl")),
        ..NetJoin::default()
    };
    let j = join_network(
        &server.invitation_for("admin"),
        "admin",
        &on_route,
        &mut |_| {},
    )
    .unwrap();
    for k in 0..15u32 {
        let to = crate::network_tests::moved(id, [p[0] + 0.01 * f64::from(k + 1), p[1], p[2]]);
        crate::rights_tests::edit_on(&j, &mut Vec::new(), 900 + u64::from(k), &line, "main", to)
            .unwrap();
    }
    let stats: serde_json::Value =
        serde_json::from_str(&server.probe(crate::network::Probe::Stats).unwrap()).unwrap();
    let last = |k: &str, by: f64| {
        let v = stats[k].as_array().unwrap();
        let mut v: Vec<f64> = (v[v.len() - 15..].iter())
            .map(|x| x.as_f64().unwrap() * by)
            .collect();
        v.sort_by(f64::total_cmp);
        format!("{:.1} (largest {:.1}) ms", v[7], v[14])
    };
    println!(
        "{} structures, {} routes, {} pinned, 3 000 wires: the telling {}, the whole edit {}",
        m.structures.len(),
        m.routes.len(),
        on.len(),
        last("told_us", 1e-3),
        last("applied_ms", 1.0)
    );
    drop(j);
    server.stop();
}

#[test]
fn an_older_app_and_server_are_understood() {
    // A line's pins as an older server writes them, and none written where
    // there is nothing to say.
    let old = r#"{"line":"L1","built":false,"kinds":[]}"#;
    let l: LinePins = serde_json::from_str(old).unwrap();
    assert!(l.routes.is_empty() && l.routes_more == 0);
    assert_eq!(serde_json::to_string(&l).unwrap(), old);
    let q: AdminAsk =
        serde_json::from_str(r#"{"ask":"route_pins_plan","line":"L1","route":"R1"}"#).unwrap();
    assert!(matches!(q, AdminAsk::RoutePinsPlan { pins, .. } if pins.is_empty()));
    // Before messages 9 nothing is said of entries missing, and nothing is
    // written of it where there is nothing to say.
    let old = r#"{"kind":"cables","pinned":"P1","latest":"P1","behind":0,"withdrawn_used":[]}"#;
    let k: crate::admin::PinRow = serde_json::from_str(old).unwrap();
    assert!(!k.missing);
    assert_eq!(serde_json::to_string(&k).unwrap(), old);
    let old = r#"{"kind":"cables","line":"P0","own":"P1","releases":["P1","P0"]}"#;
    let k: crate::admin::RoutePinKind = serde_json::from_str(old).unwrap();
    assert!(!k.missing);
    assert_eq!(serde_json::to_string(&k).unwrap(), old);
}

/// On the synthetic country (12 000 pylons): the page, a plan and the pins
/// carried out, ms. By hand.
#[test]
#[ignore = "a measure: minutes"]
fn measure_a_routes_pins_on_the_country() {
    let Some((_cluster, url)) = one_model("adminpins12k", 12_000) else {
        return;
    };
    let net = Network::connect(&url).unwrap();
    let line = "CH".to_owned();
    let (routes, structures) = {
        let m = model(&url, &line);
        (m.routes, m.structures.len())
    };
    release(&net, "P0", wires("1.108 in", "1.108 in", 0));
    let server = Server::start_network(local("admin-pins-12k"), net_options(&url)).unwrap();
    let mut admin = join(&server, "admin");
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    ask(
        &mut admin,
        AdminAsk::UpdatePins {
            line: line.clone(),
            kinds: vec!["cables".into()],
        },
    )
    .unwrap();
    release(&net, "P1", wires("1.109 in", "1.108 in", 0));
    println!(
        "line {line}: {structures} structures, {} routes",
        routes.len()
    );
    for r in routes.iter().take(3) {
        let at = Instant::now();
        plan(&mut admin, &line, r, &[]).unwrap();
        let empty = ms(at);
        let at = Instant::now();
        let v = plan(&mut admin, &line, r, &[("cables", "P1")]).unwrap();
        let planned = ms(at);
        let at = Instant::now();
        update(&mut admin, &line, r, &[("cables", "P1")]).unwrap();
        let updated = ms(at);
        let at = Instant::now();
        page(&mut admin);
        println!(
            "route {r}: as it is {empty:.0} ms, a plan {planned:.0} ms ({} shared), carried out \
             {updated:.0} ms, the Libraries page {:.0} ms",
            v.shared_total,
            ms(at)
        );
    }
    drop(admin);
    server.stop();
}
