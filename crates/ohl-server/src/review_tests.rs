// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The review of 2026-12-24 on a network's server (PostgreSQL): soft locks
//! on what their holder may edit, told on their line only; a setting
//! decided as main's; a structure's own files going with it where their
//! kind is locked; a library file given back used by the checks; what is
//! said of a line, a change or a lock to who sees a part; the folder of
//! copies made again.

use std::time::Duration;

use ohl_session::rights::{HIDDEN_REFUSAL, Scope};
use ohl_session::versions::MAIN;
use ohl_session::working_set::{Pick, WorkingSetSpec};
use ohl_session::{Command, Kind};
use ohl_store_pg::Network;
use ohl_store_pg::rights::RightsCommand as R;

use crate::client::{Joined, NetJoin, join_network};
use crate::network::Probe;
use crate::network_tests::{add_user, local, moved, net_options, structure_of, test_network};
use crate::rights_tests::{pump, pump_for};
use crate::routes_tests::{admin, model, one_model, route_scope};
use crate::server::Server;
use crate::{ClientMsg, Op, ScopedCheck, ServerMsg, lock_target};

/// A connection and every message it got.
struct User {
    joined: Joined,
    log: Vec<ServerMsg>,
    next: u64,
}

impl User {
    fn join(server: &Server, who: &str, how: NetJoin) -> User {
        let joined = join_network(&server.invitation_for(who), who, &how, &mut |_| {})
            .unwrap_or_else(|e| panic!("{who}: {e}"));
        User {
            joined,
            log: Vec::new(),
            next: 0,
        }
    }

    fn send(&self, m: ClientMsg) {
        self.joined.link.send(m).unwrap();
    }

    #[track_caller]
    fn ask(&mut self, code: &str, line: &str, op: Op) -> Result<String, String> {
        self.next += 1;
        let id = self.next;
        self.send(ClientMsg::RequestOn {
            id,
            model: code.into(),
            op,
            line: line.into(),
        });
        let got = pump(
            &self.joined,
            &mut self.log,
            |m| matches!(m, ServerMsg::Response { id: i, .. } if *i == id),
        );
        match got.last() {
            Some(ServerMsg::Response { result, .. }) => result.clone(),
            other => panic!("no answer: {other:?}"),
        }
    }

    /// Asks for the soft lock `target`; what the server says against it (not
    /// what it says of the working set at the start).
    #[track_caller]
    fn lock(&mut self, target: &str) -> Result<(), String> {
        self.send(ClientMsg::Lock {
            target: target.into(),
        });
        let got = pump(&self.joined, &mut self.log, |m| {
            matches!(m, ServerMsg::Notice { text } if !text.starts_with("NOT ON THE SAFE SIDE"))
                || matches!(m, ServerMsg::Locks { locks } if locks.contains_key(target))
        });
        match got.last() {
            Some(ServerMsg::Notice { text }) => Err(text.clone()),
            _ => Ok(()),
        }
    }
}

fn whole(code: &str, dir: &std::path::Path, name: &str) -> NetJoin {
    NetJoin {
        model: Some(code.into()),
        file: Some(dir.join(name)),
        ..NetJoin::default()
    }
}

fn part(code: &str, route: &str, dir: &std::path::Path, name: &str) -> NetJoin {
    NetJoin {
        working_set: Some(set_of(code, route)),
        file: Some(dir.join(name)),
        ..NetJoin::default()
    }
}

fn set_of(code: &str, route: &str) -> WorkingSetSpec {
    WorkingSetSpec {
        name: String::new(),
        model: code.into(),
        picks: vec![Pick::Route {
            route: route.into(),
        }],
    }
}

