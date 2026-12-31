// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A revision keeps which library releases its routes held
//! ([`crate::revision_releases`]).

use super::*;
use crate::country::RouteEntry;
use crate::held_releases_tests::{older, pinned, read_with, shift};
use crate::impact::{ImpactOptions, engineering_impact};
use crate::revision_releases::{HeldAt, release_changes};
use crate::versions::{Choices, MAIN, diff};

/// Another release of `entry`: 10 % heavier than the model's (INVENTED).
fn next(entry: &RouteEntry) -> RouteEntry {
    RouteEntry {
        version: "fedcba9876543210".into(),
        text: entry.text.replace("\"1.3675 lbm/ft\"", "\"1.2034 lbm/ft\""),
        ..entry.clone()
    }
}

/// The route's release changed from `a` to `b`.
fn moved(s: &mut Session, a: &RouteEntry, b: &RouteEntry) {
    let entries = [(a.id(), None), (b.id(), Some(b.clone()))];
    s.library_pins_update_with("ana", &[], &entries, &Default::default(), "pins")
        .unwrap()
        .unwrap();
}

/// A project whose route changes its release between two revisions, the
/// first's and the last's ids: the release changed, then T2 moved.
fn two(name: &str) -> (Session, [RouteEntry; 2], [String; 2]) {
    let (mut s, a) = pinned(name);
    let b = next(&a);
    let first = s.head_revision().unwrap().unwrap();
    moved(&mut s, &a, &b);
    shift(&mut s, "T2");
    let last = s.commit("ana", "T2 moved").unwrap().id;
    (s, [a, b], [first, last])
}

const CHANGE: &str = "Route branch: wire acsr-drake-26-7 of file acsr-examples.ohlw, from version \
                      01234567 to version fedcba98";

#[test]
fn each_revision_keeps_what_its_routes_held() {
    let (mut s, [a, b], [first, last]) = two("kept");
    let of = |s: &Session, id: &str| s.releases_of(id).unwrap().unwrap().entries;
    assert_eq!(of(&s, &first), std::slice::from_ref(&a));
    assert_eq!(of(&s, &last), std::slice::from_ref(&b));
    // Nothing of it changed: the same list, once.
    shift(&mut s, "T5");
    let third = s.commit("ana", "T5 moved").unwrap().id;
    let h = |id: &str| s.releases_hash(id).unwrap().unwrap();
    assert_eq!(h(&last), h(&third));
    assert_ne!(h(&first), h(&last));

    // The names of a network's releases, of the routes that hold one.
    let names = |r: &str| {
        let of = |route: &str| {
            (
                route.to_owned(),
                [("cables".to_owned(), r.to_owned())].into(),
            )
        };
        [of("branch"), of("gone")].into()
    };
    s.set_release_names(names("P2"));
    shift(&mut s, "T5");
    let named = s.commit("ana", "T5 again").unwrap().id;
    let held = s.releases_held(HeldAt::Revision(&named)).unwrap();
    assert_eq!(held.names.len(), 1);
    assert_eq!(held.names["branch"]["cables"], "P2");

    // A project without any: none held, which is known.
    let (mut s, a) = pinned("none");
    crate::held_releases_tests::pin(&mut s, &a, false);
    shift(&mut s, "T2");
    let bare = s.commit("ana", "none").unwrap().id;
    assert_eq!(s.releases_of(&bare).unwrap(), Some(Default::default()));
    let check = s.check_route_histories().unwrap();
    assert_eq!((check.releases_kept, check.problems.len()), (2, 0));

    // Of an older program: not kept, those held now, and marked so.
    let (s, [_, b], [first, _]) = two("older");
    older(&s);
    assert_eq!(s.releases_of(&first).unwrap(), None);
    let held = s.releases_held(HeldAt::Revision(&first)).unwrap();
    assert!(held.now && held.entries == [b]);
    assert_eq!(s.check_route_histories().unwrap().releases_kept, 0);
}

