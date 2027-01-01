// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: a route pinned to a library release whose entries are missing on
//! the network, as its server tells it among the marks
//! ([`crate::lost_entries`]): NOT CHECKED in Versions › Working on… and in
//! the results of the checks that cover it, never a change to be marked up
//! to date.

use std::collections::BTreeMap;

use ohl_session::shared::{Notice, Stale};

use super::session_edits::synthetic_project_with;
use super::working_on_window::open;
use super::*;
use crate::check_ui::Scope;
use crate::run_on::{Reads, RunOn};

/// The marks as a server tells them: `branch` lacks the entries of its own
/// release, `main` was changed by somebody.
fn told() -> BTreeMap<String, Stale> {
    let notice = |seq: i64, user: &str, what: &str| Notice {
        seq,
        user: user.into(),
        what: what.into(),
    };
    let mark = |count: usize, n: Notice| Stale {
        count,
        since: n.seq,
        notices: vec![n],
    };
    let lost = notice(0, "", "NOT CHECKED: library entries missing: wires P1");
    [
        ("branch".to_owned(), mark(0, lost)),
        (
            "main".to_owned(),
            mark(1, notice(7, "ana", "T3 moved 0.80 m")),
        ),
    ]
    .into()
}

/// Both fields and the line's parameters, which take every wire, say it with
/// their results; a field within its limit is not green. Without such a
/// route neither says it.
#[test]
fn the_fields_and_the_line_parameters_say_it() {
    use super::field_limits::{Field, painted_with, run_page, window_of};
    use crate::field_common::FieldPage;
    let words = "NOT CHECKED: route branch is pinned to a library release whose entries are \
                 missing (wires P1)\n";
    for (k, field) in [Field::Electric, Field::Magnetic].into_iter().enumerate() {
        let mut m = synthetic_project_with(&format!("lost-entries-field-{k}"), |_| {});
        ohl_server::client::take_out_of_date(m.session().unwrap(), &told()).unwrap();
        m.read_lost_entries();
        let mut h = window_of(field, m);
        for lost in [true, false] {
            if !lost {
                let r = h.state_mut().ready().unwrap();
                r.model.lost_entries = Default::default();
            }
            run_page(&mut h, field, FieldPage::Profiles, Some(1e6));
            let r = h.state_mut().ready().unwrap();
            let notes = match field {
                Field::Electric => match &r.electric_field.job.result {
                    Some(Ok(a)) => a.field.notes.clone(),
                    _ => panic!("no electric field"),
                },
                Field::Magnetic => match &r.magnetic_field.job.result {
                    Some(Ok(a)) => a.field.notes.clone(),
                    _ => panic!("no magnetic field"),
                },
            };
            let said = notes.iter().filter(|n| n.starts_with(words)).count();
            assert_eq!(said, usize::from(lost), "{field:?}: {notes:?}");
            if lost {
                let verdict = painted_with(&h, "within the limit of");
                assert!(!verdict.is_empty(), "{field:?}: no verdict");
                let open = |t: &str| t.contains("NOT ALL CHECKED") && !t.contains('✔');
                assert!(verdict.iter().all(|(t, _)| open(t)), "{verdict:?}");
                assert!(!painted_with(&h, "Not checked (").is_empty(), "{field:?}");
            }
        }
        if field == Field::Magnetic {
            continue;
        }
        line_parameters_say_it(&mut h);
    }
}

