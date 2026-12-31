// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The drawing windows and the views against their help (the help
//! review's batch D5b, decided 2026-12-06: "Unless it's very critical go
//! ahead with recommendations"): Profile sheets, its Sheet preview window
//! and the sheet preview over the views, the route plan, situation plans,
//! phase plan and plan set windows, the Cross-section window and panel,
//! the Profile page's bar and View › Pages each open their own page or
//! section, a heading of it. With `OHL_RENDER_PNG` naming a folder (and a
//! GPU) each is rendered as a user sees it (`<name>.png`) with the
//! controls it shows, read from its accessibility tree
//! (`<name>-controls.txt`: role and label), to count them against the page
//! (`OHL_RENDER_ONLY` a comma list of names). Made as `USER=tester`.

use super::ground_windows::{controls, harness, opens};
use super::*;

use crate::app::Tab;
use crate::drawings::PlanKind;

/// Every page-only help entry of the batch names a page that exists.
#[test]
fn each_drawing_page_exists() {
    for page in [
        crate::drawings::SHEETS_GUIDE,
        crate::plans_window::ROUTE_GUIDE,
        crate::plans_window::SITUATION_GUIDE,
        crate::plans_window::PHASE_GUIDE,
        crate::plan::VIEWS_HELP.0,
    ] {
        assert!(!anchors_of(page).is_empty(), "{page}: no page");
    }
}

/// **Export** and the window's edges stay in sight on a small screen, also
/// with a folder whose path is very long.
#[test]
fn export_stays_in_sight_with_a_long_folder() {
    let folder =
        PathBuf::from("/Users/tester/Documents").join("a folder with a long name/".repeat(12));
    for size in [[1500.0, 950.0], [1280.0, 700.0]] {
        for (kind, title) in [
            (None, "Profile sheets"),
            (Some(PlanKind::Route), "Route plan"),
            (Some(PlanKind::Phase), "Phase plan"),
        ] {
            let model = synthetic_project(&format!("long-folder-{}-{kind:?}", size[1]));
            let mut h = Harness::builder()
                .with_size(egui::Vec2::from(size))
                .build_eframe(|_| App::with_model(model, None));
            h.run();
            let r = h.state_mut().ready().unwrap();
            let out = match kind {
                None => {
                    r.drawings.open();
                    &mut r.drawings.window.as_mut().unwrap().out
                }
                Some(k) => {
                    let w = r.plans.of(k);
                    w.show();
                    &mut w.out
                }
            };
            *out = Some(folder.clone());
            h.run_steps(4);
            let window = crate::export_form::place(&h.ctx, title).unwrap();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            assert!(screen.contains_rect(window), "{title}: {window:?} {size:?}");
            let export = h
                .query_all_by_label("Export")
                .map(|n| n.rect())
                .find(|r| window.contains_rect(*r));
            assert!(export.is_some(), "{title}: no Export in {window:?}");
        }
    }
}

/// The plan windows' **How it works: user guide ↗** opens the window's own
/// page (the situation and phase plans theirs since 2026-12-06).
#[test]
fn each_plan_window_opens_its_own_page() {
    let mut h = harness(synthetic_project("help-d5b-plans"));
    for kind in [PlanKind::Route, PlanKind::Situation, PlanKind::Phase] {
        {
            let r = h.state_mut().ready().unwrap();
            for w in r.plans.all() {
                w.open = false;
            }
            r.plans.of(kind).show();
        }
        h.run_steps(4);
        let page = h.state_mut().ready().unwrap().plans.of(kind).guide().0;
        let before = crate::help::opened().len();
        h.get_by_label("How it works: user guide ↗")
            .click_accesskit();
        h.run();
        let name = format!("{}.", page.rsplit('/').next().unwrap());
        let opened = crate::help::opened().split_off(before);
        assert!(
            opened
                .iter()
                .any(|p| p.to_string_lossy().contains(name.as_str())),
            "{kind:?}: {opened:?}"
        );
    }
}