/// Soft locks are held on objects their holder may edit, and a refusal
/// names neither an object nor a holder its reader may not see; a setting
/// is decided as main's, whichever branch is named; a change brought to
/// main is told without the words that name a hidden branch.
#[test]
fn locks_settings_and_words_follow_the_rights() {
    let Some((cluster, url)) = one_model("review-rights", 400) else {
        return;
    };
    let dir = cluster.scratch();
    let m = model(&url, "CH");
    let (r1, r2) = (m.routes[0].clone(), m.routes[1].clone());
    let only = |r: &str| {
        m.structures
            .iter()
            .find(|(_, (routes, _))| routes.len() == 1 && routes[0] == r)
            .map(|(id, (_, p))| (id.clone(), *p))
            .unwrap()
    };
    let (s1, p1) = only(&r1);
    let (s2, p2) = only(&r2);
    let by = |p: [f64; 3], d: f64| [p[0] + d, p[1], p[2]];
    let net = Network::connect(&url).unwrap();
    add_user(&net, "ben", "designer", route_scope(&r1));
    add_user(&net, "wen", "designer", Scope::line("CH"));
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&url)).unwrap();
    let mut ben = User::join(&server, "ben", part("CH", &r1, &dir, "ben.ohl"));
    let mut wen = User::join(&server, "wen", whole("CH", &dir, "wen.ohl"));
    let mut boss = User::join(&server, "admin", whole("CH", &dir, "admin.ohl"));
    let on = |id: &str| lock_target(MAIN, Kind::Structure, id);

    // Ben edits route 1: no lock on route 2, nor on what is not there.
    let hidden = ben.lock(&on(&s2)).unwrap_err();
    assert_eq!(hidden, HIDDEN_REFUSAL);
    assert_eq!(ben.lock(&on("no-such-mast")).unwrap_err(), hidden);
    assert!(ben.lock("nothing").is_err());
    // On route 1 he does: told to who follows the line.
    // (He sees a part only: he is not told of locks himself, so his next
    // answer is waited for.)
    ben.send(ClientMsg::Lock { target: on(&s1) });
    pump(
        &wen.joined,
        &mut wen.log,
        |m| matches!(m, ServerMsg::Locks { locks } if locks.contains_key(&on(&s1))),
    );
    let e = wen.ask("CH", MAIN, moved(&s1, by(p1, 0.5))).unwrap_err();
    assert!(e.contains("being edited by ben"), "{e}");

    // Wen holds a structure Ben does not see: Ben is refused without a
    // word of it, by an edit of it and by a command over the whole line.
    wen.lock(&on(&s2)).unwrap();
    let e = ben.ask("CH", MAIN, moved(&s2, by(p2, 0.5))).unwrap_err();
    assert!(e.contains(HIDDEN_REFUSAL), "{e}");
    let merge = Op::Merge {
        other: "x".into(),
        message: None,
        choices: Default::default(),
    };
    let e = ben.ask("CH", MAIN, merge).unwrap_err();
    assert!(!e.contains("being edited") && !e.contains("wen"), "{e}");
    wen.send(ClientMsg::Unlock { target: on(&s2) });

    // A change of route 1 brought to main from a branch of the whole line:
    // Ben gets its rows, not its name.
    let branch = "quiet-corner";
    let made = Op::CreateBranch {
        name: branch.into(),
        at: None,
    };
    ben.send(ClientMsg::Unlock { target: on(&s1) });
    ben.ask("CH", MAIN, moved(&s1, by(p1, 0.1))).unwrap();
    boss.ask("CH", MAIN, made).unwrap();
    boss.ask("CH", branch, moved(&s1, by(p1, 0.7))).unwrap();
    let message = "moved".to_owned();
    boss.ask("CH", branch, Op::Commit { message }).unwrap();
    boss.ask(
        "CH",
        MAIN,
        Op::Merge {
            other: branch.into(),
            message: None,
            choices: Default::default(),
        },
    )
    .unwrap();
    pump(
        &ben.joined,
        &mut ben.log,
        |m| matches!(m, ServerMsg::Rows(r) if r.what.as_deref().is_some_and(|w| w.contains("reaches further"))),
    );
    let rows: Vec<&ServerMsg> = ben
        .log
        .iter()
        .filter(|m| matches!(m, ServerMsg::Rows(_)))
        .collect();
    assert!(!serde_json::to_string(&rows).unwrap().contains(branch));

    // A setting named on a branch is main's: with a route protected, only
    // its route admin changes it; with main protected, only an admin.
    let set = || Op::SetSetting {
        key: "app.check_surface".into(),
        value: Some("ground".into()),
    };
    boss.ask(
        "CH",
        MAIN,
        Op::CreateBranch {
            name: "x".into(),
            at: None,
        },
    )
    .unwrap();
    wen.ask("CH", "x", set()).unwrap();
    admin(
        &url,
        "admin",
        R::SetRoute {
            route: r1.clone(),
            owner_group: None,
            built: None,
            protected: Some(true),
        },
    )
    .unwrap();
    let e = wen.ask("CH", "x", set()).unwrap_err();
    assert!(e.contains("protected"), "{e}");
    boss.ask("CH", "x", set()).unwrap();
    drop((ben, wen, boss));
    server.stop();
}

