// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What belongs to a route goes where its route goes
//! ([`crate::routes_moved`]).

use super::*;
use crate::country::RouteEntry;
use crate::held_releases_tests::{pin, pinned, read_with};
use crate::versions::{Choices, MAIN};

fn rename(s: &mut Session, id: &str, new_id: &str) -> Applied {
    let kind = Kind::Route;
    let (id, new_id) = (id.into(), new_id.into());
    s.apply("ana", Command::Rename { kind, id, new_id })
        .unwrap()
}

fn delete(s: &mut Session, id: &str) -> Applied {
    let (kind, id, confirm) = (Kind::Route, id.into(), true);
    s.apply("ana", Command::Delete { kind, id, confirm })
        .unwrap()
}

/// A route typed: made anew under `id`.
fn typed(s: &mut Session, id: &str) -> Applied {
    let r = ohl_line::Route {
        id: id.into(),
        ..s.line().routes[0].clone()
    };
    let put = Command::Put {
        kind: Kind::Route,
        id: id.into(),
        value: serde_json::to_value(&r).unwrap(),
        ord: None,
    };
    s.apply("ana", put).unwrap()
}

/// The routes of the entries in use, and of those kept.
fn on(s: &Session) -> (Vec<String>, Vec<String>) {
    let of = |e: Vec<RouteEntry>| e.into_iter().flat_map(|e| e.routes).collect();
    (of(s.route_library_entries()), of(s.route_entries_kept()))
}

fn both(r: &str) -> (Vec<String>, Vec<String>) {
    (vec![r.into()], vec![r.into()])
}

fn none() -> (Vec<String>, Vec<String>) {
    Default::default()
}

fn kept(r: &str) -> (Vec<String>, Vec<String>) {
    (vec![], vec![r.into()])
}

/// The line in memory is the one made of its objects again.
fn whole(s: &Session) {
    assert_eq!(s.line(), &crate::line_of(&s.objects).unwrap());
}

const NOT_TAKEN: &str = "route branch is a new route: the library entries of its own that a \
                         deleted route branch had (wires) are not taken over";

#[test]
fn a_route_renamed_keeps_its_own_entries() {
    let (mut s, _) = pinned("renamed");
    let was = read_with(&s);
    rename(&mut s, "branch", "spur");
    assert_eq!(on(&s), both("spur"));
    assert_eq!(read_with(&s), was);
    whole(&s);
    s.undo("ana").unwrap();
    assert_eq!(on(&s), both("branch"));
    assert_eq!(read_with(&s), was);
    s.redo("ana").unwrap();
    assert_eq!(on(&s), both("spur"));
    assert_eq!(read_with(&s), was);
    whole(&s);
}

/// The releases taken after the rename follow its undo too.
#[test]
fn a_rename_undone_after_the_releases_moved() {
    let (mut s, entry) = pinned("renamed-moved");
    rename(&mut s, "branch", "spur");
    let other = RouteEntry {
        version: "fedcba9876543210".into(),
        text: entry.text.replace("1.3675", "1.4"),
        routes: vec!["spur".into()],
        ..entry.clone()
    };
    pin(&mut s, &entry, false);
    pin(&mut s, &other, true);
    let was = read_with(&s);
    let seq = (s.log().unwrap().iter())
        .rev()
        .find(|e| e.kind == "do")
        .unwrap()
        .seq;
    s.rollback("ana", seq).unwrap();
    assert_eq!(on(&s), both("branch"));
    assert_eq!(s.route_library_entries()[0].version, other.version);
    assert_eq!(read_with(&s), was);
    whole(&s);
}

/// A deleted route's entries are nobody's, and there again with it.
#[test]
fn a_deleted_routes_entries_wait_for_it() {
    let (mut s, _) = pinned("deleted");
    let was = read_with(&s);
    let names = s.engine_library_names();
    delete(&mut s, "branch");
    assert_eq!(on(&s), kept("branch"));
    assert!(s.line().route_libraries.sets.is_empty());
    let files = s.engine_library_files("cables").unwrap();
    assert_eq!(files.len() + 1, names.len(), "{names:?}");
    assert_eq!(s.engine_library_names().len(), files.len());
    whole(&s);
    s.undo("ana").unwrap();
    assert_eq!(on(&s), both("branch"));
    assert_eq!(read_with(&s), was);
    whole(&s);
}