/// The Sheet preview window, the sheet preview's menu (View › Sheet
/// preview), the Cross-section panel's bar, the Profile page's bar and
/// View › Pages: each **Title: user guide ↗** opens its own section.
#[test]
fn each_drawing_window_opens_its_own_section() {
    // The Sheet preview window (Profile sheets › Preview sheet).
    let mut h = harness(synthetic_project("help-d5b-sheet"));
    {
        let r = h.state_mut().ready().unwrap();
        r.drawings.open();
        r.drawings.window.as_mut().unwrap().sheet_preview = Some(1);
    }
    h.run_steps(4);
    opens(&mut h, "Sheet preview", crate::drawings::SHEET_WINDOW_HELP);
    // View › Sheet preview (a menu of ticks).
    let mut h = harness(synthetic_project("help-d5b-menu"));
    h.get_by_label("View").click();
    h.run();
    h.get_by_label("Sheet preview ⏵").hover();
    h.run();
    opens(&mut h, "Sheet preview", crate::drawings::PREVIEW_MENU_HELP);
    // View › Pages.
    let mut h = harness(synthetic_project("help-d5b-views"));
    h.get_by_label("View").click();
    h.run();
    h.get_by_label("Views: user guide ↗").click();
    h.run();
    let said = crate::help::guide_outcome(&h.ctx.clone(), "Views")
        .expect("clicked")
        .unwrap();
    assert!(said.contains("views"), "{said}");
    // The Profile page's bar.
    let mut h = harness(synthetic_project("help-d5b-profile"));
    h.state_mut().ready().unwrap().open_page = Some((Tab::Profile, None));
    h.run_steps(4);
    opens(&mut h, "Profile", crate::profile::HELP);
    // A cut's panel.
    let mut h = harness(synthetic_project("help-d5b-cut"));
    h.state_mut().ready().unwrap().cross_section_at("T3");
    h.run_steps(4);
    opens(&mut h, "Cross-section", crate::xsection::PANEL_HELP);
}

