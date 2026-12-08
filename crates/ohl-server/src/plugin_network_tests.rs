// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A network line's plugin set (2026-12-08, protocol 4), on a throwaway
//! PostgreSQL cluster: a join following the line refused when the
//! plugins do not match, accepted when they do; OHL-Server's connection
//! (following no line) not checked, its Plugins page listing the refused
//! and changing the set (audited); a user on the line made read-only by
//! the change, writing again once matching; an offline working set
//! carrying the set, its bundle refused when worked on with other
//! plugins. Without PostgreSQL's binaries the test says so and passes.

use ohl_session::plugin_set::{PluginHave, PluginSet, RequiredPlugin};
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Session};
use ohl_store_pg::Network;

use crate::admin::{AdminAsk, AdminReply};
use crate::client::{Joined, NetJoin, join_network};
use crate::network_tests::{local, moved, net_options, test_network};
use crate::rights_tests::pump;
use crate::server::{OfflineJob, Server};
use crate::{ClientMsg, Op, PluginChange, ServerMsg};

fn have(name: &str, version: &str, hash: &str) -> PluginHave {
    PluginHave {
        name: name.into(),
        version: version.into(),
        hash: hash.into(),
    }
}

fn request(
    j: &Joined,
    log: &mut Vec<ServerMsg>,
    id: u64,
    model: &str,
    op: Op,
) -> Result<String, String> {
    j.link
        .send(ClientMsg::RequestOn {
            id,
            model: model.into(),
            op,
            line: "main".into(),
        })
        .unwrap();
    let got = pump(
        j,
        log,
        |m| matches!(m, ServerMsg::Response { id: i, .. } if *i == id),
    );
    match got.last() {
        Some(ServerMsg::Response { result, .. }) => result.clone(),
        other => Err(format!("no answer: {other:?}")),
    }
}

fn status(j: &Joined, log: &mut Vec<ServerMsg>) -> crate::PluginStatus {
    let got = pump(j, log, |m| matches!(m, ServerMsg::Plugins(_)));
    match got.last() {
        Some(ServerMsg::Plugins(s)) => (**s).clone(),
        _ => unreachable!(),
    }
}

fn admin_ask(
    j: &mut Joined,
    log: &mut Vec<ServerMsg>,
    ask: AdminAsk,
) -> Result<AdminReply, String> {
    let id = j.link.admin(ask).unwrap();
    let got = pump(
        j,
        log,
        |m| matches!(m, ServerMsg::Admin { id: i, .. } if *i == id),
    );
    match got.last() {
        Some(ServerMsg::Admin { result, .. }) => result.clone(),
        _ => unreachable!(),
    }
}

