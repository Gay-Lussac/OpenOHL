// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The project, file and version windows against their help (the help
//! review's batch D7, decided 2026-12-06: "Unless it's very critical go
//! ahead with recommendations"): the start page, New project and its first
//! steps, New project from another program and Project created, Import
//! into the line and Export, Import another project into this one, the
//! Plugin manager and its two questions, the Python console, Unsaved
//! changes, Customize the quick bar, Controls, About, the Properties,
//! Model, Next steps and Level of detail pages, the Operation log,
//! Revisions, tags and reviews (each of its pages), Revert a revision, the
//! windows of the Versions menu and the Working tree — each opens its own
//! section of the manual with its **Title: user guide ↗**, a heading of
//! that page. With `OHL_RENDER_PNG` naming a folder (and a GPU), each is
//! rendered as a user sees it (`d7-<name>.png`, the whole application)
//! with the controls it shows read from its accessibility tree
//! (`d7-<name>.txt`: the window's rectangle, then role, label, value of
//! every node in it — the review's question 7; `OHL_RENDER_ONLY` a comma
//! list of names). Made as `USER=tester`.

use super::*;

/// Clicks **`title`: user guide ↗** in `h`: it opens page `guide.0` at
/// section `guide.1`, a heading of that page.
fn opens(h: &mut Harness<'_, App>, title: &str, guide: (&str, &str)) {
    let label = format!("{title}: user guide ↗");
    h.get_by_label(&label).scroll_to_me();
    h.run_steps(2);
    h.get_by_label(&label).click();
    h.run_steps(2);
    let said = crate::help::guide_outcome(&h.ctx, title)
        .unwrap_or_else(|| panic!("{title}: not clicked"))
        .unwrap_or_else(|e| panic!("{title}: {e}"));
    let name = guide.0.rsplit('/').next().unwrap();
    assert!(said.contains(name), "{title}: {said}");
    assert!(said.contains(guide.1), "{title}: {said}");
    let file = root().join(format!("docs/{}.md", guide.0));
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{title}: {e}"));
    assert!(
        ohl_ui::tool_window::has_heading(&text, guide.1),
        "{title}: no heading #{} in {}",
        guide.1,
        guide.0
    );
}

