// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A setting of a window changed after its run: the result is out of date,
//! with the setting named ([`crate::revision::Asked`], 2026-12-24: most
//! windows compared the model alone, and the old verdict stood beside the
//! new values). A setting of what is shown leaves it current, and so does
//! one put back.

use std::time::{Duration, Instant};

use eframe::egui;

use crate::app::Ready;

/// Something done to a window; done twice it is as before.
type Turn = fn(&mut Ready);

/// A window with a run.
struct Window {
    name: &'static str,
    start: fn(&mut Ready, &egui::Context),
    /// Its answer, once there (`Err`: why there is none).
    done: fn(&mut Ready) -> Option<Result<(), String>>,
    stale: fn(&Ready) -> Option<String>,
    /// What a run is asked, with a word of what is said of it.
    asked: &'static [(&'static str, Turn)],
    /// What is shown only.
    shown: &'static [Turn],
}

macro_rules! job {
    ($window:ident) => {
        |r| {
            r.$window.job.poll();
            let there = !r.$window.job.running();
            (there.then_some(r.$window.job.result.as_ref()).flatten())
                .map(|x| x.as_ref().map(|_| ()).map_err(Clone::clone))
        }
    };
}

macro_rules! stale {
    ($window:ident) => {
        |r| r.$window.out_of_date(&r.model)
    };
}

fn turn(v: &mut f64) {
    *v = -*v;
}

fn turn_distance(d: &mut ohl_clearance::rules::Requirement) {
    use ohl_clearance::rules::Requirement;
    let Requirement::Fixed(v) = d else {
        unreachable!("a fixed distance")
    };
    turn(v);
}

/// Runs each of `windows` and changes its settings one at a time.
fn look_at(model: crate::model::Model, windows: &[Window]) {
    let ctx = egui::Context::default();
    let mut app = crate::app::App::with_model(model, None);
    let r = app.ready().expect("a model");
    for w in windows {
        let name = w.name;
        (w.start)(r, &ctx);
        let started = Instant::now();
        let answer = loop {
            if let Some(answer) = (w.done)(r) {
                break answer;
            }
            assert!(started.elapsed() < Duration::from_secs(180), "{name}");
            std::thread::sleep(Duration::from_millis(10));
        };
        answer.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((w.stale)(r), None, "{name}: just run");
        for (word, change) in w.asked {
            change(r);
            let said = (w.stale)(r).unwrap_or_else(|| panic!("{name}: {word} changed, not said"));
            assert!(said.contains(word), "{name}: {word}: {said}");
            change(r);
            assert_eq!((w.stale)(r), None, "{name}: {word} put back");
        }
        for (k, change) in w.shown.iter().enumerate() {
            change(r);
            assert_eq!((w.stale)(r), None, "{name}: shown only ({k})");
            change(r);
        }
    }
}

