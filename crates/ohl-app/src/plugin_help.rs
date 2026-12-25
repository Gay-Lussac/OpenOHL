// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plugin's own help pages (2026-11-12; [`ohl_plugins::help`]): the
//! *user guide* button of a window showing a plugin's check, preset or
//! design code opens the page its plugin declares for it (`[help]` in its
//! manifest); the Plugin manager's *Help* menu its overview (*Home*) and
//! the others.
//! A page is rendered to HTML first and opens in the browser
//! ([`crate::help::open`]). No page declared: no button.

use std::path::Path;

use eframe::egui;
use ohl_plugins::HelpTopic;

/// The memory key of the last error opening the page of `topic` of
/// `dir`.
fn error_key(dir: &Path, topic: HelpTopic<'_>) -> egui::Id {
    egui::Id::new(("plugin-help-error", dir, format!("{topic:?}")))
}

/// Where the pages are rendered.
#[cfg(not(test))]
fn cache() -> Result<std::path::PathBuf, String> {
    ohl_plugins::help::default_cache()
}

/// Tests: not in the user's own folder.
#[cfg(test)]
fn cache() -> Result<std::path::PathBuf, String> {
    Ok(crate::temp_dirs::removed_at_end(std::env::temp_dir().join(
        format!("ohl-app-plugin-pages-{}", std::process::id()),
    )))
}

/// Opens the page of `topic` the plugin in `dir` declares: what was
/// opened, or why not.
pub fn open(dir: &Path, topic: HelpTopic<'_>) -> Result<std::path::PathBuf, String> {
    let file = ohl_plugins::help::file_to_open(dir, topic, &cache()?, &ohl_ui::manual::address)?;
    crate::help::open(&file)?;
    Ok(file)
}

/// The label of the button for `topic` of `plugin`: *user guide (its
/// name) ↗*, apart from the window's own *user guide ↗*; the overview
/// *Help ↗*.
pub fn label(plugin: &str, topic: HelpTopic<'_>) -> String {
    match topic {
        HelpTopic::Overview => "Help ↗".to_owned(),
        _ => format!("user guide ({plugin}) ↗"),
    }
}

/// *user guide (plugin) ↗* for `topic` of the plugin in `dir` (`plugin`:
/// its name), when the plugin declares a page for it (nothing drawn
/// otherwise); a click opens it, an error is shown beside it. True when
/// drawn.
pub fn button(ui: &mut egui::Ui, dir: &Path, plugin: &str, topic: HelpTopic<'_>) -> bool {
    button_labelled(ui, dir, plugin, topic, &label(plugin, topic))
}

/// [`button`] titled `text` (the distance windows, 2026-11-12: *the
/// plugin's rule (its name) ↗* beside OpenOHL's *how it is measured ↗*).
pub fn button_labelled(
    ui: &mut egui::Ui,
    dir: &Path,
    plugin: &str,
    topic: HelpTopic<'_>,
    text: &str,
) -> bool {
    if ohl_plugins::help::page_file(dir, topic).is_none() {
        return false;
    }
    let what = match topic {
        HelpTopic::Overview => "the plugin".to_owned(),
        HelpTopic::DesignCode => "its weather and load cases".to_owned(),
        HelpTopic::Check(id) => format!("its check {id}"),
        HelpTopic::Preset(n) => format!("its preset {n}"),
        HelpTopic::Column(n) => format!("its column {n}"),
        HelpTopic::SheetTemplate(n) => format!("its sheet template {n}"),
        HelpTopic::ClassScheme(n) => format!("its class scheme {n}"),
    };
    if ui
        .small_button(text)
        .on_hover_text(format!(
            "The plugin {plugin}'s own page on {what} (shipped with the plugin, opened in the \
             browser)"
        ))
        .clicked()
    {
        let r = open(dir, topic).err();
        ui.data_mut(|d| d.insert_temp(error_key(dir, topic), r));
    }
    if let Some(Some(e)) = ui.data(|d| d.get_temp::<Option<String>>(error_key(dir, topic))) {
        crate::menu::error_label(ui, &e);
    }
    true
}