fn harness(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 1000.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

/// A commit on the line worked on.
fn commit(r: &mut crate::app::Ready, message: &str) {
    r.project_op(
        "committed",
        ohl_server::Op::Commit {
            message: message.into(),
        },
    );
    assert!(!r.status.as_ref().unwrap().1, "{:?}", r.status);
}

/// The project's history for the version windows: two revisions on the
/// main line (T3 moved in the second), a second project line.
fn history(r: &mut crate::app::Ready) {
    commit(r, "start");
    let p = r.model.line.structure("T3").unwrap().position;
    assert!(r.perform(crate::edit::Action::Command {
        what: "T3".into(),
        command: ohl_session::Command::MoveStructure {
            id: "T3".into(),
            position: [p[0] + 2.0, p[1], p[2]],
        },
    }));
    commit(r, "T3 moved 2 m for the road crossing");
    r.project_op(
        "phase",
        ohl_server::Op::CreateLine {
            name: "stage 1".into(),
            from: "main".into(),
        },
    );
}

/// The operation log on two project lines: [`history`], then work on
/// *stage 1* and T4 moved there.
fn log_on_two_lines(r: &mut crate::app::Ready) {
    history(r);
    r.model.switch_line("stage 1").unwrap();
    let p = r.model.line.structure("T4").unwrap().position;
    assert!(r.perform(crate::edit::Action::Command {
        what: "T4".into(),
        command: ohl_session::Command::MoveStructure {
            id: "T4".into(),
            position: [p[0] + 1.0, p[1], p[2]],
        },
    }));
}

/// The newest revision's id.
fn newest(r: &crate::app::Ready) -> String {
    let s = r.model.session().unwrap();
    s.revisions().unwrap()[0].id.clone()
}

/// The windows of the project line (other than the start page): how each
/// is opened, its title on its user guide button, its section.
type Open = fn(&mut Harness<'_, App>);

fn windows() -> Vec<(&'static str, Open, (&'static str, &'static str))> {
    use crate::project_lines::LinesWindow;
    vec![
        (
            "New project",
            |h| *h.state_mut().new_project_for_test() = Some(Default::default()),
            crate::files::NEW_PROJECT_HELP,
        ),
        (
            "New project: first steps",
            |h| {
                h.state_mut().ready().unwrap().first_steps = Some(("route 1".into(), String::new()))
            },
            crate::app::FIRST_STEPS_HELP,
        ),
        (
            "New project from another program",
            |h| h.state_mut().import_project = Some(Default::default()),
            crate::files::FROM_ANOTHER_PROGRAM_HELP,
        ),
        (
            "Project created",
            |h| {
                h.state_mut().import_notes = Some((
                    PathBuf::from("line.xml"),
                    vec!["warning: an empty value left out".into()],
                ))
            },
            crate::files::FROM_ANOTHER_PROGRAM_HELP,
        ),
        (
            "Import into the line",
            |h| {
                // The app lists the plugins at start, which asks for the
                // formats; the test harness does not.
                h.state_mut().plugins.want_formats();
                h.state_mut().plugins.open_window(false)
            },
            crate::plugins::FORMAT_HELP,
        ),
        (
            "Export",
            |h| {
                // The app lists the plugins at start, which asks for the
                // formats; the test harness does not.
                h.state_mut().plugins.want_formats();
                h.state_mut().plugins.open_window(true)
            },
            crate::plugins::FORMAT_HELP,
        ),
        (
            "Import another project into this one",
            |h| h.state_mut().ready().unwrap().import_into.show(),
            crate::import_into::HELP,
        ),
        (
            "Plugin manager",
            |h| h.state_mut().plugins.open = true,
            crate::plugins::MANAGER_HELP,
        ),
        (
            "Unsaved changes",
            |h| {
                h.state_mut()
                    .confirm_discard_for_test(crate::files::FileAction::Close)
            },
            crate::files::UNSAVED_HELP,
        ),
        (
            "Customize the quick bar",
            |h| h.state_mut().customize_for_test(),
            crate::menu::CUSTOMIZE_HELP,
        ),
        (
            "Controls",
            |h| {
                h.state_mut().ready().unwrap().controls_window =
                    Some(crate::app::ControlsPage::View3d)
            },
            crate::app::CONTROLS_HELP,
        ),
        (
            "About",
            |h| h.state_mut().about = true,
            crate::help::ABOUT_HELP,
        ),
        (
            "Python console",
            |h| h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Python, None)),
            crate::python::HELP,
        ),
        (
            "Properties page",
            |h| {
                let r = h.state_mut().ready().unwrap();
                r.selection = Selection::Structure("T3".into());
                r.open_page = Some((crate::app::Tab::Properties, None));
            },
            crate::properties::HELP,
        ),
        (
            "Model page",
            |h| h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Model, None)),
            crate::app::MODEL_HELP,
        ),
        (
            "Next steps page",
            |h| h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::NextSteps, None)),
            crate::next_steps::HELP,
        ),
        (
            "Level of detail page",
            |h| h.state_mut().ready().unwrap().open_page = Some((crate::app::Tab::Lod, None)),
            crate::lod::HELP,
        ),
        (
            "Operation log",
            |h| {
                let r = h.state_mut().ready().unwrap();
                log_on_two_lines(r);
                r.history_open = true;
            },
            crate::app::OPERATION_LOG_HELP,
        ),
        (
            "Revert a revision",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                let revision = newest(r);
                r.versions.settle = Some(crate::merge_conflicts::Settling::new(
                    crate::merge_conflicts::Source::Revert { revision },
                ));
            },
            crate::versions::SETTLE_HELP,
        ),
        (
            "Branches",
            |h| h.state_mut().ready().unwrap().lines_window = Some(LinesWindow::Manage),
            LinesWindow::Manage.help().1,
        ),
        (
            "New branch",
            |h| {
                h.state_mut().ready().unwrap().lines_window = Some(LinesWindow::New {
                    name: "stage 2".into(),
                    from: "main".into(),
                    at: None,
                })
            },
            ("user-guide/project-lines", "the-new-branch-window"),
        ),
        (
            "Bring in changes",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                r.lines_window = Some(LinesWindow::bring_in("stage 1"));
            },
            ("user-guide/project-lines", "the-bring-in-changes-window"),
        ),
        (
            "Submit for review",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                r.switch_line("stage 1");
                r.lines_window = Some(LinesWindow::Review {
                    note: String::new(),
                });
            },
            ("user-guide/project-lines", "the-submit-for-review-window"),
        ),
        (
            "Rename branch",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                r.lines_window = Some(LinesWindow::Rename {
                    from: "stage 1".into(),
                    to: "stage 1".into(),
                });
            },
            ("user-guide/project-lines", "the-rename-and-delete-windows"),
        ),
        (
            "Delete branch",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                r.lines_window = Some(LinesWindow::Delete("stage 1".into()));
            },
            ("user-guide/project-lines", "the-rename-and-delete-windows"),
        ),
        (
            "Description",
            |h| {
                h.state_mut().ready().unwrap().lines_window = Some(LinesWindow::Description {
                    line: "main".into(),
                    text: "The line as planned.".into(),
                })
            },
            ("user-guide/project-lines", "descriptions"),
        ),
        (
            "Working tree",
            |h| {
                let r = h.state_mut().ready().unwrap();
                history(r);
                r.working_tree.open = true;
            },
            crate::working_tree::HELP,
        ),
    ]
}

