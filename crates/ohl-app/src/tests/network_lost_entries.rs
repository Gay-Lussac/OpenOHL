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
        // The line parameters, on the same line.
        let r = h.state_mut().ready().unwrap();
        r.electric_field.open = false;
        r.line_parameters.show(r.case);
        for lost in [false, true] {
            let ctx = h.ctx.clone();
            let r = h.state_mut().ready().unwrap();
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
            let first = a.parameters.notes.first();
            assert_eq!(first.is_some_and(|n| n.starts_with(words)), lost);
            // (A single note: its short line in red, without a heading.)
            let line = painted_with(&h, "branch is pinned");
            assert_eq!(!line.is_empty(), lost, "{line:?}");
            let red = h.ctx.global_style().visuals.error_fg_color;
            assert!(line.iter().all(|(_, c)| *c == red), "{line:?}");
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
