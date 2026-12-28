// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Help › **User guide**, **Start from scratch (tutorial)** and **About**:
//! the manual on this computer (the book built by `mdbook build` in
//! `target/book` or `book`, else its Markdown sources in `docs/`), opened
//! with the system's program for the file — nothing is fetched from the
//! internet. Also where the files shipped with the program are found
//! (the starter template, the example).

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

use eframe::egui;
pub use ohl_ui::manual::shipped;
#[cfg(not(test))]
pub use ohl_ui::manual::{open, open_url};

/// A page of the manual the Help menu opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The user guide of this program.
    UserGuide,
    /// The tutorial, "Start from scratch — your first line".
    Tutorial,
    /// The glossary: one name per object, with drawings.
    Glossary,
}

impl Page {
    /// Every page, in the Help menu's order.
    pub const ALL: [Page; 3] = [Page::UserGuide, Page::Tutorial, Page::Glossary];

    /// Name in the Help menu.
    pub fn name(self) -> &'static str {
        match self {
            Page::UserGuide => "User guide",
            Page::Tutorial => "Start from scratch (tutorial)",
            Page::Glossary => "Glossary",
        }
    }

    /// What it opens, in the hover text.
    pub fn tip(self) -> &'static str {
        match self {
            Page::UserGuide => {
                "The manual of OHL-Design on this computer: every menu, page and tool"
            }
            Page::Tutorial => {
                "Your first line, step by step from an empty project made from the starter \
                 template (File › New project…, Starter): route, alignment, structures, \
                 strings, wires, jumpers"
            }
            Page::Glossary => {
                "One name per object: what each term means (structure, string, wire point, \
                 set, section, conductor path…), with drawings"
            }
        }
    }

    /// Why it is greyed out (no page found on this computer).
    pub fn missing(self) -> &'static str {
        match self {
            Page::UserGuide => {
                "The manual is not on this computer: build it with `mdbook build` in the \
                 OpenOHL folder (target/book), or read docs/ there"
            }
            Page::Tutorial => {
                "The tutorial is not on this computer: build the manual with `mdbook build` \
                 in the OpenOHL folder (target/book), or read docs/tutorial/index.md"
            }
            Page::Glossary => {
                "The glossary is not on this computer: build the manual with `mdbook build` \
                 in the OpenOHL folder (target/book), or read docs/user-guide/glossary.md"
            }
        }
    }

    /// Its pages in the book, the first found is opened (without
    /// extension: `.html` in the built book, `.md` in the sources).
    fn candidates(self) -> &'static [&'static str] {
        match self {
            Page::UserGuide => &["user-guide/desktop-app", "introduction"],
            Page::Tutorial => &["tutorial/index", "tutorial/00-before-you-start"],
            Page::Glossary => &["user-guide/glossary"],
        }
    }

    /// The file to open: the built book's page, else its Markdown source;
    /// `None` when neither is on this computer.
    pub fn file(self) -> Option<PathBuf> {
        page_file(self.candidates(), shipped).map(|(p, _)| p)
    }
}