/// The windows whose rules are in a rule file, those of the wires, the
/// tables and the reports. The model has the example's LiDAR tile.
#[test]
fn a_setting_changed_after_a_run_is_said() {
    let windows = [
        Window {
            name: "wire tensions",
            start: |r, ctx| {
                r.wire_tensions.show(&r.model);
                r.wire_tensions.rules = vec![ohl_clearance::tension::TensionRule {
                    factor: 0.5,
                    ..ohl_clearance::tension::TensionRule::blank("invented")
                }];
                r.wire_tensions.start(&r.model, ctx);
            },
            done: job!(wire_tensions),
            stale: stale!(wire_tensions),
            asked: &[
                ("the rules", |r| turn(&mut r.wire_tensions.rules[0].factor)),
                ("local conditions", |r| r.wire_tensions.local ^= true),
                ("the scope", |r| r.wire_tensions.scope.whole_line ^= true),
            ],
            shown: &[],
        },
        Window {
            name: "string checks",
            start: |r, ctx| {
                r.string_checks.show(&r.model);
                r.string_checks.rules = vec![ohl_clearance::strings::StringRule {
                    max_swing_deg: Some(50.0),
                    ..ohl_clearance::strings::StringRule::blank("invented")
                }];
                r.string_checks.start(&r.model, ctx);
            },
            done: job!(string_checks),
            stale: stale!(string_checks),
            asked: &[
                ("the rules", |r| {
                    turn(r.string_checks.rules[0].max_swing_deg.as_mut().unwrap());
                }),
                ("local conditions", |r| r.string_checks.local ^= true),
            ],
            shown: &[],
        },
        Window {
            name: "internal clearances",
            start: |r, ctx| {
                r.internal_clearances.show(&r.model);
                r.internal_clearances.rules = vec![ohl_clearance::internal::InternalRule {
                    distance: ohl_clearance::rules::Requirement::Fixed(1.0),
                    ..ohl_clearance::internal::InternalRule::blank("invented")
                }];
                r.internal_clearances.start(&r.model, ctx);
            },
            done: job!(internal_clearances),
            stale: stale!(internal_clearances),
            asked: &[
                ("the rules", |r| {
                    turn_distance(&mut r.internal_clearances.rules[0].distance);
                }),
                ("local conditions", |r| r.internal_clearances.local ^= true),
            ],
            shown: &[],
        },
        Window {
            name: "galloping",
            start: |r, ctx| {
                r.galloping.show(&r.model, 0);
                r.galloping.file = Some(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../examples/synthetic-line/galloping-example.ohlg"),
                );
                r.galloping.start(&r.model, ctx);
            },
            done: job!(galloping),
            stale: stale!(galloping),
            asked: &[
                ("the weather case", |r| r.galloping.case ^= 1),
                ("local conditions", |r| r.galloping.local ^= true),
            ],
            shown: &[],
        },
        Window {
            name: "vegetation",
            start: |r, ctx| {
                r.vegetation.show(0);
                r.vegetation.settings.clearance = ohl_clearance::rules::Requirement::Fixed(8.0);
                r.vegetation.settings.arc = false;
                r.vegetation.start(&r.model, ctx);
            },
            done: job!(vegetation),
            stale: stale!(vegetation),
            asked: &[
                ("the settings", |r| {
                    turn_distance(&mut r.vegetation.settings.clearance);
                }),
                ("the weather cases", |r| r.vegetation.cases[0] ^= 1),
                ("local conditions", |r| r.vegetation.local ^= true),
            ],
            // (Without the arc no band is made.)
            shown: &[|r| turn(&mut r.vegetation.settings.steps.band_margin)],
        },
        Window {
            name: "as-built wires",
            start: |r, ctx| r.wirefit.start(&r.model, ctx),
            done: job!(wirefit),
            stale: stale!(wirefit),
            asked: &[
                ("the model temperature", |r| {
                    turn(&mut r.wirefit.temperature);
                }),
                ("the scope", |r| r.wirefit.scope.whole_line ^= true),
            ],
            shown: &[],
        },
        Window {
            name: "line parameters",
            start: |r, ctx| {
                r.line_parameters.show(0);
                r.line_parameters.start(&r.model, ctx);
            },
            done: job!(line_parameters),
            stale: stale!(line_parameters),
            asked: &[
                ("the weather case", |r| r.line_parameters.case ^= 1),
                ("the ground chosen", |r| {
                    use crate::field_ground::FieldGround;
                    let g = &mut r.line_parameters.ground_from;
                    *g = match g {
                        FieldGround::Checks => FieldGround::Survey(100.0),
                        _ => FieldGround::Checks,
                    };
                }),
            ],
            shown: &[],
        },
        Window {
            name: "stringing chart",
            start: |r, ctx| {
                r.stringing_chart.show();
                r.stringing_chart.start(&r.model, ctx);
            },
            done: job!(stringing_chart),
            stale: stale!(stringing_chart),
            asked: &[("the temperatures", |r| {
                turn(&mut r.stringing_chart.temperatures[0]);
            })],
            shown: &[],
        },
        Window {
            name: "clipping offsets",
            start: |r, ctx| {
                r.clipping_offsets.show(&r.model, None);
                r.clipping_offsets.start(&r.model, ctx);
            },
            done: job!(clipping_offsets),
            stale: stale!(clipping_offsets),
            asked: &[("the temperatures", |r| {
                turn(&mut r.clipping_offsets.temperatures[0]);
            })],
            shown: &[],
        },
        Window {
            name: "structure loads",
            start: |r, ctx| r.loads.start(&r.model, ctx),
            done: |r| {
                r.loads.poll();
                let there = !r.loads.running();
                (there.then_some(r.loads.results.as_ref()).flatten())
                    .map(|x| x.as_ref().map(|_| ()).map_err(ToString::to_string))
            },
            stale: stale!(loads),
            asked: &[
                ("the calculation level", |r| {
                    r.loads.level3 = match r.loads.level3 {
                        None => Some(true),
                        _ => None,
                    };
                }),
                ("the structures and load cases", |r| r.loads.local ^= true),
            ],
            shown: &[|r| r.loads.show_usage ^= true],
        },
        Window {
            name: "costs",
            start: |r, ctx| r.bom.open(&r.model, ctx),
            done: |r| {
                r.bom.poll();
                let there = !r.bom.running();
                (there.then_some(r.bom.result.as_ref()).flatten())
                    .map(|x| x.as_ref().map(|_| ()).map_err(ToString::to_string))
            },
            stale: stale!(bom),
            asked: &[("the cost file", |r| {
                let other = std::path::PathBuf::from("invented.toml");
                r.bom.cost_path = match r.bom.cost_path.take() {
                    None => Some(other),
                    Some(p) if p == other => None,
                    Some(p) if p.ends_with(&other) => p.parent().map(Into::into),
                    Some(p) => Some(p.join(other)),
                };
            })],
            shown: &[],
        },
        Window {
            name: "staking",
            start: |r, ctx| r.staking.open(&r.model, ctx),
            done: |r| {
                r.staking.poll();
                let there = !r.staking.running();
                (there.then_some(r.staking.result.as_ref()).flatten())
                    .map(|x| x.as_ref().map(|_| ()).map_err(ToString::to_string))
            },
            stale: stale!(staking),
            asked: &[("the reference stakes", |r| {
                r.staking.stake_options.feet ^= true;
            })],
            shown: &[],
        },
    ];
    look_at(
        super::analysis_windows::example_cloud("asked-windows"),
        &windows,
    );
}