/// The Plugin manager's help of the plugin in `dir` (2026-12-06): one
/// *Help* menu, *Home* first (its overview, the plugin's own front page),
/// then every other page it declares; nothing when it declares none.
pub fn manager_buttons(ui: &mut egui::Ui, dir: &Path, plugin: &str) {
    let pages = ohl_plugins::help::pages_of(dir);
    if !pages.left_out.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, "help pages left out")
            .on_hover_text(format!(
                "The plugin {plugin} works without them:\n{}",
                pages.left_out.join("\n")
            ));
    }
    let entries = pages.menu(dir);
    if entries.is_empty() {
        return;
    }
    ui.menu_button("Help", |ui| {
        for (i, (what, page)) in entries.into_iter().enumerate() {
            let found = dir.join(&page).is_file();
            let r = ui
                .add_enabled(found, egui::Button::new(&what))
                .on_hover_text(page.display().to_string())
                .on_disabled_hover_text(format!("{} is not in its folder", page.display()));
            if r.clicked() {
                let e = cache()
                    .and_then(|c| {
                        ohl_plugins::help::viewable(dir, &page, &c, &ohl_ui::manual::address)
                    })
                    .and_then(|f| crate::help::open(&f))
                    .err();
                ui.data_mut(|d| d.insert_temp(error_key(dir, HelpTopic::Overview), e));
            }
            if i == 0 && what == "Home" {
                ui.separator();
            }
        }
    })
    .response
    .on_hover_text(format!(
        "The plugin {plugin}'s own pages (shipped with it, opened in the browser): Home, then \
         each page"
    ));
    if let Some(Some(e)) =
        ui.data(|d| d.get_temp::<Option<String>>(error_key(dir, HelpTopic::Overview)))
    {
        crate::menu::error_label(ui, &e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    /// The button opens the page its plugin declares (Markdown rendered to
    /// HTML first); none declared: no button.
    #[test]
    fn the_button_opens_the_declared_page() {
        let root = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-app-plugin-help-{}", std::process::id())),
        );
        let dir = root.join("p");
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(
            dir.join("ohl-plugin.toml"),
            "[plugin]\nname = \"p\"\nversion = \"0.1.0\"\nsdk = \"0.3\"\ntier = \"wasm\"\n\
             entry = \"p.wasm\"\n[help.check]\nmy-check = \"docs/check.md\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("docs/check.md"), "# My check\n").unwrap();
        let opened = open(&dir, HelpTopic::Check("my-check")).unwrap();
        assert!(opened.ends_with("docs/check.html"));
        assert!(
            crate::help::OPENED.lock().unwrap().contains(&opened),
            "the rendered page opened"
        );
        assert!(open(&dir, HelpTopic::Check("other")).is_err());
        // Drawn only where a page is declared.
        let drawn = std::sync::Arc::new(std::sync::Mutex::new((false, false)));
        let (d, shown) = (dir.clone(), drawn.clone());
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            let a = button(ui, &d, "p", HelpTopic::Check("my-check"));
            let b = button(ui, &d, "p", HelpTopic::Overview);
            *shown.lock().unwrap() = (a, b);
        });
        h.run();
        assert_eq!(*drawn.lock().unwrap(), (true, false));
        h.get_by_label("user guide (p) ↗").click();
        h.run();
        assert!(
            crate::help::OPENED
                .lock()
                .unwrap()
                .iter()
                .filter(|p| **p == opened)
                .count()
                >= 2,
            "opened again by the click"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The Plugin manager's one *Help* menu: *Home* (the overview) first,
    /// then the other pages; a click on *Home* opens the overview.
    #[test]
    fn the_manager_help_menu_starts_with_home() {
        let root = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-app-plugin-help-menu-{}", std::process::id())),
        );
        let dir = root.join("p");
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(
            dir.join("ohl-plugin.toml"),
            "[plugin]\nname = \"p\"\nversion = \"0.1.0\"\nsdk = \"0.3\"\ntier = \"wasm\"\n\
             entry = \"p.wasm\"\n[help]\noverview = \"docs/index.md\"\n\
             [help.check]\nmy-check = \"docs/check.md\"\nother = \"docs/check.md\"\n\
             old = \"docs/old.html\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("docs/index.md"), "# p\n").unwrap();
        std::fs::write(dir.join("docs/check.md"), "# My check\n").unwrap();
        let menu = ohl_plugins::help::pages_of(&dir);
        let words: Vec<String> = menu.menu(&dir).into_iter().map(|(w, _)| w).collect();
        assert_eq!(
            words,
            ["Home", "My check"],
            "titled by their headings, each page once"
        );
        let d = dir.clone();
        let mut h = egui_kittest::Harness::new_ui(move |ui| manager_buttons(ui, &d, "p"));
        h.run();
        assert!(h.query_by_label("Help ↗").is_none(), "no second button");
        h.get_by_label("help pages left out");
        assert!(h.query_by_label("pages…").is_none(), "no second button");
        h.get_by_label("Help").click();
        h.run();
        h.get_by_label("Home").click();
        h.run();
        assert!(
            crate::help::OPENED
                .lock()
                .unwrap()
                .iter()
                .any(|p| p.ends_with("docs/index.html")),
            "Home opens the overview"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The public example plugin's overview is found and opens.
    #[test]
    fn the_example_plugin_page_is_found() {
        let dir = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../plugins/examples/hello-wasm"
        ));
        assert!(ohl_plugins::help::page_file(dir, HelpTopic::Overview).is_some());
        let f = open(dir, HelpTopic::Overview).unwrap();
        let html = std::fs::read_to_string(&f).unwrap();
        assert!(html.contains("<title>hello-wasm</title>"), "{html}");
        assert!(
            html.contains("span-load.svg"),
            "its drawing from its folder"
        );
    }
}