/// Each window of the batch opens its own section of the manual; the
/// Revisions window the section of the page shown.
#[test]
fn each_project_window_opens_its_own_section() {
    for (title, open, guide) in windows() {
        let mut h = harness(synthetic_project("help-d7-windows"));
        open(&mut h);
        // (The Plugin manager's spinner repaints while the formats load.)
        h.run_steps(4);
        opens(&mut h, title, guide);
    }
    let mut h = harness(synthetic_project("help-d7-versions"));
    history(h.state_mut().ready().unwrap());
    for page in crate::versions::Page::ALL {
        h.state_mut().ready().unwrap().versions.show_page(page);
        h.run();
        h.run();
        opens(&mut h, crate::versions::TITLE, page.help());
    }
    // A Remove and an Allow question of the Plugin manager open its
    // section.
    for title in ["Remove the plugin", "Allow the plugin"] {
        let mut h = harness(synthetic_project("help-d7-plugins"));
        {
            let p = &mut h.state_mut().plugins;
            p.open = true;
            if title.starts_with("Remove") {
                p.confirm_remove = Some(PathBuf::from("my-plugin"));
            } else {
                p.confirm_allow = Some((
                    "my-plugin 0.1.0".into(),
                    "my-plugin".into(),
                    ohl_plugins::Consent {
                        unsandboxed: true,
                        ..Default::default()
                    },
                ));
            }
        }
        // The manager's spinner repaints while the formats load.
        h.run_steps(4);
        opens(&mut h, title, crate::plugins::MANAGER_HELP);
    }
}

/// The start page opens its own section.
#[test]
fn the_start_page_opens_its_own_section() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 1000.0))
        .build_eframe(|cc| App::empty(Sources::default(), cc.wgpu_render_state.clone()));
    h.run();
    opens(&mut h, "Start page", crate::files::START_HELP);
}