/// The heights above the ground: another ground under the line (2026-12-24:
/// they were compared with the line alone), another limit; and the report
/// of another kind chosen, which is made by the next run only.
#[test]
fn the_heights_are_out_of_date_on_another_ground() {
    use crate::reports::{Checks, Kind};
    let ctx = egui::Context::default();
    let mut model = crate::tests::synthetic();
    let mut w = crate::reports::ReportsWindow::default();
    w.kind = Kind::Heights;
    w.limit = "25".into();
    let none = Checks::default();
    w.show(&model, 0);
    w.start(&model, &ctx, &none);
    while w.job.running() {
        std::thread::sleep(Duration::from_millis(10));
        w.job.poll();
    }
    assert!(matches!(w.job.result, Some(Ok(_))));
    assert_eq!(w.out_of_date(&model, &none), None);
    w.kind = Kind::Summary;
    assert_eq!(w.out_of_date(&model, &none), None);
    w.kind = Kind::Heights;
    w.limit = "30".into();
    let said = w.out_of_date(&model, &none).unwrap();
    assert!(said.contains("the height limit"), "{said}");
    w.limit = "25".into();
    model.revisions.ground = crate::revision::fresh();
    let said = w.out_of_date(&model, &none).unwrap();
    assert!(said.contains("the ground"), "{said}");
}

/// A rule file that does not read may hold the height limit: the report says
/// NOT CHECKED (2026-12-24: it said no limit was given); corrected, the
/// report is out of date, and the next takes its limit.
#[test]
fn the_heights_say_a_rule_file_that_does_not_read() {
    use crate::reports::{Checks, Kind};
    use ohl_document::Judgement;
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-heights-rules-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("rules.ohlr");
    let good = ohl_clearance::RuleSet {
        aviation: Some(ohl_clearance::rules::Aviation {
            height_limit: Some(1.0),
            source: "test".into(),
        }),
        ..ohl_clearance::RuleSet::ground(6.0)
    }
    .to_toml();
    std::fs::write(&rules, good.replace("height_limit =", "height_limit = =")).unwrap();
    let ctx = egui::Context::default();
    let mut model = crate::tests::synthetic();
    model.sources.rules = Some(rules.clone());
    let mut w = crate::reports::ReportsWindow::default();
    w.kind = Kind::Heights;
    let none = Checks::default();
    w.show(&model, 0);
    let run = |w: &mut crate::reports::ReportsWindow| {
        w.start(&model, &ctx, &none);
        while w.job.running() {
            std::thread::sleep(Duration::from_millis(10));
            w.job.poll();
        }
        let Some(Ok(made)) = &w.job.result else {
            panic!("no report")
        };
        assert_eq!(w.out_of_date(&model, &none), None);
        (made.verdict.clone(), made.judged(), made.not_safe.join(" "))
    };
    let (verdict, judged, not_safe) = run(&mut w);
    assert_eq!(judged, Judgement::NotAllChecked);
    assert!(verdict.contains("NOT CHECKED"), "{verdict}");
    assert!(not_safe.contains("rules.ohlr"), "{not_safe}");
    std::fs::write(&rules, &good).unwrap();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    let f = std::fs::File::options().write(true).open(&rules).unwrap();
    f.set_modified(later).unwrap();
    let said = w.out_of_date(&model, &none).unwrap();
    assert!(said.contains("the rule files"), "{said}");
    let (verdict, judged, _) = run(&mut w);
    assert_eq!(judged, Judgement::Over);
    assert!(verdict.contains("above 1.00 m"), "{verdict}");
    assert!(!verdict.contains("NOT CHECKED"), "{verdict}");
}
