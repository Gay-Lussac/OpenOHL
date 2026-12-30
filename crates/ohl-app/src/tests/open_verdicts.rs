// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! No check window has a green verdict over a note that says something was
//! not checked (2026-12-29; before, the vegetation, clearance, galloping,
//! phase distance and thermal windows did). Each window is run on the
//! example line, what it found is taken away until its verdict is green,
//! then one note is put in: NOT CHECKED takes the green away, NOT ON THE
//! SAFE SIDE alone does not. Read from what is painted. The same way, no
//! window is green where nothing was compared with a limit ([`NOTHING`]).

use std::sync::Arc;

use egui::Color32;
use ohl_clearance::NotChecked;
use ohl_ui::painted;

use super::*;
use crate::app::Ready;

/// A window: its name in [`check_shots::SHOTS`] or
/// [`analysis_windows::SHOTS`], how its result is made one that passes with
/// `note` its only one of those that say something is left out.
struct Window {
    name: &'static str,
    pass: fn(&mut Ready, Option<&str>),
}

/// `notes` without those that say something is left out, with `note`.
fn only(notes: &mut Vec<String>, note: Option<&str>) {
    notes.retain(|n| !ohl_document::is_warning(n));
    notes.extend(note.map(str::to_owned));
}

/// The result of a job.
fn of<T>(result: &mut Option<Result<T, String>>) -> &mut T {
    result.as_mut().unwrap().as_mut().unwrap()
}

/// The vertical and radial windows' result.
fn zone(w: &mut crate::clearance_zones::ZoneWindow, note: Option<&str>) {
    let r = of(&mut w.report);
    r.zone.findings.clear();
    r.zone.not_checked = NotChecked::default();
    only(&mut r.zone.notes, note);
    w.generation += 1;
}

/// The two distance windows' result (without the plugin that runs them).
fn distance(w: &mut crate::phase_distance::PhaseDistanceWindow, note: Option<&str>) {
    w.job.result = Some(Ok(crate::phase_distance::Report {
        notes: note.map(str::to_owned).into_iter().collect(),
        pairs: 3,
        ..Default::default()
    }));
    w.job.generation += 1;
}

const WINDOWS: &[Window] = &[
    Window {
        name: "wire-tensions",
        pass: |r, note| {
            let job = &mut r.wire_tensions.common.job;
            let found = &mut of(&mut job.result).report;
            for row in &mut found.rows {
                (row.allowed, row.usage) = (2.0 * row.tension, 0.5);
            }
            only(&mut found.notes, note);
            job.generation += 1;
        },
    },
    Window {
        name: "string-checks",
        pass: |r, note| {
            let job = &mut r.string_checks.common.job;
            let found = &mut of(&mut job.result).report;
            for row in &mut found.rows {
                (row.pass, row.usage) = (true, 0.5);
            }
            only(&mut found.notes, note);
            job.generation += 1;
        },
    },
    Window {
        name: "lightning",
        pass: |r, note| {
            let found = &mut Arc::make_mut(of(&mut r.lightning.job.result)).report;
            for row in &mut found.rows {
                row.exposed = 0.0;
            }
            only(&mut found.notes, note);
            r.lightning.job.generation += 1;
        },
    },
    Window {
        name: "internal-clearances",
        pass: |r, note| {
            let found = &mut of(&mut r.internal_clearances.job.result).report;
            for row in &mut found.rows {
                row.distance = row.required + 1.0;
            }
            found.not_checked.clear();
            only(&mut found.notes, note);
            r.internal_clearances.job.generation += 1;
        },
    },
    Window {
        name: "ice-shedding",
        pass: |r, note| {
            let job = &mut r.ice_shedding.common.job;
            let found = &mut Arc::make_mut(of(&mut job.result)).report;
            for row in &mut found.rows {
                row.after = row.required + 1.0;
            }
            only(&mut found.notes, note);
            job.generation += 1;
        },
    },
    Window {
        name: "galloping",
        pass: |r, note| {
            let found = of(&mut r.galloping.job.result);
            for row in &mut found.rows {
                row.required = Some(row.distance - 1.0);
            }
            (found.unchecked, found.not_solved) = (0, 0);
            only(&mut found.safety, None);
            only(&mut found.notes, note);
            r.galloping.job.generation += 1;
        },
    },
    Window {
        name: "clearances",
        pass: |r, note| {
            let found = of(&mut r.clearances.report);
            found.findings.clear();
            found.not_all_checked.clear();
            found.not_checked = NotChecked::default();
            only(&mut found.notes, note);
            r.clearances.generation += 1;
        },
    },
    Window {
        name: "vertical-clearances",
        pass: |r, note| zone(&mut r.vertical_clearances, note),
    },
    Window {
        name: "radial-clearances",
        pass: |r, note| zone(&mut r.radial_clearances, note),
    },
    Window {
        name: "distance-between-conductors",
        pass: |r, note| distance(&mut r.phase_distance, note),
    },
    Window {
        name: "unequal-wind",
        pass: |r, note| distance(&mut r.unequal_wind, note),
    },
    Window {
        name: "vegetation",
        pass: |r, note| {
            let found = of(&mut r.vegetation.job.result);
            for row in &mut found.spans {
                (row.encroaching, row.fall_in) = (0, 0);
            }
            found.questionable_points = 0;
            found.questionable.clear();
            only(&mut found.notes, note);
            r.vegetation.job.generation += 1;
        },
    },
    Window {
        name: "thermal-clearance",
        pass: |r, note| {
            let checks = r.thermal.checks.as_mut().unwrap();
            for (k, c) in checks.result.as_mut().unwrap().iter_mut().enumerate() {
                if let Ok(Some(g)) = &mut c.result {
                    g.clearance = g.required + 1.0;
                }
                c.not_checked = NotChecked::default();
                only(&mut c.notes, note.filter(|_| k == 0));
            }
        },
    },
];

