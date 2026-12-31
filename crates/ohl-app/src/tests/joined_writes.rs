// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the program writes into a joined project goes through the server
//! (2026-12-25): the change is in the server's project and at a second
//! user, a refusal is said and leaves nothing half done, and nothing is
//! written into the copy alone.

use std::path::{Path, PathBuf};

use super::plugins_hosting::run_until;
use super::*;
use crate::model::Model;
use crate::tables::{Changes, TableKind};
use ohl_server::Op;
use ohl_server::server::{Options, Server};

/// The project of `name` (tester its admin), `prepare`d, on a server.
pub(super) fn served(
    name: &str,
    prepare: impl FnOnce(&mut ohl_session::Session),
) -> (Server, PathBuf) {
    let model = synthetic_project(name);
    let file = model.sources.file.clone();
    drop(model);
    prepare(&mut ohl_session::Session::open(&file).unwrap());
    (serve(&file), file)
}

/// The project `file` on a server.
pub(super) fn serve(file: &Path) -> Server {
    let options = Options {
        bind: "127.0.0.1:0".parse().unwrap(),
        ..Default::default()
    };
    Server::start(file, options).unwrap()
}

/// `user` joined to `server` in a window of their own.
pub(super) fn joined(server: &Server, name: &str, user: &str) -> Harness<'static, App> {
    let mut app = App::empty(Sources::default(), None);
    app.joined_dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-{name}-{user}-{}", std::process::id())),
    );
    app.connect_window = Some(super::connect::window(
        &server.invitation_for(user).to_string(),
        user,
    ));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| app);
    super::connect::press(&mut h);
    run_until(&mut h, |a| {
        a.ready()
            .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
    });
    h
}

fn text_of(m: &Model, kind: &str, name: &str) -> Option<String> {
    text_in(m.session().unwrap(), kind, name)
}

fn text_in(s: &ohl_session::Session, kind: &str, name: &str) -> Option<String> {
    let files = s.library_files(kind).unwrap();
    files.into_iter().find(|(n, _)| n == name).map(|f| f.1)
}

fn on_server(file: &Path, kind: &str, name: &str) -> Option<String> {
    text_in(
        &ohl_session::Session::open_read_only(file).unwrap(),
        kind,
        name,
    )
}

/// The load types table's change: an own type of the project.
fn load_types(id: &str) -> Changes {
    let mut own = ohl_line::ObjectLibrary::templates();
    own.types.truncate(1);
    own.types[0].id = id.into();
    own.name = "Project types".into();
    Changes {
        project_library: Some((
            Model::OBJECT_LIBRARY_KIND.into(),
            "types.ohlo".into(),
            own.to_text(),
        )),
        ..Changes::default()
    }
}

fn saved(h: &mut Harness<'_, App>, id: &str) -> (String, bool) {
    let r = h.state_mut().ready().unwrap();
    r.apply_table(TableKind::LoadTypes, load_types(id));
    r.status.clone().unwrap()
}

fn has_type(m: &Model, id: &str) -> bool {
    m.object_library().get(id).is_some()
}