/// The Operation log names each entry's project line in a column of its
/// own, and **Reverse** is greyed out on another line's entries, its hover
/// saying why (help review 2026-12-06, D7-2): entries on *main* and on
/// *stage 1*, worked on *stage 1*.
#[test]
fn the_operation_log_names_each_entrys_line() {
    use egui_kittest::kittest::NodeT as _;
    let mut h = harness(synthetic_project("help-d7-log-lines"));
    let (current, entries) = {
        let r = h.state_mut().ready().unwrap();
        log_on_two_lines(r);
        r.history_open = true;
        let s = r.model.session().unwrap();
        let log = s.log().unwrap();
        // (Reverse is shown on the entries not reversed yet.)
        let entries: Vec<(String, i64)> = log
            .iter()
            .filter(|e| e.undone_by.is_none())
            .map(|e| (e.line.clone(), e.seq))
            .collect();
        (s.current_line().to_owned(), entries)
    };
    assert_eq!(current, "stage 1");
    let other = entries.iter().filter(|e| e.0 != current).count();
    let own = entries.len() - other;
    assert!(other > 0 && own > 0, "{entries:?}");
    h.run_steps(4);
    assert!(
        h.query_all_by_label("branch").count() >= 1,
        "the branch column"
    );
    assert!(h.query_all_by_label("main").count() >= other);
    assert!(h.query_all_by_label("stage 1").count() >= own);
    let reverse: Vec<bool> = h
        .query_all_by_label("Reverse")
        .map(|n| n.accesskit_node().is_disabled())
        .collect();
    assert_eq!(reverse.len(), entries.len());
    assert_eq!(reverse.iter().filter(|d| **d).count(), other, "greyed out");
    assert_eq!(reverse.iter().filter(|d| !**d).count(), own);
    let why = crate::remote::reverse_other_line_hover("main");
    assert!(why.contains("\"main\"") && why.contains("work on"), "{why}");
}

/// The window's ✕ (a close request) goes the way of File › Quit (help
/// review follow-ups, round 6: before, it asked only while hosting, and
/// unsaved changes went without a word): nothing unsaved, it closes at
/// once; a table edit not applied, the close is held back and Unsaved
/// changes asks — Cancel keeps the window and the edit; Discard them
/// quits, and the close then goes through. (While hosting, Stop hosting
/// is asked after the unsaved changes, as File › Quit does:
/// `network_windows::hosting_stops_only_when_asked_and_offline_work_is_kept`.)
#[test]
fn closing_the_window_asks_about_unsaved_changes() {
    let held = |h: &Harness<'_, App>| {
        h.output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| {
                v.commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::CancelClose))
            })
    };
    let closes = |h: &Harness<'_, App>| {
        h.output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| {
                v.commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::Close))
            })
    };
    // The ✕, for one frame.
    let cross = |h: &mut Harness<'_, App>| {
        h.input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        h.step();
    };
    // Nothing unsaved: closed at once.
    let mut h = harness(synthetic_project("close-cross-clean"));
    cross(&mut h);
    assert!(!held(&h), "nothing to ask: not held back");
    assert!(h.state().confirm_discard.is_none());
    // A table edit not applied: asked.
    let mut h = harness(synthetic_project("close-cross-unsaved"));
    let s1 = h.state_mut().ready().unwrap().model.line.sections[0]
        .id
        .clone();
    super::objects::set_cell(
        &mut h,
        crate::tables::TableKind::Sections,
        &s1,
        "local winds",
        "2: 1.2",
    );
    h.run();
    cross(&mut h);
    assert!(held(&h), "held back");
    assert!(matches!(
        h.state().confirm_discard,
        Some(crate::files::FileAction::Quit)
    ));
    h.run_steps(2);
    assert!(h.query_by_label("Unsaved changes").is_some());
    assert!(h.query_by_label_contains("changes not applied").is_some());
    // Cancel: the window and the edit stay.
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(h.state().confirm_discard.is_none() && !h.state().quitting);
    assert!(h.state_mut().ready().is_some());
    // Again, Discard them: quit; its own close goes through.
    cross(&mut h);
    assert!(held(&h));
    h.run_steps(2);
    h.get_by_label("Discard them").click();
    h.step();
    assert!(h.state().quitting);
    assert!(closes(&h), "the window closes");
    cross(&mut h);
    assert!(!held(&h), "the quit's close not held back");
}