/// The windows whose result can be one in which nothing was compared with a
/// limit: how it is made one, and words of its verdict then.
const NOTHING: &[(Window, &str)] = &[
    (
        Window {
            name: "ice-shedding",
            pass: |r, _| {
                let job = &mut r.ice_shedding.common.job;
                let found = &mut Arc::make_mut(of(&mut job.result)).report;
                found.rows.clear();
                found.notes = vec![format!(
                    "3 pairs {}",
                    "pair(s) with a wire of a neighbouring span not listed"
                )];
                job.generation += 1;
            },
        },
        "No jump brings a wire closer",
    ),
    (
        Window {
            name: "galloping",
            pass: |r, _| {
                let found = of(&mut r.galloping.job.result);
                for row in &mut found.rows {
                    row.required = None;
                }
                (found.unchecked, found.not_solved) = (0, 0);
                only(&mut found.safety, None);
                only(&mut found.notes, None);
                r.galloping.job.generation += 1;
            },
        },
        "No requirement in the parameter file",
    ),
    (
        Window {
            name: "clearances",
            pass: |r, _| {
                let found = of(&mut r.clearances.report);
                found.findings.clear();
                found.rules.clear();
                found.not_all_checked.clear();
                found.not_checked = NotChecked::default();
                only(&mut found.notes, None);
                r.clearances.generation += 1;
            },
        },
        "no distance compared",
    ),
    (
        Window {
            name: "vertical-clearances",
            pass: |r, _| nothing_near(&mut r.vertical_clearances),
        },
        "no distance compared",
    ),
    (
        Window {
            name: "radial-clearances",
            pass: |r, _| nothing_near(&mut r.radial_clearances),
        },
        "no distance compared",
    ),
    (
        Window {
            name: "distance-between-conductors",
            pass: |r, _| no_pair(&mut r.phase_distance),
        },
        "No pair of conductors",
    ),
    (
        Window {
            name: "unequal-wind",
            pass: |r, _| no_pair(&mut r.unequal_wind),
        },
        "No pair of conductors",
    ),
    (
        Window {
            name: "vegetation",
            pass: |r, _| {
                let found = of(&mut r.vegetation.job.result);
                for row in &mut found.spans {
                    (row.encroaching, row.fall_in) = (0, 0);
                }
                (found.points, found.questionable_points) = (0, 0);
                found.questionable.clear();
                only(&mut found.notes, None);
                r.vegetation.job.generation += 1;
            },
        },
        "nothing compared",
    ),
    // (These two compare nothing at all.)
    (
        Window {
            name: "stringing-chart",
            pass: |_, _| {},
        },
        "section",
    ),
    (
        Window {
            name: "clipping-offsets",
            pass: |_, _| {},
        },
        "offset",
    ),
];

/// Nothing within reach of a rule.
fn nothing_near(w: &mut crate::clearance_zones::ZoneWindow) {
    zone(w, None);
    of(&mut w.report).zone.lowest.fill(None);
}