/// On two lines: a lock on one is none of the other's; a line one sees
/// nothing of is answered as one that is not there.
#[test]
fn a_line_not_seen_is_a_line_not_there() {
    let Some(t) = test_network("review-lines", 240) else {
        return;
    };
    let (a, b) = (t.codes[0].clone(), t.codes[1].clone());
    let net = Network::connect(&t.url).unwrap();
    add_user(&net, "dora", "designer", Scope::line(&a));
    drop(net);
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut dora = User::join(&server, "dora", whole(&a, &t.dir, "dora.ohl"));
    let mut bob = User::join(&server, "bob", whole(&b, &t.dir, "bob.ohl"));
    let mut carol = User::join(&server, "carol", whole(&b, &t.dir, "carol.ohl"));
    let (sb, pb) = structure_of(&t, &b, 1);
    let (sa, _) = structure_of(&t, &a, 1);

    let hidden = dora.ask(&b, MAIN, moved(&sb, pb)).unwrap_err();
    let absent = dora.ask("NOPE", MAIN, moved(&sb, pb)).unwrap_err();
    assert_eq!(hidden, absent);
    assert!(hidden.contains("no such line"), "{hidden}");
    let refused = |code: &str| {
        let how = whole(code, &t.dir, "none.ohl");
        let inv = server.invitation_for("dora");
        // (Dora is here: her second connection is refused for that.)
        join_network(&inv, "dora", &how, &mut |_| {}).err().unwrap()
    };
    assert_eq!(refused(&b), refused("NOPE"));
    // The plugin set of a line, asked by who sees nothing of it: nothing.
    for model in [&b, &a] {
        dora.send(ClientMsg::Plugins {
            model: Some(model.clone()),
            have: Vec::new(),
        });
    }
    let ends = |m: &ServerMsg| matches!(m, ServerMsg::Plugins(_));
    pump(&dora.joined, &mut dora.log, ends);
    let sets = dora.log.iter().filter(|m| ends(m));
    assert!(sets.into_iter().all(|m| !format!("{m:?}").contains(&b)));

    // A lock holds on its own line: nobody on the other one is told of it
    // or kept from a command over the whole line.
    let on = |id: &str| lock_target(MAIN, Kind::Structure, id);
    dora.lock(&on(&sa)).unwrap();
    let merge = || Op::Merge {
        other: "none".into(),
        message: None,
        choices: Default::default(),
    };
    let e = carol.ask(&b, MAIN, merge()).unwrap_err();
    assert!(!e.contains("being edited"), "{e}");
    bob.lock(&on(&sb)).unwrap();
    let e = carol.ask(&b, MAIN, moved(&sb, pb)).unwrap_err();
    assert!(e.contains("being edited by bob"), "{e}");
    let e = carol.ask(&b, MAIN, merge()).unwrap_err();
    assert!(e.contains("being edited by bob"), "{e}");
    assert!(!format!("{:?}{:?}", bob.log, carol.log).contains(&on(&sa)));
    assert!(!format!("{:?}", dora.log).contains(&on(&sb)));
    drop((dora, bob, carol));
    server.stop();
}