/// The window titled `title`: of the nodes so named, the largest; none
/// (a page of the dock): the whole screen.
fn window_rect(h: &Harness<'_, App>, title: &str) -> egui::Rect {
    h.query_all_by_label(title)
        .filter_map(|n| super::help_shots::rect_of(h, &n))
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .filter(|r| r.width() > 200.0)
        .unwrap_or(egui::Rect::EVERYTHING)
}

/// Saves `h` as `d7-<name>.png` in `dir`, beside `d7-<name>.txt`: the
/// rectangle of the window titled `title` (pixels) and its nodes.
fn save(h: &mut Harness<'_, App>, dir: &Path, name: &str, title: &str) {
    h.event(egui::Event::PointerGone);
    h.run_steps(4);
    let image = h.render().unwrap();
    crate::write_png(
        &dir.join(format!("d7-{name}.png")),
        image.width(),
        image.height(),
        image.as_raw(),
    )
    .unwrap();
    let rect = window_rect(h, title);
    let ppp = h.ctx.pixels_per_point();
    let mut text = format!(
        "{title}\nwindow {:.0} {:.0} {:.0} {:.0} (pixels)\n",
        rect.left().max(0.0) * ppp,
        rect.top().max(0.0) * ppp,
        rect.right().min(image.width() as f32 / ppp) * ppp,
        rect.bottom().min(image.height() as f32 / ppp) * ppp
    );
    text.push_str(&super::help_shots::nodes(h, rect));
    std::fs::write(dir.join(format!("d7-{name}.txt")), text).unwrap();
}

