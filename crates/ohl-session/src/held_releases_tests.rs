// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A state brought back leaves the routes on the library releases of their
//! own ([`crate::held_releases`]); of revisions of an older program, which
//! do not keep them (those that do: `revision_releases_tests`).

use super::*;
use crate::country::RouteEntry;
use crate::versions::{Choices, MAIN};

const WIRE: &str = "acsr-drake-26-7";

/// The synthetic line, its route `branch` on a wire 25 % heavier than the
/// model's of the same name (INVENTED), committed.
pub(crate) fn pinned(name: &str) -> (Session, RouteEntry) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-held-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    std::fs::remove_file(&path).ok();
    let mut s = Session::open(&path).unwrap();
    let line = root.join("../../examples/synthetic-line/synthetic-line.ohl.json");
    s.import(&Line::load(&line).unwrap(), "ana").unwrap();
    let wires = root.join("../../libraries/cables/acsr-examples.ohlw");
    let text = std::fs::read_to_string(wires).unwrap();
    s.put_library_file("ana", "cables", "acsr-examples.ohlw", &text)
        .unwrap();
    let entry = RouteEntry {
        kind: "cables".into(),
        file: "acsr-examples.ohlw".into(),
        entry: WIRE.into(),
        version: "0123456789abcdef".into(),
        text: text.replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\""),
        routes: vec!["branch".into()],
    };
    pin(&mut s, &entry, true);
    s.commit("ana", "as imported").unwrap();
    (s, entry)
}

pub(crate) fn pin(s: &mut Session, entry: &RouteEntry, there: bool) {
    let entries = [(entry.id(), there.then(|| entry.clone()))];
    s.library_pins_update_with("ana", &[], &entries, &Default::default(), "pins")
        .unwrap()
        .unwrap();
}

pub(crate) fn shift(s: &mut Session, id: &str) {
    let at = s.line().structure(id).unwrap().position;
    let position = [at[0] + 2.0, at[1], at[2]];
    let id = id.into();
    s.apply("ana", Command::MoveStructure { id, position })
        .unwrap();
}

/// The wire type the route's section is read with, and its largest sag.
pub(crate) fn read_with(s: &Session) -> (String, f64) {
    let line = s.line().reading_wires().into_owned();
    let wire = line.sections.iter().find(|x| x.id == "S3").unwrap();
    let mut cables = ohl_cables::Library::default();
    for (name, text) in s.engine_library_files("cables").unwrap() {
        cables.add_toml(Path::new(&name), &text).unwrap();
    }
    let still = ohl_core::units::Temperature::from_celsius(15.0);
    let case = ohl_weather::WeatherCase::still("15 °C", still);
    let mut whole = s.line().clone();
    whole.set_weather_cases(std::slice::from_ref(&case));
    let at = whole.sections.iter().position(|x| x.id == "S3").unwrap();
    let solved = ohl_line::solve::solve_line(&whole, &cables, &case);
    let sags = solved[at].as_ref().unwrap().spans.iter().map(|x| x.sag);
    (wire.cable.clone(), sags.fold(0.0, f64::max))
}

const STAY: &str = "The library releases of their own that route branch holds stay as they are \
                    now: that revision, of an older program, does not keep them";

/// The project's revisions as an older program made them.
pub(crate) fn older(s: &Session) {
    for r in s.revisions().unwrap() {
        let key = format!("releases_of:{}", r.id);
        s.conn.set_meta(&key, "").unwrap();
    }
}