#[cfg(test)]
thread_local! {
    static OPENED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The files and addresses opened by this test (tests: nothing is started),
/// each test on a thread of its own (2026-12-27: one list for all of them
/// was emptied by one test under the others).
#[cfg(test)]
pub fn opened() -> Vec<PathBuf> {
    OPENED.with_borrow(Clone::clone)
}

/// The addresses opened by any test: signing in opens its own from a thread
/// beside.
#[cfg(test)]
pub static ADDRESSES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Tests: the file is noted, nothing is started.
#[cfg(test)]
pub fn open(path: &Path) -> Result<(), String> {
    OPENED.with_borrow_mut(|o| o.push(path.to_path_buf()));
    Ok(())
}

/// Tests: the address is noted, nothing is started.
#[cfg(test)]
pub fn open_url(url: &str) -> Result<(), String> {
    OPENED.with_borrow_mut(|o| o.push(PathBuf::from(url)));
    ADDRESSES.lock().unwrap().push(url.to_owned());
    Ok(())
}

/// Asks what to do with a name that is taken, until it is answered.
pub fn ask_name_taken(
    ctx: &egui::Context,
    question: &ohl_ui::name_taken::Question,
) -> Option<ohl_ui::name_taken::Answer> {
    let (page, anchor) = crate::guides::NAME_TAKEN;
    question.window(ctx, || open_section(page, anchor).map(|_| ()))
}

/// [`open_section`], what came of it in words for the status line; whether
/// it is an error.
pub fn section_opened(page: &str, anchor: &str) -> (String, bool) {
    match open_section(page, anchor) {
        Ok(m) => (format!("user guide opened: {m}"), false),
        Err(e) => (e, true),
    }
}

/// Opens the manual's page `page` (e.g. `user-guide/analyses`, without
/// extension) at section `anchor`: the built book's page, else its
/// Markdown source (the section's heading then to look for). What was
/// opened, or why not.
pub fn open_section(page: &str, anchor: &str) -> Result<String, String> {
    match page_file(&[page], shipped) {
        Some((p, true)) => {
            let url = ohl_ui::manual::page_url(&p, anchor);
            open_url(&url)?;
            Ok(url)
        }
        Some((p, false)) => {
            open(&p)?;
            Ok(format!("{} (section {anchor})", p.display()))
        }
        None => Err(format!("the manual is not on this computer ({page})")),
    }
}

/// The first of `pages` (paths in the book without extension, e.g.
/// `user-guide/analyses`) found by `find` (a path of the source tree → the
/// file, [`shipped`]): in the built book (`target/book` or `book`, `.html`;
/// `true`), else — only where no candidate is in a built book — its
/// Markdown source (`docs/…md`, `false`; a build from the sources). The
/// applications ship the book without the sources (2026-12-09), so the
/// sources are read only where the book is missing.
fn page_file(pages: &[&str], find: impl Fn(&str) -> Option<PathBuf>) -> Option<(PathBuf, bool)> {
    for page in pages {
        for b in ["target/book", "book"] {
            if let Some(p) = find(&format!("{b}/{page}.html")) {
                return Some((p, true));
            }
        }
    }
    pages
        .iter()
        .find_map(|page| find(&format!("docs/{page}.md")))
        .map(|p| (p, false))
}

/// A window's or a page's **`title`: user guide ↗** (the help pages'
/// guidelines, `docs/development/help-pages.md` § 1: every window opens
/// its own page at its own section; the one form of the button in every
/// window, decided 2026-12-06): opens the manual's page `guide.0` (e.g.
/// `user-guide/spotting`) at section `guide.1`. Why it did not open is
/// shown under it until the next click; what it opened, or why not, is
/// kept ([`guide_outcome`]). When clicked: the same for a window's
/// status line, as `(text, error)`; `None` otherwise.
pub fn guide_button(ui: &mut egui::Ui, title: &str, guide: (&str, &str)) -> Option<(String, bool)> {
    let id = guide_id(title);
    let mut said = None;
    if ui
        .small_button(format!("{title}: user guide ↗"))
        .on_hover_text(format!(
            "Help › User guide: {title} — every setting, what it changes, and its theory"
        ))
        .clicked()
    {
        let r = open_section(guide.0, guide.1);
        said = Some(match &r {
            Ok(m) => (format!("user guide opened: {m}"), false),
            Err(e) => (format!("The user guide did not open: {e}"), true),
        });
        ui.data_mut(|d| d.insert_temp(id, r));
    }
    if let Some(Err(e)) = ui.data(|d| d.get_temp::<Result<String, String>>(id)) {
        crate::menu::error_label(
            ui,
            egui::RichText::new(format!("The user guide did not open: {e}")).small(),
        );
    }
    said
}

/// What the **`title`: user guide ↗** ([`guide_button`]) opened last: the
/// page and its section, or why it did not open; `None` before a click.
#[cfg_attr(not(test), allow(dead_code))] // read by the windows' tests
pub fn guide_outcome(ctx: &egui::Context, title: &str) -> Option<Result<String, String>> {
    ctx.data(|d| d.get_temp::<Result<String, String>>(guide_id(title)))
}

fn guide_id(title: &str) -> egui::Id {
    egui::Id::new(("user-guide-button", title))
}

/// The Help menu's entries for the manual: one per [`Page`] (greyed out,
/// with where it looked, when the manual is not on this computer). What
/// went wrong goes to `status`.
pub fn manual_entries(ui: &mut egui::Ui, status: &mut Option<(String, bool)>) {
    for page in Page::ALL {
        let file = page.file();
        let r = ui
            .add_enabled(
                file.is_some(),
                egui::Button::new(format!("{}…", page.name())),
            )
            .on_hover_text(page.tip())
            .on_disabled_hover_text(page.missing());
        if r.clicked()
            && let Some(f) = file
        {
            *status = Some(match open(&f) {
                Ok(()) => (format!("{} opened: {}", page.name(), f.display()), false),
                Err(e) => (e, true),
            });
            ui.close();
        }
    }
}

/// The About window's section of the manual.
pub const ABOUT_HELP: (&str, &str) = ("user-guide/project-windows", "about-ohl-design");

/// The About window's text: the program, its version and build, what it
/// is, its licence.
pub fn about_ui(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add(crate::icons::mark(ui.ctx(), 48.0));
        ui.heading(crate::APP_NAME);
    });
    ui.label(format!("Version {}", crate::structure_app::VERSION));
    ui.label(
        "The line application of OpenOHL: sag-tension, clearances and line layout in 3D, \
         plan and profile. Its structures open in OHL-Structure; the command line is ohl.",
    );
    ui.label(
        egui::RichText::new(
            "Free software under the GNU Affero General Public License v3.0 or later. Help › User guide, Start \
             from scratch and Glossary open the manual on this computer.",
        )
        .small()
        .weak(),
    );
    let notices = shipped(ohl_ui::manual::NOTICES);
    let id = egui::Id::new("about-notices");
    if let Some(r) = ohl_ui::manual::notices_button(ui, notices, open) {
        ui.data_mut(|d| d.insert_temp(id, r.err()));
    }
    if let Some(Some(e)) = ui.data(|d| d.get_temp::<Option<String>>(id)) {
        crate::menu::error_label(ui, e);
    }
    guide_button(ui, "About", ABOUT_HELP);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user guide, the glossary and the tutorial are found (the book
    /// or its sources).
    #[test]
    fn help_pages_resolve_to_files() {
        for page in Page::ALL {
            let f = page
                .file()
                .unwrap_or_else(|| panic!("{}: not found", page.name()));
            assert!(f.is_file(), "{}", f.display());
        }
        assert!(shipped("docs/tutorial/index.md").is_some());
        assert!(shipped("examples/starter/README.md").is_some());
    }

    /// The built book first; the Markdown sources only where the book is
    /// missing (a build from the sources); the shipped layout — the book
    /// without the sources (2026-12-09) — opens the book; neither: none.
    #[test]
    fn the_book_first_the_sources_only_without_it() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-help-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let put = |rel: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        };
        let find = |rel: &str| Some(dir.join(rel)).filter(|p| p.exists());
        let pages = ["user-guide/desktop-app", "introduction"];
        assert_eq!(page_file(&pages, find), None);
        // A build from the sources: the Markdown.
        put("docs/introduction.md");
        put("docs/user-guide/desktop-app.md");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("docs/user-guide/desktop-app.md"), false))
        );
        // The book built beside them: the book's page, even a later
        // candidate's before the first one's source.
        put("book/introduction.html");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("book/introduction.html"), true))
        );
        // As shipped: the book alone.
        std::fs::remove_dir_all(dir.join("docs")).unwrap();
        put("book/user-guide/desktop-app.html");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("book/user-guide/desktop-app.html"), true))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