/// A route's release changed and nothing else: a commit records it, so that a
/// revision or a tag made then says what the routes held. Changed and changed
/// back, or nothing changed: nothing to commit.
#[test]
fn a_release_changed_alone_is_committed() {
    let (mut s, a) = pinned("alone");
    let b = next(&a);
    let refused = |s: &mut Session| {
        let status = s.status().unwrap();
        assert!(status.is_clean() && status.summary() == "no differences");
        assert_eq!(s.status_counts().unwrap().1, 0);
        let e = s.commit("ana", "again").unwrap_err().to_string();
        assert!(e.contains("nothing to commit"), "{e}");
    };
    refused(&mut s);
    moved(&mut s, &a, &b);
    moved(&mut s, &b, &a);
    refused(&mut s);

    let first = s.head_revision().unwrap().unwrap();
    moved(&mut s, &a, &b);
    let status = s.status().unwrap();
    assert!(status.releases && status.changes.is_empty());
    let (objects, others, words, _) = s.status_counts().unwrap();
    assert_eq!((objects, others), (0, 1));
    assert_eq!(words, "library releases of routes changed");
    let last = s.commit("ana", "another release").unwrap().id;
    s.tag("ana", "issued", None, "").unwrap();
    refused(&mut s);
    let held = s.releases_held(HeldAt::Revision("issued")).unwrap();
    assert_eq!(held.entries, std::slice::from_ref(&b));
    assert_eq!(
        s.revision_state(&first).unwrap(),
        s.revision_state(&last).unwrap()
    );
    assert!(s.check_route_histories().unwrap().problems.is_empty());

    // The route renamed: its release is as it was; none any more: changed.
    let (kind, id, new_id) = (Kind::Route, "branch".into(), "spur".into());
    s.apply("ana", Command::Rename { kind, id, new_id })
        .unwrap();
    assert!(!s.status().unwrap().releases);
    s.commit("ana", "renamed").unwrap();
    let own = s.route_library_entries().remove(0);
    crate::held_releases_tests::pin(&mut s, &own, false);
    assert!(s.status().unwrap().releases);
    s.commit("ana", "the line's own").unwrap();
    refused(&mut s);
    crate::held_releases_tests::pin(&mut s, &own, true);
    assert!(s.status().unwrap().releases);

    // Of an older program's revision it is not known what it held.
    let (mut s, a) = pinned("alone-older");
    older(&s);
    moved(&mut s, &a, &next(&a));
    refused(&mut s);
}