/// A new route under the id of one deleted starts without its entries, and
/// that is said; each undo finds what was there.
#[test]
fn a_new_route_of_the_id_does_not_take_them() {
    let (mut s, _) = pinned("typed");
    let was = read_with(&s);
    delete(&mut s, "branch");
    let a = typed(&mut s, "branch");
    assert_eq!(on(&s), none());
    assert_eq!(a.notice.as_deref(), Some(NOT_TAKEN));
    let note = s.log().unwrap().last().unwrap().note.clone();
    assert!(note.is_some_and(|n| n.contains(NOT_TAKEN)));
    whole(&s);
    s.undo("ana").unwrap();
    assert_eq!(on(&s), kept("branch"));
    s.redo("ana").unwrap();
    assert_eq!(on(&s), none());
    s.undo("ana").unwrap();
    s.undo("ana").unwrap();
    assert_eq!(on(&s), both("branch"));
    assert_eq!(read_with(&s), was);
    whole(&s);
}

/// So does another route renamed onto it.
#[test]
fn a_route_renamed_onto_the_id_does_not_take_them() {
    let (mut s, entry) = pinned("onto");
    typed(&mut s, "third");
    delete(&mut s, "branch");
    let a = rename(&mut s, "third", "branch");
    assert_eq!(on(&s), none());
    assert!(a.notice.is_some_and(|n| n.contains(NOT_TAKEN)));
    s.undo("ana").unwrap();
    assert_eq!(on(&s), kept("branch"));
    // With entries of its own: those go with it.
    let third = RouteEntry {
        version: "fedcba9876543210".into(),
        routes: vec!["third".into()],
        ..entry.clone()
    };
    pin(&mut s, &third, true);
    rename(&mut s, "third", "branch");
    let now = s.route_entries_kept();
    assert_eq!(now.len(), 1);
    assert_eq!(
        (&now[0].version, &now[0].routes),
        (&third.version, &entry.routes)
    );
    s.undo("ana").unwrap();
    assert_eq!(s.route_entries_kept().len(), 2);
    assert_eq!(on(&s).0, ["third"]);
    whole(&s);
}

/// A merge brings a rename: the entries follow. A route typed on the branch
/// under the id of one deleted takes none, and is NOT CHECKED.
#[test]
fn a_merge_brings_what_became_of_the_routes() {
    let (mut s, _) = pinned("merged");
    let was = read_with(&s);
    s.create_line("ana", "alt", MAIN).unwrap();
    s.select_line("alt").unwrap();
    rename(&mut s, "branch", "spur");
    s.commit("ana", "renamed").unwrap();
    s.select_line(MAIN).unwrap();
    let a = s.merge("ana", "alt", None, &Choices::new()).unwrap();
    assert_eq!(on(&s), both("spur"));
    assert_eq!(read_with(&s), was);
    let said = a.applied.unwrap().notice.unwrap_or_default();
    assert!(!said.contains("NOT CHECKED"), "{said}");
    whole(&s);

    let (mut s, _) = pinned("merged-typed");
    delete(&mut s, "branch");
    s.commit("ana", "a route less").unwrap();
    s.create_line("ana", "alt", MAIN).unwrap();
    s.select_line("alt").unwrap();
    typed(&mut s, "branch");
    assert_eq!(on(&s), none());
    s.commit("ana", "another one").unwrap();
    s.select_line(MAIN).unwrap();
    assert_eq!(on(&s), kept("branch"));
    let want = "NOT CHECKED: route branch comes as a new route, without the library releases of \
                a deleted one (wires)";
    let plan = s.merge_plan("alt", &Choices::new()).unwrap();
    assert!(
        plan.notes.iter().any(|n| n.contains(want)),
        "{:?}",
        plan.notes
    );
    let a = s.merge("ana", "alt", None, &Choices::new()).unwrap();
    assert_eq!(on(&s), none());
    let said = a.applied.unwrap().notice.unwrap_or_default();
    assert!(said.contains(want), "{said}");
    assert!(s.stale_routes().unwrap().contains_key("branch"));
    whole(&s);
}

/// A route given back on a branch, whose entries wait there, finds them on
/// main too.
#[test]
fn a_merge_brings_a_route_back_to_its_entries() {
    let (mut s, _) = pinned("merged-back");
    let was = read_with(&s);
    delete(&mut s, "branch");
    let gone = s.commit("ana", "a route less").unwrap().id;
    s.create_line("ana", "alt", MAIN).unwrap();
    s.select_line("alt").unwrap();
    s.revert("ana", &gone, None, &Choices::new()).unwrap();
    assert_eq!(on(&s), both("branch"));
    s.select_line(MAIN).unwrap();
    let a = s.merge("ana", "alt", None, &Choices::new()).unwrap();
    assert_eq!(on(&s), both("branch"));
    assert_eq!(read_with(&s), was);
    let said = a.applied.unwrap().notice.unwrap_or_default();
    assert!(!said.contains("NOT CHECKED"), "{said}");
}

