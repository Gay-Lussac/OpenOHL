// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A network's first day, all of it in the app's windows (2026-12-25):
//! an empty database that belongs to a role without PostgreSQL's
//! administrator rights, looked at, hosted (the network made, its first
//! admin), a project of the synthetic country brought in, a designer
//! invited and given a role, the first backup and its drill; the Overview
//! names the next step until all of it is done. After a restart the
//! invitation handed out still lets the designer in.

mod common;

use std::path::Path;

use common::{click, harness, shot, shown, shown_part, until};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ohl_server_app::App;
use ohl_server_app::app::{OpTab, Page, Window};
use ohl_session::rights::Scope;
use ohl_store_pg::Network;
use ohl_store_pg::testing::Cluster;

type App1 = Harness<'static, App>;

/// The Overview read anew.
fn overview(h: &mut App1, what: &str, done: impl Fn(&ohl_server::admin::Overview) -> bool) {
    h.state_mut().page = Page::Overview;
    until(h, what, |a| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.overview.as_ref())
            .is_some_and(&done)
    });
}

/// The invitation shown, closed again.
fn invitation(h: &mut App1) -> String {
    until(h, "the invitation", |a| {
        a.conn.as_ref().is_some_and(|c| c.data.invitation.is_some())
    });
    let text = h
        .query_all_by_role(eframe::egui::accesskit::Role::TextInput)
        .filter_map(|n| n.accesskit_node().value())
        .find(|v| v.starts_with("ohl://"))
        .expect("the invitation's text");
    click(h, "Close");
    text
}

fn host(h: &mut App1) {
    click(h, "Host");
    until(h, "the hosted server", |a| {
        assert_eq!(a.error, None);
        a.hosted.is_some() && a.conn.as_ref().is_some_and(|c| c.data.rights.is_some())
    });
}

