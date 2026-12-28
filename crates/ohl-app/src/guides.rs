// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The page and section of the manual each window's **`title`: user
//! guide ↗** opens ([`crate::help::guide_button`]), for the windows whose
//! help is that one button (help pages' pattern § 1: the section describes that
//! window, every control in the window's order). Each pair is written as
//! `("user-guide/…", "anchor")` so that `tools/check_doc_links.py`
//! checks it, and tested below (a heading of the page; the button of
//! each window opens it).

/// Project › Structures › Load cases… (the Load cases library page, Form).
pub const LOAD_CASES: (&str, &str) = ("user-guide/load-case-library", "the-load-cases-library");
/// Project › Criteria › Weather case groups….
pub const CASE_GROUPS: (&str, &str) = ("user-guide/weather-case-groups", "weather-case-groups");
/// Project › Criteria › Merge duplicate weather cases….
pub const MERGE_CASES: (&str, &str) = (
    "user-guide/weather-case-groups",
    "merge-duplicate-weather-cases",
);
/// View › Display weather cases….
pub const DISPLAY_CASES: (&str, &str) = ("user-guide/weather-case-groups", "display-weather-cases");
/// Project › Criteria › Creep-Stretch….
pub const CREEP_STRETCH: (&str, &str) = ("user-guide/creep-and-bimetallic", "creep-stretch");
/// Project › Criteria › Parameters per route… (O17, C3).
pub const ROUTE_PARAMETERS: (&str, &str) = ("user-guide/route-parameters", "parameters-per-route");
/// Project › Criteria › Bimetallic conductor model….
pub const BIMETALLIC: (&str, &str) = (
    "user-guide/creep-and-bimetallic",
    "bimetallic-conductor-model",
);
/// Project › Criteria › Calculation options….
pub const CALCULATION_OPTIONS: (&str, &str) =
    ("user-guide/calculation-options", "calculation-options");
/// Project › Criteria › Default values….
pub const DEFAULT_VALUES: (&str, &str) = ("user-guide/default-values", "default-values");
/// Project › Criteria › Design code….
pub const DESIGN_CODE: (&str, &str) = ("user-guide/design-codes", "the-design-code-window");
/// File › Plugins › Plugin manager › Presets….
pub const PRESETS: (&str, &str) = ("user-guide/design-codes", "presets-of-a-plugin");
/// A section's Properties › Sagging.
pub const SAGGING: (&str, &str) = ("user-guide/sagging", "the-sagging-panel");
/// Project › Sections › Wire colours from a plugin….
pub const WIRE_COLOURS: (&str, &str) = ("user-guide/wire-colours", "wire-colours-from-a-plugin");

/// The question about a name that is taken ([`crate::help::ask_name_taken`]).
pub const NAME_TAKEN: (&str, &str) = ("user-guide/library-editors", "the-name-is-taken");

/// The question about lost files of an import ([`crate::cloud_watch`]).
pub const LOST_FILES: (&str, &str) = ("user-guide/lidar-points", "files-lost-for-good");