/// A revert, a branch rolled back, a merge where library files differ and a
/// branch made from a revision: the route on its own wire as before, and said.
#[test]
fn a_state_brought_back_leaves_the_routes_releases() {
    let mut faults: Vec<String> = Vec::new();
    let mut look = |what: &str, s: &Session, was: &(String, f64), said: Option<&str>| {
        let now = read_with(s);
        eprintln!("{what}: {was:?} before, {now:?} after; said: {said:?}");
        if now != *was || s.route_library_entries().len() != 1 {
            faults.push(format!(
                "{what}: route branch read with {now:?}, not {was:?}"
            ));
        }
        if !said.is_some_and(|t| t.contains(STAY)) {
            faults.push(format!("{what}: not said ({said:?})"));
        }
    };
    let note = |s: &Session| s.log().unwrap().last().unwrap().note.clone();
    let notice = |a: Option<Applied>| a.and_then(|a| a.notice);

    let (mut s, _) = pinned("revert");
    let was = read_with(&s);
    shift(&mut s, "T2");
    let moved = s.commit("ana", "T2 moved").unwrap().id;
    older(&s);
    let out = s.revert("ana", &moved, None, &Choices::new()).unwrap();
    look("revert", &s, &was, notice(out.applied).as_deref());
    look("revert, its log entry", &s, &was, note(&s).as_deref());

    let (mut s, _) = pinned("roll-back");
    let first = s.head_revision().unwrap().unwrap();
    shift(&mut s, "T2");
    older(&s);
    let applied = s.roll_back_line("ana", MAIN, &first).unwrap();
    look("roll back", &s, &was, notice(applied).as_deref());

    let (mut s, _) = pinned("merge");
    s.create_branch("ana", "alt", None).unwrap();
    s.checkout("ana", "alt").unwrap();
    shift(&mut s, "T2");
    s.put_library_file("ana", "notes", "of-alt.txt", "INVENTED")
        .unwrap();
    s.commit("ana", "a file more").unwrap();
    s.checkout("ana", MAIN).unwrap();
    shift(&mut s, "T5");
    s.commit("ana", "T5 moved").unwrap();
    older(&s);
    let plan = s.merge_plan("alt", &Choices::new()).unwrap();
    let before = plan.notes.join("\n");
    let out = s.merge("ana", "alt", None, &Choices::new()).unwrap();
    assert!(out.libraries_changed);
    look("merge", &s, &was, notice(out.applied).as_deref());
    look("merge, before it", &s, &was, Some(&before));

    let (mut s, _) = pinned("from-revision");
    let first = s.head_revision().unwrap().unwrap();
    shift(&mut s, "T2");
    s.commit("ana", "T2 moved").unwrap();
    s.create_line("ana", "old", &first).unwrap();
    s.select_line("old").unwrap();
    look("branch from a revision", &s, &was, Some(STAY));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Undoing it, and doing it again, changes nothing of the releases either,
/// and the file read again has them.
#[test]
fn undone_and_redone_the_releases_are_there() {
    let (mut s, entry) = pinned("undo");
    shift(&mut s, "T2");
    let moved = s.commit("ana", "T2 moved").unwrap().id;
    s.revert("ana", &moved, None, &Choices::new()).unwrap();
    s.undo("ana").unwrap();
    assert_eq!(s.route_library_entries(), std::slice::from_ref(&entry));
    s.redo("ana").unwrap();
    assert_eq!(s.route_library_entries(), [entry]);
    assert_eq!(s.line().route_libraries.of_route("branch"), 1);
}

/// A route that comes back without the releases it held: NOT CHECKED, its
/// results out of date. One that never held any comes back without a word.
#[test]
fn a_route_back_without_its_releases_is_not_checked() {
    for held in [true, false] {
        let (mut s, entry) = pinned(if held { "back" } else { "back-never" });
        if !held {
            // Another route's.
            let other = RouteEntry {
                routes: vec!["main".into()],
                ..entry.clone()
            };
            pin(&mut s, &other, true);
        }
        let first = s.head_revision().unwrap().unwrap();
        let route = if held { "branch" } else { "third" };
        if !held {
            let r = ohl_line::Route {
                id: "third".into(),
                ..s.line().routes[0].clone()
            };
            let value = serde_json::to_value(&r).unwrap();
            let (kind, id) = (Kind::Route, "third".to_owned());
            let put = Command::Put {
                kind,
                id,
                value,
                ord: None,
            };
            s.apply("ana", put).unwrap();
        }
        let with = if held {
            first
        } else {
            s.commit("ana", "a third").unwrap().id
        };
        s.apply(
            "ana",
            Command::Delete {
                kind: Kind::Route,
                id: route.into(),
                confirm: true,
            },
        )
        .unwrap();
        // As the pins moved meanwhile leave it: of the routes there are.
        if held {
            pin(&mut s, &entry, false);
        }
        s.commit("ana", "a route less").unwrap();
        let applied = s.roll_back_line("ana", MAIN, &with).unwrap().unwrap();
        let said = applied.notice.unwrap_or_default();
        let stale = s.stale_routes().unwrap();
        eprintln!("held {held}: {said}");
        let want = format!("NOT CHECKED: route {route} is back without the library releases it");
        assert_eq!(said.contains(&want), held, "{said}");
        assert_eq!(said.contains("(wires)"), held, "{said}");
        assert_eq!(stale.contains_key(route), held, "{stale:?}");
    }
}

/// A bundle imported into a branch that is there: its head becomes the
/// branch's state, the routes' releases stay, and its log says so.
#[test]
fn a_bundle_into_a_branch_leaves_the_routes_releases() {
    let (mut s, entry) = pinned("bundle");
    s.create_line("ana", "alt", MAIN).unwrap();
    let was = read_with(&s);
    shift(&mut s, "T2");
    s.commit("ana", "T2 moved").unwrap();
    older(&s);
    let bundle = s.export_bundle(MAIN).unwrap();
    s.import_bundle("ana", &bundle, Some("alt")).unwrap();
    let at = s.line().structure("T2").unwrap().position;
    s.select_line("alt").unwrap();
    assert_eq!(s.line().structure("T2").unwrap().position, at);
    assert_eq!(s.route_library_entries(), [entry]);
    assert_eq!(read_with(&s), was);
    let note = s.log().unwrap().last().unwrap().note.clone();
    let note = note.unwrap_or_default();
    assert!(note.contains("bundle main imported; "), "{note}");
    assert!(note.contains(STAY), "{note}");
}
