// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Electric and the Magnetic field windows with a limit given
//! (2026-12-31): what is over it is red and says by how much in every row,
//! the verdict on top says how many are. Read from what is painted.

use egui::Color32;
use ohl_ui::painted;

use super::*;
use crate::field_common::FieldPage;
use crate::model::Model;
use crate::span_pick::CutAt;

/// Which of the two windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Field {
    Electric,
    Magnetic,
}
use Field::{Electric, Magnetic};

impl Field {
    fn unit(self) -> &'static str {
        match self {
            Electric => "kV/m",
            Magnetic => "µT",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Electric => "Electric field",
            Magnetic => "Magnetic field",
        }
    }
}

/// The window on the example line with every circuit loaded (the electric
/// field's ground the plane: quick).
fn window(field: Field) -> Harness<'static, App> {
    window_of(field, synthetic())
}

/// [`window`] on `model`.
pub(super) fn window_of(field: Field, model: Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let r = h.state_mut().ready().unwrap();
    let circuits = ohl_electrical::magnetic::circuits(&r.model.line);
    match field {
        Electric => {
            r.electric_field.set_voltage(&circuits[0].label(), 400.0);
            r.electric_field.set_tiled(false);
            r.electric_field.show(r.case);
        }
        Magnetic => {
            for (c, amps) in circuits.iter().zip([800.0, 400.0]) {
                r.magnetic_field.set_current(&c.label(), amps);
            }
            r.magnetic_field.show(r.case);
        }
    }
    h.run();
    h
}

