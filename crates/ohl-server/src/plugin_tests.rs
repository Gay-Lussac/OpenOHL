// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin set of a project hosted from a file (2026-12-08, protocol
//! 4): refused at the join for a plugin missing, of another version or of
//! another hash; accepted when matching; a project's admin joins
//! read-only; an edit naming a plugin outside the set refused; a set
//! changed while users are connected makes those not matching read-only,
//! never disconnected, their copy kept; writing again once they report a
//! match.

use std::time::Duration;

use ohl_session::Session;

use crate::client::{Incoming, join_reporting};
use crate::server::Server;
use crate::tests::{Client, local, moved, position, project, temp};
use crate::{ClientMsg, Op, PluginChange, PluginHave, PluginSet, RequiredPlugin, ServerMsg};

const CODE_HASH: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const CHECK_HASH: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn have(name: &str, version: &str, hash: &str) -> PluginHave {
    PluginHave {
        name: name.into(),
        version: version.into(),
        hash: hash.into(),
    }
}

/// A project naming `check-example` (a structure type's capacity) and
/// requiring `code-example` 1.2.0 (an admin's entry).
fn plugin_project(dir: &std::path::Path) -> std::path::PathBuf {
    let path = project(dir);
    let mut s = Session::open(&path).unwrap();
    s.put_library_file(
        "alice",
        "femodels",
        "t.toml",
        "nonlinear = false\ncapacity = \"plugin:check-example/yield\"\n",
    )
    .unwrap();
    let mut set = PluginSet::default();
    set.put(RequiredPlugin {
        name: "code-example".into(),
        version: "1.2.0".into(),
        hash: CODE_HASH.into(),
        by: "alice".into(),
    });
    s.set_plugin_set(&set).unwrap();
    s.checkpoint().unwrap();
    path
}

fn mine() -> Vec<PluginHave> {
    vec![
        have("code-example", "1.2.0", CODE_HASH),
        have("check-example", "1.0.0", CHECK_HASH),
        // Not required: never reported.
        have("private-importer", "0.1.0", "ff"),
    ]
}

fn join_with(
    server: &Server,
    user: &str,
    dir: &std::path::Path,
    plugins: Option<&[PluginHave]>,
) -> Result<Client, String> {
    let file = dir.join(format!("{user}.ohl"));
    let joined = join_reporting(
        &server.invitation_for(user),
        user,
        &file,
        plugins,
        &Default::default(),
        &mut |_| {},
    )?;
    let replica = Session::open(&file).unwrap();
    Ok(Client { joined, replica })
}

/// The status sent to `c` next (after its welcome or a change).
fn status(c: &mut Client) -> crate::PluginStatus {
    let got = c.pump(|m| matches!(m, ServerMsg::Plugins(_)));
    match got.last() {
        Some(ServerMsg::Plugins(s)) => (**s).clone(),
        _ => unreachable!(),
    }
}