/// `branch` as offline work brings a rename back: deleted, `spur` made with
/// all that was on it, `change` done to it.
fn in_puts(s: &mut Session, change: impl Fn(&mut ohl_line::Route)) -> Applied {
    let (kind, id, confirm) = (Kind::Route, "branch".into(), true);
    let mut commands = vec![Command::Delete { kind, id, confirm }];
    let mut put = |kind: Kind, id: &str, value: Value| {
        let (id, ord) = (id.into(), None);
        commands.push(Command::Put {
            kind,
            id,
            value,
            ord,
        });
    };
    let mut line = s.line().clone();
    let r = (line.routes.iter_mut()).find(|r| r.id == "branch").unwrap();
    r.id = "spur".into();
    change(r);
    put(Kind::Route, "spur", serde_json::to_value(&*r).unwrap());
    let alignments = line.alignments.iter_mut();
    for a in alignments.filter(|a| a.route == "branch") {
        a.route = "spur".into();
        put(Kind::Alignment, &a.id, serde_json::to_value(&*a).unwrap());
    }
    for x in &mut line.structures {
        let on = x.routes.iter_mut().filter(|r| *r == "branch");
        if on.map(|r| *r = "spur".into()).count() > 0 {
            put(Kind::Structure, &x.id, serde_json::to_value(&*x).unwrap());
        }
    }
    s.apply("ana", Command::Batch { commands }).unwrap()
}

const UNSURE: &str = "NOT CHECKED: route spur may be route branch under another id: its library \
                      releases (wires) are not taken over";

/// A rename told as a deletion and one made is one where nothing but the id
/// changed; else it is not certain: a new route, said and marked.
#[test]
fn a_rename_told_in_puts_is_one_where_it_is_certain() {
    let (mut s, _) = pinned("puts");
    let was = read_with(&s);
    let a = in_puts(&mut s, |_| {});
    assert_eq!(on(&s), both("spur"));
    assert_eq!(read_with(&s), was);
    assert!(!a.notice.unwrap_or_default().contains("NOT CHECKED"));
    whole(&s);
    s.undo("ana").unwrap();
    assert_eq!(on(&s), both("branch"));

    let a = in_puts(&mut s, |r| r.name = "Another".into());
    assert_eq!(on(&s), kept("branch"));
    assert!(a.notice.is_some_and(|n| n.contains(UNSURE)));
    assert!(s.stale_routes().unwrap().contains_key("spur"));
    whole(&s);
    for _ in 0..2 {
        s.undo("ana").unwrap();
        assert_eq!(on(&s), both("branch"));
        assert_eq!(read_with(&s), was);
        s.redo("ana").unwrap();
        assert_eq!(on(&s), kept("branch"));
        whole(&s);
    }
}

/// A route renamed and changed in one step is the same one, taken back and
/// done again too, with library entries of its own or without.
#[test]
fn a_route_renamed_and_changed_is_the_same_when_taken_back() {
    for entries in [true, false] {
        let (mut s, entry) = pinned(if entries { "both-with" } else { "both-without" });
        if !entries {
            pin(&mut s, &entry, false);
        }
        s.set_user("ana", "ben", Role::Designer).unwrap();
        let set = |r: &str| BTreeSet::from([r.to_owned()]);
        s.set_working_set("ben", Some(set("branch"))).unwrap();
        let mut r = s
            .line()
            .routes
            .iter()
            .find(|r| r.id == "branch")
            .unwrap()
            .clone();
        r.id = "spur".into();
        r.name = "Another".into();
        let commands = vec![
            Command::Rename {
                kind: Kind::Route,
                id: "branch".into(),
                new_id: "spur".into(),
            },
            Command::Put {
                kind: Kind::Route,
                id: "spur".into(),
                value: serde_json::to_value(&r).unwrap(),
                ord: None,
            },
        ];
        s.apply("ana", Command::Batch { commands }).unwrap();
        let of = |r: &str| if entries { both(r) } else { (vec![], vec![]) };
        for _ in 0..2 {
            assert_eq!(on(&s), of("spur"));
            assert_eq!(s.working_set("ben"), Some(&set("spur")));
            s.undo("ana").unwrap();
            assert_eq!(on(&s), of("branch"));
            assert_eq!(s.working_set("ben"), Some(&set("branch")));
            s.redo("ana").unwrap();
        }
        whole(&s);
    }
}