/// The two library files that went into the copy alone: the load types
/// table's and the phase distance values. Kept on the server, at a second
/// user (a viewer too), and the copy stays in step: the next edit goes.
#[test]
fn library_files_of_a_joined_project_go_to_the_server() {
    let (server, file) = served("joined-writes", |_| {});
    let mut a = joined(&server, "joined-writes", "tester");
    let mut b = joined(&server, "joined-writes", "ben");
    let (said, error) = saved(&mut a, "own-type");
    assert!(!error && said.contains("saved in the project"), "{said}");
    let kind = Model::OBJECT_LIBRARY_KIND;
    assert!(on_server(&file, kind, "types.ohlo").is_some_and(|t| t.contains("own-type")));
    run_until(&mut b, |x| {
        x.ready().is_some_and(|r| has_type(&r.model, "own-type"))
    });

    // The values: kept, then the project's copy taken away again.
    let values = |h: &mut Harness<'_, App>, text: Option<&str>| {
        let r = h.state_mut().ready().unwrap();
        r.phase_distance.pending_values = Some(("own.csv".into(), text.map(str::to_owned)));
        r.phase_distance.apply_values(&mut r.model);
        r.phase_distance.values_error.clone()
    };
    assert_eq!(values(&mut a, Some("k;1\n")), None);
    let kept = on_server(&file, "phase-distance", "own.csv").unwrap();
    assert!(kept.contains("by tester on") && kept.ends_with("k;1\n"));
    run_until(&mut b, |x| {
        x.ready()
            .is_some_and(|r| text_of(&r.model, "phase-distance", "own.csv") == Some(kept.clone()))
    });
    // A viewer may not: said, nothing changed anywhere.
    let refused = values(&mut b, Some("k;2\n")).unwrap();
    assert!(refused.contains("admin"), "{refused}");
    assert_eq!(
        on_server(&file, "phase-distance", "own.csv"),
        Some(kept.clone())
    );
    assert_eq!(values(&mut a, None), None);
    assert_eq!(on_server(&file, "phase-distance", "own.csv"), None);
    run_until(&mut b, |x| {
        x.ready()
            .is_some_and(|r| text_of(&r.model, "phase-distance", "own.csv").is_none())
    });

    // In step: an edit of the line after them is taken.
    let r = a.state_mut().ready().unwrap();
    let id = r.model.line.structures[1].id.clone();
    let mut position = r.model.line.structures[1].position;
    position[2] += 0.5;
    r.model
        .apply(
            "moved",
            ohl_session::Command::MoveStructure { id, position },
        )
        .unwrap();
    assert!(r.model.remote.as_ref().unwrap().closed.is_none());
    drop((a, b));
    server.stop();
}

/// A commit that records only a route's library release (2026-12-31), at a
/// program made before: it has nothing to commit on its copy, says so, takes
/// no edit until it has joined again, and its line is the server's.
#[test]
fn an_older_program_stops_at_a_commit_of_a_release_alone() {
    let wires = root().join("libraries/cables/acsr-examples.ohlw");
    let text = std::fs::read_to_string(wires).unwrap();
    // (Wires 25 % and 10 % heavier than the model's: INVENTED.)
    let [one, two] = [
        ("0123456789abcdef", "1.3675"),
        ("fedcba9876543210", "1.2034"),
    ]
    .map(|(version, weight)| ohl_session::country::RouteEntry {
        kind: "cables".into(),
        file: "acsr-examples.ohlw".into(),
        entry: "acsr-drake-26-7".into(),
        version: version.into(),
        text: text.replace("\"1.094 lbm/ft\"", &format!("\"{weight} lbm/ft\"")),
        routes: vec!["branch".into()],
    });
    let pins = |s: &mut ohl_session::Session, entries: &[_]| {
        s.library_pins_update_with("tester", &[], entries, &Default::default(), "pins")
            .unwrap()
            .unwrap();
    };
    let commit = |h: &mut Harness<'_, App>, message: &str| {
        let message = message.into();
        let model = &mut h.state_mut().ready().unwrap().model;
        model
            .remote_request("commit", Op::Commit { message })
            .unwrap();
    };
    let (server, file) = served("joined-release", |s| {
        pins(s, &[(one.id(), Some(one.clone()))]);
        s.set_user("tester", "ben", ohl_session::Role::Designer)
            .unwrap();
    });
    // (With what the program adds to a project it opens.)
    let mut a = joined(&server, "joined-release", "tester");
    commit(&mut a, "pinned");
    drop(a);
    server.stop();
    let mut s = ohl_session::Session::open(&file).unwrap();
    pins(&mut s, &[(one.id(), None), (two.id(), Some(two))]);
    let status = s.status().unwrap();
    assert!(status.releases && status.changes.is_empty(), "{status:?}");
    drop(s);
    let server = serve(&file);
    let mut a = joined(&server, "joined-release-a", "tester");
    let mut b = joined(&server, "joined-release-b", "ben");
    // (What a program that does not know the lists goes by.)
    let copy = b.state_mut().ready().unwrap().model.sources.file.clone();
    let done = rusqlite::Connection::open(&copy)
        .unwrap()
        .execute(
            "UPDATE ols_meta SET value = '' WHERE key LIKE 'releases_of:%'",
            [],
        )
        .unwrap();
    assert!(done > 0);
    commit(&mut a, "another release");
    run_until(&mut b, |x| {
        let r = x.ready().unwrap();
        r.model.remote.as_ref().unwrap().closed.is_some()
    });
    let raise = |m: &mut Model| {
        let id = m.line.structures[1].id.clone();
        let mut position = m.line.structures[1].position;
        position[2] += 0.5;
        m.apply(
            "moved",
            ohl_session::Command::MoveStructure { id, position },
        )
        .map_err(|e| e.to_string())
    };
    let r = b.state_mut().ready().unwrap();
    let (said, error) = r.status.clone().unwrap();
    assert!(
        error && said.contains("disconnected") && said.contains("nothing to commit"),
        "{said}"
    );
    let e = raise(&mut r.model).unwrap_err();
    assert!(e.contains("disconnected"), "{e}");
    let on_file = |file: &Path| ohl_session::Session::open_read_only(file).unwrap().export();
    assert_eq!(on_file(&copy), on_file(&file));

    // Joined again: in step, its edits taken; the other never stopped.
    drop(b);
    let mut b = joined(&server, "joined-release-again", "ben");
    for h in [&mut a, &mut b] {
        let model = &mut h.state_mut().ready().unwrap().model;
        raise(model).unwrap();
        assert!(model.remote.as_ref().unwrap().closed.is_none());
    }
    drop((a, b));
    server.stop();
}