#[test]
fn plugins_are_checked_at_the_join() {
    let dir = temp("plugins-join");
    let path = plugin_project(&dir);
    let server = Server::start(&path, local("abcd2345")).unwrap();
    // Proposed from what the project names: check-example, not set yet;
    // the host sets it from its own plugins.
    let view = server.plugin_set(None, None, PluginChange::View).unwrap();
    let names: Vec<&str> = view
        .plugins
        .iter()
        .map(|p| p.plugin.name.as_str())
        .collect();
    assert_eq!(names, ["check-example", "code-example"]);
    assert!(!view.plugins[0].plugin.is_set());
    assert_eq!(view.plugins[0].named_by, ["femodels/t.toml"]);
    let set = server
        .plugin_set(None, None, PluginChange::Propose { have: mine() })
        .unwrap();
    assert!(set.plugins.iter().all(|p| p.plugin.is_set()), "{set:?}");

    // Bob without plugins, with another version, with another build.
    let none = join_with(&server, "bob", &dir, Some(&[])).err().unwrap();
    assert!(
        none.contains("code-example 1.2.0 required; yours: not installed")
            && none.contains("Plugin manager"),
        "{none}"
    );
    let older = [
        have("code-example", "1.1.0", CODE_HASH),
        have("check-example", "1.0.0", CHECK_HASH),
    ];
    let e = join_with(&server, "bob", &dir, Some(&older)).err().unwrap();
    assert!(e.contains("yours: 1.1.0"), "{e}");
    let rebuilt = [
        have("code-example", "1.2.0", "33".repeat(32).as_str()),
        have("check-example", "1.0.0", CHECK_HASH),
    ];
    let e = join_with(&server, "bob", &dir, Some(&rebuilt))
        .err()
        .unwrap();
    assert!(e.contains("another build"), "{e}");
    // A client reporting nothing at all (none given) is refused too.
    let e = join_with(&server, "bob", &dir, None).err().unwrap();
    assert!(e.contains("not installed"), "{e}");
    // The admins see who was refused and why (first tries not kept).
    let view = server.plugin_set(None, None, PluginChange::View).unwrap();
    assert_eq!(view.refused.len(), 3, "{:?}", view.refused);
    assert!(view.refused.iter().all(|r| r.user == "bob"));

    // Matching: joined, writing; only the required plugins reported.
    let mut bob = join_with(&server, "bob", &dir, Some(&mine())).unwrap();
    let st = status(&mut bob);
    assert!(st.matches() && st.read_only.is_none(), "{st:?}");
    let id = bob.replica.line().structures[1].id.clone();
    let p = position(&bob.replica, &id);
    bob.request(moved(&id, [p[0] + 1.0, p[1], p[2]])).unwrap();
    let view = server.plugin_set(None, None, PluginChange::View).unwrap();
    assert_eq!(view.connected, [("bob".to_owned(), true)]);

    // An edit naming a plugin outside the set: refused (an admin adds it
    // first), for everyone.
    let e = bob
        .request(Op::PutLibrary {
            kind: "femodels".into(),
            name: "u.toml".into(),
            text: "capacity = \"plugin:other-example/m\"\n".into(),
        })
        .unwrap_err();
    assert!(
        e.contains("other-example") && e.contains("ask an admin"),
        "{e}"
    );

    // Alice, the project's admin, without the plugins: joined read-only
    // (to change the set), her edits refused.
    let mut alice = join_with(&server, "alice", &dir, Some(&[])).unwrap();
    let st = status(&mut alice);
    assert!(!st.matches() && st.read_only.is_some(), "{st:?}");
    let e = alice
        .request(moved(&id, [p[0] + 2.0, p[1], p[2]]))
        .unwrap_err();
    assert!(e.starts_with("read-only"), "{e}");
    server.stop();
}

#[test]
fn a_set_changed_makes_users_read_only_never_disconnected() {
    let dir = temp("plugins-change");
    let path = plugin_project(&dir);
    let server = Server::start(&path, local("abcd2345")).unwrap();
    server
        .plugin_set(None, None, PluginChange::Propose { have: mine() })
        .unwrap();
    let mut bob = join_with(&server, "bob", &dir, Some(&mine())).unwrap();
    assert!(status(&mut bob).matches());
    let id = bob.replica.line().structures[1].id.clone();
    let p = position(&bob.replica, &id);
    bob.request(moved(&id, [p[0] + 1.0, p[1], p[2]])).unwrap();
    let seq = bob.replica.last_seq().unwrap();

    // The host requires code-example 2.0.0: bob is told, read-only.
    let newer = "44".repeat(32);
    server
        .plugin_set(
            None,
            None,
            PluginChange::Require {
                name: "code-example".into(),
                version: "2.0.0".into(),
                hash: newer.clone(),
            },
        )
        .unwrap();
    let st = status(&mut bob);
    assert!(!st.matches(), "{st:?}");
    assert!(
        st.read_only
            .as_deref()
            .unwrap()
            .contains("code-example 2.0.0"),
        "{st:?}"
    );
    // His edit refused; still connected, his copy as it was.
    let e = bob
        .request(moved(&id, [p[0] + 3.0, p[1], p[2]]))
        .unwrap_err();
    assert!(e.starts_with("read-only"), "{e}");
    assert_eq!(bob.replica.last_seq().unwrap(), seq);
    assert!(!matches!(
        bob.joined.link.recv_timeout(Duration::from_millis(200)),
        Some(Incoming::Closed(_))
    ));
    // He installs 2.0.0: reports it, matches, writes again.
    bob.joined
        .link
        .send(ClientMsg::Plugins {
            model: None,
            have: vec![
                have("code-example", "2.0.0", &newer),
                have("check-example", "1.0.0", CHECK_HASH),
            ],
        })
        .unwrap();
    let st = status(&mut bob);
    assert!(st.matches() && st.read_only.is_none(), "{st:?}");
    bob.request(moved(&id, [p[0] + 3.0, p[1], p[2]])).unwrap();
    // The set is kept with the project.
    server.stop();
    let s = Session::open(&path).unwrap();
    assert_eq!(
        s.plugin_set().unwrap().get("code-example").unwrap().version,
        "2.0.0"
    );
}