/// The line parameters, on the same line: with no note, with this one alone
/// (a ground under the line: its short line in red), and with another red one
/// beside it (no ground: the heading in red with its number, which opens to the
/// line and that to the long text).
fn line_parameters_say_it(h: &mut egui_kittest::Harness<'_, App>) {
    use super::field_limits::painted_with;
    use crate::check_help::{Tone, tone};
    use egui_kittest::kittest::Queryable as _;
    let words = "NOT CHECKED: route branch is pinned to a library release whose entries are \
                 missing (wires P1)\n";
    let red = h.ctx.global_style().visuals.error_fg_color;
    let r = h.state_mut().ready().unwrap();
    r.electric_field.open = false;
    r.line_parameters.show(r.case);
    // Flat and far below the line, and as wide as it.
    let at = |f: fn(f64, f64) -> f64, k: usize, far: f64| {
        let of = r.model.line.structures.iter().map(|s| s.position[k]);
        of.reduce(f).unwrap() + far
    };
    let (x, y) = (
        [at(f64::min, 0, -500.0), at(f64::max, 0, 500.0)],
        [at(f64::min, 1, -500.0), at(f64::max, 1, 500.0)],
    );
    let corners = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    let corners = corners.map(|[x, y]| [x, y, 0.0]);
    let flat = ohl_terrain::Terrain::from_xyz(&corners, None).unwrap();
    for (lost, ground) in [(false, true), (true, true), (false, false), (true, false)] {
        let ctx = h.ctx.clone();
        let r = h.state_mut().ready().unwrap();
        r.model.ground = ground.then(|| std::sync::Arc::new(flat.clone()));
        r.model.lost_entries = Default::default();
        if lost {
            r.model.read_lost_entries();
        }
        r.line_parameters.start(&r.model, &ctx);
        let started = std::time::Instant::now();
        loop {
            h.step();
            let job = &h.state_mut().ready().unwrap().line_parameters.job;
            if !job.running() && job.result.is_some() {
                break;
            }
            assert!(started.elapsed().as_secs() < 60, "no answer in 60 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(8);
        let r = h.state_mut().ready().unwrap();
        let Some(Ok(a)) = &r.line_parameters.job.result else {
            panic!("no line parameters")
        };
        let notes = &a.parameters.notes;
        let first = notes.first();
        assert_eq!(first.is_some_and(|n| n.starts_with(words)), lost);
        let reds = notes.iter().filter(|n| tone(n) == Tone::Red).count();
        assert_eq!(reds, usize::from(lost) + usize::from(!ground), "{notes:?}");
        // In sight with nothing opened, in red.
        let (line, heading) = ("branch is pinned", "Not checked (1)");
        let painted = |h: &egui_kittest::Harness<'_, App>, words: &str| {
            let found = painted_with(h, words);
            assert!(found.iter().all(|(_, c)| *c == red), "{found:?}");
            !found.is_empty()
        };
        assert_eq!(painted(h, line), lost && reds == 1, "{reds} red notes");
        assert_eq!(painted(h, heading), lost && reds > 1, "{reds} red notes");
        if lost && reds > 1 {
            h.get_by_label(&format!("⏵ {heading}")).click();
            h.run_steps(4);
            assert!(painted(h, line), "the heading opens to no line");
        }
        if lost {
            crate::check_ui::open_notes(h);
            assert!(painted(
                h,
                "route branch is pinned to a library release whose"
            ));
        }
    }
}

#[test]
fn a_route_without_its_entries_is_not_checked() {
    // (One section more, on `main` alone: the others pass T3, the tower
    // both routes stand on.)
    let mut m = synthetic_project_with("lost-entries", |line| {
        let mut s = line.sections[0].clone();
        s.id = "S-main".into();
        s.points.drain(..3);
        s.span_points.clear();
        line.sections.push(s);
    });
    assert!(m.lost_entries.is_empty());
    let take = |m: &model::Model, told: &BTreeMap<String, Stale>| {
        ohl_server::client::take_out_of_date(m.session().unwrap(), told).unwrap();
    };
    take(&m, &told());
    let new = m.read_lost_entries();
    let short = "NOT CHECKED: route branch is pinned to a library release whose entries are \
                 missing (wires P1)\n";
    assert!(new.len() == 1 && new[0].starts_with(short), "{new:?}");
    assert!(m.read_lost_entries().is_empty(), "said again");

    // First in the results that cover the route, also from the copy a job
    // works on, and in those of the other route: they share a tower. Not
    // where none of its sections is checked.
    let notes = |m: &model::Model| RunOn::of(m, &Scope::default(), Reads::Own).notes();
    assert!(notes(&m).contains(&new[0]), "{:?}", notes(&m));
    assert!(notes(&m.shared_copy()).contains(&new[0]));
    for route in ["branch", "main"] {
        m.set_work_routes([route.to_owned()].into());
        let n = notes(&m);
        assert!(n.contains(&new[0]), "{route}: {n:?}");
        assert!(crate::run_on::covers(&m, &Scope::default()).contains(&new[0]));
    }
    let of = |s: &str| m.lost_entries_notes(Some(&[s.to_owned()].into()));
    assert_eq!((of("S-main"), of("S3")), (vec![], new.clone()));
    m.set_work_routes(Default::default());
    let mut gone = ohl_clearance::NotChecked::default();
    m.lost_entries_in(&mut gone);
    let said = "NOT CHECKED, NOT ON THE SAFE SIDE: ";
    assert_eq!(gone.notes(), [new[0].replacen("NOT CHECKED: ", said, 1)]);

    // The window lists it; the other route's mark as ever.
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run();
    open(&mut h);
    let said = h.query_all_by_label_contains("route branch is pinned to a library release");
    assert!(said.count() > 0, "not in Working on…");
    // Put back: the server tells the marks again, without it.
    let r = h.state_mut().ready().unwrap();
    let mut marks = told();
    marks.remove("branch");
    take(&r.model, &marks);
    assert!(r.model.read_lost_entries().is_empty());
    assert!(r.model.lost_entries.is_empty());
    assert!(!notes(&r.model).contains(&new[0]));
}