#[test]
fn a_network_line_requires_its_plugin_set() {
    let Some(t) = test_network("plugin-set", 120) else {
        return;
    };
    let code = t.codes[0].clone();
    let h1 = "1".repeat(64);
    let (structure, route, ids) = {
        let net = Network::connect_writer(&t.url).unwrap();
        let mut s = Session::open_on(Box::new(net.store(&code).unwrap()), &code).unwrap();
        let mut set = PluginSet::default();
        set.put(RequiredPlugin {
            name: "code-example".into(),
            version: "1.2.0".into(),
            hash: h1.clone(),
            by: "admin".into(),
        });
        s.set_plugin_set(&set).unwrap();
        s.commit("admin", "first").unwrap();
        let route = s.line().routes[0].id.clone();
        let d = s.route_detail(&route).unwrap();
        let ids: Vec<String> = d.structures.iter().map(|x| x.id.clone()).collect();
        let st = s.line().structure(&ids[1]).unwrap().clone();
        (st, route, ids)
    };
    t._cluster.wait_for_locks_gone("net");
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let file = t.dir.join("bob.ohl");
    let how = |plugins: Vec<PluginHave>| NetJoin {
        model: Some(code.clone()),
        file: Some(file.clone()),
        plugins: Some(plugins),
        ..NetJoin::default()
    };
    // Refused: missing, another version.
    let e = join_network(
        &server.invitation_for("bob"),
        "bob",
        &how(vec![]),
        &mut |_| {},
    )
    .err()
    .unwrap();
    assert!(
        e.contains("code-example 1.2.0 required; yours: not installed"),
        "{e}"
    );
    let e = join_network(
        &server.invitation_for("bob"),
        "bob",
        &how(vec![have("code-example", "1.1.0", &h1)]),
        &mut |_| {},
    )
    .err()
    .unwrap();
    assert!(e.contains("yours: 1.1.0"), "{e}");
    // Matching: joined, writing.
    let bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &how(vec![
            have("code-example", "1.2.0", &h1),
            have("private", "1", "ff"),
        ]),
        &mut |_| {},
    )
    .unwrap();
    let mut log = Vec::new();
    assert!(status(&bob, &mut log).matches());
    let p = structure.position;
    request(
        &bob,
        &mut log,
        1,
        &code,
        moved(&structure.id, [p[0] + 1.0, p[1], p[2]]),
    )
    .unwrap();

    // OHL-Server's connection follows no line: not checked; its Plugins
    // page lists the set and the refused.
    let mut admin = join_network(
        &server.invitation_for("admin"),
        "admin",
        &NetJoin::default(),
        &mut |_| {},
    )
    .unwrap();
    let mut alog = Vec::new();
    let view = match admin_ask(
        &mut admin,
        &mut alog,
        AdminAsk::Plugins {
            model: code.clone(),
        },
    ) {
        Ok(AdminReply::Plugins(v)) => v,
        other => panic!("{other:?}"),
    };
    assert_eq!(view.plugins.len(), 1);
    assert_eq!(view.refused.len(), 2, "{:?}", view.refused);
    assert_eq!(view.connected, [("bob".to_owned(), true)]);
    // A designer may not change it.
    let e = admin_ask(
        &mut join_network(
            &server.invitation_for("carol"),
            "carol",
            &NetJoin::default(),
            &mut |_| {},
        )
        .unwrap(),
        &mut Vec::new(),
        AdminAsk::Plugins {
            model: code.clone(),
        },
    )
    .unwrap_err();
    assert!(!e.is_empty());
    // The admin requires 2.0.0: bob read-only, still connected.
    let h2 = "2".repeat(64);
    let done = admin_ask(
        &mut admin,
        &mut alog,
        AdminAsk::ChangePlugins {
            model: code.clone(),
            change: PluginChange::Require {
                name: "code-example".into(),
                version: "2.0.0".into(),
                hash: h2.clone(),
            },
        },
    )
    .unwrap();
    assert!(matches!(done, AdminReply::Plugins(v) if v.done.contains("2.0.0")));
    let st = status(&bob, &mut log);
    assert!(st.read_only.is_some(), "{st:?}");
    let e = request(
        &bob,
        &mut log,
        2,
        &code,
        moved(&structure.id, [p[0] + 2.0, p[1], p[2]]),
    )
    .unwrap_err();
    assert!(e.starts_with("read-only"), "{e}");
    bob.link
        .send(ClientMsg::Plugins {
            model: None,
            have: vec![have("code-example", "2.0.0", &h2)],
        })
        .unwrap();
    assert!(status(&bob, &mut log).matches());
    request(
        &bob,
        &mut log,
        3,
        &code,
        moved(&structure.id, [p[0] + 2.0, p[1], p[2]]),
    )
    .unwrap();
    // The change is in the audit.
    let net = Network::connect(&t.url).unwrap();
    let audit = net.audit_rows().unwrap();
    assert!(
        audit
            .iter()
            .any(|r| r[2] == "plugin_set" && r[4].contains("2.0.0")),
        "the audit"
    );

    // An offline working set carries the set; its bundle comes back only
    // when worked on with the plugins required.
    let dir = t.dir.join("plugin-offline");
    std::fs::create_dir_all(&dir).unwrap();
    let spec = WorkingSetSpec {
        name: String::new(),
        model: code.clone(),
        picks: vec![Pick::Structures {
            route: route.clone(),
            from: ids[0].clone(),
            to: ids[3].clone(),
        }],
    };
    let export = |name: &str| {
        let out = dir.join(name);
        server
            .offline(
                "bob",
                OfflineJob::Export {
                    working_set: spec.clone(),
                    reach: Some(100.0),
                    out: out.clone(),
                },
            )
            .unwrap();
        out
    };
    let bundle = |path: &std::path::Path, with: &[PluginHave]| {
        let mut s = Session::open(path).unwrap();
        assert_eq!(
            s.plugin_set().unwrap().get("code-example").unwrap().version,
            "2.0.0"
        );
        s.record_offline_plugins(with).unwrap();
        let st = s.line().structure(&ids[1]).unwrap().position;
        s.apply(
            "bob",
            Command::MoveStructure {
                id: ids[1].clone(),
                position: [st[0] + 0.3, st[1], st[2]],
            },
        )
        .unwrap();
        s.commit("bob", "offline").unwrap();
        s.offline_bundle().unwrap()
    };
    let bring = |b: ohl_session::versions::Bundle| {
        server.offline(
            "bob",
            OfflineJob::Import {
                bundle: Box::new(b),
                branch: None,
            },
        )
    };
    let worked_old = bundle(
        &export("a.ohl"),
        &[
            have("code-example", "2.0.0", &h2),
            have("code-example", "1.2.0", &h1),
        ],
    );
    let e = bring(worked_old).unwrap_err();
    assert!(
        e.contains("other plugins") && e.contains("yours: 1.2.0"),
        "{e}"
    );
    let worked_right = bundle(&export("b.ohl"), &[have("code-example", "2.0.0", &h2)]);
    bring(worked_right).unwrap();
    server.stop();
}