#[test]
fn from_an_empty_database_to_a_network_people_work_on() {
    let Some(cluster) = Cluster::start("app-first") else {
        return;
    };
    let url = cluster.create_db_of_a_role("net", true);
    let dir = cluster.scratch();
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 60,
        ..Default::default()
    })
    .unwrap();
    let file = dir.join("country.ohl");
    ohl_synth::project::write_project(&country, &file, "anna").unwrap();

    let mut app = App::new();
    app.host_form.database = url.clone();
    app.host_form.bind = "127.0.0.1:0".into();
    app.host_form.advertise = "server.example".into();
    app.host_form.user = "anna".into();
    app.host_form.keep_in = Some(dir.join("app"));
    let mut h = harness(app);
    assert!(!h.state().host_form.bootstrap);
    // Hosted without an admin: said, and offered; nothing was made.
    click(&mut h, "Host");
    until(&mut h, "the refusal", |a| a.error.is_some());
    let e = h.state().error.clone().unwrap();
    assert!(e.contains("the network has no admin yet"), "{e}");
    assert!(h.state().host_form.bootstrap);
    h.state_mut().host_form.bootstrap = false;
    h.state_mut().error = None;
    click(&mut h, "Look at the database");
    until(&mut h, "the look", |a| a.host_form.bootstrap);
    assert!(shown_part(&h, "a new network is made in it at the start"));
    h.state_mut().host_form.database = "host=127.0.0.1 dbname=network user=ohl".into();
    h.state_mut().host_form.bind = "0.0.0.0:4433".into();
    h.state_mut().host_form.keep_in =
        Some("/Users/tester/Library/Application Support/OHL-Server/networks".into());
    shot(&mut h, "ohl-server-first-host.png");
    h.state_mut().host_form.database = url.clone();
    h.state_mut().host_form.bind = "127.0.0.1:0".into();
    h.state_mut().host_form.keep_in = Some(dir.join("app"));
    host(&mut h);
    // As `ohl network init` makes it: the kinds a computation reads locked.
    let locked = |url: &str| {
        let net = Network::connect(url).unwrap();
        !net.library_state().unwrap().locked_kinds.is_empty()
    };
    assert!(locked(&url));

    // 1. A project.
    overview(&mut h, "the empty network", |o| o.models == 0);
    assert!(shown(&h, "Getting started") && shown(&h, "Bring in a project"));
    shot(&mut h, "ohl-server-getting-started.png");
    click(&mut h, "Open Lines");
    assert_eq!(h.state().page, Page::Lines);
    h.state_mut().window = Some(Window::Import {
        path: file,
        code: "CH".into(),
        name: String::new(),
        tolerance: 0.5,
    });
    h.run_steps(3);
    click(&mut h, "Import");
    until(&mut h, "the import", |a| a.pages.imported.is_some());
    overview(&mut h, "the line", |o| o.models == 1);

    // 2. A designer and a checker, their invitations with the server's
    // address, not this app's own way to it.
    click(&mut h, &format!("Open {}", Page::Users.name()));
    let mut handed_out = Vec::new();
    for name in ["dan", "cleo"] {
        h.state_mut().page = Page::Users;
        h.run_steps(3);
        click(&mut h, "Invite a user…");
        h.state_mut().window = Some(Window::Invite {
            name: name.into(),
            display: String::new(),
            days: 30,
        });
        h.run_steps(3);
        click(&mut h, "Invite");
        let text = invitation(&mut h);
        assert!(text.starts_with("ohl://server.example:"), "{text}");
        handed_out.push(text);
    }

    // 3. What each may do.
    let users = |a: &App, n: usize| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.rights.as_ref())
            .is_some_and(|r| r.users.len() >= n)
    };
    until(&mut h, "the users", |a| users(a, 3));
    overview(&mut h, "the overview", |_| true);
    click(&mut h, "Open Assignments");
    for (who, role) in [("dan", "designer"), ("cleo", "checker")] {
        h.state_mut().page = Page::Assignments;
        h.state_mut().pages.subject = who.into();
        h.state_mut().pages.role = role.into();
        h.state_mut().pages.scope = Scope::line("CH");
        h.run_steps(3);
        assert!(shown_part(&h, "may: "));
        click(&mut h, "Show what changes…");
        until(&mut h, "what changes", |a| {
            a.conn.as_ref().is_some_and(|c| c.data.preview.is_some())
        });
        click(&mut h, "Save");
        until(&mut h, "the assignment", |a| {
            a.conn
                .as_ref()
                .and_then(|c| c.data.rights.as_ref())
                .is_some_and(|r| {
                    r.assignments
                        .iter()
                        .any(|x| x.subject.to_string().contains(who))
                })
        });
    }

    // 4. The first backup, in the app's own folder, and its drill.
    overview(&mut h, "the last step", |o| o.last_backup.is_none());
    click(&mut h, "Open Operations");
    assert_eq!(h.state().op_tab, OpTab::Backups);
    until(&mut h, "the backups' list", |a| {
        a.conn.as_ref().is_some_and(|c| c.data.backups.is_some())
    });
    click(&mut h, "Back up now");
    until(&mut h, "the backup", |a| {
        a.conn
            .as_ref()
            .and_then(|c| c.data.backups.as_ref())
            .is_some_and(|b| b.rows.len() == 1)
    });
    overview(&mut h, "the recorded backup", |o| o.last_backup.is_some());
    assert!(!shown(&h, "Getting started"));

    // Its files are this database's own, readable by their owner only.
    let form = h.state().host_form.clone();
    let keys = form.keys_file().unwrap();
    assert!(keys.starts_with(dir.join("app")));
    let tls = Path::new(&format!("{}.tls", keys.display())).to_owned();
    #[cfg(unix)]
    for (path, mode) in [
        (keys.parent().unwrap(), 0o700),
        (&keys, 0o600),
        (&tls, 0o600),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(m & 0o777, mode, "{}", path.display());
    }
    assert!(form.backup_folder().unwrap().read_dir().unwrap().count() > 0);

    // Stopped and hosted again: the invitation handed out before lets the
    // designer in (at this test's address of the server).
    h.state_mut().stop_server();
    cluster.wait_for_locks_gone("net");
    h.run_steps(3);
    h.state_mut().host_form.bootstrap = false;
    host(&mut h);
    let mut dans: ohl_server::Invitation = handed_out[0].parse().unwrap();
    let port = h.state().hosted.as_ref().unwrap().server.local_addr.port();
    dans.address = format!("127.0.0.1:{port}");
    let joined = ohl_server::client::join_network(
        &dans,
        "dan",
        &ohl_server::client::NetJoin::default(),
        &mut |_| {},
    );
    assert!(joined.is_ok(), "{:?}", joined.err());
    drop(joined);
    // A name the network does not know: said with who its admins are.
    h.state_mut().stop_server();
    cluster.wait_for_locks_gone("net");
    h.run_steps(3);
    h.state_mut().host_form.user = "nobody".into();
    click(&mut h, "Host");
    until(&mut h, "the refusal", |a| a.error.is_some());
    let e = h.state().error.clone().unwrap();
    assert!(e.contains("network admins: anna"), "{e}");
    drop(h);
}
