// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The working copies of a project's libraries cleaned behind the program
//! ([`crate::library_copies`]): the project holds its libraries, and only
//! what a command deletes leaves it.

use std::collections::BTreeMap;
use std::time::Duration;

use super::*;
use crate::model::{Model, PROJECT_LIBRARIES};

/// Every library file of the project, by kind and name.
fn held(m: &Model) -> BTreeMap<(String, String), String> {
    held_by(m.session().unwrap())
}

fn held_by(s: &ohl_session::Session) -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    for (kind, _) in PROJECT_LIBRARIES {
        for (name, text) in s.library_files(kind).unwrap() {
            out.insert((kind.to_owned(), name), text);
        }
    }
    out
}

/// Files of four more kinds saved in the project: two folders deep, two
/// kinds in one folder.
fn fill(m: &mut Model) {
    let ex = root().join("examples/synthetic-line");
    let work = m.library_dir.clone().unwrap();
    let rules = std::fs::read_to_string(ex.join("clearance-rules.ohlr")).unwrap();
    for (at, text) in [
        ("rules/clearance-rules.ohlr", rules.as_str()),
        ("structures/type-02.T2.loads.csv", "case,load\n"),
        ("structures/type-02.T2.made-cases.toml", "x = 1\n"),
        ("structures/Plugins/invented.toml", "k = 1.0\n"),
    ] {
        std::fs::write(work.join(at), text).unwrap();
    }
    m.store_libraries().unwrap();
}

/// Another library file changed and saved, as a library page does.
fn save_another(m: &mut Model, text: &str) {
    let dir = m.library_dir.clone().unwrap().join("ambient");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("own.ohlta"), text).unwrap();
    m.store_libraries().unwrap();
}

/// One file, a whole kind, the whole folder removed behind the program, then
/// another library saved: the project holds all it held, and so does the
/// folder again.
fn nothing_is_lost(m: &mut Model) {
    fill(m);
    let work = m.library_dir.clone().unwrap();
    let cables = m.sources.library.clone().unwrap();
    let weather = m.sources.weather.clone().unwrap();
    let mut wanted = held(m);
    assert!(wanted.len() >= 6, "{:?}", wanted.keys());
    let lost: [&[PathBuf]; 4] = [
        &[weather],
        std::slice::from_ref(&cables),
        // (As the system cleans: the files go, the folders stay.)
        &[
            work.join("structures/type-02.T2.loads.csv"),
            work.join("structures/type-02.T2.made-cases.toml"),
            work.join("structures/Plugins/invented.toml"),
        ],
        std::slice::from_ref(&work),
    ];
    for (k, lost) in lost.iter().enumerate() {
        for at in *lost {
            if at.is_dir() {
                std::fs::remove_dir_all(at).unwrap();
            } else {
                std::fs::remove_file(at).unwrap();
            }
        }
        let text = format!("# {k}\n");
        save_another(m, &text);
        wanted.insert(("ambient".into(), "own.ohlta".into()), text);
        assert_eq!(held(m), wanted, "{lost:?} removed");
        for (kind, name) in wanted.keys() {
            let at = work.join(crate::model::library_folder(kind)).join(name);
            assert!(at.is_file(), "{}: written again", at.display());
        }
    }
    // Read, not saved: the same.
    std::fs::remove_dir_all(&work).unwrap();
    m.reload_libraries().unwrap();
    assert!(cables.is_dir() && held(m) == wanted);
}

#[test]
fn a_working_copy_cleaned_behind_the_program_takes_nothing_from_the_project() {
    let mut m = synthetic_project("copies-cleaned");
    let file = m.sources.file.clone();
    nothing_is_lost(&mut m);
    let wanted = held(&m);
    drop(m);
    let s = ohl_session::Session::open_read_only(&file).unwrap();
    assert_eq!(held_by(&s), wanted, "in the project file");
}