/// Runs `page` with `limit` and waits for the answer.
pub(super) fn run_page(
    h: &mut Harness<'_, App>,
    field: Field,
    page: FieldPage,
    limit: Option<f64>,
) {
    let ctx = h.ctx.clone();
    {
        let r = h.state_mut().ready().unwrap();
        match field {
            Electric => {
                r.electric_field.set_limit(limit);
                r.electric_field.common.page = page;
                r.electric_field.start(&r.model, &ctx);
            }
            Magnetic => {
                r.magnetic_field.set_limit(limit);
                r.magnetic_field.common.page = page;
                r.magnetic_field.start(&r.model, &ctx);
            }
        }
    }
    let started = std::time::Instant::now();
    loop {
        h.step();
        let r = h.state_mut().ready().unwrap();
        let (running, there) = match field {
            Electric => (
                r.electric_field.job.running(),
                r.electric_field.job.result.is_some(),
            ),
            Magnetic => (
                r.magnetic_field.job.running(),
                r.magnetic_field.job.result.is_some(),
            ),
        };
        if !running && there {
            break;
        }
        assert!(started.elapsed().as_secs() < 120, "no field in 120 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(8);
}

/// The largest value of each profile.
fn profiles(h: &mut Harness<'_, App>, field: Field) -> Vec<f64> {
    let r = h.state_mut().ready().unwrap();
    match field {
        Electric => {
            let a = r.electric_field.job.result.as_ref().unwrap();
            let a = a.as_ref().unwrap();
            a.field.profiles.iter().map(|p| p.max_kv_m).collect()
        }
        Magnetic => {
            let a = r.magnetic_field.job.result.as_ref().unwrap();
            let a = a.as_ref().unwrap();
            a.field.profiles.iter().map(|p| p.max_ut).collect()
        }
    }
}

/// The texts painted that hold `words`, each with its colour.
pub(super) fn painted_with(h: &Harness<'_, App>, words: &str) -> Vec<(String, Color32)> {
    painted::texts(h.output().shapes.iter().map(|s| &s.shape))
        .into_iter()
        .filter(|(t, _)| t.contains(words))
        .collect()
}

fn red(h: &Harness<'_, App>) -> Color32 {
    h.ctx.global_style().visuals.error_fg_color
}

fn green(h: &Harness<'_, App>) -> Color32 {
    let ui = egui::Ui::new(h.ctx.clone(), "colours".into(), egui::UiBuilder::new());
    crate::menu::ok_color(&ui)
}

/// Every text with `words` is painted, and in `colour`.
fn all_in(h: &Harness<'_, App>, words: &str, colour: Color32) {
    let found = painted_with(h, words);
    assert!(!found.is_empty(), "nothing painted with {words:?}");
    assert!(found.iter().all(|(_, c)| *c == colour), "{found:?}");
}

/// The example line with one profile over the limit: its row red with by how
/// much, the others plain, the verdict red with the count, a heading.
#[test]
fn a_profile_over_the_limit_is_red_and_says_by_how_much() {
    for field in [Electric, Magnetic] {
        let mut h = window(field);
        run_page(&mut h, field, FieldPage::Profiles, None);
        let mut values = profiles(&mut h, field);
        // No limit: no verdict, nothing red among the values.
        assert!(painted_with(&h, "the limit").is_empty(), "{field:?}");
        values.sort_by(|a, b| b.total_cmp(a));
        let (first, second) = (values[0], values[1]);
        let limit = ((first + second) * 5.0).round() / 10.0;
        run_page(&mut h, field, FieldPage::Profiles, Some(limit));
        let unit = field.unit();
        let by = format!("over the limit by {:.3} {unit}", first - limit);
        all_in(&h, &by, red(&h));
        all_in(&h, &format!("{first:.3}"), red(&h));
        let others = painted_with(&h, &format!("{second:.3}"));
        assert!(others.iter().all(|(_, c)| *c != red(&h)), "{others:?}");
        let words = format!(
            "1 of {} places over the limit of {limit} {unit}",
            values.len()
        );
        all_in(&h, &words, red(&h));
        h.get_by_label("⏵ Limits exceeded (1)");
        // The verdict stands before the list.
        let top = h.query_all_by_label_contains(&words).next().unwrap().rect();
        let list = h.query_all_by_label("Largest").next().unwrap().rect();
        assert!(top.bottom() < list.top(), "{top:?} {list:?}");
    }
}

/// Exactly at the limit holds, as in the other checks; over it by less than
/// the digits shown is red and shows as many digits as say so.
#[test]
fn the_value_not_rounded_is_judged() {
    for field in [Electric, Magnetic] {
        let mut h = window(field);
        run_page(&mut h, field, FieldPage::Profiles, None);
        let most = profiles(&mut h, field).into_iter().fold(0.0, f64::max);
        run_page(&mut h, field, FieldPage::Profiles, Some(most));
        assert!(painted_with(&h, "over the limit").is_empty(), "{field:?}");
        all_in(&h, "within the limit of", green(&h));
        run_page(&mut h, field, FieldPage::Profiles, Some(most - 4e-6));
        let unit = field.unit();
        all_in(&h, &format!("over the limit by 0.000004 {unit}"), red(&h));
        let shown = ohl_document::limit::shown(most, Some(most - 4e-6), 3);
        assert!(shown.parse::<f64>().unwrap() > most - 4e-6);
        all_in(&h, &format!("{shown} {unit}"), red(&h));
    }
}

/// A cut is over any limit beside the wires: it is compared at the run's
/// height above the ground, and says from which height on it is over.
#[test]
fn a_cut_is_compared_near_the_ground() {
    for (field, high) in [(Electric, 50.0), (Magnetic, 500.0)] {
        let mut h = window(field);
        {
            let r = h.state_mut().ready().unwrap();
            match field {
                Electric => {
                    let c = &mut r.electric_field.common;
                    c.add_cut(&r.model, 1, CutAt::Mid);
                }
                Magnetic => {
                    let c = &mut r.magnetic_field.common;
                    c.add_cut(&r.model, 1, CutAt::Mid);
                }
            }
        }
        run_page(&mut h, field, FieldPage::Cuts, Some(high));
        all_in(&h, "within the limit of", green(&h));
        assert!(
            !painted_with(&h, "m above the ground").is_empty(),
            "{field:?}"
        );
        run_page(&mut h, field, FieldPage::Cuts, Some(0.5));
        all_in(&h, "1 of 1 places over the limit", red(&h));
    }
}

/// A volume is drawn, its values are not compared: with a limit given not
/// all is checked, never green.
#[test]
fn a_volume_alone_is_not_compared_with_the_limit() {
    let field = Electric;
    let mut h = window(field);
    {
        let r = h.state_mut().ready().unwrap();
        r.electric_field.tick_only(&r.model, 0);
        r.electric_field.set_views(None, Some(8.0));
    }
    run_page(&mut h, field, FieldPage::Volumes, Some(5.0));
    all_in(&h, "NOT ALL CHECKED: ", red(&h));
    assert!(painted_with(&h, "within the limit").is_empty());
}

/// A span is compared at one station, at points: said with the verdict, NOT
/// ON THE SAFE SIDE, only where a limit is given.
#[test]
fn one_station_per_span_is_said() {
    for field in [Electric, Magnetic] {
        let mut h = window(field);
        let has = |h: &mut Harness<'_, App>| {
            let r = h.state_mut().ready().unwrap();
            let notes = match field {
                Electric => {
                    let a = r.electric_field.job.result.as_ref().unwrap();
                    a.as_ref().unwrap().field.notes.clone()
                }
                Magnetic => {
                    let a = r.magnetic_field.job.result.as_ref().unwrap();
                    a.as_ref().unwrap().field.notes.clone()
                }
            };
            notes
                .iter()
                .filter(|n| n.starts_with("NOT ON THE SAFE SIDE: a span is compared"))
                .count()
        };
        run_page(&mut h, field, FieldPage::Profiles, None);
        assert_eq!(has(&mut h), 0, "{field:?}");
        run_page(&mut h, field, FieldPage::Profiles, Some(100_000.0));
        assert_eq!(has(&mut h), 1, "{field:?}");
        // It does not take the green away.
        all_in(&h, "within the limit of", green(&h));
        note_colours::assert_red(&h, field.title());
    }
}

/// Saved in the performed checks: the summary says how many are over; shown
/// again: the same verdict, and every note once.
#[test]
fn a_saved_run_keeps_its_verdict() {
    let model = crate::tests::synthetic_project("field-limits-saved");
    let mut h = window_of(Electric, model);
    run_page(&mut h, Electric, FieldPage::Profiles, Some(3.5));
    let r = h.state_mut().ready().unwrap();
    r.electric_field.set_save_name("field 1");
    h.run();
    h.get_by_label("Save in Performed checks").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    let saved = r.model.session().unwrap().report("field 1").expect("saved");
    let words = "1 of 6 places over the limit of 3.5 kV/m";
    assert!(saved.summary.contains(words), "{}", saved.summary);
    let before = r.electric_field.job.result.clone().unwrap().unwrap();
    r.electric_field = Default::default();
    r.check_library_out(crate::check_library::Out {
        open: Some(saved),
        ..Default::default()
    });
    let back = r.electric_field.job.result.clone().unwrap().unwrap();
    assert_eq!(back.judged, before.judged);
    assert_eq!(back.field.notes, before.field.notes);
    h.run_steps(8);
    all_in(&h, words, red(&h));
}