/// The batch's windows as PNGs in `OHL_RENDER_PNG`, with their nodes.
#[test]
fn project_windows_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    let wanted = |name: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let build = |name: &str| {
        let model = synthetic_project(&format!("help-d7-shot-{name}"));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 1000.0))
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        h.run();
        h
    };
    if wanted("start-page") {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1300.0, 1000.0))
            .wgpu()
            .build_eframe(|cc| App::empty(Sources::default(), cc.wgpu_render_state.clone()));
        h.run_steps(4);
        save(&mut h, &dir, "start-page", "Start page");
    }
    for (title, open, _) in windows() {
        let name = title
            .to_lowercase()
            .replace([':', ' '], "-")
            .replace("--", "-");
        if !wanted(&name) {
            continue;
        }
        let mut h = build(&name);
        open(&mut h);
        // The formats load on the plugins' worker.
        let started = std::time::Instant::now();
        while h.state_mut().plugins.formats.is_none() && started.elapsed().as_secs() < 20 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(8);
        let window = match title {
            "Controls" => "Controls: 3D",
            "Revert a revision" | "Working tree" | "Plugin manager" | "Operation log" => title,
            "About" => "About OHL-Design",
            "Branches" => "Branches",
            "New branch" => "New branch",
            "Bring in changes" => "Bring changes into main",
            "Submit for review" => "Submit stage 1 for review",
            "Rename branch" => "Rename branch stage 1",
            "Delete branch" => "Delete branch stage 1?",
            "Description" => "Description of main",
            t if t.ends_with(" page") || t == "Python console" => "",
            t => t,
        };
        save(&mut h, &dir, &name, window);
    }
    // The Properties page of a span; the Revisions window page by page.
    if wanted("properties-span") {
        let mut h = build("properties-span");
        let r = h.state_mut().ready().unwrap();
        r.selection = Selection::Span {
            section: r.model.line.sections[0].id.clone(),
            span: 0,
        };
        r.open_page = Some((crate::app::Tab::Properties, None));
        h.run_steps(8);
        save(&mut h, &dir, "properties-span", "");
    }
    for page in crate::versions::Page::ALL {
        let name = format!("versions-{}", page.help().1);
        if !wanted(&name) {
            continue;
        }
        let mut h = build(&name);
        {
            let r = h.state_mut().ready().unwrap();
            if page == crate::versions::Page::Routes {
                super::routes_page::route_work(r);
                r.versions.routes.show_route("main");
            } else {
                history(r);
            }
            r.versions.show_page(page);
        }
        h.run_steps(8);
        if page == crate::versions::Page::Changes
            && let Some(n) = h.query_by_label("Compare")
        {
            n.click();
            h.run_steps(8);
        }
        save(&mut h, &dir, &name, crate::versions::TITLE);
    }
    // The Routes page's branches over routes: a branch chosen, its merge
    // previewed.
    if wanted("versions-routes-branches") {
        let mut h = build("versions-routes-branches");
        {
            let r = h.state_mut().ready().unwrap();
            super::routes_page::route_work(r);
            r.versions.show_page(crate::versions::Page::Routes);
            r.versions.routes.show_branch("works on branch", true);
        }
        h.run_steps(8);
        save(
            &mut h,
            &dir,
            "versions-routes-branches",
            crate::versions::TITLE,
        );
    }
    // The Routes page's What this branch changes (R3): the branch's page,
    // its checks compared.
    if wanted("versions-routes-changes") {
        let mut h = build("versions-routes-changes");
        {
            let r = h.state_mut().ready().unwrap();
            super::routes_page::route_work(r);
            r.versions.show_page(crate::versions::Page::Routes);
            r.versions.routes.show_changes("works on branch");
        }
        h.run_steps(8);
        if let Some(n) = h.query_by_label("Compare the checks") {
            n.click();
            h.run_steps(8);
        }
        save(
            &mut h,
            &dir,
            "versions-routes-changes",
            crate::versions::TITLE,
        );
    }
    // The Routes page's Members and rights (R4): a member, the branch
    // submitted and approved on its route.
    if wanted("versions-routes-rights") {
        let mut h = build("versions-routes-rights");
        {
            let r = h.state_mut().ready().unwrap();
            super::routes_page::route_rights(r);
            r.versions.show_page(crate::versions::Page::Routes);
            r.versions.routes.show_rights("works on branch");
        }
        h.run_steps(8);
        save(
            &mut h,
            &dir,
            "versions-routes-rights",
            crate::versions::TITLE,
        );
    }
    // The Versions menu on a branch over routes and the Project menu
    // (O17 R6a): the whole application, the menu open.
    if wanted("versions-menu-branches") {
        let mut h = build("versions-menu-branches");
        {
            let r = h.state_mut().ready().unwrap();
            super::routes_page::route_work(r);
            r.switch_line("works on branch");
        }
        h.run_steps(8);
        h.get_by_label("Versions").click();
        h.run_steps(4);
        save(&mut h, &dir, "versions-menu-branches", "");
    }
    // The Branches window with branches over routes (R6a).
    if wanted("branches-over-routes") {
        let mut h = build("branches-over-routes");
        {
            let r = h.state_mut().ready().unwrap();
            super::routes_page::route_work(r);
            r.lines_window = Some(crate::project_lines::LinesWindow::Manage);
        }
        h.run_steps(8);
        save(&mut h, &dir, "branches-over-routes", "Branches");
    }
    if wanted("project-menu") {
        let mut h = build("project-menu");
        super::line_menu(&mut h, "Criteria");
        h.run_steps(4);
        save(&mut h, &dir, "project-menu", "");
    }
    // The Plugin manager's two questions.
    for (name, title) in [
        ("remove-plugin", "Remove the plugin?"),
        ("allow-plugin", "Allow my-plugin?"),
    ] {
        if !wanted(name) {
            continue;
        }
        let mut h = build(name);
        {
            let p = &mut h.state_mut().plugins;
            p.open = true;
            if name == "remove-plugin" {
                p.confirm_remove = Some(PathBuf::from("plugins/my-plugin"));
            } else {
                p.confirm_allow = Some((
                    "my-plugin 0.1.0".into(),
                    "my-plugin".into(),
                    ohl_plugins::Consent {
                        unsandboxed: true,
                        ..Default::default()
                    },
                ));
            }
        }
        h.run_steps(8);
        save(&mut h, &dir, name, title);
    }
}