/// A window to render: its name, the window's title (or its start; empty:
/// the whole screen; a help button's label: the menu holding it; "Profile
/// of": the Profile page), its size, and how it is opened.
struct Shot {
    name: &'static str,
    title: &'static str,
    size: [f32; 2],
    open: fn(&mut Harness<'_, App>),
}

/// The menu or panel holding the control labelled `label`: its first
/// enclosing part, taller than 150 points and narrower than 900, that has
/// a rectangle (not every node of the tree has one).
fn part_rect(h: &Harness<'_, App>, label: &str) -> Option<egui::Rect> {
    use egui_kittest::kittest::NodeT;
    let mut node = h.query_by_label(label)?;
    while let Some(up) = node.parent() {
        node = up;
        if node.accesskit_node().bounding_box().is_some() {
            let r = node.rect();
            if r.height() > 150.0 && r.width() < 900.0 {
                return Some(r);
            }
        }
    }
    None
}

/// Runs `h` until `done` or 180 s.
fn until(h: &mut Harness<'_, App>, done: impl Fn(&mut crate::app::Ready) -> bool) {
    h.run_steps(4);
    let t0 = std::time::Instant::now();
    while !done(h.state_mut().ready().unwrap()) {
        assert!(t0.elapsed().as_secs() < 180, "not done in 180 s");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(6);
}

/// The Profile sheets window, `edit` applied to its settings.
fn sheets(h: &mut Harness<'_, App>, edit: fn(&mut crate::drawings::DrawingsWindow)) {
    let r = h.state_mut().ready().unwrap();
    r.drawings.open();
    edit(r.drawings.window.as_mut().unwrap());
}

/// Plan window `kind` alone open.
fn plan(h: &mut Harness<'_, App>, kind: PlanKind) {
    let r = h.state_mut().ready().unwrap();
    r.plans.of(kind).show();
}

/// An invented plan set (the help's example), as a plugin would give it.
const EXAMPLE_SET: &str = r#"
format = "ohl-plan-set"
version = 1
name = "Plan submission"
description = "The sheets, the route plan, the situation plans, the phase plan"

[[drawing]]
kind = "sheets"
page = "A1"
scale = 2000
vertical_scale = 200

[[drawing]]
kind = "route"
scale = 10000

[[drawing]]
kind = "situation"
page = "A1"
scale = 1000

[[drawing]]
kind = "phase"
"#;

const SHOTS: &[Shot] = &[
    Shot {
        name: "profile-sheets-window",
        title: "Profile sheets",
        size: [1400.0, 1700.0],
        open: |h| sheets(h, |_| {}),
    },
    Shot {
        name: "profile-sheets-dxf-version",
        title: "Profile sheets",
        size: [1400.0, 1200.0],
        open: |h| {
            sheets(h, |w| {
                w.formats = vec![
                    ohl_drawing::export::Format::Pdf,
                    ohl_drawing::export::Format::Dxf,
                ];
                w.dxf_version = Some(ohl_drawing::dxf::DxfVersion::R2010);
            });
            h.run_steps(2);
            h.get_by_value("R2010").click();
            h.run_steps(4);
        },
    },
    // The true plan chosen (roadmap O26 item 5): the Plan list open.
    Shot {
        name: "profile-sheets-plan-view",
        title: "Profile sheets",
        size: [1400.0, 1200.0],
        open: |h| {
            sheets(h, |w| {
                w.plan_view = Some(ohl_drawing::template::PlanView::True);
            });
            h.run_steps(2);
            h.get_by_value("true plan (turned, not straightened)")
                .click();
            h.run_steps(4);
        },
    },
    Shot {
        name: "profile-sheets-optimised",
        title: "Profile sheets",
        size: [1400.0, 1700.0],
        open: |h| {
            sheets(h, |w| {
                w.page = "optimised".into();
                w.elevations.place = ohl_drawing::ElevationPlace::Above;
                w.side_offsets = vec![15.0, -15.0];
                w.range = true;
                w.from = 100.0;
                w.to = 500.0;
                w.more_ranges = vec![[700.0, 1100.0]];
            })
        },
    },
    Shot {
        name: "profile-sheets-sections",
        title: "Profile sheets",
        size: [1400.0, 1900.0],
        open: |h| {
            sheets(h, |_| {});
            h.run_steps(4);
            for s in [
                "Weather cases per circuit (drawn, stringing tension)",
                "Versions of the line, roles",
                "More of the template",
            ] {
                h.get_by_label(s).click_accesskit();
                h.run_steps(2);
            }
            // The folded sections open; the window scrolled to them.
            h.get_by_label("elevations as stick figures").scroll_to_me();
            h.run_steps(2);
        },
    },
    // The pages of a set besides its sheets (roadmap O26 item 3): the
    // title page on, notes, two appendix tables.
    Shot {
        name: "profile-sheets-set-pages",
        title: "Profile sheets",
        size: [1400.0, 1900.0],
        open: |h| {
            sheets(h, |w| {
                w.sheet.fields.pages = ohl_drawing::template::SetPagesChoice {
                    title_page: Some(true),
                    notes: "Heights above the datum named in the title block.\n\n\
                            Crossings are drawn as surveyed on 2026-11-30."
                        .into(),
                    appendix: vec!["bill".into(), "heights".into()],
                }
            });
            h.run_steps(4);
            h.get_by_label("Title, notes and appendix pages (4)")
                .click_accesskit();
            h.run_steps(2);
            h.get_by_label("a title page with the drawing list")
                .scroll_to_me();
            h.run_steps(2);
        },
    },
    // The preset Plan submission on (help review, question 29): what it
    // took, once every weather case is solved.
    Shot {
        name: "profile-sheets-plan-submission",
        title: "Profile sheets",
        size: [1400.0, 1700.0],
        open: |h| {
            sheets(h, |w| w.sheet.plan_submission = true);
            h.run_steps(4);
            h.get_by_label("Weather cases per circuit (drawn, stringing tension)")
                .click_accesskit();
            until(h, |r| r.model.cases.iter().all(|c| c.ready));
        },
    },
    Shot {
        name: "sheet-preview-window",
        title: "Sheet preview",
        // Wide: the Profile sheets window (right) clear of it.
        size: [1700.0, 950.0],
        open: |h| {
            sheets(h, |w| w.sheet_preview = Some(1));
            until(h, |r| r.drawings.sheet_previewed().is_some());
        },
    },
    // The set's title page in the Sheet preview (O26 part 4's question 3):
    // page 0 shown, the pages list open.
    Shot {
        name: "sheet-preview-pages",
        title: "Sheet preview",
        size: [1700.0, 1000.0],
        open: |h| {
            sheets(h, |w| {
                w.sheet.fields.pages = ohl_drawing::template::SetPagesChoice {
                    title_page: Some(true),
                    notes: "Heights above the datum named in the title block.".into(),
                    appendix: vec!["heights".into()],
                };
                w.sheet_preview = Some(1);
                w.preview_page = Some("0".into());
            });
            until(h, |r| {
                !r.drawings.sheet_drawing()
                    && r.drawings
                        .sheet_previewed_pages()
                        .is_some_and(|(_, p)| p.as_deref() == Some("0"))
            });
            h.get_by_value("Page 0: title page and drawing list")
                .click();
            h.run_steps(4);
        },
    },
    // Annotations on a sheet (roadmap O26 item 1): an arrow with its text
    // and a dimension in the profile, a cloud in the plan, a text on the
    // paper; the arrow selected and the Text tool's window open.
    Shot {
        name: "sheet-annotations",
        title: "",
        size: [1700.0, 1000.0],
        open: |h| {
            use super::sheet_annotations::{preview, put_shape};
            use ohl_drawing::annotation::Shape;
            sheets(h, |w| w.sheet_preview = Some(1));
            preview(h);
            let (place, _) = h
                .state_mut()
                .ready()
                .unwrap()
                .drawings
                .sheet_place()
                .unwrap();
            let p = place.profile.0.rect;
            let plan = place.plan.as_ref().unwrap().0.rect;
            put_shape(
                h,
                Shape::Arrow,
                &[[p[0] + 40.0, p[1] + 12.0], [p[0] + 90.0, p[1] + 35.0]],
                "Check the clearance here",
            );
            put_shape(
                h,
                Shape::Dimension,
                &[[p[0] + 150.0, p[1] + 20.0], [p[0] + 150.0, p[1] + 60.0]],
                "",
            );
            put_shape(
                h,
                Shape::Cloud,
                &[
                    [plan[0] + 120.0, plan[1] + 0.25 * plan[3]],
                    [plan[0] + 170.0, plan[1] + 0.75 * plan[3]],
                ],
                "",
            );
            put_shape(
                h,
                Shape::Text,
                &[[plan[0] + 5.0, plan[1] - 4.0]],
                "Issued for review",
            );
            preview(h);
            let r = h.state_mut().ready().unwrap();
            r.drawings.annotate.selected = Some("tester-sheet-1".into());
            r.drawings.annotate.tool = Some(Shape::Text);
            r.drawings.annotate.place_point(
                Shape::Text,
                &place,
                [200.0, 30.0],
                "tester",
                &String::new,
            );
        },
    },
    // Leaders on a sheet (roadmap O26 part 3): a text on the paper with
    // its line to a point of the profile, another to a point of the plan;
    // the first selected and the Leader tool's window open for a third.
    Shot {
        name: "sheet-leaders",
        title: "",
        size: [1700.0, 1000.0],
        open: |h| {
            use super::sheet_annotations::{preview, put_shape};
            use ohl_drawing::annotation::Shape;
            sheets(h, |w| w.sheet_preview = Some(1));
            preview(h);
            let (place, _) = h
                .state_mut()
                .ready()
                .unwrap()
                .drawings
                .sheet_place()
                .unwrap();
            let p = place.profile.0.rect;
            let plan = place.plan.as_ref().unwrap().0.rect;
            put_shape(
                h,
                Shape::Leader,
                &[
                    [p[0] + 0.45 * p[2], p[1] + 0.5 * p[3]],
                    [p[0] + 0.25 * p[2], p[1] + 8.0],
                ],
                "Road crossing\nrequired 7.0 m",
            );
            put_shape(
                h,
                Shape::Leader,
                &[
                    [plan[0] + 0.6 * plan[2], plan[1] + 0.5 * plan[3]],
                    [plan[0] + 0.7 * plan[2], plan[1] - 4.0],
                ],
                "Access gate",
            );
            preview(h);
            let r = h.state_mut().ready().unwrap();
            r.drawings.annotate.selected = Some("tester-sheet-1".into());
            r.drawings.annotate.tool = Some(Shape::Leader);
            for mm in [
                [p[0] + 0.8 * p[2], p[1] + 0.6 * p[3]],
                [p[0] + 0.85 * p[2], p[1] + 10.0],
            ] {
                r.drawings
                    .annotate
                    .place_point(Shape::Leader, &place, mm, "tester", &String::new);
            }
        },
    },
    // Tables on a sheet (roadmap O26 item 2): the bill of the sheet's
    // structures and a saved check report, out of date (a structure moved
    // after it was saved), its rows continued on the next sheet; the
    // Table tool's window open.
    Shot {
        name: "sheet-tables",
        title: "",
        size: [1700.0, 1000.0],
        open: |h| {
            use super::sheet_annotations::{preview, put_shape};
            use ohl_drawing::annotation::Shape;
            use ohl_session::reports::{self, CheckReport, ReportStatus};
            sheets(h, |w| w.sheet_preview = Some(1));
            let r = h.state_mut().ready().unwrap();
            let s = r.model.session().unwrap();
            // Invented pairs, enough to run on to the next sheet.
            let rows: Vec<serde_json::Value> = (0..24)
                .map(|k| {
                    let (a, b) = (k % 6 + 1, k % 6 + 2);
                    serde_json::json!({
                        "case": if k % 2 == 0 { "wind 10 °C" } else { "ice" },
                        "structures": [[format!("T{a}"), format!("T{b}")], [format!("T{a}"), format!("T{b}")]],
                        "what": ["C1 L1", "C1 L2"],
                        "distance": 2.1 + 0.07 * k as f64,
                        "required": 2.35,
                        "length_below": (2.35 - 2.1 - 0.07 * k as f64).max(0.0) * 40.0,
                    })
                })
                .collect();
            let report = CheckReport {
                format: reports::REPORT_FILE_FORMAT.into(),
                version: reports::REPORT_FILE_VERSION,
                id: "pairs-2026-12".into(),
                check: "phase-distance".into(),
                title: "Phase distance".into(),
                time: "2026-12-13T09:00:00Z".into(),
                user: "tester".into(),
                app: "OHL-Design".into(),
                plugin: None,
                status: ReportStatus::Checked,
                note: String::new(),
                state: s.check_state().unwrap(),
                summary: "24 pairs".into(),
                parameters: serde_json::json!({}),
                results: serde_json::json!({ "rows": rows }),
            };
            let p = r.model.line.structure("T2").unwrap().position;
            for (what, command) in [
                ("saved check report", report.put()),
                (
                    "moved T2",
                    ohl_session::Command::MoveStructure {
                        id: "T2".into(),
                        position: [p[0] + 0.5, p[1], p[2]],
                    },
                ),
            ] {
                r.perform(crate::edit::Action::Command {
                    what: what.into(),
                    command,
                });
            }
            preview(h);
            let (place, _) = h
                .state_mut()
                .ready()
                .unwrap()
                .drawings
                .sheet_place()
                .unwrap();
            // In the profile's empty room above the wires.
            let p = place.profile.0.rect;
            put_shape(
                h,
                Shape::Table,
                &[
                    [p[0] + 0.03 * p[2], p[1] + 3.0],
                    [p[0] + 0.33 * p[2], p[1] + 0.3 * p[3]],
                ],
                "bom",
            );
            put_shape(
                h,
                Shape::Table,
                &[
                    [p[0] + 0.5 * p[2], p[1] + 3.0],
                    [p[0] + 0.97 * p[2], p[1] + 0.45 * p[3]],
                ],
                "report:pairs-2026-12",
            );
            preview(h);
            let r = h.state_mut().ready().unwrap();
            r.drawings.annotate.selected = Some("tester-sheet-2".into());
            r.drawings.annotate.tool = Some(Shape::Table);
            r.drawings.annotate.sources = ohl_reports::sheet_tables::offered(r.model.session());
            r.drawings.annotate.place_point(
                Shape::Table,
                &place,
                [30.0, 150.0],
                "tester",
                &String::new,
            );
            r.drawings.annotate.place_point(
                Shape::Table,
                &place,
                [120.0, 190.0],
                "tester",
                &String::new,
            );
        },
    },
    // Plan detail insets (roadmap O26 item 5): structure T2 at 1:500
    // turned as the sheet, a point in the plan at 1:250 north up, each
    // with its mark on the sheet's plan; the first selected and the
    // Detail tool's window open for a third, at T3.
    Shot {
        name: "sheet-detail-window",
        title: "",
        size: [1700.0, 1000.0],
        open: |h| {
            use super::sheet_annotations::{preview, put_shape};
            use ohl_drawing::annotation::{Shape, SheetPoint};
            sheets(h, |w| w.sheet_preview = Some(1));
            preview(h);
            let (place, _) = h
                .state_mut()
                .ready()
                .unwrap()
                .drawings
                .sheet_place()
                .unwrap();
            let p = place.profile.0.rect;
            let plan = place.plan.as_ref().unwrap().0.rect;
            let at = |id: &str| {
                let (_, along, offset) = place.structures.iter().find(|s| s.0 == id).unwrap();
                place
                    .to_paper(&SheetPoint::Plan {
                        route: place.route.clone(),
                        along: *along,
                        offset: *offset,
                    })
                    .unwrap()
            };
            put_shape(
                h,
                Shape::Detail,
                &[
                    at("T2"),
                    [p[0] + 0.52 * p[2], p[1] + 0.52 * p[3]],
                    [p[0] + 0.74 * p[2], p[1] + 0.98 * p[3]],
                ],
                "at=structure:T2;scale=500;label=A",
            );
            put_shape(
                h,
                Shape::Detail,
                &[
                    [plan[0] + 0.3 * plan[2], plan[1] + 0.5 * plan[3]],
                    [p[0] + 0.76 * p[2], p[1] + 0.52 * p[3]],
                    [p[0] + 0.98 * p[2], p[1] + 0.98 * p[3]],
                ],
                "at=point;scale=250;label=B;turn=north",
            );
            preview(h);
            let r = h.state_mut().ready().unwrap();
            r.drawings.annotate.selected = Some("tester-sheet-1".into());
            r.drawings.annotate.tool = Some(Shape::Detail);
            for mm in [
                at("T3"),
                [p[0] + 0.05 * p[2], p[1] + 0.6 * p[3]],
                [p[0] + 0.25 * p[2], p[1] + 0.95 * p[3]],
            ] {
                r.drawings
                    .annotate
                    .place_point(Shape::Detail, &place, mm, "tester", &String::new);
            }
        },
    },
    Shot {
        name: "sheet-preview-on-the-profile",
        title: "",
        size: [1400.0, 900.0],
        open: |h| {
            {
                let r = h.state_mut().ready().unwrap();
                r.drawings.preview_on = true;
                r.open_page = Some((Tab::Profile, None));
            }
            until(h, |r| !r.drawings.sheet_drawing());
            h.run_steps(30);
        },
    },
    Shot {
        name: "route-plan-window",
        title: "Route plan",
        size: [1400.0, 1100.0],
        open: |h| plan(h, PlanKind::Route),
    },
    Shot {
        name: "situation-plans-window",
        title: "Situation plans",
        size: [1400.0, 1100.0],
        open: |h| plan(h, PlanKind::Situation),
    },
    Shot {
        name: "phase-plan-window",
        title: "Phase plan",
        size: [1400.0, 1100.0],
        open: |h| {
            plan(h, PlanKind::Phase);
            let r = h.state_mut().ready().unwrap();
            let all: Vec<String> = r
                .model
                .alignment_views()
                .iter()
                .map(|v| v.id.clone())
                .collect();
            r.plans.phase.groups = vec![crate::drawings::PhaseGroup {
                name: "whole line".into(),
                alignments: all,
            }];
        },
    },
    Shot {
        name: "plan-set-window",
        title: "Plan set",
        size: [1400.0, 1100.0],
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            let set = ohl_drawing::plan_set::PlanSet::parse(EXAMPLE_SET).unwrap();
            let w = &mut r.plans.set;
            w.sets = vec![("example-code".into(), "plan-submission".into(), Ok(set))];
            w.set = 0;
            w.open = true;
        },
    },
    Shot {
        name: "cross-section-window",
        title: "Cross-section",
        size: [1400.0, 950.0],
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.selection = Selection::Structure("T3".into());
            r.open_cut_dialog();
        },
    },
    Shot {
        name: "cross-section-window-station",
        title: "Cross-section",
        size: [1400.0, 950.0],
        open: |h| {
            let r = h.state_mut().ready().unwrap();
            r.selection = Selection::None;
            r.open_cut_dialog();
            if let Some(d) = r.xsections.dialog.as_mut() {
                d.station = 420.0;
            }
        },
    },
    Shot {
        name: "cross-section-panel",
        title: "",
        size: [1400.0, 1400.0],
        open: |h| {
            h.state_mut().ready().unwrap().cross_section_at("T3");
            h.run_steps(40);
        },
    },
    Shot {
        name: "profile-view",
        title: "Profile of",
        size: [1400.0, 900.0],
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((Tab::Profile, None));
            h.run_steps(30);
        },
    },
    Shot {
        name: "plan-view",
        title: "",
        size: [1400.0, 900.0],
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((Tab::Plan, None));
            h.run_steps(30);
        },
    },
    Shot {
        name: "view-3d",
        title: "",
        size: [1400.0, 900.0],
        open: |h| {
            h.state_mut().ready().unwrap().open_page = Some((Tab::View3d, None));
            h.run_steps(40);
        },
    },
    Shot {
        name: "view-menu",
        title: "Views: user guide ↗",
        size: [1400.0, 950.0],
        open: |h| {
            h.get_by_label("View").click();
            h.run();
        },
    },
];