/// Two routes deleted, one made with the alignments of both: which it is, is
/// not certain. So with one's alignments parted between two.
#[test]
fn two_routes_that_may_be_one_are_never_taken_for_it() {
    let (mut s, entry) = pinned("two-may-be");
    let main = RouteEntry {
        routes: vec!["branch".into(), "main".into()],
        ..entry.clone()
    };
    pin(&mut s, &entry, false);
    pin(&mut s, &main, true);
    let mut line = s.line().clone();
    let mut commands: Vec<Command> = ["branch", "main"]
        .map(|id| (Kind::Route, id.to_owned(), true))
        .map(|(kind, id, confirm)| Command::Delete { kind, id, confirm })
        .into();
    let mut r = line.routes[0].clone();
    r.id = "one".into();
    let ord = None;
    let put = |kind: Kind, id: &str, value: Value| Command::Put {
        kind,
        id: id.into(),
        value,
        ord,
    };
    commands.push(put(Kind::Route, "one", serde_json::to_value(&r).unwrap()));
    for a in &mut line.alignments {
        a.route = "one".into();
        commands.push(put(
            Kind::Alignment,
            &a.id,
            serde_json::to_value(&*a).unwrap(),
        ));
    }
    let a = s.apply("ana", Command::Batch { commands }).unwrap();
    let want = "NOT CHECKED: route one may be one of routes branch, main under another id: their \
                library releases (wires) are not taken over";
    let said = a.notice.unwrap_or_default();
    assert!(said.contains(want), "{said}");
    assert_eq!(on(&s), (vec![], vec!["branch".into(), "main".into()]));
    whole(&s);
    s.undo("ana").unwrap();
    assert_eq!(on(&s).0, ["branch", "main"]);
}

/// Renamed and changed on a branch: certain where the branch holds the
/// entries on the new id, not where only its revision is brought in.
#[test]
fn a_merge_guesses_no_rename() {
    for by_revision in [false, true] {
        let (mut s, _) = pinned(if by_revision { "guess-r" } else { "guess" });
        s.create_line("ana", "alt", MAIN).unwrap();
        s.select_line("alt").unwrap();
        rename(&mut s, "branch", "spur");
        let mut r = s
            .line()
            .routes
            .iter()
            .find(|r| r.id == "spur")
            .unwrap()
            .clone();
        r.name = "Another".into();
        let put = Command::Put {
            kind: Kind::Route,
            id: "spur".into(),
            value: serde_json::to_value(&r).unwrap(),
            ord: None,
        };
        s.apply("ana", put).unwrap();
        let id = s.commit("ana", "renamed, changed").unwrap().id;
        s.select_line(MAIN).unwrap();
        let other = if by_revision { id.as_str() } else { "alt" };
        let plan = s.merge_plan(other, &Choices::new()).unwrap();
        let planned = plan.notes.iter().any(|n| n.starts_with(UNSURE));
        assert_eq!(planned, by_revision, "{:?}", plan.notes);
        let a = s.merge("ana", other, None, &Choices::new()).unwrap();
        let said = a.applied.unwrap().notice.unwrap_or_default();
        assert_eq!(said.contains(UNSURE), by_revision, "{said}");
        let marked = s.stale_routes().unwrap().contains_key("spur");
        match by_revision {
            true => assert!(on(&s) == kept("branch") && marked),
            false => assert_eq!(on(&s), both("spur")),
        }
        whole(&s);
    }
}

/// The working sets, the marks out of date and a branch's routes name it by
/// its new id; a unit that fails leaves them.
#[test]
fn the_lists_of_routes_follow() {
    let (mut s, _) = pinned("lists");
    s.set_user("ana", "ben", Role::Designer).unwrap();
    let set = |r: &str| BTreeSet::from([r.to_owned()]);
    s.set_working_set("ben", Some(set("branch"))).unwrap();
    let marks = BTreeMap::from([("branch".to_owned(), "INVENTED".to_owned())]);
    let seq = s.last_seq().unwrap();
    Session::write_stale(&*s.conn, seq, "ana", &marks).unwrap();
    let failed: Result<(), _> = s.unit(|s| {
        rename(s, "branch", "spur");
        assert_eq!(s.working_set("ben"), Some(&set("spur")));
        Err(refused("not kept"))
    });
    failed.unwrap_err();
    assert_eq!(s.working_set("ben"), Some(&set("branch")));
    assert!(s.stale_routes().unwrap().contains_key("branch"));
    rename(&mut s, "branch", "spur");
    for _ in 0..2 {
        assert_eq!(s.working_set("ben"), Some(&set("spur")));
        let stale = s.stale_routes().unwrap();
        assert_eq!(stale.keys().collect::<Vec<_>>(), ["spur"]);
        // (As the file has them.)
        s.read_shared().unwrap();
    }
    s.undo("ana").unwrap();
    assert_eq!(s.working_set("ben"), Some(&set("branch")));
}