/// Every window's page and section, with the window's title (tests).
#[cfg(test)]
pub const ALL: [(&str, (&str, &str)); 14] = [
    ("Load cases library", LOAD_CASES),
    ("Weather case groups", CASE_GROUPS),
    ("Merge duplicate weather cases", MERGE_CASES),
    ("Display weather cases", DISPLAY_CASES),
    ("Creep-Stretch", CREEP_STRETCH),
    ("Bimetallic conductor model", BIMETALLIC),
    ("Calculation options", CALCULATION_OPTIONS),
    ("Default values", DEFAULT_VALUES),
    ("Design code", DESIGN_CODE),
    ("Presets of a plugin", PRESETS),
    ("Sagging", SAGGING),
    ("The name is taken", NAME_TAKEN),
    (crate::cloud_watch::LOST, LOST_FILES),
    ("Wire colours from a plugin", WIRE_COLOURS),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use eframe::egui;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// Every window's section is a heading of its page.
    #[test]
    fn every_window_opens_a_section_that_exists() {
        for (title, (page, anchor)) in ALL {
            let file = crate::tests::root().join(format!("docs/{page}.md"));
            let text = std::fs::read_to_string(&file)
                .unwrap_or_else(|e| panic!("{title}: {}: {e}", file.display()));
            assert!(
                ohl_ui::tool_window::has_heading(&text, anchor),
                "{title}: no heading #{anchor} in {page}"
            );
        }
    }

    /// The app on the example line (a project of its own, `name`), `open`
    /// opening one window.
    fn opened(name: &str, open: impl FnOnce(&mut crate::app::Ready)) -> Harness<'static, App> {
        let model = crate::tests::synthetic_project(&format!("window-guides-{name}"));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1500.0, 1000.0))
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        open(h.state_mut().ready().unwrap());
        h.run();
        h
    }

    /// Clicks the only **`title`: user guide ↗** shown (the one form of
    /// the button, decided 2026-12-06: no plain *user guide ↗* left).
    fn click<S>(h: &mut Harness<'_, S>, title: &str) {
        assert!(
            h.query_all_by_label("user guide ↗").next().is_none(),
            "{title}: a plain user guide ↗"
        );
        let label = format!("{title}: user guide ↗");
        let buttons: Vec<_> = h.query_all_by_label(&label).collect();
        assert_eq!(buttons.len(), 1, "{title}: one {label}");
        buttons[0].click();
        h.run();
        h.run();
    }

    /// The status line says what was opened: the window's page and
    /// section.
    fn said_opened(said: Option<(String, bool)>, title: &str, (page, anchor): (&str, &str)) {
        let (said, error) = said.unwrap_or_else(|| panic!("{title}: nothing said"));
        assert!(!error, "{title}: {said}");
        let file = page.rsplit('/').next().unwrap();
        assert!(said.contains(file), "{title}: {said}");
        assert!(said.contains(anchor), "{title}: {said}");
    }

    /// Each window of the Project › Criteria and View menus opens its own
    /// section with its **`title`: user guide ↗**.
    #[test]
    fn each_window_s_user_guide_opens_its_section() {
        type Open = fn(&mut crate::app::Ready);
        let windows: [(&str, Open, (&str, &str)); 7] = [
            (
                "Creep-Stretch",
                |r| {
                    r.creep_stretch_window =
                        Some(crate::route_parameters::current(&r.model).creep_stretch)
                },
                CREEP_STRETCH,
            ),
            (
                "Bimetallic conductor model",
                |r| {
                    r.bimetallic_window =
                        Some(crate::route_parameters::current(&r.model).bimetallic)
                },
                BIMETALLIC,
            ),
            (
                "Calculation options",
                |r| r.solver_window = Some(crate::route_parameters::current(&r.model).solver),
                CALCULATION_OPTIONS,
            ),
            (
                "Default values",
                |r| {
                    r.defaults_window =
                        Some((crate::route_parameters::current(&r.model).defaults, None))
                },
                DEFAULT_VALUES,
            ),
            ("Design code", |r| r.design_code.open = true, DESIGN_CODE),
            ("Weather case groups", |r| r.case_groups.show(), CASE_GROUPS),
            (
                "Merge duplicate weather cases",
                |r| r.merge_cases.open = true,
                MERGE_CASES,
            ),
        ];
        for (k, (title, open, guide)) in windows.into_iter().enumerate() {
            let mut h = opened(&format!("{k}-{}", guide.1), open);
            click(&mut h, title);
            let r = h.state_mut().ready().unwrap();
            said_opened(r.status.clone(), title, guide);
        }
    }

    /// The plugins' windows open their sections too — also without a
    /// plugin that offers what they show.
    #[test]
    fn the_plugin_windows_open_their_sections() {
        type Open = fn(&mut crate::app::Ready);
        let windows: [(&str, Open, (&str, &str)); 2] = [
            (
                "Wire colours from a plugin",
                |r| r.wire_colours.show(),
                WIRE_COLOURS,
            ),
            (
                "Presets of no-such-plugin",
                |r| r.preset_editor.open_on("no-such-plugin", None),
                PRESETS,
            ),
        ];
        for (k, (title, open, guide)) in windows.into_iter().enumerate() {
            let mut h = opened(&format!("{k}-{}", guide.1), open);
            click(&mut h, title);
            let r = h.state_mut().ready().unwrap();
            said_opened(r.status.clone(), title, guide);
        }
    }

    /// A section's Sagging panel opens its section and says so in the
    /// panel.
    #[test]
    fn the_sagging_panel_opens_its_section() {
        let model = crate::tests::synthetic_project("sagging-guide");
        let id = model.line.sections[0].id.clone();
        let mut h = Harness::builder()
            .with_size(egui::vec2(900.0, 700.0))
            .build_ui_state(
                move |ui, m: &mut crate::model::Model| {
                    crate::sagging_panel::ui(ui, m, &id, 10.0);
                },
                model,
            );
        h.run();
        h.get_by_label("Sagging").click();
        h.run();
        click(&mut h, "Sagging");
        let said = h
            .query_all_by_label_contains("user guide opened")
            .next()
            .expect("what was opened, said in the panel");
        let said = said
            .accesskit_node()
            .label()
            .or_else(|| said.accesskit_node().value())
            .unwrap_or_default();
        said_opened(Some((said, false)), "Sagging", SAGGING);
    }

    /// View › Display weather cases… opens its section.
    #[test]
    fn display_weather_cases_opens_its_section() {
        let mut h = opened("display", |r| {
            r.display_window = Some(crate::app::DisplayWindow {
                ticks: vec![true; r.model.cases.len()],
                mode: r.model.cases_shown,
            });
        });
        click(&mut h, "Display weather cases");
        let r = h.state_mut().ready().unwrap();
        said_opened(r.status.clone(), "Display weather cases", DISPLAY_CASES);
    }

    /// Creep-Stretch shows the line's time at high temperature
    /// (`creep_stretch.hot`, decided 2026-12-06, the help review): a row
    /// added 50 °C above the hottest, OK keeps the rows; a row of 0 h
    /// read from a file is said and greys OK.
    #[test]
    fn creep_stretch_edits_the_time_at_high_temperature() {
        use ohl_line::condition::HotStage;
        let mut h = opened("creep-hot", |r| {
            let mut c = r.model.line.creep_stretch.clone();
            c.hot = vec![HotStage {
                temperature: 120.0,
                hours: 300.0,
            }];
            r.creep_stretch_window = Some(c);
        });
        h.get_by_label("Time at high temperature");
        h.get_by_label("+ Add a time at high temperature").click();
        h.run();
        let hot = h
            .state_mut()
            .ready()
            .unwrap()
            .creep_stretch_window
            .as_ref()
            .unwrap()
            .hot
            .clone();
        assert_eq!(
            hot,
            [
                HotStage {
                    temperature: 120.0,
                    hours: 300.0
                },
                HotStage {
                    temperature: 170.0,
                    hours: 100.0
                }
            ]
        );
        h.get_by_label("OK").click();
        h.run();
        h.run();
        let r = h.state_mut().ready().unwrap();
        assert!(r.creep_stretch_window.is_none());
        assert_eq!(r.model.line.creep_stretch.hot, hot);

        // A row that cannot be counted: said, OK greyed.
        let mut h = opened("creep-hot-bad", |r| {
            let mut c = r.model.line.creep_stretch.clone();
            c.hot = vec![HotStage {
                temperature: 120.0,
                hours: 0.0,
            }];
            r.creep_stretch_window = Some(c);
        });
        assert!(
            h.query_by_label_contains("give hours above 0").is_some(),
            "the row's problem said"
        );
        h.get_by_label("OK").click();
        h.run();
        let r = h.state_mut().ready().unwrap();
        assert!(r.creep_stretch_window.is_some(), "OK greyed");
        assert!(r.model.line.creep_stretch.hot.is_empty());
    }
}