/// Every window of the batch as a PNG and its controls in
/// `OHL_RENDER_PNG` (made as `USER=tester`).
#[test]
fn drawing_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    for shot in SHOTS {
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == shot.name))
        {
            continue;
        }
        let name = format!("d5b-shots-{}", shot.name);
        let model = synthetic_project(&name);
        let [w, hgt] = shot.size;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(w, hgt))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        harness.run();
        (shot.open)(&mut harness);
        harness.run_steps(8);
        harness.event(egui::Event::PointerGone);
        harness.run_steps(2);
        let image = harness.render().unwrap();
        let ppp = image.width() as f32 / w;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, hgt));
        let rect = if shot.title.is_empty() {
            None
        } else if shot.title == "Profile of" {
            // The Profile page in the default layout: from its tab to the
            // status line, between the side pages (measured from its bar's
            // help button).
            let b = harness.get_by_label("Profile: user guide ↗").rect();
            Some(egui::Rect::from_min_max(
                egui::pos2(b.left() - 462.0, b.top() - 32.0),
                egui::pos2(b.left() + 285.0, hgt - 24.0),
            ))
            .filter(|r| screen.contains_rect(*r))
        } else if shot.title.ends_with('↗') {
            // A menu: the part holding the button.
            part_rect(&harness, shot.title)
        } else {
            super::tool_shots::window_rect(&harness, shot.title).filter(|r| r.area() > 20_000.0)
        };
        // The controls of the window or menu; the whole screen: none (every control).
        let areas: Vec<egui::Rect> = rect.into_iter().collect();
        let image = match rect {
            Some(r) => super::tool_shots::crop(&image, r, ppp),
            None => image,
        };
        let path = dir.join(format!("{}.png", shot.name));
        crate::write_png(&path, image.width(), image.height(), image.as_raw()).unwrap();
        std::fs::write(
            dir.join(format!("{}-controls.txt", shot.name)),
            controls(&harness, &areas),
        )
        .unwrap();
    }
}