/// The server refuses (a designer on a protected line; the connection
/// gone): said, and neither the copy nor the server holds anything of it.
#[test]
fn a_refused_library_file_leaves_nothing_half_done() {
    let (server, file) = served("joined-refused", |_| {});
    let mut a = joined(&server, "joined-refused", "tester");
    let mut b = joined(&server, "joined-refused", "ben");
    let r = a.state_mut().ready().unwrap();
    for op in [
        Op::SetUser {
            name: "ben".into(),
            role: ohl_session::Role::Designer,
        },
        Op::ProtectBranch {
            name: "main".into(),
            protected: true,
        },
    ] {
        r.model.project_op("rights", op).unwrap();
    }
    run_until(&mut b, |x| {
        x.ready().is_some_and(|r| r.model.can_edit().is_ok())
    });
    let kind = Model::OBJECT_LIBRARY_KIND;
    // With a file beside the change: not written either.
    let beside = file.with_file_name("beside.csv");
    let r = b.state_mut().ready().unwrap();
    let seq = r.model.session().unwrap().last_seq().unwrap();
    let mut changes = load_types("refused-type");
    changes.file = Some((beside.clone(), "x".into()));
    r.apply_table(TableKind::LoadTypes, changes);
    let (said, error) = r.status.clone().unwrap();
    assert!(error && said.contains("protected"), "{said}");
    assert!(!beside.exists());
    assert!(!has_type(&r.model, "refused-type"));
    assert_eq!(r.model.session().unwrap().last_seq().unwrap(), seq);
    assert_eq!(on_server(&file, kind, "types.ohlo"), None);

    // The server gone: the same.
    server.stop();
    run_until(&mut a, |x| {
        x.ready()
            .is_some_and(|r| r.model.remote.as_ref().unwrap().closed.is_some())
    });
    let (said, error) = saved(&mut a, "late-type");
    assert!(error && said.contains("disconnected"), "{said}");
    let r = a.state_mut().ready().unwrap();
    assert!(!has_type(&r.model, "late-type"));
}