/// No pair of conductors.
fn no_pair(w: &mut crate::phase_distance::PhaseDistanceWindow) {
    distance(w, None);
    of(&mut w.job.result).pairs = 0;
}

/// The two stringing windows, which are in no list of pictures.
const STRINGING: &[check_shots::Shot] = &[
    check_shots::Shot {
        name: "stringing-chart",
        title: "Stringing chart",
        open: |r| {
            r.stringing_chart.open = true;
            r.stringing_chart.temperatures = [0.0, 40.0, 20.0];
        },
        done: Some(|r| r.stringing_chart.job.result.is_some()),
    },
    check_shots::Shot {
        name: "clipping-offsets",
        title: "Clipping offsets",
        open: |r| r.clipping_offsets.show(&r.model, Some("S1")),
        done: Some(|r| r.clipping_offsets.job.result.is_some()),
    },
];

/// The window run on the example line, its result shown.
fn shown(name: &str) -> Harness<'static, App> {
    let ice = (name == "ice-shedding").then(|| synthetic_project("open-verdicts"));
    let model = ice.unwrap_or_else(|| check_shots::model_of(name));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 980.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run_steps(3);
    let mut shots = check_shots::SHOTS.iter().chain(STRINGING);
    let shot = shots.find(|s| s.name == name);
    let done = match shot {
        Some(s) => {
            (s.open)(h.state_mut().ready().unwrap());
            s.done.unwrap()
        }
        None => {
            let mut all = analysis_windows::SHOTS.iter();
            let s = all.find(|s| s.name == name).unwrap();
            (s.open)(&mut h);
            s.done.unwrap()
        }
    };
    h.run_steps(4);
    // (The two distance checks are a plugin's: their result is made.)
    if matches!(name, "distance-between-conductors" | "unequal-wind") {
        return h;
    }
    h.query_all_by_label("Run")
        .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
        .expect("Run in its footer")
        .click();
    let started = std::time::Instant::now();
    loop {
        h.step();
        if done(h.state_mut().ready().unwrap()) {
            return h;
        }
        assert!(started.elapsed().as_secs() < 180, "{name}: no result");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The verdicts painted green.
fn green(h: &Harness<'_, App>) -> Vec<String> {
    let ok = [Color32::LIGHT_GREEN, Color32::from_rgb(0, 120, 40)];
    painted::texts(h.output().shapes.iter().map(|s| &s.shape))
        .into_iter()
        .filter(|(t, c)| ok.contains(c) && t.len() > 12)
        .map(|(t, _)| t)
        .collect()
}

#[test]
fn no_window_is_green_over_a_note_not_checked() {
    let mut wrong = Vec::new();
    for w in WINDOWS {
        let mut h = shown(w.name);
        let mut with = |note: Option<&str>| {
            (w.pass)(h.state_mut().ready().unwrap(), note);
            h.run_steps(6);
            green(&h)
        };
        // (Nothing left out, or not on the safe side only: green.)
        for note in [
            None,
            Some("NOT ON THE SAFE SIDE: the creep is not in it. Safe: with it"),
        ] {
            if with(note).len() != 1 {
                wrong.push(format!("{}: no green verdict with {note:?}", w.name));
            }
        }
        for note in [
            "S1: NOT CHECKED, NOT ON THE SAFE SIDE: the scan ends there",
            "NOT ALL CHECKED: 1 of 2 sections",
        ] {
            for text in with(Some(note)) {
                wrong.push(format!("{}: \"{text}\" is green over \"{note}\"", w.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Values only have the text's colour, as in the reports (2026-12-29; before,
/// ten windows wrote them in green, as if they had passed).
#[test]
fn no_window_is_green_where_nothing_was_compared() {
    let mut wrong = Vec::new();
    for (w, words) in NOTHING {
        let mut h = shown(w.name);
        (w.pass)(h.state_mut().ready().unwrap(), None);
        h.run_steps(6);
        for text in green(&h) {
            wrong.push(format!("{}: \"{text}\" is green", w.name));
        }
        let plain = h.ctx.global_style().visuals.text_color();
        let said = painted::texts(h.output().shapes.iter().map(|s| &s.shape));
        if !(said.iter()).any(|(t, c)| *c == plain && t.contains(words)) {
            wrong.push(format!("{}: no \"{words}\" in the text's colour", w.name));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