/// A structure renamed or taken away where the kind of its typed loads is
/// locked: its own file goes with it; the file changed on its own is
/// refused. The folder of copies taken away: the next one who joins gets a
/// copy all the same.
#[test]
fn a_structures_files_go_with_it_and_copies_have_a_folder() {
    let Some(t) = test_network("review-files", 120) else {
        return;
    };
    let a = t.codes[0].clone();
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut bob = User::join(&server, "bob", whole(&a, &t.dir, "bob.ohl"));
    let (id, _) = structure_of(&t, &a, 1);
    let file = |id: &str| {
        format!(
            "mast.{}{}",
            ohl_structures::placed_files::file_part(id),
            ohl_structures::placed_files::LOADS_SUFFIX
        )
    };
    let put = |id: &str, case: &str| Op::PutLibrary {
        kind: "loads".into(),
        name: file(id),
        text: format!("structure,case\n{id},{case}\n"),
    };
    bob.ask(&a, MAIN, put(&id, "wind")).unwrap();
    let net = Network::connect(&t.url).unwrap();
    net.library_command(
        "admin",
        &ohl_store_pg::library::LibraryCommand::Lock {
            kind: "loads".into(),
            file: None,
            locked: true,
            note: String::new(),
        },
    )
    .unwrap();
    let e = bob.ask(&a, MAIN, put(&id, "ice")).unwrap_err();
    assert!(e.contains("locked"), "{e}");
    let rename = Command::Rename {
        kind: Kind::Structure,
        id: id.clone(),
        new_id: "REVIEW-7".into(),
    };
    bob.ask(&a, MAIN, Op::Do { command: rename }).unwrap();
    let files = || {
        let s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
        let mut names: Vec<String> = s
            .library_files("loads")
            .unwrap()
            .into_iter()
            .map(|f| f.0)
            .collect();
        names.sort();
        names
    };
    assert_eq!(files(), [file("REVIEW-7")]);
    bob.ask(&a, MAIN, Op::Undo).unwrap();
    assert_eq!(files(), [file(&id)]);
    // Named by its sender beside a structure: a change of the libraries.
    let e = bob
        .ask(
            &a,
            MAIN,
            Op::Do {
                command: Command::Delete {
                    kind: Kind::Library,
                    id: format!("loads/{}", file(&id)),
                    confirm: true,
                },
            },
        )
        .unwrap_err();
    assert!(e.contains("locked"), "{e}");
    drop(bob);

    let folder = server.probe(Probe::Copies).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let carol = User::join(&server, "carol", whole(&a, &t.dir, "carol.ohl"));
    assert!(t.dir.join("carol.ohl").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        // Not its own any more: refused, not used.
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        let inv = server.invitation_for("wendy");
        let how = whole(&a, &t.dir, "wendy.ohl");
        let e = join_network(&inv, "wendy", &how, &mut |_| {})
            .err()
            .unwrap();
        assert!(e.contains("not its own"), "{e}");
    }
    drop(carol);
    server.stop();
    assert!(!std::path::Path::new(&folder).exists());
}

/// A wire library changed and given back by an undo: the checks after it
/// use the wire as it is again, not as it was changed.
#[test]
fn an_undone_library_change_is_undone_in_the_checks() {
    let Some(t) = test_network("review-undo", 120) else {
        return;
    };
    let a = t.codes[0].clone();
    let net = Network::connect(&t.url).unwrap();
    let mut s = ohl_session::Session::open_on(Box::new(net.store(&a).unwrap()), &a).unwrap();
    let route = s.line().routes[0].id.clone();
    let middle = s.route_detail(&route).unwrap().structures[2].id.clone();
    drop((s, net));
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../libraries/cables/acsr-examples.ohlw");
    let light = std::fs::read_to_string(file).unwrap();
    let heavy = light.replace("1.094 lbm/ft", "2.188 lbm/ft");
    assert_ne!(light, heavy);
    let server = Server::start_network(local("abcd2345"), net_options(&t.url)).unwrap();
    let mut bob = User::join(&server, "bob", NetJoin::default());
    let put = |text: &str| Op::PutLibrary {
        kind: "cables".into(),
        name: "acsr-examples.ohlw".into(),
        text: text.into(),
    };
    let loads = |bob: &mut User| -> Vec<f64> {
        bob.next += 1;
        let id = bob.next;
        bob.send(ClientMsg::Check {
            id,
            working_set: Some(set_of(&a, &route)),
            check: ScopedCheck::StructureLoads {
                structures: vec![middle.clone()],
            },
        });
        let got = pump_for(
            &bob.joined,
            &mut bob.log,
            Duration::from_secs(120),
            |m| matches!(m, ServerMsg::CheckResult { id: i, .. } if *i == id),
        );
        match got.last() {
            Some(ServerMsg::CheckResult { result, .. }) => result
                .clone()
                .unwrap()
                .findings
                .iter()
                .filter(|f| f.measure.contains("vertical"))
                .map(|f| f.value)
                .collect(),
            other => panic!("{other:?}"),
        }
    };
    bob.ask(&a, MAIN, put(&light)).unwrap();
    let first = loads(&mut bob);
    assert!(!first.is_empty());
    bob.ask(&a, MAIN, put(&heavy)).unwrap();
    assert_ne!(loads(&mut bob), first);
    bob.ask(&a, MAIN, Op::Undo).unwrap();
    assert_eq!(loads(&mut bob), first);
    drop(bob);
    server.stop();
}