/// The log of `s`: each entry's number, who, what kind, its objects.
fn entries(s: &ohl_session::Session) -> Vec<String> {
    let line = |e: ohl_session::LogEntry| {
        format!(
            "{} {} {} {:?} {:?}",
            e.seq, e.user, e.kind, e.objects, e.undoes
        )
    };
    s.log().unwrap().into_iter().map(line).collect()
}

/// The copy holds the server's entries, no more and no other.
fn in_step(m: &Model, file: &Path) -> Vec<String> {
    let own = entries(m.session().unwrap());
    let server = ohl_session::Session::open_read_only(file).unwrap();
    assert_eq!(own, entries(&server));
    own
}

/// Opening a joined copy writes nothing into it alone, whatever the
/// libraries are (here weather cases of an earlier version, read
/// converted): what the program itself does then (the strings given their
/// insulator types) is on the server too, and the next edit is taken. The
/// undo of an action on many points is the server's, not a run in the
/// background here.
#[test]
fn a_joined_copy_is_opened_and_undone_in_step() {
    let mut weather = String::new();
    let (server, file) = served("joined-in-step", |s| {
        let (name, text) = s.library_files("weather").unwrap().remove(0);
        let old = text.replacen("[[case]]", "[[case]]\nwind_from = \"left\"", 1);
        assert!(crate::model::without_wind_side(&old).is_some());
        s.put_library_file("tester", "weather", &name, &old)
            .unwrap();
        weather = name;
    });
    let mut a = joined(&server, "joined-in-step", "tester");
    let r = a.state_mut().ready().unwrap();
    let opened = in_step(&r.model, &file);
    // Read converted, and not a change of the user's.
    let copy = r.model.library_dir.clone().unwrap().join("weather");
    let text = std::fs::read_to_string(copy.join(&weather)).unwrap();
    assert!(!text.contains("wind_from"));
    r.model.store_libraries().unwrap();
    assert!(on_server(&file, "weather", &weather).is_some_and(|t| t.contains("wind_from")));
    r.model.refresh_project_libraries().unwrap();
    assert_eq!(in_step(&r.model, &file), opened);

    let id = r.model.line.structures[1].id.clone();
    let was = r.model.line.structures[1].position;
    let mut position = was;
    position[2] += 0.5;
    r.model
        .apply(
            "moved",
            ohl_session::Command::MoveStructure { id, position },
        )
        .unwrap();
    // As if it had been an action on many points.
    let seq = r.model.session().unwrap().last_seq().unwrap();
    r.model
        .point_entries
        .insert(seq, crate::lidar_edit::BACKGROUND);
    assert_eq!(crate::lidar_edit::long_undo(&r.model, false), None);
    assert!(r.perform(crate::edit::Action::Undo));
    assert!(r.points_run.is_none());
    assert_eq!(r.model.line.structures[1].position, was);
    in_step(&r.model, &file);
    let s = ohl_session::Session::open_read_only(&file).unwrap();
    assert_eq!(s.line().structures[1].position, was, "on the server");
    drop(a);
    server.stop();
}

/// What cannot go through the server is refused (point clouds) or said to
/// stay in this copy (backgrounds).
#[test]
fn a_joined_copy_says_what_stays_in_it() {
    let (server, _) = served("joined-said", |_| {});
    let mut a = joined(&server, "joined-said", "tester");
    let r = a.state_mut().ready().unwrap();
    r.survey_import = Some(crate::survey_io::ImportDialog::new(&r.model));
    r.backgrounds.drawing = Some(Default::default());
    a.run_steps(4);
    assert!(
        a.query_by_label_contains("point clouds are imported on the hosting computer")
            .is_some()
    );
    assert!(a.query_by_label("Choose a folder…").is_none());
    assert!(a.query_by_label(crate::remote::COPY_ONLY).is_some());
    drop(a);
    server.stop();
}