/// The differences name the release changed, and the impact solves each side
/// with what it held, though nothing else changed there.
#[test]
fn a_comparison_reads_each_side_with_what_it_held() {
    let (mut s, [a, b], [first, last]) = two("compared");
    let state = |s: &Session, id: &str| s.revision_state(id).unwrap();
    let held = |s: &Session, id: &str| s.releases_held(HeldAt::Revision(id)).unwrap();
    let words = |s: &Session, x: &str, y: &str| -> Vec<String> {
        let (hx, hy) = (held(s, x), held(s, y));
        (release_changes([&state(s, x), &state(s, y)], [&hx, &hy]).iter())
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(words(&s, &first, &last), [CHANGE]);
    assert!(words(&s, &last, &last).is_empty());

    let now = read_with(&s).1;
    moved(&mut s, &b, &a);
    let then = read_with(&s).1;
    moved(&mut s, &a, &b);
    let still = ohl_core::units::Temperature::from_celsius(15.0);
    let case = ohl_weather::WeatherCase::still("15 °C", still);
    // The same line on both sides: only the release differs.
    let (x, y) = (state(&s, &last), state(&s, &last));
    let (hx, hy) = (held(&s, &first), held(&s, &last));
    let impact = engineering_impact(
        &x,
        &y,
        &diff(&x, &y),
        &ImpactOptions {
            case: &case,
            cases: std::slice::from_ref(&case),
            fallback_cables: None,
            route_entries: [&hx.entries, &hy.entries],
            ground: None,
            max_sections: 100,
            time_limit: std::time::Duration::from_secs(60),
        },
    );
    let touched: Vec<&str> = impact.sections.iter().map(|x| x.section.as_str()).collect();
    // (S1 through the jumper between them: its wire is the line's.)
    assert_eq!(touched, ["S1", "S3"]);
    let sag = |f: Option<crate::impact::Figures>| f.unwrap().max_sag;
    let x = &impact.sections[0];
    assert!((sag(x.before) - sag(x.after)).abs() < 1e-9, "{x:?}");
    let x = &impact.sections[1];
    assert!((sag(x.before) - then).abs() < 1e-9, "{x:?}, {then}");
    assert!((sag(x.after) - now).abs() < 1e-9, "{x:?}, {now}");
    assert!((then - now).abs() > 0.01);

    // The route renamed since: its release is no change; one changed too is
    // named by its new id; the line's own again.
    let (kind, id, new_id) = (Kind::Route, "branch".into(), "spur".into());
    s.apply("ana", Command::Rename { kind, id, new_id })
        .unwrap();
    let renamed = s.commit("ana", "renamed").unwrap().id;
    assert!(words(&s, &last, &renamed).is_empty());
    let change = CHANGE.replace("branch", "spur");
    assert_eq!(words(&s, &first, &renamed), [change]);
    let own = s.route_library_entries().remove(0);
    crate::held_releases_tests::pin(&mut s, &own, false);
    shift(&mut s, "T5");
    let bare = s.commit("ana", "the line's own").unwrap().id;
    let change = "Route spur: wire acsr-drake-26-7 of file acsr-examples.ohlw, from version \
                  fedcba98 to the line's own";
    assert_eq!(words(&s, &renamed, &bare), [change]);
}

/// A state brought back leaves the releases to the pins: what it had
/// otherwise is named; nothing is said where it had the same.
#[test]
fn a_state_brought_back_names_what_it_held_otherwise() {
    let notice = |a: Option<Applied>| a.and_then(|a| a.notice).unwrap_or_default();
    let stay = "The library releases of their own that route branch holds stay as they are now, \
                not as what is brought in had them\n";

    let (mut s, [_, b], [first, last]) = two("back");
    let was = read_with(&s);
    let out = s.revert("ana", &last, None, &Choices::new()).unwrap();
    let said = notice(out.applied);
    assert!(said.contains(stay) && said.contains(CHANGE), "{said}");
    let note = s.log().unwrap().last().unwrap().note.clone();
    let note = note.unwrap_or_default();
    assert!(note.contains(stay.trim_end()), "{note}");
    assert_eq!(s.route_library_entries(), std::slice::from_ref(&b));
    assert_eq!(read_with(&s), was);
    shift(&mut s, "T5");
    let applied = s.roll_back_line("ana", MAIN, &first).unwrap();
    let said = notice(applied);
    assert!(said.contains(stay) && said.contains(CHANGE), "{said}");
    assert_eq!(s.route_library_entries(), std::slice::from_ref(&b));

    // The same as now: nothing to say.
    shift(&mut s, "T5");
    let same = s.commit("ana", "T5 moved").unwrap().id;
    shift(&mut s, "T2");
    let applied = s.roll_back_line("ana", MAIN, &same).unwrap();
    assert_eq!(notice(applied), "");

    // A merge: only what the branch itself changed of them.
    let (mut s, [_, b], _) = two("merged");
    s.create_branch("ana", "alt", None).unwrap();
    s.checkout("ana", "alt").unwrap();
    shift(&mut s, "T2");
    s.commit("ana", "T2 again").unwrap();
    s.checkout("ana", MAIN).unwrap();
    let c = RouteEntry {
        version: "00aa00aa00aa00aa".into(),
        ..b.clone()
    };
    moved(&mut s, &b, &c);
    shift(&mut s, "T5");
    s.commit("ana", "T5 moved, another release").unwrap();
    let plan = s.merge_plan("alt", &Choices::new()).unwrap();
    assert!(
        !plan.notes.iter().any(|n| n.contains("library releases")),
        "{:?}",
        plan.notes
    );
    s.checkout("ana", "alt").unwrap();
    let d = RouteEntry {
        version: "11bb11bb11bb11bb".into(),
        ..b.clone()
    };
    moved(&mut s, &b, &d);
    shift(&mut s, "T2");
    s.commit("ana", "a release of its own").unwrap();
    s.checkout("ana", MAIN).unwrap();
    let plan = s.merge_plan("alt", &Choices::new()).unwrap();
    let before = plan.notes.join("\n");
    let out = s.merge("ana", "alt", None, &Choices::new()).unwrap();
    for said in [before, notice(out.applied)] {
        assert!(said.contains(stay), "{said}");
        assert!(
            said.contains("from version 11bb11bb to version 00aa00aa"),
            "{said}"
        );
    }
    assert_eq!(s.route_library_entries(), [c]);
}

/// A bundle carries the lists of its revisions, only where a route held
/// anything; one cut short is refused.
#[test]
fn a_bundle_carries_them() {
    let (s, [a, b], [first, last]) = two("bundled");
    let bundle = s.export_bundle(MAIN).unwrap();
    let empty = |name: &str| {
        let dir = std::env::temp_dir().join(format!("ohl-releases-{}-{name}", std::process::id()));
        let dir = crate::temp_dirs::removed_at_end(dir);
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let mut t = Session::open(&dir.join("t.ohl")).unwrap();
        let line = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json");
        t.import(&Line::load(&line).unwrap(), "ana").unwrap();
        t
    };
    let mut t = empty("whole");
    t.import_bundle("ana", &bundle, Some("from-there")).unwrap();
    let of = |id: &str| t.releases_of(id).unwrap().unwrap().entries;
    assert_eq!((of(&first), of(&last)), (vec![a], vec![b]));
    assert_eq!(t.check_route_histories().unwrap().releases_kept, 2);

    // One text of a list missing: refused, nothing taken.
    let list = s.releases_hash(&last).unwrap().unwrap();
    let mut cut = bundle.clone();
    cut.blobs.remove(&list).unwrap();
    let mut t = empty("cut");
    let e = t.import_bundle("ana", &cut, None).unwrap_err().to_string();
    assert!(e.contains("a list is missing"), "{e}");
    assert!(t.releases_of(&last).unwrap().is_none());

    // No route with any, and revisions of an older program: nothing more in
    // it.
    older(&s);
    let plain = s.export_bundle(MAIN).unwrap();
    let more = bundle.blobs.len() - plain.blobs.len();
    assert_eq!(more, 5, "two lists, two wires, which is whose");
    let mut t = empty("older");
    t.import_bundle("ana", &plain, Some("from-there")).unwrap();
    assert!(t.releases_of(&last).unwrap().is_none());
}

/// What keeping them costs on a large line (`OHL_ROUTES_BENCH_FILE`: a
/// project file to start from, e.g. a synthetic country): a commit whole,
/// its part for the releases, and the bytes kept. Prints them; run by hand,
/// optimised.
#[test]
#[ignore = "a measurement, run by hand"]
fn bench_what_keeping_them_costs() {
    let from = std::env::var("OHL_ROUTES_BENCH_FILE").expect("OHL_ROUTES_BENCH_FILE");
    let path = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-releases-bench-{}", std::process::id())),
    );
    std::fs::create_dir_all(&path).unwrap();
    let path = path.join("p.ohl");
    std::fs::copy(&from, &path).unwrap();
    let mut s = Session::open(&path).unwrap();
    // (A synthetic country's admin.)
    s.set_user("synth", "ana", Role::Admin).unwrap();
    let (_, like) = pinned("bench");
    let ids: Vec<String> = s.line().structures.iter().map(|x| x.id.clone()).collect();
    let routes: Vec<String> = s.line().routes.iter().map(|x| x.id.clone()).collect();
    let mut made = 0;
    for entries in [0, 20, 200, 2000] {
        let more: Vec<_> = (made..entries)
            .map(|k| {
                let e = RouteEntry {
                    entry: format!("wire-{k}"),
                    text: like.text.replacen('\n', &format!("\n# {k}\n"), 1),
                    routes: vec![routes[k % routes.len()].clone()],
                    ..like.clone()
                };
                (e.id(), Some(e))
            })
            .collect();
        made = entries;
        if !more.is_empty() {
            s.library_pins_update_with("ana", &[], &more, &Default::default(), "pins")
                .unwrap()
                .unwrap();
            s.commit("ana", "pins").unwrap();
        }
        let mut times: Vec<f64> = (0..20)
            .map(|k| {
                shift(&mut s, &ids[(k * 97) % ids.len()]);
                let t = std::time::Instant::now();
                s.commit("ana", "one moved").unwrap();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let t = std::time::Instant::now();
        for _ in 0..20 {
            s.write_releases(s.conn.as_ref(), "bench").unwrap();
        }
        let part = t.elapsed().as_secs_f64() * 1e3 / 20.0;
        let head = s.head_revision().unwrap().unwrap();
        let h = s.releases_hash(&head).unwrap().unwrap();
        let list = match h.as_str() {
            "-" => 0,
            h => s.conn.blob(h).unwrap().unwrap().len(),
        };
        let texts: usize = (s.route_library_entries().iter())
            .map(|e| e.text.len())
            .sum();
        eprintln!(
            "{} structures, {} routes, {entries} entries: commit {:.1} ms (median), of it the \
             releases {part:.2} ms; the list {list} bytes and its entries {texts}, once",
            ids.len(),
            routes.len(),
            times[10],
        );
    }
}