/// What a command deletes leaves the project, also when other files went
/// by themselves meanwhile; it comes back neither in the folder nor in the
/// project.
#[test]
fn a_library_file_deleted_on_purpose_leaves_the_project() {
    let m = synthetic_project("copies-deleted");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(m, None));
    harness.step();
    let r = harness.state_mut().ready().unwrap();
    fill(&mut r.model);
    let work = r.model.library_dir.clone().unwrap();
    let mut wanted = held(&r.model);
    // The parameter file of a plugin let go (Checks › the design code).
    std::fs::remove_dir_all(work.join("rules")).unwrap();
    crate::codes::forget_parameters(r, "invented").unwrap();
    wanted
        .remove(&("plugin-parameters".into(), "invented.toml".into()))
        .unwrap();
    assert_eq!(held(&r.model), wanted);
    // A file of the string library, by its tables.
    let strings = r.model.sources.insulators.clone().unwrap();
    let own = strings.join("own.ohli");
    std::fs::write(&own, "# none yet\n").unwrap();
    r.model.store_libraries().unwrap();
    assert_eq!(held(&r.model).len(), wanted.len() + 1);
    r.write_insulator_files(&[(own.clone(), None)]);
    assert_eq!(held(&r.model), wanted);
    // The made cases, as OHL-Structure deletes them.
    let made = work.join("structures/type-02.T2.made-cases.toml");
    ohl_structure_edit::working_copy::remove_file(&made).unwrap();
    assert_eq!(r.model.restore_libraries().unwrap(), 0, "it stays away");
    r.model.store_libraries().unwrap();
    wanted
        .remove(&("loads".into(), "type-02.T2.made-cases.toml".into()))
        .unwrap();
    assert_eq!(held(&r.model), wanted);
    r.model.restore_libraries().unwrap();
    assert!(!made.exists() && !own.exists());
    // Made again, then lost: no deletion any more.
    std::fs::write(&made, "x = 2\n").unwrap();
    r.model.store_libraries().unwrap();
    std::fs::remove_file(&made).unwrap();
    r.model.store_libraries().unwrap();
    assert_eq!(held(&r.model).len(), wanted.len() + 1);
    assert_eq!(std::fs::read_to_string(&made).unwrap(), "x = 2\n");
}

/// While the window draws, what is missing is there again soon, as old as it
/// was: nothing is said, nothing read again, and no other program takes it
/// for a new file. Only what cannot be written is said.
#[test]
fn a_cleaned_working_copy_is_written_again_without_a_word() {
    let mut m = synthetic_project("copies-quiet");
    fill(&mut m);
    m.store_libraries().unwrap();
    let work = m.library_dir.clone().unwrap();
    let at = work.join("structures/type-02.T2.loads.csv");
    let hour = std::time::SystemTime::now() - Duration::from_secs(3600);
    let file = std::fs::File::options().write(true).open(&at).unwrap();
    file.set_modified(hour).unwrap();
    m.store_libraries().unwrap();
    let before = std::fs::metadata(&at).unwrap().modified().unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(m, None));
    harness.step();
    let said = harness.state_mut().ready().unwrap().status.clone();
    std::fs::remove_dir_all(&work).unwrap();
    std::thread::sleep(Duration::from_millis(5100));
    harness.step();
    assert_eq!(
        std::fs::metadata(&at).unwrap().modified().unwrap(),
        before,
        "as old as it was"
    );
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.status, said);
    // A file in the place of the folder: it cannot be written.
    std::fs::remove_dir_all(&work).unwrap();
    std::fs::write(&work, "").unwrap();
    assert!(r.model.store_libraries().is_err());
    std::thread::sleep(Duration::from_millis(5100));
    harness.step();
    let (text, error) = harness.state_mut().ready().unwrap().status.clone().unwrap();
    assert!(error && text.contains("working copy"), "{text}");
    std::fs::remove_file(&work).unwrap();
}

/// Joined to a server, the same: neither the server's project nor the
/// joined one loses anything, and a deletion on purpose reaches it.
#[test]
fn a_cleaned_working_copy_takes_nothing_from_a_servers_project() {
    let model = synthetic_project("copies-joined");
    let file = model.sources.file.clone();
    drop(model);
    let server = ohl_server::server::Server::start(
        &file,
        ohl_server::server::Options {
            bind: "127.0.0.1:0".parse().unwrap(),
            ..Default::default()
        },
    )
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-app-copies-joined-{}", std::process::id())),
    );
    let mut app = App::empty(Sources::default(), None);
    app.joined_dir = dir;
    app.join_window = Some(crate::remote::JoinWindow {
        invitation: server.invitation_for("tester").to_string(),
        user: "tester".into(),
        ..Default::default()
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| app);
    h.step();
    h.get_by_label("Join").click();
    run_until(&mut h, |a| {
        a.ready()
            .is_some_and(|r| r.model.remote.is_some() && !r.model.cases.is_empty())
    });
    let r = h.state_mut().ready().unwrap();
    nothing_is_lost(&mut r.model);
    crate::codes::forget_parameters(r, "invented").unwrap();
    let wanted = held(&r.model);
    assert!(!wanted.contains_key(&("plugin-parameters".into(), "invented.toml".into())));
    drop(h);
    server.stop();
    let s = ohl_session::Session::open_read_only(&file).unwrap();
    assert_eq!(held_by(&s), wanted, "in the server's project");
}
