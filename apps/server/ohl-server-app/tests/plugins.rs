// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OHL-Server's Plugins page (2026-12-08) against a network's server on a
//! throwaway PostgreSQL cluster: a line's plugin set required from the
//! page, a matching user joined, another refused and listed with Require
//! theirs, the set changed and the user connected shown read-only.
//! Without PostgreSQL's binaries the test says so and passes. With
//! `OHL_RENDER_PNG` set, the user guide's picture is made.

mod common;

use std::time::Duration;

use common::{harness, network, shot, shown, shown_part, until};
use ohl_server::client::{NetJoin, join_network};
use ohl_server::network::NetOptions;
use ohl_server::server::{Options, Server};
use ohl_server::{PluginChange, PluginHave};
use ohl_server_app::App;
use ohl_server_app::app::Page;
use ohl_server_app::conn::JoinHow;

fn have(version: &str, hash: &str) -> PluginHave {
    PluginHave {
        name: "code-example".into(),
        version: version.into(),
        hash: hash.into(),
    }
}

#[test]
fn the_plugins_page_shows_and_changes_a_lines_set() {
    let Some(t) = network("app-plugins", 120) else {
        return;
    };
    let server = Server::start_network(
        Options {
            bind: "127.0.0.1:0".parse().unwrap(),
            newcomers: None,
            ..Options::default()
        },
        NetOptions {
            database: t.url.clone(),
            heartbeat: Duration::from_millis(200),
            packagers: 1,
            readers: 2,
            idle_solve: false,
            ..NetOptions::default()
        },
    )
    .unwrap();
    let code = t.codes[0].clone();
    let (h1, h2) = ("1a".repeat(32), "2b".repeat(32));
    let mut app = App::new();
    app.join(JoinHow {
        invitation: server.invitation_for("admin"),
        user: "admin".into(),
        id_token: None,
    });
    let mut h = harness(app);
    until(&mut h, "the overview", |a| {
        a.conn.as_ref().is_some_and(|c| c.data.overview.is_some())
    });
    assert!(shown(&h, "Plugins"));
    h.state_mut().page = Page::Plugins;
    h.state_mut().pages.plugins_line = code.clone();
    h.run_steps(3);
    until(&mut h, "the set", |a| {
        a.conn.as_ref().is_some_and(|c| c.data.plugins.is_some())
    });
    assert!(shown_part(&h, "nobody is refused for plugins"));
    h.state_mut().conn.as_mut().unwrap().change_plugins(
        &code,
        PluginChange::Require {
            name: "code-example".into(),
            version: "1.2.0".into(),
            hash: h1.clone(),
        },
    );
    until(&mut h, "the set changed", |a| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.plugins.as_ref())
            .is_some_and(|v| v.plugins.len() == 1)
    });

    // bob matches; vic has another version and is refused.
    let how = |who: &str, p: PluginHave| NetJoin {
        model: Some(code.clone()),
        file: Some(t.dir.join(format!("{who}.ohl"))),
        plugins: Some(vec![p]),
        ..NetJoin::default()
    };
    let _bob = join_network(
        &server.invitation_for("bob"),
        "bob",
        &how("bob", have("1.2.0", &h1)),
        &mut |_| {},
    )
    .unwrap();
    let e = join_network(
        &server.invitation_for("vic"),
        "vic",
        &how("vic", have("1.1.0", &h1)),
        &mut |_| {},
    )
    .err()
    .unwrap();
    assert!(e.contains("yours: 1.1.0"), "{e}");

    // A change: bob is read-only (shown), vic listed with Require theirs.
    h.state_mut().conn.as_mut().unwrap().change_plugins(
        &code,
        PluginChange::Require {
            name: "code-example".into(),
            version: "2.0.0".into(),
            hash: h2.clone(),
        },
    );
    until(&mut h, "bob read-only", |a| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.plugins.as_ref())
            .is_some_and(|v| {
                v.plugins[0].plugin.version == "2.0.0"
                    && v.connected.iter().any(|(u, ok)| u == "bob" && !ok)
                    && !v.refused.is_empty()
            })
    });
    h.run_steps(3);
    assert!(shown_part(&h, "bob: read-only"));
    assert!(shown(&h, "Require theirs"));
    assert!(shown_part(&h, "code-example 1.2.0 required; yours: 1.1.0"));
    shot(&mut h, "ohl-server-plugins.png");
}
